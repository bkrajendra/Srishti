using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using Srishti.Core;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Draws loose stones, boulders, outcrops and cliffs, in fewer triangles the farther away and the
    /// smaller they are, until they fade into the ground, which is of the same rock.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class StoneView : MonoBehaviour
    {
        /// <summary>Room for stones drawn at once, counted once for each version and once for shadows.</summary>
        const int MostPicked = 32768;
        const int Versions = 3;
        const float Fading = 0.12f;
        /// <summary>Metres from a building's middle where no stone lies.</summary>
        const float Cleared = 4.5f;
        const float ShadowReach = 30;
        /// <summary>Distances to which each version is drawn, for each metre of a stone's radius.</summary>
        static readonly Vector3 MediumTo = new(11, 38, 130), HighTo = new(20, 70, 260);

        static readonly int StonesId = Shader.PropertyToID("_Stones");
        static readonly int Between = Shader.PropertyToID("_Between");

        [Serializable]
        public sealed class Model
        {
            /// <summary>From near to far.</summary>
            public Mesh[] versions;
            public Material material;
        }

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] ShadowRange shadowRange;
        /// <summary>The shapes of each <see cref="StoneKind"/> in turn.</summary>
        [SerializeField] Model[] models;

        [StructLayout(LayoutKind.Sequential)]
        struct Place
        {
            public Vector3 Position;
            public float Size;
            public Quaternion Turn;
        }

        MeshCrowd _crowd;
        /// <summary>Distances to which each kind's versions are drawn.</summary>
        readonly Vector3[] _to = new Vector3[Enum.GetValues(typeof(StoneKind)).Length];
        float _farthest, _farthestSmall;
        ScatterMap<Stone> _map;
        Place[] _places;
        GraphicsBuffer _stones;
        Vector3 _eye;
        float _shadows;
        readonly Plane[] _sides = new Plane[6];
        readonly List<int> _hidden = new(), _cleared = new();
        bool _buildingsChanged;
        CancellationTokenSource _strewing;

        public Model ModelOf(StoneKind kind, int shape) => models[(int)kind * Stone.Shapes + shape];

        /// <summary>Distance to which a version of a stone of size 1 is drawn at the present quality.</summary>
        public float ReachOf(StoneKind kind, int version) => VersionsReach(kind, QualitySettings.GetQualityLevel())[version];

        // Small stones are looked at from closer by.
        static Vector3 VersionsReach(StoneKind kind, int quality) => (quality > 0 ? HighTo : MediumTo) * Mathf.Max(Stone.RadiusOf(kind), 0.55f);

        /// <summary>Stones in this world.</summary>
        public int Count => _map?.All.Length ?? 0;
        /// <summary>How much of them is worked out for the land that is shown, from 0 to 1.</summary>
        public float Loaded => _map != null || _failed ? 1 : Mathf.Min(_loaded, 0.99f);
        volatile float _loaded;
        bool _failed;
        /// <summary>Stones drawn now, counting shadows on their own.</summary>
        public int Near => _crowd.Count;

        void OnEnable()
        {
            _crowd = new MeshCrowd(MostPicked);
            foreach (var model in models)
                for (var v = 0; v < Versions * 2; v++)
                    _crowd.Add(model.versions[v / 2], new[] { model.material }, v % 2 == 1);
            QualitySettings.activeQualityLevelChanged += OnQuality;
            OnQuality(0, QualitySettings.GetQualityLevel());
            landscape.Built += OnBuilt;
            client.Store.Spawned += OnEntity;
            client.Store.Despawned += OnEntity;
            client.Store.SnapshotApplied += OnSnapshot;
            if (landscape.Ready) OnBuilt();
        }

        void OnDisable()
        {
            QualitySettings.activeQualityLevelChanged -= OnQuality;
            landscape.Built -= OnBuilt;
            client.Store.Spawned -= OnEntity;
            client.Store.Despawned -= OnEntity;
            client.Store.SnapshotApplied -= OnSnapshot;
            _strewing?.Cancel();
            _map = null;
            _stones?.Dispose();
            _stones = null;
            _crowd.Dispose();
        }

        void OnEntity(WorldEntity entity) => _buildingsChanged |= entity.Record.Body is StructureBody;
        void OnSnapshot() => _buildingsChanged = true;

        /// <summary>The number that a model's version, or its shadow, has in the crowd.</summary>
        static int MeshOf(int model, int version, bool shadow) => (model * Versions + version) * 2 + (shadow ? 1 : 0);

        void OnQuality(int before, int now)
        {
            _farthest = _farthestSmall = 0;
            for (var kind = 0; kind < _to.Length; kind++)
            {
                var to = _to[kind] = VersionsReach((StoneKind)kind, now);
                if (kind <= (int)StoneKind.Stone) _farthestSmall = Mathf.Max(_farthestSmall, to.z);
                else _farthest = Mathf.Max(_farthest, to.z);
                for (var shape = 0; shape < Stone.Shapes; shape++)
                    for (var v = 0; v < Versions; v++)
                        _crowd.Look(MeshOf(kind * Stone.Shapes + shape, v, false)).SetVector(Between, new Vector4(
                            v == 0 ? -1 : to[v - 1] * (1 - Fading), v == 0 ? 0 : to[v - 1], to[v] * (1 - Fading), to[v]));
            }
        }

        async void OnBuilt()
        {
            _strewing?.Cancel();
            _strewing = new CancellationTokenSource();
            var stop = _strewing.Token;
            _map = null;
            _loaded = 0;
            _failed = false;
            try
            {
                await Strew(landscape.Grid, landscape.Heights, landscape.Seed, stop);
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                // The world can do without.
                _failed = true;
                Debug.LogException(e, this);
            }
        }

        async Awaitable Strew(TerrainGrid grid, HeightField heights, ulong seed, CancellationToken stop)
        {
            var (map, places) = await Arrange(grid, heights, seed, share =>
            {
                // What another land still strews does not count.
                if (!stop.IsCancellationRequested) _loaded = share;
            }, stop);
            stop.ThrowIfCancellationRequested();
            _stones?.Dispose();
            _stones = new GraphicsBuffer(GraphicsBuffer.Target.Structured, Mathf.Max(places.Length, 1), Marshal.SizeOf<Place>());
            _stones.SetData(places);
            _crowd.SetBuffer(StonesId, _stones);
            _hidden.Clear();
            _places = places;
            _map = map;
            _buildingsChanged = true;
        }

        static async Task<(ScatterMap<Stone>, Place[])> Arrange(TerrainGrid grid, HeightField heights, ulong seed, Action<float> strewn, CancellationToken stop)
        {
            var map = await ScatterMap<Stone>.Build(new StoneScatter(grid, heights, seed).Fill, heights, stop, strewn);
            var places = new Place[map.All.Length];
            await Work.For(places.Length, i =>
            {
                var stone = map.All[i];
                var step = Mathf.Max(TileSpace.ToTiles(stone.Radius), 0.05f);
                var normal = new Vector3(
                    heights.At(stone.X - step, stone.Y) - heights.At(stone.X + step, stone.Y),
                    TileSpace.ToMetres(2 * step),
                    heights.At(stone.X, stone.Y - step) - heights.At(stone.X, stone.Y + step)).normalized;
                // Cliffs stay upright; all else lies along the ground. Rock that is part of the mountain only looks out of it.
                var (leans, sinks) = stone.Kind switch { StoneKind.Boulder => (0.75f, 0.4f), StoneKind.Outcrop => (0.85f, 2.9f), StoneKind.Cliff => (0.25f, 2.6f), _ => (1f, 0.07f) };
                places[i] = new Place
                {
                    Position = new Vector3(TileSpace.ToMetres(stone.X), map.Ground[i], TileSpace.ToMetres(stone.Y)) - normal * (sinks * stone.Size),
                    Size = stone.Size,
                    Turn = Quaternion.Slerp(Quaternion.identity, Quaternion.FromToRotation(Vector3.up, normal), leans)
                        * Quaternion.AngleAxis(stone.Turn * Mathf.Rad2Deg, Vector3.up),
                };
            }, stop);
            return (map, places);
        }

        void LateUpdate()
        {
            if (_map == null) return;
            if (_buildingsChanged) ClearForBuildings();
            Pick();
            _crowd.Show();
        }

        /// <summary>Takes away what would lie inside a building, and brings back what lay in one that is gone.</summary>
        void ClearForBuildings()
        {
            _buildingsChanged = false;
            _cleared.Clear();
            foreach (var entity in client.Store.Entities.Values)
                if (entity.Record.Body is StructureBody) _map.Around(entity.X, entity.Y, TileSpace.ToTiles(Cleared), _cleared);
            foreach (var i in _hidden) _places[i].Size = _map.All[i].Size;
            foreach (var i in _cleared) _places[i].Size = 0;
            foreach (var i in _hidden) _stones.SetData(_places, i, i, 1);
            foreach (var i in _cleared) _stones.SetData(_places, i, i, 1);
            _hidden.Clear();
            _hidden.AddRange(_cleared);
        }

        void Pick()
        {
            _crowd.Clear();
            _eye = view.transform.position;
            _shadows = shadowRange.ForSmallThings;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            const float cell = ScatterMap<Stone>.CellTiles * TileSpace.MetresPerTile;
            int x0 = Cell(_eye.x - _farthest, _map.Columns), x1 = Cell(_eye.x + _farthest, _map.Columns);
            int y0 = Cell(_eye.z - _farthest, _map.Rows), y1 = Cell(_eye.z + _farthest, _map.Rows);
            for (var y = y0; y <= y1; y++)
                for (var x = x0; x <= x1; x++)
                {
                    var away = new Vector2((x + 0.5f) * cell - _eye.x, (y + 0.5f) * cell - _eye.z).magnitude - cell * 0.75f;
                    if (away > _farthest) continue;
                    var (start, end) = _map.In(x, y, false);
                    for (var i = start; i < end; i++) Pick(i);
                    if (away > _farthestSmall) continue;
                    (start, end) = _map.In(x, y, true);
                    for (var i = start; i < end; i++) Pick(i);
                }

            static int Cell(float metres, int cells) => Mathf.Clamp(Mathf.FloorToInt(metres / cell), 0, cells - 1);
        }

        void Pick(int i)
        {
            ref var place = ref _places[i];
            if (place.Size <= 0) return;
            ref var stone = ref _map.All[i];
            var to = _to[(int)stone.Kind];
            // As the shader does, counts a small stone as farther away.
            var away = Vector3.Distance(_eye, place.Position) / place.Size;
            if (away >= to.z) return;
            var radius = stone.Radius * 1.4f;
            var outside = Outside(place.Position);
            var casts = !stone.IsSmall && away * place.Size < _shadows;
            if (outside > radius + (casts ? ShadowReach : 0)) return;
            var model = (int)stone.Kind * Stone.Shapes + stone.Shape;
            var version = away < to.x ? 0 : away < to.y ? 1 : 2;
            if (casts) _crowd.Pick(MeshOf(model, version, true), i);
            if (outside > radius) return;
            _crowd.Pick(MeshOf(model, version, false), i);
            if (version < 2 && away > to[version] * (1 - Fading)) _crowd.Pick(MeshOf(model, version + 1, false), i);
        }

        /// <summary>How far a point lies outside the camera's view, or less than 0 inside it.</summary>
        float Outside(Vector3 point)
        {
            var most = float.MinValue;
            for (var i = 0; i < 5; i++) most = Mathf.Max(most, -_sides[i].GetDistanceToPoint(point));
            return most;
        }
    }
}
