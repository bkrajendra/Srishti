using System;
using System.Linq;
using System.Numerics;
using NUnit.Framework;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.Tests
{
    public class SkyTests
    {
        static SkyLook At(double minute, double day = 0) =>
            new(SunPath.SunDirection(minute, day), SunPath.MoonDirection(minute, day), minute);

        static Vector3[] Colours(SkyLook s) => new[] { s.Sun, s.Moon, s.Zenith, s.Horizon, s.Glow, s.FromSky, s.FromSide, s.FromGround };

        [Test]
        public void TheSkyChangesWithoutJumps([Values(0, 91, 274)] int day)
        {
            for (var minute = 0; minute < 1440; minute++)
            {
                SkyLook now = At(minute, day), next = At((minute + 1) % 1440, day);
                foreach (var (a, b) in Colours(now).Zip(Colours(next), (a, b) => (a, b)))
                    Assert.That(Vector3.Distance(a, b), Is.LessThan(0.09f), $"minute {minute}");
                Assert.That(now.Exposure, Is.EqualTo(next.Exposure).Within(0.03f), $"minute {minute}");
                Assert.That(now.Mist, Is.EqualTo(next.Mist).Within(0.0001f), $"minute {minute}");
                Assert.That(Colours(now).All(c => c.X >= 0 && c.Y >= 0 && c.Z >= 0), $"minute {minute}");
            }
        }

        [Test]
        public void OnlyTheLightThatIsUpShines()
        {
            for (var minute = 0; minute < 1440; minute += 5)
            {
                var s = At(minute);
                if (SunPath.SunDirection(minute, 0).Y <= 0) Assert.That(s.Sun, Is.EqualTo(Vector3.Zero), $"minute {minute}");
                if (SunPath.MoonDirection(minute, 0).Y <= 0) Assert.That(s.Moon, Is.EqualTo(Vector3.Zero), $"minute {minute}");
            }
        }

        [Test]
        public void NightIsDarkAndBlueWithStars()
        {
            SkyLook noon = At(720), night = At(0), dusk = At(1070);
            Assert.That(night.Zenith.Length(), Is.LessThan(noon.Zenith.Length() / 10));
            Assert.That(night.FromSky.Z, Is.GreaterThan(night.FromSky.X * 1.5f));
            Assert.That(night.Stars, Is.EqualTo(1));
            Assert.That(noon.Stars, Is.Zero);
            Assert.That(night.Exposure, Is.GreaterThan(noon.Exposure));
            Assert.That(dusk.Glow.X, Is.GreaterThan(dusk.Glow.Z * 3));
        }

        [Test]
        public void MistBelongsToTheMorning()
        {
            Assert.That(At(390).Mist, Is.GreaterThan(0.001f));
            foreach (var minute in new[] { 0, 720, 1080, 1439 }) Assert.That(At(minute).Mist, Is.Zero);
        }

        static TerrainGrid Map(int width, int height, Func<int, int, TerrainKind> kind, Func<int, int, float> elevation) => new()
        {
            Width = width,
            Height = height,
            Tiles = Enumerable.Range(0, width * height).Select(i => kind(i % width, i / width)).ToArray(),
            Elevation = Enumerable.Range(0, width * height).Select(i => elevation(i % width, i / width)).ToArray(),
        };

        [Test]
        public void ShadeIsInsideWoodsOnly()
        {
            var map = Map(20, 20, (x, y) => x < 10 ? TerrainKind.Forest : TerrainKind.Grass, (_, _) => 20);
            Assert.That(Canopy.ShadeAt(map, 5, 10, 1.7f), Is.EqualTo(1));
            Assert.That(Canopy.ShadeAt(map, 15, 10, 1.7f), Is.Zero);
            Assert.That(Canopy.ShadeAt(map, 10, 10, 1.7f), Is.InRange(0.1f, 0.9f));
            Assert.That(Canopy.ShadeAt(map, 5, 10, 60), Is.Zero);
        }

        [Test]
        public void TheLandAroundCarriesOnFromTheMapsEdge()
        {
            var map = Map(24, 18, (_, _) => TerrainKind.Grass, (x, y) => 20 + 3 * x + 2 * y);
            var heights = new HeightField(map, 5);
            var around = new Surroundings(heights, 5);
            var p = around.Positions;
            Assert.That(p.All(float.IsFinite));
            float reach = 0;
            var onEdge = 0;
            for (var i = 0; i < p.Length; i += 3)
            {
                float outside = Math.Max(Math.Max(-p[i], p[i] - 240), Math.Max(-p[i + 2], p[i + 2] - 180));
                reach = Math.Max(reach, outside);
                var surface = heights.SurfaceAt(Math.Clamp(p[i] / 10, 0, 24), Math.Clamp(p[i + 2] / 10, 0, 18));
                if (outside < -0.01f) Assert.That(p[i + 1], Is.LessThan(surface), "under the map");
                else if (outside < 0.01f)
                {
                    onEdge++;
                    Assert.That(p[i + 1], Is.EqualTo(surface).Within(0.01f));
                }
            }
            Assert.That(onEdge, Is.EqualTo(2 * (24 + 18)));
            Assert.That(reach, Is.EqualTo(Surroundings.Reach).Within(1));
            Assert.That(new Surroundings(new HeightField(map, 5), 5).Positions, Is.EqualTo(p));
        }

        [Test]
        public void RockyEdgesStayRockyBeyondTheMap()
        {
            // Rock along the west half of the map, grass to the east.
            var map = Map(40, 30, (x, _) => x < 20 ? TerrainKind.Mountain : TerrainKind.Grass, (x, _) => 200 - 4 * x);
            var around = new Surroundings(new HeightField(map, 5), 5);
            var p = around.Positions;
            float westNear = 0, eastNear = 0, westFar = 0;
            for (var i = 0; i < around.Rock.Length; i++)
            {
                float x = p[i * 3], z = p[i * 3 + 2];
                var outside = Math.Max(Math.Max(-x, x - 400), Math.Max(-z, z - 300));
                Assert.That(around.Rock[i], Is.InRange(0f, 1f));
                if (x < -1 && outside is > 0 and < 30 && z is > 100 and < 200) westNear = Math.Max(westNear, around.Rock[i]);
                if (x > 401 && outside is > 0 and < 30 && z is > 100 and < 200) eastNear = Math.Max(eastNear, around.Rock[i]);
                if (outside > 3000) westFar = Math.Max(westFar, around.Rock[i]);
            }
            Assert.That(westNear, Is.GreaterThan(0.6f));
            Assert.That(eastNear, Is.LessThan(0.05f));
            Assert.That(westFar, Is.LessThan(0.05f));
        }

        [Test]
        public void TheLandAroundFacesUp()
        {
            var map = Map(24, 18, (_, _) => TerrainKind.Grass, (_, _) => 20);
            var around = new Surroundings(new HeightField(map, 5), 5);
            Vector3 P(int i) => new(around.Positions[i * 3], around.Positions[i * 3 + 1], around.Positions[i * 3 + 2]);
            for (var t = 0; t < around.Triangles.Length; t += 3)
            {
                Vector3 a = P(around.Triangles[t]), b = P(around.Triangles[t + 1]), c = P(around.Triangles[t + 2]);
                // Unity's front sides are clockwise, in a left-handed space: the same cross product points up.
                Assert.That(Vector3.Cross(b - a, c - a).Y, Is.GreaterThan(0), $"triangle {t / 3}");
            }
        }
    }
}
