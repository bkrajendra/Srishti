using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.Tour;
using Srishti.Core.View;
using Srishti.Core.World;
using ActivityKind = Srishti.Core.Protocol.ActivityKind;

namespace Srishti.Core.Tests
{
    public class TourTests
    {
        const float Frame = 1 / 30f;
        TourScene _scene;

        [OneTimeSetUp]
        public void Load()
        {
            var store = new WorldStore();
            var tracks = new MoverTracks(store);
            tracks.SetTime(0);
            foreach (var message in Fixtures.Messages("replay.json")) store.Apply(message);
            var grid = store.Terrain;
            var heights = new HeightField(grid, store.Status.Seed);
            var watch = Stopwatch.StartNew();
            var floor = FlightFloor.Build(grid, heights, store.Status.Seed).GetAwaiter().GetResult();
            TestContext.Out.WriteLine($"floor of {grid.Width} x {grid.Height}: {watch.ElapsedMilliseconds} ms");
            // The recording ends at night; here some are up and about.
            var frame = new FrameMessage { Tick = store.Tick + 1 };
            foreach (var entity in store.Entities.Values.Where(e => e.IsMover))
                if (entity.Id % 2 == 0) frame.Movers.Add(new MoverDto { Id = entity.Id, X = entity.X, Y = entity.Y, A = entity.Record.Body is HumanBody ? ActivityKind.Gather : ActivityKind.Graze });
            store.Apply(new ServerEnvelope { WorldId = store.WorldId, Message = frame });
            store.Status.Speed = 1;
            store.Status.Paused = false;
            store.Status.MaxSpeed = false;
            _scene = new TourScene { Grid = grid, Heights = heights, Floor = floor, Store = store, Tracks = tracks };
        }

        DroneTour Start(int chance) => new(_scene, chance, new Vector3(480, _scene.Floor.SurfaceAt(480, 480) + 1.7f, 480), 0, 0);

        [Test]
        public void The_floor_is_over_the_land_the_trees_and_the_roofs_and_never_steep()
        {
            var plants = new PlantScatter(_scene.Grid, _scene.Heights, _scene.Store.Status.Seed);
            var some = new List<Plant>();
            for (var y = 5; y < 90; y += 3)
                for (var x = 5; x < 90; x += 3) plants.Fill(x, y, some);
            foreach (var tree in some.Where(p => p.IsTree))
                Assert.That(_scene.Floor.At(tree.X * 10, tree.Y * 10), Is.GreaterThan(_scene.Heights.At(tree.X, tree.Y) + 7.8f * tree.Size));
            for (float z = 15; z < 940; z += 7)
                for (float x = 15; x < 940; x += 7)
                {
                    Assert.That(_scene.Floor.At(x, z), Is.GreaterThan(_scene.Floor.SurfaceAt(x, z) + 1.5f));
                    Assert.That(Math.Abs(_scene.Floor.At(x + 2, z) - _scene.Floor.At(x, z)), Is.LessThan(2 * FlightFloor.Slope * 1.5f));
                }
        }

        [Test]
        public void A_hill_hides_and_open_air_does_not()
        {
            var high = new Vector3(480, _scene.Heights.Highest + 200, 480);
            var low = new Vector3(600, _scene.Floor.SurfaceAt(600, 600) + 1, 600);
            Assert.That(_scene.Floor.Sight(high, high + new Vector3(100, 0, 0)), Is.EqualTo(1));
            Assert.That(_scene.Floor.Sight(low, new Vector3(300, _scene.Heights.Lowest - 20, 300)), Is.EqualTo(0));
        }

