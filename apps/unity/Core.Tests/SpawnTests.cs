using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    public class SpawnTests
    {
        const ulong Seed = 5;
        static readonly Vector3 Morning = SunPath.SunDirection(540, 40);

        static TerrainGrid Land(Func<int, int, TerrainKind> kind, Func<int, int, float> height, int size = 128)
        {
            var grid = new TerrainGrid { Width = size, Height = size, Tiles = new TerrainKind[size * size], Elevation = new float[size * size] };
            for (var i = 0; i < grid.Tiles.Length; i++) (grid.Tiles[i], grid.Elevation[i]) = (kind(i % size, i / size), height(i % size, i / size));
            return grid;
        }

        /// <summary>A lake in the west, a meadow, a wood in the south and mountains in the east.</summary>
        static TerrainGrid Valley() => Land(
            (x, y) => x < 30 ? TerrainKind.Water : x > 100 ? TerrainKind.Mountain : y < 35 ? TerrainKind.Forest : TerrainKind.Grass,
            (x, y) => x < 30 ? 2 : x > 100 ? 40 + (x - 100) * 8 : 6 + (x - 30) * 0.3f);

        static SpawnPoints In(TerrainGrid grid, IEnumerable<Position> buildings = null, IEnumerable<Position> movers = null, SettlementSummary[] settlements = null) =>
            new(grid, new HeightField(grid, Seed), Seed, buildings ?? Array.Empty<Position>(), movers ?? Array.Empty<Position>(), settlements ?? Array.Empty<SettlementSummary>(), Morning);

        static Position At(float x, float y) => new() { X = x, Y = y };

        [Test]
        public void One_arrives_on_firm_open_ground_each_time()
        {
            var grid = Valley();
            var homes = new[] { At(60, 70), At(63, 72), At(58, 74), At(62, 76) };
            var village = new[] { new SettlementSummary { Id = 1, X = 61, Y = 73, Radius = 8 } };
            var points = In(grid, homes, new[] { At(66, 70), At(80, 60) }, village);
            var heights = new HeightField(grid, Seed);
            var plants = new PlantScatter(grid, heights, Seed);
            for (ulong chance = 1; chance <= 12; chance++)
            {
                var p = points.Find(chance).Value;
                float x = p.X / 10, y = p.Z / 10;
                Assert.That(points.IsFirm(x, y));
                Assert.That(heights.SurfaceAt(x, y), Is.EqualTo(heights.At(x, y)), "dry");
                Assert.That(homes.All(b => Vector2.Distance(new(b.X, b.Y), new(x, y)) * 10 >= SpawnPoints.ClearOfBuildings));
                var near = new List<Plant>();
                for (var ty = (int)y - 1; ty <= (int)y + 1; ty++)
                    for (var tx = (int)x - 1; tx <= (int)x + 1; tx++) plants.Fill(tx, ty, near);
                Assert.That(near.Where(t => !t.IsSmall).All(t => Vector2.Distance(new(t.X, t.Y), new(x, y)) * 10 >= SpawnPoints.ClearOfPlants));
                Assert.That(p.Yaw, Is.InRange(0f, 360f));
                Assert.That(p.Pitch, Is.InRange(-10f, 10f));
            }
        }

        [Test]
        public void Chance_decides_and_the_same_chance_gives_the_same_place()
        {
            var points = In(Valley());
            var places = Enumerable.Range(1, 10).Select(i => points.Find((ulong)i).Value).ToList();
            Assert.That(places.Select(p => (p.X, p.Z)).Distinct().Count(), Is.GreaterThanOrEqualTo(8));
            var again = points.Find(3).Value;
            Assert.That((again.X, again.Z, again.Yaw), Is.EqualTo((places[2].X, places[2].Z, places[2].Yaw)));
        }

        [Test]
        public void A_village_is_what_one_looks_at()
        {
            var homes = Enumerable.Range(0, 9).Select(i => At(58 + i % 3 * 3, 70 + i / 3 * 3)).ToArray();
            var points = In(Valley(), homes, homes.Select(h => At(h.X + 0.7f, h.Y + 0.6f)), new[] { new SettlementSummary { Id = 1, X = 61, Y = 73, Radius = 8 } });
            var seen = 0;
            for (ulong chance = 1; chance <= 10; chance++)
            {
                var p = points.Find(chance).Value;
                var towards = Math.Atan2(610 - p.X, 730 - p.Z) * 180 / Math.PI - p.Yaw;
                towards -= 360 * Math.Round(towards / 360);
                if (Math.Abs(towards) < 45 && Vector2.Distance(new(p.X, p.Z), new(610, 730)) < 260) seen++;
            }
            Assert.That(seen, Is.GreaterThanOrEqualTo(7));
        }

        [Test]
        public void An_empty_meadow_will_do_and_an_ocean_or_a_cliff_will_not()
        {
            Assert.That(In(Land((_, _) => TerrainKind.Grass, (_, _) => 5, 64)).Find(1), Is.Not.Null);
            Assert.That(In(Land((_, _) => TerrainKind.Water, (_, _) => 0, 64)).Find(1), Is.Null);
            Assert.That(In(Land((_, _) => TerrainKind.Grass, (x, _) => x * 9, 64)).Find(1), Is.Null);
        }

        [Test]
        public void It_is_found_quickly()
        {
            var points = In(Valley(), Enumerable.Range(0, 300).Select(i => At(40 + i % 20 * 2, 40 + i / 20 * 3)), Enumerable.Range(0, 900).Select(i => At(35 + i % 60, 40 + i / 60 * 4)));
            points.Find(1);
            var watch = Stopwatch.StartNew();
            points.Find(2);
            TestContext.Out.WriteLine($"{watch.ElapsedMilliseconds} ms");
            Assert.That(watch.ElapsedMilliseconds, Is.LessThan(1500));
        }
    }
}
