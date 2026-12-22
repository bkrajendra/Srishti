using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using Srishti.Core.Hud;
using Srishti.Core.Net;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.Net;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The rail at the left and the panel that opens beside it, one at a time.</summary>
    public sealed class Flyout
    {
        const int LiveEvents = 30, ChroniclePage = 100;
        const float AskChronicleEvery = 10;

        readonly WorldClient _client;
        readonly Selection _selection;
        readonly Action<Link> _go;
        readonly VisualElement _root, _history, _people, _calls, _settings;
        readonly ScrollView _page;
        readonly Icon _icon;
        readonly Label _title;
        readonly TextField _search;
        readonly ListView _names;
        readonly Button _live, _chronicle, _older;
        readonly BlockList _blocks, _keys;
        readonly CallLog _log;
        readonly Dictionary<PanelId, Button> _rail = new();
        readonly List<(long Id, string Name)> _folk = new();
        readonly List<int> _pairs = new();
        /// <summary>Newest first.</summary>
        readonly List<HistoryEvent> _events = new();
        List<HistoryEvent> _remembered;
        CancellationTokenSource _askingChronicle;
        bool _showsChronicle;
        int _chronicleShown = ChroniclePage;
        float _askChronicleAt;
        string _worldId;

        public PanelId Open { get; private set; }
        /// <summary>Told which panel opened, or None.</summary>
        public event Action<PanelId> Opened;

        /// <param name="go">Follows a link to another panel or into the world.</param>
        public Flyout(VisualElement hud, WorldClient client, Selection selection, Action<Link> go)
        {
            (_client, _selection, _go) = (client, selection, go);
            _root = hud.Q("flyout");
            _page = _root.Q<ScrollView>("page");
            _icon = _root.Q<Icon>("flyout-icon");
            _title = _root.Q<Label>("flyout-title");
            _root.Q<Button>("flyout-close").clicked += () => Show(PanelId.None);
            _history = _root.Q("history-tabs");
            _people = _root.Q("people");
            _calls = _root.Q("calls");
            _settings = _root.Q("settings");
            _blocks = new BlockList(_root.Q("blocks"), go);
            _log = new CallLog(_calls, client);

            var rail = hud.Q("rail");
            for (var panel = PanelId.Overview; panel <= PanelId.Settings; panel++)
            {
                var id = panel;
                var button = new Button(() => Toggle(id)) { name = $"rail-{id}".ToLowerInvariant(), focusable = false, tooltip = $"{WorldPanels.Title(id)} ({(int)id})" };
                button.AddToClassList("round");
                button.Add(new Icon(WorldPanels.Icon(id)));
                rail.Add(button);
                _rail[id] = button;
            }

            _live = Parts.Pill(_history, "Live events", () => ShowHistory(false));
            _chronicle = Parts.Pill(_history, "Chronicle", () => ShowHistory(true));
            _older = _root.Q<Button>("older");
            _older.clicked += () =>
            {
                _chronicleShown += ChroniclePage;
                Refresh();
            };
            _keys = new BlockList(_root.Q("keys"), go);

            _search = _root.Q<TextField>("search");
            _search.textEdition.placeholder = "Search by name";
            _search.RegisterValueChangedCallback(_ => ShowPeople());
            _names = _root.Q<ListView>("names");
            _names.selectionType = SelectionType.None;
            _names.itemsSource = _pairs;
            _names.makeItem = MakePair;
            _names.bindItem = BindPair;

            client.Store.EventReceived += OnEvent;
            client.Store.SnapshotApplied += OnSnapshot;
            foreach (var e in client.Store.RecentEvents) OnEvent(e);
            _worldId = client.Store.WorldId;
            Show(PanelId.None);
        }

        public void Dispose()
        {
            _client.Store.EventReceived -= OnEvent;
            _client.Store.SnapshotApplied -= OnSnapshot;
            _log.Close();
            _askingChronicle?.Cancel();
        }

        /// <param name="canRun">The viewer may run the world's clock.</param>
        public void ShowKeys(bool canRun) => _keys.Show(WorldPanels.Keys(canExit: !WebPage.IsOne, canRun));

        public void Toggle(PanelId panel) => Show(Open == panel ? PanelId.None : panel);

        public void Show(PanelId panel)
        {
            Open = panel;
            foreach (var (id, button) in _rail) button.EnableInClassList("chosen", id == panel);
            Parts.Show(_root, panel != PanelId.None);
            if (panel == PanelId.Minds) _log.Open(null);
            else _log.Close();
            if (panel != PanelId.None)
            {
                _icon.Glyph = WorldPanels.Icon(panel);
                _title.text = WorldPanels.Title(panel);
                _page.scrollOffset = Vector2.zero;
                _root.EnableInClassList("tall", panel == PanelId.People);
                Parts.Show(_history, panel == PanelId.History);
                Parts.Show(_people, panel == PanelId.People);
                Parts.Show(_calls, panel == PanelId.Minds);
                Parts.Show(_settings, panel == PanelId.Settings);
                _askChronicleAt = 0;
                Refresh();
            }
            Opened?.Invoke(panel);
        }

        /// <summary>Fills the open panel with what is known now.</summary>
        public void Refresh()
        {
            if (Open == PanelId.None) return;
            var status = _client.Store.Status;
            Parts.Show(_older, false);
            if (Open == PanelId.Settings || status == null)
            {
                _blocks.Show(status == null && Open != PanelId.Settings ? new[] { Block.Note("No world yet.") } : Array.Empty<Block>());
                return;
            }
            if (Open == PanelId.People) ShowPeople();
            _blocks.Show(Open switch
            {
                PanelId.Overview => WorldPanels.Overview(status),
                PanelId.People => WorldPanels.People(status),
                PanelId.Settlements => WorldPanels.Settlements(status, _selection.Current),
                PanelId.Nature => WorldPanels.Nature(status),
                PanelId.Minds => WorldPanels.Minds(status),
                _ => History(status),
            });
        }

        public void Update()
        {
            if (Open == PanelId.Minds) _log.Update();
            if (Open == PanelId.History && _showsChronicle && Time.unscaledTime > _askChronicleAt) AskChronicle();
        }

        void OnSnapshot()
        {
            if (_client.Store.WorldId != _worldId)
            {
                _worldId = _client.Store.WorldId;
                _events.Clear();
                _remembered = null;
            }
            Refresh();
        }

        void OnEvent(HistoryEvent happened)
        {
            if (!Narrator.IsNotable(happened)) return;
            _events.Insert(0, happened);
            if (_events.Count > LiveEvents) _events.RemoveAt(LiveEvents);
            if (Open == PanelId.History && !_showsChronicle) Refresh();
        }

        void ShowHistory(bool chronicle)
        {
            _showsChronicle = chronicle;
            _chronicleShown = ChroniclePage;
            _askChronicleAt = 0;
            _page.scrollOffset = Vector2.zero;
            Refresh();
        }

        List<Block> History(WorldStatus status)
        {
            _live.EnableInClassList("chosen", !_showsChronicle);
            _chronicle.EnableInClassList("chosen", _showsChronicle);
            if (!_showsChronicle) return WorldPanels.Events(_events, status, _client.Store.Describe, "Nothing of note since you came.");
            if (_remembered == null) return new List<Block> { Block.Note("Loading…") };
            Parts.Show(_older, _remembered.Count > _chronicleShown);
            return WorldPanels.Events(_remembered.Take(_chronicleShown), status, _client.Store.Describe, "Nothing is remembered yet.");
        }

        async void AskChronicle()
        {
            _askChronicleAt = Time.unscaledTime + AskChronicleEvery;
            if (_client.Api is not { } api) return;
            _askingChronicle?.Cancel();
            var asking = _askingChronicle = new CancellationTokenSource();
            try
            {
                var all = await api.Chronicle(asking.Token);
                if (asking.IsCancellationRequested || api != _client.Api) return;
                all.Reverse();
                _remembered = all;
                Refresh();
            }
            catch (OperationCanceledException) { }
            catch (HostApiException)
            {
                // The connection chip tells when the host is away; this asks again by itself.
            }
        }

        void ShowPeople()
        {
            var sought = _search.value?.Trim() ?? "";
            _folk.Clear();
            foreach (var entity in _client.Store.Entities.Values)
                if (entity.Record.Body is HumanBody body && body.Name.Contains(sought, StringComparison.OrdinalIgnoreCase)) _folk.Add((entity.Id, body.Name));
            _folk.Sort((a, b) => string.Compare(a.Name, b.Name, StringComparison.OrdinalIgnoreCase) is var order && order != 0 ? order : a.Id.CompareTo(b.Id));
            _pairs.Clear();
            for (var i = 0; i < _folk.Count; i += 2) _pairs.Add(i);
            _names.RefreshItems();
            Parts.Show(_root.Q("nobody"), _folk.Count == 0);
        }

        VisualElement MakePair()
        {
            var row = new VisualElement();
            row.AddToClassList("pair");
            for (var i = 0; i < 2; i++)
            {
                var button = new Button { focusable = false, enableRichText = false };
                button.AddToClassList("pill");
                button.AddToClassList("person");
                button.clicked += () =>
                {
                    if (button.userData is long id) _go(new Link(Pick.Entity(id)));
                };
                row.Add(button);
            }
            return row;
        }

        void BindPair(VisualElement row, int index)
        {
            for (var i = 0; i < 2; i++)
            {
                var button = (Button)row[i];
                var at = _pairs[index] + i;
                button.style.visibility = at < _folk.Count ? StyleKeyword.Null : Visibility.Hidden;
                if (at >= _folk.Count) continue;
                button.text = _folk[at].Name;
                button.userData = _folk[at].Id;
                button.EnableInClassList("chosen", _selection.Current.Equals(Pick.Entity(_folk[at].Id)));
            }
        }
    }
}
