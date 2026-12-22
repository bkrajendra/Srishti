using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;

namespace Srishti.Core.Tests
{
    /// <summary>The same cases as apps/web/src/world3d/interp.test.ts.</summary>
    public class FrameClockTests
    {
        static float Lerp(float a, float b, float t) => a + (b - a) * t;

        static List<float> Simulate(float[] positions, double frame, double sampleAt)
        {
            var clock = new FrameClock(frame);
            float from = positions[0], to = from;
            var drawn = new List<float>();
            for (var i = 0; i < positions.Length; i++)
            {
                var now = 1000 + i * frame;
                from = Lerp(from, to, clock.Frame(now));
                to = positions[i];
                drawn.Add(Lerp(from, to, clock.Progress(now + frame * sampleAt)));
            }
            return drawn;
        }

        [Test]
        public void Starts_at_the_target_before_any_frame() => Assert.That(new FrameClock().Progress(5000), Is.EqualTo(1));

        [Test]
        public void Restarts_each_slide_from_where_the_mover_is_drawn()
        {
            var drawn = Simulate(new float[] { 0, 1, 2, 3, 4, 5 }, 250, 0.5);
            for (var i = 2; i < drawn.Count; i++)
            {
                Assert.That(drawn[i], Is.GreaterThan(i - 1));
                Assert.That(drawn[i], Is.LessThanOrEqualTo(i));
            }
        }

        [Test]
        public void Moves_forward_for_a_walker_that_never_turns_back() =>
            Assert.That(Simulate(new float[] { 0, 1, 2, 3, 4, 5, 6, 7 }, 250, 0.25), Is.Ordered);

        [Test]
        public void Adapts_to_the_observed_frame_gap()
        {
            var clock = new FrameClock(250);
            for (var i = 0; i < 40; i++) clock.Frame(i * 500);
            Assert.That(clock.Progress(39 * 500 + 250), Is.EqualTo(0.5).Within(0.05));
        }

        [Test]
        public void Spans_the_tick_when_the_host_ticks_slower_than_it_sends_frames()
        {
            var clock = new FrameClock(250);
            clock.SetTickRate(1);
            clock.Frame(1000);
            Assert.That(clock.Progress(1250), Is.EqualTo(0.25).Within(1e-4));
            Assert.That(clock.Progress(1500), Is.EqualTo(0.5).Within(1e-4));
        }

        [Test]
        public void Falls_back_to_the_frame_gap_when_ticks_are_faster_or_unbounded()
        {
            var clock = new FrameClock(250);
            clock.SetTickRate(100);
            Assert.That(clock.Interval, Is.EqualTo(250));
            clock.SetTickRate(null);
            Assert.That(clock.Interval, Is.EqualTo(250));
        }

        [Test]
        public void Reset_shows_the_snapshot_until_the_next_frame()
        {
            var clock = new FrameClock();
            clock.Frame(100);
            clock.Reset();
            Assert.That(clock.Progress(150), Is.EqualTo(1));
        }
    }

    public class MoverTracksTests
    {
        [Test]
        public void Everyone_in_a_recorded_run_has_a_track_that_ends_where_the_host_says()
        {
            var store = new WorldStore();
            var tracks = new MoverTracks(store);
            double now = 1000;
            foreach (var message in Fixtures.Messages("replay.json"))
            {
                tracks.SetTime(now += 100);
                store.Apply(message);
                Assert.That(tracks.Ids, Is.EquivalentTo(store.Entities.Values.Where(e => e.IsMover).Select(e => e.Id)));
            }
            Assert.That(tracks.Ids, Is.Not.Empty);
            tracks.SetTime(now + 60_000);
            foreach (var entity in store.Entities.Values)
            {
                Assert.That(tracks.TryPosition(entity.Id, out var p), Is.EqualTo(entity.IsMover));
                // Those asleep in a shelter are drawn in it, not beside it.
                if (!entity.IsMover || tracks.Beds.Of(entity.Id) != null) continue;
                Assert.That(p.X, Is.EqualTo(entity.X).Within(1e-4));
                Assert.That(p.Y, Is.EqualTo(entity.Y).Within(1e-4));
            }
        }

