using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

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
        static readonly int Picked = Shader.PropertyToID("_Picked");
        static readonly int PickedFrom = Shader.PropertyToID("_PickedFrom");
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

        sealed class Draw
        {
            public Mesh Mesh;
            public Material Bark;
            public bool Shadow;
            public readonly List<uint> Plants = new();
            public readonly MaterialPropertyBlock Look = new();
        }

        /// <summary>For each model its versions, each first as seen and then as shadow.</summary>
        Draw[] _draws;
        float[] _nearTo, _midTo;
        PlantMap _map;
        Place[] _places;
        GraphicsBuffer _plants, _picked;
        Material _far;
        uint[] _picks;
        int _count;
        float _shadows;
        Vector3 _eye;
        readonly Plane[] _sides = new Plane[6];
        readonly List<int> _hidden = new(), _cleared = new();
        bool _buildingsChanged;
        CancellationTokenSource _growing;

        /// <summary>Plants in this world.</summary>
        public int Count => _map?.Plants.Length ?? 0;
        /// <summary>Plants drawn as meshes now, counting shadows on their own.</summary>
        public int Near => _count;

        void OnEnable()
        {
            _far = new Material(far);
            _picked = new GraphicsBuffer(GraphicsBuffer.Target.Structured, MostPicked, sizeof(uint));
            _picks = new uint[MostPicked];
            _draws = new Draw[models.Length * Versions * 2];
            for (var i = 0; i < _draws.Length; i++)
            {
                var model = models[i / 2 / Versions];
                var version = i / 2 % Versions;
                if (version >= model.versions.Length) continue;
                var draw = _draws[i] = new Draw { Mesh = model.versions[version], Bark = model.bark, Shadow = i % 2 == 1 };
                draw.Look.SetBuffer(Picked, _picked);
                draw.Look.SetVector(Autumn, model.autumn.linear);
            }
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
            _growing?.Cancel();
            _map = null;
            _plants?.Dispose();
            _plants = null;
            _picked.Dispose();
            Destroy(_far);
        }

        void OnEntity(WorldEntity entity) => _buildingsChanged |= entity.Record.Body is StructureBody;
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
                At(m, 0, false).Look.SetVector(Between, new Vector4(-1, 0, _nearTo[m] * (1 - Fading), _nearTo[m]));
                At(m, 1, false).Look.SetVector(Between, new Vector4(_nearTo[m] * (1 - Fading), _nearTo[m], _midTo[m] * (1 - Fading), _midTo[m]));
                if (model.width <= 0) continue;
                pictures[m] = new Vector4(model.middle, model.width, _midTo[m] * (1 - Fading), _midTo[m]);
                autumns[m] = model.autumn.linear;
            }
            _far.SetVectorArray("_FarModels", pictures);
            _far.SetVectorArray("_FarAutumn", autumns);
        }

        Draw At(int model, int version, bool shadow) => _draws[(model * Versions + version) * 2 + (shadow ? 1 : 0)];

        async void OnBuilt()
        {
            _growing?.Cancel();
            _growing = new CancellationTokenSource();
            var stop = _growing.Token;
            _map = null;
            try
            {
                await Grow(landscape.Grid, landscape.Heights, landscape.Seed, stop);
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                Debug.LogException(e, this);
            }
        }

        async Awaitable Grow(TerrainGrid grid, HeightField heights, ulong seed, CancellationToken stop)
        {
            var (map, places) = await Task.Run(() => Arrange(grid, heights, seed, stop), stop);
            stop.ThrowIfCancellationRequested();
            _plants?.Dispose();
            _plants = new GraphicsBuffer(GraphicsBuffer.Target.Structured, Mathf.Max(places.Length, 1), Marshal.SizeOf<Place>());
            _plants.SetData(places);
            _far.SetBuffer(PlantsId, _plants);
            foreach (var draw in _draws) draw?.Look.SetBuffer(PlantsId, _plants);
            _hidden.Clear();
            _places = places;
            _map = map;
            _buildingsChanged = true;
        }

        static (PlantMap, Place[]) Arrange(TerrainGrid grid, HeightField heights, ulong seed, CancellationToken stop)
        {
            var map = new PlantMap(new PlantScatter(grid, heights, seed), heights, stop);
            var places = new Place[map.Plants.Length];
            for (var i = 0; i < places.Length; i++)
            {
                var plant = map.Plants[i];
                places[i] = new Place
                {
                    Position = new Vector3(TileSpace.ToMetres(plant.X), map.Ground[i], TileSpace.ToMetres(plant.Y)),
                    Size = plant.Size,
                    Turn = new Vector2(Mathf.Cos(plant.Turn), Mathf.Sin(plant.Turn)),
                    Tint = plant.Tint,
                    Model = (int)plant.Kind * 2 + (plant.Kind == PlantKind.Fern ? 0 : plant.Shape),
                };
            }
            return (map, places);
        }

        void LateUpdate()
        {
            var season = SeasonLook.At(sky.DayOfYear);
            Shader.SetGlobalVector(Season, new Vector4(season.Fresh, season.Autumn, season.Bare, season.Dry));
            if (_map == null) return;
            if (_buildingsChanged) ClearForBuildings();
            Pick();
            Show();
        }

        /// <summary>Takes away what would stand inside a building, and brings back what stood in one that is gone.</summary>
        void ClearForBuildings()
        {
            _buildingsChanged = false;
            _cleared.Clear();
            foreach (var entity in client.Store.Entities.Values)
                if (entity.Record.Body is StructureBody) _map.Around(entity.X, entity.Y, Cleared, _cleared);
            foreach (var i in _hidden) _places[i].Size = _map.Plants[i].Size;
            foreach (var i in _cleared) _places[i].Size = 0;
            foreach (var i in _hidden) _plants.SetData(_places, i, i, 1);
            foreach (var i in _cleared) _plants.SetData(_places, i, i, 1);
            _hidden.Clear();
            _hidden.AddRange(_cleared);
        }

        void Pick()
        {
            foreach (var draw in _draws) draw?.Plants.Clear();
            _count = 0;
            _eye = view.transform.position;
            _shadows = GraphicsSettings.currentRenderPipeline is UniversalRenderPipelineAsset pipeline ? pipeline.shadowDistance : 0;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            var reach = _shadows;
            foreach (var to in _midTo) reach = Mathf.Max(reach, to);
            const float cell = PlantMap.CellTiles * TileSpace.MetresPerTile;
            int x0 = Cell(_eye.x - reach, _map.Columns), x1 = Cell(_eye.x + reach, _map.Columns);
            int y0 = Cell(_eye.z - reach, _map.Rows), y1 = Cell(_eye.z + reach, _map.Rows);
            for (var y = y0; y <= y1; y++)
                for (var x = x0; x <= x1; x++)
                {
                    var away = new Vector2((x + 0.5f) * cell - _eye.x, (y + 0.5f) * cell - _eye.z).magnitude - cell * 0.75f;
                    if (away > reach) continue;
                    var (start, end) = _map.In(x, y, false);
                    for (var i = start; i < end; i++) Pick(i);
                    if (away > _midTo[^1]) continue;
                    (start, end) = _map.In(x, y, true);
                    for (var i = start; i < end; i++) Pick(i);
                }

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
                if (away < _nearTo[m]) Take(m, 0, false, i);
                if (away >= _nearTo[m] * (1 - Fading) && away < _midTo[m]) Take(m, 1, false, i);
            }
            if (casts && outside < radius + ShadowReach) Take(m, away < _nearTo[m] ? 1 : model.versions.Length - 1, true, i);
        }

        void Take(int model, int version, bool shadow, int i)
        {
            if (_count >= MostPicked) return;
            At(model, version, shadow).Plants.Add((uint)i);
            _count++;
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
            var bounds = new Bounds(Vector3.zero, Vector3.one * 100_000);
            var from = 0;
            foreach (var draw in _draws)
            {
                if (draw == null || draw.Plants.Count == 0) continue;
                draw.Plants.CopyTo(_picks, from);
                draw.Look.SetInteger(PickedFrom, from);
                from += draw.Plants.Count;
                // Bark first, then leaves; small plants are all leaves in some versions.
                var last = draw.Mesh.subMeshCount - 1;
                for (var part = 0; part <= last; part++)
                {
                    var how = new RenderParams(part == last ? leaves : draw.Bark)
                    {
                        worldBounds = bounds,
                        matProps = draw.Look,
                        shadowCastingMode = draw.Shadow ? ShadowCastingMode.ShadowsOnly : ShadowCastingMode.Off,
                        receiveShadows = true,
                    };
                    if (draw.Mesh.GetIndexCount(part) > 0) Graphics.RenderMeshPrimitives(how, draw.Mesh, part, draw.Plants.Count);
                }
            }
            if (from > 0) _picked.SetData(_picks, 0, 0, from);
            if (_map.FernsFrom == 0) return;
            var whole = new RenderParams(_far) { worldBounds = bounds, shadowCastingMode = ShadowCastingMode.Off, receiveShadows = true };
            Graphics.RenderPrimitives(whole, MeshTopology.Triangles, _map.FernsFrom * 6);
        }
    }
}
