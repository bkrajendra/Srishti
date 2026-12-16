using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.View
{
    /// <summary>A ring on the ground around each settlement, and its name above it.</summary>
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

        [SerializeField] WorldClient client;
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
        GUIStyle _style;
        bool _changed;

        void OnEnable()
        {
            _paint = new Material(material);
            _paint.SetColor(BaseColor, Gold);
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += OnWorld;
            landscape.Built += OnBuilt;
            OnBuilt();
        }

        void OnDisable()
        {
            client.Store.StatusChanged -= OnStatus;
            client.Store.SnapshotApplied -= OnWorld;
            landscape.Built -= OnBuilt;
            Clear();
            Destroy(_paint);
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
        }

        List<SettlementSummary> Settlements => client.Store.Status?.Population?.Settlements;

        void LateUpdate()
        {
            if (!landscape.Ready || Settlements is not { } settlements) return;
            if (_changed) Lay(settlements);
            var eye = view.transform.position;
            foreach (var ring in _rings.Values)
            {
                // As wide on screen from far away as a thin line, and no wider than a path from close by.
                var away = Mathf.Max(Vector3.Distance(eye, ring.Centre) - ring.Radius, 0);
                ring.Line.widthMultiplier = Mathf.Max(LeastWidth, away * WidthPerMetre);
            }
        }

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

        // Until the real interface in phase 8.
        void OnGUI()
        {
            if (Event.current.type != EventType.Repaint || !landscape.Ready || Settlements is not { } settlements) return;
            var scale = Screen.height / 1080f;
            _style ??= new GUIStyle(GUI.skin.label) { alignment = TextAnchor.MiddleCenter, fontStyle = FontStyle.Bold, wordWrap = false, clipping = TextClipping.Overflow };
            _style.fontSize = Mathf.Max(11, Mathf.RoundToInt(20 * scale));
            _wishes.Clear();
            var eye = view.transform.position;
            var within = NamesWithin + NamesPerMetreUp * Mathf.Max(eye.y - landscape.SurfaceAt(eye.x, eye.z), 0);
            foreach (var s in settlements)
            {
                if (string.IsNullOrEmpty(s.Name) || !_rings.TryGetValue(s.Id, out var ring)) continue;
                var at = view.WorldToScreenPoint(ring.Centre + Vector3.up * NameHeight);
                // Someone in the middle of a village needs no sign.
                if (at.z < Mathf.Min(ring.Radius * 0.6f, 60) || at.z > within) continue;
                var size = _style.CalcSize(new GUIContent(s.Name));
                _wishes.Add(new LabelWish { Id = s.Id, X = Mathf.Round(at.x), Y = Mathf.Round(Screen.height - at.y), Width = size.x, Height = size.y, Weight = s.Residents });
            }
            LabelLayout.Choose(_wishes, _shown);
            foreach (var label in _shown)
            {
                var name = settlements.Find(s => s.Id == label.Id).Name;
                var box = new Rect(label.X - label.Width / 2, label.Y - label.Height / 2, label.Width, label.Height);
                _style.normal.textColor = new Color(0, 0, 0, 0.75f);
                foreach (var off in new[] { new Vector2(1.5f, 1.5f), new Vector2(-1, 1), new Vector2(1, -1), new Vector2(-1, -1) })
                    _style.Draw(new Rect(box.position + off * scale, box.size), name, false, false, false, false);
                _style.normal.textColor = Color.Lerp(Gold, Color.white, 0.5f);
                _style.Draw(box, name, false, false, false, false);
            }
        }
    }
}
