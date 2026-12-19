using System;
using System.Collections.Generic;
using Srishti.Core.Audio;
using Srishti.Core.Hud;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Runtime.World;
using Srishti.Core;
using Srishti.Runtime.Net;
using UnityEngine;

namespace Srishti.Runtime.Audio
{
    /// <summary>
    /// Everything the client plays: music beds, notice sounds and the world around the camera, each
    /// under its own volume (Settings, Sound). A group's loudness is its slider times the master's,
    /// set on its sources each frame (Core/Audio/SoundLevels.cs), which is all an audio mixer would
    /// do here.
    /// </summary>
    public sealed class Sound : IDisposable
    {
        const string MusicFolder = "music", AlertFolder = "ui", WorldFolder = "amb";

        readonly WorldClient _client;
        readonly Camera _camera;
        readonly LandscapeView _land;
        readonly GameObject _root;
        readonly SoundLevels _levels;

        // Music: two decks, one fading in as the other fades out.
        readonly AudioSource[] _decks = new AudioSource[2];
        readonly int[] _deckTrack = { -1, -1 };
        readonly float[] _deckGain = { 0, 0 };
        readonly float[] _deckTarget = { 0, 0 };
        readonly float[] _deckSpeed = { 1, 1 };
        readonly HashSet<int> _failed = new();
        readonly Ducker _ducker = new();
        List<Track> _tracks = new();
        int _active;
        bool _handingOver, _loading;
        float _musicFade;

        // Alerts: two voices, so a newer one can cut in while the old fades.
        readonly AudioSource[] _voices = new AudioSource[2];
        readonly Dictionary<AlertKind, AudioClip> _alertClips = new();
        readonly SoundGate _gate = new();
        int _voice;
        int _fadingVoice = -1;

        // World: one looping source for each slot.
        readonly Dictionary<AmbienceSlot, AudioSource> _world = new();
        readonly Dictionary<AmbienceSlot, float> _worldGain = new();
        readonly HashSet<AmbienceSlot> _unfetched = new();
        readonly Dictionary<AmbienceSlot, string> _worldSource = new();
        Nearby _near;
        Vector3 _countedAt = new(float.NaN, 0, 0);
        float _pausedGain = 1;

        public Sound(WorldClient client, Camera camera, LandscapeView land)
        {
            _client = client;
            _camera = camera;
            _land = land;
            _levels = SoundLevels.Load(key => PlayerPrefs.HasKey(key) ? PlayerPrefs.GetString(key) : null);
            _root = new GameObject("Sound");
            UnityEngine.Object.DontDestroyOnLoad(_root);
            for (var i = 0; i < 2; i++)
            {
                _decks[i] = Source("Music " + (i + 1), loop: false);
                _voices[i] = Source("Alert " + (i + 1), loop: false);
            }
            foreach (var slot in Ambience.Slots)
            {
                var source = Source(slot.ToString(), loop: true);
                // Water and the crowd come from where they are; the rest surround the listener.
                if (slot is AmbienceSlot.Water or AmbienceSlot.Crowd)
                {
                    source.spatialBlend = 0.85f;
                    source.dopplerLevel = 0;
                    // Loudness is set from the map (Ambience.Mix); the position only says from which side.
                    source.rolloffMode = AudioRolloffMode.Custom;
                    source.SetCustomCurve(AudioSourceCurveType.CustomRolloff, AnimationCurve.Constant(0, 1, 1));
                    source.maxDistance = 100000;
                }
                _world[slot] = source;
                _worldGain[slot] = 0;
            }
            _ = LoadAll();
        }

        public SoundLevels Levels => _levels;

        /// <summary>The bed playing now, or why none is.</summary>
        public string MusicLine =>
            _loading ? "Reading the music list…"
            : _tracks.Count == 0 || _failed.Count >= _tracks.Count ? "No music found."
            : _deckTrack[_active] >= 0 ? $"Playing {_tracks[_deckTrack[_active]].Title}"
            : "";

        /// <summary>Which world sounds have a recorded file, which are made up and which are silent.</summary>
        public IReadOnlyDictionary<AmbienceSlot, string> WorldSources => _worldSource;

        public void Save()
        {
            _levels.Save(PlayerPrefs.SetString);
            PlayerPrefs.Save();
        }

        AudioSource Source(string name, bool loop)
        {
            var go = new GameObject(name);
            go.transform.SetParent(_root.transform, false);
            var source = go.AddComponent<AudioSource>();
            source.playOnAwake = false;
            source.loop = loop;
            source.spatialBlend = 0;
            source.volume = 0;
            source.ignoreListenerPause = true;
            return source;
        }

