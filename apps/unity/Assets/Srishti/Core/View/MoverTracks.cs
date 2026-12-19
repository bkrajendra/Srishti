using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;
using Srishti.Core.World;

namespace Srishti.Core.View
{
    /// <summary>Where to draw each person and animal right now, between the positions the host reports.</summary>
    public sealed class MoverTracks
    {
        /// <summary>
        /// A longer jump than this between two frames, in tiles, is placed rather than slid: at very high
        /// speeds a straight slide would cut across water that the real path went around.
        /// </summary>
        public const float MaxSlide = 8;

        struct Slide
        {
            public float FromX, FromY, ToX, ToY;
        }

        /// <summary>At night people walk the last steps into their shelter at this pace, when a minute passes each second; least and most metres per second.</summary>
        const float HomePace = 6, SlowestHome = 1.3f, FastestHome = 12;
        /// <summary>Ticks a second from which nobody is seen walking in or out.</summary>
        const double TooFast = 20;
        /// <summary>Milliseconds between two looks at who has gone to sleep, and for catching up with the day after the door.</summary>
        const double LookEvery = 250, CatchUp = 1500;

        /// <summary>A way into a shelter, or out of it and on to where the host has them.</summary>
        sealed class Steps
        {
            public Bed Bed;
            public Position[] Way;
            public float[] Length;
            public double Begun;
            /// <summary>Tiles per millisecond.</summary>
            public float Pace;
            public bool IsLeaving;

            public double Arrives => Begun + (Pace > 0 ? Length[^1] / Pace : 0);

            public Position At(double now)
            {
                if (now >= Arrives) return Way[^1];
                var gone = (float)(now - Begun) * Pace;
                var i = 1;
                while (i < Way.Length - 1 && Length[i] < gone) i++;
                var part = Length[i] - Length[i - 1];
                var t = part > 0 ? Math.Clamp((gone - Length[i - 1]) / part, 0, 1) : 1;
                return new Position { X = Way[i - 1].X + (Way[i].X - Way[i - 1].X) * t, Y = Way[i - 1].Y + (Way[i].Y - Way[i - 1].Y) * t };
            }
        }

        readonly Dictionary<long, Steps> _steps = new();
        double _lookAt = double.MinValue;
        bool _isFirstLook = true;

        /// <summary>Who sleeps in which shelter.</summary>
        public Beds Beds { get; }

        /// <summary>Height of the ground at a place in tiles, which decides the way shelters face. Set it when the land is known.</summary>
        public Func<float, float, float> Ground
        {
            set
            {
                Beds.Ground = value;
                LookAfresh();
            }
        }

        /// <summary>Those who are asleep by now lie in their beds at once.</summary>
        void LookAfresh()
        {
            _steps.Clear();
            Beds.Clear();
            _isFirstLook = true;
            _lookAt = double.MinValue;
        }

        readonly WorldStore _store;
        readonly FrameClock _clock = new();
        readonly Dictionary<long, Slide> _slides = new();
        readonly List<long> _ids = new();
        double _now;

        public MoverTracks(WorldStore store)
        {
            _store = store;
            Beds = new Beds(store);
            store.SnapshotApplied += Restart;
            store.FrameApplied += OnFrame;
            store.StatusChanged += OnStatus;
            store.Spawned += OnSpawned;
            store.Reshaped += OnSpawned;
            store.Despawned += OnDespawned;
            if (store.HasWorld) Restart();
        }

        /// <summary>Everyone there is, in no particular order.</summary>
        public IReadOnlyList<long> Ids => _ids;

        /// <summary>Sets the time for what follows, in milliseconds. Call before the store applies messages, and before drawing.</summary>
        public void SetTime(double now)
        {
            _now = now;
            if (now < _lookAt || !_store.HasWorld) return;
            _lookAt = now + LookEvery;
            Beds.Update(GoIn, GoOut);
            _isFirstLook = false;
        }

        /// <summary>The bed in which someone lies now; null for those who are up, sleep in the open or are still on their way in.</summary>
        public Bed LiesIn(long id) => _steps.TryGetValue(id, out var s) && !s.IsLeaving && _now >= s.Arrives ? s.Bed : null;

        bool IsTooFast => _isFirstLook || _store.Status.MaxSpeed || _store.Status.BaseTicksPerSecond * _store.Status.Speed > TooFast;

        void GoIn(long id, Bed bed)
        {
            TryPosition(id, out var from);
            Walk(id, bed, from, bed.WayIn, false);
        }

        void GoOut(long id, Bed bed)
        {
            if (!_slides.ContainsKey(id) || IsTooFast)
            {
                _steps.Remove(id);
                return;
            }
            TryPosition(id, out var from);
            var way = new List<Position>();
            // Back through the door; the corners beyond it are in the way of some days' paths and not of others.
            for (var i = bed.WayIn.Length - 2; i >= 0 && way.Count < 2; i--) way.Add(bed.WayIn[i]);
            Walk(id, bed, from, way, true);
        }

