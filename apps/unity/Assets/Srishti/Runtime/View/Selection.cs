using System;
using System.Collections.Generic;
using System.Threading;
using Srishti.Core.Landscape;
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
    /// nearest to it on screen, a click on nothing clears.
    /// </summary>
    public sealed class Selection : MonoBehaviour
    {
        /// <summary>Pixels around a click in which something is found, on a screen 1080 pixels high.</summary>
        const float Reach = 22;
        /// <summary>The same around a fingertip, as a share of the screen's shorter side.</summary>
        const float FingerReach = 0.06f;
        /// <summary>A press that moves further than this is a drag.</summary>
        const float DragPixels = 6;
        const float AskEverySeconds = 1;

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] Hud.Hud hud;

        readonly List<PickCandidate> _candidates = new();
        Vector2? _pressedAt;
        CancellationTokenSource _asking;
        EntityRecord _details;

        public Pick Current { get; private set; }
        /// <summary>Health of the selected person or animal, 0 to 1; null while unknown.</summary>
        public float? Health => (_details?.Human?.Vitals ?? _details?.Animal?.Vitals)?.Health;
        /// <summary>The selected entity with all the host knows of it, or what the stream told until that has come.</summary>
        public EntityRecord Record => Entity == null ? null : _details ?? Entity.Record;
        public event Action Changed;
        /// <summary>There is news of what is selected.</summary>
        public event Action Updated;
        /// <summary>A click landed on the world rather than on a panel, whatever it found there.</summary>
        public event Action ClickedWorld;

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
            _details = null;
            if (Entity != null)
            {
                _asking = new CancellationTokenSource();
                AskDetails(pick.Id, _asking.Token);
            }
            Changed?.Invoke();
        }

        /// <summary>The stream leaves out health, needs and much else, so they are asked for while something is selected.</summary>
        async void AskDetails(long id, CancellationToken stop)
        {
            while (!stop.IsCancellationRequested)
            {
                try
                {
                    _details = await client.Api.Entity(id, stop);
                    Updated?.Invoke();
                }
                catch (OperationCanceledException)
                {
                    return;
                }
                catch (HostApiException)
                {
                    // Just died, or the host is away: the stream will tell.
                    if (stop.IsCancellationRequested) return;
                    _details = null;
                }
                try
                {
                    await Awaitable.WaitForSecondsAsync(AskEverySeconds, stop);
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
            if (Fingers.SpeakForMouse || hud.IsTouring)
            {
                _pressedAt = null;
                return;
            }
            if (Mouse.current is not { } mouse || Cursor.lockState == CursorLockMode.Locked) return;
            var at = mouse.position.ReadValue();
            if (mouse.leftButton.wasPressedThisFrame) _pressedAt = view.pixelRect.Contains(at) && !hud.Covers(at) ? at : null;
            if (!mouse.leftButton.wasReleasedThisFrame || _pressedAt is not { } from) return;
            _pressedAt = null;
            if ((at - from).magnitude > DragPixels) return;
            Click(at);
        }

        /// <summary>Selects what is at this place on the world, or nothing.</summary>
        public void Click(Vector2 at, bool byFinger = false)
        {
            Select(PickAt(at, byFinger ? FingerReach * Mathf.Min(view.pixelWidth, view.pixelHeight) : Reach * view.pixelHeight / 1080f));
            ClickedWorld?.Invoke();
        }

        /// <summary>What a click at this place on screen means.</summary>
        Pick PickAt(Vector2 screen, float reach)
        {
            if (landscape.Heights == null) return Pick.None;
            _candidates.Clear();
            foreach (var entity in client.Store.Entities.Values)
                Consider(Pick.Entity(entity.Id), Feet(entity), Figure.HeightOf(entity.Record.Body), entity.IsMover ? 0 : 1);
            foreach (var s in client.Store.Status.Population.Settlements)
                Consider(Pick.Settlement(s.Id), landscape.OnSurface(s.X, s.Y), 4, 2);
            return Picker.Choose(_candidates, screen.x, screen.y, reach, InSight);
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
    }
}
