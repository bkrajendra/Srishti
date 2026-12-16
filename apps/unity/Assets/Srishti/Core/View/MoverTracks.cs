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

        readonly WorldStore _store;
        readonly FrameClock _clock = new();
        readonly Dictionary<long, Slide> _slides = new();
        readonly List<long> _ids = new();
        double _now;

        public MoverTracks(WorldStore store)
        {
            _store = store;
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
        public void SetTime(double now) => _now = now;

        /// <summary>Position in tiles, or false when there is no such person or animal.</summary>
        public bool TryPosition(long id, out Position position)
        {
            position = default;
            if (!_slides.TryGetValue(id, out var s)) return false;
            position = At(s, _clock.Progress(_now));
            return true;
        }

        /// <summary>Tiles per second, east and north, that it is drawn moving at; 0 once it has come to where the host says it is.</summary>
        public (float East, float North) Velocity(long id)
        {
            if (!_slides.TryGetValue(id, out var s) || _clock.Progress(_now) >= 1) return default;
            var perSecond = (float)(1000 / _clock.Interval);
            return ((s.ToX - s.FromX) * perSecond, (s.ToY - s.FromY) * perSecond);
        }

        static Position At(in Slide s, float t) => new Position { X = s.FromX + (s.ToX - s.FromX) * t, Y = s.FromY + (s.ToY - s.FromY) * t };

        void Restart()
        {
            _slides.Clear();
            _ids.Clear();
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