        /// <summary>Twenty minutes of film: nothing jerks, nothing is flown through, and there is always something else to see.</summary>
        [TestCase(1)]
        [TestCase(2)]
        [TestCase(3)]
        public void An_unattended_flight_is_smooth_clear_and_varied(int chance)
        {
            using var tour = Start(chance);
            var shots = new List<Shot>();
            Vector3? eyeBefore = null, speedBefore = null;
            float yawBefore = 0, fastest = 0, hardest = 0, quickest = 0;
            double slowest = 0;
            int framed = 0, watched = 0, shown = 0;
            for (var i = 0; i < 20 * 60 * 30; i++)
            {
                var watch = Stopwatch.GetTimestamp();
                var pose = tour.Advance(Frame);
                slowest = Math.Max(slowest, (Stopwatch.GetTimestamp() - watch) * 1000.0 / Stopwatch.Frequency);
                if (!tour.IsTravelling && (shots.Count == 0 || shots[^1] != tour.Shot)) shots.Add(tour.Shot);
                var eye = pose.Eye;
                Assert.That(float.IsFinite(eye.X + eye.Y + eye.Z + pose.LookAt.X + pose.LookAt.Y + pose.LookAt.Z));
                Assert.That(eye.X, Is.InRange(0, _scene.Floor.Width));
                Assert.That(eye.Z, Is.InRange(0, _scene.Floor.Depth));
                if (i > 12 * 30) Assert.That(eye.Y, Is.GreaterThan(_scene.Floor.LowAt(eye.X, eye.Z) - 1.4f), $"{tour.Shot.Kind} at {i / 30} s");
                if (eyeBefore is { } last)
                {
                    var speed = (eye - last) / Frame;
                    fastest = Math.Max(fastest, speed.Length());
                    if (speedBefore is { } was) hardest = Math.Max(hardest, (speed - was).Length() / Frame);
                    speedBefore = speed;
                    quickest = Math.Max(quickest, Math.Abs((float)Math.IEEERemainder(tour.Drone.Yaw - yawBefore, 360)) / Frame);
                }
                (eyeBefore, yawBefore) = (eye, tour.Drone.Yaw);
                if (tour.ShowsCaption) shown++;
                if (tour.IsTravelling || tour.Shot.Kind is ShotKind.Vista or ShotKind.River or ShotKind.Woods) continue;
                watched++;
                var to = Vector3.Normalize(tour.Shot.Place - eye);
                if (Vector3.Dot(to, tour.Drone.Ahead) > Math.Cos(20 * Math.PI / 180)) framed++;
            }
            TestContext.Out.WriteLine($"{shots.Count} shots: {string.Join(", ", shots.Select(s => $"{s.About} {s.Kind}"))}");
            TestContext.Out.WriteLine($"fastest {fastest:0.0} m/s, hardest {hardest:0.0} m/s², turns {quickest:0.0} °/s, framed {100.0 * framed / watched:0} %, slowest frame {slowest:0.0} ms");
            Assert.That(shots.Count, Is.InRange(18, 45));
            Assert.That(shots.Select(s => s.About).Distinct().Count(), Is.GreaterThanOrEqualTo(5));
            for (var i = 1; i < shots.Count; i++) Assert.That((shots[i].About, shots[i].Subject), Is.Not.EqualTo((shots[i - 1].About, shots[i - 1].Subject ?? -1)));
            Assert.That(fastest, Is.LessThan(65));
            Assert.That(hardest, Is.LessThan(40));
            Assert.That(quickest, Is.LessThan(17));
            Assert.That(framed / (float)watched, Is.GreaterThan(0.85f));
            Assert.That(shown, Is.GreaterThan(0));
        }

        [Test]
        public void News_draws_the_drone()
        {
            var finder = new ShotFinder(_scene, 5);
            var id = _scene.Tracks.Ids.First(i => _scene.Store.Entities[i].Record.Body is HumanBody);
            var went = 0;
            for (var i = 0; i < 10; i++)
            {
                finder.Tell(id, "Something happened", 0);
                var shot = finder.Next(new Vector3(480, 60, 480), 0, 1);
                if (shot.Subject == id && shot.Title == "Something happened")
                {
                    went++;
                    // It has been shown, and other things get their turn.
                    Assert.That(finder.Next(new Vector3(480, 60, 480), 0, 1).Title, Is.Not.EqualTo("Something happened"));
                }
            }
            Assert.That(went, Is.GreaterThanOrEqualTo(5));
        }

        [Test]
        public void Someone_who_walks_stays_in_the_picture()
        {
            var id = _scene.Tracks.Ids.First(i => _scene.Store.Entities[i].Activity == ActivityKind.Gather);
            var start = _scene.Store.Entities[id];
            float x = start.X, y = start.Y;
            using var tour = Start(6);
            // Where somebody is filmed, let them set off, ten metres each second as at normal speed, stopping now and then.
            var frames = 0;
            while (tour.Shot.Subject != id || tour.Shot.Kind != ShotKind.Follow || tour.IsTravelling)
            {
                if (tour.Shot.Kind != ShotKind.Follow && frames % 90 == 0) _scene.Store.Apply(Event(new MaturedEvent { Entity = id, Name = "Asha", Kind = "matured" }));
                tour.Advance(Frame);
                Assert.That(++frames, Is.LessThan(30 * 60 * 30), "never filmed");
            }
            double now = 5000;
            float widest = 0, longest = 0, gone = 0;
            for (var i = 0; tour.Shot.Subject == id && !tour.IsTravelling; i++)
            {
                _scene.Tracks.SetTime(now += 1000 * Frame);
                if (i % 30 == 0)
                {
                    if (i / 30 % 8 < 5) x += x > 48 ? -1 : 1;
                    var frame = new FrameMessage { Tick = _scene.Store.Tick + 1 };
                    frame.Movers.Add(new MoverDto { Id = id, X = x, Y = y, A = ActivityKind.Gather });
                    _scene.Store.Apply(new ServerEnvelope { WorldId = _scene.Store.WorldId, Message = frame });
                }
                tour.Advance(Frame);
                Assert.That(_scene.Tracks.TryPosition(id, out var p));
                var way = new Vector3(p.X * 10, _scene.Heights.SurfaceAt(p.X, p.Y) + 1, p.Y * 10) - tour.Drone.Eye;
                widest = Math.Max(widest, (float)(Math.Acos(Vector3.Dot(Vector3.Normalize(way), tour.Drone.Ahead)) * 180 / Math.PI));
                // The picture reaches 27° up and down from its middle, and 43° to the sides.
                gone = Math.Acos(Vector3.Dot(Vector3.Normalize(way), tour.Drone.Ahead)) * 180 / Math.PI > 38 ? gone + Frame : 0;
                longest = Math.Max(longest, gone);
            }
            TestContext.Out.WriteLine($"at most {widest:0}° beside the middle, {longest:0.0} s out of the picture");
            // Someone so close who suddenly sets off at ten metres a second is lost for a moment, until the camera has turned.
            Assert.That(longest, Is.LessThan(1.5f));
            Assert.That(widest, Is.LessThan(65));
        }

