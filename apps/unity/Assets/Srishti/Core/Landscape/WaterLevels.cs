using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// How high the water stands. The simulation gives each water tile its own elevation, up to several
    /// metres different from the next; here a lake gets one level, and a river, or a lake on a steep
    /// slope, a surface that changes gently. Levels reach a few tiles past the bank, under the land.
    /// </summary>
    public sealed class WaterLevels
    {
        /// <summary>Lakes with at most this much difference between their banks are drawn level.</summary>
        public const float FlatWithin = 10f;
        /// <summary>How far water stands below the lowest ground next to it, where it can.</summary>
        const float Freeboard = 0.6f;
        const int SmoothPasses = 40;
        /// <summary>Tiles past the bank that have a level.</summary>
        const int Reach = 3;

        readonly int _width, _height;
        readonly bool[] _water;
        readonly float[] _level;
        readonly List<IReadOnlyList<int>> _rivers = new();

        /// <summary>Tiles of each water that runs from one side of the map to the other, as y * width + x.</summary>
        public IReadOnlyList<IReadOnlyList<int>> Rivers => _rivers;

        public WaterLevels(TerrainGrid grid)
        {
            _width = grid.Width;
            _height = grid.Height;
            var n = _width * _height;
            _water = new bool[n];
            _level = new float[n];
            for (var i = 0; i < n; i++)
            {
                _water[i] = grid.Tiles[i] == TerrainKind.Water;
                _level[i] = float.NaN;
            }
            for (var i = 0; i < n; i++)
                if (_water[i]) _level[i] = LowestAround(grid, i) - Freeboard;

            var seen = new bool[n];
            for (var i = 0; i < n; i++)
                if (_water[i] && !seen[i]) Settle(Body(i, seen));
            for (var i = 0; i < Reach; i++) Extend();
        }

        public bool IsWater(int x, int y) => _water[Index(x, y)];

        /// <summary>Metres, or NaN away from water. Places off the map take the nearest tile's level.</summary>
        public float At(int x, int y) => _level[Index(x, y)];

        int Index(int x, int y) =>
            Math.Min(Math.Max(y, 0), _height - 1) * _width + Math.Min(Math.Max(x, 0), _width - 1);

        float LowestAround(TerrainGrid grid, int i)
        {
            var lowest = grid.Elevation[i];
            foreach (var j in Around(i)) lowest = Math.Min(lowest, grid.Elevation[j]);
            return lowest;
        }

        /// <summary>The up to eight tiles around one.</summary>
        internal IEnumerable<int> Around(int i)
        {
            int x = i % _width, y = i / _width;
            for (var ny = Math.Max(y - 1, 0); ny <= Math.Min(y + 1, _height - 1); ny++)
                for (var nx = Math.Max(x - 1, 0); nx <= Math.Min(x + 1, _width - 1); nx++)
                    if (nx != x || ny != y) yield return ny * _width + nx;
        }

        List<int> Body(int start, bool[] seen)
        {
            var body = new List<int> { start };
            seen[start] = true;
            for (var k = 0; k < body.Count; k++)
                foreach (var j in Around(body[k]))
                    if (_water[j] && !seen[j])
                    {
                        seen[j] = true;
                        body.Add(j);
                    }
            return body;
        }

        void Settle(List<int> body)
        {
            float low = float.MaxValue, high = float.MinValue;
            bool north = false, south = false;
            foreach (var i in body)
            {
                low = Math.Min(low, _level[i]);
                high = Math.Max(high, _level[i]);
                south |= i / _width == 0;
                north |= i / _width == _height - 1;
            }
            // Worlds have a river from one side of the map to the other; it should keep its fall.
            var river = north && south;
            if (river) _rivers.Add(body);
            if (!river && high - low <= FlatWithin)
            {
                foreach (var i in body) _level[i] = low;
                return;
            }
            var next = new float[body.Count];
            for (var pass = 0; pass < SmoothPasses; pass++)
            {
                for (var k = 0; k < body.Count; k++)
                {
                    var sum = _level[body[k]];
                    var n = 1;
                    foreach (var j in Around(body[k]))
                        if (_water[j])
                        {
                            sum += _level[j];
                            n++;
                        }
                    next[k] = sum / n;
                }
                for (var k = 0; k < body.Count; k++) _level[body[k]] = next[k];
            }
        }

        void Extend()
        {
            var added = new List<(int, float)>();
            for (var i = 0; i < _level.Length; i++)
            {
                if (!float.IsNaN(_level[i])) continue;
                float sum = 0;
                var n = 0;
                foreach (var j in Around(i))
                    if (!float.IsNaN(_level[j]))
                    {
                        sum += _level[j];
                        n++;
                    }
                if (n > 0) added.Add((i, sum / n));
            }
            foreach (var (i, level) in added) _level[i] = level;
        }
    }
}
