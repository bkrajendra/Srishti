using System;
using System.Collections.Generic;
using System.Threading;
using Srishti.Core.Hud;
using Srishti.Core.Protocol;
using Srishti.Runtime.Net;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The log of model calls, of one person or of the whole world: newest first, 20 at a time, each opening to all the host kept of it.</summary>
    public sealed class CallLog
    {
        const int PageSize = 20;
        const float AskEverySeconds = 10;

        static readonly (string Text, string Outcome)[] Filters =
        {
            ("All", null), ("Accepted", "accepted"), ("Rejected", "rejected"), ("Unreadable", "unparsable"), ("Timeout", "timeout"), ("Error", "error"), ("Skipped", "skipped"),
        };

        readonly WorldClient _client;
        readonly Label _total;
        readonly VisualElement _list;
        readonly Button _older;
        readonly List<Button> _filters = new();
        readonly List<LlmCall> _calls = new();
        long? _person, _before, _open;
        string _outcome;
        CancellationTokenSource _asking;
        float _askAt;

        public CallLog(VisualElement into, WorldClient client)
        {
            _client = client;
            Parts.Text(into, "heading", "Model calls");
            var filters = Parts.Box(into, "chips");
            foreach (var (text, outcome) in Filters)
                _filters.Add(Parts.Pill(filters, text, () =>
                {
                    _outcome = outcome;
                    Restart();
                }));
            _total = Parts.Text(into, "note");
            _list = Parts.Box(into, "calls");
            _older = Parts.Pill(into, "Older calls", () => Ask(_before));
        }

        /// <param name="person">Null for everyone's.</param>
        public void Open(long? person)
        {
            if (_asking != null && person == _person) return;
            (_person, _outcome) = (person, null);
            Restart();
        }

        public void Close()
        {
            _asking?.Cancel();
            _asking = null;
        }

        /// <summary>Asks for newer calls now and then while open.</summary>
        public void Update()
        {
            // With older pages or a call open, the reader would lose their place.
            if (_asking != null && Time.unscaledTime > _askAt && _calls.Count <= PageSize && _open == null) Ask(null);
        }

        void Restart()
        {
            Close();
            _asking = new CancellationTokenSource();
            _calls.Clear();
            _list.Clear();
            _open = null;
            _total.text = "Loading…";
            Parts.Show(_older, false);
            for (var i = 0; i < Filters.Length; i++) _filters[i].EnableInClassList("chosen", Filters[i].Outcome == _outcome);
            Ask(null);
        }

        async void Ask(long? before)
        {
            _askAt = Time.unscaledTime + AskEverySeconds;
            if (_client.Api == null || _asking == null) return;
            var stop = _asking.Token;
            _older.SetEnabled(false);
            try
            {
                var page = await _client.Api.LlmCalls(_person, _outcome, before, PageSize, stop);
                if (stop.IsCancellationRequested) return;
                var isNews = before != null || _calls.Count == 0 || page.Calls.Count > 0 && page.Calls[0].Id != _calls[0].Id;
                if (before == null) _calls.Clear();
                _calls.AddRange(page.Calls);
                _before = page.NextBefore;
                if (isNews) Show();
                else _total.text = CallText.Total(_calls);
            }
            catch (OperationCanceledException)
            {
                return;
            }
            catch (HostApiException e)
            {
                if (stop.IsCancellationRequested) return;
                _total.text = $"Could not load the calls: {e.Message}";
            }
            _older.SetEnabled(true);
        }

        void Show()
        {
            _list.Clear();
            _total.text = _calls.Count == 0 ? "No calls recorded" + (_outcome == null ? "." : " with this outcome.") : CallText.Total(_calls);
            Parts.Show(_older, _before != null);
            if (_client.Store.Status is not { } status) return;
            foreach (var call in _calls)
            {
                var item = Parts.Box(_list, "call");
                var button = new Button { focusable = false };
                button.AddToClassList("block-item");
                button.AddToClassList("leads");
                item.Add(button);
                Parts.Text(button, "item-text", CallText.Line(call, status, _person == null ? _client.Store.Describe : null));
                var summary = CallText.Summary(call, _client.Store.Describe);
                var said = Parts.Text(button, "item-title", summary.Length > 0 ? $"{HudText.Capital(HudText.Words(call.Outcome))}: {summary}" : HudText.Capital(HudText.Words(call.Outcome)));
                if (CallText.ToneOf(call.Outcome) is var tone && tone != Tone.Plain) said.AddToClassList(tone.ToString().ToLowerInvariant());
                VisualElement more = null;
                button.clicked += () =>
                {
                    if (more != null)
                    {
                        more.RemoveFromHierarchy();
                        more = null;
                        if (_open == call.Id) _open = null;
                        return;
                    }
                    more = Parts.Box(item, "call-more");
                    _open = call.Id;
                    ShowDetails(call.Id, more);
                };
            }
        }

        async void ShowDetails(long id, VisualElement into)
        {
            var blocks = new BlockList(into, _ => { });
            blocks.Show(new[] { Block.Note("Loading…") });
            try
            {
                var call = await _client.Api.LlmCall(id, _asking.Token);
                blocks.Show(CallText.Details(call));
            }
            catch (OperationCanceledException) { }
            catch (HostApiException e)
            {
                blocks.Show(new[] { Block.Note($"Could not load this call: {e.Message}", Tone.Bad) });
            }
        }
    }
}