        [Test]
        public void Slides_short_steps_and_places_long_jumps()
        {
            var store = new WorldStore();
            var tracks = new MoverTracks(store);
            tracks.SetTime(0);
            store.Apply(Fixtures.Messages("replay.json").First(m => m.Message is SnapshotMessage));
            var id = tracks.Ids.First(i => store.Entities[i].Activity != ActivityKind.Sleep);
            tracks.TryPosition(id, out var start);

            void Frame(double at, float x)
            {
                tracks.SetTime(at);
                var frame = new FrameMessage { Tick = store.Tick + 1 };
                frame.Movers.Add(new MoverDto { Id = id, X = x, Y = start.Y });
                store.Apply(new ServerEnvelope { WorldId = store.WorldId, Message = frame });
            }
            Frame(1000, start.X + 1);
            tracks.TryPosition(id, out var p);
            Assert.That(p.X, Is.EqualTo(start.X).Within(1e-4));
            tracks.SetTime(100_000);
            tracks.TryPosition(id, out p);
            Assert.That(p.X, Is.EqualTo(start.X + 1).Within(1e-4));
            Frame(100_000, start.X + 2 + MoverTracks.MaxSlide);
            tracks.TryPosition(id, out p);
            Assert.That(p.X, Is.EqualTo(start.X + 2 + MoverTracks.MaxSlide).Within(1e-4));
        }
    }

    public class CameraTests
    {
        static readonly Func<float, float, float> Flat = (x, z) => 10;
        HeightField _field;
        float _size;

        [OneTimeSetUp]
        public void Load()
        {
            var grid = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Terrain;
            _field = new HeightField(grid, 42);
            _size = TileSpace.ToMetres(grid.Width);
        }

        float Ground(float x, float z) => _field.SurfaceAt(TileSpace.ToTiles(x), TileSpace.ToTiles(z));

        [Test]
        public void The_surface_is_the_water_on_water_and_the_ground_on_land()
        {
            for (var y = 0.5f; y < _field.Height; y++)
                for (var x = 0.5f; x < _field.Width; x++)
                    if (_field.Water.IsWater((int)x, (int)y))
                        Assert.That(_field.SurfaceAt(x, y), Is.GreaterThan(_field.At(x, y) + 0.5f));
                    else
                        Assert.That(_field.SurfaceAt(x, y), Is.EqualTo(_field.At(x, y)));
        }

        [Test]
        public void The_map_camera_stays_above_real_hills_wherever_it_goes()
        {
            var rig = new OverviewRig(_size, _size, Ground);
            var random = new Random(1);
            for (var i = 0; i < 400; i++)
            {
                rig.MoveTo((float)random.NextDouble() * _size, (float)random.NextDouble() * _size);
                rig.Turn((float)random.NextDouble() * 360, (float)random.NextDouble() * 120 - 80);
                rig.Zoom((float)Math.Pow(10, random.NextDouble() * 2 - 1.3));
                for (var step = 0; step < 4; step++)
                {
                    var eye = rig.Advance(0.05f).Eye;
                    Assert.That(eye.Y, Is.GreaterThanOrEqualTo(Ground(eye.X, eye.Z) + 11.9f));
                }
            }
        }

        [Test]
        public void The_ground_camera_stays_above_real_hills_walking_and_trailing()
        {
            var rig = new GroundRig(_size, _size, Ground);
            rig.Enter(_size / 2, _size / 2, 0);
            var random = new Random(2);
            for (var i = 0; i < 3000; i++)
            {
                if (i % 500 < 250)
                {
                    rig.LetGo();
                    rig.Walk(0, 1.5f);
                }
                else rig.Trail(rig.X + 0.2f, rig.Z + 0.1f);
                rig.Turn((float)random.NextDouble() * 10 - 4, (float)random.NextDouble() * 10 - 5);
                var eye = rig.Advance(1 / 60f).Eye;
                Assert.That(eye.Y, Is.GreaterThanOrEqualTo(Ground(eye.X, eye.Z) + 0.45f));
            }
        }

        [Test]
        public void A_ridge_in_between_lifts_the_camera_until_it_sees_over()
        {
            // A wall 40 m high, 30 to 40 m south of the target.
            float Ridge(float x, float z) => z > 60 && z < 70 ? 40 : 0;
            var pose = Boom.Place(new Vector3(100, 0, 100), 0, 10, 100, Ridge, 5);
            for (var i = 0; i <= 200; i++)
            {
                var p = Vector3.Lerp(pose.LookAt, pose.Eye, i / 200f);
                Assert.That(p.Y, Is.GreaterThanOrEqualTo(Ridge(p.X, p.Z) - 5f), $"at {p}");
            }
            Assert.That(Boom.Place(new Vector3(100, 10, 100), 0, 30, 100, Flat, 5).Eye.Y, Is.EqualTo(60).Within(0.01));
        }

        [Test]
        public void Yaw_zero_looks_north_and_ninety_east()
        {
            var north = Boom.Place(Vector3.Zero, 0, 20, 50, (x, z) => 0, 1);
            Assert.That(north.LookAt.Z, Is.GreaterThan(north.Eye.Z + 40));
            var east = Boom.Place(Vector3.Zero, 90, 20, 50, (x, z) => 0, 1);
            Assert.That(east.LookAt.X, Is.GreaterThan(east.Eye.X + 40));
        }

