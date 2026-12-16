using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Figures;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;

namespace Srishti.Core.Tests
{
    /// <summary>The cases of apps/web/src/world3d/humans.test.ts and animals.test.ts, and what is new here.</summary>
    public class FigureTests
    {
        static ClipChoice Human(ActivityKind activity, float speed = 0, string current = null, bool injured = false, bool tired = false, long id = 2) =>
            HumanClips.Choose(activity, speed, injured, tired, id, current);

        static void Same(ClipChoice choice, string clip, float rate)
        {
            Assert.That(choice.Clip, Is.EqualTo(clip));
            Assert.That(choice.Rate, Is.EqualTo(rate).Within(1e-3));
        }

        [Test]
        public void People_walk_at_a_pace_that_matches_the_ground()
        {
            Same(Human(ActivityKind.Wander, 0.78f), "walk", 1);
            Same(Human(ActivityKind.Wander, 0.39f), "walk", 0.5f);
        }

        [Test]
        public void People_run_when_fast_fleeing_or_hunting()
        {
            foreach (var (what, speed) in new[] { (ActivityKind.Wander, 2.4f), (ActivityKind.Flee, 0.5f), (ActivityKind.Hunt, 0.5f) })
                Assert.That(Human(what, speed).Clip, Is.EqualTo("run"));
        }

        [Test]
        public void Walking_and_running_do_not_switch_back_and_forth()
        {
            Assert.That(Human(ActivityKind.Wander, 1.9f).Clip, Is.EqualTo("walk"));
            Assert.That(Human(ActivityKind.Wander, 1.9f, "run").Clip, Is.EqualTo("run"));
            Assert.That(Human(ActivityKind.Wander, 1.5f, "run").Clip, Is.EqualTo("walk"));
        }

        [Test]
        public void The_injured_limp_and_haulers_carry()
        {
            Same(Human(ActivityKind.Wander, 0.45f, injured: true), "injured", 1);
            Same(Human(ActivityKind.Store, 0.56f), "walk_carry", 1);
        }

        [Test]
        public void Every_activity_has_a_clip_that_the_model_has()
        {
            foreach (ActivityKind kind in Enum.GetValues(typeof(ActivityKind)))
                foreach (var speed in new[] { 0, 0.5f, 5 })
                {
                    Assert.That(HumanClips.All, Does.Contain(Human(kind, speed).Clip), $"{kind}");
                    foreach (Species species in Enum.GetValues(typeof(Species))) Assert.That(AnimalClips.All, Does.Contain(AnimalClips.Of(species).Choose(kind, speed, null).Clip), $"{kind}");
                }
            Assert.That(Human(ActivityKind.Sleep).Clip, Is.EqualTo("sleeping"));
            Assert.That(Human(ActivityKind.Harvest).Clip, Is.EqualTo("forage"));
            Assert.That(Human(ActivityKind.Unknown).Clip, Is.EqualTo("idle"));
            Assert.That(Human(ActivityKind.Idle, tired: true).Clip, Is.EqualTo("tired"));
        }

        [Test]
        public void Feet_do_not_slide_up_to_the_normal_speed_of_the_clock()
        {
            // About one tile a minute, a minute a second: 10 m/s at 1x and 1 m/s at 0.1x.
            var paces = new Dictionary<string, float> { ["walk"] = HumanClips.Walk, ["run"] = HumanClips.Run, ["walk_carry"] = HumanClips.WalkCarry, ["injured"] = HumanClips.Limp };
            foreach (var activity in new[] { ActivityKind.Wander, ActivityKind.Store })
                foreach (var injured in new[] { false, true })
                    for (var speed = 0.4f; speed < 10.5f; speed += 0.1f)
                    {
                        var choice = Human(activity, speed, injured: injured);
                        Assert.That(choice.Rate * paces[choice.Clip], Is.EqualTo(speed).Within(0.01f), $"{activity} {injured} {speed}");
                    }
        }

