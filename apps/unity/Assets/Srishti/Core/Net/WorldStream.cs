using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json;
using Srishti.Core.Json;
using Srishti.Core.Protocol;

namespace Srishti.Core.Net
{
    public enum ConnectionPhase
    {
        Connecting,
        Connected,
        /// <summary>Waiting to try again.</summary>
        Disconnected,
        /// <summary>The host speaks another protocol version; the stream has stopped for good.</summary>
        Incompatible,
    }

    public sealed class ConnectionState
    {
        public ConnectionPhase Phase;
        /// <summary>Failed attempts since the last connection.</summary>
        public int Attempt;
        public TimeSpan RetryIn;
        /// <summary>Why it is not connected, in words for the viewer.</summary>
        public string Reason;
    }

    public sealed class StreamOptions
    {
        public TimeSpan RetryFirst = TimeSpan.FromMilliseconds(500);
        public TimeSpan RetryMax = TimeSpan.FromSeconds(10);
        public TimeSpan RetryJitter = TimeSpan.FromMilliseconds(250);
        public TimeSpan ConnectTimeout = TimeSpan.FromSeconds(10);
        /// <summary>The host sends several messages a second even while paused, so a long silence means a dead link.</summary>
        public TimeSpan SilenceTimeout = TimeSpan.FromSeconds(30);
        public TimeSpan PingEvery = TimeSpan.FromSeconds(20);
        public TimeSpan ViewEvery = TimeSpan.FromSeconds(1);
        /// <summary>How often the sender looks for something to send.</summary>
        public TimeSpan SendCheck = TimeSpan.FromMilliseconds(100);
        /// <summary>Messages waiting to be drained before the backlog is dropped for a fresh snapshot.</summary>
        public int MaxQueued = 2000;

        /// <summary>Wait before the given attempt (1 is the first retry), without jitter.</summary>
        public TimeSpan RetryDelay(int attempt)
        {
            var ms = RetryFirst.TotalMilliseconds * Math.Pow(2, Math.Min(Math.Max(attempt, 1) - 1, 30));
            return TimeSpan.FromMilliseconds(Math.Min(ms, RetryMax.TotalMilliseconds));
        }
    }

    /// <summary>
    /// Observer connection to the host. Receives and parses on a background task (in a browser, between frames); call
    /// <see cref="Drain"/> every frame to take the results. Reconnects by itself, and every
    /// connection starts with a full snapshot, so a lost link never leaves the world inconsistent.
    /// Use one instance per connection to a host: start it once, dispose it when done.
    /// </summary>
    public sealed class WorldStream : IDisposable
    {
        sealed class View
        {
            public float X0, Y0, X1, Y1;
        }

        sealed class IncompatibleHostException : Exception
        {
            public IncompatibleHostException(int version)
                : base($"host speaks protocol v{version}, this client understands v{ProtocolInfo.PROTOCOL_VERSION}") { }
        }

        /// <summary>Makes sockets where .NET has none that work, in a browser; null elsewhere.</summary>
        public static Func<IStreamSocket> NewSocket { get; set; }

        readonly Uri _uri;
        readonly StreamOptions _options;
        readonly Func<IStreamSocket> _connect;
        readonly EnvelopeReader _reader = new();
        readonly ConcurrentQueue<object> _inbox = new();
        readonly CancellationTokenSource _stop = new();
        readonly Random _random = new();
        Task _running;
        volatile View _view;
        volatile bool _resync;
        volatile int _unreadable;

        public WorldStream(Uri uri, StreamOptions options = null, Func<IStreamSocket> connect = null)
        {
            _uri = uri;
            _options = options ?? new StreamOptions();
            _connect = connect ?? NewSocket ?? (() => new ClientStreamSocket());
        }

        /// <summary>Messages that could not be read and were skipped.</summary>
        public int Unreadable => _unreadable;

        public void Start()
        {
            if (_running == null) _running = Work.Start(() => RunAsync(_stop.Token));
        }

        /// <summary>Closes the connection in the background.</summary>
        public void Dispose() => _stop.Cancel();

        /// <summary>Ask for a fresh snapshot.</summary>
        public void Resync() => _resync = true;

        /// <summary>Tell the host which part of the map is in view, in tiles. Cheap to call every frame.</summary>
        public void SetView(float x0, float y0, float x1, float y1)
        {
            var now = _view;
            if (now == null || now.X0 != x0 || now.Y0 != y0 || now.X1 != x1 || now.Y1 != y1)
                _view = new View { X0 = x0, Y0 = y0, X1 = x1, Y1 = y1 };
        }

        /// <summary>
        /// Hands over what has arrived, in order, until <paramref name="budget"/> is spent; the rest
        /// waits for the next call. At least one item is always handled.
        /// </summary>
        public void Drain(TimeSpan budget, Action<ServerEnvelope> onMessage, Action<ConnectionState> onConnection)
        {
            var clock = Stopwatch.StartNew();
            while (_inbox.TryDequeue(out var item))
            {
                if (item is ServerEnvelope envelope) onMessage(envelope);
                else onConnection((ConnectionState)item);
                if (clock.Elapsed >= budget) return;
            }
        }

