using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class PropTests
    {
        static readonly string[] Recipes = { "lean_to", "brick_hut", "store_pit", "field", "pen", "workshop", "kiln", "palisade", "records" };

        static StructureBody Built(string kind, float condition = 100) => new() { Kind = kind, Complete = true, Progress = 1, Condition = condition };

        static List<Prop> Shown(List<Prop> all, float share) => all.Where(p => p.ShownAt(share)).ToList();

        [Test]
        public void Every_drawn_shape_has_sound_faces()
        {
            foreach (var shape in Enum.GetValues(typeof(PropShape)).Cast<PropShape>().Where(PropShapes.IsDrawn))
            {
                var s = PropShapes.Draw(shape);
                Assert.That(s.Triangles, Has.Count.InRange(3, 12000), $"{shape}");
                Assert.That(new[] { s.Normals.Count, s.Across.Count, s.Colours.Count }, Is.All.EqualTo(s.Points.Count), $"{shape}");
                Assert.That(s.Normals.All(n => Math.Abs(n.Length() - 1) < 0.01f), $"{shape}: normals");
                Assert.That(s.Points.All(p => Math.Abs(p.X) < 5 && Math.Abs(p.Z) < 5 && p.Y < 5 && p.Y > -2), $"{shape}: size");
                for (var i = 0; i < s.Triangles.Count; i += 3)
                {
                    var (a, b, c) = (s.Points[s.Triangles[i]], s.Points[s.Triangles[i + 1]], s.Points[s.Triangles[i + 2]]);
                    var face = Vector3.Cross(b - a, c - a);
                    Assert.That(face.Length(), Is.GreaterThan(0), $"{shape}: empty triangle");
                    var normal = s.Normals[s.Triangles[i]] + s.Normals[s.Triangles[i + 1]] + s.Normals[s.Triangles[i + 2]];
                    Assert.That(Vector3.Dot(face, normal), Is.GreaterThan(0), $"{shape}: triangle {i / 3} faces against its light");
                }
            }
        }

        [Test]
        public void A_block_is_seen_from_outside()
        {
            var s = new Sketch().Use(Surface.Wood, 1, 1, 1).Box(new Vector3(-1, 0, -1), new Vector3(1, 2, 1), 0.3f);
            Assert.That(s.Triangles, Has.Count.EqualTo(36));
            for (var i = 0; i < s.Points.Count; i++) Assert.That(Vector3.Dot(s.Normals[i], s.Points[i] - Vector3.UnitY), Is.GreaterThan(0));
        }

        [Test]
        public void Resources_dwindle_step_by_step_and_grow_back()
        {
            foreach (var (kind, shape) in new[] { (ResourceKind.Berries, PropShape.Fruit), (ResourceKind.Fibre, PropShape.Fibre), (ResourceKind.Stone, PropShape.Boulder), (ResourceKind.Ore, PropShape.OreBoulder), (ResourceKind.Clay, PropShape.ClayLump), (ResourceKind.Wood, PropShape.Log) })
            {
                var all = ResourceLayout.Of(kind, 7, 3, 4);
                int At(float share) => Shown(all, share).Count(p => p.Shape == shape);
                Assert.That(At(1), Is.GreaterThan(0), $"{kind}");
                Assert.That(At(0), Is.Zero, $"{kind} when empty");
                Assert.That(At(0.001f), Is.GreaterThan(0), $"{kind} with a little left");
                var counts = Enumerable.Range(0, 101).Select(i => At(i / 100f)).ToList();
                Assert.That(counts, Is.Ordered, $"{kind}");
            }
        }

        [Test]
        public void Used_up_resources_leave_something_behind_but_water_needs_nothing()
        {
            foreach (var kind in new[] { ResourceKind.Berries, ResourceKind.Fibre, ResourceKind.Stone, ResourceKind.Ore, ResourceKind.Clay })
                Assert.That(Shown(ResourceLayout.Of(kind, 1, 0, 0), 0), Is.Not.Empty, $"{kind}");
            Assert.That(ResourceLayout.Of(ResourceKind.Water, 1, 0, 0), Is.Empty);
            Assert.That(Shown(ResourceLayout.Of(ResourceKind.Meat, 1, 0, 0), 0.5f), Has.Count.EqualTo(1));
        }

        [Test]
        public void Every_felled_tree_leaves_its_stump()
        {
            var trees = Enumerable.Range(0, 5).Select(i => new Plant(PlantKind.Broadleaf, 0, 10.2f + i * 0.1f, 20.7f, 1, 0, 0)).ToList();
            var all = ResourceLayout.Of(ResourceKind.Wood, 9, 10, 20, trees);
            for (var i = 0; i <= 50; i++)
            {
                var share = i / 50f;
                var up = ResourceLayout.TreesUp(trees.Count, share);
                Assert.That(Shown(all, share), Has.Count.EqualTo(trees.Count - up), $"{share}");
                // The trees that fell are the last ones.
                if (up < trees.Count) Assert.That(Shown(all, share).Min(p => p.East), Is.EqualTo((10.2f + up * 0.1f - 10.5f) * 10).Within(1e-3));
            }
            Assert.That(ResourceLayout.TreesUp(5, 0), Is.Zero);
            Assert.That(ResourceLayout.TreesUp(5, 0.01f), Is.EqualTo(1));
            Assert.That(ResourceLayout.TreesUp(5, 1), Is.EqualTo(5));
        }

        [Test]
        public void Things_stay_on_their_own_tile()
        {
            for (var id = 1; id < 60; id++)
            {
                foreach (ResourceKind kind in Enum.GetValues(typeof(ResourceKind)))
                    foreach (var p in ResourceLayout.Of(kind, id, id, 2 * id)) Inside(p, $"{kind}");
                foreach (var kind in Recipes)
                    foreach (var body in new[] { Built(kind), Built(kind, 0), new StructureBody { Kind = kind, Progress = 0.5f, Delivered = { ["wood"] = 2, ["stone"] = 1 } } })
                        foreach (var p in StructureLayout.Of(body, id)) Inside(p, kind);
            }
            static void Inside(Prop p, string what) => Assert.That(MathF.Sqrt(p.East * p.East + p.North * p.North), Is.LessThan(6.5f), what);
        }

        [Test]
        public void Every_recipe_has_a_building_a_site_and_a_ruin_of_its_own()
        {
            var seen = new HashSet<string>();
            foreach (var kind in Recipes)
            {
                string Shapes(StructureBody s) => string.Join(",", StructureLayout.Of(s, 1).Select(p => p.Shape).Distinct().OrderBy(p => p));
                var built = Shapes(Built(kind));
                Assert.That(seen.Add(built), $"{kind} looks like another: {built}");
                Assert.That(built, Does.Not.Contain(nameof(PropShape.Frame)), kind);
                Assert.That(Shapes(new StructureBody { Kind = kind }), Is.Not.EqualTo(built), kind);
                if (kind != "field") Assert.That(Shapes(Built(kind, 0)), Is.Not.EqualTo(built), kind);
            }
            Assert.That(StructureLayout.Of(Built("observatory"), 1).Single().Shape, Is.EqualTo(PropShape.Frame), "unknown kinds");
        }

        [Test]
        public void Sites_show_what_was_brought()
        {
            var site = new StructureBody { Kind = "brick_hut", Needed = { ["brick"] = 12, ["wood"] = 4 } };
            var empty = StructureLayout.LookOf(site);
            Assert.That(StructureLayout.Of(site, 1).Select(p => p.Shape), Is.All.EqualTo(PropShape.Post));
            site.Delivered["brick"] = 3;
            Assert.That(StructureLayout.LookOf(site), Is.Not.EqualTo(empty));
            Assert.That(StructureLayout.Of(site, 1).Select(p => p.Shape), Does.Contain(PropShape.BrickPile).And.Not.Contain(PropShape.LogPile));
            site.Progress = 0.6f;
            Assert.That(StructureLayout.Of(site, 1).Select(p => p.Shape), Does.Contain(PropShape.Frame));
        }

        [Test]
        public void Crops_grow_ripen_and_are_picked()
        {
            StructureBody Field(float growth, int ripe) => new() { Kind = "field", Complete = true, Condition = 0, Crop = new Crop { Growth = growth, Ripe = ripe } };
            List<Prop> Plants(StructureBody s, PropShape shape) => StructureLayout.Of(s, 5).Where(p => p.Shape == shape).ToList();

            Assert.That(StructureLayout.IsRuin(Field(0.5f, 0)), Is.False);
            Assert.That(Plants(Field(0, 0), PropShape.Bush), Is.Empty);
            var young = Plants(Field(0.2f, 0), PropShape.Bush);
            var grown = Plants(Field(0.9f, 0), PropShape.Bush);
            Assert.That(young, Has.Count.EqualTo(grown.Count).And.Not.Empty);
            Assert.That(young.Max(p => p.Size), Is.LessThan(grown.Min(p => p.Size)));
            Assert.That(Plants(Field(0.9f, 0), PropShape.Fruit), Is.Empty);
            Assert.That(Plants(Field(0, 36), PropShape.Fruit), Has.Count.EqualTo(36));
            Assert.That(Plants(Field(0, 12), PropShape.Fruit), Has.Count.EqualTo(12));
            Assert.That(StructureLayout.LookOf(Field(0.2f, 0)), Is.Not.EqualTo(StructureLayout.LookOf(Field(0.9f, 0))));
            Assert.That(StructureLayout.LookOf(Field(0.201f, 0)), Is.EqualTo(StructureLayout.LookOf(Field(0.202f, 0))));
        }

        [Test]
        public void Buildings_face_many_ways_but_always_the_same()
        {
            float TurnOf(long id) => StructureLayout.Of(Built("brick_hut"), id).Single().Turn;
            Assert.That(Enumerable.Range(1, 200).Select(i => TurnOf(i)).Distinct().Count(), Is.EqualTo(8));
            Assert.That(TurnOf(77), Is.EqualTo(TurnOf(77)));
        }

        static readonly (string Name, Func<float, float, float> At)[] Grounds =
        {
            ("level", (_, _) => 40),
            ("gentle", (x, z) => 40 + 0.12f * x),
            ("steep", (x, z) => 40 + 0.5f * x - 0.4f * z),
            ("very steep", (x, z) => 40 - 1.1f * z),
            ("hollow", (x, z) => 40 + 0.15f * (x * x + z * z)),
            ("bank", (x, z) => x > 1.1f ? 36 : 40),
        };

        [Test]
        public void Buildings_stand_level_on_footings_that_reach_the_ground()
        {
            foreach (var kind in Recipes)
                foreach (var body in new[] { Built(kind), Built(kind, 0), new StructureBody { Kind = kind, Progress = 0.5f } })
                    foreach (var (name, at) in Grounds)
                        for (var id = 1L; id < 12; id++)
                        {
                            var what = $"{kind} {body.Condition} on {name}";
                            var all = StructureLayout.Of(body, id, at);
                            foreach (var p in all.Where(p => Footing.Of(p.Shape) != null))
                            {
                                var under = Footing.Of(p.Shape).Value;
                                float lowest = float.MaxValue, highest = float.MinValue;
                                for (var i = -10; i <= 10; i++)
                                    for (var j = -10; j <= 10; j++)
                                    {
                                        var spot = new Prop(p.Shape, i / 10f * under.Wide * p.Size, (j / 10f * under.Deep + under.North) * p.Size).Turned(p.Turn);
                                        var ground = at(p.East + spot.East, p.North + spot.North);
                                        (lowest, highest) = (Math.Min(lowest, ground), Math.Max(highest, ground));
                                    }
                                Assert.That(p.Floor, Is.Not.Null.And.GreaterThanOrEqualTo(highest - Footing.Sunk - 0.1f), $"{what}: sunk");
                                Assert.That(p.Floor, Is.LessThanOrEqualTo(highest + 0.01f), $"{what}: floats");
                                var courses = all.Where(c => c.Shape == under.Course).OrderByDescending(c => c.Floor).ToList();
                                if (courses.Count == 0)
                                {
                                    Assert.That(p.Floor - lowest, Is.LessThanOrEqualTo(Footing.Bare + 0.05f), $"{what}: needs a footing");
                                    continue;
                                }
                                Assert.That(courses[0].Floor.Value, Is.EqualTo(p.Floor.Value).Within(1e-3), what);
                                for (var i = 1; i < courses.Count; i++) Assert.That(courses[i - 1].Floor - courses[i].Floor, Is.EqualTo(PropShapes.CourseHeight * courses[i - 1].Size).Within(1e-3), $"{what}: gap");
                                Assert.That(courses[^1].Floor - PropShapes.CourseHeight * courses[^1].Size, Is.LessThan(lowest), $"{what}: hangs over the ground");
                            }
                        }
        }

        [Test]
        public void Only_sloping_ground_needs_a_footing_and_things_on_the_floor_rise_with_it()
        {
            Assert.That(StructureLayout.Of(Built("brick_hut"), 3, (_, _) => 12).Select(p => p.Shape), Is.EqualTo(new[] { PropShape.BrickHut }));
            var ruin = StructureLayout.Of(Built("brick_hut", 0), 3, (x, _) => x * 0.8f);
            var walls = ruin.Single(p => p.Shape == PropShape.BrokenWalls);
            Assert.That(ruin.Single(p => p.Shape == PropShape.FallenPoles).Floor, Is.EqualTo(walls.Floor));
            // What lies beside the building stays on the ground.
            Assert.That(StructureLayout.Of(Built("kiln"), 3, (x, _) => x * 0.8f).Single(p => p.Shape == PropShape.LogPile).Floor, Is.Null);
        }

        [Test]
        public void Doors_look_uphill_where_it_is_steep()
        {
            for (var way = 0; way < 16; way++)
            {
                float e = MathF.Sin(way * MathF.PI / 8), n = MathF.Cos(way * MathF.PI / 8);
                var hut = StructureLayout.Of(Built("brick_hut"), way, (x, z) => 0.6f * (x * e + z * n))[0];
                // The door looks along -z before it is turned.
                Assert.That(-MathF.Sin(hut.Turn) * e - MathF.Cos(hut.Turn) * n, Is.GreaterThan(0.92f), $"{way}");
                var gentle = StructureLayout.Of(Built("brick_hut"), way, (x, z) => 0.1f * (x * e + z * n))[0];
                Assert.That(gentle.Turn, Is.EqualTo(StructureLayout.Of(Built("brick_hut"), way)[0].Turn));
            }
        }

        [Test]
        public void Ground_is_bare_around_buildings_only()
        {
            var map = new TroddenMap(20, 10);
            map.Draw(new[] { (5.5f, 5.5f, 4f), (19.9f, 0.1f, 4f) });
            byte At(float x, float y) => map.Shares[(int)(y * TroddenMap.PerTile) * map.Width + (int)(x * TroddenMap.PerTile)];
            Assert.That(At(5.5f, 5.5f), Is.EqualTo(255));
            Assert.That(At(5.95f, 5.5f), Is.InRange(1, 254));
            Assert.That(At(6.5f, 5.5f), Is.Zero);
            Assert.That(At(19.9f, 0.1f), Is.EqualTo(255));
            map.Draw(Array.Empty<(float, float, float)>());
            Assert.That(map.Shares, Is.All.Zero);
        }
    }
}