        [Test]
        public void Animals_walk_run_and_settle()
        {
            var deer = AnimalClips.Of(Species.Deer);
            Same(deer.Choose(ActivityKind.Wander, deer.Walk, null), "walk", 1);
            Assert.That(deer.Choose(ActivityKind.Flee, 0.5f, null).Clip, Is.EqualTo("run"));
            Assert.That(deer.Choose(ActivityKind.Wander, deer.Walk * 3, null).Clip, Is.EqualTo("run"));
            Assert.That(deer.Choose(ActivityKind.Wander, deer.Walk * 2.1f, "run").Clip, Is.EqualTo("run"));
            Assert.That(deer.Choose(ActivityKind.Graze, 0, null).Clip, Is.EqualTo("graze"));
            Assert.That(deer.Choose(ActivityKind.Drink, 0, null).Clip, Is.EqualTo("graze"));
            Assert.That(deer.Choose(ActivityKind.Sleep, 0, null).Clip, Is.EqualTo("sleep"));
            Assert.That(deer.Choose(ActivityKind.Follow, 0, null).Clip, Is.EqualTo("idle"));
        }

        [Test]
        public void The_young_grow_to_full_size()
        {
            Assert.That(FigureLook.HumanGrowth(0), Is.EqualTo(0.55f).Within(1e-4));
            Assert.That(FigureLook.HumanGrowth(8), Is.EqualTo(0.775f).Within(1e-4));
            Assert.That(FigureLook.HumanGrowth(30), Is.EqualTo(1));
            Assert.That(FigureLook.AnimalGrowth(Species.Deer, 0), Is.EqualTo(0.5f));
            Assert.That(FigureLook.AnimalGrowth(Species.Deer, 10), Is.EqualTo(1));
        }

        [Test]
        public void People_look_different_from_each_other_but_always_like_themselves()
        {
            var crowd = Enumerable.Range(1, 200).Select(id => FigureLook.OfHuman(id, Sex.Female, 30)).ToList();
            for (var part = 0; part < 4; part++) Assert.That(crowd.Select(l => l.Tints[part]).Distinct().Count(), Is.GreaterThan(190));
            Assert.That(crowd.Select(l => l.Size), Is.All.InRange(0.85f, 1.1f));
            Assert.That(crowd.SelectMany(l => l.Tints), Is.All.Matches<Vector3>(t => t.X > 0 && t.Y > 0 && t.Z > 0));
            Assert.That(FigureLook.OfHuman(7, Sex.Male, 30).Tints, Is.EqualTo(FigureLook.OfHuman(7, Sex.Male, 30).Tints));
            // Hair greys with age.
            Assert.That(FigureLook.OfHuman(7, Sex.Male, 80).Tints[1].Y, Is.GreaterThan(5 * FigureLook.OfHuman(7, Sex.Male, 30).Tints[1].Y));
        }

        [Test]
        public void Drawn_speed_is_how_fast_the_drawn_place_moves()
        {
            var store = new WorldStore();
            var tracks = new MoverTracks(store);
            void Send(ServerMessage m) => store.Apply(new ServerEnvelope { WorldId = "w", Message = m });
            var person = new EntityRecord { Id = 1, Position = new Position { X = 3, Y = 3 }, Body = new HumanBody() };
            Send(new SnapshotMessage { Terrain = Flat(), Status = new WorldStatus { Tick = 1, Speed = 1, BaseTicksPerSecond = 1 }, Entities = new() { person } });
            Assert.That(tracks.Velocity(1), Is.EqualTo((0f, 0f)));
            for (var tick = 2; tick < 5; tick++)
            {
                tracks.SetTime(tick * 1000);
                Send(new FrameMessage { Tick = tick, Movers = { new MoverDto { Id = 1, X = 3 + tick - 1, Y = 3 } } });
                tracks.SetTime(tick * 1000 + 100);
                tracks.TryPosition(1, out var a);
                var speed = tracks.Velocity(1);
                tracks.SetTime(tick * 1000 + 600);
                tracks.TryPosition(1, out var b);
                Assert.That((b.X - a.X) / 0.5f, Is.EqualTo(speed.East).Within(1e-3));
                Assert.That(speed.East, Is.EqualTo(1).Within(1e-3));
            }
            tracks.SetTime(6500);
            Assert.That(tracks.Velocity(1), Is.EqualTo((0f, 0f)), "it has arrived");
        }

        static TerrainGrid Flat() => new() { Width = 10, Height = 10, Tiles = new TerrainKind[100], Elevation = new float[100] };
    }
}
