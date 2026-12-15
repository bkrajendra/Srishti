using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>What the ground is made of, in the order of the terrain's layers.</summary>
    public enum GroundLayer { Grass, ForestFloor, Rock, Clay, Hill, Mountain, WaterBed, Snow }

    /// <summary>
    /// How much of each ground layer shows at a place. A tile's own layer always leads at its centre;
    /// tiles blend into each other along wandering edges.
    /// </summary>
    public sealed class GroundCover
    {
        public const int LayerCount = 8;
        /// <summary>Mountain tiles from this elevation up are snow-capped, as on the web map.</summary>
        public const float SnowLineMetres = 240f;
        const float SnowBlendMetres = 8f;

        readonly TerrainGrid _grid;
        readonly HeightField _heights;
        readonly SeededNoise _eastNoise, _northNoise;

        public GroundCover(TerrainGrid grid, HeightField heights, ulong seed)
        {
            _grid = grid;
            _heights = heights;
            _eastNoise = new SeededNoise(seed, 4);
            _northNoise = new SeededNoise(seed, 5);
        }

        /// <summary>Writes one weight per <see cref="GroundLayer"/>; they add up to 1.</summary>
        public void WeightsAt(float x, float y, float[] weights)
        {
            Array.Clear(weights, 0, LayerCount);
            // Under a quarter of a tile, so a centre stays with its tile.
            var wx = x + _eastNoise.Fractal(x * 0.9f, y * 0.9f, 3) * 0.22f - 0.5f;
            var wy = y + _northNoise.Fractal(x * 0.9f, y * 0.9f, 3) * 0.22f - 0.5f;
            var x0 = (int)Math.Floor(wx);
            var y0 = (int)Math.Floor(wy);
            var tx = HeightField.Smooth(wx - x0);
            var ty = HeightField.Smooth(wy - y0);
            Add(x0, y0, (1 - tx) * (1 - ty), weights);
            Add(x0 + 1, y0, tx * (1 - ty), weights);
            Add(x0, y0 + 1, (1 - tx) * ty, weights);
            Add(x0 + 1, y0 + 1, tx * ty, weights);

            // The shoreline decides where the bed starts, not the blend between tiles.
            weights[(int)GroundLayer.WaterBed] = 0;
            float land = 0;
            for (var i = 0; i < LayerCount; i++) land += weights[i];
            var bed = land <= 0 ? 1 : HeightField.Smooth((_heights.ShoreAt(x, y) + 0.1f) / 0.12f);
            for (var i = 0; i < LayerCount; i++) weights[i] = land <= 0 ? 0 : weights[i] / land * (1 - bed);
            weights[(int)GroundLayer.WaterBed] = bed;
        }

        void Add(int x, int y, float share, float[] weights)
        {
            x = Math.Min(Math.Max(x, 0), _grid.Width - 1);
            y = Math.Min(Math.Max(y, 0), _grid.Height - 1);
            var i = y * _grid.Width + x;
            var kind = _grid.Tiles[i];
            if (kind == TerrainKind.Mountain)
            {
                var snow = HeightField.Smooth((_grid.Elevation[i] - SnowLineMetres) / (2 * SnowBlendMetres) + 0.5f);
                weights[(int)GroundLayer.Snow] += share * snow;
                share *= 1 - snow;
            }
            weights[(int)LayerOf(kind)] += share;
        }

        public static GroundLayer LayerOf(TerrainKind kind) => kind switch
        {
            TerrainKind.Forest => GroundLayer.ForestFloor,
            TerrainKind.Water => GroundLayer.WaterBed,
            TerrainKind.Rock => GroundLayer.Rock,
            TerrainKind.Clay => GroundLayer.Clay,
            TerrainKind.Hill => GroundLayer.Hill,
            TerrainKind.Mountain => GroundLayer.Mountain,
            _ => GroundLayer.Grass,
        };
    }
}
