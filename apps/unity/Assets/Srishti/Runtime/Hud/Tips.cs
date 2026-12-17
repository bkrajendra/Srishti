using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>Shows the tooltip of what the pointer rests on; the built-in ones only work in the Editor.</summary>
    public sealed class Tips
    {
        const float AfterSeconds = 0.35f, Gap = 10;

        readonly VisualElement _root;
        readonly Label _tip;
        VisualElement _over;
        float _showAt = float.PositiveInfinity;

        public Tips(VisualElement root, Label tip)
        {
            (_root, _tip) = (root, tip);
            root.RegisterCallback<PointerOverEvent>(e => Over(e.target as VisualElement));
            root.RegisterCallback<PointerOutEvent>(_ => Over(null));
            root.RegisterCallback<PointerDownEvent>(_ => Over(null), TrickleDown.TrickleDown);
        }

        void Over(VisualElement target)
        {
            while (target != null && string.IsNullOrEmpty(target.tooltip)) target = target.parent;
            if (target == _over) return;
            _over = target;
            _showAt = target == null ? float.PositiveInfinity : Time.unscaledTime + AfterSeconds;
            Parts.Show(_tip, false);
        }

        public void Update()
        {
            if (Time.unscaledTime < _showAt) return;
            _showAt = float.PositiveInfinity;
            if (_over?.panel == null) return;
            var at = _root.WorldToLocal(_over.worldBound);
            float width = _root.layout.width, height = _root.layout.height;
            _tip.text = _over.tooltip;
            float x, y;
            Length shiftX, shiftY;
            // Beside the rail, under the top bar, over the playback bar.
            if (at.xMax < 90) (x, y, shiftX, shiftY) = (at.xMax + Gap, at.center.y, 0, Length.Percent(-50));
            else (x, shiftX, y, shiftY) = (at.center.x, Length.Percent(at.center.x > width - 120 ? -90 : at.center.x < 120 ? -10 : -50), at.center.y < height / 2 ? at.yMax + Gap : at.yMin - Gap, at.center.y < height / 2 ? 0 : Length.Percent(-100));
            (_tip.style.left, _tip.style.top) = (x, y);
            _tip.style.translate = new Translate(shiftX, shiftY);
            Parts.Show(_tip, true);
        }
    }
}
