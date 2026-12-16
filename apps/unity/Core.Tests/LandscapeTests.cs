using System;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class LandscapeTests
    {
        const ulong Seed = 42;

        TerrainGrid _grid;
        HeightField _field;

        [OneTimeSetUp]
        public void Load()
        {
            _grid = Fixtures.Messages("replay.json").Select(m => m.Message).OfType<SnapshotMessage>().First().Terrain;
            _field = new HeightField(_grid, Seed);
        }

        static TerrainGrid Grid(int width, string tiles, params float[] elevation) => new TerrainGrid
        {
            Width = width,
            Height = tiles.Length / width,
            Tiles = tiles.Select(c => c == '~' ? TerrainKind.Water : c == '^' ? TerrainKind.Mountain : TerrainKind.Grass).ToArray(),
            Elevation = elevation.Length == 1 ? Enumerable.Repeat(elevation[0], tiles.Length).ToArray() : elevation,
        };

        [Test]
        public void A_tile_is_ten_metres()
        {
            Assert.That(TileSpace.ToMetres(304), Is.EqualTo(3040));
            Assert.That(TileSpace.ToTiles(TileSpace.ToMetres(12.5f)), Is.EqualTo(12.5f));
        }

        [Test]
        public void The_same_seed_gives_the_same_ground_and_another_seed_does_not()
        {
            var again = new HeightField(_grid, Seed);
            var other = new HeightField(_grid, Seed + 1);
            var differs = false;
            for (var i = 0; i < 5000; i++)
            {
                float x = i * 0.737f % _grid.Width, y = i * 0.391f % _grid.Height;
                Assert.That(again.At(x, y), Is.EqualTo(_field.At(x, y)));
                differs |= Math.Abs(other.At(x, y) - _field.At(x, y)) > 0.05f;
            }
            Assert.That(differs);
        }

        [Test]
        public void Noise_is_pinned_so_worlds_look_the_same_in_every_version()
        {
            var noise = new SeededNoise(42, 1);
            Assert.That(noise.Fractal(3.3f, 7.7f, 4), Is.EqualTo(PinnedNoise).Within(1e-5));
        }

        const float PinnedNoise = -0.0731518f;

        [Test]
        public void Noise_stays_within_bounds()
        {
            var noise = new SeededNoise(7, 9);
            for (var i = 0; i < 20000; i++)
                Assert.That(noise.Fractal(i * 0.173f - 900, i * 0.311f - 2000, 4), Is.InRange(-1f, 1f));
        }

        [Test]
        public void Water_tiles_stay_water_and_land_tiles_stay_land_around_their_centres()
        {
            for (var y = 0; y < _grid.Height; y++)
                for (var x = 0; x < _grid.Width; x++)
                    foreach (var dx in new[] { 0.35f, 0.5f, 0.65f })
                        foreach (var dy in new[] { 0.35f, 0.5f, 0.65f })
                        {
                            var water = _grid.TileAt(x, y) == TerrainKind.Water;
                            Assert.That(_field.ShoreAt(x + dx, y + dy) > 0, Is.EqualTo(water), $"tile {x},{y}");
                        }
        }

        [Test]
        public void Ground_is_below_the_surface_in_water_and_above_it_on_land()
        {
            for (var y = 0; y < _grid.Height * 8; y++)
                for (var x = 0; x < _grid.Width * 8; x++)
                {
                    float px = x / 8f, py = y / 8f;
                    int cx = (int)Math.Floor(px - 0.5f), cy = (int)Math.Floor(py - 0.5f);
                    float tx = px - 0.5f - cx, ty = py - 0.5f - cy;
                    var w = _field.Water;
                    var level = (w.At(cx, cy) * (1 - tx) + w.At(cx + 1, cy) * tx) * (1 - ty) + (w.At(cx, cy + 1) * (1 - tx) + w.At(cx + 1, cy + 1) * tx) * ty;
                    var shore = _field.ShoreAt(px, py);
                    if (shore > 0) Assert.That(_field.At(px, py), Is.LessThan(level), $"water at {px},{py}");
                    // Surface is only drawn where some of the four centres are water.
                    else if (shore > -0.5f) Assert.That(_field.At(px, py), Is.GreaterThanOrEqualTo(level - 1e-3f), $"land at {px},{py}");
                }
        }

        [Test]
        public void Land_keeps_the_simulations_elevation_at_tile_centres()
        {
            var raised = 0;
            for (var y = 0; y < _grid.Height; y++)
                for (var x = 0; x < _grid.Width; x++)
                {
                    var i = y * _grid.Width + x;
                    var kind = _grid.Tiles[i];
                    if (kind == TerrainKind.Water) continue;
                    var off = _field.At(x + 0.5f, y + 0.5f) - _grid.Elevation[i];
                    var most = HeightField.MaxDetail(kind) + 0.01f;
                    if (Math.Abs(off) <= most) continue;
                    // Only a bank lower than the water beside it may be lifted, and not by much.
                    Assert.That(off, Is.InRange(0f, 6f), $"{kind} {x},{y}");
                    raised++;
                }
            Assert.That(raised, Is.LessThan(_grid.Tiles.Length / 100));
        }

        [Test]
        public void Everything_lies_between_lowest_and_highest()
        {
            for (var y = 0; y <= _grid.Height * 4; y++)
                for (var x = 0; x <= _grid.Width * 4; x++)
                    Assert.That(_field.At(x / 4f, y / 4f), Is.InRange(_field.Lowest, _field.Highest));
        }

        [Test]
        public void The_ground_has_no_cracks()
        {
            // Across the lines between tile centres, where the pieces of the surface meet.
            for (var y = 0; y < _grid.Height; y++)
                for (var x = 1; x < _grid.Width; x++)
                {
                    var before = _field.At(x + 0.5f - 1e-4f, y + 0.2f);
                    var after = _field.At(x + 0.5f + 1e-4f, y + 0.2f);
                    Assert.That(after, Is.EqualTo(before).Within(0.1f), $"{x},{y}");
                }
        }

        [Test]
        public void Neighbouring_blocks_share_their_edge_exactly()
        {
            const int n = 33;
            const float step = 0.15625f;
            var left = new float[n, n];
            var right = new float[n, n];
            _field.Fill(left, 0, 64, step, step, _field.Lowest, 400);
            _field.Fill(right, n - 1, 64, step, step, _field.Lowest, 400);
            for (var j = 0; j < n; j++) Assert.That(right[j, 0], Is.EqualTo(left[j, n - 1]));
        }

        [Test]
        public void A_lake_is_level_and_lies_below_its_banks()
        {
            var lake = Grid(5, "......~~...~~.......", 20, 20, 20, 20, 20, 20, 18, 22, 20, 20, 20, 19, 20, 20, 20, 20, 20, 20, 20, 20);
            var levels = new WaterLevels(lake);
            Assert.That(levels.At(1, 1), Is.EqualTo(levels.At(2, 1)));
            Assert.That(levels.At(2, 2), Is.EqualTo(levels.At(2, 1)));
            Assert.That(levels.At(1, 1), Is.LessThan(18));
            Assert.That(float.IsNaN(new WaterLevels(Grid(2, "....", 5)).At(0, 0)));
        }

        [Test]
        public void A_single_water_tile_is_still_a_pond()
        {
            var field = new HeightField(Grid(3, "....~....", 10), Seed);
            Assert.That(field.ShoreAt(1.5f, 1.5f), Is.GreaterThan(0));
            Assert.That(field.At(1.5f, 1.5f), Is.LessThan(field.Water.At(1, 1)));
        }

        [Test]
        public void The_water_surface_covers_the_map_to_its_edges_and_faces_up()
        {
            var field = new HeightField(Grid(2, "~~~~", 10), Seed);
            var s = WaterSurface.Build(field, new WaterFlow(field.Water, 2, 2), -1, -1, 2, 2);
            var x = s.Positions.Where((_, i) => i % 3 == 0).ToList();
            Assert.That(x.Min(), Is.EqualTo(0));
            Assert.That(x.Max(), Is.EqualTo(20));
            Vector3 P(int i) => new Vector3(s.Positions[i * 3], s.Positions[i * 3 + 1], s.Positions[i * 3 + 2]);
            for (var t = 0; t < s.Triangles.Count; t += 3)
            {
                Vector3 a = P(s.Triangles[t]), b = P(s.Triangles[t + 1]), c = P(s.Triangles[t + 2]);
                Assert.That(Vector3.Cross(b - a, c - a).Y, Is.GreaterThanOrEqualTo(0));
            }
            Assert.That(s.Flow.Count / 2, Is.EqualTo(s.Positions.Count / 3));
            var dry = new HeightField(Grid(2, "....", 10), Seed);
            Assert.That(WaterSurface.Build(dry, new WaterFlow(dry.Water, 2, 2), -1, -1, 2, 2).Triangles, Is.Empty);
        }

        float[] Cover(TerrainGrid grid, float x, float y, float height, float slope)
        {
            var weights = new float[GroundCover.LayerCount];
            new GroundCover(grid, new HeightField(grid, Seed), Seed).WeightsAt(x, y, height, slope, weights);
            return weights;
        }

        static float[] Falling(int width, int height, float perRow) =>
            Enumerable.Range(0, width * height).Select(i => 20 + i / width * perRow).ToArray();

        [TestCase(0.5f, -1)]
        [TestCase(-0.5f, 1)]
        public void A_river_runs_to_its_lower_end(float risePerRow, int north)
        {
            const string straight = "..~....~....~....~....~....~....~..";
            var flow = new WaterFlow(new WaterLevels(Grid(5, straight, Falling(5, 7, risePerRow))), 5, 7);
            for (var y = 0; y < 7; y++)
            {
                Assert.That(flow.At(2, y).North * north, Is.GreaterThan(0.2f), $"row {y}");
                Assert.That(flow.At(2, y).East, Is.Zero.Within(1e-4), $"row {y}");
                // The surface runs on under the bank.
                Assert.That(flow.At(1, y).North * north, Is.GreaterThan(0.2f), $"bank {y}");
            }
        }

        [Test]
        public void A_river_follows_its_bends()
        {
            // Comes in at the top right, crosses to the left and leaves at the bottom.
            const string bent = ".~......" + ".~......" + ".~~~~~~." + "......~." + "......~.";
            var flow = new WaterFlow(new WaterLevels(Grid(8, bent, Falling(8, 5, 1))), 8, 5);
            Assert.That(flow.At(4, 2).East, Is.LessThan(-0.2f));
            Assert.That(Math.Abs(flow.At(4, 2).North), Is.LessThan(0.15f));
            Assert.That(flow.At(1, 0).North, Is.LessThan(-0.2f));
        }

        [Test]
        public void Lakes_stand_still_and_steep_rivers_run_faster()
        {
            const string lake = "......~~...~~.......";
            var still = new WaterFlow(new WaterLevels(Grid(5, lake, 20)), 5, 4);
            Assert.That(still.At(2, 1), Is.EqualTo((0f, 0f)));
            // Long enough that its ends don't flatten its middle.
            var straight = string.Concat(Enumerable.Repeat(".~.", 60));
            float Speed(float fall) => -new WaterFlow(new WaterLevels(Grid(3, straight, Falling(3, 60, fall))), 3, 60).At(1, 30).North;
            Assert.That(Speed(2), Is.GreaterThan(Speed(0.1f) * 1.2f));
        }

        [Test]
        public void The_worlds_river_moves_everywhere_at_a_believable_speed()
        {
            var flow = new WaterFlow(_field.Water, _grid.Width, _grid.Height);
            Assert.That(_field.Water.Rivers, Has.Count.EqualTo(1));
            foreach (var i in _field.Water.Rivers[0])
            {
                var (east, north) = flow.At(i % _grid.Width, i / _grid.Width);
                Assert.That(Math.Sqrt(east * east + north * north), Is.InRange(0.2, 2.7), $"{i % _grid.Width},{i / _grid.Width}");
            }
        }

        [Test]
        public void Each_tiles_own_ground_leads_at_its_centre_where_it_is_level()
        {
            var cover = new GroundCover(_grid, _field, Seed);
            var weights = new float[GroundCover.LayerCount];
            for (var y = 0; y < _grid.Height; y++)
                for (var x = 0; x < _grid.Width; x++)
                {
                    cover.WeightsAt(x + 0.5f, y + 0.5f, 0, 0, weights);
                    var kind = _grid.TileAt(x, y);
                    var own = weights[(int)GroundCover.LayerOf(kind)];
                    if (kind == TerrainKind.Hill) own += weights[(int)GroundLayer.Scree];
                    Assert.That(own, Is.GreaterThan(0.5f), $"{kind} {x},{y}");
                }
        }

        [Test]
        public void Ground_shares_always_add_up_to_one()
        {
            var cover = new GroundCover(_grid, _field, Seed);
            var weights = new float[GroundCover.LayerCount];
            for (var i = 0; i < 20000; i++)
            {
                float x = i * 0.737f % _grid.Width, y = i * 0.391f % _grid.Height;
                cover.WeightsAt(x, y, _field.At(x, y), i % 60 / 10f, weights);
                Assert.That(weights.Sum(), Is.EqualTo(1).Within(1e-4));
                Assert.That(weights.Min(), Is.GreaterThanOrEqualTo(0));
            }
        }

        [Test]
        public void Steep_ground_is_bare_rock_and_level_ground_is_not()
        {
            var meadow = Grid(3, ".........", 50);
            Assert.That(Cover(meadow, 1.5f, 1.5f, 50, 3)[(int)GroundLayer.Cliff], Is.GreaterThan(0.95f));
            Assert.That(Cover(meadow, 1.5f, 1.5f, 50, 0.4f)[(int)GroundLayer.Cliff], Is.Zero);
        }

        [Test]
        public void Only_high_mountains_have_snow_and_it_slides_off_cliffs()
        {
            float Snow(string tiles, float height, float slope) =>
                Cover(Grid(3, tiles, height), 1.5f, 1.5f, height, slope)[(int)GroundLayer.Snow];
            Assert.That(Snow("^^^^^^^^^", 300, 0), Is.EqualTo(1).Within(1e-4));
            Assert.That(Snow("^^^^^^^^^", 200, 0), Is.Zero);
            Assert.That(Snow(".........", 300, 0), Is.Zero);
            Assert.That(Snow("^^^^^^^^^", 300, 6), Is.Zero);
        }

        [Test]
        public void Loose_stones_gather_at_the_foot_of_mountains()
        {
            float MostScree(string tiles)
            {
                var grid = Grid(5, tiles, 50);
                return Enumerable.Range(0, 50).Max(i => Cover(grid, i / 10f, 3.5f, 50, 0)[(int)GroundLayer.Scree]);
            }
            Assert.That(MostScree("..........^^^^^.........."), Is.GreaterThan(0.2f));
            Assert.That(MostScree("........................."), Is.Zero);
        }

        [Test]
        public void Wet_sand_lines_the_water()
        {
            var pond = Grid(5, "............~............", 10);
            var field = new HeightField(pond, Seed);
            var most = 0f;
            for (var x = 2.5f; x < 4.5f; x += 0.02f)
            {
                var weights = Cover(pond, x, 2.5f, 10, 0);
                var shore = field.ShoreAt(x, 2.5f);
                if (shore > 0.05f) Assert.That(weights[(int)GroundLayer.WaterBed], Is.EqualTo(1).Within(1e-3), $"{x}");
                if (shore <= -0.5f) Assert.That(weights[(int)GroundLayer.WetSand], Is.Zero, $"{x}");
                most = Math.Max(most, weights[(int)GroundLayer.WetSand]);
            }
            Assert.That(most, Is.GreaterThan(0.8f));
        }

        [TestCase(0)]
        [TestCase(91)]
        [TestCase(274)]
        public void The_sun_is_up_exactly_in_the_hosts_daylight(int day)
        {
            for (var minute = 0; minute < 1440; minute++)
            {
                if (minute == 360 || minute == 1080) continue;
                var sun = SunPath.SunDirection(minute, day);
                Assert.That(sun.Length(), Is.EqualTo(1).Within(1e-4));
                Assert.That(sun.Y > 0, Is.EqualTo(minute > 360 && minute < 1080), $"minute {minute}");
                Assert.That(SunPath.MoonDirection(minute, day).Y > 0, Is.Not.EqualTo(sun.Y > 0), $"minute {minute}");
            }
        }

        [Test]
        public void The_sun_rises_in_the_east_and_stands_higher_in_summer()
        {
            Assert.That(SunPath.SunDirection(420, 0).X, Is.GreaterThan(0.9f));
            Assert.That(SunPath.SunDirection(1020, 0).X, Is.LessThan(-0.9f));
            Assert.That(SunPath.SunDirection(720, 91).Y, Is.GreaterThan(SunPath.SunDirection(720, 274).Y + 0.2f));
            Assert.That(SunPath.Daylight(SunPath.SunDirection(720, 274)), Is.EqualTo(1));
            Assert.That(SunPath.Daylight(SunPath.SunDirection(0, 0)), Is.Zero);
        }

        [Test]
        public void The_sky_clock_follows_the_host_without_passing_it()
        {
            var clock = new SkyClock();
            clock.Follow(1440 + 600, 1440);
            Assert.That(clock.MinuteOfDay, Is.EqualTo(600));
            clock.Follow(1440 + 610, 1440);
            var last = clock.Minutes;
            for (var i = 0; i < 200; i++)
            {
                clock.Advance(1 / 60.0);
                Assert.That(clock.Minutes, Is.InRange(last, 2050.0));
                last = clock.Minutes;
            }
            Assert.That(clock.MinuteOfDay, Is.EqualTo(610).Within(0.05));
            // Past midnight it goes on, not back; another world starts at once.
            clock.Follow(2 * 1440 + 5, 1440);
            clock.Advance(0.1);
            Assert.That(clock.Minutes, Is.InRange(2050.0, 2885.0));
            clock.Follow(30, 1440);
            Assert.That(clock.MinuteOfDay, Is.EqualTo(30));
        }

        [Test]
        public void The_sky_clock_reads_worlds_with_other_day_lengths()
        {
            var clock = new SkyClock();
            clock.Follow(50, 100);
            Assert.That(clock.MinuteOfDay, Is.EqualTo(720));
        }
    }
}
