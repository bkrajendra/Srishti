using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;

namespace Srishti.Core.Tests
{
    public class BedTests
    {
        const long Hut = 100, LeanTo = 200;
        readonly Position _hut = At(50, 50), _leanTo = At(60, 50);
        WorldStore _store;
        MoverTracks _tracks;
        double _now;

        static Position At(float x, float y) => new() { X = x, Y = y };
        static float Away(Position a, Position b) => Vector2.Distance(new(a.X, a.Y), new(b.X, b.Y)) * 10;

        static EntityRecord Building(long id, string kind, Position at, int capacity, float condition = 1) =>
            new() { Id = id, Position = at, Body = new StructureBody { Kind = kind, Complete = true, Condition = condition, Capacity = capacity } };

        static EntityRecord Person(long id, Position at, ActivityKind doing = ActivityKind.Idle) =>
            new() { Id = id, Position = at, Body = new HumanBody { Name = $"P{id}" }, Human = new HumanState { Activity = new Activity { Kind = doing } } };

        void World(double speed, params EntityRecord[] more)
        {
            _store = new WorldStore();
            _tracks = new MoverTracks(_store);
            _now = 1000;
            var status = new WorldStatus { Tick = 1, TicksPerDay = 1440, BaseTicksPerSecond = 1, Speed = speed };
            var snapshot = new SnapshotMessage { Status = status, Terrain = new TerrainGrid { Width = 1, Height = 1, Tiles = new TerrainKind[1], Elevation = new float[1] } };
            snapshot.Entities = (new[] { Building(Hut, "brick_hut", _hut, 6), Building(LeanTo, "lean_to", _leanTo, 4) }.Concat(more)).ToList();
            _store.Apply(new ServerEnvelope { WorldId = "w", Message = snapshot });
            _tracks.SetTime(_now);
        }

        void Frame(double later, params (long Id, Position At, ActivityKind Doing, Position? To)[] movers)
        {
            _tracks.SetTime(_now += later);
            var frame = new FrameMessage { Tick = _store.Tick + 1 };
            foreach (var m in movers) frame.Movers.Add(new MoverDto { Id = m.Id, X = m.At.X, Y = m.At.Y, A = m.Doing, Tx = m.To?.X, Ty = m.To?.Y });
            _store.Apply(new ServerEnvelope { WorldId = "w", Message = frame });
            _tracks.SetTime(_now += 260);
        }

        Position Drawn(long id)
        {
            _tracks.TryPosition(id, out var p);
            return p;
        }

        [Test]
        public void The_host_sends_each_to_this_spot_for_the_night()
        {
            // From sleeping_spot in human_ai.rs.
            foreach (var (id, east, north) in new[] { (7516L, -0.0336f, -1.1415f), (12L, 1.097f, 0.355f), (900001L, -1.3374f, -0.2467f) })
            {
                var spot = Beds.SpotBeside(_hut, id);
                Assert.That(spot.X - _hut.X, Is.EqualTo(east).Within(0.001f));
                Assert.That(spot.Y - _hut.Y, Is.EqualTo(north).Within(0.001f));
            }
        }

        [Test]
        public void Sleepers_lie_inside_apart_and_stay_where_they_lie()
        {
            var people = Enumerable.Range(1, 6).Select(i => Person(i, Beds.SpotBeside(_hut, i), ActivityKind.Sleep))
                .Concat(Enumerable.Range(11, 4).Select(i => Person(i, Beds.SpotBeside(_leanTo, i), ActivityKind.Sleep))).ToArray();
            World(1, people);
            Assert.That(_tracks.Beds.In(Hut), Is.EquivalentTo(new long[] { 1, 2, 3, 4, 5, 6 }));
            Assert.That(_tracks.Beds.In(LeanTo), Is.EquivalentTo(new long[] { 11, 12, 13, 14 }));
            var places = people.ToDictionary(p => p.Id, p => Drawn(p.Id));
            foreach (var (id, at) in places)
            {
                Assert.That(_tracks.LiesIn(id)?.IsHidden, Is.False);
                Assert.That(Away(at, id < 10 ? _hut : _leanTo), Is.LessThan(1.6f), "within the walls");
                foreach (var (other, there) in places)
                    if (other != id) Assert.That(Away(at, there), Is.GreaterThan(0.55f));
            }
            // One gets up; the others don't change places.
            Frame(5000, (3, people[2].Position, ActivityKind.Idle, null));
            foreach (var (id, at) in places)
                if (id != 3) Assert.That(Away(Drawn(id), at), Is.LessThan(0.001f));
            Assert.That(_tracks.LiesIn(3), Is.Null);
            Assert.That(_tracks.Beds.In(Hut), Has.Count.EqualTo(5));
        }