        async Task RunAsync(CancellationToken stop)
        {
            var attempt = 0;
            while (!stop.IsCancellationRequested)
            {
                _inbox.Enqueue(new ConnectionState { Phase = ConnectionPhase.Connecting, Attempt = attempt });
                string reason;
                using (var socket = _connect())
                using (var link = CancellationTokenSource.CreateLinkedTokenSource(stop))
                {
                    var sender = Task.CompletedTask;
                    var deadline = new Deadline(link);
                    try
                    {
                        deadline.Set(_options.ConnectTimeout);
                        await socket.ConnectAsync(_uri, link.Token).ConfigureAwait(!Work.HasThreads);
                        attempt = 0;
                        // The new connection begins with a snapshot anyway.
                        _resync = false;
                        _inbox.Enqueue(new ConnectionState { Phase = ConnectionPhase.Connected });
                        sender = SendLoopAsync(socket, link.Token);
                        await ReceiveLoopAsync(socket, deadline, link.Token).ConfigureAwait(!Work.HasThreads);
                        reason = socket.CloseReason;
                    }
                    catch (IncompatibleHostException e)
                    {
                        _inbox.Enqueue(new ConnectionState { Phase = ConnectionPhase.Incompatible, Reason = e.Message });
                        return;
                    }
                    catch (OperationCanceledException)
                    {
                        reason = "the host did not answer in time";
                    }
                    catch (Exception e)
                    {
                        reason = e.GetBaseException().Message;
                    }
                    finally
                    {
                        link.Cancel();
                        await sender.ConfigureAwait(!Work.HasThreads);
                        await CloseQuietlyAsync(socket).ConfigureAwait(!Work.HasThreads);
                    }
                }
                if (stop.IsCancellationRequested) return;

                attempt++;
                var wait = _options.RetryDelay(attempt) + TimeSpan.FromMilliseconds(_random.NextDouble() * _options.RetryJitter.TotalMilliseconds);
                _inbox.Enqueue(new ConnectionState { Phase = ConnectionPhase.Disconnected, Attempt = attempt, RetryIn = wait, Reason = reason });
                try
                {
                    await Work.Delay(wait, stop).ConfigureAwait(!Work.HasThreads);
                }
                catch (OperationCanceledException)
                {
                    return;
                }
            }
        }

        /// <summary>Returns when the host closes the connection.</summary>
        async Task ReceiveLoopAsync(IStreamSocket socket, Deadline deadline, CancellationToken link)
        {
            using var buffer = new MemoryStream();
            long lastSeq = 0;
            var skipToSnapshot = false;
            while (true)
            {
                deadline.Set(_options.SilenceTimeout);
                if (!await socket.ReceiveAsync(buffer, link).ConfigureAwait(!Work.HasThreads)) return;
                await Work.Pause(link).ConfigureAwait(!Work.HasThreads);

                ServerEnvelope envelope;
                try
                {
                    using var text = new StreamReader(buffer, Encoding.UTF8, false, 16 * 1024, leaveOpen: true);
                    envelope = _reader.Read(text);
                }
                catch (Exception e) when (e is JsonException || e is FormatException || e is InvalidCastException || e is OverflowException)
                {
                    _unreadable++;
                    // Counted as received: a resync would probably bring the same message again.
                    if (lastSeq != 0) lastSeq++;
                    continue;
                }
                if (envelope.V != ProtocolInfo.PROTOCOL_VERSION) throw new IncompatibleHostException(envelope.V);

                var isSnapshot = envelope.Message is SnapshotMessage;
                // A gap should not happen over one socket; start afresh to be safe.
                if (lastSeq != 0 && envelope.Seq != lastSeq + 1 && !isSnapshot) Resync();
                lastSeq = envelope.Seq;

                if (isSnapshot) skipToSnapshot = false;
                else if (!skipToSnapshot && _inbox.Count >= _options.MaxQueued)
                {
                    // Nobody is draining, for example while the app is suspended.
                    while (_inbox.TryDequeue(out _)) { }
                    _inbox.Enqueue(new ConnectionState { Phase = ConnectionPhase.Connected });
                    skipToSnapshot = true;
                    Resync();
                }
                if (!skipToSnapshot) _inbox.Enqueue(envelope);
            }
        }

        /// <summary>The only sender on a connection. Ends quietly when the link does.</summary>
        async Task SendLoopAsync(IStreamSocket socket, CancellationToken link)
        {
            var clock = Stopwatch.StartNew();
            var pingAt = _options.PingEvery;
            var viewAt = TimeSpan.Zero;
            View sent = null;
            try
            {
                while (true)
                {
                    if (_resync)
                    {
                        _resync = false;
                        await socket.SendAsync("{\"type\":\"resync\"}", link).ConfigureAwait(!Work.HasThreads);
                    }
                    var view = _view;
                    if (view != sent && clock.Elapsed >= viewAt)
                    {
                        await socket.SendAsync(ViewJson(view), link).ConfigureAwait(!Work.HasThreads);
                        sent = view;
                        viewAt = clock.Elapsed + _options.ViewEvery;
                    }
                    if (clock.Elapsed >= pingAt)
                    {
                        await socket.SendAsync("{\"type\":\"ping\"}", link).ConfigureAwait(!Work.HasThreads);
                        pingAt = clock.Elapsed + _options.PingEvery;
                    }
                    await Work.Delay(_options.SendCheck, link).ConfigureAwait(!Work.HasThreads);
                }
            }
            catch (Exception)
            {
                // The receive loop sees the same failure and reports it.
            }
        }

        static string ViewJson(View v) => string.Format(
            CultureInfo.InvariantCulture,
            "{{\"type\":\"view\",\"x0\":{0:0.##},\"y0\":{1:0.##},\"x1\":{2:0.##},\"y1\":{3:0.##}}}",
            v.X0, v.Y0, v.X1, v.Y1);

        static async Task CloseQuietlyAsync(IStreamSocket socket)
        {
            try
            {
                using var timeout = new CancellationTokenSource();
                new Deadline(timeout).Set(TimeSpan.FromSeconds(1));
                await socket.CloseAsync(timeout.Token).ConfigureAwait(!Work.HasThreads);
            }
            catch (Exception)
            {
                // Already gone.
            }
        }
    }
}
