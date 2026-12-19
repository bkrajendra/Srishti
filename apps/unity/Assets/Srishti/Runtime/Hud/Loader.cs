using System;
using Srishti.Core;
using Srishti.Core.Hud;
using Srishti.Runtime.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// Covers the screen while a world loads: the Srishti mark grows a leaf for each seventh of the way
    /// (<see cref="LoadProgress"/>), then shines and gives way to the world. When the host can't be
    /// reached it says so and offers Settings.
    /// </summary>
    public sealed class Loader : IDisposable
    {
        /// <summary>The finished mark stands this long, then fades in this long.</summary>
        const float SettleSeconds = 1.3f, FadeSeconds = 0.7f;
        const float SwayDegrees = 1.6f;
        /// <summary>The light in which one arrives takes this long to clear, and how strong it is at first.</summary>
        const float LightSeconds = 2.4f, Light = 0.9f;

        enum State { Growing, Settling, Fading, Gone }

        readonly LoadProgress _load = new();
        readonly LoadProblem _problem = new();
        readonly VisualElement _hud, _cover, _light, _wait, _fill, _problemBox;
        readonly LogoView _logo;
        readonly Label _word, _line, _problemText, _problemNext;
        readonly WorldClient _client;
        readonly CameraRig _rig;
        readonly LandscapeView _land;
        readonly VegetationView _plants;
        readonly StoneView _stones;
        readonly HorizonView _horizon;
        readonly PropView _props;
        readonly FigureView _figures;
        readonly Action _settings;
        readonly Func<bool> _inSettings;
        State _state;
        bool _received;
        float _since, _time, _clearing = LightSeconds;

        /// <param name="settings">Opens Settings.</param>
        /// <param name="inSettings">Whether Settings is open.</param>
        public Loader(VisualElement hud, WorldClient client, CameraRig rig, Action settings, Func<bool> inSettings, Action exit)
        {
            (_hud, _client, _rig, _settings, _inSettings) = (hud, client, rig, settings, inSettings);
            _light = hud.Q("arrival");
            _cover = hud.Q("loader");
            _wait = hud.Q("loader-wait");
            _fill = hud.Q("loader-fill");
            _logo = hud.Q<LogoView>("loader-logo");
            _word = hud.Q<Label>("loader-word");
            _line = hud.Q<Label>("loader-line");
            _problemBox = hud.Q("loader-problem");
            _problemText = hud.Q<Label>("loader-problem-text");
            _problemNext = hud.Q<Label>("loader-problem-next");
            hud.Q<Button>("loader-settings").clicked += _settings;
            hud.Q<Button>("loader-exit").clicked += exit;
            _land = UnityEngine.Object.FindAnyObjectByType<LandscapeView>();
            _plants = UnityEngine.Object.FindAnyObjectByType<VegetationView>();
            _stones = UnityEngine.Object.FindAnyObjectByType<StoneView>();
            _horizon = UnityEngine.Object.FindAnyObjectByType<HorizonView>();
            _props = UnityEngine.Object.FindAnyObjectByType<PropView>();
            _figures = UnityEngine.Object.FindAnyObjectByType<FigureView>();
            client.Leaving += OnLeaving;
            client.Store.SnapshotApplied += OnSnapshot;
            Begin(client.Store.HasWorld);
        }

        /// <summary>The world can't be seen or handled yet.</summary>
        public bool IsUp => _state is State.Growing or State.Settling;

        public LoadProgress Progress => _load;

        public void Dispose()
        {
            _client.Leaving -= OnLeaving;
            _client.Store.SnapshotApplied -= OnSnapshot;
        }

        void OnLeaving() => Begin(false);
        void OnSnapshot() => _received = true;

        void Begin(bool received)
        {
            _received = received;
            _state = State.Growing;
            _since = 0;
            _clearing = LightSeconds;
            Parts.Show(_light, false);
            _load.Restart();
            _problem.Restart();
            _cover.style.opacity = 1;
            _cover.pickingMode = PickingMode.Position;
            Parts.Show(_cover, true);
        }

        public void Update()
        {
            Work.SliceMs = IsUp ? 25 : 8;
            WebGraphics.IsLoading = IsUp;
            Clear(Mathf.Min(Time.unscaledDeltaTime, 0.05f));
            if (_state == State.Gone)
            {
                // The host may come back with another land.
                if (!_land.IsBuilding) return;
                Begin(true);
            }
            // After a frame that took long the leaves go on from where they were.
            var dt = Mathf.Min(Time.unscaledDeltaTime, 0.05f);
            _time += dt;
            _since += dt;
            switch (_state)
            {
                case State.Growing:
                    Ask();
                    _load.Advance(dt);
                    _problem.Advance(_client.Address, _client.HasAddress, _client.Connection, _received, Time.unscaledDeltaTime);
                    if (!_load.IsComplete || _load.Shown < 1) break;
                    _state = State.Settling;
                    _since = 0;
                    // Behind the cover, so that what is near the visitor gets drawn in detail meanwhile.
                    _rig.Arrive();
                    break;
                case State.Settling when _since >= SettleSeconds:
                    _state = State.Fading;
                    _since = 0;
                    _cover.pickingMode = PickingMode.Ignore;
                    _rig.Land();
                    if (Comfort.LessMotion) break;
                    _clearing = 0;
                    Parts.Show(_light, true);
                    break;
                case State.Fading when _since >= FadeSeconds:
                    _state = State.Gone;
                    Parts.Show(_cover, false);
                    return;
            }
            Draw();
        }

        /// <summary>The world comes out of a warm light.</summary>
        void Clear(float dt)
        {
            if (_clearing >= LightSeconds) return;
            _clearing += dt;
            var left = 1 - Mathf.Clamp01(_clearing / LightSeconds);
            _light.style.opacity = Light * left * left;
            if (left <= 0) Parts.Show(_light, false);
        }

        /// <summary>Asks every part how far it is. What a part says of an older land doesn't count.</summary>
        void Ask()
        {
            if (_received || _client.Connection.Phase == Srishti.Core.Net.ConnectionPhase.Connected) _load.Report(LoadStage.Connect, 1);
            if (!_received) return;
            _load.Report(LoadStage.Receive, 1);
            _load.Report(LoadStage.Shape, _land.Shaped);
            _load.Report(LoadStage.Land, _land.Placed);
            if (_land.IsBuilding || !_land.Ready) return;
            _load.Report(LoadStage.Plants, _plants.Loaded);
            _load.Report(LoadStage.Stones, _horizon.ShownFor == _land.Heights ? _stones.Loaded : _stones.Loaded * 0.9f);
            if (_props.IsSettled) _load.Report(LoadStage.Buildings, 1);
            if (_figures.ShownOn == _land.Heights) _load.Report(LoadStage.People, 1);
        }

        void Draw()
        {
            var problem = _land.HasFailed ? "The land of this world could not be drawn. The player's log says why." : _problem.Text;
            if (_state != State.Growing) problem = null;
            Parts.Show(_problemBox, problem != null);
            Parts.Show(_wait, problem == null);
            if (problem != null)
            {
                _problemText.text = problem;
                _problemNext.text = _land.HasFailed ? "" : _problem.Next ?? "";
            }
            // Settings opens over the cover; nothing else does.
            var aside = IsUp && _inSettings();
            if (aside != _hud.ClassListContains("setting-up"))
            {
                _hud.EnableInClassList("setting-up", aside);
                if (aside) _cover.SendToBack();
                else _cover.PlaceBehind(_hud.Q("exit-prompt"));
            }

            var settled = _state == State.Growing ? 0 : _state == State.Settling ? _since : SettleSeconds;
            var glow = Mathf.SmoothStep(0, 1, settled / 0.7f);
            // The leaves come to rest as the mark is done.
            _logo.Show(_load.Shown, glow, Mathf.Sin(_time * 1.5f) * SwayDegrees * (1 - glow));
            _fill.style.width = Length.Percent(_load.Shown * 100);
            _line.text = _load.Line;
            _wait.style.opacity = 1 - Mathf.Clamp01(settled / 0.35f);
            _word.style.opacity = Mathf.SmoothStep(0, 1, (settled - 0.2f) / 0.6f);
            _cover.style.opacity = _state == State.Fading ? 1 - Mathf.SmoothStep(0, 1, _since / FadeSeconds) : 1;
        }
    }
}
