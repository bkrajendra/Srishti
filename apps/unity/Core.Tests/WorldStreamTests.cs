using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using NUnit.Framework;
using Srishti.Core.Net;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    /// <summary>Once with threads, as a program, and once on one thread only, as in a browser.</summary>
    [TestFixture(false)]
    [TestFixture(true)]
    public class WorldStreamTests
    {
        readonly bool _alone;
        OneThread _thread;

        public WorldStreamTests(bool alone) => _alone = alone;

        const string Snapshot =
            @"""type"":""snapshot"",""status"":{""tick"":1},""terrain"":{""width"":1,""height"":1,""tiles"":[""grass""],""elevation"":[0.0]},""entities"":[]";

        readonly List<ServerEnvelope> _messages = new();
        readonly List<ConnectionState> _states = new();
        readonly ConcurrentQueue<FakeSocket> _sockets = new();
        WorldStream _stream;

        [SetUp]
        public void SetUp()
        {
            _messages.Clear();
            _states.Clear();
            _sockets.Clear();
            _stream = null;
            _thread = _alone ? new OneThread() : null;
        }

        [TearDown]
        public void TearDown()
        {
            _stream?.Dispose();
            _thread?.Dispose();
        }

        [Test]
        public void RetriesDoubleFromHalfASecondToTen()
        {
            var options = new StreamOptions();
            Assert.That(Enumerable.Range(1, 7).Select(n => options.RetryDelay(n).TotalSeconds), Is.EqualTo(new[] { 0.5, 1, 2, 4, 8, 10, 10 }));
            Assert.That(options.RetryDelay(100_000).TotalSeconds, Is.EqualTo(10));
        }

        [Test]
        public void MessagesArriveInOrderAndAGapAsksForASnapshot()
        {
            var socket = Connect();
            socket.Host(1, Snapshot);
            socket.Host(2, Frame(2));
            socket.Host(3, Frame(3));
            WaitFor(() => _messages.Count == 3);
            Assert.That(socket.Sent, Is.Empty);

            socket.Host(5, Frame(5));
            WaitFor(() => socket.Sent.Contains(@"{""type"":""resync""}"));
            socket.Host(6, Snapshot);
            WaitFor(() => _messages.Count == 5);
            Assert.That(_messages.Select(m => m.Seq), Is.EqualTo(new[] { 1, 2, 3, 5, 6 }));
        }

        [Test]
        public void ReconnectsAfterTheHostCloses()
        {
            var first = Connect();
            first.Host(1, Snapshot);
            first.Close();
            WaitFor(() => _sockets.Count == 2 && _states.Count(s => s.Phase == ConnectionPhase.Connected) == 2);
            var lost = _states.Single(s => s.Phase == ConnectionPhase.Disconnected);
            Assert.That((lost.Attempt, lost.Reason), Is.EqualTo((1, "host stopped")));

            // Sequence numbers start again with the connection.
            _sockets.Last().Host(1, Snapshot);
            WaitFor(() => _messages.Count == 2);
            Assert.That(_sockets.Last().Sent, Is.Empty);
        }

        [Test]
        public void AFailedConnectionKeepsTrying()
        {
            Start(socket => socket.Refuse = _sockets.Count < 3);
            WaitFor(() => _states.Any(s => s.Phase == ConnectionPhase.Connected));
            Assert.That(_states.Where(s => s.Phase == ConnectionPhase.Disconnected).Select(s => s.Attempt), Is.EqualTo(new[] { 1, 2 }));
            Assert.That(_states.First(s => s.Phase == ConnectionPhase.Disconnected).Reason, Is.EqualTo("refused"));
        }

        [Test]
        public void ASilentHostIsGivenUp()
        {
            Start(null, o => o.SilenceTimeout = TimeSpan.FromMilliseconds(50));
            WaitFor(() => _states.Any(s => s.Phase == ConnectionPhase.Disconnected));
            Assert.That(_states.First(s => s.Phase == ConnectionPhase.Disconnected).Reason, Does.Contain("did not answer"));
        }

        [Test]
        public void AnotherProtocolVersionStopsForGood()
        {
            var socket = Connect();
            socket.Raw(@"{""v"":3,""world_id"":""w"",""seq"":1,""type"":""snapshot""}");
            WaitFor(() => _states.Any(s => s.Phase == ConnectionPhase.Incompatible));
            Assert.That(_states.Last().Reason, Is.EqualTo("host speaks protocol v3, this client understands v2"));
            Rest(50);
            Assert.That(_sockets, Has.Count.EqualTo(1));
            Assert.That(_messages, Is.Empty);
        }

        [Test]
        public void AnUnreadableMessageIsSkipped()
        {
            var socket = Connect();
            socket.Host(1, Snapshot);
            socket.Host(2, @"""type"":""frame"",""movers"":5");
            socket.Host(3, Frame(3));
            WaitFor(() => _messages.Count == 2);
            Assert.That(_stream.Unreadable, Is.EqualTo(1));
            Rest(30);
            Assert.That(socket.Sent, Is.Empty, "no resync for it");
        }

        [Test]
        public void ViewsAreSentWhenTheyChangeAndPingsOnTime()
        {
            var socket = Connect(o =>
            {
                o.ViewEvery = TimeSpan.FromMilliseconds(50);
                o.PingEvery = TimeSpan.FromMilliseconds(150);
            });
            _stream.SetView(0, 1.25f, 20, 30);
            WaitFor(() => socket.Sent.Count >= 1);
            for (var i = 0; i < 5; i++) _stream.SetView(i, 0, 20, 30);
            WaitFor(() => socket.Sent.Contains(@"{""type"":""ping""}"));
            Assert.That(socket.Sent.Where(s => s.Contains("view")), Is.EqualTo(new[]
            {
                @"{""type"":""view"",""x0"":0,""y0"":1.25,""x1"":20,""y1"":30}",
                @"{""type"":""view"",""x0"":4,""y0"":0,""x1"":20,""y1"":30}",
            }));
        }

        [Test]
        public void ABacklogNobodyDrainsIsReplacedByASnapshot()
        {
            var socket = Connect(o => o.MaxQueued = 10);
            socket.Host(1, Snapshot);
            for (var i = 2; i < 40; i++) socket.Host(i, Frame(i));
            WaitWithoutDraining(() => socket.Sent.Contains(@"{""type"":""resync""}"));
            WaitWithoutDraining(() => socket.Waiting == 0);
            socket.Host(40, Snapshot);
            socket.Host(41, Frame(41));
            WaitFor(() => _messages.Count >= 2);
            Assert.That(_messages.Select(m => m.Seq), Is.EqualTo(new[] { 40, 41 }));
        }

        [Test]
        public void DrainStopsWhenTheBudgetIsSpent()
        {
            var socket = Connect();
            socket.Host(1, Snapshot);
            socket.Host(2, Frame(2));
            WaitWithoutDraining(() => socket.Waiting == 0);
            Rest(30);
            _stream.Drain(TimeSpan.Zero, _messages.Add, _states.Add);
            Assert.That(_messages, Has.Count.EqualTo(1));
            _stream.Drain(TimeSpan.Zero, _messages.Add, _states.Add);
            Assert.That(_messages, Has.Count.EqualTo(2));
        }

        [Test]
        public void TheDefaultHostIsThePublicWorld()
        {
            Assert.That(HostAddress.TryParse(HostAddress.Default, out var live));
            Assert.That(live.Stream.AbsoluteUri, Is.EqualTo("wss://srishti.rajendrakhope.com/live/v1/world/stream"));
            Assert.That(HostAddress.TryParse(HostAddress.Local, out _));
        }

        [TestCase("127.0.0.1:8080", "http://127.0.0.1:8080/", "ws://127.0.0.1:8080/v1/world/stream")]
        [TestCase(" http://pc.local ", "http://pc.local/", "ws://pc.local/v1/world/stream")]
        [TestCase("wss://world.example/v1/world/stream", "https://world.example/", "wss://world.example/v1/world/stream")]
        [TestCase("https://world.example:9000/", "https://world.example:9000/", "wss://world.example:9000/v1/world/stream")]
        [TestCase("localhost", "http://localhost/", "ws://localhost/v1/world/stream")]
        [TestCase("[::1]:8080", "http://[::1]:8080/", "ws://[::1]:8080/v1/world/stream")]
        [TestCase("https://srishti.rajendrakhope.com/live", "https://srishti.rajendrakhope.com/live/", "wss://srishti.rajendrakhope.com/live/v1/world/stream")]
        [TestCase("https://srishti.rajendrakhope.com/live/", "https://srishti.rajendrakhope.com/live/", "wss://srishti.rajendrakhope.com/live/v1/world/stream")]
        [TestCase("wss://srishti.rajendrakhope.com/live/v1/world/stream", "https://srishti.rajendrakhope.com/live/", "wss://srishti.rajendrakhope.com/live/v1/world/stream")]
        [TestCase("https://srishti.rajendrakhope.com/", "https://srishti.rajendrakhope.com/live/", "wss://srishti.rajendrakhope.com/live/v1/world/stream")]
        [TestCase("srishti.rajendrakhope.com", "https://srishti.rajendrakhope.com/live/", "wss://srishti.rajendrakhope.com/live/v1/world/stream")]
        [TestCase("srishti.rajendrakhope.com:8080", "http://srishti.rajendrakhope.com:8080/", "ws://srishti.rajendrakhope.com:8080/v1/world/stream")]
        [TestCase("srishti.example/a/b?x=1#top", "http://srishti.example/a/b/", "ws://srishti.example/a/b/v1/world/stream")]
        [TestCase("http://pc.local:8080/v1/world/stream/", "http://pc.local:8080/", "ws://pc.local:8080/v1/world/stream")]
        public void HostAddressesAreUnderstood(string typed, string http, string stream)
        {
            Assert.That(HostAddress.TryParse(typed, out var address));
            Assert.That(address.Http.AbsoluteUri, Is.EqualTo(http));
            Assert.That(address.Stream.AbsoluteUri, Is.EqualTo(stream));
        }

        [Test]
        public void ApiCallsStayUnderTheBasePath()
        {
            Assert.That(HostAddress.TryParse("https://srishti.rajendrakhope.com/live", out var live));
            Assert.That(new Uri(live.Http, "v1/world/pause").AbsoluteUri, Is.EqualTo("https://srishti.rajendrakhope.com/live/v1/world/pause"));
            Assert.That(HostAddress.TryParse("127.0.0.1:8080", out var local));
            Assert.That(new Uri(local.Http, "v1/world/pause").AbsoluteUri, Is.EqualTo("http://127.0.0.1:8080/v1/world/pause"));
        }

        [Test]
        public void SavedSettingsKeepHostsWithDifferentPathsApart()
        {
            HostAddress.TryParse("127.0.0.1:8080", out var plain);
            HostAddress.TryParse("https://srishti.rajendrakhope.com/live/", out var live);
            HostAddress.TryParse("wss://srishti.rajendrakhope.com/live/v1/world/stream", out var liveStream);
            HostAddress.TryParse("https://world.example/live", out var other);
            HostAddress.TryParse("https://world.example/", out var root);
            // Hosts without a base path keep the key they had before paths were understood.
            Assert.That(plain.Key, Is.EqualTo("127.0.0.1:8080"));
            Assert.That(live.Key, Is.EqualTo("srishti.rajendrakhope.com/live"));
            Assert.That(liveStream.Key, Is.EqualTo(live.Key));
            Assert.That(root.Key, Is.Not.EqualTo(other.Key));
        }

        [TestCase("https://srishti.rajendrakhope.com/live2/", "https://srishti.rajendrakhope.com/live")]
        [TestCase("http://localhost:18400/index.html?a=b", "http://localhost:18400/live")]
        [TestCase("file:///C:/web/index.html", null)]
        [TestCase("", null)]
        public void APageLooksForItsHostOnItsOwnSite(string page, string host) => Assert.That(HostAddress.BesidePage(page), Is.EqualTo(host));

        [TestCase(null)]
        [TestCase("  ")]
        [TestCase("ftp://host")]
        [TestCase("http://")]
        [TestCase("host:99999")]
        public void OtherAddressesAreRefused(string typed) => Assert.That(HostAddress.TryParse(typed, out _), Is.False);

        FakeSocket Connect(Action<StreamOptions> configure = null)
        {
            Start(null, configure);
            WaitFor(() => _states.Any(s => s.Phase == ConnectionPhase.Connected));
            return _sockets.First();
        }

        void Start(Action<FakeSocket> onSocket, Action<StreamOptions> configure = null)
        {
            var options = new StreamOptions
            {
                RetryFirst = TimeSpan.FromMilliseconds(5),
                RetryJitter = TimeSpan.Zero,
                SendCheck = TimeSpan.FromMilliseconds(2),
            };
            configure?.Invoke(options);
            _stream = new WorldStream(new Uri("ws://test/"), options, () =>
            {
                var socket = new FakeSocket();
                _sockets.Enqueue(socket);
                onSocket?.Invoke(socket);
                return socket;
            });
            _stream.Start();
        }

        void WaitFor(Func<bool> done) => WaitWithoutDraining(() =>
        {
            _stream.Drain(TimeSpan.FromSeconds(1), _messages.Add, _states.Add);
            return done();
        });

        void Rest(int ms)
        {
            var clock = Stopwatch.StartNew();
            WaitWithoutDraining(() => clock.ElapsedMilliseconds >= ms);
        }

        void WaitWithoutDraining(Func<bool> done)
        {
            var clock = Stopwatch.StartNew();
            while (!done())
            {
                _thread?.Frame();
                if (clock.Elapsed > TimeSpan.FromSeconds(5)) Assert.Fail("timed out");
                Thread.Sleep(2);
            }
        }

        static string Frame(long tick) => $@"""type"":""frame"",""tick"":{tick},""movers"":[]";

        sealed class FakeSocket : IStreamSocket
        {
            readonly ConcurrentQueue<string> _incoming = new();
            readonly SemaphoreSlim _ready = new(0);
            public readonly ConcurrentQueue<string> Sent = new();
            public bool Refuse;

            public int Waiting => _incoming.Count;
            public string CloseReason => "host stopped";

            public void Host(long seq, string fields) => Raw($@"{{""v"":2,""world_id"":""w"",""seq"":{seq},{fields}}}");

            public void Raw(string json)
            {
                _incoming.Enqueue(json);
                _ready.Release();
            }

            public void Close() => Raw(null);

            public Task ConnectAsync(Uri uri, CancellationToken cancel) =>
                Refuse ? Task.FromException(new IOException("refused")) : Task.CompletedTask;

            public async Task<bool> ReceiveAsync(MemoryStream into, CancellationToken cancel)
            {
                await _ready.WaitAsync(cancel);
                _incoming.TryDequeue(out var json);
                if (json == null) return false;
                into.SetLength(0);
                into.Write(Encoding.UTF8.GetBytes(json));
                into.Position = 0;
                return true;
            }

            public Task SendAsync(string text, CancellationToken cancel)
            {
                Sent.Enqueue(text);
                return Task.CompletedTask;
            }

            public Task CloseAsync(CancellationToken cancel) => Task.CompletedTask;

            public void Dispose() { }
        }
    }
}
