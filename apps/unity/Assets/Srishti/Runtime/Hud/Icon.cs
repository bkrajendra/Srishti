using Srishti.Core.Hud;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>One of the line icons in <see cref="IconPaths"/>, drawn in the colour of the text around it.</summary>
    [UxmlElement]
    public sealed partial class Icon : VisualElement
    {
        string _glyph;

        public Icon() : this(null) { }

        public Icon(string glyph)
        {
            _glyph = glyph;
            pickingMode = PickingMode.Ignore;
            AddToClassList("icon");
            generateVisualContent += Draw;
        }

        [UxmlAttribute]
        public string Glyph
        {
            get => _glyph;
            set
            {
                if (_glyph == value) return;
                _glyph = value;
                MarkDirtyRepaint();
            }
        }

        void Draw(MeshGenerationContext context)
        {
            if (string.IsNullOrEmpty(_glyph)) return;
            var scale = Mathf.Min(contentRect.width, contentRect.height) / IconPaths.Grid;
            if (!(scale > 0)) return;
            Vector2 At(System.Numerics.Vector2 p) => contentRect.position + new Vector2(p.X, p.Y) * scale;
            var pen = context.painter2D;
            pen.strokeColor = resolvedStyle.color;
            pen.lineWidth = IconPaths.Stroke * scale;
            pen.lineCap = LineCap.Round;
            pen.lineJoin = LineJoin.Round;
            pen.BeginPath();
            foreach (var line in IconPaths.Of(_glyph))
            {
                pen.MoveTo(At(line.Start));
                foreach (var (a, b, end) in line.Curves) pen.BezierCurveTo(At(a), At(b), At(end));
                if (line.IsClosed) pen.ClosePath();
            }
            pen.Stroke();
        }
    }
}