        [Test]
        public void Panning_goes_the_way_the_camera_faces_and_stops_at_the_edge()
        {
            var rig = new OverviewRig(1000, 1000, Flat);
            rig.MoveTo(500, 500);
            rig.Face(90);
            rig.Pan(0, 100);
            Assert.That(rig.FocusX, Is.EqualTo(600).Within(0.01));
            rig.Pan(100, 0);
            Assert.That(rig.FocusZ, Is.EqualTo(400).Within(0.01));
            rig.Pan(0, 5000);
            Assert.That(rig.FocusX, Is.EqualTo(1000));
        }

        [Test]
        public void Zooming_keeps_to_its_limits_and_goes_towards_the_place_pointed_at()
        {
            var rig = new OverviewRig(1000, 1000, Flat);
            rig.MoveTo(500, 500);
            rig.Zoom(0.5f, new Vector3(700, 10, 500));
            Assert.That(rig.FocusX, Is.EqualTo(600).Within(0.01));
            rig.Zoom(0.0001f);
            Assert.That(rig.Distance, Is.EqualTo(OverviewRig.NearestMetres));
            rig.Zoom(100000);
            Assert.That(rig.Distance, Is.EqualTo(rig.FarthestMetres));
            rig.CentreOn(10, 10);
            Assert.That(rig.Distance, Is.EqualTo(160));
        }

        [Test]
        public void Gliding_takes_the_same_time_at_any_frame_rate()
        {
            CameraPose After(int steps)
            {
                var rig = new OverviewRig(1000, 1000, Flat);
                rig.CentreOn(100, 900);
                var pose = default(CameraPose);
                for (var i = 0; i < steps; i++) pose = rig.Advance(0.3f / steps);
                return pose;
            }
            Assert.That(Vector3.Distance(After(10).Eye, After(60).Eye), Is.LessThan(1));
        }

        [Test]
        public void Whoever_is_trailed_stands_above_the_middle_while_a_sheet_covers_the_lower_half()
        {
            // Degrees from the middle of the view up to this height on them.
            double Up(bool overSheet, float height)
            {
                var rig = new GroundRig(1000, 1000, Flat) { OverSheet = overSheet };
                rig.Enter(500, 500, 0);
                rig.Trail(500, 500);
                var pose = default(CameraPose);
                for (var i = 0; i < 100; i++) pose = rig.Advance(0.05f);
                double Angle(Vector3 at) => Math.Atan2(at.Y - pose.Eye.Y, at.Z - pose.Eye.Z) * 180 / Math.PI;
                return Angle(new Vector3(500, 10 + height, 500)) - Angle(pose.LookAt);
            }
            Assert.That(Up(false, 0), Is.LessThan(-10));
            Assert.That(Up(true, 0), Is.GreaterThan(-2));
            Assert.That(Up(true, 1.8f), Is.InRange(10, 24));
        }

        [Test]
        public void Letting_go_walks_on_from_behind_the_one_trailed()
        {
            var rig = new GroundRig(1000, 1000, Flat);
            rig.Enter(500, 500, 0);
            rig.Trail(500, 500);
            for (var i = 0; i < 100; i++) rig.Advance(0.05f);
            rig.LetGo();
            Assert.That(rig.Z, Is.EqualTo(494).Within(0.01));
            Assert.That(rig.Advance(1).Eye.Y, Is.EqualTo(10 + GroundRig.EyeHeight).Within(0.2));
        }
    }

    public class ViewAreaTests
    {
        [Test]
        public void Covers_the_ground_under_a_camera_looking_down()
        {
            var corners = new List<Vector3>();
            foreach (var x in new[] { -0.5f, 0.5f })
                foreach (var z in new[] { -0.3f, 0.3f })
                    corners.Add(Vector3.Normalize(new Vector3(x, -1, z)));
            var area = ViewArea.Of(new Vector3(500, 100, 500), corners, 0, 100, 100);
            Assert.That(area.X0, Is.EqualTo(45).Within(0.01));
            Assert.That(area.X1, Is.EqualTo(55).Within(0.01));
            Assert.That(area.Y0, Is.EqualTo(47).Within(0.01));
            Assert.That(area.Y1, Is.EqualTo(53).Within(0.01));
        }

        [Test]
        public void Reaches_the_horizon_as_far_as_figures_can_be_seen_but_not_off_the_map()
        {
            var ahead = new[] { Vector3.UnitZ, Vector3.Normalize(new Vector3(0.4f, 0.1f, 1)) };
            var eye = new Vector3(1000, 2, 1000);
            var area = ViewArea.Of(eye, ahead, 0, 304, 304);
            Assert.That(area.Y0, Is.EqualTo(100).Within(0.01));
            Assert.That(area.Y1, Is.GreaterThan(215));
            Assert.That(ViewArea.Of(eye, ahead, 0, 150, 150).Y1, Is.EqualTo(150));
        }

