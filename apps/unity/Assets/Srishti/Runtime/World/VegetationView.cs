using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using Srishti.Core;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Draws the wild trees, bushes and ferns. Near the camera each is a mesh, in fewer triangles the
    /// farther it stands; beyond that all of them are single pictures, drawn in one call for the whole world.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class VegetationView : MonoBehaviour
    {
        /// <summary>Room for plants drawn as meshes, counted once for each version and once for shadows.</summary>
        const int MostPicked = 16384;
        const int Versions = 3;
        /// <summary>Models that the shader for far pictures has room for.</summary>
        const int FarModels = 8;
        /// <summary>Share of a distance over which one version gives way to the next.</summary>
        const float Fading = 0.12f;
        /// <summary>Tiles around a building's middle where nothing wild stands.</summary>
        const float Cleared = 0.45f;
        /// <summary>Metres that a tree outside the view throws its shadow into it.</summary>
        const float ShadowReach = 30;

        static readonly int PlantsId = Shader.PropertyToID("_Plants");
        static readonly int Between = Shader.PropertyToID("_Between");
        static readonly int Autumn = Shader.PropertyToID("_Autumn");
        static readonly int Season = Shader.PropertyToID("_SeasonLook");

        [Serializable]
        public sealed class Model
        {
            public string name;
            /// <summary>From near to far. Trees have a third one, for shadows only.</summary>
            public Mesh[] versions;
            public Material bark;
            /// <summary>Colour of its leaves in autumn, black for evergreens; alpha is the share that falls.</summary>
            public Color autumn;
            /// <summary>Height of the middle of its far picture, and the picture's width. No width: not drawn far away.</summary>
            public float middle, width;
        }

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] SkyView sky;
        [SerializeField] Camera view;
        [SerializeField] ShadowRange shadowRange;
        [SerializeField] Material leaves;
        [SerializeField] Material far;
        /// <summary>Two shapes for each <see cref="PlantKind"/> in turn, but one for ferns.</summary>
        [SerializeField] Model[] models;

        [StructLayout(LayoutKind.Sequential)]
        struct Place
        {
            public Vector3 Position;
            public float Size;
            public Vector2 Turn;
            public float Tint, Model;
        }

        MeshCrowd _crowd;
        /// <summary>For each model its versions, each first as seen and then as shadow: the number in the crowd.</summary>
        int[] _meshes;
        float[] _nearTo, _midTo;
        ScatterMap<Plant> _map;
        Place[] _places;
        GraphicsBuffer _plants;
        Material _far;
        float _shadows;
        Vector3 _eye;
        readonly Plane[] _sides = new Plane[6];
        /// <summary>Numbers in the map of plants that don't stand now: in the way of a building, or felled.</summary>
        readonly HashSet<int> _cleared = new(), _felled = new();
        readonly HashSet<int> _hidden = new();
        readonly List<int> _found = new();
        /// <summary>How many trees stand in each stand that people fell.</summary>
        readonly Dictionary<long, int> _standing = new();
        bool _buildingsChanged;
        /// <summary>What was planted besides the wild plants. It comes first among the places.</summary>
        Place[] _planted = Array.Empty<Place>();
        /// <summary>Places kept for it: the wild plants follow from here.</summary>
        int _room;
        CancellationTokenSource _growing;

        /// <summary>A bush that belongs to a resource or a field.</summary>
        public struct Planted
        {
            public Vector3 Position;
            public float Size, Turn;
            /// <summary>Which of the two bushes.</summary>
            public int Shape;
        }

        /// <summary>Plants in this world.</summary>
        public int Count => _map?.All.Length ?? 0;
        /// <summary>How much of them is worked out for the land that is shown, from 0 to 1.</summary>
        public float Loaded => _map != null || _failed ? 1 : Mathf.Min(_loaded, 0.99f);
        volatile float _loaded;
        bool _failed;
        /// <summary>Plants drawn as meshes now, counting shadows on their own.</summary>
        public int Near => _crowd.Count;

        void OnEnable()
        {
            _far = new Material(far);
            _crowd = new MeshCrowd(MostPicked);
            _meshes = new int[models.Length * Versions * 2];
            for (var i = 0; i < _meshes.Length; i++)
            {
                var model = models[i / 2 / Versions];
                var version = i / 2 % Versions;
                if (version >= model.versions.Length) continue;
                var mesh = model.versions[version];
                // Bark first, then leaves; small plants are all leaves in some versions.
                var parts = new Material[mesh.subMeshCount];
                Array.Fill(parts, model.bark);
                parts[^1] = leaves;
                _meshes[i] = _crowd.Add(mesh, parts, i % 2 == 1);
                _crowd.Look(_meshes[i]).SetVector(Autumn, model.autumn.linear);
            }
            QualitySettings.activeQualityLevelChanged += OnQuality;
            OnQuality(0, QualitySettings.GetQualityLevel());
            landscape.Built += OnBuilt;
            client.Store.Spawned += OnEntity;
            client.Store.Despawned += OnEntity;
            client.Store.SnapshotApplied += OnSnapshot;
            client.Store.QuantityChanged += OnQuantity;
            if (landscape.Ready) OnBuilt();
        }

        void OnDisable()
        {
            QualitySettings.activeQualityLevelChanged -= OnQuality;
            landscape.Built -= OnBuilt;
            client.Store.Spawned -= OnEntity;
            client.Store.Despawned -= OnEntity;
            client.Store.SnapshotApplied -= OnSnapshot;
            client.Store.QuantityChanged -= OnQuantity;
            _growing?.Cancel();
            _map = null;
            _plants?.Dispose();
            _plants = null;
            _crowd.Dispose();
            Destroy(_far);
        }

        void OnEntity(WorldEntity entity) => _buildingsChanged |= entity.Record.Body is StructureBody or ResourceBody { Kind: ResourceKind.Wood };
        void OnSnapshot() => _buildingsChanged = true;

        void OnQuality(int before, int now)
        {
            float near = now > 0 ? 36 : 20, mid = now > 0 ? 130 : 70;
            _nearTo = new float[models.Length];
            _midTo = new float[models.Length];
            var pictures = new Vector4[FarModels];
            var autumns = new Vector4[FarModels];
            for (var m = 0; m < models.Length; m++)
            {
                var model = models[m];
                // Small plants change sooner, as they look smaller.
                var size = Mathf.Sqrt(Mathf.Max(model.width, 2.5f) / 14);
                _nearTo[m] = near * size;
                _midTo[m] = mid * size;
                _crowd.Look(MeshOf(m, 0, false)).SetVector(Between, new Vector4(-1, 0, _nearTo[m] * (1 - Fading), _nearTo[m]));
                _crowd.Look(MeshOf(m, 1, false)).SetVector(Between, new Vector4(_nearTo[m] * (1 - Fading), _nearTo[m], _midTo[m] * (1 - Fading), _midTo[m]));
                if (model.width <= 0) continue;
                pictures[m] = new Vector4(model.middle, model.width, _midTo[m] * (1 - Fading), _midTo[m]);
                autumns[m] = model.autumn.linear;
            }
            _far.SetVectorArray("_FarModels", pictures);
            _far.SetVectorArray("_FarAutumn", autumns);
        }

        int MeshOf(int model, int version, bool shadow) => _meshes[(model * Versions + version) * 2 + (shadow ? 1 : 0)];

        async void OnBuilt()
        {
            _growing?.Cancel();
            _growing = new CancellationTokenSource();
            var stop = _growing.Token;
            _map = null;
            _loaded = 0;
            _failed = false;
            try
            {
                await Grow(landscape.Grid, landscape.Heights, landscape.Seed, stop);
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                // The world can do without.
                _failed = true;
                Debug.LogException(e, this);
            }
        }

        async Awaitable Grow(TerrainGrid grid, HeightField heights, ulong seed, CancellationToken stop)
        {
            var (map, places) = await Arrange(grid, heights, seed, share =>
            {
                // What another land still strews does not count.
                if (!stop.IsCancellationRequested) _loaded = share;
            }, stop);
            stop.ThrowIfCancellationRequested();
            _hidden.Clear();
            _map = map;
            _buildingsChanged = true;
            Furnish(places);
        }

        /// <summary>Puts all plants in a new buffer, with room to plant more.</summary>
        void Furnish(ReadOnlySpan<Place> wild)
        {
            _room = Mathf.Max(_planted.Length * 3 / 2, 1024);
            var places = new Place[_room + wild.Length];
            _planted.CopyTo(places, 0);
            wild.CopyTo(places.AsSpan(_room));
            _places = places;
            _plants?.Dispose();
            _plants = new GraphicsBuffer(GraphicsBuffer.Target.Structured, places.Length, Marshal.SizeOf<Place>());
            _plants.SetData(places);
            _far.SetBuffer(PlantsId, _plants);
            _crowd.SetBuffer(PlantsId, _plants);
        }

        /// <summary>Sets all the bushes that are not wild.</summary>
        public void Plant(List<Planted> bushes)
        {
            var before = _planted.Length;
            _planted = new Place[bushes.Count];
            for (var i = 0; i < _planted.Length; i++)
            {
                var bush = bushes[i];
                _planted[i] = new Place
                {
                    Position = bush.Position,
                    Size = bush.Size,
                    Turn = new Vector2(Mathf.Cos(bush.Turn), Mathf.Sin(bush.Turn)),
                    Tint = Mathf.Repeat(bush.Turn * 0.618f, 1),
                    Model = (int)PlantKind.Bush * 2 + bush.Shape,
                };
            }
            if (_map == null) return;
            if (_planted.Length > _room)
            {
                Furnish(_places.AsSpan(_room));
                return;
            }
            _planted.CopyTo(_places, 0);
            if (before > _planted.Length) Array.Clear(_places, _planted.Length, before - _planted.Length);
            _plants.SetData(_places, 0, 0, Mathf.Max(before, _planted.Length));
        }

        static async Task<(ScatterMap<Plant>, Place[])> Arrange(TerrainGrid grid, HeightField heights, ulong seed, Action<float> strewn, CancellationToken stop)
        {
            var map = await ScatterMap<Plant>.Build(new PlantScatter(grid, heights, seed).Fill, heights, stop, strewn);
            var places = new Place[map.All.Length];
            await Work.For(places.Length, i =>
            {
                var plant = map.All[i];
                places[i] = new Place
                {
                    Position = new Vector3(TileSpace.ToMetres(plant.X), map.Ground[i], TileSpace.ToMetres(plant.Y)),
                    Size = plant.Size,
                    Turn = new Vector2(Mathf.Cos(plant.Turn), Mathf.Sin(plant.Turn)),
                    Tint = plant.Tint,
                    Model = (int)plant.Kind * 2 + (plant.Kind == PlantKind.Fern ? 0 : plant.Shape),
                };
            }, stop);
            return (map, places);
        }

        void LateUpdate()
        {
            var season = SeasonLook.At(sky.DayOfYear);
            Shader.SetGlobalVector(Season, new Vector4(season.Fresh, season.Autumn, season.Bare, season.Dry));
            if (_map == null) return;
            if (_buildingsChanged) Clear();
            Pick();
            Show();
        }

        /// <summary>Takes away what would stand inside a building and the felled trees, and brings back all others.</summary>
        void Clear()
        {
            _buildingsChanged = false;
            _cleared.Clear();
            _felled.Clear();
            _standing.Clear();
            foreach (var entity in client.Store.Entities.Values)
                if (entity.Record.Body is StructureBody) _map.Around(entity.X, entity.Y, Cleared, _cleared);
                else if (entity.Record.Body is ResourceBody { Kind: ResourceKind.Wood }) Fell(entity);
            _found.Clear();
            _found.AddRange(_hidden);
            foreach (var i in _found) Refresh(i);
            foreach (var i in _cleared) Refresh(i);
            foreach (var i in _felled) Refresh(i);
        }

        void OnQuantity(WorldEntity entity)
        {
            // Nothing is marked yet while plants are being worked out; all of it is when they are there.
            if (_map == null || _buildingsChanged || entity.Record.Body is not ResourceBody { Kind: ResourceKind.Wood }) return;
            if (!Fell(entity)) return;
            foreach (var i in _found) Refresh(i);
        }

        /// <summary>Marks the trees of a stand that are down, and says whether their number changed.</summary>
        bool Fell(WorldEntity entity)
        {
            _found.Clear();
            _map.OnTile((int)entity.X, (int)entity.Y, _found);
            _found.RemoveAll(i => !_map.All[i].IsTree);
            var up = ResourceLayout.TreesUp(_found.Count, ResourceLayout.Share(entity.Quantity, ((ResourceBody)entity.Record.Body).Capacity));
            if (_standing.TryGetValue(entity.Id, out var before) && before == up) return false;
            _standing[entity.Id] = up;
            for (var i = 0; i < _found.Count; i++)
                if (i < up) _felled.Remove(_found[i]);
                else _felled.Add(_found[i]);
            return true;
        }

        /// <summary>Shows or hides one wild plant.</summary>
        void Refresh(int i)
        {
            var hide = _cleared.Contains(i) || _felled.Contains(i);
            if (!(hide ? _hidden.Add(i) : _hidden.Remove(i))) return;
            _places[_room + i].Size = hide ? 0 : _map.All[i].Size;
            _plants.SetData(_places, _room + i, _room + i, 1);
        }

        void Pick()
        {
            _crowd.Clear();
            _eye = view.transform.position;
            _shadows = shadowRange.ForSmallThings;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            var reach = _shadows;
            foreach (var to in _midTo) reach = Mathf.Max(reach, to);
            const float cell = ScatterMap<Plant>.CellTiles * TileSpace.MetresPerTile;
            int x0 = Cell(_eye.x - reach, _map.Columns), x1 = Cell(_eye.x + reach, _map.Columns);
            int y0 = Cell(_eye.z - reach, _map.Rows), y1 = Cell(_eye.z + reach, _map.Rows);
            for (var y = y0; y <= y1; y++)
                for (var x = x0; x <= x1; x++)
                {
                    var away = new Vector2((x + 0.5f) * cell - _eye.x, (y + 0.5f) * cell - _eye.z).magnitude - cell * 0.75f;
                    if (away > reach) continue;
                    var (start, end) = _map.In(x, y, false);
                    for (var i = start; i < end; i++) Pick(_room + i);
                    if (away > _midTo[^1]) continue;
                    (start, end) = _map.In(x, y, true);
                    for (var i = start; i < end; i++) Pick(_room + i);
                }

            for (var i = 0; i < _planted.Length; i++) Pick(i);

            static int Cell(float metres, int cells) => Mathf.Clamp(Mathf.FloorToInt(metres / cell), 0, cells - 1);
        }

        void Pick(int i)
        {
            ref var place = ref _places[i];
            if (place.Size <= 0) return;
            var m = (int)place.Model;
            var model = models[m];
            var away = Vector3.Distance(_eye, place.Position);
            // Bushes' shadows are lost from sight before those of trees.
            var casts = model.width > 0 && away < (model.versions.Length < Versions ? _shadows * 0.4f : _shadows);
            if (away >= _midTo[m] && !casts) return;
            var radius = (model.width > 0 ? model.width * 0.5f : 1) * place.Size;
            var outside = Outside(place.Position + new Vector3(0, model.middle * place.Size, 0));
            if (outside < radius)
            {
                if (away < _nearTo[m]) _crowd.Pick(MeshOf(m, 0, false), i);
                if (away >= _nearTo[m] * (1 - Fading) && away < _midTo[m]) _crowd.Pick(MeshOf(m, 1, false), i);
            }
            if (casts && outside < radius + ShadowReach) _crowd.Pick(MeshOf(m, away < _nearTo[m] ? 1 : model.versions.Length - 1, true), i);
        }

        /// <summary>How far a point lies outside the camera's view, or less than 0 inside it.</summary>
        float Outside(Vector3 point)
        {
            var most = float.MinValue;
            // All but the far side, which is beyond every mesh.
            for (var i = 0; i < 5; i++) most = Mathf.Max(most, -_sides[i].GetDistanceToPoint(point));
            return most;
        }

        void Show()
        {
            _crowd.Show();
            var whole = new RenderParams(_far) { worldBounds = new Bounds(Vector3.zero, Vector3.one * 100_000), shadowCastingMode = ShadowCastingMode.Off, receiveShadows = true };
            Graphics.RenderPrimitives(whole, MeshTopology.Triangles, (_room + _map.SmallFrom) * 6);
        }
    }
}