        void Walk(long id, Bed bed, Position from, IReadOnlyList<Position> to, bool isLeaving)
        {
            var way = new Position[to.Count + 1];
            var length = new float[way.Length];
            way[0] = from;
            for (var i = 1; i < way.Length; i++)
            {
                way[i] = to[i - 1];
                float dx = way[i].X - way[i - 1].X, dy = way[i].Y - way[i - 1].Y;
                length[i] = length[i - 1] + (float)Math.Sqrt(dx * dx + dy * dy);
            }
            var pace = Math.Clamp(HomePace * (float)(_store.Status.BaseTicksPerSecond * _store.Status.Speed), SlowestHome, FastestHome);
            _steps[id] = new Steps { Bed = bed, Way = way, Length = length, Begun = _now, Pace = IsTooFast ? 0 : Landscape.TileSpace.ToTiles(pace) / 1000, IsLeaving = isLeaving };
        }

        /// <summary>Where someone is who sleeps under a roof or has just got up from there; null for everyone else.</summary>
        Position? AtHome(long id, double now)
        {
            if (!_steps.TryGetValue(id, out var s)) return null;
            if (!s.IsLeaving || now < s.Arrives) return s.At(now);
            var t = (float)Math.Min(1, (now - s.Arrives) / CatchUp);
            if (!_slides.TryGetValue(id, out var slide)) return null;
            Position from = s.Way[^1], to = At(slide, _clock.Progress(now));
            t = t * t * (3 - 2 * t);
            return new Position { X = from.X + (to.X - from.X) * t, Y = from.Y + (to.Y - from.Y) * t };
        }

        /// <summary>Position in tiles, or false when there is no such person or animal.</summary>
        public bool TryPosition(long id, out Position position)
        {
            position = default;
            if (!_slides.TryGetValue(id, out var s)) return false;
            if (_steps.TryGetValue(id, out var steps) && steps.IsLeaving && _now >= steps.Arrives + CatchUp) _steps.Remove(id);
            position = AtHome(id, _now) ?? At(s, _clock.Progress(_now));
            return true;
        }

        /// <summary>Tiles per second, east and north, that it is drawn moving at; 0 once it has come to where the host says it is.</summary>
        public (float East, float North) Velocity(long id)
        {
            const double moment = 20;
            if (AtHome(id, _now) is { } here && AtHome(id, _now + moment) is { } soon)
                return ((soon.X - here.X) * (float)(1000 / moment), (soon.Y - here.Y) * (float)(1000 / moment));
            if (!_slides.TryGetValue(id, out var s) || _clock.Progress(_now) >= 1) return default;
            var perSecond = (float)(1000 / _clock.Interval);
            return ((s.ToX - s.FromX) * perSecond, (s.ToY - s.FromY) * perSecond);
        }

        static Position At(in Slide s, float t) => new Position { X = s.FromX + (s.ToX - s.FromX) * t, Y = s.FromY + (s.ToY - s.FromY) * t };

        void Restart()
        {
            _slides.Clear();
            _ids.Clear();
            LookAfresh();
            _clock.Reset();
            foreach (var entity in _store.Entities.Values) OnSpawned(entity);
            OnStatus(null, _store.Status);
        }

        void OnStatus(WorldStatus before, WorldStatus now) =>
            _clock.SetTickRate(now.Paused || now.MaxSpeed ? (double?)null : now.BaseTicksPerSecond * now.Speed);

        void OnSpawned(WorldEntity entity)
        {
            if (!entity.IsMover) return;
            if (!_slides.ContainsKey(entity.Id)) _ids.Add(entity.Id);
            _slides[entity.Id] = Standing(entity);
        }

        void OnDespawned(WorldEntity entity)
        {
            if (_slides.Remove(entity.Id)) _ids.Remove(entity.Id);
            _steps.Remove(entity.Id);
        }

        static Slide Standing(WorldEntity e) => new Slide { FromX = e.X, FromY = e.Y, ToX = e.X, ToY = e.Y };

        void OnFrame(FrameMessage frame, bool ticked)
        {
            var reached = ticked ? _clock.Frame(_now) : 0;
            foreach (var id in _ids)
            {
                var entity = _store.Entities[id];
                var s = _slides[id];
                if (!ticked)
                {
                    // The host repeats positions between ticks; only someone who just came into view differs.
                    if (s.ToX != entity.X || s.ToY != entity.Y) _slides[id] = Standing(entity);
                    continue;
                }
                var shown = At(s, reached);
                float dx = entity.X - shown.X, dy = entity.Y - shown.Y;
                _slides[id] = dx * dx + dy * dy > MaxSlide * MaxSlide
                    ? Standing(entity)
                    : new Slide { FromX = shown.X, FromY = shown.Y, ToX = entity.X, ToY = entity.Y };
            }
        }
    }
}
