using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    public enum PlantKind { Broadleaf, Conifer, Riverside, Bush, Fern }

    /// <summary>One plant that is scenery, not an entity of the simulation.</summary>
    public readonly struct Plant
    {
        public readonly PlantKind Kind;
        /// <summary>Which of its kind's two shapes it has.</summary>
        public readonly int Shape;
        /// <summary>Place in tiles.</summary>
        public readonly float X, Y;
        /// <summary>Its height as a share of the model's.</summary>
        public readonly float Size;
        /// <summary>Which way it is turned, in radians.</summary>
        public readonly float Turn;
        /// <summary>0 to 1, for small differences in colour and season.</summary>
        public readonly float Tint;

        public Plant(PlantKind kind, int shape, float x, float y, float size, float turn, float tint)
        {
            Kind = kind;
            Shape = shape;
            X = x;
            Y = y;
            Size = size;
            Turn = turn;
            Tint = tint;
        }

        public bool IsTree => Kind <= PlantKind.Riverside;
    }

    /// <summary>
    /// Where wild plants grow: dense woods on forest tiles, groves and lone trees on grass, few on hills,
    /// none on rock, mountains, steep ground or water. The same world always gets the same plants, tile by tile.
    /// </summary>
    public sealed class PlantScatter
    {
        /// <summary>Tiles kept free to either side of the lines between tile centres, where people walk most.</summary>
        public const float PathMargin = 0.11f;
        /// <summary>Nothing grows above this height, well below the snow line.</summary>
        public const float TreeLineMetres = 190f;
        const float ConiferFrom = 70f, ConiferFull = 130f;
        /// <summary>Steepest ground, as rise over run, that holds a tree or a bush.</summary>
        const float TreeSlope = 1.0f, ConiferSlope = 1.3f, SmallSlope = 1.5f;
        /// <summary>Least distance to the shoreline, as <see cref="HeightField.ShoreAt"/> counts.</summary>
        const float ShoreMargin = 0.22f;
        const int RiversideReach = 2;

        readonly TerrainGrid _grid;
        readonly HeightField _heights;
        readonly ulong _seed;
        readonly SeededNoise _groves, _species;

        public PlantScatter(TerrainGrid grid, HeightField heights, ulong seed)
        {
            _grid = grid;
            _heights = heights;
            _seed = seed;
            _groves = new SeededNoise(seed, 8);
            _species = new SeededNoise(seed, 9);
        }

        /// <summary>Adds the plants of one tile.</summary>
        public void Fill(int tileX, int tileY, ICollection<Plant> into)
        {
            var kind = _grid.TileAt(tileX, tileY);
            var (trees, bushes, ferns) = Abundance(kind, _groves.Fractal(tileX * 0.17f, tileY * 0.17f, 3));
            if (trees + bushes + ferns <= 0) return;
            var dice = new Dice(_seed, tileX, tileY);
            var nearWater = NearWater(tileX, tileY);
            if (nearWater && kind != TerrainKind.Clay)
            {
                trees += 0.35f;
                bushes += 0.5f;
            }

            // The lines between tile centres cut a tile into eight wedges. Each gets at most one tree, so
            // trees keep apart.
            var first = (int)(dice.Next() * 8);
            for (var i = 0; i < 8; i++)
            {
                var grows = dice.Next() < trees / 8;
                var (x, y) = InWedge((first + i) % 8, ref dice);
                float size = dice.Next(), turn = dice.Next(), tint = dice.Next(), pick = dice.Next();
                if (!grows) continue;
                x += tileX;
                y += tileY;
                var tree = Species(x, y, nearWater, pick);
                if (!Holds(x, y, tree == PlantKind.Conifer ? ConiferSlope : TreeSlope)) continue;
                into.Add(new Plant(tree, size < 0.5f ? 0 : 1, x, y, 0.75f + 0.5f * Fraction(size * 2), turn * 2 * MathF.PI, tint));
            }
            AddSmall(PlantKind.Bush, bushes, 0.7f, 1.3f);
            AddSmall(PlantKind.Fern, ferns, 0.6f, 1.3f);

            void AddSmall(PlantKind small, float count, float least, float most)
            {
                var n = (int)(count + dice.Next());
                for (var i = 0; i < n; i++)
                {
                    var (x, y) = InWedge((int)(dice.Next() * 8), ref dice);
                    float size = dice.Next(), turn = dice.Next(), tint = dice.Next();
                    x += tileX;
                    y += tileY;
                    if (Holds(x, y, SmallSlope))
                        into.Add(new Plant(small, size < 0.5f ? 0 : 1, x, y, least + (most - least) * Fraction(size * 2), turn * 2 * MathF.PI, tint));
                }
            }
        }

        /// <param name="grove">-1 to 1, changing slowly over the land: woods open and close, and meadows get groves.</param>
        static (float Trees, float Bushes, float Ferns) Abundance(TerrainKind kind, float grove) => kind switch
        {
            TerrainKind.Forest => (3.9f + grove * 3f, 1.1f - grove, 3f + grove * 2),
            TerrainKind.Grass => (0.05f + 2.5f * HeightField.Smooth((grove - 0.28f) / 0.3f), 0.1f + 0.5f * HeightField.Smooth((grove - 0.15f) / 0.3f), 0),
            TerrainKind.Hill => (0.12f + 0.8f * HeightField.Smooth((grove - 0.2f) / 0.3f), 0.35f, 0),
            TerrainKind.Clay => (0, 0.08f, 0),
            _ => (0, 0, 0),
        };

        PlantKind Species(float x, float y, bool nearWater, float pick)
        {
            if (nearWater && pick < 0.6f) return PlantKind.Riverside;
            var high = (_heights.At(x, y) - ConiferFrom) / (ConiferFull - ConiferFrom);
            // Stands of one kind, with a few strangers.
            var stand = _species.Fractal(x * 0.12f, y * 0.12f, 2) * 1.3f;
            return pick < 0.06f + 0.9f * HeightField.Smooth(high + stand) ? PlantKind.Conifer : PlantKind.Broadleaf;
        }

        bool Holds(float x, float y, float steepest)
        {
            if (_heights.ShoreAt(x, y) > -ShoreMargin && NearWater((int)x, (int)y)) return false;
            const float step = 0.1f;
            var east = _heights.At(x + step, y) - _heights.At(x - step, y);
            var north = _heights.At(x, y + step) - _heights.At(x, y - step);
            var run = TileSpace.ToMetres(2 * step);
            return east * east + north * north < steepest * steepest * run * run && _heights.At(x, y) < TreeLineMetres;
        }

        bool NearWater(int x, int y)
        {
            for (var ny = y - RiversideReach; ny <= y + RiversideReach; ny++)
                for (var nx = x - RiversideReach; nx <= x + RiversideReach; nx++)
                    if (_heights.Water.IsWater(nx, ny)) return true;
            return false;
        }

        /// <summary>A place in one of the tile's wedges, clear of the lines that bound it.</summary>
        static (float X, float Y) InWedge(int wedge, ref Dice dice)
        {
            // In the wedge between east and north-east: 0.5 > a > b > 0 from the tile's centre.
            const float diagonal = PathMargin * 1.4142135f;
            const float least = PathMargin + diagonal;
            var a = least + (0.5f - least) * MathF.Sqrt(dice.Next());
            var b = PathMargin + (a - least) * dice.Next();
            if ((wedge & 1) != 0) (a, b) = (b, a);
            if ((wedge & 2) != 0) a = -a;
            if ((wedge & 4) != 0) b = -b;
            return (0.5f + a, 0.5f + b);
        }

        static float Fraction(float v) => v - MathF.Floor(v);

        /// <summary>Random numbers that belong to one tile of one world.</summary>
        struct Dice
        {
            ulong _state;

            public Dice(ulong seed, int x, int y)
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
        }
    }
}
