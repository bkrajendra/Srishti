using System.Collections.Generic;
using Srishti.Core.Hud;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The Srishti mark (<see cref="Logo"/>), as far grown as loading has come. Drawn with lines and fills, so it is sharp at any size.</summary>
    [UxmlElement]
    public sealed partial class LogoView : VisualElement
    {
        const int GlowSides = 48;

        static readonly Color Dark = new Color32(0x14, 0x17, 0x12, 0xff), Yellow = new Color32(0xf7, 0xcf, 0x4a, 0xff);

        readonly List<IconPaths.Line> _drop = IconPaths.Parse(Logo.DropPath);
        float _progress, _glow, _sway;

        public LogoView()
        {
            pickingMode = PickingMode.Ignore;
            generateVisualContent += Draw;
        }

        /// <param name="progress">From 0, the bare drop, to 1, all leaves.</param>
        /// <param name="glow">From 0 to 1.</param>
        /// <param name="sway">Degrees by which the leaves lean.</param>
        public void Show(float progress, float glow, float sway)
        {
            if (_progress == progress && _glow == glow && _sway == sway) return;
            (_progress, _glow, _sway) = (progress, glow, sway);
            MarkDirtyRepaint();
        }

        void Draw(MeshGenerationContext context)
        {
            var middle = contentRect.center;
            var radius = Mathf.Min(contentRect.width, contentRect.height) / 2;
            if (!(radius > 0)) return;
            if (_glow > 0) Glow(context, middle, radius * 1.7f, _glow);
            var pen = context.painter2D;
            for (var i = 0; i < Logo.Leaves; i++)
            {
                var growth = Logo.Growth(i, _progress);
                if (growth > 0) Leaf(pen, middle, radius, Logo.All[i], growth, i);
            }
            Drop(pen, middle, radius * Logo.DropScale * (0.62f + 0.38f * Logo.EaseOut(_progress)));
        }

        void Leaf(Painter2D pen, Vector2 middle, float radius, Logo.Leaf leaf, float growth, int i)
        {
            var (length, width, turn) = Logo.Unfurl(growth);
            // Neighbours lean a little differently, as leaves do.
            var angle = (leaf.Angle + turn + _sway * (i % 2 == 0 ? 1 : 0.6f)) * Mathf.Deg2Rad;
            var along = new Vector2(Mathf.Sin(angle), -Mathf.Cos(angle));
            var across = new Vector2(-along.y, along.x);
            var foot = middle + along * (radius * Logo.Foot);
            var reach = radius * (Logo.Tip - Logo.Foot) * length;
            // A curve bulges to three quarters of where its handles are.
            var side = radius * Logo.Width / 2 / 0.75f * width;
            Vector2 At(float u, float v) => foot + across * (u * side) + along * (v * reach);

            var light = new Color(leaf.Colour.X, leaf.Colour.Y, leaf.Colour.Z);
            var shade = light * Logo.Shade;
            shade.a = 1;
            pen.fillColor = shade;
            pen.BeginPath();
            pen.MoveTo(At(0, 0));
            pen.BezierCurveTo(At(-1.1f, 0.22f), At(-0.9f, 0.72f), At(0, 1));
            pen.BezierCurveTo(At(0.9f, 0.72f), At(1.1f, 0.22f), At(0, 0));
            pen.ClosePath();
            pen.Fill();
            // The half that catches the light lies over it.
            pen.fillColor = light;
            pen.BeginPath();
            pen.MoveTo(At(0, 0));
            pen.BezierCurveTo(At(-1.1f, 0.22f), At(-0.9f, 0.72f), At(0, 1));
            pen.ClosePath();
            pen.Fill();

            pen.lineCap = LineCap.Round;
            pen.strokeColor = new Color(Dark.r, Dark.g, Dark.b, 0.34f * Mathf.Clamp01(growth * 2));
            pen.lineWidth = radius * 0.011f;
            pen.BeginPath();
            pen.MoveTo(At(0, 0.1f));
            pen.LineTo(At(0, 0.9f));
            for (var vein = 0; vein < 3; vein++)
            {
                var from = 0.36f + vein * 0.15f;
                var out_ = 0.44f - vein * 0.1f;
                pen.MoveTo(At(-out_, from + 0.13f));
                pen.LineTo(At(0, from));
                pen.LineTo(At(out_, from + 0.13f));
            }
            pen.Stroke();
        }

        void Drop(Painter2D pen, Vector2 middle, float scale)
        {
            Vector2 At(System.Numerics.Vector2 p) => middle + new Vector2(p.X - Logo.DropMiddle.X, p.Y - Logo.DropMiddle.Y) * scale;
            pen.BeginPath();
            foreach (var line in _drop)
            {
                pen.MoveTo(At(line.Start));
                foreach (var (a, b, end) in line.Curves) pen.BezierCurveTo(At(a), At(b), At(end));
                pen.ClosePath();
            }
            // A dark rim keeps it apart from the leaves.
            pen.lineJoin = LineJoin.Round;
            pen.strokeColor = Dark;
            pen.lineWidth = scale * 5;
            pen.Stroke();
            pen.fillColor = Yellow;
            pen.Fill();
        }

        /// <summary>Light around the mark, fading to nothing.</summary>
        static void Glow(MeshGenerationContext context, Vector2 middle, float radius, float strength)
        {
            const int rings = 14;
            var mesh = context.Allocate(1 + rings * GlowSides, (GlowSides + (rings - 1) * GlowSides * 2) * 3);
            Vertex Point(Vector2 at, float alpha) => new() { position = new Vector3(at.x, at.y, Vertex.nearZ), tint = new Color(Yellow.r, Yellow.g, Yellow.b, alpha * 0.24f * strength) };
            mesh.SetNextVertex(Point(middle, 1));
            for (var ring = 1; ring <= rings; ring++)
                for (var i = 0; i < GlowSides; i++)
                {
                    var away = ring / (float)rings;
                    var angle = i * 2 * Mathf.PI / GlowSides;
                    mesh.SetNextVertex(Point(middle + new Vector2(Mathf.Sin(angle), -Mathf.Cos(angle)) * (away * radius), (1 - away) * (1 - away) * (1 - away * 0.6f)));
                }
            void Triangle(int a, int b, int c)
            {
                mesh.SetNextIndex((ushort)a);
                mesh.SetNextIndex((ushort)b);
                mesh.SetNextIndex((ushort)c);
            }
            for (var i = 0; i < GlowSides; i++)
            {
                var j = (i + 1) % GlowSides;
                Triangle(0, 1 + i, 1 + j);
                for (var ring = 0; ring < rings - 1; ring++)
                {
                    int inner = 1 + ring * GlowSides, outer = inner + GlowSides;
                    Triangle(inner + i, outer + i, outer + j);
                    Triangle(inner + i, outer + j, inner + j);
                }
            }
        }
    }
}