        [Test]
        public void One_walks_in_through_the_door_and_lies_down()
        {
            var spot = Beds.SpotBeside(_hut, 7);
            World(1, Person(7, At(46, 50)));
            Frame(1000, (7, At(47, 50), ActivityKind.Sleep, spot));
            Assert.That(_tracks.Beds.Of(7), Is.Null, "still far away");
            Frame(1000, (7, spot, ActivityKind.Sleep, null));
            var bed = _tracks.Beds.Of(7);
            Assert.That(bed.Shelter, Is.EqualTo(Hut));
            Assert.That(_tracks.LiesIn(7), Is.Null, "not there yet");
            var before = Drawn(7);
            float nearestToDoor = float.MaxValue;
            var steps = 0;
            for (; _tracks.LiesIn(7) == null && steps < 200; steps++)
            {
                _tracks.SetTime(_now += 50);
                var p = Drawn(7);
                Assert.That(Away(p, before), Is.LessThan(1), "no jumps");
                var (east, north) = _tracks.Velocity(7);
                if (_tracks.LiesIn(7) == null) Assert.That(MathF.Sqrt(east * east + north * north) * 10, Is.LessThan(12.5f));
                nearestToDoor = Math.Min(nearestToDoor, Away(p, bed.WayIn[^2]));
                before = p;
            }
            Assert.That(steps, Is.InRange(10, 150));
            Assert.That(nearestToDoor, Is.LessThan(0.4f));
            Assert.That(Away(Drawn(7), bed.At), Is.LessThan(0.001f));
            Assert.That(_tracks.Velocity(7), Is.EqualTo((0f, 0f)));

            // And out again, until drawn where the host has them.
            var work = At(54, 52);
            before = Drawn(7);
            Frame(1000, (7, work, ActivityKind.Forage, null));
            for (var i = 0; i < 160; i++)
            {
                var p = Drawn(7);
                Assert.That(Away(p, before), Is.LessThan(4), "no jumps");
                before = p;
                _tracks.SetTime(_now += 50);
            }
            Assert.That(Away(Drawn(7), work), Is.LessThan(0.01f));
        }

        [Test]
        public void Those_in_the_open_and_at_ruins_stay_there()
        {
            World(1, Person(1, At(53, 50), ActivityKind.Sleep), Building(300, "lean_to", At(80, 80), 4, 0), Person(2, Beds.SpotBeside(At(80, 80), 2), ActivityKind.Sleep),
                new EntityRecord { Id = 3, Position = At(50.5f, 50), Body = new AnimalBody(), Animal = new AnimalState { Activity = new Activity { Kind = ActivityKind.Sleep } } });
            foreach (var id in new long[] { 1, 2, 3 }) Assert.That(_tracks.Beds.Of(id), Is.Null);
            Assert.That(Away(Drawn(1), At(53, 50)), Is.Zero);
        }

        [Test]
        public void A_full_hut_hides_the_rest_and_a_full_lean_to_has_room_at_the_fire()
        {
            World(1, Enumerable.Range(1, 8).Select(i => Person(i, Beds.SpotBeside(_hut, i), ActivityKind.Sleep))
                .Concat(Enumerable.Range(11, 7).Select(i => Person(i, Beds.SpotBeside(_leanTo, i), ActivityKind.Sleep))).ToArray());
            Assert.That(_tracks.Beds.In(Hut), Has.Count.EqualTo(8));
            Assert.That(Enumerable.Range(1, 8).Count(i => _tracks.LiesIn(i).IsHidden), Is.EqualTo(2));
            Assert.That(_tracks.Beds.In(LeanTo), Has.Count.EqualTo(6));
            Assert.That(Enumerable.Range(11, 7).Count(i => _tracks.Beds.Of(i) == null), Is.EqualTo(1));
        }

        [Test]
        public void At_high_speed_nobody_is_seen_walking_in()
        {
            World(100, Person(7, At(47, 50)));
            Frame(100, (7, Beds.SpotBeside(_hut, 7), ActivityKind.Sleep, null));
            Assert.That(_tracks.LiesIn(7), Is.Not.Null);
        }

        [Test]
        public void Beds_turn_with_the_building_when_the_land_is_known()
        {
            World(1, Person(7, Beds.SpotBeside(_hut, 7), ActivityKind.Sleep));
            // Steeply up to the east: the door looks there.
            _tracks.Ground = (x, y) => x * 5;
            _tracks.SetTime(_now += 10);
            var bed = _tracks.LiesIn(7);
            Assert.That(bed.Yaw, Is.EqualTo(90).Within(1));
            Assert.That(bed.WayIn[^3].X, Is.GreaterThan(_hut.X + 0.2f));
        }

        [Test]
        public void The_camera_looks_in_from_the_side_of_the_door()
        {
            World(1, Enumerable.Range(1, 6).Select(i => Person(i, Beds.SpotBeside(_hut, i), ActivityKind.Sleep)).ToArray());
            for (long id = 1; id <= 6; id++)
            {
                var bed = _tracks.LiesIn(id);
                Assert.That(Math.Abs(Math.IEEERemainder(bed.LookIn - (bed.Yaw - 180), 360)), Is.LessThanOrEqualTo(40.01));
                var rig = new GroundRig(3000, 3000, (_, _) => 20);
                rig.Enter(500, 500, 200);
                rig.Trail(bed.At.X * 10, bed.At.Y * 10);
                rig.LookIn(bed.LookIn);
                rig.Zoom(0.1f);
                for (var i = 0; i < 200; i++) rig.Advance(0.05f);
                var eye = rig.Advance(0.05f).Eye;
                var out_ = new Vector2(eye.X - _hut.X * 10, eye.Z - _hut.Y * 10);
                var door = new Vector2(bed.WayIn[^2].X - _hut.X, bed.WayIn[^2].Y - _hut.Y);
                Assert.That(out_.Length(), Is.GreaterThan(4), "not in the walls");
                Assert.That(Vector2.Dot(Vector2.Normalize(out_), Vector2.Normalize(door)), Is.GreaterThan(0.6f));
            }
        }
    }
}
