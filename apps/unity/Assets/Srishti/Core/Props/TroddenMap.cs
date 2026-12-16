using System;
using System.Collections.Generic;
using Srishti.Core.Landscape;

namespace Srishti.Core.Props
{
    /// <summary>Where the ground is worn bare around buildings: a map of the world with shares from 0 to 255.</summary>
    public sealed class TroddenMap
    {
        /// <summary>Samples along a tile's side.</summary>
        public const int PerTile = 8;
        /// <summary>Metres over which bare ground turns to grass.</summary>
        const float Edge = 2.2f;

        public readonly int Width, Height;
        public readonly byte[] Shares;

        public TroddenMap(int tilesX, int tilesY)
        {
            Width = tilesX * PerTile;
            Height = tilesY * PerTile;
            Shares = new byte[Width * Height];
        }

        /// <summary>Starts again with these places: their middle in tiles, and metres around it.</summary>
        public void Draw(IEnumerable<(float X, float Y, float Metres)> places)
        {
            Array.Clear(Shares, 0, Shares.Length);
            foreach (var (x, y, metres) in places)
            {
                var reach = TileSpace.ToTiles(metres + Edge);
                int x0 = Math.Max((int)((x - reach) * PerTile), 0), x1 = Math.Min((int)((x + reach) * PerTile) + 1, Width - 1);
                int y0 = Math.Max((int)((y - reach) * PerTile), 0), y1 = Math.Min((int)((y + reach) * PerTile) + 1, Height - 1);
                for (var j = y0; j <= y1; j++)
                    for (var i = x0; i <= x1; i++)
                    {
                        float dx = (i + 0.5f) / PerTile - x, dy = (j + 0.5f) / PerTile - y;
                        var away = TileSpace.ToMetres(MathF.Sqrt(dx * dx + dy * dy));
                        var share = (byte)(255 * HeightField.Smooth((metres + Edge - away) / Edge));
                        ref var at = ref Shares[j * Width + i];
                        at = Math.Max(at, share);
                    }
            }
        }
    }
}
