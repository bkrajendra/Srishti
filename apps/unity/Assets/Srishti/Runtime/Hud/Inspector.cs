using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Core.World;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The card at the right about what is selected, with tabs for people and settlements.</summary>
    public sealed class Inspector
    {
        readonly WorldClient _client;
        readonly Selection _selection;
        readonly VisualElement _card, _tabs, _calls;
        readonly Label _title, _id, _subtitle;
        readonly Icon _icon;
        readonly ScrollView _page;
        readonly BlockList _blocks;
        readonly CallLog _log;
        readonly InspectorContext _around;
        readonly List<(InspectorTab Tab, Button Button)> _buttons = new();
        /// <summary>Kept from one selection to the next, so people can be compared.</summary>
        InspectorTab _tab;
        Pick _shown = Pick.None;

        /// <param name="go">Called when something that leads somewhere is clicked.</param>
        public Inspector(VisualElement root, WorldClient client, Selection selection, Action<Link> go)
        {
            (_client, _selection) = (client, selection);
            _card = root.Q("card");
            _icon = _card.Q<Icon>("card-icon");
            _title = _card.Q<Label>("title");
            _id = _card.Q<Label>("card-id");
            _subtitle = _card.Q<Label>("subtitle");
            _tabs = _card.Q("card-tabs");
            _page = _card.Q<ScrollView>("card-page");
            _blocks = new BlockList(_card.Q("card-blocks"), go);
            _calls = _card.Q("card-calls");
            _log = new CallLog(_calls, client);
            _title.enableRichText = false;
            _card.Q<Button>("close").clicked += () => selection.Select(Pick.None);
            _around = new InspectorContext { Who = client.Store.Describe, IsHere = client.Store.Entities.ContainsKey, Buildings = Buildings, SleepersIn = client.Tracks.Beds.In };
        }

        IEnumerable<EntityRecord> Buildings()
        {
            foreach (var entity in _client.Store.Entities.Values)
                if (entity.Record.Body is StructureBody)
                    yield return entity.Record;
        }

        /// <summary>Changes the model a person thinks with, on the Mind tab.</summary>
        public AdminForms Forms { get; set; }

        public void Refresh()
        {
            var card = Read();
            Parts.Show(_card, card != null);
            if (card == null)
            {
                _shown = Pick.None;
                _log.Close();
                Forms?.ShowModel(false);
                return;
            }
            _icon.Glyph = card.Icon;
            _title.text = card.Title;
            _subtitle.text = card.Subtitle;
            var current = _selection.Current;
            _id.text = current.Kind == PickKind.Entity ? $"#{current.Id}" : "";
            ShowTabs(card);
            _blocks.Show(card.Blocks);
            var isMind = card.Tab == InspectorTab.Mind;
            Parts.Show(_calls, isMind);
            Forms?.ShowModel(isMind && current.Kind == PickKind.Entity);
            if (isMind) _log.Open(current.Id);
            else _log.Close();
            if (current.Equals(_shown)) return;
            _shown = current;
            _page.scrollOffset = Vector2.zero;
        }

        InspectorCard Read()
        {
            _around.Status = _client.Store.Status;
            _around.CanChooseModel = Forms?.CanChooseModel ?? false;
            if (_around.Status == null) return null;
            if (_selection.Current.Kind == PickKind.Settlement) return InspectorCard.Of(_selection.Settlement, _around, _tab);
            return _selection.Record is { } record ? InspectorCard.Of(record, _around, _tab) : null;
        }

        void ShowTabs(InspectorCard card)
        {
            Parts.Show(_tabs, card.Tabs.Count > 0);
            if (!_buttons.Select(b => b.Tab).SequenceEqual(card.Tabs))
            {
                _tabs.Clear();
                _buttons.Clear();
                foreach (var tab in card.Tabs)
                    _buttons.Add((tab, Parts.Pill(_tabs, tab.ToString(), () =>
                    {
                        _tab = tab;
                        _page.scrollOffset = Vector2.zero;
                        Refresh();
                    })));
            }
            foreach (var (tab, button) in _buttons) button.EnableInClassList("chosen", tab == card.Tab);
        }

        public void Update() => _log.Update();

        public void Dispose() => _log.Close();
    }
}
