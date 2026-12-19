using System;
using System.Collections.Generic;
using System.Linq;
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
    /// Draws what the simulation's resources and buildings are put together from. Bushes are handed to
    /// <see cref="VegetationView"/>, which also fells the trees of a stand; the stumps are drawn here.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class PropView : MonoBehaviour
    {
        /// <summary>Room for things drawn at once, counted once as seen and once for shadows.</summary>
        const int MostPicked = 32768;
        const int RockVersions = 3;
        const float Fading = 0.12f;
        const float ShadowReach = 30;
        /// <summary>Distances to which things are drawn, for each metre of their radius.</summary>
        const float SmallMedium = 150, SmallHigh = 300, Large = 700;
        /// <summary>Deposits are seen from farther away than the land's own stones.</summary>
        const float RockFactor = 2;
        /// <summary>More changes than this at once are worked out in the background.</summary>
        const int AtOnce = 100;
        const float ReplantSeconds = 0.5f;

        static readonly int PlacesId = Shader.PropertyToID("_Stones");
        static readonly int Between = Shader.PropertyToID("_Between");

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] VegetationView vegetation;
        [SerializeField] StoneView stones;
        [SerializeField] ShadowRange shadowRange;
        [SerializeField] Camera view;
        [SerializeField] Material material;
        [SerializeField] Material ore;

        [StructLayout(LayoutKind.Sequential)]
        struct Place
        {
            public Vector3 Position;
            public float Size;
            public Quaternion Turn;
        }

        /// <summary>The things at one resource or building.</summary>
        sealed class Site
        {
            public long Id;
            public int Look;
            public Vector3 Centre;
            public Prop[] Props;
            public Place[] Places;
            /// <summary>Where its places begin in the buffer.</summary>
            public int From;
            /// <summary>How much of the resource is left, 0 to 1.</summary>
            public float Share;
            public bool HasBushes;
            /// <summary>Metres that a building fills; 0 for a resource.</summary>
            public float Filled;
            /// <summary>What a building stands on and hides.</summary>
            public bool[] Hidden;
        }

        sealed class Shape
        {
            public int Mesh;
            public float Radius;
            /// <summary>Distances to which each version is drawn, for a size of 1.</summary>
            public float[] To;
            public bool IsLarge, Casts;
        }

        static readonly int Looks = Stone.Shapes;

        MeshCrowd _crowd;
        /// <summary>For each <see cref="PropShape"/>, for each look; null for what is drawn elsewhere.</summary>
        readonly Shape[] _shapes = new Shape[PropShapes.Count * Looks];
        readonly List<Mesh> _drawn = new();
        readonly Dictionary<long, Site> _sites = new();
        readonly HashSet<long> _changed = new();
        Place[] _places = new Place[4096];
        int _used, _wasted;
        GraphicsBuffer _buffer;
        PlantScatter _scatter;
        bool _busy, _bushesChanged, _hidingChanged;
        /// <summary>Resources by tile; there is at most one on each.</summary>
        readonly Dictionary<(int, int), Site> _onTile = new();
        /// <summary>Floors of buildings that stand on a footing, by tile.</summary>
        readonly Dictionary<(int, int), List<Place>> _floors = new();
        /// <summary>Metres around the middle of a building that its floor surely covers.</summary>
        const float FloorReach = 2;
        float _replantAt;
        CancellationTokenSource _laying;
        Vector3 _eye;
        readonly Plane[] _sides = new Plane[6];

        /// <summary>Resources and buildings that are laid out.</summary>
        public int Count => _sites.Count;
        /// <summary>All that stands on the land that is shown has been laid out.</summary>
        public bool IsSettled => _scatter != null && !_busy && _changed.Count == 0;
        /// <summary>Things drawn now, counting shadows on their own.</summary>
        public int Near => _crowd.Count;

        void OnEnable()
        {
            _crowd = new MeshCrowd(MostPicked);
            for (var shape = (PropShape)0; (int)shape < PropShapes.Count; shape++) AddShape(shape);
            Upload();
            QualitySettings.activeQualityLevelChanged += OnQuality;
            OnQuality(0, QualitySettings.GetQualityLevel());
            landscape.Built += OnBuilt;
            client.Store.SnapshotApplied += OnSnapshot;
            client.Store.Spawned += OnEntity;
            client.Store.Reshaped += OnEntity;
            client.Store.Despawned += OnEntity;
            client.Store.QuantityChanged += OnQuantity;
            if (landscape.Ready) OnBuilt();
        }

        void OnDisable()
        {
            QualitySettings.activeQualityLevelChanged -= OnQuality;
            landscape.Built -= OnBuilt;
            client.Store.SnapshotApplied -= OnSnapshot;
            client.Store.Spawned -= OnEntity;
            client.Store.Reshaped -= OnEntity;
            client.Store.Despawned -= OnEntity;
            client.Store.QuantityChanged -= OnQuantity;
            Forget();
            _buffer.Dispose();
            _crowd.Dispose();
            foreach (var mesh in _drawn) Destroy(mesh);
            _drawn.Clear();
        }

        void AddShape(PropShape shape)
        {
            if (shape == PropShape.Bush) return;
            var at = (int)shape * Looks;
            if (PropShapes.IsDrawn(shape))
            {
                var mesh = MeshOf(shape);
                _drawn.Add(mesh);
                var bounds = mesh.bounds;
                var made = new Shape
                {
                    Radius = bounds.extents.magnitude,
                    To = new float[1],
                    IsLarge = shape is >= PropShape.LeanTo and <= PropShape.Furrow or PropShape.Frame or PropShape.BrokenWalls or PropShape.Course or PropShape.WideCourse or PropShape.RoundCourse,
                    Casts = shape is not (PropShape.Fruit or PropShape.Stubble or PropShape.Furrow or PropShape.ClayLump),
                    Mesh = _crowd.Add(mesh, new[] { material }, false),
                };
                _crowd.Add(mesh, new[] { material }, true);
                for (var look = 0; look < Looks; look++) _shapes[at + look] = made;
                return;
            }
            var kind = shape switch { PropShape.Cobble => StoneKind.Cobble, PropShape.Stone or PropShape.OreStone => StoneKind.Stone, _ => StoneKind.Boulder };
            for (var look = 0; look < Looks; look++)
            {
                var model = stones.ModelOf(kind, look);
                var paint = new[] { shape is PropShape.OreStone or PropShape.OreBoulder ? ore : model.material };
                var first = -1;
                for (var v = 0; v < RockVersions; v++)
                {
                    var mesh = _crowd.Add(model.versions[v], paint, false);
                    _crowd.Add(model.versions[v], paint, true);
                    if (v == 0) first = mesh;
                }
                _shapes[at + look] = new Shape { Mesh = first, Radius = Stone.RadiusOf(kind) * 1.4f, To = new float[RockVersions], Casts = true };
            }
        }

        static Mesh MeshOf(PropShape shape)
        {
            var sketch = PropShapes.Draw(shape);
            var mesh = new Mesh { name = shape.ToString() };
            mesh.SetVertices(sketch.Points.Select(p => new Vector3(p.X, p.Y, p.Z)).ToList());
            mesh.SetNormals(sketch.Normals.Select(p => new Vector3(p.X, p.Y, p.Z)).ToList());
            mesh.SetUVs(0, sketch.Across.Select(p => new Vector2(p.X, p.Y)).ToList());
            mesh.SetColors(sketch.Colours.Select(p => new Color(p.X, p.Y, p.Z, p.W)).ToList());
            mesh.SetTriangles(sketch.Triangles, 0);
            mesh.RecalculateBounds();
            mesh.UploadMeshData(true);
            return mesh;
        }

        void OnQuality(int before, int now)
        {
            for (var i = 0; i < _shapes.Length; i++)
            {
                if (_shapes[i] is not { } shape) continue;
                for (var v = 0; v < shape.To.Length; v++)
                {
                    shape.To[v] = shape.To.Length == 1
                        ? shape.Radius * (shape.IsLarge ? Large : now > 0 ? SmallHigh : SmallMedium)
                        : stones.ReachOf(i / Looks is (int)PropShape.Cobble ? StoneKind.Cobble : shape.Radius < 1 ? StoneKind.Stone : StoneKind.Boulder, v) * RockFactor;
                    var from = v == 0 ? 0 : shape.To[v - 1];
                    _crowd.Look(shape.Mesh + v * 2).SetVector(Between, new Vector4(v == 0 ? -1 : from * (1 - Fading), from, shape.To[v] * (1 - Fading), shape.To[v]));
                }
            }
        }

        void OnBuilt()
        {
            client.Tracks.Ground = landscape.Heights.At;
            Forget();
            _scatter = new PlantScatter(landscape.Grid, landscape.Heights, landscape.Seed);
            OnSnapshot();
        }

        void Forget()
        {
            _laying?.Cancel();
            _laying = new CancellationTokenSource();
            _busy = false;
            _sites.Clear();
            _changed.Clear();
            _used = _wasted = 0;
            _bushesChanged = true;
        }

        void OnSnapshot()
        {
            _changed.UnionWith(_sites.Keys);
            foreach (var entity in client.Store.Entities.Values) OnEntity(entity);
        }

        void OnEntity(WorldEntity entity)
        {
            if (!entity.IsMover) _changed.Add(entity.Id);
        }

        void OnQuantity(WorldEntity entity)
        {
            if (_sites.TryGetValue(entity.Id, out var site)) site.Share = ShareOf(entity);
        }

        static float ShareOf(WorldEntity entity) =>
            entity.Record.Body is ResourceBody resource ? ResourceLayout.Share(entity.Quantity, resource.Capacity) : 1;

        void LateUpdate()
        {
            // While a new land is being built, the old one and what stood on it stay.
            if (!landscape.Ready || _scatter == null || !ReferenceEquals(landscape.Grid, client.Store.Terrain) && _sites.Count == 0 && _changed.Count == 0) return;
            if (_changed.Count > 0 && !_busy) Settle();
            if (_hidingChanged && !_busy) Hide();
            if (_bushesChanged && !_busy && Time.unscaledTime >= _replantAt) Replant();
            Pick();
            _crowd.Show();
        }

        /// <summary>Lays out what is new or looks different now, and drops what is gone.</summary>
        void Settle()
        {
            var ask = new List<(long Id, Body Body, float X, float Y, int Look)>();
            foreach (var id in _changed)
            {
                _sites.TryGetValue(id, out var site);
                if (!client.Store.Entities.TryGetValue(id, out var entity) || entity.IsMover)
                {
                    if (site != null) Drop(site);
                    continue;
                }
                var look = entity.Record.Body switch
                {
                    StructureBody s => StructureLayout.LookOf(s),
                    ResourceBody r => (int)r.Kind,
                    _ => 0,
                };
                if (site != null && site.Look == look) site.Share = ShareOf(entity);
                else ask.Add((id, entity.Record.Body, entity.X, entity.Y, look));
            }
            _changed.Clear();
            if (ask.Count > AtOnce) SettleLater(ask);
            else Take(ask.Select(a => LayOut(landscape.Heights, _scatter, a.Id, a.Body, a.X, a.Y, a.Look)).ToList());
        }

        async void SettleLater(List<(long Id, Body Body, float X, float Y, int Look)> ask)
        {
            _busy = true;
            var stop = _laying.Token;
            var (heights, scatter) = (landscape.Heights, _scatter);
            try
            {
                var made = new Site[ask.Count];
                await Work.For(made.Length, i =>
                {
                    var a = ask[i];
                    made[i] = LayOut(heights, scatter, a.Id, a.Body, a.X, a.Y, a.Look);
                }, stop);
                stop.ThrowIfCancellationRequested();
                Take(made.ToList());
                _busy = false;
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                _busy = false;
                Debug.LogException(e, this);
            }
        }

        static Site LayOut(HeightField heights, PlantScatter scatter, long id, Body body, float x, float y, int look)
        {
            List<Prop> props;
            switch (body)
            {
                case StructureBody structure:
                    var (atX, atY) = (x, y);
                    props = StructureLayout.Of(structure, id, (east, north) => heights.At(atX + TileSpace.ToTiles(east), atY + TileSpace.ToTiles(north)));
                    break;
                case ResourceBody resource:
                    int tileX = (int)x, tileY = (int)y;
                    var trees = new List<Plant>();
                    if (resource.Kind == ResourceKind.Wood)
                    {
                        scatter.Fill(tileX, tileY, trees);
                        trees.RemoveAll(p => !p.IsTree);
                    }
                    props = ResourceLayout.Of(resource.Kind, id, tileX, tileY, trees);
                    (x, y) = (tileX + 0.5f, tileY + 0.5f);
                    break;
                default:
                    props = new List<Prop>();
                    break;
            }
            var site = new Site
            {
                Id = id,
                Look = look,
                Centre = new Vector3(TileSpace.ToMetres(x), heights.At(x, y), TileSpace.ToMetres(y)),
                Props = props.ToArray(),
                Places = new Place[props.Count],
                Hidden = new bool[props.Count],
                Filled = body is StructureBody s ? StructureLayout.Filled(s) : 0,
                HasBushes = props.Exists(p => p.Shape == PropShape.Bush),
            };
            for (var i = 0; i < props.Count; i++) site.Places[i] = PlaceOf(heights, x, y, props[i]);
            return site;
        }

        static Place PlaceOf(HeightField heights, float x, float y, Prop prop)
        {
            x += TileSpace.ToTiles(prop.East);
            y += TileSpace.ToTiles(prop.North);
            var ground = prop.Floor ?? heights.At(x, y);
            var turn = Quaternion.AngleAxis(prop.Turn * Mathf.Rad2Deg, Vector3.up);
            if (prop.Lies)
            {
                var reach = TileSpace.ToTiles(0.5f);
                float west = heights.At(x - reach, y), east = heights.At(x + reach, y), south = heights.At(x, y - reach), north = heights.At(x, y + reach);
                turn = Quaternion.FromToRotation(Vector3.up, new Vector3(west - east, TileSpace.ToMetres(2 * reach), south - north).normalized) * turn;
            }
            // Rocks lie in the ground, not on it.
            var sinks = prop.Shape switch { PropShape.Boulder or PropShape.OreBoulder => 0.4f, PropShape.Cobble or PropShape.Stone or PropShape.OreStone => 0.07f, _ => 0 };
            return new Place
            {
                Position = new Vector3(TileSpace.ToMetres(x), ground + prop.Lift - sinks * prop.Size, TileSpace.ToMetres(y)),
                Size = prop.Size,
                Turn = turn,
            };
        }

        void Take(List<Site> made)
        {
            foreach (var site in made)
            {
                if (_sites.TryGetValue(site.Id, out var old)) Drop(old);
                // It may have gone while this was worked out.
                if (!client.Store.Entities.TryGetValue(site.Id, out var entity)) continue;
                site.Share = ShareOf(entity);
                _sites[site.Id] = site;
                _bushesChanged |= site.HasBushes;
                _hidingChanged = true;
            }
            var need = made.Sum(s => s.Places.Length);
            if (_used + need > _places.Length || _wasted > _places.Length / 2)
            {
                Pack();
                return;
            }
            var from = _used;
            foreach (var site in made) Append(site);
            if (_used > from) _buffer.SetData(_places, from, from, _used - from);
        }

        void Append(Site site)
        {
            site.From = _used;
            site.Places.CopyTo(_places, _used);
            _used += site.Places.Length;
        }

        /// <summary>Writes all places anew, without gaps and with room for more.</summary>
        void Pack()
        {
            var need = _sites.Values.Sum(s => s.Places.Length);
            if (need * 5 / 4 > _places.Length) _places = new Place[need * 3 / 2];
            _used = _wasted = 0;
            foreach (var site in _sites.Values) Append(site);
            Upload();
        }

        void Upload()
        {
            if (_buffer == null || !_buffer.IsValid() || _buffer.count != _places.Length)
            {
                _buffer?.Dispose();
                _buffer = new GraphicsBuffer(GraphicsBuffer.Target.Structured, _places.Length, Marshal.SizeOf<Place>());
                _crowd.SetBuffer(PlacesId, _buffer);
            }
            _buffer.SetData(_places);
        }

        void Drop(Site site)
        {
            _sites.Remove(site.Id);
            _wasted += site.Places.Length;
            _bushesChanged |= site.HasBushes;
            _hidingChanged = true;
        }

        /// <summary>Hides what would stick out of a building that was put up on a resource.</summary>
        void Hide()
        {
            _hidingChanged = false;
            _onTile.Clear();
            _floors.Clear();
            foreach (var site in _sites.Values)
            {
                AddFloors(site);
                if (client.Store.Entities.TryGetValue(site.Id, out var entity) && entity.Record.Body is ResourceBody) _onTile[TileOf(site)] = site;
                Array.Clear(site.Hidden, 0, site.Hidden.Length);
            }
            foreach (var building in _sites.Values)
            {
                if (building.Filled <= 0) continue;
                var (x, y) = TileOf(building);
                for (var j = -1; j <= 1; j++)
                    for (var i = -1; i <= 1; i++)
                    {
                        if (!_onTile.TryGetValue((x + i, y + j), out var site)) continue;
                        for (var k = 0; k < site.Places.Length; k++)
                        {
                            var away = site.Places[k].Position - building.Centre;
                            site.Hidden[k] |= away.x * away.x + away.z * away.z < building.Filled * building.Filled;
                        }
                    }
            }
            _bushesChanged = true;

            static (int, int) TileOf(Site site) => ((int)TileSpace.ToTiles(site.Centre.x), (int)TileSpace.ToTiles(site.Centre.z));
        }

        void AddFloors(Site site)
        {
            for (var i = 0; i < site.Props.Length; i++)
            {
                if (Footing.Of(site.Props[i].Shape) == null) continue;
                var at = site.Places[i];
                var tile = ((int)TileSpace.ToTiles(at.Position.x), (int)TileSpace.ToTiles(at.Position.z));
                if (!_floors.TryGetValue(tile, out var here)) _floors[tile] = here = new List<Place>();
                here.Add(at);
            }
        }

        /// <summary>Height of the floor someone at this place stands on, or null outside buildings.</summary>
        public float? FloorAt(Vector3 place)
        {
            int x = (int)TileSpace.ToTiles(place.x - FloorReach), y = (int)TileSpace.ToTiles(place.z - FloorReach);
            int toX = (int)TileSpace.ToTiles(place.x + FloorReach), toY = (int)TileSpace.ToTiles(place.z + FloorReach);
            for (var j = y; j <= toY; j++)
                for (var i = x; i <= toX; i++)
                {
                    if (!_floors.TryGetValue((i, j), out var here)) continue;
                    foreach (var floor in here)
                    {
                        float east = floor.Position.x - place.x, north = floor.Position.z - place.z;
                        if (east * east + north * north < FloorReach * FloorReach) return floor.Position.y;
                    }
                }
            return null;
        }

        void Replant()
        {
            _bushesChanged = false;
            _replantAt = Time.unscaledTime + ReplantSeconds;
            var bushes = new List<VegetationView.Planted>();
            foreach (var site in _sites.Values)
                if (site.HasBushes)
                    for (var i = 0; i < site.Props.Length; i++)
                        if (site.Props[i].Shape == PropShape.Bush && !site.Hidden[i])
                            bushes.Add(new VegetationView.Planted { Position = site.Places[i].Position, Size = site.Places[i].Size, Turn = site.Props[i].Turn, Shape = site.Props[i].Variant });
            vegetation.Plant(bushes);
        }

        void Pick()
        {
            _crowd.Clear();
            _eye = view.transform.position;
            float small = shadowRange.ForSmallThings, large = shadowRange.Now;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            foreach (var site in _sites.Values)
            {
                // All of it is within a tile of its middle.
                var outside = Outside(site.Centre) - TileSpace.MetresPerTile;
                if (outside > ShadowReach) continue;
                var away = Vector3.Distance(_eye, site.Centre);
                for (var i = 0; i < site.Props.Length; i++)
                {
                    ref var prop = ref site.Props[i];
                    if (_shapes[(int)prop.Shape * Looks + prop.Variant] is not { } shape || site.Hidden[i] || !prop.ShownAt(site.Share)) continue;
                    var to = shape.To;
                    if (away - TileSpace.MetresPerTile > to[^1] * prop.Size) continue;
                    Pick(shape, site.From + i, shape.IsLarge ? large : small);
                }
            }
        }

        void Pick(Shape shape, int place, float shadows)
        {
            ref var at = ref _places[place];
            // As the shader does, counts a small thing as farther away.
            var away = Vector3.Distance(_eye, at.Position) / at.Size;
            var to = shape.To;
            if (away >= to[^1]) return;
            var radius = shape.Radius * at.Size;
            var outside = Outside(at.Position);
            var casts = shape.Casts && away * at.Size < shadows;
            if (outside > radius + (casts ? ShadowReach : 0)) return;
            var version = 0;
            while (away >= to[version]) version++;
            if (casts) _crowd.Pick(shape.Mesh + version * 2 + 1, place);
            if (outside > radius) return;
            _crowd.Pick(shape.Mesh + version * 2, place);
            if (version < to.Length - 1 && away > to[version] * (1 - Fading)) _crowd.Pick(shape.Mesh + version * 2 + 2, place);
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
