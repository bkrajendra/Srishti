using System;

namespace Srishti.Core.Landscape
{
    /// <summary>Random numbers that belong to one tile of one world, and places on the tile clear of paths.</summary>
    struct TileDice
    {
        ulong _state;

        public TileDice(ulong seed, int x, int y)
        {
            _state = unchecked(seed * 0x9E3779B97F4A7C15ul ^ ((ulong)(uint)x << 32 | (uint)y));
            Next();
        }

        /// <summary>From 0 up to, but not including, 1.</summary>
        public float Next()
        {
            unchecked
            {
                _state += 0x9E3779B97F4A7C15ul;
                var z = _state;
                z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ul;
                z = (z ^ (z >> 27)) * 0x94D049BB133111EBul;
                return (uint)((z ^ (z >> 31)) >> 40) / 16777216f;
            }
        }

        /// <summary>
        /// A place, from 0 to 1 each way, in one of the eight wedges that the lines between tile centres cut
        /// a tile into. It keeps <paramref name="margin"/> tiles, at most 0.14, from the lines.
        /// </summary>
        public (float X, float Y) InWedge(int wedge, float margin)
        {
            // In the wedge between east and north-east: 0.5 > a > b > 0 from the tile's centre.
            var least = margin * 2.4142135f;
            var a = least + (0.5f - least) * MathF.Sqrt(Next());
            var b = margin + (a - least) * Next();
            if ((wedge & 1) != 0) (a, b) = (b, a);
            if ((wedge & 2) != 0) a = -a;
            if ((wedge & 4) != 0) b = -b;
            return (0.5f + a, 0.5f + b);
        }
    }
}
