// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Numerics;

namespace Srishti.Core.Hud
{
    /// <summary>The web observer's own line icons (apps/web/src/ui/shell/Icon.tsx), on a grid of 24 units with y down.</summary>
    public static class IconPaths
    {
        public const float Grid = 24;
        public const float Stroke = 1.8f;

        /// <summary>One stroke of the pen: a start, then curves; a straight line is a curve too.</summary>
        public sealed class Line
        {
            public Vector2 Start;
            public readonly List<(Vector2 A, Vector2 B, Vector2 End)> Curves = new();
            public bool IsClosed;
        }

        static readonly Dictionary<string, string> Paths = new()
        {
            ["home"] = "M3 10.5 12 3l9 7.5M5 9v11h5v-6h4v6h5V9",
            ["people"] = "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 10v-1a6 6 0 0 1 12 0v1M16 3.1a4 4 0 0 1 0 7.8M22 21v-1a6 6 0 0 0-4-5.6",
            ["settlement"] = "M3 21h18M5 21V10l5-4 5 4v11M15 21v-7l3-2 3 2v7M9 21v-4h2v4",
            ["paw"] = "M12 13c-3 0-6 3.2-6 5.5S8 21 12 21s6-.2 6-2.5S15 13 12 13ZM5.5 11a2 2.5 0 1 0 0-.1M18.5 11a2 2.5 0 1 0 0-.1M9 7a2 2.5 0 1 0 0-.1M15 7a2 2.5 0 1 0 0-.1",
            ["leaf"] = "M5 19C5 10 11 4 20 4c0 9-6 15-15 15Zm0 0 8-8",
            ["book"] = "M4 5.5C4 4.7 4.7 4 5.5 4H11v16H5.5A1.5 1.5 0 0 1 4 18.5v-13ZM20 5.5c0-.8-.7-1.5-1.5-1.5H13v16h5.5c.8 0 1.5-.7 1.5-1.5v-13Z",
            ["chart"] = "M4 20V10M10 20V4M16 20v-7M22 20H2",
            ["sliders"] = "M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4",
            ["brain"] = "M9 3a3 3 0 0 0-3 3 3 3 0 0 0-2 5 3 3 0 0 0 1 5 3 3 0 0 0 4 4 3 3 0 0 0 3-1V4a3 3 0 0 0-3-1Zm6 0a3 3 0 0 1 3 3 3 3 0 0 1 2 5 3 3 0 0 1-1 5 3 3 0 0 1-4 4 3 3 0 0 1-3-1",
            ["db"] = "M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Zm0 0v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3",
            ["more"] = "M5 12h.01M12 12h.01M19 12h.01",
            ["close"] = "M6 6l12 12M18 6 6 18",
            ["play"] = "M7 4.5v15l12-7.5-12-7.5Z",
            ["pause"] = "M8 5v14M16 5v14",
            ["step"] = "M5 5v14l9-7-9-7Zm13 0v14",
            ["save"] = "M5 3h11l3 3v15H5V3Zm3 0v5h7V3M8 21v-7h8v7",
            ["sound"] = "M4 9v6h4l5 4V5L8 9H4Zm12.5-.5a5 5 0 0 1 0 7M19 6a9 9 0 0 1 0 12",
            ["mute"] = "M4 9v6h4l5 4V5L8 9H4Zm13 1 4 4m0-4-4 4",
            ["pointer"] = "M5 3l6 17 2.5-7.5L21 10 5 3Z",
            ["follow"] = "M12 21s-7-6.2-7-11a7 7 0 1 1 14 0c0 4.8-7 11-7 11Zm0-8.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z",
            ["focus"] = "M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
            ["reset"] = "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5",
            ["plus"] = "M12 5v14M5 12h14",
            ["minus"] = "M5 12h14",
            ["target"] = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-5a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm0-3h.01",
            ["eye"] = "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Zm10 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
            ["eyeOff"] = "M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3 3.9M6.6 6.6C3.7 8.4 2 12 2 12s3.5 7 10 7c1.9 0 3.5-.6 4.9-1.4M9.9 9.9a3 3 0 0 0 4.2 4.2",
            ["chevron"] = "M9 6l6 6-6 6",
            ["sun"] = "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10ZM12 1v2M12 21v2M4.2 4.2l1.4 1.4M18.4 18.4l1.4 1.4M1 12h2M21 12h2M4.2 19.8l1.4-1.4M18.4 5.6l1.4-1.4",
            ["moon"] = "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z",
            ["sprout"] = "M12 21v-9M12 12C12 7 8 4 3 4c0 5 4 8 9 8Zm0 0c0-4 3-7 8-7 0 4-3 7-8 7Z",
            ["wheat"] = "M12 22V8M12 12c-2-2-5-2-5-2s0 3 2 5M12 12c2-2 5-2 5-2s0 3-2 5M12 8c-2-2-5-2-5-2s0 3 2 5M12 8c2-2 5-2 5-2s0 3-2 5M12 4l-1.5 2M12 4l1.5 2",
            ["scroll"] = "M8 21h11a2 2 0 0 0 2-2v-1H10v1a2 2 0 0 1-4 0V5a2 2 0 0 0-2-2h13a2 2 0 0 1 2 2v13M4 3a2 2 0 0 0-2 2v2h4",
            // Drawn for the Unity client, in the same style.
            ["drone"] = "M9 10h6v4H9ZM9 10 6 7M15 10l3-3M9 14l-3 3M15 14l3 3M5 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM19 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM5 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM19 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z",
            ["exit"] = "M13 4H6v16h7M10 12h11M17 8l4 4-4 4",
            ["help"] = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18ZM9.1 9a3 3 0 0 1 5.8 1c0 2-2.9 2.5-2.9 4M12 17.5h.01",
            ["star"] = "M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.3-4.1 5.9-.9Z",
            ["candle"] = "M12 3c1.6 1.9 2.2 3 2.2 4a2.2 2.2 0 0 1-4.4 0c0-1 .6-2.1 2.2-4ZM8.5 11h7v10h-7ZM6 21h12",
            ["sparkle"] = "M12 3c.6 4.2 1.8 5.4 6 6-4.2.6-5.4 1.8-6 6-.6-4.2-1.8-5.4-6-6 4.2-.6 5.4-1.8 6-6ZM18.5 15.5c.3 1.6.9 2.2 2.5 2.5-1.6.3-2.2.9-2.5 2.5-.3-1.6-.9-2.2-2.5-2.5 1.6-.3 2.2-.9 2.5-2.5Z",
        };

