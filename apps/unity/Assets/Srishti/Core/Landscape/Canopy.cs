using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>How much of the sky the trees hide from someone, so that eyes can get used to it.</summary>
    public static class Canopy
    {
        /// <summary>Height at which an eye is above the thick of the trees, and at which nothing hides the sky.</summary>
        const float Under = 6, Over = 14;
        const int Reach = 2;

        /// <summary>0 in the open or above the trees, 1 deep in a wood.</summary>
        /// <param name="x">Place in tiles.</param>
        /// <param name="above">Metres above the ground.</param>
        public static float ShadeAt(TerrainGrid grid, float x, float y, float above)
        {
            if (above >= Over) return 0;
            float woods = 0, all = 0;
            int cx = (int)Math.Floor(x), cy = (int)Math.Floor(y);
            for (var ty = cy - Reach; ty <= cy + Reach; ty++)
                for (var tx = cx - Reach; tx <= cx + Reach; tx++)
                {
                    float dx = tx + 0.5f - x, dy = ty + 0.5f - y;
                    var weight = Math.Max(0, 1 - MathF.Sqrt(dx * dx + dy * dy) / Reach);
                    all += weight;
                    if (tx >= 0 && ty >= 0 && tx < grid.Width && ty < grid.Height && grid.TileAt(tx, ty) == TerrainKind.Forest) woods += weight;
                }
            return HeightField.Smooth(woods / all) * HeightField.Smooth((Over - above) / (Over - Under));
        }
    }
}
