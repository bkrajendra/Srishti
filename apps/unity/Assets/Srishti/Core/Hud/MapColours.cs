// The only static here is a table that never changes, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>The flat colours of the minimap, as in the web observer (apps/web/src/world3d/terrain.ts and palette.ts).</summary>
    public static class MapColours
    {
        /// <summary>Mountain tops above this many metres are white.</summary>
        public const float SnowLine = 240;

        static readonly (float R, float G, float B) Snow = (0.93f, 0.94f, 0.96f);

        static readonly Dictionary<TerrainKind, (float R, float G, float B)> Ground = new()
        {
            [TerrainKind.Grass] = (0.47f, 0.62f, 0.3f),
            [TerrainKind.Forest] = (0.24f, 0.42f, 0.22f),
            [TerrainKind.Water] = (0.22f, 0.46f, 0.66f),
            [TerrainKind.Rock] = (0.55f, 0.53f, 0.5f),
            [TerrainKind.Clay] = (0.66f, 0.45f, 0.3f),
            [TerrainKind.Hill] = (0.58f, 0.56f, 0.38f),
            [TerrainKind.Mountain] = (0.48f, 0.46f, 0.45f),
        };

        /// <summary>A tile's colour, lighter the higher it lies so ridges and valleys show, from 0 to 1.</summary>
        public static (float R, float G, float B) Of(TerrainKind kind, float elevation, int x, int y)
        {
            if (kind == TerrainKind.Mountain && elevation >= SnowLine) return Snow;
            var (r, g, b) = Ground.TryGetValue(kind, out var c) ? c : Ground[TerrainKind.Grass];
            var lift = kind == TerrainKind.Water ? 1 : 0.88f + Math.Clamp(elevation, 0, 320) / 320 * 0.3f;
            var f = Tint(x, y) * lift;
            return (Math.Min(r * f, 1), Math.Min(g * f, 1), Math.Min(b * f, 1));
        }

        /// <summary>A small steady difference from tile to tile, from 0.92 to 1.08; the same numbers as the web's.</summary>
        public static float Tint(int x, int y)
        {
            unchecked
            {
                var h = (int)(x * 374761393L + y * 668265263L);
                h = (h ^ (int)((uint)h >> 13)) * 1274126177;
                return 0.92f + (uint)h % 1000 / 1000f * 0.16f;
            }
        }
    }
}
