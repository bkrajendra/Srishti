using System;
using System.Collections.Generic;
using System.Linq;
using NUnit.Framework;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Tests
{
    public class TerritoryTests
    {
        static TerrainGrid Land(Func<int, int, TerrainKind> kind = null, int size = 96)
        {
            var grid = new TerrainGrid { Width = size, Height = size, Tiles = new TerrainKind[size * size], Elevation = new float[size * size] };
            for (var i = 0; i < grid.Tiles.Length; i++) grid.Tiles[i] = kind?.Invoke(i % size, i / size) ?? TerrainKind.Grass;
            return grid;
        }

        static SettlementSummary Place(int id, float x, float y, float radius) => new() { Id = id, Name = $"P{id}", X = x, Y = y, Radius = radius };
        static Position At(float x, float y) => new() { X = x, Y = y };

        static List<Position> Line(SettlementSummary of, TerrainGrid grid = null, SettlementSummary[] others = null, params Position[] buildings) =>
            Territory.Outline(grid ?? Land(), of, new[] { of }.Concat(others ?? Array.Empty<SettlementSummary>()).ToList(), buildings);

        static float Area(List<Position> line)
        {
            float sum = 0;
            for (var i = 0; i < line.Count; i++)
            {
                Position a = line[i], b = line[(i + 1) % line.Count];
                sum += a.X * b.Y - b.X * a.Y;
            }
            return sum / 2;
        }

        [Test]
        public void It_holds_the_middle_and_the_buildings_and_no_circle()
        {
            var homes = new[] { At(40, 48), At(55, 50), At(48, 58), At(47, 41) };
            var line = Line(Place(3, 48, 48, 10), buildings: homes);
            Assert.That(Territory.Contains(line, 48, 48));
            foreach (var home in homes) Assert.That(Territory.Contains(line, home.X, home.Y), $"{home.X}, {home.Y}");
            Assert.That(Territory.Contains(line, 20, 48), Is.False);
            var away = line.Select(p => Math.Sqrt((p.X - 48) * (p.X - 48) + (p.Y - 48) * (p.Y - 48))).ToList();
            Assert.That(away.Max() / away.Min(), Is.GreaterThan(1.25));
            Assert.That(Area(line), Is.GreaterThan(100), "counter-clockwise");
        }

        [Test]
        public void The_line_is_smooth_and_closed_and_always_the_same()
        {
            for (var id = 1; id < 40; id++)
            {
                var line = Line(Place(id, 48, 48, 4 + id % 9), buildings: new[] { At(50, 50), At(44, 47) });
                for (var i = 0; i < line.Count; i++)
                {
                    Position a = line[i], b = line[(i + 1) % line.Count];
                    Assert.That(Math.Abs(a.X - b.X) + Math.Abs(a.Y - b.Y), Is.LessThan(1.5f), $"gap in {id}");
                }
                Assert.That(Line(Place(id, 48, 48, 4 + id % 9), buildings: new[] { At(50, 50), At(44, 47) }).Select(p => (p.X, p.Y)), Is.EqualTo(line.Select(p => (p.X, p.Y))));
            }
            Assert.That(Area(Line(Place(1, 48, 48, 8))), Is.Not.EqualTo(Area(Line(Place(2, 48, 48, 8)))));
        }

        [Test]
        public void Neighbours_share_no_land()
        {
            SettlementSummary a = Place(1, 40, 48, 12), b = Place(2, 54, 50, 6);
            var homes = new[] { At(44, 48), At(47, 50), At(50, 49), At(56, 52) };
            List<Position> first = Line(a, null, new[] { b }, homes), second = Line(b, null, new[] { a }, homes);
            var both = 0;
            for (var x = 20f; x < 80; x += 0.5f)
                for (var y = 20f; y < 80; y += 0.5f)
                    if (Territory.Contains(first, x, y) && Territory.Contains(second, x, y)) both++;
            Assert.That(both, Is.LessThan(6));
            Assert.That(Territory.Contains(first, a.X, a.Y) && Territory.Contains(second, b.X, b.Y));
        }

        [Test]
        public void It_keeps_off_lakes_and_mountains_but_crosses_streams()
        {
            var shore = Land((x, _) => x > 52 ? TerrainKind.Water : TerrainKind.Grass);
            var line = Line(Place(1, 48, 48, 10), shore);
            Assert.That(line.Max(p => p.X), Is.LessThan(54.5f));
            Assert.That(line.Min(p => p.X), Is.LessThan(43));
            var stream = Land((x, _) => x == 50 ? TerrainKind.Water : TerrainKind.Grass);
            Assert.That(Territory.Contains(Line(Place(1, 48, 48, 10), stream), 53, 48));
        }

        [Test]
        public void It_grows_with_a_new_building()
        {
            var of = Place(5, 48, 48, 12);
            var before = Line(of, buildings: new[] { At(49, 49) });
            var after = Line(of, null, null, At(49, 49), At(58, 54));
            Assert.That(Territory.Contains(before, 58.5f, 54), Is.False);
            Assert.That(Territory.Contains(after, 58.5f, 54));
        }

        [Test]
        public void It_stays_on_the_map_and_survives_odd_places()
        {
            foreach (var (x, y) in new[] { (0f, 0f), (95.9f, 95.9f), (0.5f, 60), (48, 48) })
            {
                var line = Line(Place(9, x, y, 6), Land((_, _) => TerrainKind.Mountain));
                Assert.That(line, Is.Not.Empty);
                Assert.That(line.All(p => p.X >= 0 && p.Y >= 0 && p.X <= 96 && p.Y <= 96));
            }
        }

        [Test]
        public void From_the_line_there_is_room_to_the_middle_between_two_sides()
        {
            // A strip 20 wide and 200 long, counter-clockwise.
            var strip = new List<System.Numerics.Vector2>();
            for (var x = 0; x < 200; x += 5) strip.Add(new(x, 0));
            for (var y = 0; y < 20; y += 5) strip.Add(new(200, y));
            for (var x = 200; x > 0; x -= 5) strip.Add(new(x, 20));
            for (var y = 20; y > 0; y -= 5) strip.Add(new(0, y));
            Assert.That(Territory.Room(strip, 20, new(0, 1), 50, 5), Is.EqualTo(10).Within(0.01f));
            Assert.That(Territory.Room(strip, 20, new(0, 1), 6, 5), Is.EqualTo(6));
        }
    }
}
