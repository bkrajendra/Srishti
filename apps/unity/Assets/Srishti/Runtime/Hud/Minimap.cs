using System.Collections.Generic;
using Srishti.Core.Hud;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// The whole map from above at the bottom right, as in the web observer (apps/web/src/ui/shell/Minimap.tsx):
    /// north, the far side of the first view, at the top, with the settlements, the selection and the
    /// ground in view. A click or drag looks there; a click on a settlement selects it.
    /// </summary>
    public sealed class Minimap
    {
        const float Width = 216, SmallWidth = 150;
        const float RedrawEvery = 0.2f;
        /// <summary>A click this near to a settlement means it.</summary>
        const float ClickPixels = 6;
        /// <summary>Ground further than this from the eye is not drawn as in view.</summary>
        const float FarthestMetres = 6000;

        static readonly Color Accent = new(0.969f, 0.812f, 0.29f, 0.95f), Ink = new(0.11f, 0.1f, 0.063f);

        readonly WorldClient _client;
        readonly LandscapeView _landscape;
        readonly Selection _selection;
        readonly CameraRig _rig;
        readonly SettlementView _places;
        readonly VisualElement _panel, _map, _marks;
        readonly Vector2[] _seen = new Vector2[4];
        Texture2D _ground;
        int _mapWidth, _mapHeight;
        float _redrawAt;
        bool _dragging, _seesGround, _isSmall;

        public Minimap(VisualElement root, WorldClient client, LandscapeView landscape, Selection selection, CameraRig rig, SettlementView places)
        {
            (_client, _landscape, _selection, _rig, _places) = (client, landscape, selection, rig, places);
            _panel = root.Q("minimap");
            _map = _panel.Q("map");
            _marks = new VisualElement { pickingMode = PickingMode.Ignore };
            _marks.AddToClassList("map-marks");
            _marks.generateVisualContent += DrawMarks;
            _map.Add(_marks);
            _map.RegisterCallback<PointerDownEvent>(OnDown);
            _map.RegisterCallback<PointerMoveEvent>(OnMove);
            _map.RegisterCallback<PointerUpEvent>(OnUp);
            _map.RegisterCallback<PointerCaptureOutEvent>(_ => _dragging = false);
            _panel.Q<Button>("map-in").clicked += () => rig.ZoomBy(0.75f);
            _panel.Q<Button>("map-out").clicked += () => rig.ZoomBy(1.33f);
            _panel.Q<Button>("map-all").clicked += rig.WholeWorld;
            landscape.Built += Paint;
            if (landscape.Ready) Paint();
        }

        public void Dispose()
        {
            _landscape.Built -= Paint;
            if (_ground != null) Object.Destroy(_ground);
        }

        /// <summary>One pixel a tile; drawn large without smoothing, as the web does.</summary>
        void Paint()
        {
            var grid = _landscape.Grid;
            if (grid == null) return;
            (_mapWidth, _mapHeight) = (grid.Width, grid.Height);
            if (_ground == null || _ground.width != grid.Width || _ground.height != grid.Height)
            {
                if (_ground != null) Object.Destroy(_ground);
                _ground = new Texture2D(grid.Width, grid.Height, TextureFormat.RGBA32, false) { filterMode = FilterMode.Point, wrapMode = TextureWrapMode.Clamp, name = "Minimap" };
            }
            var pixels = new Color32[grid.Width * grid.Height];
            for (var y = 0; y < grid.Height; y++)
            for (var x = 0; x < grid.Width; x++)
            {
                var i = y * grid.Width + x;
                var (r, g, b) = MapColours.Of(grid.Tiles[i], grid.Elevation[i], x, y);
                // The texture's first row is its bottom, where the map's south lies.
                pixels[i] = new Color(r, g, b);
            }
            _ground.SetPixels32(pixels);
            _ground.Apply(false);
            _map.style.backgroundImage = new StyleBackground(_ground);
            Resize();
        }

        /// <summary>Smaller where there is little room.</summary>
        public bool IsSmall
        {
            set
            {
                if (_isSmall == value) return;
                _isSmall = value;
                Resize();
            }
        }

        void Resize()
        {
            if (_mapWidth == 0) return;
            var width = _isSmall ? SmallWidth : Width;
            _map.style.width = width;
            _map.style.height = Mathf.Round(width * _mapHeight / _mapWidth);
            _marks.MarkDirtyRepaint();
        }

        public void Update()
        {
            Parts.Show(_panel, _landscape.Ready && _client.Store.Status != null);
            if (Time.unscaledTime < _redrawAt || !Parts.Shown(_panel)) return;
            _redrawAt = Time.unscaledTime + RedrawEvery;
            FindSeenGround();
            _marks.MarkDirtyRepaint();
        }

        /// <summary>Where the corners of the screen meet the ground, roughly: on the level of the ground in the middle.</summary>
        void FindSeenGround()
        {
            var view = _rig.View;
            var middle = view.ViewportPointToRay(new Vector3(0.5f, 0.5f));
            var level = Physics.Raycast(middle, out var hit, view.farClipPlane) ? hit.point.y : _landscape.SurfaceAt(view.transform.position.x, view.transform.position.z);
            var eye = view.transform.position;
            _seesGround = eye.y > level;
            for (var i = 0; i < 4; i++)
            {
                // Round the screen: bottom left, bottom right, top right, top left.
                var ray = view.ViewportPointToRay(new Vector3(i is 1 or 2 ? 1 : 0, i >= 2 ? 1 : 0));
                var flat = new Vector2(ray.direction.x, ray.direction.z);
                var far = ray.direction.y < -1e-4f ? Mathf.Min((eye.y - level) / -ray.direction.y * flat.magnitude, FarthestMetres) : FarthestMetres;
                var at = new Vector2(eye.x, eye.z) + (flat.sqrMagnitude > 1e-8f ? flat.normalized * far : Vector2.zero);
                _seen[i] = new Vector2(TileSpace.ToTiles(at.x), TileSpace.ToTiles(at.y));
            }
        }

        Vector2 ToMap(float x, float y, Rect box) => new(box.x + x / _mapWidth * box.width, box.y + (1 - y / _mapHeight) * box.height);

        void DrawMarks(MeshGenerationContext context)
        {
            if (_mapWidth == 0 || _client.Store.Status is not { } status) return;
            var box = _marks.contentRect;
            var pen = context.painter2D;
            var outline = _places.Outline;
            if (outline.Count > 2)
            {
                pen.strokeColor = Accent;
                pen.lineWidth = 1.6f;
                pen.lineJoin = LineJoin.Round;
                pen.BeginPath();
                pen.MoveTo(ToMap(outline[0].X, outline[0].Y, box));
                for (var i = 1; i < outline.Count; i++) pen.LineTo(ToMap(outline[i].X, outline[i].Y, box));
                pen.ClosePath();
                pen.Stroke();
            }
            foreach (var s in status.Population.Settlements)
            {
                var isChosen = _selection.Current.Equals(Pick.Settlement(s.Id));
                pen.fillColor = Accent;
                pen.strokeColor = Ink;
                pen.lineWidth = 1;
                pen.BeginPath();
                pen.Arc(ToMap(s.X, s.Y, box), isChosen ? 4.5f : 2.8f, Angle.Degrees(0), Angle.Degrees(360));
                pen.Fill();
                pen.Stroke();
            }
            if (_seesGround)
            {
                pen.strokeColor = new Color(1, 1, 1, 0.95f);
                pen.lineWidth = 1.3f;
                pen.lineJoin = LineJoin.Round;
                pen.BeginPath();
                for (var i = 0; i < 4; i++)
                {
                    var corner = ToMap(Mathf.Clamp(_seen[i].x, 0, _mapWidth), Mathf.Clamp(_seen[i].y, 0, _mapHeight), box);
                    if (i == 0) pen.MoveTo(corner);
                    else pen.LineTo(corner);
                }
                pen.ClosePath();
                pen.Stroke();
            }
            if (!_selection.TryPlace(out var feet, out _)) return;
            pen.fillColor = Color.white;
            pen.strokeColor = Ink;
            pen.lineWidth = 1.2f;
            pen.BeginPath();
            pen.Arc(ToMap(TileSpace.ToTiles(feet.x), TileSpace.ToTiles(feet.z), box), 3.5f, Angle.Degrees(0), Angle.Degrees(360));
            pen.Fill();
            pen.Stroke();
        }

        void OnDown(PointerDownEvent e)
        {
            if (e.button != 0) return;
            _dragging = true;
            _map.CapturePointer(e.pointerId);
            if (SettlementAt(e.localPosition) is { } place) _selection.Select(Pick.Settlement(place.Id));
            LookFrom(e.localPosition);
            e.StopPropagation();
        }

        void OnMove(PointerMoveEvent e)
        {
            if (_dragging && _map.HasPointerCapture(e.pointerId)) LookFrom(e.localPosition);
        }

        void OnUp(PointerUpEvent e)
        {
            if (!_map.HasPointerCapture(e.pointerId)) return;
            _map.ReleasePointer(e.pointerId);
            _dragging = false;
        }

        SettlementSummary SettlementAt(Vector2 local)
        {
            if (_mapWidth == 0 || _client.Store.Status is not { } status) return null;
            SettlementSummary nearest = null;
            var within = ClickPixels;
            foreach (var s in status.Population.Settlements)
            {
                var away = Vector2.Distance(ToMap(s.X, s.Y, _map.contentRect), local);
                if (away > within) continue;
                (nearest, within) = (s, away);
            }
            return nearest;
        }

        void LookFrom(Vector2 local)
        {
            var box = _map.contentRect;
            if (_mapWidth == 0 || box.width <= 0) return;
            var x = Mathf.Clamp01(local.x / box.width) * _mapWidth;
            var y = (1 - Mathf.Clamp01(local.y / box.height)) * _mapHeight;
            _rig.LookAt(TileSpace.ToMetres(x), TileSpace.ToMetres(y));
            _redrawAt = 0;
        }
    }
}
