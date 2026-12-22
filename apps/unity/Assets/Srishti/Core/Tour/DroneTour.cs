using System;
using System.Numerics;
using Srishti.Core.Hud;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;

namespace Srishti.Core.Tour
{
    /// <summary>
    /// A film of the world without end: one unbroken flight from shot to shot. While one shot runs out, the
    /// drone is already on its way to the next; what happens in the world draws it there.
    /// </summary>
    public sealed class DroneTour : IDisposable
    {
        /// <summary>Metres a second over the land between two places, for near ones and far ones.</summary>
        const float SlowTravel = 16, FastTravel = 38;
        const float ShortestTravel = 6, LongestTravel = 60;
        /// <summary>A shot begins this long before it is reached.</summary>
        const float LeadIn = 4;
        /// <summary>It comes down between the trees in this many seconds before a shot, and is above them again as long after.</summary>
        const float DescentSeconds = 5;
        /// <summary>A shot of someone is given up when they have been out of sight, or too far off, for so long, but not before it has lasted a little.</summary>
        const float LostSeconds = 2.5f, LeastFollow = 7, TooFar = 27;
        /// <summary>For someone who walks: metres a second that count, the share of the drone's lag that is made up for, and how much farther off it stays.</summary>
        const float FastestWalk = 12, KeepUp = 0.5f, BackOff = 0.8f;
        /// <summary>How soon after it is reached a place is named, and for how long.</summary>
        const float CaptionAfter = 0.5f, CaptionSeconds = 8;

        readonly TourScene _scene;
        readonly ShotFinder _finder;
        readonly DroneFlight _drone;
        Shot _shot;
        /// <summary>Seconds on the way to the shot, and how long that takes; then seconds into the shot.</summary>
        float _travelled, _travel, _time, _lost;
        double _now;
        Vector3 _from, _fromLook;
        Vector3? _seen;
        Vector3 _seenSpeed;

        /// <param name="eye">Where the camera is now; the flight begins there.</param>
        public DroneTour(TourScene scene, int chance, Vector3 eye, float yaw, float pitch)
        {
            _scene = scene;
            _finder = new ShotFinder(scene, chance);
            _drone = new DroneFlight(eye, yaw, pitch);
            foreach (var entity in scene.Store.Entities.Values) OnBuilding(entity);
            scene.Store.Spawned += OnBuilding;
            scene.Store.Reshaped += OnBuilding;
            scene.Store.EventReceived += OnEvent;
            Depart();
        }

        public void Dispose()
        {
            _scene.Store.Spawned -= OnBuilding;
            _scene.Store.Reshaped -= OnBuilding;
            _scene.Store.EventReceived -= OnEvent;
        }

        /// <summary>The shot that runs, or the one it is on its way to.</summary>
        public Shot Shot => _shot;
        public bool IsTravelling => _travelled < _travel;
        public DroneFlight Drone => _drone;
        /// <summary>The place is to be named on screen now.</summary>
        public bool ShowsCaption => !IsTravelling && _time >= CaptionAfter && _time < CaptionAfter + CaptionSeconds;

        void OnBuilding(WorldEntity entity)
        {
            if (entity.Record.Body is StructureBody structure) _scene.Floor.Build(entity.X, entity.Y, Props.StructureLayout.HeightOf(structure));
        }

        void OnEvent(HistoryEvent e)
        {
            if (Narrator.IsNotable(e) && Alerts.SubjectOf(e) is { } subject) _finder.Tell(subject, Narrator.Tell(e, _scene.Store.Describe), _now);
        }

        void Depart()
        {
            // It drifts on a little the way it was going.
            (_from, _fromLook) = (_drone.Eye + _drone.Speed * DroneFlight.Lag, _drone.Eye + _drone.Ahead * 100);
            _shot = _finder.Next(_drone.Eye, _drone.Yaw, _now);
            _seen = null;
            if (_shot.Kind == ShotKind.Follow)
            {
                _seen = _shot.Place;
                _seenSpeed = Vector3.Zero;
            }
            var start = Begin(0).Eye;
            var far = Flat(start, _from);
            var pace = SlowTravel + (FastTravel - SlowTravel) * Math.Min(1, far / 1200);
            _travel = Boom.Clamp(far / pace, ShortestTravel, LongestTravel);
            (_travelled, _time, _lost) = (0, 0, 0);
        }

