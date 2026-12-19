using System;
using System.Collections.Generic;
using System.Numerics;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;

namespace Srishti.Core.View
{
    /// <summary>
    /// The land that belongs to a settlement, as a line on a map: around its buildings and fields, up to
    /// halfway to its neighbours, and not over lakes or mountains. The same settlement always gets the
    /// same line.
    /// </summary>
    public static class Territory
    {
        /// <summary>Tiles of land around the outermost buildings.</summary>
        const float Margin = 3;
        /// <summary>Tiles of land around each building, and around the middle as a share of the radius.</summary>
        const float AroundBuilding = 4.5f, CoreShare = 0.55f;
        /// <summary>Tiles to either side of the way from a building to the next one towards the middle.</summary>
        const float AroundWay = 3;
        /// <summary>How far the line wanders, in tiles, and over how many tiles it does.</summary>
        const float Wander = 2.2f, WanderOver = 7;
        /// <summary>The middle always belongs to it, this many tiles around.</summary>
        const float Heart = 2;
        const int Smoothings = 2, Roundings = 2;

        /// <summary>The line, in tiles, counter-clockwise on the map; the last point joins the first. Empty when there is no such place.</summary>
        /// <param name="buildings">Places of all buildings and fields of the world, in tiles.</param>
        public static List<Position> Outline(TerrainGrid grid, SettlementSummary of, IReadOnlyList<SettlementSummary> all, IEnumerable<Position> buildings)
        {
            var reach = of.Radius + Margin;
            // One tile of nothing all around, so that every line closes.
            var half = (int)Math.Ceiling(reach + AroundBuilding + Wander) + 2;
            int left = (int)of.X - half, bottom = (int)of.Y - half, size = 2 * half + 1;
            var field = new float[size * size];

            var own = new List<Position>();
            foreach (var b in buildings)
                if (Away(b.X - of.X, b.Y - of.Y) <= reach && Nearest(all, b.X, b.Y)?.Id == of.Id) own.Add(b);

            // Outlying buildings hang on the nearest one that is closer to the middle, so none is cut off.
            var ways = new List<(Position From, Position To)>();
            foreach (var b in own)
            {
                var to = new Position { X = of.X, Y = of.Y };
                var nearest = Away(b.X - of.X, b.Y - of.Y);
                var fromMiddle = nearest;
                foreach (var c in own)
                    if (Away(c.X - of.X, c.Y - of.Y) < fromMiddle && Away(b.X - c.X, b.Y - c.Y) < nearest) (to, nearest) = (c, Away(b.X - c.X, b.Y - c.Y));
                ways.Add((b, to));
            }

            var noise = new SeededNoise((ulong)of.Id * 0x9E3779B97F4A7C15ul, 31);
            for (var j = 0; j < size; j++)
            for (var i = 0; i < size; i++)
            {
                float x = left + i + 0.5f, y = bottom + j + 0.5f;
                var middle = Away(x - of.X, y - of.Y);
                // Above 0 is inside, by about as many tiles as it says.
                var f = Math.Max(Margin, of.Radius * CoreShare) - middle;
                foreach (var (from, to) in ways) f = Math.Max(f, Math.Max(AroundBuilding - Away(x - from.X, y - from.Y), AroundWay - AwayFromWay(x, y, from, to)));
                f += noise.Fractal(x / WanderOver, y / WanderOver, 2) * Wander;
                foreach (var other in all)
                    if (other.Id != of.Id) f = Math.Min(f, Nearer(of, other, x, y));
                if (IsWild(grid, left + i, bottom + j)) f = Math.Min(f, -1.5f);
                if (middle < Heart) f = Math.Max(f, Heart);
                field[j * size + i] = Math.Clamp(f, -3, 3);
            }
            for (var n = 0; n < Smoothings; n++) Smooth(field, size);
            for (var i = 0; i < size; i++) field[i] = field[^(i + 1)] = field[i * size] = field[i * size + size - 1] = -1;

            var line = Around(field, size, half, half);
            for (var n = 0; n < Roundings; n++) line = Round(line);
            for (var i = 0; i < line.Count; i++) line[i] = new Position { X = Math.Clamp(line[i].X + left + 0.5f, 0, grid.Width), Y = Math.Clamp(line[i].Y + bottom + 0.5f, 0, grid.Height) };
            return line;
        }

        /// <summary>Whether a place is inside a closed line.</summary>
        public static bool Contains(IReadOnlyList<Position> line, float x, float y)
        {
            var inside = false;
            for (int i = 0, j = line.Count - 1; i < line.Count; j = i++)
                if (line[i].Y > y != line[j].Y > y && x < (line[j].X - line[i].X) * (y - line[i].Y) / (line[j].Y - line[i].Y) + line[i].X) inside = !inside;
            return inside;
        }

        /// <summary>
        /// How far one can go inwards from a point of a closed line, up to <paramref name="most"/>, before
        /// another part of the line is nearer than where one came from.
        /// </summary>
        public static float Room(IReadOnlyList<Vector2> line, int from, Vector2 inwards, float most, float step)
        {
            var room = most;
            foreach (var other in line)
            {
                // The circle that touches the line here and goes through the other point: its middle is as far as one may go.
                var to = other - line[from];
                var ahead = Vector2.Dot(to, inwards);
                // Those beside it only seem to be ahead, as the line is made of short pieces.
                if (ahead <= step * 0.3f || to.LengthSquared() < 4 * step * step) continue;
                room = Math.Min(room, to.LengthSquared() / (2 * ahead));
            }
            return room;
        }

