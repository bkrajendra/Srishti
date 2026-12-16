using System;
using System.Collections.Generic;
using System.Threading;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;
using Srishti.Runtime.Net;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// What the viewer has selected: a click takes the person, animal, resource, building or settlement
    /// nearest to it on screen, a click on nothing or Esc clears.
    /// </summary>
    public sealed class Selection : MonoBehaviour
    {
        /// <summary>Pixels around a click in which something is found, on a screen 1080 pixels high.</summary>
        const float Reach = 22;
        /// <summary>A press that moves further than this is a drag.</summary>
        const float DragPixels = 6;
        const float HealthEverySeconds = 1;

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;

        readonly List<PickCandidate> _candidates = new();
        Vector2? _pressedAt;
        CancellationTokenSource _asking;
        GUIStyle _label;

        public Pick Current { get; private set; }
        /// <summary>Health of the selected person or animal, 0 to 1; null while unknown.</summary>
        public float? Health { get; private set; }
        public event Action Changed;

        public WorldEntity Entity => Current.Kind == PickKind.Entity && client.Store.Entities.TryGetValue(Current.Id, out var e) ? e : null;
        public bool IsMover => Entity?.IsMover ?? false;
        public SettlementSummary Settlement => Current.Kind == PickKind.Settlement ? client.Store.Status?.Population.Settlements.Find(s => s.Id == Current.Id) : null;

        void OnEnable()
        {
            client.Store.Despawned += OnDespawned;
            client.Store.SnapshotApplied += OnSnapshot;
        }

        void OnDisable()
        {
            client.Store.Despawned -= OnDespawned;
            client.Store.SnapshotApplied -= OnSnapshot;
            _asking?.Cancel();
        }

        void OnDespawned(WorldEntity gone)
        {
            if (Current.Equals(Pick.Entity(gone.Id))) Select(Pick.None);
        }

        void OnSnapshot()
        {
            if (Entity == null && Settlement == null) Select(Pick.None);
        }

        public void Select(Pick pick)
        {
            if (pick.Equals(Current)) return;
            _asking?.Cancel();
            _asking = null;
            Current = pick;
            Health = null;
            if (IsMover)
            {
                _asking = new CancellationTokenSource();
                AskHealth(pick.Id, _asking.Token);
            }
            Changed?.Invoke();
        }

        /// <summary>Movement frames leave health out, so it is asked for while someone is selected.</summary>
        async void AskHealth(long id, CancellationToken stop)
        {
            while (!stop.IsCancellationRequested)
            {
                try
                {
                    var record = await client.Api.Entity(id, stop);
                    Health = (record.Human?.Vitals ?? record.Animal?.Vitals)?.Health;
                }
                catch (OperationCanceledException)
                {
                    return;
                }
                catch (HostApiException)
                {
                    // Just died, or the host is away: the stream will tell.
                    if (stop.IsCancellationRequested) return;
                    Health = null;
                }
                try
                {
                    await Awaitable.WaitForSecondsAsync(HealthEverySeconds, stop);
                }
                catch (OperationCanceledException)
                {
                    return;
                }
            }
        }

        /// <summary>Where the selection is drawn now, and how tall it is.</summary>
        public bool TryPlace(out Vector3 feet, out float height)
        {
            feet = default;
            height = 0;
            if (landscape.Heights == null) return false;
            if (Entity is { } entity)
            {
                feet = Feet(entity);
                height = Figure.HeightOf(entity.Record.Body);
                return true;
            }
            if (Settlement is not { } settlement) return false;
            feet = landscape.OnSurface(settlement.X, settlement.Y);
            return true;
        }

        Vector3 Feet(WorldEntity entity) =>
            client.Tracks.TryPosition(entity.Id, out var p) ? landscape.OnSurface(p.X, p.Y) : landscape.OnSurface(entity.X, entity.Y);

        void Update()
        {
            if (Keyboard.current is { } keys && keys.escapeKey.wasPressedThisFrame) Select(Pick.None);
            if (Mouse.current is not { } mouse || Cursor.lockState == CursorLockMode.Locked) return;
            var at = mouse.position.ReadValue();
            if (mouse.leftButton.wasPressedThisFrame) _pressedAt = view.pixelRect.Contains(at) ? at : null;
            if (!mouse.leftButton.wasReleasedThisFrame || _pressedAt is not { } from) return;
            _pressedAt = null;
            if ((at - from).magnitude <= DragPixels) Select(PickAt(at));
        }

        /// <summary>What a click at this place on screen means.</summary>
        public Pick PickAt(Vector2 screen)
        {
            if (landscape.Heights == null) return Pick.None;
            _candidates.Clear();
            foreach (var entity in client.Store.Entities.Values)
                Consider(Pick.Entity(entity.Id), Feet(entity), Figure.HeightOf(entity.Record.Body), entity.IsMover ? 0 : 1);
            foreach (var s in client.Store.Status.Population.Settlements)
                Consider(Pick.Settlement(s.Id), landscape.OnSurface(s.X, s.Y), 4, 2);
            return Picker.Choose(_candidates, screen.x, screen.y, Reach * view.pixelHeight / 1080f, InSight);
        }

        void Consider(Pick pick, Vector3 feet, float height, int rank)
        {
            var middle = view.WorldToScreenPoint(feet + Vector3.up * (height / 2));
            if (middle.z <= view.nearClipPlane) return;
            _candidates.Add(new PickCandidate
            {
                Pick = pick,
                X = middle.x,
                Y = middle.y,
                Depth = middle.z,
                Rank = rank,
                Size = height / 2 / (middle.z * Mathf.Tan(view.fieldOfView * Mathf.Deg2Rad / 2)) * view.pixelHeight / 2,
            });
        }

        /// <summary>Whether no hill is in front of it.</summary>
        bool InSight(PickCandidate candidate)
        {
            var ray = view.ScreenPointToRay(new Vector3(candidate.X, candidate.Y));
            var away = candidate.Depth / Vector3.Dot(ray.direction, view.transform.forward);
            // The drawn land is a little rougher than the line to it, the more so far away.
            return !Physics.Raycast(ray, away - Mathf.Max(1, away * 0.02f));
        }

        // Until the real interface in phase 8.
        void OnGUI()
        {
            if (Event.current.type != EventType.Repaint) return;
            var text = Entity is { } entity ? $"{client.Store.Describe(entity.Id)} · {KindOf(entity)}"
                : Settlement is { } s ? $"{s.Name ?? "Settlement"} · {s.Residents} residents"
                : null;
            if (text == null) return;
            if (Health is { } health) text += $" · health {health * 100:0} %";
            var scale = Screen.height / 1080f;
            _label ??= new GUIStyle(GUI.skin.box) { alignment = TextAnchor.MiddleLeft, normal = { textColor = Color.white } };
            _label.fontSize = Mathf.Max(11, Mathf.RoundToInt(22 * scale));
            _label.padding = new RectOffset(12, 12, 6, 6);
            var content = new GUIContent(text);
            _label.Draw(new Rect(new Vector2(20, 20) * scale, _label.CalcSize(content)), content, 0);
        }

        static string KindOf(WorldEntity entity) => entity.Record.Body switch
        {
            HumanBody or AnimalBody => $"{(entity.Record.Body is HumanBody ? "person" : "animal")}, {entity.Activity.ToString().ToLowerInvariant()}",
            ResourceBody => $"{entity.Quantity:0} left",
            StructureBody s => StructureLayout.IsRuin(s) ? "ruin" : s.Complete ? "building" : "building site",
            _ => "unknown",
        };
    }
}