        async Awaitable LoadAll()
        {
            await SoundFiles.Find();
            if (_root == null) return;
            _ = LoadMusic();
            _ = LoadAlerts();
            _ = LoadWorld();
        }

        async Awaitable LoadMusic()
        {
            _loading = true;
            _tracks = Music.Parse(await SoundFiles.Text(SoundFiles.PathOf(MusicFolder, "playlist.json")));
            _loading = false;
            if (_tracks.Count == 0) return;
            await Start(_active, Music.Next(_tracks.Count - 1, _tracks.Count, _failed), Music.FadeSeconds);
        }

        /// <summary>Loads a track on a deck and fades it in; a track that won't load is skipped from then on.</summary>
        async Awaitable Start(int deck, int track, double fade)
        {
            while (track >= 0)
            {
                var clip = await SoundFiles.Load(SoundFiles.PathOf(MusicFolder, Path(track)), stream: true);
                if (_root == null) return;
                if (clip != null)
                {
                    var source = _decks[deck];
                    if (source.clip != null && source.clip != clip) UnityEngine.Object.Destroy(source.clip);
                    source.clip = clip;
                    source.time = 0;
                    source.Play();
                    _deckTrack[deck] = track;
                    _deckGain[deck] = 0;
                    _deckTarget[deck] = 1;
                    _deckSpeed[deck] = (float)(1 / Math.Max(0.05, fade));
                    return;
                }
                _failed.Add(track);
                track = Music.Next(track, _tracks.Count, _failed);
            }
        }

        string Path(int track) => _tracks[track].File;

        async Awaitable LoadAlerts()
        {
            foreach (var pair in AlertSounds.ByKind)
            {
                var clip = await SoundFiles.Load(SoundFiles.PathOf(AlertFolder, pair.Value.File), stream: false);
                if (_root == null) return;
                if (clip != null) _alertClips[pair.Key] = clip;
            }
        }

        async Awaitable LoadWorld()
        {
            foreach (var slot in Ambience.Slots)
            {
                var files = SoundFiles.Variants(WorldFolder, Ambience.FileName(slot));
                _worldSource[slot] = files.Length > 0 ? System.IO.Path.GetFileName(files[0]) : "silent";
                // Over the network, what is never heard is never fetched.
                if (WebPage.IsOne) _unfetched.Add(slot);
                else await LoadWorld(slot);
                if (_root == null) return;
            }
        }

        async Awaitable LoadWorld(AmbienceSlot slot)
        {
            var files = SoundFiles.Variants(WorldFolder, Ambience.FileName(slot));
            AudioClip clip = null;
            if (files.Length > 0)
            {
                clip = await SoundFiles.Load(files[0], stream: true);
                if (_root == null) return;
                if (clip == null) _worldSource[slot] = "silent";
            }
            if (clip == null && slot is AmbienceSlot.Wind or AmbienceSlot.Water)
            {
                var made = await Work.Run(() => NoiseLoop.Make(slot, slot == AmbienceSlot.Wind ? 11 : 23));
                if (_root == null) return;
                clip = AudioClip.Create($"made-up {slot}", made.Length / 2, 2, NoiseLoop.SampleRate, false);
                clip.SetData(made, 0);
                _worldSource[slot] = "made up";
            }
            if (clip == null) return;
            var source = _world[slot];
            source.clip = clip;
            // Start each loop at a different place, so two players never hear the same moment.
            source.timeSamples = UnityEngine.Random.Range(0, Math.Max(1, clip.samples - 1));
            source.Play();
        }

        /// <summary>Plays a notice's sound if its group is heard, the world isn't racing and the gate lets it.</summary>
        public void Play(Alert alert)
        {
            if (_levels.Gain(SoundGroup.Alerts) <= 0) return;
            if (_client.Store.Status is { } status && !AlertSounds.HeardAt(alert.Kind, status.Speed, status.MaxSpeed)) return;
            if (!_alertClips.TryGetValue(alert.Kind, out var clip)) return;
            var now = Time.unscaledTimeAsDouble;
            if (!_gate.Admit(alert.Kind, now)) return;
            var old = _voices[_voice];
            if (old.isPlaying) _fadingVoice = _voice;
            _voice = 1 - _voice;
            var voice = _voices[_voice];
            voice.clip = clip;
            voice.volume = _levels.Gain(SoundGroup.Alerts);
            voice.Play();
            _ducker.Duck(now, Math.Min(clip.length, AlertSounds.ByKind[alert.Kind].LengthSeconds));
        }

        public void Update()
        {
            var dt = Time.unscaledDeltaTime;
            var now = Time.unscaledTimeAsDouble;
            UpdateMusic(dt, now);
            UpdateAlerts(dt);
            UpdateWorld(dt);
        }

