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
        const float LostSeconds = 2.5f, LeastFollow = 5, TooFar = 27;
        /// <summary>Whom it is about to film is looked at again so many seconds before it is there, and once more.</summary>
        const float FirstLook = 9, LastLook = 5;
        /// <summary>A shot of someone begins when the drone is this near to where it films from and they are within so many degrees of the middle, or has been waited for so long.</summary>
        const float NearEnough = 6, InView = 15, LongestWait = 6;
        /// <summary>Deep below the high floor it goes up more than on, down to this share of its pace: metres at which it is slowest.</summary>
        const float Slowest = 0.35f, Deep = 50;
        /// <summary>Degrees from top to bottom of the picture: for the land, and for someone, who is small. It opens again, by so many degrees for each that they are off its middle.</summary>
        public const float Wide = 55;
        const float Close = 34, OpensFrom = 6, OpensBy = 2, ZoomAgility = 0.9f;
        /// <summary>For someone who walks: metres a second that count, the share of the drone's lag that is made up for, and how much farther off it stays.</summary>
        const float FastestWalk = 12, KeepUp = 0.5f, BackOff = 0.8f;
        /// <summary>How soon after it is reached a place is named, and for how long.</summary>
        const float CaptionAfter = 0.5f, CaptionSeconds = 8;

        readonly TourScene _scene;
        readonly ShotFinder _finder;
        readonly DroneFlight _drone;
        Shot _shot;
        /// <summary>Seconds on the way to the shot, and how long that takes; then seconds into the shot.</summary>
        float _travelled, _travel, _time, _lost, _waited, _flown;
        float _view = Wide, _viewSpeed;
        int _looks;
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
        /// <summary>Degrees from top to bottom of the picture.</summary>
        public float FieldOfView => _view;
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
            _looks = 0;
            Meet();
            var start = Begin(0).Eye;
            var far = Flat(start, _from);
            var pace = SlowTravel + (FastTravel - SlowTravel) * Math.Min(1, far / 1200);
            _travel = Boom.Clamp(far / pace, ShortestTravel, LongestTravel);
            (_travelled, _time, _lost, _waited, _flown) = (0, 0, 0, 0, 0);
        }

        void Meet()
        {
            _seen = _shot.Kind == ShotKind.Follow ? _shot.Place : (Vector3?)null;
            _seenSpeed = Vector3.Zero;
        }

        /// <summary>Nearly there, it makes sure that there is somebody to film; if not, it flies on.</summary>
        void LookAgain()
        {
            var left = _travel - _travelled;
            if (_seen == null || _looks == 2 || left > (_looks == 0 ? FirstLook : LastLook)) return;
            // At the last moment it changes its mind only if it must.
            if (++_looks == 2 && _scene.Floor.Sight(Begin(0).Eye, _seen.Value) > 0.5f && _seenSpeed.Length() < 1) return;
            if (_finder.Again(_shot, _drone.Eye, _shot.IsNews) is { } shot)
            {
                _shot = shot;
                Meet();
            }
            else if (_looks == 2) Depart();
        }

        /// <summary>Closer in on someone, as far as they keep to the middle.</summary>
        void Zoom(float dt)
        {
            var goal = Wide;
            if (!IsTravelling && _seen is { } at)
            {
                goal = Boom.Clamp(Close + (Off(at) - OpensFrom) * OpensBy, Close, Wide);
            }
            DroneFlight.Pull(ref _view, ref _viewSpeed, goal, ZoomAgility, dt);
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
            if (IsTravelling) LookAgain();
            if (IsTravelling)
            {
                _flown += dt;
                var on = dt;
                if (_travel - _travelled > 2 * DescentSeconds) on *= Boom.Clamp(1 - (_scene.Floor.At(_drone.Eye.X, _drone.Eye.Z) - _drone.Eye.Y) / Deep, Slowest, 1);
                var to = Begin(Math.Max(_travelled + on - _travel, -LeadIn));
                var isLate = _seen != null && _travelled + on >= _travel && (Vector3.Distance(_drone.Eye, to.Eye) > NearEnough || Off(to.LookAt) > InView) && (_waited += dt) < LongestWait;
                if (!isLate) _travelled += on;
                var share = Boom.Clamp(Moves.Ease(_travelled / _travel), 0, 1);
                var eye = Vector3.Lerp(_from, to.Eye, share);
                // Over a long way it climbs, for the view.
                var rise = Math.Min(Flat(_from, to.Eye) * 0.1f, 110);
                eye.Y += rise * HeightField.Smooth(Math.Min(share, 1 - share) * 2.5f);
                // It keeps an eye on what it leaves for a moment, then turns to where it goes.
                _drone.Advance(dt, eye, share < 0.04f ? _fromLook : to.LookAt, _scene.Floor, HeightField.Smooth(Math.Max(1 - _flown / DescentSeconds, 1 - (_travel - _travelled) / DescentSeconds)), to.Eye);
            }
            else
            {
                _time += dt;
                var pose = Begin(_time);
                _drone.Advance(dt, pose.Eye, pose.LookAt, _scene.Floor, 1);
                if (_seen is { } at) _lost = Vector3.Distance(at, _drone.Eye) > TooFar || _scene.Floor.Sight(_drone.Eye, at) < 0.5f ? _lost + dt : 0;
                if (_time >= _shot.Seconds || _lost > LostSeconds && _time > LeastFollow) Depart();
            }
            Zoom(dt);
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

        /// <summary>Degrees from the middle of the picture to something.</summary>
        float Off(Vector3 at) => MathF.Acos(Boom.Clamp(Vector3.Dot(Vector3.Normalize(at - _drone.Eye), _drone.Ahead), -1, 1)) * 180 / MathF.PI;

        static float Flat(Vector3 a, Vector3 b) => MathF.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Z - b.Z) * (a.Z - b.Z));
    }
}
