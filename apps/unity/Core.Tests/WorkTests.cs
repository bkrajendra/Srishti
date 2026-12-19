using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    /// <summary>Plays a browser: everything waits for the next frame of this one thread.</summary>
    sealed class OneThread : SynchronizationContext, IDisposable
    {
        readonly SynchronizationContext _before = Current;
        readonly int _thread = Environment.CurrentManagedThreadId;
        List<(SendOrPostCallback, object)> _next = new();

        public OneThread()
        {
            Work.PlayAlone(true);
            SetSynchronizationContext(this);
        }

        public override void Post(SendOrPostCallback call, object state)
        {
            lock (this) _next.Add((call, state));
        }

        public void Frame()
        {
            Assert.That(Environment.CurrentManagedThreadId, Is.EqualTo(_thread));
            List<(SendOrPostCallback, object)> now;
            lock (this) (now, _next) = (_next, new());
            foreach (var (call, state) in now) call(state);
        }

        public T Finish<T>(Task<T> work, Action onFrame = null)
        {
            var clock = Stopwatch.StartNew();
            while (!work.IsCompleted)
            {
                if (clock.Elapsed > TimeSpan.FromSeconds(60)) Assert.Fail("never finished");
                Frame();
                onFrame?.Invoke();
            }
            return work.GetAwaiter().GetResult();
        }

        public void Dispose()
        {
            Work.PlayAlone(false);
            SetSynchronizationContext(_before);
        }
    }

    public class WorkTests
    {
        [Test]
        public void AloneLongWorkIsCutIntoFramesOnItsOwnThread()
        {
            using var thread = new OneThread();
            var here = Environment.CurrentManagedThreadId;
            var did = new bool[60];
            var told = new List<float>();
            var frames = 0;
            async Task<int> All()
            {
                await Work.For(did.Length, i =>
                {
                    Assert.That(Environment.CurrentManagedThreadId, Is.EqualTo(here));
                    Thread.Sleep(2);
                    did[i] = true;
                }, CancellationToken.None, told.Add);
                return await Work.Run(() => 7);
            }
            Assert.That(thread.Finish(All(), () => frames++), Is.EqualTo(7));
            Assert.That(did.All(d => d));
            Assert.That(frames, Is.InRange(5, 70));
            Assert.That(told, Is.Ordered);
            Assert.That(told[^1], Is.EqualTo(1));
        }

        [TestCase(false)]
        [TestCase(true)]
        public void WorkStopsWhenAsked(bool alone)
        {
            using var thread = alone ? new OneThread() : null;
            using var stop = new CancellationTokenSource();
            var count = 0;
            var work = Work.For(1_000_000, _ =>
            {
                Interlocked.Increment(ref count);
                Thread.Sleep(1);
            }, stop.Token);
            for (var i = 0; i < 5; i++)
            {
                thread?.Frame();
                Thread.Sleep(5);
            }
            stop.Cancel();
            var clock = Stopwatch.StartNew();
            while (!work.IsCompleted && clock.ElapsedMilliseconds < 5000)
            {
                thread?.Frame();
                Thread.Sleep(1);
            }
            Assert.That(work.IsCanceled);
            Assert.That(count, Is.LessThan(1_000_000));
        }

        [Test]
        public void TheSamePlantsGrowWithAndWithoutThreads()
        {
            var grid = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Terrain;
            var field = new HeightField(grid, 42);
            Task<ScatterMap<Plant>> Grow() => ScatterMap<Plant>.Build(new PlantScatter(grid, field, 42).Fill, field, CancellationToken.None);
            var threaded = Grow().Result;
            using var thread = new OneThread();
            var alone = thread.Finish(Grow());
            Assert.That(alone.All.Select(p => (p.X, p.Y, p.Kind)), Is.EqualTo(threaded.All.Select(p => (p.X, p.Y, p.Kind))));
            Assert.That(alone.Ground, Is.EqualTo(threaded.Ground));
        }
    }
}
