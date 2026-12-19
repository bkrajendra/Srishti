using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UIElements;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// A line on the ground around the selected settlement, and its name above it. Settings can show the names of
    /// all of them.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class SettlementView : MonoBehaviour
    {
        /// <summary>Tiles between the outermost buildings and the ring, as on the web map.</summary>
        const float Margin = 3;
        /// <summary>Metres between two points of a ring.</summary>
        const float Step = 4;
        const float LeastWidth = 0.35f, WidthPerMetre = 0.0035f;
        /// <summary>Metres the name floats above the middle of the settlement.</summary>
        const float NameHeight = 14;
        /// <summary>How far away names are shown: near the ground, and more for each metre up.</summary>
        const float NamesWithin = 700, NamesPerMetreUp = 12;

        static readonly int BaseColor = Shader.PropertyToID("_BaseColor");
        static readonly Color Gold = new(0.95f, 0.8f, 0.45f);

        const string AllNamesKey = "names.all";

        /// <summary>Whether places have their names over them without being selected; kept on this computer.</summary>
        public static bool ShowsAllNames
        {
            get => PlayerPrefs.GetInt(AllNamesKey, 0) != 0;
            set
            {
                PlayerPrefs.SetInt(AllNamesKey, value ? 1 : 0);
                PlayerPrefs.Save();
            }
        }

        [SerializeField] WorldClient client;
        [SerializeField] Selection selection;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] Material material;

        sealed class Ring
        {
            public LineRenderer Line;
            public float X, Y, Radius;
            public Vector3 Centre;
        }

        readonly Dictionary<long, Ring> _rings = new();
        readonly List<long> _gone = new();
        readonly List<LabelWish> _wishes = new(), _shown = new();
        Material _paint;
        readonly Dictionary<long, Label> _labels = new();
        VisualElement _names;
        bool _changed;

        void OnEnable()
        {
            _paint = new Material(material);
            _paint.SetColor(BaseColor, Gold);
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += OnWorld;
            landscape.Built += OnBuilt;
            RenderPipelineManager.beginContextRendering += PlaceNames;
            OnBuilt();
        }

        void OnDisable()
        {
            client.Store.StatusChanged -= OnStatus;
            client.Store.SnapshotApplied -= OnWorld;
            landscape.Built -= OnBuilt;
            RenderPipelineManager.beginContextRendering -= PlaceNames;
            Clear();
            Destroy(_paint);
        }

        /// <summary>
        /// The camera takes its place for the frame after the panels have been laid out, so names
        /// placed then would trail a frame behind it; just before drawing they are where they belong.
        /// </summary>
        void PlaceNames(ScriptableRenderContext context, List<Camera> cameras)
        {
            if (landscape.Ready && Settlements is { } settlements) Names(settlements);
        }

        void OnStatus(WorldStatus before, WorldStatus now) => _changed = true;
        void OnWorld() => _changed = true;

        void OnBuilt()
        {
            Clear();
            _changed = true;
        }

        void Clear()
        {
            foreach (var ring in _rings.Values) Destroy(ring.Line.gameObject);
            _rings.Clear();
            ForgetNames();
        }

        List<SettlementSummary> Settlements => client.Store.Status?.Population?.Settlements;

        void LateUpdate()
        {
            if (!landscape.Ready || Settlements is not { } settlements) return;
            if (_changed) Lay(settlements);
            var eye = view.transform.position;
            foreach (var (id, ring) in _rings)
            {
                ring.Line.enabled = IsChosen(id);
                if (!ring.Line.enabled) continue;
                // As wide on screen from far away as a thin line, and no wider than a path from close by.
                var away = Mathf.Max(Vector3.Distance(eye, ring.Centre) - ring.Radius, 0);
                ring.Line.widthMultiplier = Mathf.Max(LeastWidth, away * WidthPerMetre);
            }
        }

        bool IsChosen(long id) => selection.Current.Equals(Pick.Settlement(id));

        void Lay(List<SettlementSummary> settlements)
        {
            _changed = false;
            _gone.Clear();
            foreach (var id in _rings.Keys)
                if (!settlements.Exists(s => s.Id == id)) _gone.Add(id);
            foreach (var id in _gone)
            {
                Destroy(_rings[id].Line.gameObject);
                _rings.Remove(id);
                if (_labels.Remove(id, out var label)) label.RemoveFromHierarchy();
            }
            foreach (var s in settlements)
            {
                var radius = TileSpace.ToMetres(s.Radius + Margin);
                if (!_rings.TryGetValue(s.Id, out var ring)) _rings[s.Id] = ring = new Ring { Line = NewLine(s.Id) };
                else if (ring.X == s.X && ring.Y == s.Y && ring.Radius == radius) continue;
                (ring.X, ring.Y, ring.Radius) = (s.X, s.Y, radius);
                ring.Centre = landscape.OnSurface(s.X, s.Y);
                var points = Mathf.Clamp(Mathf.CeilToInt(2 * Mathf.PI * radius / Step), 48, 1024);
                ring.Line.positionCount = points;
                for (var i = 0; i < points; i++)
                {
                    var a = i * 2 * Mathf.PI / points;
                    float x = ring.Centre.x + Mathf.Cos(a) * radius, z = ring.Centre.z + Mathf.Sin(a) * radius;
                    ring.Line.SetPosition(i, new Vector3(x, landscape.SurfaceAt(x, z) + 0.3f, z));
                }
            }
        }

        LineRenderer NewLine(long id)
        {
            var go = new GameObject($"Settlement {id}");
            go.transform.SetParent(transform, false);
            // Lies flat rather than facing the camera.
            go.transform.rotation = Quaternion.Euler(-90, 0, 0);
            var line = go.AddComponent<LineRenderer>();
            line.sharedMaterial = _paint;
            line.alignment = LineAlignment.TransformZ;
            line.loop = true;
            line.shadowCastingMode = ShadowCastingMode.Off;
            line.receiveShadows = false;
            return line;
        }

        /// <summary>The names float over the world, under the panels.</summary>
        void Names(List<SettlementSummary> settlements)
        {
            if (_names == null)
            {
                if (FindAnyObjectByType<UIDocument>()?.rootVisualElement is not { panel: not null } root) return;
                _names = new VisualElement { name = "place-names", pickingMode = PickingMode.Ignore };
                _names.AddToClassList("place-names");
                root.Insert(0, _names);
            }
            var panel = _names.panel;
            _wishes.Clear();
            var eye = view.transform.position;
            var within = NamesWithin + NamesPerMetreUp * Mathf.Max(eye.y - landscape.SurfaceAt(eye.x, eye.z), 0);
            var all = ShowsAllNames;
            foreach (var s in settlements)
            {
                var isChosen = IsChosen(s.Id);
                if (!all && !isChosen) continue;
                if (string.IsNullOrEmpty(s.Name) || !_rings.TryGetValue(s.Id, out var ring)) continue;
                var top = ring.Centre + Vector3.up * NameHeight;
                var away = view.WorldToScreenPoint(top).z;
                // Someone in the middle of a village needs no sign.
                if (away < Mathf.Min(ring.Radius * 0.6f, 60) || !isChosen && away > within) continue;
                var label = NameOf(s);
                var at = RuntimePanelUtils.CameraTransformWorldToPanel(panel, top, view);
                var size = label.MeasureTextSize(s.Name, 0, VisualElement.MeasureMode.Undefined, 0, VisualElement.MeasureMode.Undefined);
                // A name half off the screen is no help.
                var room = _names.layout;
                if (at.x - size.x / 2 < 0 || at.x + size.x / 2 > room.width || at.y - size.y / 2 < 0 || at.y + size.y / 2 > room.height) continue;
                _wishes.Add(new LabelWish { Id = s.Id, X = Mathf.Round(at.x), Y = Mathf.Round(at.y), Width = size.x, Height = size.y, Weight = isChosen ? float.MaxValue : s.Residents });
            }
            LabelLayout.Choose(_wishes, _shown);
            foreach (var label in _labels.Values) label.style.display = DisplayStyle.None;
            foreach (var wish in _shown)
            {
                var label = _labels[wish.Id];
                label.style.display = DisplayStyle.Flex;
                label.style.translate = new Translate(wish.X - wish.Width / 2, wish.Y - wish.Height / 2);
            }
        }

        Label NameOf(SettlementSummary s)
        {
            if (!_labels.TryGetValue(s.Id, out var label))
            {
                _labels[s.Id] = label = new Label { pickingMode = PickingMode.Ignore, enableRichText = false };
                label.AddToClassList("place-name");
                _names.Add(label);
            }
            label.text = s.Name;
            return label;
        }

        void ForgetNames()
        {
            foreach (var label in _labels.Values) label.RemoveFromHierarchy();
            _labels.Clear();
        }
    }
}