        [Test]
        public void Somebody_who_has_left_is_not_waited_for()
        {
            using var tour = Start(6);
            var frames = 0;
            while (tour.Shot.Kind != ShotKind.Follow)
            {
                tour.Advance(Frame);
                Assert.That(++frames, Is.LessThan(30 * 60 * 10), "nobody was chosen");
            }
            var id = tour.Shot.Subject.Value;
            var entity = _scene.Store.Entities[id];
            float x = entity.X, y = entity.Y;
            Move(x, y, x + 9);
            try
            {
                while (tour.IsTravelling) tour.Advance(Frame);
                Assert.That(tour.Shot.Subject, Is.Not.EqualTo(id));
            }
            finally
            {
                Move(x, y, null);
            }

            void Move(float toX, float toY, float? target)
            {
                var frame = new FrameMessage { Tick = _scene.Store.Tick + 1 };
                frame.Movers.Add(new MoverDto { Id = id, X = toX, Y = toY, A = ActivityKind.Gather, Tx = target, Ty = target == null ? null : toY });
                _scene.Store.Apply(new ServerEnvelope { WorldId = _scene.Store.WorldId, Message = frame });
            }
        }

        [Test]
        public void It_zooms_in_on_somebody_and_out_again()
        {
            using var tour = Start(1);
            float closest = DroneTour.Wide;
            for (var i = 0; i < 30 * 60 * 5; i++)
            {
                tour.Advance(Frame);
                Assert.That(tour.FieldOfView, Is.InRange(33, DroneTour.Wide + 0.5f));
                if (tour.Shot.Kind == ShotKind.Follow && !tour.IsTravelling) closest = Math.Min(closest, tour.FieldOfView);
                if (tour.Shot.Kind == ShotKind.River && !tour.IsTravelling) Assert.That(tour.FieldOfView, Is.GreaterThan(DroneTour.Wide - 3));
            }
            Assert.That(closest, Is.LessThan(40));
        }

        ServerEnvelope Event(HistoryEvent e) => new() { WorldId = _scene.Store.WorldId, Message = new EventMessage { Event = e } };

        [Test]
        public void The_map_camera_takes_over_where_the_drone_was()
        {
            var rig = new OverviewRig(_scene.Floor.Width, _scene.Floor.Depth, _scene.Floor.SurfaceAt);
            var eye = new Vector3(400, _scene.Heights.Highest + 60, 400);
            var ahead = Vector3.Normalize(new Vector3(0.6f, -0.7f, 0.5f));
            rig.TakeOver(eye, ahead);
            var pose = rig.Advance(Frame);
            Assert.That(Vector3.Distance(pose.Eye, eye), Is.LessThan(15));
            Assert.That(Vector3.Dot(Vector3.Normalize(pose.LookAt - pose.Eye), ahead), Is.GreaterThan(0.99f));
        }

        [Test]
        public void In_a_fast_world_nobody_is_followed()
        {
            _scene.Store.Status.Speed = 100;
            try
            {
                Assert.That(ShotFinder.CanFollow(_scene.Store.Status), Is.False);
                var finder = new ShotFinder(_scene, 9);
                for (var i = 0; i < 40; i++) Assert.That(finder.Next(new Vector3(480, 60, 480), 0, i).Kind, Is.Not.EqualTo(ShotKind.Follow));
            }
            finally
            {
                _scene.Store.Status.Speed = 1;
            }
        }

        [Test]
        public void A_long_frame_does_not_make_it_jump()
        {
            using var tour = Start(4);
            for (var i = 0; i < 600; i++) tour.Advance(Frame);
            var before = tour.Drone.Eye;
            tour.Advance(3);
            Assert.That(Vector3.Distance(before, tour.Drone.Eye), Is.LessThan(3));
        }
    }
}
