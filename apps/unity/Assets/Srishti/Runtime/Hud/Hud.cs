using System;
using System.Collections.Generic;
using Srishti.Core.Hud;
using Srishti.Core.Net;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.Audio;
using Srishti.Runtime.Net;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// The on-screen interface, laid out as in the web observer (apps/web/src/ui/shell): the world and the
    /// host along the top, a rail of panels at the left, the clock's controls at the bottom left, the
    /// selection at the right. Nothing here changes the world itself; it asks the host.
    /// </summary>
    // After the document it fills, and after those who ask TakesKeys: the key that ends typing is not theirs.
    [DefaultExecutionOrder(100)]
    [RequireComponent(typeof(UIDocument))]
    public sealed class Hud : MonoBehaviour
    {
        const float MessageSeconds = 8;
        const long TicksPerStep = 60;

        [SerializeField] WorldClient client;
        [SerializeField] Selection selection;
        [SerializeField] CameraRig rig;

        readonly List<(Button Button, double? Speed)> _speeds = new();
        readonly List<Button> _idleChoices = new();
        VisualElement _root, _hud, _light, _more;
        Label _connection, _viewers, _world, _date, _pace, _notice, _message, _minds, _spend, _storage;
        /// <summary>The speed asked for, until the host answers; at high speed that can take seconds.</summary>
        Button _asked;
        Button _play, _step, _store, _follow, _centre, _fade;
        Icon _sky, _playIcon;
        TextField _host;
        BlockList _finePrint;
        Flyout _flyout;
        Inspector _inspector;
        Notices _notices;
        Sound _sound;
        SoundSettings _soundSettings;
        AdminForms _forms;
        AdminSignIn _signIn;
        Backdrop _backdrop;
        const string BlurKey = "srishti.blur";
        Minimap _minimap;
        readonly List<Button> _shownChoices = new();
        Fader _fader;
        Loader _loader;
        ExitPrompt _exit;
        KeysCard _keys;
        TourScreen _tour;
        Tips _tips;
        VisualElement _card;
        PanelSettings _panel;
        ScreenFit _fit;
        float _messageUntil;
        bool _asking;
        /// <summary>Asked for while the host had yet to answer; only the last one counts.</summary>
        Func<HostApi, Awaitable<RuntimeState>> _next;

        /// <summary>The viewer is typing, so keys are not meant for the world.</summary>
        public bool TakesKeys => Typing || _exit is { IsOpen: true } || _loader is { IsUp: true };

        /// <summary>The camera is on the drone tour, where a click selects nothing.</summary>
        public bool IsTouring => rig.IsTouring;

        bool Typing => MenuOpen || Focused is { } focused && (focused is TextField || focused.GetFirstAncestorOfType<TextField>() != null);

        /// <summary>A drop-down list is open; it takes the arrows, Enter and Escape for itself.</summary>
        bool MenuOpen
        {
            get
            {
                // The list hangs at the top of the panel, not inside the field that opened it.
                if (_root?.panel?.visualTree is not { } top) return false;
                foreach (var child in top.Children())
                {
                    if (child.ClassListContains(GenericDropdownMenu.ussClassName)) return true;
                    foreach (var inner in child.Children())
                        if (inner.ClassListContains(GenericDropdownMenu.ussClassName)) return true;
                }
                return false;
            }
        }

        VisualElement Focused => _root?.panel?.focusController.focusedElement as VisualElement;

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
            _hud = _root?.Q("hud");
            if (_hud == null)
            {
                _root = null;
                return false;
            }
            // Unity's newer text generator (6000.7) sometimes starts with every letter invisible when the
            // processor is busy, which it is while a world loads. All text inherits this.
            _root.style.unityTextGenerator = TextGeneratorType.Standard;
            _root.pickingMode = PickingMode.Ignore;
            FindParts();
            _finePrint = new BlockList(_more.Q("fine-print"), _ => { });
            _tips = new Tips(_root, _root.Q<Label>("tip"));
            _fader = new Fader();
            _fader.Add(_root.Q("world-bar"));
            _fader.Add(_root.Q("host-bar"));
            _fader.Add(_root.Q("rail"));
            _fader.Add(_root.Q("foot"));
            _fader.Add(_root.Q("flyout"), stays: true);
            _fader.Add(_more, stays: true);
            _fader.Add(_root.Q("card"), stays: true);
            _fader.Add(_root.Q("minimap"));
            WireControls();
            WireSettings();
            _inspector = new Inspector(_hud, client, selection, Go);
            _notices = new Notices(_hud, client, Go);
            _sound = new Sound(client, rig.View, FindAnyObjectByType<LandscapeView>());
            _notices.Announced += _sound.Play;
            _soundSettings = new SoundSettings(_root, _sound);
            _minimap = new Minimap(_hud, client, FindAnyObjectByType<LandscapeView>(), selection, rig, FindAnyObjectByType<SettlementView>());
            foreach (var shown in NoticeBoard.ShownChoices)
                _shownChoices.Add(Parts.Pill(_root.Q("notices-shown"), shown == 0 ? "Off" : $"{shown}", () => ChooseShown(shown)));
            ChooseShown(_notices.MostShown);
            _flyout = new Flyout(_hud, client, selection, Go);
            _flyout.Opened += panel =>
            {
                if (panel == PanelId.Settings) FillSettings();
                else if (Typing && panel == PanelId.None) Focused.Blur();
                _forms.Refresh();
                _root.Q("toasts").EnableInClassList("beside-flyout", panel != PanelId.None);
                _hud.EnableInClassList("flyout-open", panel != PanelId.None);
            };
            _panel = GetComponent<UIDocument>().panelSettings;
            _fit = default;
            LendStyles();
            _exit = new ExitPrompt(_hud);
            _keys = new KeysCard(_hud, _root.Q<Button>("help"), WebPage.IsOne);
            _tour = new TourScreen(_hud, rig);
            _root.Q<Button>("exit").clicked += _exit.Open;
            _root.Q<Button>("quit").clicked += _exit.Open;
            if (WebPage.IsOne)
            {
                // A page is left by closing its tab.
                foreach (var name in new[] { "exit", "quit", "loader-exit" }) Parts.Show(_root.Q(name), false);
            }
            _loader = new Loader(_hud, client, rig, () =>
            {
                _flyout.Show(PanelId.Settings);
                _host.Focus();
            }, () => _flyout.Open == PanelId.Settings, _exit.Open);
            _forms = new AdminForms(_hud, client, _flyout, selection, Go);
            _inspector.Forms = _forms;
            _signIn = new AdminSignIn(_hud, client.Admin, text => Say(text));

            client.Admin.Changed += OnAccess;
            client.ConnectionChanged += OnConnection;
            client.Store.StatusChanged += OnStatus;
            client.Store.SnapshotApplied += ShowStatus;
            selection.Changed += OnSelected;
            selection.Updated += _inspector.Refresh;
            selection.ClickedWorld += OnClickedWorld;
            OnAccess();
            OnConnection(client.Connection);
            OnSelected();
            return true;
        }

        void FindParts()
        {
            _light = _root.Q("light");
            _connection = _root.Q<Label>("connection");
            _viewers = _root.Q<Label>("viewers");
            _world = _root.Q<Label>("world");
            _sky = _root.Q<Icon>("sky");
            _date = _root.Q<Label>("date");
            _pace = _root.Q<Label>("pace");
            _minds = _root.Q<Label>("minds");
            _spend = _root.Q<Label>("spend");
            _storage = _root.Q<Label>("storage");
            _more = _root.Q("more");
            _card = _root.Q("card");
            _notice = _root.Q<Label>("notice");
            _message = _root.Q<Label>("message");
            _host = _root.Q<TextField>("host");
            _play = _root.Q<Button>("play");
            _playIcon = _play.Q<Icon>();
            _step = _root.Q<Button>("step");
            _store = _root.Q<Button>("store");
            _follow = _root.Q<Button>("follow");
            _centre = _root.Q<Button>("centre");
            _fade = _root.Q<Button>("fade");
        }

        void WireControls()
        {
            _play.clicked += PlayOrPause;
            _step.clicked += () => Command(api => api.Step(TicksPerStep));
            _store.clicked += () => Command(api => api.Checkpoint(), "The host is saving the world.");
            _follow.clicked += () =>
            {
                if (rig.Following) rig.StopFollowing();
                else rig.Follow();
            };
            _centre.clicked += rig.Centre;
            _root.Q<Button>("whole-world").clicked += rig.WholeWorld;
            _fade.clicked += () => ChooseFade(!_fader.IsOn, _fader.IdleSeconds);
            _root.Q<Button>("open-more").clicked += () =>
            {
                Parts.Show(_more, !Parts.Shown(_more));
                ShowStatus();
            };
            var speeds = _root.Q("speeds");
            foreach (var speed in HudText.Speeds) AddSpeed(speeds, HudText.Speed(speed), speed);
            AddSpeed(speeds, "Max", null);
        }

        void WireSettings()
        {
            _root.Q<Button>("settings-fade").clicked += () => ChooseFade(!_fader.IsOn, _fader.IdleSeconds);
            _root.Q<Button>("save").clicked += Save;
            foreach (var seconds in Fader.IdleChoices) _idleChoices.Add(Parts.Pill(_root.Q("idle"), $"{seconds} s", () => ChooseFade(true, seconds)));
            ChooseFade(_fader.IsOn, _fader.IdleSeconds);
            _backdrop = new Backdrop(_root, _hud, rig.View);
            _root.Q<Button>("settings-blur").clicked += () => ChooseBlur(!_backdrop.IsOn);
            _root.Q<Button>("settings-names").clicked += () => ChooseNames(!SettlementView.ShowsAllNames);
            ChooseNames(SettlementView.ShowsAllNames);
            Parts.Show(_root.Q("blur-setting"), _backdrop.CanBlur);
            // Medium, the 60 fps tier on a GTX 1050 Ti, has no room for it in busy views; High has.
            ChooseBlur(PlayerPrefs.GetInt(BlurKey, QualitySettings.GetQualityLevel() > 0 ? 1 : 0) == 1, save: false);
        }

        void OnDisable()
        {
            if (_root == null) return;
            client.Admin.Changed -= OnAccess;
            client.ConnectionChanged -= OnConnection;
            client.Store.StatusChanged -= OnStatus;
            client.Store.SnapshotApplied -= ShowStatus;
            selection.Changed -= OnSelected;
            selection.Updated -= _inspector.Refresh;
            selection.ClickedWorld -= OnClickedWorld;
            // It is an asset, which would keep the change in the Editor.
            _panel.scale = 1;
            _loader.Dispose();
            _flyout.Dispose();
            _inspector.Dispose();
            _backdrop.Dispose();
            _notices.Announced -= _sound.Play;
            _notices.Dispose();
            _sound.Dispose();
            _minimap.Dispose();
            _shownChoices.Clear();
            _speeds.Clear();
            _idleChoices.Clear();
            _root = null;
        }

        void AddSpeed(VisualElement to, string text, double? speed)
        {
            Button button = null;
            button = Parts.Pill(to, text, () =>
            {
                Ask(button);
                Command(api => speed is double s ? api.Speed(s) : api.MaxSpeed());
            });
            _speeds.Add((button, speed));
        }

        void Ask(Button asked)
        {
            _asked?.RemoveFromClassList("asked");
            _asked = asked;
            _asked?.AddToClassList("asked");
        }

        void Update()
        {
            if (!Bind()) return;
            Fit();
            if (_messageUntil > 0 && Time.unscaledTime > _messageUntil) Say(null);
            _follow.EnableInClassList("chosen", rig.Following);
            if (Keyboard.current is { } keys) ReadKeys(keys);
            _fader.Update(Focused, _loader.IsUp);
            _flyout.Update();
            _inspector.Update();
            _notices.Update();
            _sound.Update();
            _minimap.Update();
            _tips.Update();
            _loader.Update();
            _tour.Update(!_loader.IsUp && client.Store.Status != null);
            _keys.OfferOnce(!_loader.IsUp && client.Store.Status != null && !rig.IsTouring);
            _backdrop.IsCovered = _loader.IsUp;
            _backdrop.Update();
        }

        /// <summary>Lays the interface out for the screen as it is now; phones get turned.</summary>
        void Fit()
        {
            _hud.EnableInClassList("card-open", Parts.Shown(_card));
            _hud.EnableInClassList("more-open", Parts.Shown(_more));
            rig.OverSheet = _fit.IsUpright && Parts.Shown(_card);
            var height = Comfort.PageHeight;
            var fit = ScreenFit.Of(height * Screen.width / Mathf.Max(1, Screen.height), height, Comfort.ByTouch);
            if (fit.Equals(_fit)) return;
            _fit = fit;
            _panel.scale = fit.Scale;
            _hud.EnableInClassList("upright", fit.IsUpright);
            _hud.EnableInClassList("low", fit.IsLow);
            _minimap.IsSmall = fit.IsUpright || fit.IsLow;
        }

        /// <summary>Drop-down lists open at the top of the panel, outside the interface's own styles; they get them there too.</summary>
        void LendStyles()
        {
            if (_root.panel?.visualTree is not { } top) return;
            for (var holder = _hud; holder != null && holder != top; holder = holder.parent)
                for (var i = 0; i < holder.styleSheets.count; i++)
                    if (!top.styleSheets.Contains(holder.styleSheets[i])) top.styleSheets.Add(holder.styleSheets[i]);
        }

        void ReadKeys(Keyboard keys)
        {
            if (_exit.IsOpen)
            {
                _exit.ReadKeys(keys);
                return;
            }
            if (!WebPage.IsOne && keys.ctrlKey.isPressed && keys.qKey.wasPressedThisFrame)
            {
                // The question must be seen even when the interface is hidden.
                Parts.Show(_hud, true);
                _exit.Open();
                return;
            }
            if (MenuOpen) return;
            if (rig.IsTouring)
            {
                if (keys.escapeKey.wasPressedThisFrame) rig.StopTour();
                // The picture alone, without captions and notices.
                if (keys.hKey.wasPressedThisFrame) Parts.Show(_hud, !Parts.Shown(_hud));
                return;
            }
            if (!Typing && !_loader.IsUp && _keys.ReadKeys(keys)) return;
            if (keys.escapeKey.wasPressedThisFrame)
            {
                if (Parts.Shown(_more)) Parts.Show(_more, false);
                else if (_flyout.Open != PanelId.None) _flyout.Show(PanelId.None);
                else selection.Select(Pick.None);
            }
            if (TakesKeys || rig.Mode == CameraMode.Fly) return;
            if (keys.spaceKey.wasPressedThisFrame) PlayOrPause();
            if (keys.hKey.wasPressedThisFrame) Parts.Show(_hud, !Parts.Shown(_hud));
            for (var panel = PanelId.Overview; panel <= PanelId.Settings; panel++)
                if (keys[Key.Digit1 + (int)panel - 1].wasPressedThisFrame) _flyout.Toggle(panel);
        }

        void OnClickedWorld()
        {
            Parts.Show(_more, false);
            _flyout.Show(PanelId.None);
        }

        void Go(Link link)
        {
            if (link.Panel != PanelId.None)
            {
                _flyout.Show(link.Panel);
                return;
            }
            // Upright, the panel would lie over what it leads to.
            if (_fit.IsUpright) _flyout.Show(PanelId.None);
            selection.Select(link.Pick);
            rig.Centre();
        }

        void ChooseShown(int shown)
        {
            _notices.Choose(shown);
            for (var i = 0; i < _shownChoices.Count; i++) _shownChoices[i].EnableInClassList("chosen", NoticeBoard.ShownChoices[i] == shown);
        }

        void ChooseBlur(bool isOn, bool save = true)
        {
            _backdrop.IsOn = isOn;
            var setting = _root.Q<Button>("settings-blur");
            setting.text = _backdrop.IsOn ? "On" : "Off";
            setting.EnableInClassList("chosen", _backdrop.IsOn);
            if (!save) return;
            PlayerPrefs.SetInt(BlurKey, isOn ? 1 : 0);
            PlayerPrefs.Save();
        }

        void ChooseNames(bool all)
        {
            if (all != SettlementView.ShowsAllNames) SettlementView.ShowsAllNames = all;
            var setting = _root.Q<Button>("settings-names");
            setting.text = all ? "On" : "Off";
            setting.EnableInClassList("chosen", all);
        }

        void ChooseFade(bool isOn, int seconds)
        {
            _fader.Choose(isOn, seconds);
            _fade.EnableInClassList("chosen", isOn);
            _fade.Q<Icon>().Glyph = isOn ? "eyeOff" : "eye";
            _fade.tooltip = isOn ? "Panels fade when idle: turn off" : "Fade panels when idle";
            var setting = _root.Q<Button>("settings-fade");
            setting.text = isOn ? "On" : "Off";
            setting.EnableInClassList("chosen", isOn);
            for (var i = 0; i < _idleChoices.Count; i++) _idleChoices[i].EnableInClassList("chosen", isOn && Fader.IdleChoices[i] == seconds);
        }

        void OnConnection(ConnectionState state)
        {
            _connection.text = HudText.Connection(state);
            // Without the host the world stands still, and the bar is what says why.
            _fader.Keep(_root.Q("world-bar"), state.Phase != ConnectionPhase.Connected);
            _light.EnableInClassList("live", state.Phase == ConnectionPhase.Connected);
            _light.EnableInClassList("lost", state.Phase is ConnectionPhase.Disconnected or ConnectionPhase.Incompatible);
            ShowStatus();
        }

        /// <summary>What changes the world shows only while the host takes changes from this viewer.</summary>
        void OnAccess()
        {
            var canRun = client.Admin.IsOpen;
            Parts.Show(_root.Q("playback"), canRun);
            _hud.EnableInClassList("watching", !canRun);
            _keys.Fill(canRun);
            _flyout.ShowKeys(canRun);
            _signIn.Refresh();
            ShowStatus();
            // A field that has just gone would keep the keys to itself.
            for (var part = Focused; part != null; part = part.parent)
                if (!Parts.Shown(part))
                {
                    Focused.Blur();
                    break;
                }
            if (client.Admin.Problem.Length > 0) Say(client.Admin.Problem, true);
        }

        void OnStatus(WorldStatus before, WorldStatus now) => ShowStatus();

        void ShowStatus()
        {
            var status = client.Store.Status;
            var isLive = status != null && client.Connection.Phase == ConnectionPhase.Connected;
            _play.SetEnabled(isLive);
            _step.SetEnabled(isLive);
            _store.SetEnabled(isLive);
            foreach (var (button, _) in _speeds) button.SetEnabled(isLive);
            foreach (var part in _root.Query(className: "needs-world").ToList()) Parts.Show(part, status != null);
            Parts.Show(_notice, !string.IsNullOrEmpty(status?.Notice));
            _flyout?.Refresh();
            _forms?.Refresh();
            _inspector.Refresh();
            if (status == null) return;

            _viewers.text = Wording.Count(status.Observers);
            _world.text = status.Name;
            _sky.Glyph = status.IsDaylight ? "sun" : "moon";
            _date.text = HudText.Date(status);
            _pace.text = HudText.Pace(status);
            _pace.EnableInClassList("paused", status.Paused);
            _notice.text = status.Notice;
            _playIcon.Glyph = status.Paused ? "play" : "pause";
            _play.tooltip = status.Paused ? "Play (Space)" : "Pause (Space)";
            Parts.Show(_step, status.Paused);
            foreach (var (button, speed) in _speeds)
                button.EnableInClassList("chosen", speed is double s ? HudText.IsSpeed(status, s) : status.MaxSpeed);

            var minds = status.Cognition is { Enabled: true } c ? c : null;
            Parts.Show(_minds.parent, minds != null);
            if (minds != null) _minds.text = $"{minds.InFlight}/{minds.InFlight + minds.Waiting}";
            var spend = WorldPanels.Spend(status.Cognition);
            Parts.Show(_spend.parent, spend != null);
            _spend.text = spend ?? "";
            ShowTone(_spend, WorldPanels.SpendTone(status.Cognition));
            Parts.Show(_storage.parent, status.Durability != null);
            _storage.text = WorldPanels.Storage(status.Durability?.Backend);
            ShowTone(_storage.parent, WorldPanels.SavedTone(status.Durability));
            if (Parts.Shown(_more)) _finePrint.Show(WorldPanels.Details(status));
        }

        static void ShowTone(VisualElement element, Tone tone)
        {
            element.EnableInClassList("fair", tone == Tone.Fair);
            element.EnableInClassList("bad", tone == Tone.Bad);
        }

        void OnSelected()
        {
            _inspector.Refresh();
            _centre.SetEnabled(!selection.Current.Equals(Pick.None));
            _follow.SetEnabled(selection.IsMover);
            _flyout.Refresh();
        }

        void PlayOrPause()
        {
            if (client.Admin.IsOpen && client.Store.Status is { } status) Command(api => status.Paused ? api.Resume() : api.Pause());
        }

        /// <param name="done">What to say when the host has agreed, where nothing else shows it.</param>
        async void Command(Func<HostApi, Awaitable<RuntimeState>> act, string done = null)
        {
            if (client.Api == null || client.Connection.Phase != ConnectionPhase.Connected)
            {
                Ask(null);
                return;
            }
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
                Say(done);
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
                    client.Admin.Refused(asked);
                    if (_flyout.Open != PanelId.Settings) _flyout.Show(PanelId.Settings);
                    _signIn.Focus();
                }
                else Say($"The host did not do it: {e.Message}", true);
            }
            finally
            {
                _asking = false;
                var next = _next;
                _next = null;
                if (next != null && _root != null) Command(next);
                if (!_asking) Ask(null);
            }
        }

        /// <summary>Shows a line over the playback bar for a while; null takes it away.</summary>
        void Say(string text, bool isProblem = false)
        {
            Parts.Show(_message, text != null);
            _messageUntil = text == null ? 0 : Time.unscaledTime + MessageSeconds;
            if (text == null) return;
            _message.text = text;
            _message.EnableInClassList("bad", isProblem);
            // With the interface hidden a problem would go unseen.
            if (isProblem) Parts.Show(_hud, true);
        }

        void FillSettings()
        {
            _host.SetValueWithoutNotify(client.Address ?? "");
            _signIn.Clear();
            _soundSettings.Refresh();
        }

        void Save()
        {
            var typed = string.IsNullOrWhiteSpace(_host.value) ? null : _host.value;
            if (!HostAddress.TryParse(typed ?? client.DefaultAddress, out var host))
            {
                Say($"“{_host.value}” is not a host address. It looks like {HostAddress.Local} or {HostAddress.Default}.", true);
                return;
            }
            var moves = !HostAddress.TryParse(client.Address, out var old) || old.Http != host.Http;
            SavedHost.Address = typed;
            if (moves)
            {
                selection.Select(Pick.None);
                client.Connect(typed ?? client.DefaultAddress);
            }
            _flyout.Show(PanelId.None);
            Say("Saved.");
        }
    }
}
