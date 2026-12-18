using System;
using System.Collections.Generic;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// Live notices over the world, as in the web observer (apps/web/src/ui/Notices.tsx): toasts at the
    /// bottom left, the newest lowest, and a banner in the middle for world milestones. A click on one
    /// goes to what it is about.
    /// </summary>
    public sealed class Notices
    {
        const string ShownKey = "srishti.notices.shown";

        readonly WorldClient _client;
        readonly VisualElement _toasts, _bannerPlace;
        readonly System.Action<Link> _go;
        readonly NoticeBoard _board = new();
        readonly Dictionary<Notice, VisualElement> _drawn = new();
        int _version = -1;

        public Notices(VisualElement root, WorldClient client, System.Action<Link> go)
        {
            (_client, _go) = (client, go);
            _toasts = root.Q("toasts");
            _bannerPlace = root.Q("banner-place");
            var shown = PlayerPrefs.GetInt(ShownKey, 3);
            _board.MostShown = System.Array.IndexOf(NoticeBoard.ShownChoices, shown) >= 0 ? shown : 3;
            client.Store.EventReceived += OnEvent;
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += OnSnapshot;
        }

        public int MostShown => _board.MostShown;

        public void Choose(int shown)
        {
            _board.MostShown = shown;
            PlayerPrefs.SetInt(ShownKey, shown);
            PlayerPrefs.Save();
        }

        /// <summary>For trying the look without waiting for the world.</summary>
        public void Announce(Alert alert) => Put(alert);

        public void Dispose()
        {
            _client.Store.EventReceived -= OnEvent;
            _client.Store.StatusChanged -= OnStatus;
            _client.Store.SnapshotApplied -= OnSnapshot;
        }

        void OnEvent(HistoryEvent e)
        {
            if (!Narrator.IsNotable(e)) return;
            if (Alerts.Classify(e, Narrator.Tell(e, _client.Store.Describe)) is { } alert) Put(alert);
        }

        void OnStatus(WorldStatus before, WorldStatus now)
        {
            foreach (var alert in Alerts.FromClock(before, now)) Put(alert);
        }

        /// <summary>A notice that went up from live news, for its sound.</summary>
        public event Action<Alert> Announced;

        void Put(Alert alert)
        {
            if (_board.Announce(alert)) Announced?.Invoke(alert);
        }

        /// <summary>After a reconnect, or in another world, old news would only mislead.</summary>
        void OnSnapshot() => _board.Clear();

        public void Update()
        {
            _board.Advance(Time.unscaledDeltaTime);
            if (_board.Version == _version) return;
            _version = _board.Version;
            Draw();
        }

        void Draw()
        {
            var wanted = new HashSet<Notice>(_board.Toasts);
            if (_board.Banner is { } banner) wanted.Add(banner);
            foreach (var (notice, element) in new List<KeyValuePair<Notice, VisualElement>>(_drawn))
                if (!wanted.Contains(notice))
                {
                    element.RemoveFromHierarchy();
                    _drawn.Remove(notice);
                }
            // In order, oldest at the top.
            foreach (var toast in _board.Toasts)
            {
                if (!_drawn.TryGetValue(toast, out var element)) _drawn[toast] = element = Toast(toast);
                element.BringToFront();
            }
            if (_board.Banner is { } shown && !_drawn.ContainsKey(shown)) _drawn[shown] = Banner(shown);
        }

        VisualElement Toast(Notice notice)
        {
            var toast = Parts.Box(_toasts, "panel");
            toast.AddToClassList("toast");
            toast.AddToClassList("toast-" + notice.Alert.Kind.ToString().ToLowerInvariant());
            var icon = new Icon(Glyph(notice.Alert.Kind));
            icon.AddToClassList("toast-icon");
            toast.Add(icon);
            Parts.Text(toast, "toast-text", notice.Alert.Text);
            var close = new Button(() => _board.Dismiss(notice)) { focusable = false, tooltip = "Dismiss" };
            close.AddToClassList("toast-close");
            close.Add(new Icon("close"));
            // The close button is not a click on the notice.
            close.RegisterCallback<ClickEvent>(e => e.StopPropagation());
            toast.Add(close);
            Wire(toast, notice);
            return toast;
        }

        VisualElement Banner(Notice notice)
        {
            var banner = Parts.Box(_bannerPlace, "panel");
            banner.AddToClassList("banner");
            Parts.Text(banner, "banner-title", (notice.Alert.Title ?? "Milestone").ToUpperInvariant());
            Parts.Text(banner, "banner-text", notice.Alert.Text);
            Wire(banner, notice);
            banner.RegisterCallback<ClickEvent>(_ => _board.Dismiss(notice));
            return banner;
        }

        void Wire(VisualElement element, Notice notice)
        {
            element.RegisterCallback<PointerEnterEvent>(_ => _board.Hold(notice, true));
            element.RegisterCallback<PointerLeaveEvent>(_ => _board.Hold(notice, false));
            if (notice.Alert.Subject is not long subject) return;
            element.AddToClassList("leads");
            element.tooltip = "Go there";
            element.RegisterCallback<ClickEvent>(_ =>
            {
                // Someone who has died since is no longer there to look at.
                if (_client.Store.Entities.ContainsKey(subject)) _go(new Link(Pick.Entity(subject)));
            });
        }

        static string Glyph(AlertKind kind) => kind switch
        {
            AlertKind.Dawn => "sun",
            AlertKind.Night => "moon",
            AlertKind.Season => "leaf",
            AlertKind.Achievement => "star",
            AlertKind.Loss => "candle",
            AlertKind.Milestone => "sparkle",
            _ => "scroll",
        };
    }
}