        static float Away(float dx, float dy) => MathF.Sqrt(dx * dx + dy * dy);

        static float AwayFromWay(float x, float y, Position from, Position to)
        {
            float dx = to.X - from.X, dy = to.Y - from.Y, length = dx * dx + dy * dy;
            var along = length > 0 ? Math.Clamp(((x - from.X) * dx + (y - from.Y) * dy) / length, 0, 1) : 0;
            return Away(x - from.X - along * dx, y - from.Y - along * dy);
        }

        static float Weight(SettlementSummary s) => s.Radius + Margin;

        /// <summary>How many tiles a place is on this one's side of the border with another. Larger places reach further.</summary>
        static float Nearer(SettlementSummary one, SettlementSummary other, float x, float y)
        {
            float a = Weight(one), b = Weight(other);
            return (Away(x - other.X, y - other.Y) * a - Away(x - one.X, y - one.Y) * b) / (a + b);
        }

        static SettlementSummary Nearest(IReadOnlyList<SettlementSummary> all, float x, float y)
        {
            SettlementSummary nearest = null;
            foreach (var s in all)
                if (nearest == null || Nearer(s, nearest, x, y) > 0) nearest = s;
            return nearest;
        }

        /// <summary>Open water, mountains and beyond the map. A stream or a single crag does not part a village.</summary>
        static bool IsWild(TerrainGrid grid, int x, int y)
        {
            if (grid.TileAt(x, y) == TerrainKind.Unknown) return true;
            if (!Is(x, y)) return false;
            var count = 0;
            for (var dy = -1; dy <= 1; dy++)
                for (var dx = -1; dx <= 1; dx++)
                    if (Is(x + dx, y + dy)) count++;
            return count >= 6;

            bool Is(int tx, int ty) => grid.TileAt(tx, ty) is TerrainKind.Water or TerrainKind.Mountain;
        }

        static void Smooth(float[] field, int size)
        {
            var before = (float[])field.Clone();
            for (var j = 1; j < size - 1; j++)
            for (var i = 1; i < size - 1; i++)
            {
                var k = j * size + i;
                field[k] = (4 * before[k] + 2 * (before[k - 1] + before[k + 1] + before[k - size] + before[k + size])
                            + before[k - size - 1] + before[k - size + 1] + before[k + size - 1] + before[k + size + 1]) / 16;
            }
        }

        /// <summary>
        /// The line where the field is 0 around the part that holds a given place, by marching squares with
        /// the inside on the left. Whatever is cut off from that place, and holes, are left out.
        /// </summary>
        static List<Position> Around(float[] field, int size, int x, int y)
        {
            var inside = new bool[field.Length];
            var line = new List<Position>();
            if (field[y * size + x] <= 0) return line;
            var open = new Stack<int>();
            open.Push(y * size + x);
            inside[y * size + x] = true;
            while (open.TryPop(out var k))
                foreach (var next in new[] { k - 1, k + 1, k - size, k + size })
                    if (!inside[next] && field[next] > 0)
                    {
                        inside[next] = true;
                        open.Push(next);
                    }

            // From the last tile to the east in its row the line is followed along the tiles' edges: each step
            // keeps an inside tile at the left and one that is outside at the right.
            var start = y * size + x;
            while (inside[start + 1]) start++;
            // It may be the rim of a hole; the outermost one in the row is not.
            for (var k = y * size + size - 1; k > start; k--)
                if (inside[k])
                {
                    start = k;
                    break;
                }
            int at = start, side = 0;
            var towards = new[] { 1, size, -1, -size };
            do
            {
                int outer = at + towards[side];
                // Cut off by the fill, or truly lower: where the field passes 0 between the two.
                var t = field[outer] > 0 ? 0.5f : field[at] / (field[at] - field[outer]);
                line.Add(new Position { X = at % size + (side == 0 ? t : side == 2 ? -t : 0), Y = at / size + (side == 1 ? t : side == 3 ? -t : 0) });
                var ahead = towards[(side + 1) % 4];
                if (inside[outer + ahead] && inside[at + ahead])
                {
                    at = outer + ahead;
                    side = (side + 3) % 4;
                }
                else if (inside[at + ahead]) at += ahead;
                else side = (side + 1) % 4;
            } while (at != start || side != 0);
            return line;
        }

        /// <summary>Cuts every corner.</summary>
        static List<Position> Round(List<Position> line)
        {
            var rounder = new List<Position>(line.Count * 2);
            for (var i = 0; i < line.Count; i++)
            {
                Position a = line[i], b = line[(i + 1) % line.Count];
                rounder.Add(new Position { X = a.X * 0.75f + b.X * 0.25f, Y = a.Y * 0.75f + b.Y * 0.25f });
                rounder.Add(new Position { X = a.X * 0.25f + b.X * 0.75f, Y = a.Y * 0.25f + b.Y * 0.75f });
            }
            return rounder;
        }
    }
}
