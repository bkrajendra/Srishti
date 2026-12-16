using System;
using System.Collections.Generic;
using System.Numerics;

namespace Srishti.Core.Props
{
    /// <summary>What a face is made of; the shader in Prop.hlsl draws each in its own way, in this order.</summary>
    public enum Surface { Wood, Thatch, Brick, Earth, Stone, Leaf, Fruit, Dark }

    /// <summary>
    /// A simple model drawn by code: x is east, y up, z north, in metres, with a colour and a surface for
    /// each face. Faces wind as Unity wants them.
    /// </summary>
    public sealed class Sketch
    {
        public readonly List<Vector3> Points = new();
        public readonly List<Vector3> Normals = new();
        /// <summary>Metres across and along each face, for grain and bricks.</summary>
        public readonly List<Vector2> Across = new();
        /// <summary>Linear colour, and the surface as eighths in W.</summary>
        public readonly List<Vector4> Colours = new();
        public readonly List<int> Triangles = new();

        Vector4 _paint;

        /// <summary>Colour and surface of everything added from now on.</summary>
        public Sketch Use(Surface surface, float red, float green, float blue)
        {
            _paint = new Vector4(red, green, blue, (int)surface / 8f);
            return this;
        }

        /// <summary>A flat face with its corners in order around it, seen from the side away from <paramref name="inside"/>.</summary>
        public Sketch Face(Vector3 inside, Vector3 a, Vector3 b, Vector3 c, Vector3 d)
        {
            var normal = Vector3.Cross(c - a, d - b);
            if (normal.LengthSquared() < 1e-12f) return this;
            if (Vector3.Dot(normal, (a + b + c + d) / 4 - inside) < 0)
            {
                (a, b, c, d) = (d, c, b, a);
                normal = -normal;
            }
            normal = Vector3.Normalize(normal);
            // Along is up the face, or north on a level one.
            var along = Math.Abs(normal.Y) > 0.95f ? Vector3.UnitZ : Vector3.Normalize(Vector3.UnitY - normal * normal.Y);
            var side = Vector3.Cross(along, normal);
            var first = Points.Count;
            foreach (var p in new[] { a, b, c, d })
            {
                Points.Add(p);
                Normals.Add(normal);
                Across.Add(new Vector2(Vector3.Dot(p, side), Vector3.Dot(p, along)));
                Colours.Add(_paint);
            }
            // One of the two halves is empty when two corners are the same.
            Half(0, 1, 2);
            Half(0, 2, 3);
            return this;

            void Half(int i, int j, int k)
            {
                Vector3 p = Points[first + i], q = Points[first + j], r = Points[first + k];
                if (Vector3.Cross(q - p, r - p).LengthSquared() < 1e-12f) return;
                Triangles.Add(first + i);
                Triangles.Add(first + j);
                Triangles.Add(first + k);
            }
        }

        /// <summary>A block between two opposite corners, turned about the upright through its middle.</summary>
        public Sketch Box(Vector3 least, Vector3 most, float turn = 0)
        {
            var middle = (least + most) / 2;
            var turned = Quaternion.CreateFromAxisAngle(Vector3.UnitY, turn);
            Vector3 At(bool east, bool up, bool north) =>
                middle + Vector3.Transform(new Vector3(east ? most.X : least.X, up ? most.Y : least.Y, north ? most.Z : least.Z) - middle, turned);
            return Solid(
                At(false, false, false), At(true, false, false), At(true, false, true), At(false, false, true),
                At(false, true, false), At(true, true, false), At(true, true, true), At(false, true, true));
        }

        /// <summary>A body with a four-cornered bottom and top, each going around the same way.</summary>
        public Sketch Solid(Vector3 a, Vector3 b, Vector3 c, Vector3 d, Vector3 a2, Vector3 b2, Vector3 c2, Vector3 d2)
        {
            var inside = (a + b + c + d + a2 + b2 + c2 + d2) / 8;
            return Face(inside, a, b, c, d).Face(inside, a2, b2, c2, d2)
                .Face(inside, a, b, b2, a2).Face(inside, b, c, c2, b2).Face(inside, c, d, d2, c2).Face(inside, d, a, a2, d2);
        }