        void UpdateMusic(float dt, double now)
        {
            var group = _levels.Gain(SoundGroup.Music);
            _musicFade = Music.Approach(_musicFade, group, Music.FadeSeconds, dt);
            var duck = _ducker.Advance(now, dt);
            for (var i = 0; i < 2; i++)
            {
                _deckGain[i] = Mathf.MoveTowards(_deckGain[i], _deckTarget[i], _deckSpeed[i] * dt);
                _decks[i].volume = _deckGain[i] * _musicFade * duck;
                if (_deckTarget[i] == 0 && _deckGain[i] == 0 && _decks[i].isPlaying) _decks[i].Stop();
            }
            if (_handingOver || _tracks.Count == 0) return;
            var deck = _decks[_active];
            if (deck.clip == null || _deckTrack[_active] < 0) return;
            var ended = !deck.isPlaying && deck.time == 0 && _deckGain[_active] > 0.5f;
            var length = deck.clip.length;
            if (!Music.ShouldHandOver(length, deck.time, ended)) return;
            var next = Music.Next(_deckTrack[_active], _tracks.Count, _failed);
            if (next < 0) return;
            var span = Music.CrossfadeSpan(ended ? 0 : length - deck.time);
            _deckTarget[_active] = 0;
            _deckSpeed[_active] = (float)(1 / span);
            _active = 1 - _active;
            _ = HandOver(_active, next, span);
        }

        async Awaitable HandOver(int deck, int track, double span)
        {
            _handingOver = true;
            await Start(deck, track, span);
            _handingOver = false;
        }

        void UpdateAlerts(float dt)
        {
            var gain = _levels.Gain(SoundGroup.Alerts);
            _voices[_voice].volume = gain;
            if (_fadingVoice < 0) return;
            var old = _voices[_fadingVoice];
            // A cut-off notice fades in 200 ms rather than clicking off.
            old.volume = Mathf.MoveTowards(old.volume, 0, dt / 0.2f * Math.Max(gain, 0.01f));
            if (old.volume > 0) return;
            old.Stop();
            _fadingVoice = -1;
        }

        void UpdateWorld(float dt)
        {
            var group = _levels.Gain(SoundGroup.World);
            var status = _client.Store.Status;
            _pausedGain = Mathf.MoveTowards(_pausedGain, status is { Paused: true } ? 0.5f : 1, dt);
            if (_camera == null || _land == null || !_land.Ready || status == null || group <= 0)
            {
                foreach (var slot in Ambience.Slots) Glide(slot, 0, dt);
                return;
            }
            var at = _camera.transform.position;
            // Counting the land is the one costly step: only when the camera has moved a few tiles.
            if (float.IsNaN(_countedAt.x) || (at - _countedAt).sqrMagnitude > 900)
            {
                _countedAt = at;
                _near = Nearby.Around(_land.Grid, TileSpace.ToTiles(at.x), TileSpace.ToTiles(at.z));
                _near.Near(status.Population?.Settlements, TileSpace.ToTiles(at.x), TileSpace.ToTiles(at.z));
            }
            var above = Mathf.Max(0, at.y - _land.SurfaceAt(at.x, at.z));
            var mix = Ambience.Mix(_near, status.MinuteOfDay / 60.0, above);
            foreach (var slot in Ambience.Slots) Glide(slot, mix[slot] * group * _pausedGain, dt);
            if (!float.IsInfinity(_near.WaterTiles)) _world[AmbienceSlot.Water].transform.position = _land.OnSurface(_near.WaterX, _near.WaterY);
            if (!float.IsInfinity(_near.SettlementTiles)) _world[AmbienceSlot.Crowd].transform.position = _land.OnSurface(_near.SettlementX, _near.SettlementY);
        }

        void Glide(AmbienceSlot slot, float target, float dt)
        {
            if (target > 0 && _unfetched.Remove(slot)) _ = LoadWorld(slot);
            var gain = Mathf.MoveTowards(_worldGain[slot], target, (float)(dt / Ambience.GlideSeconds));
            _worldGain[slot] = gain;
            var source = _world[slot];
            source.volume = gain;
            // A silent loop costs nothing if it isn't playing.
            if (source.clip == null) return;
            if (gain <= 0 && source.isPlaying) source.Pause();
            else if (gain > 0 && !source.isPlaying) source.UnPause();
        }

        public void Dispose()
        {
            if (_root == null) return;
            foreach (var clip in _alertClips.Values) UnityEngine.Object.Destroy(clip);
            foreach (var source in _decks)
                if (source.clip != null) UnityEngine.Object.Destroy(source.clip);
            foreach (var source in _world.Values)
                if (source.clip != null) UnityEngine.Object.Destroy(source.clip);
            UnityEngine.Object.Destroy(_root);
        }
    }
}
