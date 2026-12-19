using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UIElements;
using Position = Srishti.Core.Protocol.Position;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// The land of the selected settlement, as on an old map: a dashed line on the ground (<see cref="Territory"/>),
    /// tinted along its inside, and the name above it. Settings can show the names of all settlements.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class SettlementView : MonoBehaviour
    {
        /// <summary>Most metres between two points of the line, and from one row of the tint to the next.</summary>
        const float Step = 5;
        /// <summary>How far in the tint reaches, as a share of the settlement's radius and in metres.</summary>
        const float TintShare = 0.4f, LeastTint = 14, MostTint = 70;
        /// <summary>A dash and the gap after it, in widths of the line.</summary>
        const float DashWidths = 16;
        /// <summary>Metres over the ground.</summary>
        const float LineLift = 0.35f, TintLift = 0.25f;
        /// <summary>Buildings that come and go change the line no more often than this.</summary>
        const float LayEverySeconds = 1;
        /// <summary>The sky's brightening at noon, for which the colours were chosen.</summary>
        const float ByDay = 1.32f;
        const float LeastWidth = 0.35f, WidthPerMetre = 0.005f;
        /// <summary>From far away the land is drawn more coarsely; this much more per metre keeps the line above it.</summary>
        const float LiftPerMetre = 0.005f, MostLift = 8;
        /// <summary>Metres the name floats above the middle of the settlement.</summary>
        const float NameHeight = 14;
        /// <summary>How far away names are shown: near the ground, and more for each metre up.</summary>
        const float NamesWithin = 700, NamesPerMetreUp = 12;

        static readonly int BaseColor = Shader.PropertyToID("_BaseColor"), BaseMap = Shader.PropertyToID("_BaseMap");
        static readonly Color Gold = new(0.98f, 0.84f, 0.42f, 0.95f), Tint = new(0.98f, 0.8f, 0.35f, 0.24f);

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

        Material _paint, _wash;
        SkyView _sky;
        Texture2D _dashes, _fade;
        LineRenderer _line;
        Mesh _tint;
        MeshRenderer _tintDrawn;
        readonly List<Position> _buildings = new();
        readonly List<System.Numerics.Vector2> _flat = new();
        List<Position> _outline = new();
        Vector3 _middle;
        float _length, _radius, _layAt;
        readonly List<LabelWish> _wishes = new(), _shown = new();
        readonly Dictionary<long, Label> _labels = new();
        VisualElement _names;
        bool _changed;

        /// <summary>The line around the selected settlement, in tiles; empty without one.</summary>
        public IReadOnlyList<Position> Outline => _outline;

        void Awake()
        {
            _sky = FindAnyObjectByType<SkyView>();
            // Dashes with soft ends and edges, as if painted.
            _dashes = Painted("Dashes", 64, 16, TextureWrapMode.Repeat, (u, v) => Soft(0.31f - Mathf.Abs(u - 0.5f), 0.03f) * Soft(0.5f - Mathf.Abs(v - 0.5f), 0.22f));
            _fade = Painted("Fade", 1, 32, TextureWrapMode.Clamp, (_, v) => (1 - v) * (1 - v));
            _paint = new Material(material);
            _paint.SetColor(BaseColor, Gold);
            _paint.SetTexture(BaseMap, _dashes);
            _wash = new Material(material);
            _wash.SetColor(BaseColor, Tint);
            _wash.SetTexture(BaseMap, _fade);
            _wash.renderQueue = _paint.renderQueue - 1;

            _line = new GameObject("Line").AddComponent<LineRenderer>();
            _line.transform.SetParent(transform, false);
            // Lies flat rather than facing the camera.
            _line.transform.rotation = Quaternion.Euler(-90, 0, 0);
            _line.sharedMaterial = _paint;
            _line.alignment = LineAlignment.TransformZ;
            _line.useWorldSpace = false;
            _line.textureMode = LineTextureMode.Tile;
            _line.loop = true;
            _line.shadowCastingMode = ShadowCastingMode.Off;
            _line.receiveShadows = false;

            var wash = new GameObject("Tint", typeof(MeshFilter), typeof(MeshRenderer));
            wash.transform.SetParent(transform, false);
            wash.GetComponent<MeshFilter>().sharedMesh = _tint = new Mesh { name = "Territory", indexFormat = IndexFormat.UInt32 };
            _tintDrawn = wash.GetComponent<MeshRenderer>();
            _tintDrawn.sharedMaterial = _wash;
            _tintDrawn.shadowCastingMode = ShadowCastingMode.Off;
            _tintDrawn.receiveShadows = false;
            Show(false);
        }

        void OnDestroy()
        {
            foreach (var made in new Object[] { _paint, _wash, _dashes, _fade, _tint }) Destroy(made);
        }

        static float Soft(float inside, float over) => Mathf.SmoothStep(0, 1, inside / over);

        static Texture2D Painted(string name, int width, int height, TextureWrapMode wrap, System.Func<float, float, float> alpha)
        {
            var made = new Texture2D(width, height, TextureFormat.RGBA32, true) { name = name, wrapModeU = wrap, wrapModeV = TextureWrapMode.Clamp, anisoLevel = 8 };
            for (var y = 0; y < height; y++)
                for (var x = 0; x < width; x++) made.SetPixel(x, y, new Color(1, 1, 1, alpha((x + 0.5f) / width, (y + 0.5f) / height)));
            made.Apply();
            return made;
        }

        void Show(bool isShown)
        {
            _line.enabled = isShown;
            _tintDrawn.enabled = isShown;
        }

        void OnEnable()
        {
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += OnWorld;
            client.Store.Spawned += OnEntity;
            client.Store.Despawned += OnEntity;
            selection.Changed += OnSelected;
            landscape.Built += OnBuilt;
            RenderPipelineManager.beginContextRendering += PlaceNames;
            OnBuilt();
        }

        void OnDisable()
        {
            client.Store.StatusChanged -= OnStatus;
            client.Store.SnapshotApplied -= OnWorld;
            client.Store.Spawned -= OnEntity;
            client.Store.Despawned -= OnEntity;
            selection.Changed -= OnSelected;
            landscape.Built -= OnBuilt;
            RenderPipelineManager.beginContextRendering -= PlaceNames;
            ForgetNames();
            Show(false);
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

        void OnEntity(WorldEntity entity) => _changed |= entity.Record.Body is StructureBody;

        void OnSelected()
        {
            _changed = true;
            _layAt = 0;
        }

        void OnBuilt()
        {
            ForgetNames();
            OnSelected();
        }

        List<SettlementSummary> Settlements => client.Store.Status?.Population?.Settlements;

        void LateUpdate()
        {
            if (!landscape.Ready) return;
            if (_changed && Time.unscaledTime >= _layAt)
            {
                _changed = false;
                _layAt = Time.unscaledTime + LayEverySeconds;
                Lay(selection.Settlement);
            }
            if (!_line.enabled) return;
            _paint.SetColor(BaseColor, Seen(Gold));
            _wash.SetColor(BaseColor, Seen(Tint));
            // As wide on screen from far away as a thin line, and no wider than a path from close by.
            var away = Mathf.Max(Vector3.Distance(view.transform.position, _middle) - _radius, 0);
            var width = Mathf.Max(LeastWidth, away * WidthPerMetre);
            _line.widthMultiplier = width;
            _line.transform.position = _tintDrawn.transform.position = Vector3.up * Mathf.Min(away * LiftPerMetre, MostLift);
            // In steps, so the dashes don't creep while the camera comes nearer; a whole number goes around.
            var dash = Mathf.Pow(2, Mathf.Ceil(Mathf.Log(width * DashWidths, 2)));
            _paint.SetTextureScale(BaseMap, new Vector2(Mathf.Max(Mathf.Round(_length / dash), 1) / _length, 1));
        }

        /// <summary>By day this is the colour as it is; in the dark it gets no brighter than the land around it.</summary>
        Color Seen(Color colour)
        {
            var dim = Mathf.Min(1, ByDay / _sky.Brightening);
            return new Color(colour.r * dim, colour.g * dim, colour.b * dim, colour.a);
        }

        bool IsChosen(long id) => selection.Current.Equals(Pick.Settlement(id));

        void Lay(SettlementSummary of)
        {
            _buildings.Clear();
            if (of != null)
                foreach (var entity in client.Store.Entities.Values)
                    if (entity.Record.Body is StructureBody) _buildings.Add(new Position { X = entity.X, Y = entity.Y });
            _outline = of == null ? new List<Position>() : Territory.Outline(landscape.Grid, of, Settlements, _buildings);
            Show(_outline.Count > 2);
            if (!_line.enabled) return;
            _middle = landscape.OnSurface(of.X, of.Y);
            _radius = TileSpace.ToMetres(of.Radius);

            var points = new List<Vector2>();
            for (var i = 0; i < _outline.Count; i++)
            {
                Vector2 a = Flat(_outline[i]), b = Flat(_outline[(i + 1) % _outline.Count]);
                var parts = Mathf.Max(1, Mathf.CeilToInt(Vector2.Distance(a, b) / Step));
                for (var k = 0; k < parts; k++) points.Add(Vector2.Lerp(a, b, (float)k / parts));
            }
            _line.positionCount = points.Count;
            var flat = Quaternion.Inverse(_line.transform.rotation);
            _length = 0;
            for (var i = 0; i < points.Count; i++)
            {
                var at = OnGround(points[i], LineLift);
                _line.SetPosition(i, flat * at);
                _length += Vector3.Distance(at, OnGround(points[(i + 1) % points.Count], LineLift));
            }
            LayTint(points, Mathf.Clamp(_radius * TintShare, LeastTint, MostTint));
        }

        static Vector2 Flat(Position p) => new(TileSpace.ToMetres(p.X), TileSpace.ToMetres(p.Y));
        Vector3 OnGround(Vector2 p, float lift) => new(p.x, landscape.SurfaceAt(p.x, p.y) + lift, p.y);

        /// <summary>Rows of points from the line inwards, each with how far in it is as its texture's height.</summary>
        void LayTint(List<Vector2> points, float depth)
        {
            _flat.Clear();
            foreach (var p in points) _flat.Add(new System.Numerics.Vector2(p.x, p.y));
            var rows = Mathf.CeilToInt(depth / Step) + 1;
            var vertices = new List<Vector3>(points.Count * rows);
            var uvs = new List<Vector2>(points.Count * rows);
            var triangles = new List<int>(points.Count * (rows - 1) * 6);
            for (var i = 0; i < points.Count; i++)
            {
                // The way inwards, evened out over some neighbours so that rows don't cross in a bend.
                const int over = 4;
                var along = points[(i + over) % points.Count] - points[(i - over + points.Count) % points.Count];
                var inwards = new Vector2(-along.y, along.x).normalized;
                // Not further than halfway to another part of the line.
                var room = Territory.Room(_flat, i, new System.Numerics.Vector2(inwards.x, inwards.y), depth, Step);
                for (var row = 0; row < rows; row++)
                {
                    var share = row / (rows - 1f);
                    vertices.Add(OnGround(points[i] + inwards * (share * room), TintLift));
                    uvs.Add(new Vector2(0.5f, share * room / depth));
                    if (row == rows - 1) continue;
                    int here = i * rows + row, beside = (i + 1) % points.Count * rows + row;
                    triangles.AddRange(new[] { here, here + 1, beside, beside, here + 1, beside + 1 });
                }
            }
            _tint.Clear();
            _tint.SetVertices(vertices);
            _tint.SetUVs(0, uvs);
            _tint.SetTriangles(triangles, 0);
            _tint.RecalculateBounds();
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
                if (string.IsNullOrEmpty(s.Name)) continue;
                var top = landscape.OnSurface(s.X, s.Y) + Vector3.up * NameHeight;
                var away = view.WorldToScreenPoint(top).z;
                // Someone in the middle of a village needs no sign.
                if (away < Mathf.Min(TileSpace.ToMetres(s.Radius) * 0.6f, 60) || !isChosen && away > within) continue;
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
