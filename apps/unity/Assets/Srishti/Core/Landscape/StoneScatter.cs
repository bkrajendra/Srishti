using System;
using System.Collections.Generic;
using Srishti.Core.Protocol;

namespace Srishti.Core.Landscape
{
    /// <summary>From small to large. Cobbles are worn round by water.</summary>
    public enum StoneKind { Cobble, Stone, Boulder, Outcrop, Cliff }

    /// <summary>One loose stone or piece of bare rock that is scenery, not an entity of the simulation.</summary>
    public readonly struct Stone : IScattered
    {
        /// <summary>Shapes there are of each kind.</summary>
        public const int Shapes = 3;

        public readonly StoneKind Kind;
        public readonly int Shape;
        public float X { get; }
        public float Y { get; }
        /// <summary>Its size as a share of the model's.</summary>
        public readonly float Size;
        /// <summary>Which way it is turned, in radians. Outcrops and cliffs have their back to the slope.</summary>
        public readonly float Turn;

        public Stone(StoneKind kind, int shape, float x, float y, float size, float turn)
        {
            Kind = kind;
            Shape = shape;
            X = x;
            Y = y;
            Size = size;
            Turn = turn;
        }

        public bool IsSmall => Kind <= StoneKind.Stone;
        /// <summary>Half its widest side, in metres.</summary>
        public float Radius => Size * RadiusOf(Kind);

        public static float RadiusOf(StoneKind kind) => kind switch
        {
            StoneKind.Cobble => 0.25f,
            StoneKind.Stone => 0.33f,
            StoneKind.Boulder => 1.27f,
            StoneKind.Outcrop => 5.6f,
            _ => 8.3f,
        };
    }

    /// <summary>
    /// Where stones lie: cliffs and outcrops on steep mountain sides, boulders and loose stones below them,
    /// on rock and on worn hills, and cobbles along and under shallow water. Nothing that could stop a
    /// person lies on the lines between the centres of tiles that people can enter. The same world always
    /// gets the same stones, tile by tile.
    /// </summary>
    public sealed class StoneScatter
    {
        /// <summary>Tiles that boulders keep clear to either side of the lines between tile centres.</summary>
        public const float PathMargin = 0.12f;
        /// <summary>Largest boulder where people walk, so that it stays off those lines.</summary>
        const float WalkedBoulder = PathMargin * TileSpace.MetresPerTile / 1.27f;
        const float OutcropSlope = 0.9f, CliffSlope = 1.9f;
        /// <summary>Loose stones roll off anything steeper.</summary>
        const float LooseSlope = 1.7f;
        /// <summary>Cobbles lie between these, as <see cref="HeightField.ShoreAt"/> counts.</summary>
        const float CobblesFrom = -0.3f, CobblesTo = 0.35f;
        const ulong Salt = 0x73746F6E65ul;

        readonly TerrainGrid _grid;
        readonly HeightField _heights;
        readonly ulong _seed;
        readonly SeededNoise _fields;

        public StoneScatter(TerrainGrid grid, HeightField heights, ulong seed)
        {
            _grid = grid;
            _heights = heights;
            _seed = seed;
            _fields = new SeededNoise(seed, 10);
        }

