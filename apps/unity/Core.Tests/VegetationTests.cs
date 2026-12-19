using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class VegetationTests
    {
        const ulong Seed = 42;

        TerrainGrid _grid;
        HeightField _field;
        List<Plant>[] _plants;

        [OneTimeSetUp]
        public void Load()
        {
            _grid = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Terrain;
            _field = new HeightField(_grid, Seed);
            _plants = Grow(_grid, _field, Seed);
        }

        static List<Plant>[] Grow(TerrainGrid grid, HeightField field, ulong seed)
        {
            var scatter = new PlantScatter(grid, field, seed);
            return Enumerable.Range(0, grid.Tiles.Length).Select(i =>
            {
                var plants = new List<Plant>();
                scatter.Fill(i % grid.Width, i / grid.Width, plants);
                return plants;
            }).ToArray();
        }

        IEnumerable<List<Plant>> On(TerrainKind kind) => _plants.Where((_, i) => _grid.Tiles[i] == kind);

        [Test]
        public void The_same_world_gets_the_same_plants_and_another_does_not()
        {
            Assert.That(Grow(_grid, _field, Seed).SelectMany(p => p), Is.EqualTo(_plants.SelectMany(p => p)));
            Assert.That(Grow(_grid, _field, Seed + 1).SelectMany(p => p), Is.Not.EqualTo(_plants.SelectMany(p => p)));
        }

        [Test]
        public void Forests_are_dense_grass_is_open_and_stone_and_water_are_bare()
        {
            double Trees(TerrainKind kind) => On(kind).Average(p => p.Count(q => q.IsTree));
            Assert.That(Trees(TerrainKind.Forest), Is.InRange(2.5, 6));
            Assert.That(Trees(TerrainKind.Grass), Is.InRange(0.05, 1));
            foreach (var kind in new[] { TerrainKind.Rock, TerrainKind.Mountain, TerrainKind.Water })
                Assert.That(On(kind).All(p => p.Count == 0), $"{kind}");
            Assert.That(On(TerrainKind.Grass).SelectMany(p => p).Any(p => p.Kind == PlantKind.Fern), Is.False);
        }

        [Test]
        public void Plants_stand_on_dry_land_inside_their_tile()
        {
            for (var i = 0; i < _plants.Length; i++)
                foreach (var plant in _plants[i])
                {
                    Assert.That((int)plant.Y * _grid.Width + (int)plant.X, Is.EqualTo(i));
                    Assert.That(_field.ShoreAt(plant.X, plant.Y), Is.LessThan(0));
                    Assert.That(plant.Size, Is.InRange(0.5f, 1.5f));
                }
        }

        [Test]
        public void The_lines_between_tile_centres_stay_clear()
        {
            foreach (var plant in _plants.SelectMany(p => p))
            {
                float a = Math.Abs(plant.X % 1 - 0.5f), b = Math.Abs(plant.Y % 1 - 0.5f);
                var line = Math.Min(Math.Min(a, b), Math.Abs(a - b) / MathF.Sqrt(2));
                Assert.That(line, Is.GreaterThan(PlantScatter.PathMargin - 1e-3f), $"{plant.X}, {plant.Y}");
            }
        }

        [Test]
        public void Willows_grow_by_water()
        {
            var willows = _plants.SelectMany(p => p).Where(p => p.Kind == PlantKind.Riverside).ToList();
            Assert.That(willows, Is.Not.Empty);
            foreach (var p in willows)
                Assert.That(Enumerable.Range(0, 25).Any(i => _field.Water.IsWater((int)p.X + i % 5 - 2, (int)p.Y + i / 5 - 2)));
        }

        [Test]
        public void Conifers_take_over_higher_up()
        {
            double Share(float height)
            {
                var grid = new TerrainGrid
                {
                    Width = 30,
                    Height = 30,
                    Tiles = Enumerable.Repeat(TerrainKind.Forest, 900).ToArray(),
                    Elevation = Enumerable.Repeat(height, 900).ToArray(),
                };
                var trees = Grow(grid, new HeightField(grid, Seed), Seed).SelectMany(p => p).Where(p => p.IsTree).ToList();
                return trees.Count == 0 ? -1 : trees.Count(p => p.Kind == PlantKind.Conifer) / (double)trees.Count;
            }
            Assert.That(Share(20), Is.LessThan(0.3));
            Assert.That(Share(160), Is.GreaterThan(0.7));
            Assert.That(Share(200), Is.EqualTo(-1), "above the tree line");
        }

        [Test]
        public void The_map_finds_a_tiles_trees_in_the_order_they_were_grown()
        {
            var map = ScatterMap<Plant>.Build(new PlantScatter(_grid, _field, Seed).Fill, _field, CancellationToken.None).Result;
            var found = new List<int>();
            for (var i = 0; i < _plants.Length; i++)
            {
                found.Clear();
                map.OnTile(i % _grid.Width, i / _grid.Width, found);
                Assert.That(found.Select(n => map.All[n]), Is.EqualTo(_plants[i].Where(p => !p.IsSmall)));
            }
        }

        [Test]
        public void The_map_holds_every_plant_and_finds_those_around_a_place()
        {
            var map = ScatterMap<Plant>.Build(new PlantScatter(_grid, _field, Seed).Fill, _field, CancellationToken.None).Result;
            Assert.That(map.All.Length, Is.EqualTo(_plants.Sum(p => p.Count)));
            Assert.That(map.All.ToHashSet().SetEquals(_plants.SelectMany(p => p)));
            for (var i = 0; i < map.All.Length; i++)
                Assert.That(map.All[i].Kind == PlantKind.Fern, Is.EqualTo(i >= map.SmallFrom));
            foreach (var (x, y) in new[] { (0f, 0f), (33.3f, 47.9f), (_grid.Width - 0.1f, _grid.Height - 0.1f) })
            {
                var found = new List<int>();
                map.Around(x, y, 5.5f, found);
                var near = Enumerable.Range(0, map.All.Length).Where(i => Math.Pow(map.All[i].X - x, 2) + Math.Pow(map.All[i].Y - y, 2) < 5.5 * 5.5);
                Assert.That(found, Is.EquivalentTo(near));
            }
        }

        [Test]
        public void The_year_goes_round_without_jumps()
        {
            var before = SeasonLook.At(364.9);
            for (var day = 0; day <= 730; day++)
            {
                var now = SeasonLook.At(day / 2.0);
                foreach (var (a, b) in new[] { (before.Fresh, now.Fresh), (before.Autumn, now.Autumn), (before.Bare, now.Bare), (before.Dry, now.Dry) })
                {
                    Assert.That(b, Is.InRange(0f, 1f), $"day {day / 2.0}");
                    Assert.That(Math.Abs(a - b), Is.LessThan(0.09f), $"day {day / 2.0}");
                }
                before = now;
            }
        }

        [Test]
        public void Seasons_look_like_themselves()
        {
            var (spring, summer, autumn, winter) = (SeasonLook.At(35), SeasonLook.At(135), SeasonLook.At(240), SeasonLook.At(310));
            Assert.That(spring.Fresh, Is.GreaterThan(0.9f));
            Assert.That(spring.Bare, Is.LessThan(0.05f));
            Assert.That(summer.Autumn + summer.Bare + summer.Fresh, Is.LessThan(0.05f));
            Assert.That(autumn.Autumn, Is.GreaterThan(0.9f));
            Assert.That(autumn.Bare, Is.LessThan(0.3f));
            Assert.That(winter.Bare, Is.GreaterThan(0.95f));
            Assert.That(winter.Dry, Is.GreaterThan(0.95f));
        }
    }
}
