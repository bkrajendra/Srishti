using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>What the ground is made of, in the order of the ground textures.</summary>
    public enum GroundLayer { Grass, ForestFloor, Cliff, Scree, Clay, WetSand, WaterBed, Snow }

    /// <summary>
    /// How much of each ground layer shows at a place. The tiles say what lies there and blend along
    /// wandering edges; then steepness bares the rock, loose stones gather below it, snow lies on high
    /// mountains and wet sand lines the water.
    /// </summary>
    public sealed class GroundCover
    {
        public const int LayerCount = 8;
        /// <summary>Mountain tiles from this elevation up are snow-capped, as on the web map.</summary>
        public const float SnowLineMetres = 240f;
        const float SnowBlendMetres = 14f;
        /// <summary>Metres the snow line wanders up and down.</summary>
        const float SnowWander = 12f;

        // Slopes are rise over run. Worlds are steep: half of all mountain ground is above 2.6.
        const float RockFrom = 1.1f, RockFull = 1.9f;
        const float SnowSlidesFrom = 2.4f, SnowGone = 4.2f;
        /// <summary>Most loose stones on other ground beside rock or mountains.</summary>
        const float FootScree = 0.45f;

        readonly TerrainGrid _grid;
        readonly HeightField _heights;
        readonly bool[] _besideStone;
        readonly SeededNoise _eastNoise, _northNoise, _patchNoise, _edgeNoise;

        public GroundCover(TerrainGrid grid, HeightField heights, ulong seed)
        {
            _grid = grid;
            _heights = heights;
            _eastNoise = new SeededNoise(seed, 4);
            _northNoise = new SeededNoise(seed, 5);
            _patchNoise = new SeededNoise(seed, 6);
            _edgeNoise = new SeededNoise(seed, 7);
            _besideStone = new bool[grid.Tiles.Length];
            for (var i = 0; i < _besideStone.Length; i++) _besideStone[i] = BesideStone(i % grid.Width, i / grid.Width);
        }

        /// <summary>Writes one weight per <see cref="GroundLayer"/>; they add up to 1.</summary>
        /// <param name="height">Height of the drawn ground there, in metres.</param>
        /// <param name="slope">Its steepness, as rise over run.</param>
        public void WeightsAt(float x, float y, float height, float slope, float[] weights)
        {
            Array.Clear(weights, 0, LayerCount);
            // Under a quarter of a tile, so a centre stays with its tile.
            var wx = x + _eastNoise.Fractal(x * 0.9f, y * 0.9f, 3) * 0.22f;
            var wy = y + _northNoise.Fractal(x * 0.9f, y * 0.9f, 3) * 0.22f;
            var x0 = (int)Math.Floor(wx);
            var y0 = (int)Math.Floor(wy);
            var patch = _patchNoise.Fractal(x * 0.45f, y * 0.45f, 4);
            var edge = _edgeNoise.Fractal(x * 1.7f, y * 1.7f, 3);
            float mountain = 0, foot = 0;
            // Three tiles each way, so the corners of the tiles round off.
            for (var dy = -1; dy <= 1; dy++)
                for (var dx = -1; dx <= 1; dx++)
                    Add(x0 + dx, y0 + dy, Nearness(wx - x0, dx) * Nearness(wy - y0, dy));

            // The shoreline decides where the bed starts, not the blend between tiles.
            weights[(int)GroundLayer.WaterBed] = 0;
            float land = 0;
            for (var i = 0; i < LayerCount; i++) land += weights[i];
            if (land <= 0)
            {
                weights[(int)GroundLayer.WaterBed] = 1;
                return;
            }
            for (var i = 0; i < LayerCount; i++) weights[i] /= land;

            Cover(GroundLayer.Scree, foot / land * HeightField.Smooth(0.5f + patch * 2.5f));
            Cover(GroundLayer.Cliff, HeightField.Smooth((slope + edge * 0.5f - RockFrom) / (RockFull - RockFrom)));
            Cover(GroundLayer.Snow, mountain / land
                * HeightField.Smooth((height + patch * SnowWander - SnowLineMetres) / SnowBlendMetres + 0.5f)
                * (1 - HeightField.Smooth((slope + edge * 0.8f - SnowSlidesFrom) / (SnowGone - SnowSlidesFrom))));
            var shore = _heights.ShoreAt(x, y);
            Cover(GroundLayer.WetSand, HeightField.Smooth((shore + 0.4f + edge * 0.15f) / 0.18f)
                * (1 - 0.8f * weights[(int)GroundLayer.Cliff]));
            Cover(GroundLayer.WaterBed, HeightField.Smooth((shore + 0.1f) / 0.12f));

            void Add(int tileX, int tileY, float share)
            {
                tileX = Math.Min(Math.Max(tileX, 0), _grid.Width - 1);
                tileY = Math.Min(Math.Max(tileY, 0), _grid.Height - 1);
                var kind = _grid.TileAt(tileX, tileY);
                if (kind == TerrainKind.Mountain) mountain += share;
                if (kind == TerrainKind.Hill)
                {
                    // Hills are grass worn through to stones in patches.
                    var worn = 0.55f * HeightField.Smooth(0.45f + patch * 2.5f);
                    weights[(int)GroundLayer.Scree] += share * worn;
                    share *= 1 - worn;
                }
                else if (kind != TerrainKind.Water && !IsStone(kind) && _besideStone[tileY * _grid.Width + tileX]) foot += share * FootScree;
                weights[(int)LayerOf(kind)] += share;
            }

            // Lays one layer over everything below it.
            void Cover(GroundLayer layer, float share)
            {
                for (var i = 0; i < LayerCount; i++) weights[i] *= 1 - share;
                weights[(int)layer] += share;
            }
        }

        /// <summary>Share of the tile before, at or after a place that lies at <paramref name="t"/> of its own tile.</summary>
        static float Nearness(float t, int tile) => tile switch
        {
            0 => 0.75f - (t - 0.5f) * (t - 0.5f),
            < 0 => 0.5f * (1 - t) * (1 - t),
            _ => 0.5f * t * t,
        };

        static bool IsStone(TerrainKind kind) => kind == TerrainKind.Rock || kind == TerrainKind.Mountain;

        bool BesideStone(int x, int y)
        {
            for (var ny = Math.Max(y - 1, 0); ny <= Math.Min(y + 1, _grid.Height - 1); ny++)
                for (var nx = Math.Max(x - 1, 0); nx <= Math.Min(x + 1, _grid.Width - 1); nx++)
                    if (IsStone(_grid.TileAt(nx, ny))) return true;
            return false;
        }

        /// <summary>What covers a kind of tile where it is level; hills also have patches of loose stones.</summary>
        public static GroundLayer LayerOf(TerrainKind kind) => kind switch
        {
            TerrainKind.Forest => GroundLayer.ForestFloor,
            TerrainKind.Water => GroundLayer.WaterBed,
            TerrainKind.Rock => GroundLayer.Scree,
            TerrainKind.Clay => GroundLayer.Clay,
            TerrainKind.Mountain => GroundLayer.Scree,
            _ => GroundLayer.Grass,
        };
    }
}
