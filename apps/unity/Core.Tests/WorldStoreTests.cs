using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Protocol;
using Srishti.Core.World;

namespace Srishti.Core.Tests
{
    public class WorldStoreTests
    {
        /// <summary>The recording ends with a fresh snapshot of the paused world: what the frames built must agree with it.</summary>
        [Test]
        public void ReplayedFramesMatchAFreshSnapshot()
        {
            var messages = Fixtures.Messages("replay.json");
            var replayed = new WorldStore();
            foreach (var m in messages.Take(messages.Count - 1)) replayed.Apply(m);
            var fresh = new WorldStore();
            fresh.Apply(messages[messages.Count - 1]);

            // The run must have changed the world, or agreeing proves nothing.
            var before = ((SnapshotMessage)messages[0].Message).Entities.Select(e => e.Id).ToHashSet();
            Assert.That(before.SetEquals(fresh.Entities.Keys), Is.False);

            Assert.That(replayed.Tick, Is.EqualTo(fresh.Tick));
            Assert.That(replayed.Entities.Keys, Is.EquivalentTo(fresh.Entities.Keys));
            Assert.Multiple(() =>
            {
                foreach (var want in fresh.Entities.Values)
                {
                    var got = replayed.Entities[want.Id];
                    var who = fresh.Describe(want.Id);
                    Assert.That(replayed.Describe(want.Id), Is.EqualTo(who));
                    // Frames carry positions to 0.01 tiles and resource levels to 0.1 units.
                    Assert.That(got.X, Is.EqualTo(want.X).Within(0.006f), who);
                    Assert.That(got.Y, Is.EqualTo(want.Y).Within(0.006f), who);
                    Assert.That(got.Quantity, Is.EqualTo(want.Quantity).Within(0.051f), who);
                    Assert.That(got.Activity, Is.EqualTo(want.Activity), who);
                    Assert.That(got.Target.HasValue, Is.EqualTo(want.Target.HasValue), who);
                    if (got.Target is Position a && want.Target is Position b)
                    {
                        Assert.That(a.X, Is.EqualTo(b.X).Within(0.006f), who);
                        Assert.That(a.Y, Is.EqualTo(b.Y).Within(0.006f), who);
                    }
                    // Wear, stock and growth are not streamed, so they may lag behind.
                    if (want.Record.Body is StructureBody building)
                    {
                        var held = (StructureBody)got.Record.Body;
                        Assert.That((held.Kind, held.Complete, held.Founder), Is.EqualTo((building.Kind, building.Complete, building.Founder)), who);
                    }
                }
            });
        }

        [Test]
        public void NotificationsRebuildTheSameSetOfEntities()
        {
            var store = new WorldStore();
            var seen = new HashSet<long>();
            store.SnapshotApplied += () => seen = store.Entities.Keys.ToHashSet();
            store.Spawned += e => Assert.That(seen.Add(e.Id), "spawned twice");
            store.Reshaped += e => Assert.That(seen, Does.Contain(e.Id));
            store.Despawned += e => Assert.That(seen.Remove(e.Id), "despawned but never seen");
            foreach (var m in Fixtures.Messages("replay.json"))
            {
                store.Apply(m);
                Assert.That(seen.SetEquals(store.Entities.Keys));
            }
        }

        [Test]
        public void NothingAppliesBeforeASnapshot()
        {
            var store = new WorldStore();
            foreach (var m in Fixtures.Messages("replay.json").Skip(1).TakeWhile(m => !(m.Message is SnapshotMessage))) store.Apply(m);
            Assert.That(store.HasWorld, Is.False);
            Assert.That(store.Entities, Is.Empty);
            Assert.That(store.RecentEvents, Is.Empty);
        }

        [Test]
        public void AMoverMissingFromAFrameStaysWhereItIs()
        {
            var store = Small();
            store.Apply(Frame(11, new MoverDto { Id = 1, X = 5, Y = 6, Tx = 7, Ty = 8, A = ActivityKind.Drink }));
            store.Apply(Frame(12));
            var person = store.Entities[1];
            Assert.That((person.X, person.Y, person.Activity), Is.EqualTo((5f, 6f, ActivityKind.Drink)));
            Assert.That(person.Target?.X, Is.EqualTo(7));

            store.Apply(Frame(13, new MoverDto { Id = 1, X = 7, Y = 8 }));
            Assert.That(person.Target, Is.Null);
            Assert.That(person.Activity, Is.EqualTo(ActivityKind.Drink), "a host that sends no activity leaves it alone");
        }