        CameraPose Begin(float time)
        {
            var pose = _shot.Pose(time);
            if (!(_seen is { } now)) return pose;
            // The shot is laid out around where its subject was when it was chosen.
            var moved = now - _shot.Place;
            // Beside someone who is under way it keeps up, and stays a little farther off, to have them in the picture when they turn.
            var pace = Math.Min(_seenSpeed.Length(), FastestWalk);
            var ahead = pace > 0.1f ? _seenSpeed * (pace / _seenSpeed.Length() * KeepUp * DroneFlight.Lag) : Vector3.Zero;
            var off = (pose.Eye - pose.LookAt) * (1 + BackOff * pace / FastestWalk);
            return new CameraPose(pose.LookAt + moved + off + ahead, pose.LookAt + moved);
        }

        /// <summary>Lets time pass and gives where the camera is and where it looks.</summary>
        public CameraPose Advance(float seconds)
        {
            var dt = DroneFlight.Step(seconds);
            _now += dt;
            Watch(dt);
            if (IsTravelling)
            {
                _travelled += dt;
                var to = Begin(Math.Max(_travelled - _travel, -LeadIn));
                var share = Boom.Clamp(Moves.Ease(_travelled / _travel), 0, 1);
                var eye = Vector3.Lerp(_from, to.Eye, share);
                // Over a long way it climbs, for the view.
                var rise = Math.Min(Flat(_from, to.Eye) * 0.1f, 110);
                eye.Y += rise * HeightField.Smooth(Math.Min(share, 1 - share) * 2.5f);
                // It keeps an eye on what it leaves for a moment, then turns to where it goes.
                _drone.Advance(dt, eye, share < 0.04f ? _fromLook : to.LookAt, _scene.Floor, HeightField.Smooth(Math.Max(1 - _travelled / DescentSeconds, 1 - (_travel - _travelled) / DescentSeconds)));
            }
            else
            {
                _time += dt;
                var pose = Begin(_time);
                _drone.Advance(dt, pose.Eye, pose.LookAt, _scene.Floor, 1);
                if (_seen is { } at) _lost = Vector3.Distance(at, _drone.Eye) > TooFar || _scene.Floor.Sight(_drone.Eye, at) < 0.5f ? _lost + dt : 0;
                if (_time >= _shot.Seconds || _lost > LostSeconds && _time > LeastFollow) Depart();
            }
            return new CameraPose(_drone.Eye, _drone.Eye + _drone.Ahead);
        }

        /// <summary>Keeps up with whom the shot is about; the camera follows someone who stops and starts more evenly than they walk.</summary>
        void Watch(float dt)
        {
            if (!(_seen is { } at) || _shot.Subject is not { } id || dt <= 0) return;
            // Whoever has died, or lies in a shelter now, was last seen here.
            if (!_scene.Store.Entities.ContainsKey(id) || !_scene.Tracks.TryPosition(id, out var p)) return;
            var goal = new Vector3(TileSpace.ToMetres(p.X), _scene.Heights.SurfaceAt(p.X, p.Y) + 1, TileSpace.ToMetres(p.Y));
            // A spring trails behind whatever moves; aimed this far ahead of it, it keeps level.
            const float agility = 1.6f;
            var (east, north) = _scene.Tracks.Velocity(id);
            var lead = new Vector3(TileSpace.ToMetres(east), 0, TileSpace.ToMetres(north)) * (2 / agility);
            if (lead.Length() > 30) lead *= 30 / lead.Length();
            goal += lead;
            DroneFlight.Pull(ref at, ref _seenSpeed, goal, agility, dt);
            _seen = at;
        }

        static float Flat(Vector3 a, Vector3 b) => MathF.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Z - b.Z) * (a.Z - b.Z));
    }
}
