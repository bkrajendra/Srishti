using System;
using System.Collections.Generic;
using System.Numerics;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.View
{
    /// <summary>What someone who arrives sees first.</summary>
    public enum Sight { Land, Life, Settlement, Water, Wood, Mountains }

    /// <summary>A place to arrive at, on foot.</summary>
    public readonly struct SpawnPoint
    {
        /// <summary>In metres: x east, z north.</summary>
        public readonly float X, Z;
        /// <summary>Degrees clockwise from north, and downwards.</summary>
        public readonly float Yaw, Pitch;
        public readonly float Score;
        /// <summary>What speaks most for the view.</summary>
        public readonly Sight Sight;

        public SpawnPoint(float x, float z, float yaw, float pitch, float score, Sight sight) =>
            (X, Z, Yaw, Pitch, Score, Sight) = (x, z, yaw, pitch, score, sight);
    }

    /// <summary>
    /// Finds beautiful places where someone can arrive in the world and look around: firm, fairly level
    /// ground in the open, with a wide view of life, water, woods or mountains, and the sun not in the
    /// eyes. It knows nothing of cameras, so that it can place visitors' characters as well.
    /// </summary>
    public sealed class SpawnPoints
    {
        /// <summary>Metres of free ground around the place: to trees and rocks, and to the middle of a building.</summary>
        public const float ClearOfPlants = 4, ClearOfBuildings = 9;
        /// <summary>Steepest ground, as rise over run.</summary>
        public const float Steepest = 0.35f;
        const float EyeHeight = 1.7f;
        const int Tries = 420, Looked = 14, Headings = 16;
        /// <summary>Tiles from the edge of the map, over which the view would be of scenery only.</summary>
        const float EdgeTiles = 9;
        /// <summary>Metres to life that can still be made out, and of land that a view is judged by.</summary>
        const float LifeWithin = 170, ViewMetres = 900;
        /// <summary>Half the width of what is looked at, in degrees.</summary>
        const float HalfView = 32;

        readonly TerrainGrid _grid;
        readonly HeightField _heights;
        readonly PlantScatter _plants;
        readonly StoneScatter _stones;
        readonly List<Position> _buildings = new(), _movers = new();
        readonly IReadOnlyList<SettlementSummary> _settlements;
        readonly Vector3 _sun;

        /// <param name="seed">The world's seed, by which its plants and stones stand.</param>
        /// <param name="buildings">Places in tiles of all buildings and fields.</param>
        /// <param name="movers">Places in tiles of people and animals.</param>
        /// <param name="sun">Unit vector from the ground to the sun or the moon, whichever is up.</param>
        public SpawnPoints(TerrainGrid grid, HeightField heights, ulong seed, IEnumerable<Position> buildings, IEnumerable<Position> movers,
            IReadOnlyList<SettlementSummary> settlements, Vector3 sun)
        {
            (_grid, _heights, _settlements, _sun) = (grid, heights, settlements, sun);
            _plants = new PlantScatter(grid, heights, seed);
            _stones = new StoneScatter(grid, heights, seed);
            _buildings.AddRange(buildings);
            _movers.AddRange(movers);
        }

        /// <summary>The best of many places drawn by chance; the same for the same world and chance. Null when there is no firm open ground.</summary>
        public SpawnPoint? Find(ulong chance)
        {
            var dice = new TileDice(chance, 7, 11);
            var places = new List<(float X, float Y, float Promise)>();
            for (var i = 0; i < Tries; i++)
            {
                var (x, y) = Draw(ref dice, i);
                if (IsFirm(x, y)) places.Add((x, y, Promise(x, y) + dice.Next() * 0.5f));
            }
            places.Sort((a, b) => b.Promise.CompareTo(a.Promise));

            SpawnPoint? best = null;
            var looked = 0;
            foreach (var (x, y, _) in places)
            {
                var around = PlantsAround(x, y);
                if (!IsOpen(x, y, around)) continue;
                var view = BestView(x, y, around);
                if (best == null || view.Score > best.Value.Score) best = view;
                if (++looked == Looked) break;
            }
            return best;
        }

        /// <summary>Most places are drawn near a village or a herd, the rest anywhere.</summary>
        (float X, float Y) Draw(ref TileDice dice, int i)
        {
            float a = dice.Next(), b = dice.Next(), pick = dice.Next();
            Position? near = null;
            float least = 3, most = 13;
            if (i % 3 == 0 && _settlements.Count > 0)
            {
                var s = _settlements[(int)(pick * _settlements.Count)];
                near = new Position { X = s.X, Y = s.Y };
                (least, most) = (s.Radius * 0.6f, s.Radius + 10);
            }
            else if (i % 3 == 1 && _movers.Count > 0) near = _movers[(int)(pick * _movers.Count)];
            if (!(near is Position p)) return (EdgeTiles + a * (_grid.Width - 2 * EdgeTiles), EdgeTiles + b * (_grid.Height - 2 * EdgeTiles));
            var way = a * 2 * MathF.PI;
            var far = least + b * (most - least);
            return (p.X + far * MathF.Cos(way), p.Y + far * MathF.Sin(way));
        }

        /// <summary>Dry, fairly level land inside the map and outside every building.</summary>
        public bool IsFirm(float x, float y)
        {
            var edge = Math.Min(EdgeTiles, Math.Min(_grid.Width, _grid.Height) / 4f);
            if (x < edge || y < edge || x > _grid.Width - edge || y > _grid.Height - edge) return false;
            if (_grid.TileAt((int)x, (int)y) is not (TerrainKind.Grass or TerrainKind.Forest or TerrainKind.Hill or TerrainKind.Clay)) return false;
            for (var dy = -1; dy <= 1; dy++)
                for (var dx = -1; dx <= 1; dx++)
                    if (IsWater(x + dx * 0.6f, y + dy * 0.6f)) return false;
            const float step = 0.3f;
            var east = _heights.At(x + step, y) - _heights.At(x - step, y);
            var north = _heights.At(x, y + step) - _heights.At(x, y - step);
            var run = TileSpace.ToMetres(2 * step);
            if (east * east + north * north > Steepest * Steepest * run * run) return false;
            foreach (var b in _buildings)
                if (Metres(b.X - x, b.Y - y) < ClearOfBuildings) return false;
            return true;
        }

        /// <summary>A quick guess, to look closely only at some.</summary>
        float Promise(float x, float y)
        {
            float score = 0;
            foreach (var s in _settlements)
            {
                var away = Metres(s.X - x, s.Y - y);
                if (away < TileSpace.ToMetres(s.Radius) + 120) score = Math.Max(score, 1);
            }
            var life = 0;
            foreach (var m in _movers)
                if (Metres(m.X - x, m.Y - y) < LifeWithin) life++;
            score += Math.Min(life, 6) / 6f;
            bool water = false, wood = false, height = false;
            for (var i = 0; i < 24; i++)
            {
                var way = i * MathF.PI / 4;
                var far = i < 8 ? 4 : i < 16 ? 9 : 22;
                var kind = _grid.TileAt((int)(x + far * MathF.Cos(way)), (int)(y + far * MathF.Sin(way)));
                water |= kind == TerrainKind.Water && i < 16;
                wood |= kind == TerrainKind.Forest && i < 16;
                height |= kind == TerrainKind.Mountain;
            }
            if (_grid.TileAt((int)x, (int)y) == TerrainKind.Forest) score -= 0.6f;
            return score + (water ? 0.8f : 0) + (wood ? 0.4f : 0) + (height ? 0.4f : 0);
        }

        /// <summary>Trees, bushes and large rocks within some 60 m: place in tiles, and how far they reach in metres.</summary>
        List<(float X, float Y, float Reach, bool IsTree)> PlantsAround(float x, float y)
        {
            const int tiles = 6;
            var plants = new List<Plant>();
            var stones = new List<Stone>();
            for (var ty = (int)y - tiles; ty <= (int)y + tiles; ty++)
                for (var tx = (int)x - tiles; tx <= (int)x + tiles; tx++)
                {
                    _plants.Fill(tx, ty, plants);
                    if (Math.Abs(tx - x) < 3 && Math.Abs(ty - y) < 3) _stones.Fill(tx, ty, stones);
                }
            var around = new List<(float, float, float, bool)>();
            foreach (var p in plants)
                if (!p.IsSmall) around.Add((p.X, p.Y, p.IsTree ? 3 * p.Size : 0, p.IsTree));
            foreach (var s in stones)
                if (!s.IsSmall) around.Add((s.X, s.Y, s.Radius, false));
            return around;
        }

        static bool IsOpen(float x, float y, List<(float X, float Y, float Reach, bool IsTree)> around)
        {
            foreach (var p in around)
                if (Metres(p.X - x, p.Y - y) < ClearOfPlants + p.Reach) return false;
            return true;
        }

        SpawnPoint BestView(float x, float y, List<(float X, float Y, float Reach, bool IsTree)> around)
        {
            var eye = _heights.SurfaceAt(x, y) + EyeHeight;
            // For each way to look: how far the land is seen, and what is in it.
            var sights = new (float Open, float Water, float Wood, float Mountains, float Horizon)[Headings];
            for (var h = 0; h < Headings; h++) sights[h] = Look(x, y, eye, h * 2 * MathF.PI / Headings, around);

            SpawnPoint? best = null;
            for (var h = 0; h < Headings; h++)
            {
                var yaw = h * 360f / Headings;
                float open = 0, water = 0, wood = 0, mountains = 0, horizon = 0;
                // The middle of the view counts double.
                for (var k = -1; k <= 1; k++)
                {
                    var s = sights[(h + k + Headings) % Headings];
                    var share = k == 0 ? 0.5f : 0.25f;
                    open += s.Open * share;
                    water += s.Water * share;
                    wood += s.Wood * share;
                    mountains += s.Mountains * share;
                    horizon += s.Horizon * share;
                }
                var (settlement, towards) = Settlement(x, y, eye, yaw);
                var life = Life(x, y, eye, yaw);
                var score = 1.6f * open + 0.9f * water + 0.5f * wood + 0.9f * mountains + 1.3f * settlement + 1.1f * life + 0.9f * Light(yaw);
                if (best != null && score <= best.Value.Score) continue;
                var sight = Sight.Land;
                var most = 0.25f;
                void Say(Sight what, float how)
                {
                    if (how > most) (sight, most) = (what, how);
                }
                Say(Sight.Settlement, 1.3f * settlement);
                Say(Sight.Life, 1.1f * life);
                Say(Sight.Water, 0.9f * water);
                Say(Sight.Mountains, 0.9f * mountains);
                Say(Sight.Wood, 0.5f * wood);
                // A little towards the village, and up or down with the land.
                if (settlement > 0.3f) yaw += Math.Clamp(towards, -12, 12);
                var pitch = Math.Clamp(3 - horizon * 0.35f, -7, 8);
                best = new SpawnPoint(TileSpace.ToMetres(x), TileSpace.ToMetres(y), (yaw + 360) % 360, pitch, score, sight);
            }
            return best.Value;
        }

        /// <summary>Goes outwards one way. Shares are from 0 to 1, the horizon in degrees.</summary>
        (float Open, float Water, float Wood, float Mountains, float Horizon) Look(float x, float y, float eye, float way, List<(float X, float Y, float Reach, bool IsTree)> around)
        {
            float east = MathF.Sin(way), north = MathF.Cos(way);
            // Trees close by hide everything behind them.
            float near = 1;
            foreach (var p in around)
            {
                float dx = TileSpace.ToMetres(p.X - x), dy = TileSpace.ToMetres(p.Y - y);
                var ahead = dx * east + dy * north;
                if (!p.IsTree || ahead <= 0 || ahead > 40) continue;
                if (Math.Abs(dx * north - dy * east) < p.Reach + ahead * 0.2f) near = Math.Min(near, 0.25f + 0.5f * ahead / 40);
            }
            float highest = -1, seen = 0, water = 0, wood = 0, mountains = 0, steps = 0;
            for (float far = 12; far < ViewMetres; far *= 1.16f)
            {
                steps++;
                float tx = x + TileSpace.ToTiles(far) * east, ty = y + TileSpace.ToTiles(far) * north;
                var kind = _grid.TileAt((int)MathF.Floor(tx), (int)MathF.Floor(ty));
                if (kind == TerrainKind.Unknown) continue;
                var isWood = kind == TerrainKind.Forest;
                var slope = (_heights.SurfaceAt(tx, ty) + (isWood ? 10 : 0) - eye) / far;
                if (slope < highest) continue;
                highest = slope;
                seen++;
                if (kind == TerrainKind.Water && far < 450) water += 0.3f;
                if (isWood && far > 35) wood += 0.4f;
                if (kind == TerrainKind.Mountain && far > 120 && slope > 0.03f) mountains += 0.3f;
            }
            var rise = MathF.Atan(highest) * 180 / MathF.PI;
            // A bank or a wood right ahead shuts the view.
            var open = (0.35f + 0.65f * seen / steps) * (1 - HeightField.Smooth((rise - 12) / 16));
            return (open * near, Math.Min(water, 1) * near, Math.Min(wood, 1) * near, Math.Min(mountains, 1) * near, Math.Max(rise, 0));
        }

        /// <summary>How well a village is seen that way, from 0 to 1, and how many degrees beside the middle it stands.</summary>
        (float Seen, float Beside) Settlement(float x, float y, float eye, float yaw)
        {
            float count = 0, beside = 0;
            foreach (var b in _buildings)
            {
                var away = Metres(b.X - x, b.Y - y);
                if (away > 220) continue;
                var off = Off(b.X - x, b.Y - y, yaw);
                if (Math.Abs(off) > HalfView || !Sees(x, y, eye, b.X, b.Y, 2.5f)) continue;
                var weight = 1 - 0.6f * away / 220;
                count += weight;
                beside += weight * off;
            }
            return count > 0 ? (Math.Min(count / 4, 1), beside / count) : (0, 0);
        }

        float Life(float x, float y, float eye, float yaw)
        {
            float count = 0;
            foreach (var m in _movers)
            {
                var away = Metres(m.X - x, m.Y - y);
                // Someone right before the eyes hides the rest.
                if (away < 5 || away > LifeWithin || Math.Abs(Off(m.X - x, m.Y - y, yaw)) > HalfView) continue;
                if (Sees(x, y, eye, m.X, m.Y, 1)) count += 1 - 0.7f * away / LifeWithin;
            }
            return Math.Min(count / 3, 1);
        }

        /// <summary>The light is loveliest from the side or behind; a low sun straight ahead blinds.</summary>
        float Light(float yaw)
        {
            var flat = MathF.Sqrt(_sun.X * _sun.X + _sun.Z * _sun.Z);
            if (flat < 0.05f) return 1;
            var way = yaw * MathF.PI / 180;
            var ahead = (_sun.X * MathF.Sin(way) + _sun.Z * MathF.Cos(way)) / flat;
            return 1 - HeightField.Smooth((ahead - 0.1f) / 0.8f) * Math.Clamp(1.2f - _sun.Y, 0, 1);
        }

        bool Sees(float x, float y, float eye, float toX, float toY, float height)
        {
            var to = _heights.SurfaceAt(toX, toY) + height;
            for (var i = 1; i < 8; i++)
            {
                var t = i / 8f;
                if (_heights.SurfaceAt(x + (toX - x) * t, y + (toY - y) * t) > eye + (to - eye) * t) return false;
            }
            return true;
        }

        bool IsWater(float x, float y) => _grid.TileAt((int)MathF.Floor(x), (int)MathF.Floor(y)) == TerrainKind.Water || _heights.SurfaceAt(x, y) > _heights.At(x, y);

        /// <summary>Degrees to the right of where one looks.</summary>
        static float Off(float dx, float dy, float yaw)
        {
            var off = MathF.Atan2(dx, dy) * 180 / MathF.PI - yaw;
            return off - 360 * MathF.Round(off / 360);
        }

        static float Metres(float dx, float dy) => TileSpace.ToMetres(MathF.Sqrt(dx * dx + dy * dy));
    }
}
