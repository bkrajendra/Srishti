using System;
using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class StoneTests
    {
        const ulong Seed = 42;

        TerrainGrid _grid;
        HeightField _field;
        List<Stone>[] _stones;

        [OneTimeSetUp]
        public void Load()
        {
            _grid = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Terrain;
            _field = new HeightField(_grid, Seed);
            _stones = Strew(Seed);
        }

        List<Stone>[] Strew(ulong seed)
        {
            var scatter = new StoneScatter(_grid, _field, seed);
            return Enumerable.Range(0, _grid.Tiles.Length).Select(i =>
            {
                var stones = new List<Stone>();
                scatter.Fill(i % _grid.Width, i / _grid.Width, stones);
                return stones;
            }).ToArray();
        }

        IEnumerable<Stone> All => _stones.SelectMany(s => s);
        TerrainKind Under(Stone s) => _grid.TileAt((int)s.X, (int)s.Y);

        [Test]
        public void The_same_world_gets_the_same_stones_and_another_does_not()
        {
            Assert.That(Strew(Seed).SelectMany(s => s), Is.EqualTo(All));
            Assert.That(Strew(Seed + 1).SelectMany(s => s), Is.Not.EqualTo(All));
        }

        [Test]
        public void Every_kind_lies_somewhere_and_stony_ground_has_the_most()
        {
            foreach (StoneKind kind in Enum.GetValues(typeof(StoneKind)))
                Assert.That(All.Count(s => s.Kind == kind), Is.GreaterThan(5), kind.ToString());
            double On(TerrainKind kind) => _stones.Where((_, i) => _grid.Tiles[i] == kind).Average(s => s.Count(q => q.Kind != StoneKind.Cobble));
            Assert.That(On(TerrainKind.Rock), Is.GreaterThan(On(TerrainKind.Hill)));
            Assert.That(On(TerrainKind.Hill), Is.GreaterThan(On(TerrainKind.Grass)));
        }

        [Test]
        public void Stones_lie_on_their_own_tile()
        {
            for (var i = 0; i < _stones.Length; i++)
                foreach (var s in _stones[i])
                    Assert.That(((int)s.X, (int)s.Y), Is.EqualTo((i % _grid.Width, i / _grid.Width)));
        }

        [Test]
        public void Nothing_large_stands_where_people_walk()
        {
            foreach (var s in All.Where(s => !s.IsSmall && Under(s) != TerrainKind.Mountain))
            {
                // From the tile's centre, people walk along the axes and the diagonals.
                float dx = Math.Abs(s.X - (int)s.X - 0.5f), dy = Math.Abs(s.Y - (int)s.Y - 0.5f);
                Assert.That(s.Kind, Is.EqualTo(StoneKind.Boulder));
                var line = Math.Min(Math.Min(dx, dy), Math.Abs(dx - dy) / MathF.Sqrt(2));
                Assert.That(TileSpace.ToMetres(line), Is.GreaterThan(s.Radius - 0.01f), $"{s.X}, {s.Y}");
            }
            foreach (var s in All.Where(s => s.Kind >= StoneKind.Outcrop))
                for (var a = 0; a < 16; a++)
                {
                    var x = s.X + MathF.Cos(a * MathF.PI / 8) * TileSpace.ToTiles(s.Radius);
                    var y = s.Y + MathF.Sin(a * MathF.PI / 8) * TileSpace.ToTiles(s.Radius);
                    if (x < 0 || y < 0 || x >= _grid.Width || y >= _grid.Height) continue;
                    Assert.That(_grid.TileAt((int)x, (int)y), Is.EqualTo(TerrainKind.Mountain), $"{s.Kind} {s.X}, {s.Y}");
                }
        }

        [Test]
        public void Only_cobbles_lie_in_or_beside_water()
        {
            foreach (var s in All)
                if (s.Kind == StoneKind.Cobble) Assert.That(_field.ShoreAt(s.X, s.Y), Is.InRange(-0.3f, 0.35f));
                else if (s.Kind < StoneKind.Outcrop) Assert.That(_field.ShoreAt(s.X, s.Y), Is.LessThanOrEqualTo(-0.3f));
        }

        [Test]
        public void Rock_stands_with_its_back_to_the_slope()
        {
            foreach (var s in All.Where(s => s.Kind >= StoneKind.Outcrop))
            {
                var east = _field.At(s.X + 0.2f, s.Y) - _field.At(s.X - 0.2f, s.Y);
                var north = _field.At(s.X, s.Y + 0.2f) - _field.At(s.X, s.Y - 0.2f);
                // The back is local north, turned clockwise as seen from above.
                Assert.That(east * MathF.Sin(s.Turn) + north * MathF.Cos(s.Turn), Is.GreaterThan(0));
            }
        }
    }
}
