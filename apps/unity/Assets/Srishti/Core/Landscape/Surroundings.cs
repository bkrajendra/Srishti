using System;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Land around the map, so that the world doesn't end at its edge. It is only scenery: it carries on
    /// from the heights along the edge, turns into rolling country, and ends in far ranges.
    /// Made of rings around the map, each with as many points as the one before.
    /// </summary>
    public sealed class Surroundings
    {
        /// <summary>How far each ring lies outside the map, in metres. The first is tucked under the map's edge.</summary>
        static readonly float[] Rings =
        {
            -6, 0, 10, 24, 45, 75, 115, 170, 240, 330, 450, 600, 800, 1050, 1350, 1700, 2100, 2600, 3200, 3900, 4700, 5700, 7000,
        };
        /// <summary>Distance over which the edge's own shape gives way to the country beyond, and how much longer for each metre between them.</summary>
        const float Change = 260, ChangePerMetre = 2.4f;

        /// <summary>x, y up, z north for each point, in metres.</summary>
        public float[] Positions { get; }
        public int[] Triangles { get; }
        /// <summary>Share of bare rock at each point, 0 to 1: rocky edge tiles carry on outwards and fade with the edge's shape.</summary>
        public float[] Rock { get; }
        /// <summary>Distance from the map to the last ring.</summary>
        public static float Reach => Rings[^1];

        public Surroundings(HeightField heights, ulong seed)
        {
            float width = TileSpace.ToMetres(heights.Width), depth = TileSpace.ToMetres(heights.Height);
            var around = 2 * (heights.Width + heights.Height);
            var hills = new SeededNoise(seed, 21);
            var ranges = new SeededNoise(seed, 22);

            var edge = new float[around];
            var edgeRock = new float[around];
            for (var i = 0; i < around; i++)
            {
                var (x, y) = OnEdge(i, heights.Width, heights.Height);
                edge[i] = heights.SurfaceAt(x, y);
                edgeRock[i] = heights.IsRocky(x, y) ? 1 : 0;
            }
            // The country beyond lies about as low as the lower parts of the edge.
            var sorted = (float[])edge.Clone();
            Array.Sort(sorted);
            var low = sorted[around / 4];

            Positions = new float[around * Rings.Length * 3];
            Rock = new float[around * Rings.Length];
            for (var r = 0; r < Rings.Length; r++)
            {
                var out_ = Rings[r];
                // Further out, each point follows a longer stretch of the edge, or its peaks would run on as ridges.
                var follows = Smoothed(edge, (int)(Math.Max(out_, 0) / 14));
                var rockFollows = Smoothed(edgeRock, 1 + (int)(Math.Max(out_, 0) / 14));
                for (var i = 0; i < around; i++)
                {
                    var (tx, ty) = OnEdge(i, heights.Width, heights.Height);
                    var x = width / 2 + (TileSpace.ToMetres(tx) - width / 2) * (1 + 2 * out_ / width);
                    var z = depth / 2 + (TileSpace.ToMetres(ty) - depth / 2) * (1 + 2 * out_ / depth);
                    float height, rock;
                    if (out_ < 0)
                    {
                        height = heights.At(TileSpace.ToTiles(x), TileSpace.ToTiles(z)) - 2.5f;
                        rock = rockFollows[i];
                    }
                    else
                    {
                        var rolling = hills.Fractal(x / 620, z / 620, 5);
                        var crest = 1 - Math.Abs(ranges.Fractal(x / 2400, z / 2400, 5)) * 2.2f;
                        var range = Math.Max(crest, 0) * HeightField.Smooth((out_ - 900) / 3000);
                        var country = low + 25 + rolling * 60 + range * range * 330;
                        var beyond = HeightField.Smooth(out_ / (Change + ChangePerMetre * Math.Abs(follows[i] - country)));
                        height = follows[i] + (country - follows[i]) * beyond;
                        rock = rockFollows[i] * (1 - beyond);
                        // Bumps grow in gently, so the map's edge is not a line on the ground.
                        height += hills.Fractal(x / 60 + 9, z / 60, 3) * 5 * HeightField.Smooth(out_ / 120) * (1 + Math.Abs(follows[i] - country) * 0.03f * (1 - beyond));
                    }
                    var at = (r * around + i) * 3;
                    Positions[at] = x;
                    Positions[at + 1] = height;
                    Positions[at + 2] = z;
                    Rock[r * around + i] = rock;
                }
            }

            Triangles = new int[around * (Rings.Length - 1) * 6];
            var t = 0;
            for (var r = 0; r < Rings.Length - 1; r++)
                for (var i = 0; i < around; i++)
                {
                    int a = r * around + i, b = r * around + (i + 1) % around, c = a + around, d = b + around;
                    Triangles[t++] = a;
                    Triangles[t++] = b;
                    Triangles[t++] = c;
                    Triangles[t++] = b;
                    Triangles[t++] = d;
                    Triangles[t++] = c;
                }
        }

        /// <summary>The mean of each value and as many as <paramref name="reach"/> on either side, around the ring.</summary>
        static float[] Smoothed(float[] ring, int reach)
        {
            var n = ring.Length;
            reach = Math.Min(reach, n / 8);
            var smooth = new float[n];
            for (var i = 0; i < n; i++)
            {
                float sum = 0;
                for (var k = -reach; k <= reach; k++) sum += ring[(i + k + n) % n];
                smooth[i] = sum / (2 * reach + 1);
            }
            return smooth;
        }

        /// <summary>Point i of the map's edge, in tiles: east along the south, then north, west and south again.</summary>
        static (float, float) OnEdge(int i, int width, int height)
        {
            if (i < width) return (i, 0);
            i -= width;
            if (i < height) return (width, i);
            i -= height;
            if (i < width) return (width - i, height);
            return (0, height - (i - width));
        }
    }
}
