using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Audio;
using Srishti.Runtime.Audio;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The Sound part of Settings: a slider and an on/off for the whole, the music, notices and the world.</summary>
    sealed class SoundSettings
    {
        static readonly Dictionary<SoundGroup, string> Names = new()
        {
            [SoundGroup.Master] = "All sound",
            [SoundGroup.Music] = "Music",
            [SoundGroup.Alerts] = "Notices",
            [SoundGroup.World] = "World",
        };

        readonly Sound _sound;
        readonly Label _now;
        readonly Dictionary<SoundGroup, (Slider slider, Label value, Button on)> _rows = new();

        public SoundSettings(VisualElement root, Sound sound)
        {
            _sound = sound;
            _now = root.Q<Label>("sound-now");
            var levels = root.Q("sound-levels");
            foreach (var group in SoundLevels.Groups)
            {
                var row = Parts.Box(levels, "sound-row");
                Parts.Text(row, "sound-name", Names[group]);
                var slider = new Slider(0, 1) { focusable = false };
                slider.AddToClassList("sound-slider");
                row.Add(slider);
                var value = Parts.Text(row, "sound-value");
                var on = Parts.Pill(row, "", () =>
                {
                    sound.Levels.SetMuted(group, !sound.Levels.IsMuted(group));
                    Changed();
                });
                slider.RegisterValueChangedCallback(e =>
                {
                    sound.Levels.SetVolume(group, e.newValue);
                    Changed();
                });
                _rows[group] = (slider, value, on);
            }
            Refresh();
        }

        void Changed()
        {
            _sound.Save();
            Refresh();
        }

        public void Refresh()
        {
            var levels = _sound.Levels;
            foreach (var (group, (slider, value, on)) in _rows.Select(p => (p.Key, p.Value)))
            {
                slider.SetValueWithoutNotify(levels.Volume(group));
                value.text = $"{levels.Volume(group) * 100:0}";
                var heard = !levels.IsMuted(group);
                on.text = heard ? "On" : "Off";
                on.EnableInClassList("chosen", heard);
                slider.EnableInClassList("muted", !heard);
            }
            _now.text = Describe();
        }

        string Describe()
        {
            var made = _sound.WorldSources.Where(p => p.Value == "made up").Select(p => p.Key.ToString().ToLowerInvariant()).ToList();
            var silent = _sound.WorldSources.Where(p => p.Value == "silent").Select(p => p.Key.ToString().ToLowerInvariant()).ToList();
            var world = "";
            if (made.Count > 0) world += $" The {Join(made)} {(made.Count == 1 ? "is" : "are")} made up as you listen until recordings exist.";
            if (silent.Count > 0) world += $" No recordings yet for {Join(silent)}, so {(silent.Count == 1 ? "it stays" : "they stay")} silent.";
            var music = _sound.MusicLine;
            if (music.Length > 0 && !music.EndsWith("…") && !music.EndsWith(".")) music += ".";
            return (music + world).Trim();
        }

        static string Join(List<string> words) =>
            words.Count == 1 ? words[0] : string.Join(", ", words.Take(words.Count - 1)) + " and " + words[^1];
    }
}
