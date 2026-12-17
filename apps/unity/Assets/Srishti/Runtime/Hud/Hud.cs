using System;
using System.Collections.Generic;
using Srishti.Core.Hud;
using Srishti.Core.Net;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.Net;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// The first on-screen interface: time and connection at the top left, the clock's controls at the
    /// bottom left, the selection at the right. Nothing here changes time itself; it asks the host.
    /// </summary>
    // After the document it fills, and after those who ask TakesKeys: the key that closes the settings is not theirs.
    [DefaultExecutionOrder(100)]
    [RequireComponent(typeof(UIDocument))]
    public sealed class Hud : MonoBehaviour
    {
        const float ProblemSeconds = 8;

        [SerializeField] WorldClient client;
        [SerializeField] Selection selection;
        [SerializeField] CameraRig rig;

        readonly List<(Button Button, double? Speed)> _speeds = new();
        VisualElement _root, _light, _card, _rows, _meters, _settings;
        Label _connection, _world, _date, _pace, _notice, _title, _subtitle, _problem;
        Button _play, _follow;
        TextField _host, _token;
        float _problemUntil;
        bool _asking, _wasFollowing;
        string _tokenShown = "";
        /// <summary>Asked for while the host had yet to answer; only the last one counts.</summary>
        Func<HostApi, Awaitable<RuntimeState>> _next;

        /// <summary>Typing or settings are open, so keys are not meant for the world.</summary>
        public bool TakesKeys => _settings != null && Shown(_settings);

        /// <summary>Whether a panel lies at this place on screen, in pixels from the bottom left.</summary>
        public bool Covers(Vector2 screen)
        {
            if (_root?.panel == null) return false;
            var at = RuntimePanelUtils.ScreenToPanel(_root.panel, new Vector2(screen.x, Screen.height - screen.y));
            return _root.panel.Pick(at) != null;
        }

        /// <summary>The document is not always built yet when this is enabled.</summary>
        bool Bind()
        {
            if (_root != null) return true;
            _root = GetComponent<UIDocument>().rootVisualElement;
            if (_root?.Q("hud") == null)
            {
                _root = null;
                return false;
            }
            _root.pickingMode = PickingMode.Ignore;
            _light = _root.Q("light");
            _connection = _root.Q<Label>("connection");
            _world = _root.Q<Label>("world");
            _date = _root.Q<Label>("date");
            _pace = _root.Q<Label>("pace");
            _notice = _root.Q<Label>("notice");
            _card = _root.Q("card");
            _rows = _root.Q("rows");
            _meters = _root.Q("meters");
            _title = _root.Q<Label>("title");
            _subtitle = _root.Q<Label>("subtitle");
            _problem = _root.Q<Label>("problem");
            _settings = _root.Q("settings");
            _host = _root.Q<TextField>("host");
            _token = _root.Q<TextField>("token");
            _play = _root.Q<Button>("play");
            _follow = _root.Q<Button>("follow");

            _play.clicked += PlayOrPause;
            _follow.clicked += () =>
            {
                if (rig.Following) rig.StopFollowing();
                else rig.Follow();
            };
            _root.Q<Button>("centre").clicked += rig.Centre;
            _root.Q<Button>("close").clicked += () => selection.Select(Pick.None);
            _root.Q<Button>("open-settings").clicked += () =>
            {
                if (Shown(_settings)) Show(_settings, false);
                else OpenSettings();
            };
            _root.Q<Button>("save").clicked += Save;
            _root.Q<Button>("cancel").clicked += () => Show(_settings, false);
            _root.Q<Button>("quit").clicked += Application.Quit;

            var speeds = _root.Q("speeds");
            foreach (var speed in HudText.Speeds) AddSpeed(speeds, HudText.Speed(speed), speed);
            AddSpeed(speeds, "Max", null);

            client.ConnectionChanged += OnConnection;
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += ShowStatus;
            selection.Changed += ShowSelection;
            selection.Updated += ShowSelection;
            OnConnection(client.Connection);
            ShowStatus();
            ShowSelection();
            return true;
        }

        void OnDisable()
        {
            if (_root == null) return;
            client.ConnectionChanged -= OnConnection;
            client.Store.StatusChanged -= OnStatus;
            client.Store.SnapshotApplied -= ShowStatus;
            selection.Changed -= ShowSelection;
            selection.Updated -= ShowSelection;
            _speeds.Clear();
            _root = null;
        }

        void AddSpeed(VisualElement to, string text, double? speed)
        {
            var button = new Button(() => Command(api => speed is double s ? api.Speed(s) : api.MaxSpeed())) { text = text, focusable = false };
            button.AddToClassList("pill");
            to.Add(button);
            _speeds.Add((button, speed));
        }

        void Update()
        {
            if (!Bind()) return;
            if (_problemUntil > 0 && Time.unscaledTime > _problemUntil)
            {
                _problemUntil = 0;
                Show(_problem, false);
            }
            if (rig.Following != _wasFollowing)
            {
                _wasFollowing = rig.Following;
                _follow.text = _wasFollowing ? "Stop following" : "Follow";
            }
            if (Keyboard.current is not { } keys) return;
            if (TakesKeys)
            {
                if (keys.escapeKey.wasPressedThisFrame) Show(_settings, false);
            }
            else if (keys.spaceKey.wasPressedThisFrame && rig.Mode != CameraMode.Fly) PlayOrPause();
        }

        void OnConnection(ConnectionState state)
        {
            _connection.text = HudText.Connection(state);
            _light.EnableInClassList("live", state.Phase == ConnectionPhase.Connected);
            _light.EnableInClassList("lost", state.Phase is ConnectionPhase.Disconnected or ConnectionPhase.Incompatible);
            ShowStatus();
        }

        void OnStatus(WorldStatus before, WorldStatus now) => ShowStatus();

        void ShowStatus()
        {
            var status = client.Store.Status;
            var isLive = status != null && client.Connection.Phase == ConnectionPhase.Connected;
            _play.SetEnabled(isLive);
            foreach (var (button, _) in _speeds) button.SetEnabled(isLive);
            Show(_pace, status != null);
            Show(_notice, !string.IsNullOrEmpty(status?.Notice));
            if (status == null) return;
            _world.text = status.Name;
            _date.text = HudText.Date(status);
            _pace.text = HudText.Pace(status);
            _pace.EnableInClassList("paused", status.Paused);
            _notice.text = status.Notice;
            _play.text = status.Paused ? "Play" : "Pause";
            foreach (var (button, speed) in _speeds)
                button.EnableInClassList("chosen", speed is double s ? HudText.IsSpeed(status, s) : status.MaxSpeed);
        }

        void ShowSelection()
        {
            var status = client.Store.Status;
            InspectorCard card = null;
            if (status != null)
            {
                if (selection.Settlement is { } settlement) card = InspectorCard.Of(settlement, status, client.Store.Describe);
                else if (selection.Record is { } record) card = InspectorCard.Of(record, status, client.Store.Describe);
            }
            Show(_card, card != null);
            if (card == null) return;
            _title.text = card.Title;
            _subtitle.text = card.Subtitle;
            Show(_follow, selection.IsMover);
            _rows.Clear();
            foreach (var row in card.Rows)
            {
                var line = Box("row");
                line.Add(Text(row.Name, "row-name"));
                line.Add(Text(row.Text, "row-text"));
                _rows.Add(line);
            }
            _meters.Clear();
            foreach (var meter in card.Meters)
            {
                var line = Box("meter");
                line.Add(Text(meter.Name, "row-name"));
                var track = Box("meter-track");
                var fill = Box("meter-fill");
                fill.style.width = Length.Percent(Mathf.Clamp01(meter.Value) * 100);
                var trouble = meter.IsNeed ? meter.Value : 1 - meter.Value;
                fill.EnableInClassList("fair", trouble > 0.4f && trouble <= 0.7f);
                fill.EnableInClassList("bad", trouble > 0.7f);
                track.Add(fill);
                line.Add(track);
                line.Add(Text(HudText.Percent(meter.Value), "meter-value"));
                _meters.Add(line);
            }
        }

        static VisualElement Box(string style)
        {
            var box = new VisualElement();
            box.AddToClassList(style);
            return box;
        }

        static Label Text(string text, string style)
        {
            // People's names and reasons are shown as they are, never as markup.
            var label = new Label(text) { enableRichText = false };
            label.AddToClassList(style);
            return label;
        }

        void PlayOrPause()
        {
            if (client.Store.Status is { } status) Command(api => status.Paused ? api.Resume() : api.Pause());
        }

        async void Command(Func<HostApi, Awaitable<RuntimeState>> act)
        {
            if (client.Api == null || client.Connection.Phase != ConnectionPhase.Connected) return;
            if (_asking)
            {
                _next = act;
                return;
            }
            _asking = true;
            var asked = client.Api;
            try
            {
                var now = await act(asked);
                if (_root == null) return;
                Show(_problem, false);
                // A busy host is slow to send its next status, but has just said what that will be.
                if (asked == client.Api && client.Store.Status is { } status)
                {
                    (status.Paused, status.Speed, status.MaxSpeed) = (now.Paused, now.Speed, now.MaxSpeed);
                    ShowStatus();
                }
            }
            catch (HostApiException e)
            {
                if (_root == null || asked != client.Api) return;
                _next = null;
                if (e.Status == 401)
                {
                    OpenSettings();
                    Complain(string.IsNullOrEmpty(client.Api.AdminToken) ? "This host needs its admin token: enter it in Settings." : "The host did not accept the admin token.");
                    _token.Focus();
                }
                else Complain($"The host did not do it: {e.Message}");
            }
            finally
            {
                _asking = false;
                var next = _next;
                _next = null;
                if (next != null && _root != null) Command(next);
            }
        }

        void Complain(string problem)
        {
            _problem.text = problem;
            Show(_problem, true);
            _problemUntil = Time.unscaledTime + ProblemSeconds;
        }

        void OpenSettings()
        {
            _host.SetValueWithoutNotify(client.Address ?? "");
            _tokenShown = client.Api?.AdminToken ?? "";
            _token.SetValueWithoutNotify(_tokenShown);
            Show(_settings, true);
        }

        void Save()
        {
            if (!HostAddress.TryParse(_host.value, out var host))
            {
                Complain($"“{_host.value}” is not a host address. It looks like {HostAddress.Default}.");
                return;
            }
            var moves = !HostAddress.TryParse(client.Address, out var old) || old.Http != host.Http;
            // The token shown was the old host's; another host only gets one that was typed for it.
            if (!moves || _token.value != _tokenShown) SavedHost.SetToken(host, _token.value);
            if (moves)
            {
                SavedHost.Address = _host.value;
                selection.Select(Pick.None);
                client.Connect(_host.value);
            }
            else client.Api.AdminToken = SavedHost.Token(host);
            _token.SetValueWithoutNotify("");
            Show(_problem, false);
            Show(_settings, false);
        }

        static bool Shown(VisualElement element) => !element.ClassListContains("hidden");
        static void Show(VisualElement element, bool visible) => element.EnableInClassList("hidden", !visible);
    }
}
