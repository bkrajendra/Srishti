using System;
using System.Collections.Generic;
using System.Numerics;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tour
{
    /// <summary>
    /// How low a camera may fly over each place: over the land, the water, the trees and the roofs. It rises
    /// gently towards everything tall, so that whoever keeps above it never has to climb steeply. It also
    /// tells what stands between a camera and what it looks at.
    /// </summary>
    public sealed class FlightFloor
    {
        /// <summary>Metres kept over the tops.</summary>
        public const float Clearance = 4.5f;
        /// <summary>How steeply the floor rises towards something tall, as rise over run.</summary>
        public const float Slope = 0.5f;
        /// <summary>The ground between two looks at it may be this much higher.</summary>
        const float Bump = 1;
        /// <summary>Heights of the tallest shape of each kind of tree at size 1 (assets/blender/vegetation/build.py).</summary>
        const float BroadleafMetres = 13.5f, ConiferMetres = 16, RiversideMetres = 9.5f;
        const float ViewStep = 7;
        /// <summary>How much of the view a tree in the way hides, and how near to what is looked at nothing counts as in the way.</summary>
        const float TreeHides = 0.22f, AroundSubject = 14;

        readonly int _width, _height;
        readonly HeightField _heights;
        /// <summary>Per tile, in metres: the ground or water, the highest that stands on it, and the floor.</summary>
        readonly float[] _ground, _top, _floor;
        readonly byte[] _trees;

        FlightFloor(TerrainGrid grid, HeightField heights)
        {
            (_width, _height, _heights) = (grid.Width, grid.Height, heights);
            var n = _width * _height;
            (_ground, _top, _floor, _trees) = (new float[n], new float[n], new float[n], new byte[n]);
        }

        /// <summary>Metres from west to east, and from south to north.</summary>
        public float Width => TileSpace.ToMetres(_width);
        public float Depth => TileSpace.ToMetres(_height);

        /// <param name="seed">The world's seed, by which its trees stand.</param>
        public static async Task<FlightFloor> Build(TerrainGrid grid, HeightField heights, ulong seed, CancellationToken stop = default)
        {
            var made = new FlightFloor(grid, heights);
            var scatter = new PlantScatter(grid, heights, seed);
            await Work.For(made._height, y => made.Survey(y, scatter), stop);
            made.Spread();
            return made;
        }

        void Survey(int y, PlantScatter scatter)
        {
            var plants = new List<Plant>();
            for (var x = 0; x < _width; x++)
            {
                var i = y * _width + x;
                var ground = _heights.SurfaceAt(x + 0.5f, y + 0.5f);
                for (var k = 0; k < 4; k++) ground = Math.Max(ground, _heights.SurfaceAt(x + (k & 1), y + (k >> 1)));
                _ground[i] = _top[i] = ground + Bump;
                plants.Clear();
                scatter.Fill(x, y, plants);
                foreach (var plant in plants)
                {
                    if (!plant.IsTree) continue;
                    _trees[i]++;
                    _top[i] = Math.Max(_top[i], ground + plant.Size * plant.Kind switch
                    {
                        PlantKind.Conifer => ConiferMetres,
                        PlantKind.Riverside => RiversideMetres,
                        _ => BroadleafMetres,
                    });
                }
                _floor[i] = _top[i] + Clearance;
            }
        }

        /// <summary>Raises the floor around everything tall: once down and once up the map reaches every tile.</summary>
        void Spread()
        {
            const float straight = Slope * TileSpace.MetresPerTile, across = straight * 1.4142135f;
            for (var y = 0; y < _height; y++)
            {
                for (var x = 0; x < _width; x++)
                {
                    Lift(x, y, x, y - 1, straight);
                    Lift(x, y, x - 1, y - 1, across);
                    Lift(x, y, x + 1, y - 1, across);
                    Lift(x, y, x - 1, y, straight);
                }
                for (var x = _width - 1; x >= 0; x--) Lift(x, y, x + 1, y, straight);
            }
            for (var y = _height - 1; y >= 0; y--)
            {
                for (var x = _width - 1; x >= 0; x--)
                {
                    Lift(x, y, x, y + 1, straight);
                    Lift(x, y, x - 1, y + 1, across);
                    Lift(x, y, x + 1, y + 1, across);
                    Lift(x, y, x + 1, y, straight);
                }
                for (var x = 0; x < _width; x++) Lift(x, y, x - 1, y, straight);
            }
        }

        void Lift(int x, int y, int fromX, int fromY, float drop)
        {
            if (fromX < 0 || fromY < 0 || fromX >= _width || fromY >= _height) return;
            var i = y * _width + x;
            _floor[i] = Math.Max(_floor[i], _floor[fromY * _width + fromX] - drop);
        }

        /// <summary>Takes in a building, at a place in tiles.</summary>
        public void Build(float x, float y, float height)
        {
            int cx = (int)MathF.Floor(x), cy = (int)MathF.Floor(y);
            if (cx < 0 || cy < 0 || cx >= _width || cy >= _height) return;
            // It may stand over the edge of its tile.
            var floor = _heights.SurfaceAt(x, y) + height + Clearance + Slope * TileSpace.MetresPerTile;
            var reach = 1 + (int)(height / (Slope * TileSpace.MetresPerTile));
            for (var ty = Math.Max(cy - reach, 0); ty <= Math.Min(cy + reach, _height - 1); ty++)
                for (var tx = Math.Max(cx - reach, 0); tx <= Math.Min(cx + reach, _width - 1); tx++)
                {
                    var away = MathF.Sqrt((tx - cx) * (tx - cx) + (ty - cy) * (ty - cy)) * TileSpace.MetresPerTile;
                    _floor[ty * _width + tx] = Math.Max(_floor[ty * _width + tx], floor - Slope * away);
                }
        }

        /// <summary>Least height of a camera at scene x, z.</summary>
        public float At(float x, float z)
        {
            float tx = TileSpace.ToTiles(x) - 0.5f, ty = TileSpace.ToTiles(z) - 0.5f;
            int x0 = (int)MathF.Floor(tx), y0 = (int)MathF.Floor(ty);
            float u = tx - x0, v = ty - y0;
            return (_floor[Index(x0, y0)] * (1 - u) + _floor[Index(x0 + 1, y0)] * u) * (1 - v)
                + (_floor[Index(x0, y0 + 1)] * (1 - u) + _floor[Index(x0 + 1, y0 + 1)] * u) * v;
        }

        /// <summary>The land or the water at scene x, z.</summary>
        public float SurfaceAt(float x, float z) => _heights.SurfaceAt(TileSpace.ToTiles(x), TileSpace.ToTiles(z));

        /// <summary>How clearly one sees from one place to another: 1 with nothing between, 0 with a hill.</summary>
        public float Sight(Vector3 from, Vector3 to)
        {
            var way = to - from;
            var length = way.Length();
            if (length < 1e-3f) return 1;
            float clear = 1;
            var last = -1;
            for (var far = ViewStep; far < length - AroundSubject; far += ViewStep)
            {
                var at = from + way * (far / length);
                var i = Index((int)MathF.Floor(TileSpace.ToTiles(at.X)), (int)MathF.Floor(TileSpace.ToTiles(at.Z)));
                if (i == last) continue;
                last = i;
                if (at.Y >= _top[i]) continue;
                // The ground is a little lower than what is kept clear of it.
                if (at.Y < _ground[i] - Bump) return 0;
                if (_trees[i] > 0) clear *= 1 - Math.Min(0.8f, _trees[i] * TreeHides);
            }
            return clear;
        }

        int Index(int x, int y) => Math.Clamp(y, 0, _height - 1) * _width + Math.Clamp(x, 0, _width - 1);
    }
}