        [Test]
        public void Only_real_changes_are_worth_reporting()
        {
            var area = new ViewArea(0, 0, 100, 100);
            Assert.That(new ViewArea(5, 5, 105, 105).DiffersFrom(area), Is.False);
            Assert.That(new ViewArea(20, 0, 120, 100).DiffersFrom(area));
            Assert.That(new ViewArea(40, 40, 60, 60).DiffersFrom(area));
        }
    }

    public class PickerTests
    {
        static PickCandidate At(long id, float x, int rank = 0, float depth = 10) =>
            new PickCandidate { Pick = Pick.Entity(id), X = x, Size = 2, Depth = depth, Rank = rank };

        static Pick Choose(Func<PickCandidate, bool> visible, params PickCandidate[] all) => Picker.Choose(all.ToList(), 0, 0, 20, visible);

        [Test]
        public void Takes_the_nearest_within_reach()
        {
            Assert.That(Choose(null, At(1, 30), At(2, 12), At(3, -18)), Is.EqualTo(Pick.Entity(2)));
            Assert.That(Choose(null, At(1, 200)), Is.EqualTo(Pick.None));
        }

        [Test]
        public void Someone_beside_a_building_wins_and_the_one_in_front_wins_a_tie()
        {
            Assert.That(Choose(null, At(1, 0, rank: 1), At(2, 8)), Is.EqualTo(Pick.Entity(2)));
            Assert.That(Choose(null, At(1, 0, rank: 1), At(2, 18)), Is.EqualTo(Pick.Entity(1)));
            Assert.That(Choose(null, At(1, 1, depth: 50), At(2, 0, depth: 20)), Is.EqualTo(Pick.Entity(2)));
        }

        [Test]
        public void Passes_over_what_is_behind_a_hill()
        {
            Assert.That(Choose(c => c.Pick.Id != 1, At(1, 0), At(2, 10)), Is.EqualTo(Pick.Entity(2)));
            Assert.That(Choose(c => false, At(1, 0)), Is.EqualTo(Pick.None));
        }

        [Test]
        public void A_settlement_and_an_entity_with_the_same_number_differ() =>
            Assert.That(Pick.Settlement(1), Is.Not.EqualTo(Pick.Entity(1)));

        [TestCase(1f, HealthBand.Well)]
        [TestCase(0.6f, HealthBand.Well)]
        [TestCase(0.59f, HealthBand.Weak)]
        [TestCase(0.3f, HealthBand.Weak)]
        [TestCase(0.29f, HealthBand.Poor)]
        public void Health_falls_into_the_webs_bands(float health, HealthBand band) => Assert.That(HealthBands.Of(health), Is.EqualTo(band));

        [Test]
        public void One_who_arrives_hangs_over_the_place_and_comes_down_gently()
        {
            var rig = new GroundRig(1000, 1000, (_, _) => 20);
            rig.Hover(300, 400, 90, 3, 4.5f);
            Assert.That(rig.Advance(0.5f).Eye.Y, Is.EqualTo(20 + GroundRig.EyeHeight + 4.5f).Within(0.01f));
            rig.Settle(2);
            float before = float.MaxValue, fastest = 0;
            for (var i = 0; i < 40; i++)
            {
                var y = rig.Advance(0.05f).Eye.Y;
                Assert.That(y, Is.LessThanOrEqualTo(before + 0.001f));
                if (i > 0) fastest = Math.Max(fastest, (before - y) / 0.05f);
                before = y;
            }
            Assert.That(before, Is.EqualTo(20 + GroundRig.EyeHeight).Within(0.01f));
            Assert.That(fastest, Is.LessThan(8));
            rig.Enter(1, 1, 0);
            Assert.That(rig.Advance(0.1f).Eye.Y, Is.EqualTo(20 + GroundRig.EyeHeight).Within(0.01f));
        }

        [Test]
        public void Framing_a_settlement_goes_out_as_well_as_in()
        {
            var rig = new OverviewRig(3000, 3000, (_, _) => 10);
            rig.CentreOn(500, 500);
            rig.Frame(1500, 1500, 800);
            Assert.That(rig.Distance, Is.EqualTo(1280).Within(1));
            rig.WholeWorld();
            rig.Frame(1500, 1500, 300);
            Assert.That(rig.Distance, Is.EqualTo(480).Within(1));
            Assert.That((rig.FocusX, rig.FocusZ), Is.EqualTo((1500f, 1500f)));
        }
    }
}