        [Test]
        public void FramesSayWhetherTheWorldTicked()
        {
            var store = Small();
            var ticked = new List<bool>();
            store.FrameApplied += (_, t) => ticked.Add(t);
            store.Apply(Frame(10));
            store.Apply(Frame(11));
            store.Apply(Frame(11));
            store.Apply(Frame(9));
            Assert.That(ticked, Is.EqualTo(new[] { false, true, false }), "the frame older than the snapshot is dropped");
            Assert.That(store.Tick, Is.EqualTo(11));
        }

        [Test]
        public void SpawnedReplacesAHeldCopy()
        {
            var store = Small();
            var calls = new List<string>();
            store.Spawned += e => calls.Add($"spawned {store.Describe(e.Id)}");
            store.Reshaped += e => calls.Add($"reshaped {store.Describe(e.Id)}");
            store.Despawned += e => calls.Add($"despawned {store.Describe(e.Id)}");
            var frame = Frame(11);
            ((FrameMessage)frame.Message).Spawned.Add(Hut(2, 0.5f));
            store.Apply(frame);
            frame = Frame(12);
            ((FrameMessage)frame.Message).Spawned.Add(Hut(2, 1));
            store.Apply(frame);
            Assert.That(((StructureBody)store.Entities[2].Record.Body).Progress, Is.EqualTo(1));
            frame = Frame(13);
            ((FrameMessage)frame.Message).Despawned.AddRange(new long[] { 2, 99 });
            store.Apply(frame);
            Assert.That(calls, Is.EqualTo(new[] { "spawned lean to #2", "reshaped lean to #2", "despawned lean to #2" }));
        }

        [Test]
        public void AnAnswerAboutABuildingIsTakenInUnlessItIsOld()
        {
            var store = Small();
            var reshaped = 0;
            store.Reshaped += _ => reshaped++;
            StructureBody Held() => (StructureBody)store.Entities[2].Record.Body;
            store.Refresh(Hut(2, 0.3f));
            Assert.That(store.Entities.ContainsKey(2), Is.False, "gone by now");
            var frame = Frame(11);
            ((FrameMessage)frame.Message).Spawned.Add(Hut(2, 0));
            store.Apply(frame);
            store.Refresh(Hut(2, 0.5f));
            Assert.That((Held().Progress, reshaped), Is.EqualTo((0.5f, 1)));

            var done = Hut(2, 1);
            ((StructureBody)done.Body).Complete = true;
            store.Refresh(done);
            store.Refresh(Hut(2, 0.9f));
            Assert.That((Held().Complete, reshaped), Is.EqualTo((true, 2)), "it was finished before the answer came");
            store.Refresh(new EntityRecord { Id = 1, Body = new HumanBody() });
            Assert.That(reshaped, Is.EqualTo(2));
        }

        [Test]
        public void EventsAreKeptUpToALimitAndClearedForAnotherWorld()
        {
            var store = Small();
            for (var i = 0; i < WorldStore.MaxEvents + 5; i++)
                store.Apply(new ServerEnvelope { Message = new EventMessage { Event = new MaturedEvent { Seq = i } } });
            Assert.That(store.RecentEvents, Has.Count.EqualTo(WorldStore.MaxEvents));
            Assert.That(store.RecentEvents.First().Seq, Is.EqualTo(5));

            store.Apply(Snapshot("w"));
            Assert.That(store.RecentEvents, Is.Not.Empty, "a resync keeps the feed");
            store.Apply(Snapshot("other"));
            Assert.That(store.RecentEvents, Is.Empty);
        }

        static WorldStore Small()
        {
            var store = new WorldStore();
            store.Apply(Snapshot("w"));
            return store;
        }

        static ServerEnvelope Snapshot(string world) => new()
        {
            WorldId = world,
            Message = new SnapshotMessage
            {
                Status = new WorldStatus { Tick = 10 },
                Terrain = new TerrainGrid { Width = 1, Height = 1, Tiles = new[] { TerrainKind.Grass }, Elevation = new[] { 0f } },
                Entities = new List<EntityRecord> { new() { Id = 1, Body = new HumanBody { Name = "Ama" } } },
            },
        };

        static ServerEnvelope Frame(long tick, params MoverDto[] movers) =>
            new() { Message = new FrameMessage { Tick = tick, Movers = movers.ToList() } };

        static EntityRecord Hut(long id, float progress) =>
            new() { Id = id, Body = new StructureBody { Kind = "lean_to", Progress = progress } };
    }
}
