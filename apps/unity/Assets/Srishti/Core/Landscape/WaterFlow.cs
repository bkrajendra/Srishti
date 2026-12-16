using System;
using System.Collections.Generic;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// Which way water moves, in metres per second. Rivers run along their own bends to the lower end of
    /// the map, faster where they are narrow or steep; ponds and lakes stand still.
    /// </summary>
    public sealed class WaterFlow
    {
        const float Slowest = 0.25f, Fastest = 2.6f;
        /// <summary>Speed of a narrow river that hardly falls.</summary>
        const float Calm = 0.7f;
        const float PerFall = 14f;
        const int SmoothPasses = 6;

        readonly int _width, _height;
        readonly float[] _east, _north;

        public WaterFlow(WaterLevels levels, int width, int height)
        {
            _width = width;
            _height = height;
            _east = new float[width * height];
            _north = new float[width * height];
            foreach (var river in levels.Rivers) Run(levels, river);
        }

        /// <summary>At a tile's centre; places off the map take the nearest tile's.</summary>
        public (float East, float North) At(int x, int y)
        {
            var i = Math.Min(Math.Max(y, 0), _height - 1) * _width + Math.Min(Math.Max(x, 0), _width - 1);
            return (_east[i], _north[i]);
        }

        void Run(WaterLevels levels, IReadOnlyList<int> river)
        {
            var away = DistanceFromMouth(levels, river);
            // Steps of whole tiles turn into an even course.
            var next = new float[away.Length];
            for (var pass = 0; pass < SmoothPasses; pass++)
            {
                foreach (var i in river)
                {
                    var sum = away[i];
                    var n = 1;
                    foreach (var j in levels.Around(i))
                        if (!float.IsNaN(away[j]))
                        {
                            sum += away[j];
                            n++;
                        }
                    next[i] = sum / n;
                }
                foreach (var i in river) away[i] = next[i];
            }

            foreach (var i in river)
            {
                float east = 0, north = 0, fall = 0;
                int n = 0, banks = 0;
                foreach (var j in levels.Around(i))
                {
                    if (float.IsNaN(away[j]))
                    {
                        banks++;
                        continue;
                    }
                    int dx = j % _width - i % _width, dy = j / _width - i / _width;
                    var towardsMouth = away[i] - away[j];
                    var reach = dx * dx + dy * dy;
                    east += towardsMouth * dx / reach;
                    north += towardsMouth * dy / reach;
                    fall += Math.Abs(levels.At(j % _width, j / _width) - levels.At(i % _width, i / _width))
                        / (TileSpace.MetresPerTile * MathF.Sqrt(reach));
                    n++;
                }
                var length = MathF.Sqrt(east * east + north * north);
                if (n == 0 || length < 1e-5f) continue;
                // With no bank beside it, the water is wide and spreads its flow.
                var speed = (Calm + fall / n * PerFall) * (banks == 0 ? 0.5f : 1);
                speed = Math.Min(Math.Max(speed, Slowest), Fastest);
                _east[i] = east / length * speed;
                _north[i] = north / length * speed;
            }
            Spread(levels, river);
        }

        /// <summary>The water's surface runs on under the banks; there it moves with the water beside it.</summary>
        void Spread(WaterLevels levels, IReadOnlyList<int> river)
        {
            var banks = new HashSet<int>();
            foreach (var i in river)
                foreach (var j in levels.Around(i))
                    if (!levels.IsWater(j % _width, j / _width)) banks.Add(j);
            foreach (var i in banks)
            {
                float east = 0, north = 0;
                var n = 0;
                foreach (var j in levels.Around(i))
                    if (levels.IsWater(j % _width, j / _width))
                    {
                        east += _east[j];
                        north += _north[j];
                        n++;
                    }
                _east[i] = east / n;
                _north[i] = north / n;
            }
        }

        /// <summary>Tiles along the river to its lower end, or NaN outside it.</summary>
        float[] DistanceFromMouth(WaterLevels levels, IReadOnlyList<int> river)
        {
            float southLevel = 0, northLevel = 0;
            int southTiles = 0, northTiles = 0;
            foreach (var i in river)
            {
                var y = i / _width;
                if (y == 0)
                {
                    southLevel += levels.At(i % _width, y);
                    southTiles++;
                }
                if (y == _height - 1)
                {
                    northLevel += levels.At(i % _width, y);
                    northTiles++;
                }
            }
            var mouth = southLevel / southTiles <= northLevel / northTiles ? 0 : _height - 1;

            var away = new float[_width * _height];
            Array.Fill(away, float.NaN);
            var reached = new Queue<int>();
            foreach (var i in river)
                if (i / _width == mouth)
                {
                    away[i] = 0;
                    reached.Enqueue(i);
                }
            while (reached.Count > 0)
            {
                var i = reached.Dequeue();
                foreach (var j in levels.Around(i))
                    if (float.IsNaN(away[j]) && levels.IsWater(j % _width, j / _width))
                    {
                        away[j] = away[i] + 1;
                        reached.Enqueue(j);
                    }
            }
            return away;
        }
    }
}