        /// <summary>A sheet with this thickness below it, such as one side of a roof.</summary>
        public Sketch Sheet(float thick, Vector3 a, Vector3 b, Vector3 c, Vector3 d)
        {
            var down = Vector3.Normalize(Vector3.Cross(c - a, d - b)) * thick;
            if (down.Y > 0) down = -down;
            return Solid(a + down, b + down, c + down, d + down, a, b, c, d);
        }

        /// <summary>A pole, rounder with more sides; a thickness near 0 at its end makes a point.</summary>
        public Sketch Pole(Vector3 from, Vector3 to, float thick, float thickEnd, int sides = 6)
        {
            var along = Vector3.Normalize(to - from);
            var x = Vector3.Normalize(Vector3.Cross(along, Math.Abs(along.Y) < 0.9f ? Vector3.UnitY : Vector3.UnitX));
            var z = Vector3.Cross(x, along);
            var middle = (from + to) / 2;
            Vector3 Way(int i) => x * MathF.Cos(i * 2 * MathF.PI / sides) + z * MathF.Sin(i * 2 * MathF.PI / sides);
            for (var i = 0; i < sides; i++)
            {
                Vector3 w = Way(i), v = Way(i + 1);
                var first = Points.Count;
                Face(middle, from + w * thick, from + v * thick, to + v * thickEnd, to + w * thickEnd);
                // Light runs smoothly around it, and the grain along it.
                for (var k = first; k < Points.Count; k++)
                {
                    var p = Points[k] - from;
                    var nearer = Vector3.Dot(p, w) >= Vector3.Dot(p, v);
                    Normals[k] = nearer ? w : v;
                    Across[k] = new Vector2((nearer ? i : i + 1) * 2 * MathF.PI / sides * thick, Vector3.Dot(p, along));
                }
                Face(middle, to, to + w * thickEnd, to + v * thickEnd, to);
                Face(middle, from, from + w * thick, from + v * thick, from);
            }
            return this;
        }

        /// <summary>A ball around its middle, or only its upper half.</summary>
        public Sketch Ball(Vector3 middle, Vector3 radius, int around, int rings, bool half)
        {
            Vector3 Way(int ring, int i)
            {
                var up = half ? ring * MathF.PI / 2 / rings : -MathF.PI / 2 + ring * MathF.PI / rings;
                var turn = i * 2 * MathF.PI / around;
                return new Vector3(MathF.Cos(up) * MathF.Cos(turn), MathF.Sin(up), MathF.Cos(up) * MathF.Sin(turn));
            }
            for (var r = 0; r < rings; r++)
                for (var i = 0; i < around; i++)
                {
                    var first = Points.Count;
                    Face(middle, middle + Way(r, i) * radius, middle + Way(r, i + 1) * radius, middle + Way(r + 1, i + 1) * radius, middle + Way(r + 1, i) * radius);
                    for (var k = first; k < Points.Count; k++) Normals[k] = Vector3.Normalize((Points[k] - middle) / (radius * radius));
                }
            return this;
        }

        /// <summary>A bent blade, seen from both sides.</summary>
        public Sketch Blade(Vector3 root, Vector3 tip, Vector3 half)
        {
            var middle = (root + tip) / 2 + Vector3.UnitY * (0.06f * Vector3.Distance(root, tip));
            var off = Vector3.Cross(tip - root, half);
            foreach (var side in new[] { off, -off })
            {
                Face((root + middle) / 2 - side, root - half, root + half, middle + half * 0.8f, middle - half * 0.8f);
                Face((tip + middle) / 2 - side, middle - half * 0.8f, middle + half * 0.8f, tip, tip);
            }
            return this;
        }
    }
}
