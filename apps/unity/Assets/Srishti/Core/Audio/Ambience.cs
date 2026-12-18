using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Protocol;

namespace Srishti.Core.Audio
{
    /// <summary>The sounds of the world around the listener; each is a looping bed with its own file.</summary>
    public enum AmbienceSlot { Wind, Water, Birds, Insects, Crowd }

    /// <summary>What lies around the listener, counted from the map.</summary>
    public struct Nearby
    {
        /// <summary>Shares of the ground within reach, from 0 to 1.</summary>
        public float Forest, Open, High;
        /// <summary>Tiles to the nearest water, or infinity; and where it is.</summary>
        public float WaterTiles;
        public float WaterX, WaterY;
        /// <summary>Tiles to the edge of the nearest settlement, or infinity; where its middle is, and how many live there.</summary>
        public float SettlementTiles;
        public float SettlementX, SettlementY;
        public int Residents;

        /// <summary>Counts the map within <paramref name="reach"/> tiles of a place, looking at every <paramref name="step"/>th tile.</summary>
        public static Nearby Around(TerrainGrid grid, float x, float y, int reach = 30, int step = 2)
        {
            var near = new Nearby { WaterTiles = float.PositiveInfinity, SettlementTiles = float.PositiveInfinity };
            if (grid == null || grid.Width == 0) return near;
            int cx = (int)Math.Floor(x), cy = (int)Math.Floor(y), counted = 0, forest = 0, open = 0, high = 0;
            for (var ty = cy - reach; ty <= cy + reach; ty += step)
            for (var tx = cx - reach; tx <= cx + reach; tx += step)
            {
                if (tx < 0 || ty < 0 || tx >= grid.Width || ty >= grid.Height) continue;
                float dx = tx + 0.5f - x, dy = ty + 0.5f - y, d = (float)Math.Sqrt(dx * dx + dy * dy);
                if (d > reach) continue;
                counted++;
                switch (grid.TileAt(tx, ty))
                {
                    case TerrainKind.Forest: forest++; break;
                    case TerrainKind.Grass: case TerrainKind.Clay: open++; break;
                    case TerrainKind.Hill: case TerrainKind.Mountain: case TerrainKind.Rock: high++; break;
                    case TerrainKind.Water when d < near.WaterTiles:
                        (near.WaterTiles, near.WaterX, near.WaterY) = (d, tx + 0.5f, ty + 0.5f);
                        break;
                }
            }
            if (counted > 0) (near.Forest, near.Open, near.High) = (forest / (float)counted, open / (float)counted, high / (float)counted);
            return near;
        }

        /// <summary>Notes the settlement whose edge is nearest.</summary>
        public void Near(IEnumerable<SettlementSummary> settlements, float x, float y)
        {
            foreach (var s in settlements ?? Enumerable.Empty<SettlementSummary>())
            {
                float dx = s.X - x, dy = s.Y - y, edge = Math.Max(0, (float)Math.Sqrt(dx * dx + dy * dy) - s.Radius);
                if (edge >= SettlementTiles) continue;
                (SettlementTiles, SettlementX, SettlementY, Residents) = (edge, s.X, s.Y, s.Residents);
            }
        }
    }

    /// <summary>
    /// How loud each world sound is, from the land around the listener, the hour and how high the
    /// listener is (docs/audio-plan.md section 6.1: first birds at dawn, birds by day, insects at night).
    /// </summary>
    public static class Ambience
    {
        public static readonly AmbienceSlot[] Slots = { AmbienceSlot.Wind, AmbienceSlot.Water, AmbienceSlot.Birds, AmbienceSlot.Insects, AmbienceSlot.Crowd };

        /// <summary>The file names each slot looks for in audio/amb/, as <c>name_01.ogg</c> and further variants, named as in the audio plan.</summary>
        public static string FileName(AmbienceSlot slot) => slot switch
        {
            AmbienceSlot.Wind => "amb_wind_hills",
            AmbienceSlot.Water => "amb_river",
            AmbienceSlot.Birds => "amb_day_forest",
            AmbienceSlot.Insects => "amb_night",
            _ => "amb_settlement_crowd",
        };

        /// <summary>Within this many tiles water and settlements are heard.</summary>
        public const float WaterReach = 25, CrowdReach = 40;
        /// <summary>From this high above the ground the near sounds start to go, and by the second they are gone.</summary>
        public const float NearUntil = 40, GoneAt = 500;
        /// <summary>A sound is changed this slowly, so walking or a passing hour never jumps.</summary>
        public const double GlideSeconds = 3;

        /// <summary>How much of daylight there is at an hour, 0 at night and 1 by day, with dawn from 4 to 7 and dusk from 17 to 20.</summary>
        public static float Daylight(double hour)
        {
            hour = (hour % 24 + 24) % 24;
            if (hour < 4 || hour >= 20) return 0;
            if (hour < 7) return Smooth((float)(hour - 4) / 3);
            if (hour < 17) return 1;
            return 1 - Smooth((float)(hour - 17) / 3);
        }

        /// <summary>The dawn chorus: strongest at half past five, gone by eight.</summary>
        public static float Dawn(double hour)
        {
            hour = (hour % 24 + 24) % 24;
            var away = Math.Abs(hour - 5.5);
            return away >= 2.5 ? 0 : Smooth((float)(1 - away / 2.5));
        }

        /// <summary>Loudness of each slot, from 0 to 1, before the viewer's World volume.</summary>
        /// <param name="above">Metres the listener is above the ground.</param>
        public static Dictionary<AmbienceSlot, float> Mix(in Nearby near, double hour, float above)
        {
            var day = Daylight(hour);
            var close = 1 - Smooth((above - NearUntil) / (GoneAt - NearUntil));
            var height = Smooth(above / 600);
            var living = Clamp01(near.Forest + near.Open);
            return new Dictionary<AmbienceSlot, float>
            {
                [AmbienceSlot.Wind] = Clamp01(0.15f + 0.55f * near.High + 0.85f * height),
                [AmbienceSlot.Water] = close * Fall(near.WaterTiles, WaterReach),
                [AmbienceSlot.Birds] = close * Clamp01(day * (0.25f + 0.75f * near.Forest) + 0.35f * Dawn(hour) * living),
                [AmbienceSlot.Insects] = close * (1 - day) * (0.35f + 0.65f * living),
                [AmbienceSlot.Crowd] = close * Fall(near.SettlementTiles, CrowdReach) * Clamp01(near.Residents / 30f),
            };
        }

        /// <summary>Full at the spot, fading to nothing at <paramref name="reach"/>.</summary>
        static float Fall(float tiles, float reach) => float.IsInfinity(tiles) ? 0 : 1 - Smooth(tiles / reach);

        static float Smooth(float t)
        {
            t = Clamp01(t);
            return t * t * (3 - 2 * t);
        }

        static float Clamp01(float v) => float.IsNaN(v) ? 0 : Math.Min(1, Math.Max(0, v));
    }
}