        static readonly Dictionary<string, List<Line>> Parsed = new();

        public static IEnumerable<string> Names => Paths.Keys;

        public static List<Line> Of(string name)
        {
            if (Parsed.TryGetValue(name, out var lines)) return lines;
            return Parsed[name] = Parse(Paths[name]);
        }

        /// <summary>Reads the SVG path commands the icons use: M L H V C S A Z, absolute and relative.</summary>
        public static List<Line> Parse(string path)
        {
            var lines = new List<Line>();
            Line line = null;
            Vector2 at = default, lastB = default;
            var i = 0;
            var command = ' ';

            void Skip()
            {
                while (i < path.Length && (path[i] == ' ' || path[i] == ',')) i++;
            }

            float Number()
            {
                Skip();
                var from = i;
                if (i < path.Length && path[i] == '-') i++;
                var hasPoint = false;
                while (i < path.Length && (char.IsDigit(path[i]) || path[i] == '.' && !hasPoint)) hasPoint |= path[i++] == '.';
                return float.Parse(path.Substring(from, i - from), NumberStyles.Float, CultureInfo.InvariantCulture);
            }

            // The flags of an arc may be written with nothing between them.
            bool Flag()
            {
                Skip();
                return path[i++] == '1';
            }

            Vector2 Point(bool relative)
            {
                var p = new Vector2(Number(), Number());
                return relative ? at + p : p;
            }

            void Curve(Vector2 a, Vector2 b, Vector2 end)
            {
                if (line == null) lines.Add(line = new Line { Start = at });
                line.Curves.Add((a, b, end));
                (at, lastB) = (end, b);
            }

            void Straight(Vector2 to) => Curve(at + (to - at) / 3, at + (to - at) * 2 / 3, to);

            // The SVG specification's change from end points to a centre (appendix B.2.4), then a curve per quarter turn.
            void Arc(float rx, float ry, float tilt, bool large, bool sweep, Vector2 to)
            {
                var from = at;
                if (from == to) return;
                var turn = Matrix3x2.CreateRotation(tilt * (float)Math.PI / 180);
                Matrix3x2.Invert(turn, out var back);
                var half = Vector2.Transform((from - to) / 2, back);
                var tooSmall = half.X * half.X / (rx * rx) + half.Y * half.Y / (ry * ry);
                if (tooSmall > 1) (rx, ry) = (rx * (float)Math.Sqrt(tooSmall), ry * (float)Math.Sqrt(tooSmall));
                var spread = rx * rx * half.Y * half.Y + ry * ry * half.X * half.X;
                var reach = (float)Math.Sqrt(Math.Max(0, rx * rx * ry * ry / spread - 1)) * (large == sweep ? -1 : 1);
                var offCentre = new Vector2(reach * rx * half.Y / ry, -reach * ry * half.X / rx);
                var centre = Vector2.Transform(offCentre, turn) + (from + to) / 2;
                var start = Math.Atan2((half.Y - offCentre.Y) / ry, (half.X - offCentre.X) / rx);
                var angle = Math.Atan2((-half.Y - offCentre.Y) / ry, (-half.X - offCentre.X) / rx) - start;
                if (sweep && angle < 0) angle += 2 * Math.PI;
                if (!sweep && angle > 0) angle -= 2 * Math.PI;
                var pieces = Math.Max(1, (int)Math.Ceiling(Math.Abs(angle) / (Math.PI / 2) - 0.001));
                var step = angle / pieces;
                var handle = (float)(4.0 / 3 * Math.Tan(step / 4));
                Vector2 On(Vector2 unit) => Vector2.Transform(new Vector2(unit.X * rx, unit.Y * ry), turn) + centre;
                for (var n = 0; n < pieces; n++)
                {
                    double p = start + n * step, q = p + step;
                    Vector2 u = new((float)Math.Cos(p), (float)Math.Sin(p)), v = new((float)Math.Cos(q), (float)Math.Sin(q));
                    Curve(On(u + handle * new Vector2(-u.Y, u.X)), On(v - handle * new Vector2(-v.Y, v.X)), n == pieces - 1 ? to : On(v));
                }
            }

            while (true)
            {
                Skip();
                if (i >= path.Length) return lines;
                if (char.IsLetter(path[i])) command = path[i++];
                var relative = char.IsLower(command);
                switch (char.ToUpperInvariant(command))
                {
                    case 'M':
                        at = Point(relative);
                        lines.Add(line = new Line { Start = at });
                        // Further points are lines.
                        command = relative ? 'l' : 'L';
                        break;
                    case 'L':
                        Straight(Point(relative));
                        break;
                    case 'H':
                        Straight(new Vector2(Number() + (relative ? at.X : 0), at.Y));
                        break;
                    case 'V':
                        Straight(new Vector2(at.X, Number() + (relative ? at.Y : 0)));
                        break;
                    case 'C':
                        Vector2 a = Point(relative), b = Point(relative);
                        Curve(a, b, Point(relative));
                        break;
                    case 'S':
                        var mirrored = 2 * at - lastB;
                        var second = Point(relative);
                        Curve(mirrored, second, Point(relative));
                        break;
                    case 'A':
                        float rx = Number(), ry = Number(), tilt = Number();
                        bool large = Flag(), sweep = Flag();
                        Arc(rx, ry, tilt, large, sweep, Point(relative));
                        break;
                    case 'Z':
                        if (line == null) throw new FormatException($"Nothing to close in \"{path}\"");
                        line.IsClosed = true;
                        at = line.Start;
                        line = null;
                        // A number after this would be read for ever.
                        command = ' ';
                        break;
                    default:
                        throw new FormatException($"Unknown path command '{command}' in \"{path}\"");
                }
            }
        }
    }
}
