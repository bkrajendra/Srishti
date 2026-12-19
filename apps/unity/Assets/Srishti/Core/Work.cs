using System;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;

namespace Srishti.Core
{
    /// <summary>
    /// Long work beside the frames. Where there are threads it runs on them; in a browser, which gives the
    /// program only one, it runs in short slices between frames. There every await has to come back to the
    /// main thread, and the timers of .NET never go off, so waiting is done here too.
    /// </summary>
    public static class Work
    {
        /// <summary>How long one job may keep a frame waiting. More while nothing but the loading screen is seen.</summary>
        public static double SliceMs { get; set; } = 10;

#if UNITY_WEBGL && !UNITY_EDITOR
        const bool Threads = false;
#else
        const bool Threads = true;
#endif
        [ThreadStatic] static bool _alone;
        [ThreadStatic] static long _sliceFrom;

        /// <summary>False in a browser, and in a test that plays one on its thread.</summary>
        public static bool HasThreads => Threads && !_alone;

        /// <summary>Tests only: this thread is the only one, as in a browser.</summary>
        public static void PlayAlone(bool alone) => _alone = alone;

        /// <summary>Starts work that is a chain of awaits, away from the frames where possible.</summary>
        public static Task Start(Func<Task> work) => HasThreads ? Task.Run(work) : work();

        /// <summary>One piece that can't be cut.</summary>
        public static async Task<T> Run<T>(Func<T> work, CancellationToken stop = default)
        {
            if (HasThreads) return await Task.Run(work, stop);
            await Breathe(stop);
            return work();
        }

        /// <summary>Does <paramref name="one"/> for 0 up to <paramref name="count"/>, in any order and on several threads.</summary>
        /// <param name="done">Told now and then how much is done, from 0 to 1, from any thread.</param>
        public static async Task For(int count, Action<int> one, CancellationToken stop, Action<float> done = null)
        {
            if (HasThreads)
            {
                var ready = 0;
                // Leave a core for drawing.
                var options = new ParallelOptions { CancellationToken = stop, MaxDegreeOfParallelism = Math.Max(1, Environment.ProcessorCount - 1) };
                await Task.Run(() => Parallel.For(0, count, options, i =>
                {
                    one(i);
                    done?.Invoke(Interlocked.Increment(ref ready) / (float)count);
                }), stop);
                return;
            }
            for (var i = 0; i < count; i++)
            {
                if (SliceIsOver)
                {
                    done?.Invoke(i / (float)count);
                    await Breathe(stop);
                }
                one(i);
            }
            done?.Invoke(1);
        }

        /// <summary>Between two steps of a long row: lets a frame by when a slice is over. Does nothing where there are threads.</summary>
        public static Task Pause(CancellationToken stop) => HasThreads || !SliceIsOver ? Task.CompletedTask : Breathe(stop);

        public static async Task Delay(TimeSpan time, CancellationToken stop)
        {
            if (HasThreads)
            {
                await Task.Delay(time, stop).ConfigureAwait(false);
                return;
            }
            var clock = Stopwatch.StartNew();
            while (clock.Elapsed < time) await NextFrame(stop);
        }

        /// <summary>Goes on in the next frame. Only where there are no threads.</summary>
        public static async Task NextFrame(CancellationToken stop)
        {
            stop.ThrowIfCancellationRequested();
            await Task.Yield();
            stop.ThrowIfCancellationRequested();
        }

        static bool SliceIsOver => (Stopwatch.GetTimestamp() - _sliceFrom) * 1000.0 / Stopwatch.Frequency > SliceMs;

        static async Task Breathe(CancellationToken stop)
        {
            await NextFrame(stop);
            if (SliceIsOver) _sliceFrom = Stopwatch.GetTimestamp();
        }
    }

    /// <summary>Cancels a source when time is up, as CancelAfter does, also where timers never go off.</summary>
    public sealed class Deadline
    {
        static readonly TimeSpan LongestFrame = TimeSpan.FromSeconds(1);

        readonly CancellationTokenSource _source;
        TimeSpan _left;
        bool _watching;

        public Deadline(CancellationTokenSource source) => _source = source;

        /// <summary>Counts from now, whatever was set before.</summary>
        public void Set(TimeSpan time)
        {
            if (Work.HasThreads)
            {
                _source.CancelAfter(time);
                return;
            }
            _left = time;
            if (_watching) return;
            _watching = true;
            _ = Watch();
        }

        async Task Watch()
        {
            var clock = Stopwatch.StartNew();
            while (true)
            {
                await Task.Yield();
                if (_source.IsCancellationRequested) return;
                // A page in the background stands still for a while; that is not the host's silence.
                _left -= clock.Elapsed < LongestFrame ? clock.Elapsed : LongestFrame;
                clock.Restart();
                if (_left > TimeSpan.Zero) continue;
                try
                {
                    _source.Cancel();
                }
                catch (ObjectDisposedException)
                {
                    // What it watched has ended in time.
                }
                return;
            }
        }
    }
}
