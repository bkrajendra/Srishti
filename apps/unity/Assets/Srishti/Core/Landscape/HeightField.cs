using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// The drawn ground, in metres, at any place in tile units. At the centre of a land tile it is the
    /// simulation's elevation give or take that terrain's detail (<see cref="MaxDetail"/>), which is small
    /// and at most a few metres of ridges and gullies on steep rock; only
    /// ground that would lie under neighbouring water is raised. Between centres it is smooth. The
    /// shoreline is a natural-looking line between the centres of water and land tiles: around a centre
    /// the ground always agrees with the tile, but near a tile's edge it can fall on either side.
    /// Safe to read from several threads.
    /// </summary>
    public sealed class HeightField
    {
        /// <summary>Land next to water is at least this far above it at the tile's centre.</summary>
        const float MinBank = 0.6f;
        /// <summary>Most detail on ground next to water, so it can't dip under.</summary>
        const float BankDetail = 0.25f;
        /// <summary>Size of the largest detail features.</summary>
        const float DetailMetres = 45f;

        readonly int _width, _height;
        readonly float[] _ground;
        readonly float[] _detail;
        readonly float[] _ridge;
        readonly float[] _depth;
        readonly bool[] _rocky;
        readonly SeededNoise _detailNoise, _ridgeNoise, _shoreNoise, _ledgeNoise;

        public WaterLevels Water { get; }
        public int Width => _width;
        public int Height => _height;
        /// <summary>Nothing lies lower than this.</summary>
        public float Lowest { get; }
        /// <summary>Nothing lies higher than this.</summary>
        public float Highest { get; }

        public HeightField(TerrainGrid grid, ulong seed)
        {
            _width = grid.Width;
            _height = grid.Height;
            Water = new WaterLevels(grid);
            _detailNoise = new SeededNoise(seed, 1);
            _ridgeNoise = new SeededNoise(seed, 2);
            _shoreNoise = new SeededNoise(seed, 3);
            _ledgeNoise = new SeededNoise(seed, 11);

            var n = _width * _height;
            _ground = new float[n];
            _detail = new float[n];
            _ridge = new float[n];
            _depth = new float[n];
            _rocky = new bool[n];
            float lowest = float.MaxValue, highest = float.MinValue;
            for (var y = 0; y < _height; y++)
                for (var x = 0; x < _width; x++)
                {
                    var i = y * _width + x;
                    var kind = grid.Tiles[i];
                    _ground[i] = grid.Elevation[i];
                    _rocky[i] = kind is TerrainKind.Mountain or TerrainKind.Rock;
                    _detail[i] = DetailOf(kind);
                    _ridge[i] = RidgeDetail * Ruggedness(kind, Steepness(grid, x, y));
                    _depth[i] = 1;
                    if (kind == TerrainKind.Water)
                    {
                        _detail[i] = BankDetail;
                        _depth[i] = DepthOf(x, y);
                        lowest = Math.Min(lowest, Water.At(x, y) - _depth[i]);
                    }
                    else if (NearWater(x, y))
                    {
                        _detail[i] = Math.Min(_detail[i], BankDetail);
                        _ridge[i] = 0;
                        _ground[i] = Math.Max(_ground[i], Water.At(x, y) + MinBank);
                    }
                    var most = _detail[i] + _ridge[i] + LedgeDetail * LedgeShare(_ridge[i]);
                    lowest = Math.Min(lowest, _ground[i] - most);
                    highest = Math.Max(highest, _ground[i] + most);
                }
            // A margin for the sloping surfaces in between.
            Lowest = lowest - 1;
            Highest = highest + 1;
        }

        /// <summary>
        /// Most height of ridges and gullies. The simulation's landforms already carry the mountain's
        /// shape (neighbour steps of at most ~8 m), so this is surface relief only and must never add peaks.
        /// </summary>
        const float RidgeDetail = 2.5f;
        /// <summary>Height from one ledge of a mountain to the next.</summary>
        const float LedgeMetres = 6f;
        /// <summary>Most that ledges move the ground. More would show as steps on the land's gentle slopes.</summary>
        const float LedgeDetail = 0.4f;

        static float DetailOf(TerrainKind kind) => kind switch
        {
            TerrainKind.Clay => 0.15f,
            TerrainKind.Forest => 0.4f,
            TerrainKind.Hill => 0.6f,
            TerrainKind.Rock => 1f,
            TerrainKind.Mountain => 1.2f,
            _ => 0.3f,
        };

        /// <summary>Most that the ground at a land tile's centre differs from the simulation's elevation, away from water.</summary>
        public static float MaxDetail(TerrainKind kind) =>
            DetailOf(kind) + RidgeDetail * Ruggedness(kind, float.MaxValue) + LedgeDetail * LedgeShare(RidgeDetail * Ruggedness(kind, float.MaxValue));

        /// <summary>
        /// How strong ledges are for a given ridge height: none on ordinary slopes, which would show as even
        /// bands, and only on the steepest rock faces.
        /// </summary>
        static float LedgeShare(float ridge) => Smooth((ridge / RidgeDetail - 0.6f) / 0.4f);

        /// <summary>How strong a tile's ridges and gullies are. A steep side needs high ones to stand out at all.</summary>
        static float Ruggedness(TerrainKind kind, float steepness) => kind switch
        {
            TerrainKind.Mountain => 0.5f + 0.5f * Smooth((steepness - 0.35f) / 0.4f),
            TerrainKind.Rock => Smooth((steepness - 0.35f) / 0.4f),
            TerrainKind.Hill => 0.5f * Smooth((steepness - 0.35f) / 0.4f),
            _ => 0,
        };

        /// <summary>The steepest way from a tile to its neighbours, as rise over run.</summary>
        static float Steepness(TerrainGrid grid, int x, int y)
        {
            float most = 0;
            for (var ny = Math.Max(y - 1, 0); ny <= Math.Min(y + 1, grid.Height - 1); ny++)
                for (var nx = Math.Max(x - 1, 0); nx <= Math.Min(x + 1, grid.Width - 1); nx++)
                    if (nx != x || ny != y)
                        most = Math.Max(most, Math.Abs(grid.Elevation[ny * grid.Width + nx] - grid.Elevation[y * grid.Width + x])
                            / (TileSpace.MetresPerTile * (nx != x && ny != y ? 1.4142135f : 1)));
            return most;
        }

        /// <summary>Whether the tile holding a place, clamped to the map, is bare rock or mountain.</summary>
        public bool IsRocky(float x, float y) =>
            _rocky[Math.Clamp((int)Math.Floor(y), 0, _height - 1) * _width + Math.Clamp((int)Math.Floor(x), 0, _width - 1)];

        /// <summary>Height of the ground, or of the bed under water.</summary>
        public float At(float x, float y)
        {
            var c = new Cell(this, x, y);
            var land = Land(c, x, y);
            if (c.Water <= 0) return land;

            var level = Level(c);
            var shore = Shore(c, x, y);
            if (shore > 0) return level - 0.02f - c.Mix(_depth) * Smooth(shore * 2);
            return level + (Math.Max(land, level + 0.3f) - level) * Smooth(-shore * 2);
        }

        /// <summary>The surface someone there stands on or swims in: the ground, or the water over it.</summary>
        public float SurfaceAt(float x, float y)
        {
            var ground = At(x, y);
            var c = new Cell(this, x, y);
            return c.Water > 0 && Shore(c, x, y) > 0 ? Math.Max(ground, Level(c)) : ground;
        }

        /// <summary>Above 0 in water and below 0 on land, from 0.5 to -0.5; 0 is the shoreline.</summary>
        public float ShoreAt(float x, float y)
        {
            var c = new Cell(this, x, y);
            return Shore(c, x, y);
        }

        /// <summary>
        /// Fills a square block of heights as fractions of <paramref name="range"/> above
        /// <paramref name="floor"/>, indexed [y, x]. Samples are counted from the map's corner, so blocks
        /// that share an edge get exactly the same values along it.
        /// </summary>
        public void Fill(float[,] into, int firstX, int firstY, float stepX, float stepY, float floor, float range)
        {
            for (var j = 0; j < into.GetLength(0); j++) FillRow(into, j, firstX, firstY, stepX, stepY, floor, range);
        }

        /// <summary>Row <paramref name="j"/> of what <see cref="Fill"/> fills.</summary>
        public void FillRow(float[,] into, int j, int firstX, int firstY, float stepX, float stepY, float floor, float range)
        {
            for (var i = 0; i < into.GetLength(1); i++)
                into[j, i] = (At((firstX + i) * stepX, (firstY + j) * stepY) - floor) / range;
        }

        /// <summary>The four tile centres around a place, and how near each is.</summary>
        internal readonly struct Cell
        {
            readonly HeightField _field;
            public readonly int X, Y;
            public readonly float Tx, Ty;
            /// <summary>Share of water, 0 to 1; exact at tile centres.</summary>
            public readonly float Water;

            public Cell(HeightField field, float x, float y)
            {
                _field = field;
                x -= 0.5f;
                y -= 0.5f;
                X = (int)Math.Floor(x);
                Y = (int)Math.Floor(y);
                Tx = x - X;
                Ty = y - Y;
                var levels = field.Water;
                Water = (levels.IsWater(X, Y) ? (1 - Tx) * (1 - Ty) : 0)
                    + (levels.IsWater(X + 1, Y) ? Tx * (1 - Ty) : 0)
                    + (levels.IsWater(X, Y + 1) ? (1 - Tx) * Ty : 0)
                    + (levels.IsWater(X + 1, Y + 1) ? Tx * Ty : 0);
            }

            public float Mix(float[] perTile)
            {
                var top = Lerp(perTile[_field.Index(X, Y)], perTile[_field.Index(X + 1, Y)], Tx);
                var bottom = Lerp(perTile[_field.Index(X, Y + 1)], perTile[_field.Index(X + 1, Y + 1)], Tx);
                return Lerp(top, bottom, Ty);
            }
        }

        float Land(in Cell c, float x, float y)
        {
            var ground = Monotone(Row(c, -1), Row(c, 0), Row(c, 1), Row(c, 2), c.Ty);
            const float perTile = TileSpace.MetresPerTile / DetailMetres;
            ground += _detailNoise.Fractal(x * perTile, y * perTile, 4) * c.Mix(_detail);
            var ridge = c.Mix(_ridge);
            // Sharp crests with rounded gullies between them.
            if (ridge <= 0) return ground;
            ground += (1 - 2 * Math.Abs(_ridgeNoise.Fractal(x * perTile * 1.4f, y * perTile * 1.4f, 5))) * ridge;
            // Beds of hard and soft rock: steep faces with ledges between them, at heights that wander.
            var bed = ground / LedgeMetres + _ledgeNoise.Fractal(x * 0.2f, y * 0.2f, 3) * 3.5f;
            // They show only here and there.
            var clear = Smooth(-0.2f + _ledgeNoise.At(x * 0.23f + 40, y * 0.23f) * 1.6f);
            return ground - MathF.Sin(bed * 2 * MathF.PI) * LedgeDetail * clear * LedgeShare(ridge);
        }

        float Row(in Cell c, int dy)
        {
            var y = c.Y + dy;
            return Monotone(_ground[Index(c.X - 1, y)], _ground[Index(c.X, y)], _ground[Index(c.X + 1, y)], _ground[Index(c.X + 2, y)], c.Tx);
        }

        /// <summary>Smooth from b to c without ever leaving the range between them.</summary>
        static float Monotone(float a, float b, float c, float d, float t)
        {
            var step = c - b;
            var mb = Tangent(b - a, step);
            var mc = Tangent(step, d - c);
            var t2 = t * t;
            var t3 = t2 * t;
            return b + (t3 - 2 * t2 + t) * mb + (3 * t2 - 2 * t3) * step + (t3 - t2) * mc;
        }

        static float Tangent(float before, float after) =>
            before * after <= 0 ? 0 : 2 * before * after / (before + after);

        float Level(in Cell c)
        {
            var top = Lerp(Water.At(c.X, c.Y), Water.At(c.X + 1, c.Y), c.Tx);
            var bottom = Lerp(Water.At(c.X, c.Y + 1), Water.At(c.X + 1, c.Y + 1), c.Tx);
            return Lerp(top, bottom, c.Ty);
        }

        float Shore(in Cell c, float x, float y)
        {
            var w = c.Water;
            // The wobble can move the line only where the share of water is between 0.3 and 0.7.
            return w <= 0 || w >= 1 ? w - 0.5f : w - 0.5f + _shoreNoise.Fractal(x * 1.1f, y * 1.1f, 3) * 0.8f * w * (1 - w);
        }

        bool NearWater(int x, int y)
        {
            for (var dy = -1; dy <= 1; dy++)
                for (var dx = -1; dx <= 1; dx++)
                    if (Water.IsWater(x + dx, y + dy)) return true;
            return false;
        }

        /// <summary>Deeper away from the banks.</summary>
        float DepthOf(int x, int y)
        {
            const int far = 5;
            var nearest = far;
            for (var dy = -far; dy <= far; dy++)
                for (var dx = -far; dx <= far; dx++)
                    if (!Water.IsWater(x + dx, y + dy)) nearest = Math.Min(nearest, Math.Max(Math.Abs(dx), Math.Abs(dy)));
            return 0.6f + 1.4f * nearest;
        }

        int Index(int x, int y) =>
            Math.Min(Math.Max(y, 0), _height - 1) * _width + Math.Min(Math.Max(x, 0), _width - 1);

        static float Lerp(float a, float b, float t) => a + (b - a) * t;

        internal static float Smooth(float t)
        {
            t = t < 0 ? 0 : t > 1 ? 1 : t;
            return t * t * (3 - 2 * t);
        }
    }
}
