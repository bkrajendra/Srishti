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
        static ClipChoice Human(ActivityKind activity, float speed = 0, bool injured = false, bool tired = false, long id = 2) =>
            HumanClips.Choose(activity, speed, injured, tired, id);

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
        public void People_run_only_when_they_flee_hunt_or_fight()
        {
            foreach (ActivityKind kind in Enum.GetValues(typeof(ActivityKind)))
                foreach (var speed in new[] { 0.5f, 2.4f, 10, 100, 1000 })
                {
                    var runs = kind is ActivityKind.Flee or ActivityKind.Hunt or ActivityKind.Defend;
                    Assert.That(Human(kind, speed).Clip == "run", Is.EqualTo(runs), $"{kind} at {speed}");
                    foreach (Species species in Enum.GetValues(typeof(Species)))
                        Assert.That(AnimalClips.Of(species).Choose(kind, speed).Clip, Is.EqualTo(runs ? "run" : "walk"), $"{species} {kind} at {speed}");
                }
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
                    foreach (Species species in Enum.GetValues(typeof(Species))) Assert.That(AnimalClips.All, Does.Contain(AnimalClips.Of(species).Choose(kind, speed).Clip), $"{kind}");
                }
            Assert.That(Human(ActivityKind.Sleep).Clip, Is.EqualTo("sleeping"));
            Assert.That(Human(ActivityKind.Harvest).Clip, Is.EqualTo("forage"));
            Assert.That(Human(ActivityKind.Unknown).Clip, Is.EqualTo("idle"));
            foreach (var doing in new[] { ActivityKind.Idle, ActivityKind.Follow })
            {
                Assert.That(Human(doing, tired: true).Clip, Is.EqualTo("idle"));
                Assert.That(Human(doing, tired: true).Rate, Is.EqualTo(HumanClips.WearyRate));
            }
        }

        static void Shows(ClipChoice choice, string clip, Prop right = Prop.None, Prop left = Prop.None, Prop head = Prop.None) =>
            Assert.That((choice.Clip, choice.Right, choice.Left, choice.Head), Is.EqualTo((clip, right, left, head)));

        static ClipChoice With(ActivityKind activity, ResourceKind? held, ResourceKind? tool = null, float speed = 0, long id = 2, bool injured = false) =>
            HumanClips.Choose(activity, speed, injured, false, id, held, tool);

        [Test]
        public void What_people_carry_is_on_the_shoulder_the_head_or_before_them()
        {
            foreach (var kind in new[] { ActivityKind.Store, ActivityKind.Build, ActivityKind.Wander, ActivityKind.Gather })
            {
                Shows(With(kind, ResourceKind.Wood, speed: 0.5f), "carry_wood", right: Prop.Logs);
                Shows(With(kind, ResourceKind.Stone, speed: 0.5f), "carry_head", head: Prop.Stone);
                Shows(With(kind, ResourceKind.Clay, speed: 0.5f), "carry_head", head: Prop.Clay);
                Shows(With(kind, ResourceKind.Pot, speed: 0.5f), "carry_head", head: Prop.Pot);
                Shows(With(kind, ResourceKind.Water, speed: 0.5f), "carry_head", head: Prop.Pot);
                Shows(With(kind, ResourceKind.Berries, speed: 0.5f), "walk_carry", right: Prop.Bundle);
            }
            Shows(With(ActivityKind.Idle, ResourceKind.Wood), "carry_wood_idle", right: Prop.Logs);
            Shows(With(ActivityKind.Idle, ResourceKind.Stone), "carry_head_idle", head: Prop.Stone);
            // Nobody runs or limps with a load.
            Shows(With(ActivityKind.Flee, ResourceKind.Stone, speed: 2), "run");
            Shows(With(ActivityKind.Store, ResourceKind.Stone, speed: 0.4f, injured: true), "injured");
        }

        [Test]
        public void Work_is_done_with_the_tool_they_have()
        {
            Shows(With(ActivityKind.Gather, ResourceKind.Wood, ResourceKind.StoneAxe), "chop", right: Prop.StoneAxe);
            Shows(With(ActivityKind.Gather, ResourceKind.Wood, ResourceKind.CopperAxe), "chop", right: Prop.CopperAxe);
            Shows(With(ActivityKind.Gather, ResourceKind.Wood), "pick_up", right: Prop.Logs);
            Shows(With(ActivityKind.Gather, ResourceKind.Stone), "pick_up", right: Prop.Stone);
            Shows(With(ActivityKind.Store, ResourceKind.Clay), "pick_up", right: Prop.Clay);
            Shows(With(ActivityKind.Harvest, ResourceKind.Berries, ResourceKind.DiggingStick), "dig", right: Prop.DiggingStick);
            Shows(With(ActivityKind.Forage, ResourceKind.Berries), "gather", left: Prop.Berries);
            Shows(With(ActivityKind.Gather, ResourceKind.Fibre), "gather", left: Prop.Fibre);
            Shows(With(ActivityKind.Build, null), "build", right: Prop.Hammerstone, left: Prop.Pole);
            Shows(With(ActivityKind.Build, null, ResourceKind.StoneAxe, id: 3), "chop", right: Prop.StoneAxe);
            Shows(With(ActivityKind.Hunt, null, ResourceKind.StoneTool), "hunt_ready", right: Prop.StoneTool);
            Shows(With(ActivityKind.Hunt, null, ResourceKind.StoneTool, speed: 2), "run", right: Prop.StoneTool);
            // On the way to work the tool is in the hand, unless the hands are full.
            Shows(With(ActivityKind.Gather, null, ResourceKind.StoneAxe, speed: 0.5f), "walk", right: Prop.StoneAxe);
            Shows(With(ActivityKind.Gather, ResourceKind.Wood, ResourceKind.StoneAxe, speed: 0.5f), "carry_wood", right: Prop.Logs);
        }

        [Test]
        public void What_is_made_is_in_the_hands_of_its_maker()
        {
            Shows(With(ActivityKind.Craft, null, ResourceKind.StoneTool), "knap", right: Prop.Hammerstone, left: Prop.Core);
            Shows(With(ActivityKind.Craft, null, ResourceKind.StoneAxe), "knap", right: Prop.Hammerstone, left: Prop.StoneAxe);
            Shows(With(ActivityKind.Craft, null, ResourceKind.DiggingStick), "craft", right: Prop.StoneTool, left: Prop.DiggingStick);
            Shows(With(ActivityKind.Craft, null, ResourceKind.Cord), "craft", left: Prop.Cord);
            Shows(With(ActivityKind.Craft, null, ResourceKind.Pot), "craft", left: Prop.Pot);
            // What has a haft lies over the lap rather than before the face.
            foreach (var made in new[] { ResourceKind.StoneAxe, ResourceKind.CopperAxe, ResourceKind.DiggingStick }) Assert.That(With(ActivityKind.Craft, null, made).Across, $"{made}");
            Assert.That(With(ActivityKind.Craft, null, ResourceKind.Pot).Across, Is.False);
            // It is not there yet while they walk to where they make it.
            Shows(With(ActivityKind.Craft, null, ResourceKind.StoneAxe, speed: 0.5f), "walk");
        }

        [Test]
        public void Hosts_that_say_nothing_of_things_show_none()
        {
            foreach (ActivityKind kind in Enum.GetValues(typeof(ActivityKind)))
                foreach (var speed in new[] { 0, 0.5f })
                {
                    if (kind == ActivityKind.Build && speed == 0) continue;
                    var choice = With(kind, null, speed: speed);
                    Assert.That((choice.Right, choice.Left, choice.Head), Is.EqualTo((Prop.None, Prop.None, Prop.None)), $"{kind}");
                }
            Shows(With(ActivityKind.Store, null, speed: 0.5f), "walk_carry");
        }

        [Test]
        public void Every_thing_and_tool_leads_to_a_clip_that_the_model_has()
        {
            var kinds = Enum.GetValues(typeof(ResourceKind)).Cast<ResourceKind?>().Append(null).ToList();
            foreach (ActivityKind activity in Enum.GetValues(typeof(ActivityKind)))
                foreach (var held in kinds)
                    foreach (var tool in kinds)
                        foreach (var speed in new[] { 0, 0.5f, 50 })
                            Assert.That(HumanClips.All, Does.Contain(With(activity, held, tool, speed).Clip), $"{activity} {held} {tool}");
            Assert.That(HumanClips.Gaits, Is.SubsetOf(HumanClips.All));
        }

        [Test]
        public void Feet_hold_the_ground_up_to_a_brisk_pace()
        {
            // A tenth of the clock's normal speed is about 1 m/s.
            for (var speed = 0.4f; speed < HumanClips.Walk * TimeLapse.BriskWalk; speed += 0.05f)
                Assert.That(Human(ActivityKind.Wander, speed).Rate * HumanClips.Walk, Is.EqualTo(speed).Within(0.01f), $"{speed}");
            for (var speed = 1.7f; speed < HumanClips.Run * TimeLapse.BriskRun; speed += 0.05f)
                Assert.That(Human(ActivityKind.Flee, speed).Rate * HumanClips.Run, Is.EqualTo(speed).Within(0.01f), $"{speed}");
            Same(Human(ActivityKind.Wander, 1), "walk", 1 / 0.78f);
        }

        [Test]
        public void At_the_normal_clock_everyone_walks_briskly_and_glides()
        {
            Same(Human(ActivityKind.Wander, 10), "walk", TimeLapse.BriskWalk);
            Same(Human(ActivityKind.Store, 10), "walk_carry", TimeLapse.BriskWalk);
            Same(Human(ActivityKind.Wander, 10, injured: true), "injured", 1.6f);
            Same(Human(ActivityKind.Flee, 10), "run", TimeLapse.BriskRun);
            Same(AnimalClips.Of(Species.Deer).Choose(ActivityKind.Wander, 10), "walk", TimeLapse.BriskWalk);
        }

        [Test]
        public void Legs_never_go_faster_than_a_brisk_pace_and_calm_down_at_a_fast_clock()
        {
            foreach (ActivityKind kind in Enum.GetValues(typeof(ActivityKind)))
            {
                var before = Human(kind, 0.1f).Rate;
                for (var speed = 0.1f; speed < 2000; speed *= 1.1f)
                {
                    var rate = Human(kind, speed).Rate;
                    Assert.That(rate, Is.LessThanOrEqualTo(TimeLapse.BriskWalk + 1e-4f));
                    // Nothing jumps from one pace to another.
                    Assert.That(Math.Abs(rate - before), Is.LessThan(0.25f), $"{kind} at {speed}");
                    before = rate;
                    foreach (Species species in Enum.GetValues(typeof(Species)))
                        Assert.That(AnimalClips.Of(species).Choose(kind, speed).Rate, Is.LessThanOrEqualTo(TimeLapse.BriskWalk + 1e-4f));
                }
            }
            Same(Human(ActivityKind.Wander, 100), "walk", 1);
            Same(Human(ActivityKind.Flee, 100), "run", 1);
        }

        [Test]
        public void Animals_walk_run_and_settle()
        {
            var deer = AnimalClips.Of(Species.Deer);
            Same(deer.Choose(ActivityKind.Wander, deer.Walk), "walk", 1);
            Assert.That(deer.Choose(ActivityKind.Flee, 0.5f).Clip, Is.EqualTo("run"));
            Assert.That(deer.Choose(ActivityKind.Graze, 0).Clip, Is.EqualTo("graze"));
            Assert.That(deer.Choose(ActivityKind.Drink, 0).Clip, Is.EqualTo("graze"));
            Assert.That(deer.Choose(ActivityKind.Sleep, 0).Clip, Is.EqualTo("sleep"));
            Assert.That(deer.Choose(ActivityKind.Follow, 0).Clip, Is.EqualTo("idle"));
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
        public void Men_and_women_have_bodies_of_their_own()
        {
            Assert.That(Outfits.Body(Sex.Female), Is.EqualTo("HumanFemale"));
            Assert.That(Outfits.Body(Sex.Male), Is.EqualTo("HumanMale"));
            Assert.That(Outfits.Body(Sex.Unknown), Is.EqualTo("HumanMale"));
            Assert.That(Outfits.StoneAge.Looks(Sex.Unknown), Is.EqualTo(Outfits.StoneAge.Looks(Sex.Male)));
        }

        [Test]
        public void Everyone_wears_one_look_for_life_and_every_look_is_worn()
        {
            foreach (var set in Outfits.All)
                foreach (var sex in new[] { Sex.Unknown, Sex.Male, Sex.Female })
                {
                    var worn = Enumerable.Range(1, 300).Select(id => Outfits.LookOf(id, sex, set)).ToList();
                    Assert.That(worn.Distinct().OrderBy(x => x), Is.EqualTo(Enumerable.Range(0, set.Looks(sex))));
                    Assert.That(Outfits.LookOf(7, sex, set), Is.EqualTo(worn[6]));
                    Assert.That(Outfits.Prefabs(sex), Does.Contain(Outfits.Prefab(sex, set, worn[6])));
                }
        }

        [Test]
        public void The_looks_are_those_that_are_modelled()
        {
            var folder = new System.IO.DirectoryInfo(TestContext.CurrentContext.TestDirectory);
            while (folder != null && !System.IO.Directory.Exists(System.IO.Path.Combine(folder.FullName, "assets", "blender"))) folder = folder.Parent;
            Assert.That(folder, Is.Not.Null, "the repository");
            var made = Newtonsoft.Json.Linq.JObject.Parse(System.IO.File.ReadAllText(System.IO.Path.Combine(folder.FullName, "assets", "blender", "human-mpfb", "outfits.json")));
            Assert.That(made.Properties().Select(p => p.Name), Is.EqualTo(Outfits.All.Select(s => s.Name)));
            foreach (var set in Outfits.All)
            {
                Assert.That(made[set.Name]["Male"].Count(), Is.EqualTo(set.MaleLooks));
                Assert.That(made[set.Name]["Female"].Count(), Is.EqualTo(set.FemaleLooks));
            }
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
