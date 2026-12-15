using System;

namespace Srishti.Core.Landscape
{
    /// <summary>Smooth noise that is the same for the same seed on every machine.</summary>
    public readonly struct SeededNoise
    {
        readonly uint _seed;

        /// <param name="salt">Keeps the uses of one world seed independent of each other.</param>
        public SeededNoise(ulong seed, uint salt)
        {
            _seed = Mix((uint)seed ^ Mix((uint)(seed >> 32) ^ Mix(salt)));
        }

        /// <summary>One octave, about one feature per unit, within -1..1.</summary>
        public float At(float x, float y)
        {
            var x0 = (int)Math.Floor(x);
            var y0 = (int)Math.Floor(y);
            var fx = x - x0;
            var fy = y - y0;
            var u = fx * fx * fx * (fx * (fx * 6 - 15) + 10);
            var v = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
            var a = Gradient(x0, y0, fx, fy);
            var b = Gradient(x0 + 1, y0, fx - 1, fy);
            var c = Gradient(x0, y0 + 1, fx, fy - 1);
            var d = Gradient(x0 + 1, y0 + 1, fx - 1, fy - 1);
            var top = a + (b - a) * u;
            var n = top + (c + (d - c) * u - top) * v;
            return n < -1 ? -1 : n > 1 ? 1 : n;
        }

        /// <summary>Several octaves, each half the size and strength of the one before, within -1..1.</summary>
        public float Fractal(float x, float y, int octaves)
        {
            float sum = 0, weight = 0, strength = 1;
            for (var i = 0; i < octaves; i++)
            {
                // The offset keeps the zeros of the octaves' lattices apart.
                sum += At(x + i * 17.3f, y + i * 31.7f) * strength;
                weight += strength;
                strength *= 0.5f;
                x *= 2;
                y *= 2;
            }
            return sum / weight;
        }

        float Gradient(int x, int y, float dx, float dy)
        {
            unchecked
            {
                var h = Mix(_seed ^ (uint)x * 0x9E3779B1u ^ Mix((uint)y * 0x85EBCA77u));
                switch (h & 7)
                {
                    case 0: return dx + dy;
                    case 1: return dx - dy;
                    case 2: return -dx + dy;
                    case 3: return -dx - dy;
                    case 4: return dx * 1.4142135f;
                    case 5: return dx * -1.4142135f;
                    case 6: return dy * 1.4142135f;
                    default: return dy * -1.4142135f;
                }
            }
        }

        static uint Mix(uint h)
        {
            unchecked
            {
                h ^= h >> 16;
                h *= 0x7FEB352Du;
                h ^= h >> 15;
                h *= 0x846CA68Bu;
                return h ^ (h >> 16);
            }
        }
    }
}