        /// <summary>Adds the stones of one tile.</summary>
        public void Fill(int tileX, int tileY, ICollection<Stone> into)
        {
            var kind = _grid.TileAt(tileX, tileY);
            var dice = new TileDice(_seed ^ Salt, tileX, tileY);
            // Stones lie in fields, with clear ground between them.
            var field = HeightField.Smooth(0.5f + _fields.Fractal(tileX * 0.31f, tileY * 0.31f, 3) * 1.6f);
            if (Beside(tileX, tileY, 1, TerrainKind.Water)) AddCobbles(kind == TerrainKind.Water ? 22 : 14);
            if (kind == TerrainKind.Water) return;
            if (kind == TerrainKind.Mountain) AddRock();

            var (stones, boulders) = Abundance(kind, field);
            if (kind != TerrainKind.Mountain && kind != TerrainKind.Rock && Beside(tileX, tileY, 1, TerrainKind.Mountain, TerrainKind.Rock))
            {
                stones += 2 + 8 * field * field;
                boulders += 0.15f + 1.6f * field * field;
            }
            for (var n = (int)(boulders + dice.Next()); n > 0; n--)
            {
                // Most are small.
                var share = dice.Next();
                share *= share;
                if (kind == TerrainKind.Mountain) AddLoose(StoneKind.Boulder, 0.5f + 1.5f * share, false);
                else AddLoose(StoneKind.Boulder, WalkedBoulder * (0.4f + 0.6f * share), true);
            }
            for (var n = (int)(stones + dice.Next()); n > 0; n--)
            {
                var share = dice.Next();
                AddLoose(StoneKind.Stone, 0.35f + 1.25f * share * share, false);
            }

            void AddLoose(StoneKind loose, float size, bool clearOfPaths)
            {
                var (x, y) = clearOfPaths ? dice.InWedge((int)(dice.Next() * 8), PathMargin) : (dice.Next(), dice.Next());
                var shape = (int)(dice.Next() * Stone.Shapes);
                var turn = dice.Next() * 2 * MathF.PI;
                x += tileX;
                y += tileY;
                // Cobbles line the water instead.
                if (_heights.ShoreAt(x, y) > CobblesFrom) return;
                var (east, north) = SlopeAt(x, y);
                if (east * east + north * north < LooseSlope * LooseSlope) into.Add(new Stone(loose, shape, x, y, size, turn));
            }

            void AddCobbles(int count)
            {
                for (var i = 0; i < count; i++)
                {
                    float x = tileX + dice.Next(), y = tileY + dice.Next(), share = dice.Next(), pick = dice.Next(), turn = dice.Next();
                    if (_heights.ShoreAt(x, y) is > CobblesFrom and < CobblesTo)
                        into.Add(new Stone(StoneKind.Cobble, (int)(pick * Stone.Shapes), x, y, 0.4f + 1.9f * share * share * share * share, turn * 2 * MathF.PI));
                }
            }

            void AddRock()
            {
                float x = tileX + dice.Next(), y = tileY + dice.Next(), pick = dice.Next(), share = dice.Next(), turn = dice.Next();
                var shape = (int)(dice.Next() * Stone.Shapes);
                var (east, north) = SlopeAt(x, y);
                var slope = MathF.Sqrt(east * east + north * north);
                if (slope < OutcropSlope || pick > 0.12f + 0.4f * field) return;
                var rock = slope > CliffSlope ? StoneKind.Cliff : StoneKind.Outcrop;
                var size = 0.5f + 0.9f * share;
                // Smaller rock fits where a large one would reach onto ground that people walk on.
                while (!OnMountain(x, y, size * Stone.RadiusOf(rock)))
                    if (rock == StoneKind.Cliff) rock = StoneKind.Outcrop;
                    else if ((size *= 0.7f) < 0.25f) return;
                into.Add(new Stone(rock, shape, x, y, size, MathF.Atan2(east, north) + (turn - 0.5f) * 0.7f));
            }
        }

        static (float Stones, float Boulders) Abundance(TerrainKind kind, float field) => kind switch
        {
            TerrainKind.Mountain => (2 + 4 * field, 0.3f + 0.9f * field),
            TerrainKind.Rock => (6 + 14 * field, 0.6f + 2.6f * field),
            TerrainKind.Hill => (0.4f + 2.2f * field, 0.03f + 0.22f * field),
            TerrainKind.Forest => (0.3f * field, 0.05f * field),
            TerrainKind.Grass => (0.25f * field, 0.02f * field),
            _ => (0, 0),
        };

        /// <summary>Whether everything within <paramref name="radius"/> metres is mountain, where nobody walks.</summary>
        bool OnMountain(float x, float y, float radius)
        {
            radius = TileSpace.ToTiles(radius);
            for (var ty = (int)MathF.Floor(y - radius); ty <= (int)MathF.Floor(y + radius); ty++)
                for (var tx = (int)MathF.Floor(x - radius); tx <= (int)MathF.Floor(x + radius); tx++)
                    if (Inside(tx, ty) && _grid.TileAt(tx, ty) != TerrainKind.Mountain) return false;
            return true;
        }

        bool Beside(int x, int y, int reach, TerrainKind a, TerrainKind b = TerrainKind.Water)
        {
            for (var ny = y - reach; ny <= y + reach; ny++)
                for (var nx = x - reach; nx <= x + reach; nx++)
                    if (Inside(nx, ny) && _grid.TileAt(nx, ny) is var kind && (kind == a || kind == b && b != TerrainKind.Water)) return true;
            return false;
        }

        bool Inside(int x, int y) => x >= 0 && y >= 0 && x < _grid.Width && y < _grid.Height;

        /// <summary>How fast the land rises to the east and the north, over a few metres.</summary>
        (float East, float North) SlopeAt(float x, float y)
        {
            const float step = 0.2f;
            var run = TileSpace.ToMetres(2 * step);
            return ((_heights.At(x + step, y) - _heights.At(x - step, y)) / run, (_heights.At(x, y + step) - _heights.At(x, y - step)) / run);
        }
    }
}
