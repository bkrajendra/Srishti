using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Draws the host's land and water: a grid of Unity terrains at true scale, with water surfaces.
    /// Shapes are worked out on background threads; the scene gets one block per frame.
    /// </summary>
    public sealed class LandscapeView : MonoBehaviour
    {
        /// <summary>Most tiles along a terrain block's side.</summary>
        const int BlockTiles = 40;
        const int HeightSamples = 257;
        const int CoverSamples = 256;

        static readonly int CoverA = Shader.PropertyToID("_CoverA");
        static readonly int CoverB = Shader.PropertyToID("_CoverB");

        [SerializeField] WorldClient client;
        [SerializeField] Material terrainMaterial;
        [SerializeField] Material waterMaterial;

        readonly List<UnityEngine.Object> _owned = new();
        GameObject _root;
        TerrainGrid _grid;
        ulong _seed;
        CancellationTokenSource _building;

        /// <summary>Heights of the land that is shown, or null before the first world.</summary>
        public HeightField Heights { get; private set; }
        public bool Ready { get; private set; }
        /// <summary>The map and the seed of the land that is shown.</summary>
        public TerrainGrid Grid { get; private set; }
        public ulong Seed { get; private set; }
        /// <summary>The blocks of land, for what grows on them.</summary>
        public IReadOnlyList<Piece> Pieces => _pieces;
        /// <summary>A new land is being worked out or built; until it is there the old one, if any, is shown.</summary>
        public bool IsBuilding { get; private set; }
        /// <summary>How much of the new land is worked out, and how much of it is in the scene, from 0 to 1.</summary>
        public float Shaped => IsBuilding ? _shaped : Ready ? 1 : 0;
        public float Placed => IsBuilding ? _placed : Ready ? 1 : 0;
        /// <summary>The land could not be built.</summary>
        public bool HasFailed { get; private set; }
        volatile float _shaped;
        float _placed;
        /// <summary>A new land is complete.</summary>
        public event Action Built;

        readonly List<Piece> _pieces = new();

        public sealed class Piece
        {
            public Vector3 Corner, Size;
            /// <summary>Heights above the corner, as shares of the size.</summary>
            public Texture2D Heights;
            public Texture2D CoverA, CoverB;
        }

        sealed class Block
        {
            public int X, Y;
            public float[,] Heights;
            /// <summary>The same with a margin of one sample, while it is worked out.</summary>
            public float[,] Around;
            /// <summary>Shares of ground layers 0 to 3, and 4 to 7.</summary>
            public Color32[] CoverA, CoverB;
            public WaterSurface Water;
        }

        /// <summary>Height of the ground, or of the water over it, at scene x, z.</summary>
        public float SurfaceAt(float x, float z) => Heights.SurfaceAt(TileSpace.ToTiles(x), TileSpace.ToTiles(z));

        /// <summary>Where a place in tiles is in the scene.</summary>
        public Vector3 OnSurface(float x, float y) => new(TileSpace.ToMetres(x), Heights.SurfaceAt(x, y), TileSpace.ToMetres(y));

        void OnEnable()
        {
            QualitySettings.activeQualityLevelChanged += OnQuality;
            OnQuality(0, QualitySettings.GetQualityLevel());
            client.Store.SnapshotApplied += OnSnapshot;
            if (client.Store.HasWorld) OnSnapshot();
        }

        void OnDisable()
        {
            QualitySettings.activeQualityLevelChanged -= OnQuality;
            client.Store.SnapshotApplied -= OnSnapshot;
            _building?.Cancel();
        }

        void OnDestroy() => Clear();

        static void OnQuality(int before, int now)
        {
            // Every level above Medium, the lowest, affords more waves and finer reflections.
            if (now > 0) Shader.EnableKeyword("_FINE_WATER");
            else Shader.DisableKeyword("_FINE_WATER");
        }

        async void OnSnapshot()
        {
            var grid = client.Store.Terrain;
            var seed = client.Store.Status.Seed;
            // Every reconnect brings a snapshot, nearly always of the same land.
            if (_grid != null && seed == _seed && Same(grid, _grid)) return;
            _building?.Cancel();
            _building = new CancellationTokenSource();
            var stop = _building.Token;
            _grid = grid;
            _seed = seed;
            (IsBuilding, HasFailed) = (true, false);
            _shaped = _placed = 0;
            try
            {
                await Build(grid, seed, stop);
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                _grid = null;
                HasFailed = true;
                Debug.LogException(e, this);
            }
            finally
            {
                // Another land may be on its way already.
                if (!stop.IsCancellationRequested) IsBuilding = false;
            }
        }

        static bool Same(TerrainGrid a, TerrainGrid b) =>
            a.Width == b.Width && a.Height == b.Height
            && a.Tiles.SequenceEqual(b.Tiles) && a.Elevation.SequenceEqual(b.Elevation);

        async Awaitable Build(TerrainGrid grid, ulong seed, CancellationToken stop)
        {
            var columns = Mathf.CeilToInt(grid.Width / (float)BlockTiles);
            var rows = Mathf.CeilToInt(grid.Height / (float)BlockTiles);
            var (heights, blocks) = await Shape(grid, seed, columns, rows, share =>
            {
                if (!stop.IsCancellationRequested) _shaped = share;
            }, stop);
            _shaped = 1;
            // The await returns to the main thread, where this object may be gone by now.
            stop.ThrowIfCancellationRequested();

            Clear();
            Ready = false;
            Heights = heights;
            Grid = grid;
            Seed = seed;
            _root = new GameObject("Landscape");
            _root.transform.SetParent(transform, false);
            var size = new Vector3(
                TileSpace.ToMetres(grid.Width) / columns,
                heights.Highest - heights.Lowest,
                TileSpace.ToMetres(grid.Height) / rows);
            var terrains = new Terrain[columns, rows];
            foreach (var block in blocks)
            {
                terrains[block.X, block.Y] = AddTerrain(block, size, heights.Lowest);
                AddWater(block);
                _placed += 1f / blocks.Length;
                await Awaitable.NextFrameAsync(stop);
            }
            for (var y = 0; y < rows; y++)
                for (var x = 0; x < columns; x++)
                    terrains[x, y].SetNeighbors(
                        x > 0 ? terrains[x - 1, y] : null,
                        y < rows - 1 ? terrains[x, y + 1] : null,
                        x < columns - 1 ? terrains[x + 1, y] : null,
                        y > 0 ? terrains[x, y - 1] : null);
            Ready = true;
            Built?.Invoke();
        }

        static async Task<(HeightField, Block[])> Shape(TerrainGrid grid, ulong seed, int columns, int rows, Action<float> shaped, CancellationToken stop)
        {
            var heights = await Work.Run(() => new HeightField(grid, seed), stop);
            shaped(0.05f);
            var cover = await Work.Run(() => new GroundCover(grid, heights, seed), stop);
            var flow = await Work.Run(() => new WaterFlow(heights.Water, grid.Width, grid.Height), stop);
            shaped(0.1f);
            var range = heights.Highest - heights.Lowest;
            var tilesX = grid.Width / (float)columns;
            var tilesY = grid.Height / (float)rows;
            const int steps = HeightSamples - 1;
            // One sample more on every side, so neighbours find the same slope on their shared edge.
            const int aroundRows = HeightSamples + 2;
            float stepX = tilesX / steps, stepY = tilesY / steps;
            var blocks = new Block[columns * rows];
            for (var i = 0; i < blocks.Length; i++)
                blocks[i] = new Block
                {
                    X = i % columns, Y = i / columns,
                    Around = new float[aroundRows, aroundRows],
                    CoverA = new Color32[CoverSamples * CoverSamples],
                    CoverB = new Color32[CoverSamples * CoverSamples],
                };

            // Row by row, so that a browser can draw in between.
            await Work.For(blocks.Length * aroundRows, i =>
            {
                var block = blocks[i / aroundRows];
                heights.FillRow(block.Around, i % aroundRows, block.X * steps - 1, block.Y * steps - 1, stepX, stepY, heights.Lowest, range);
            }, stop, share => shaped(0.1f + 0.4f * share));

            await Work.For(blocks.Length * CoverSamples, i =>
            {
                var block = blocks[i / CoverSamples];
                var around = block.Around;
                var y = i % CoverSamples;
                var weights = new float[GroundCover.LayerCount];
                for (var x = 0; x < CoverSamples; x++)
                {
                    // The outer samples lie on the block's edges, so neighbours agree there.
                    float u = x / (CoverSamples - 1f), v = y / (CoverSamples - 1f);
                    int hx = 1 + Mathf.RoundToInt(u * steps), hy = 1 + Mathf.RoundToInt(v * steps);
                    var east = (around[hy, hx + 1] - around[hy, hx - 1]) * range / TileSpace.ToMetres(2 * stepX);
                    var north = (around[hy + 1, hx] - around[hy - 1, hx]) * range / TileSpace.ToMetres(2 * stepY);
                    cover.WeightsAt((block.X + u) * tilesX, (block.Y + v) * tilesY,
                        heights.Lowest + around[hy, hx] * range, Mathf.Sqrt(east * east + north * north), weights);
                    var at = y * CoverSamples + x;
                    block.CoverA[at] = new Color(weights[0], weights[1], weights[2], weights[3]);
                    block.CoverB[at] = new Color(weights[4], weights[5], weights[6], weights[7]);
                }
            }, stop, share => shaped(0.5f + 0.4f * share));

            await Work.For(blocks.Length, i =>
            {
                var block = blocks[i];
                block.Heights = new float[HeightSamples, HeightSamples];
                for (var y = 0; y < HeightSamples; y++)
                    for (var x = 0; x < HeightSamples; x++)
                        block.Heights[y, x] = block.Around[y + 1, x + 1];
                block.Around = null;
                // Cells run from -1, half a tile before the first centre.
                int Cell(int b, int count, int size) => b == 0 ? -1 : b == count ? size : b * size / count;
                block.Water = WaterSurface.Build(heights, flow,
                    Cell(block.X, columns, grid.Width), Cell(block.Y, rows, grid.Height),
                    Cell(block.X + 1, columns, grid.Width), Cell(block.Y + 1, rows, grid.Height));
            }, stop, share => shaped(0.9f + 0.1f * share));
            return (heights, blocks);
        }

        Terrain AddTerrain(Block block, Vector3 size, float lowest)
        {
            var data = Own(new TerrainData
            {
                name = $"Land {block.X},{block.Y}",
                heightmapResolution = HeightSamples,
                // The ground shader has its own cover maps.
                alphamapResolution = 16,
                baseMapResolution = 16,
            });
            // Setting the resolution resets the size.
            data.size = size;
            data.SetHeights(0, 0, block.Heights);

            var go = Terrain.CreateTerrainGameObject(data);
            go.name = data.name;
            go.transform.SetParent(_root.transform, false);
            go.transform.localPosition = new Vector3(block.X * size.x, lowest, block.Y * size.z);
            var terrain = go.GetComponent<Terrain>();
            terrain.materialTemplate = terrainMaterial;
            // Instanced terrain is cheaper, but in a built player Unity 6000.7.0f1 leaves its normal map null
            // for terrain made at run time, and the land gets no sunlight.
            terrain.drawInstanced = false;
            terrain.allowAutoConnect = false;
            terrain.heightmapPixelError = 4;
            // Always the full material; there is no baked far version.
            terrain.basemapDistance = 20000;
            terrain.shadowCastingMode = ShadowCastingMode.On;
            terrain.reflectionProbeUsage = ReflectionProbeUsage.Off;
            var look = new MaterialPropertyBlock();
            var piece = new Piece
            {
                Corner = go.transform.localPosition,
                Size = size,
                Heights = HeightMap(block.Heights),
                CoverA = CoverMap(block.CoverA),
                CoverB = CoverMap(block.CoverB),
            };
            _pieces.Add(piece);
            look.SetTexture(CoverA, piece.CoverA);
            look.SetTexture(CoverB, piece.CoverB);
            terrain.SetSplatMaterialPropertyBlock(look);
            return terrain;
        }

        Texture2D HeightMap(float[,] heights)
        {
            var map = Own(new Texture2D(HeightSamples, HeightSamples, TextureFormat.R16, false, true) { name = "Heights", wrapMode = TextureWrapMode.Clamp });
            var data = map.GetPixelData<ushort>(0);
            for (var y = 0; y < HeightSamples; y++)
                for (var x = 0; x < HeightSamples; x++)
                    data[y * HeightSamples + x] = (ushort)(Mathf.Clamp01(heights[y, x]) * 65535 + 0.5f);
            map.Apply(false, true);
            return map;
        }

        Texture2D CoverMap(Color32[] shares)
        {
            var map = Own(new Texture2D(CoverSamples, CoverSamples, TextureFormat.RGBA32, true, true) { name = "Cover", wrapMode = TextureWrapMode.Clamp });
            map.SetPixels32(shares);
            map.Apply(true, true);
            return map;
        }

        void AddWater(Block block)
        {
            var p = block.Water.Positions;
            if (p.Count == 0) return;
            var mesh = Own(new Mesh { name = $"Water {block.X},{block.Y}" });
            mesh.SetVertices(Enumerable.Range(0, p.Count / 3).Select(i => new Vector3(p[i * 3], p[i * 3 + 1], p[i * 3 + 2])).ToList());
            mesh.SetTriangles(block.Water.Triangles, 0);
            var f = block.Water.Flow;
            mesh.SetUVs(0, Enumerable.Range(0, f.Count / 2).Select(i => new Vector2(f[i * 2], f[i * 2 + 1])).ToList());
            mesh.RecalculateNormals();
            mesh.UploadMeshData(true);
            var go = new GameObject(mesh.name, typeof(MeshFilter), typeof(MeshRenderer));
            go.transform.SetParent(_root.transform, false);
            go.GetComponent<MeshFilter>().sharedMesh = mesh;
            var drawn = go.GetComponent<MeshRenderer>();
            drawn.sharedMaterial = waterMaterial;
            drawn.shadowCastingMode = ShadowCastingMode.Off;
        }

        T Own<T>(T made) where T : UnityEngine.Object
        {
            _owned.Add(made);
            return made;
        }

        void Clear()
        {
            if (_root != null) Destroy(_root);
            foreach (var made in _owned) Destroy(made);
            _owned.Clear();
            _pieces.Clear();
        }
    }
}
