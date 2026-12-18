using System;
using System.Collections.Generic;
using System.Globalization;

namespace Srishti.Core.Audio
{
    /// <summary>The groups the viewer can turn up, down or off; Master sits over the others.</summary>
    public enum SoundGroup { Master, Music, Alerts, World }

    /// <summary>
    /// The viewer's volume and mute for each group. They belong to this computer, not to the world.
    /// Read field by field, so a missing or odd entry falls back alone, as the web's sound settings do
    /// (apps/web/src/audio/settings.ts).
    /// </summary>
    public sealed class SoundLevels
    {
        public const string KeyPrefix = "srishti.sound.";

        /// <summary>Slider positions from 0 to 1 when nothing is saved.</summary>
        public static readonly IReadOnlyDictionary<SoundGroup, float> Defaults = new Dictionary<SoundGroup, float>
        {
            [SoundGroup.Master] = 0.55f,
            [SoundGroup.Music] = 0.9f,
            [SoundGroup.Alerts] = 0.9f,
            [SoundGroup.World] = 0.8f,
        };

        public static readonly SoundGroup[] Groups = { SoundGroup.Master, SoundGroup.Music, SoundGroup.Alerts, SoundGroup.World };

        readonly Dictionary<SoundGroup, float> _volume = new();
        readonly Dictionary<SoundGroup, bool> _muted = new();

        public SoundLevels()
        {
            foreach (var group in Groups)
            {
                _volume[group] = Defaults[group];
                _muted[group] = false;
            }
        }

        public float Volume(SoundGroup group) => _volume[group];
        public bool IsMuted(SoundGroup group) => _muted[group];

        public void SetVolume(SoundGroup group, float volume)
        {
            _volume[group] = Clamp01(volume);
            // Turning a group up is a wish to hear it.
            if (volume > 0) _muted[group] = false;
        }

        public void SetMuted(SoundGroup group, bool muted) => _muted[group] = muted;

        /// <summary>The loudness a group plays at, master included. Squared so the slider feels even to the ear.</summary>
        public float Gain(SoundGroup group)
        {
            float Own(SoundGroup g) => _muted[g] ? 0 : _volume[g] * _volume[g];
            return group == SoundGroup.Master ? Own(SoundGroup.Master) : Own(SoundGroup.Master) * Own(group);
        }

        static string VolumeKey(SoundGroup group) => $"{KeyPrefix}{group.ToString().ToLowerInvariant()}.volume";
        static string MutedKey(SoundGroup group) => $"{KeyPrefix}{group.ToString().ToLowerInvariant()}.muted";

        /// <param name="read">The saved text for a key, or null.</param>
        public static SoundLevels Load(Func<string, string> read)
        {
            var levels = new SoundLevels();
            foreach (var group in Groups)
            {
                string Read(string key)
                {
                    try
                    {
                        return read?.Invoke(key);
                    }
                    catch (Exception)
                    {
                        return null;
                    }
                }

                if (float.TryParse(Read(VolumeKey(group)), NumberStyles.Float, CultureInfo.InvariantCulture, out var v) && !float.IsNaN(v) && !float.IsInfinity(v))
                    levels._volume[group] = Clamp01(v);
                levels._muted[group] = Read(MutedKey(group)) == "1";
            }
            return levels;
        }

        public void Save(Action<string, string> write)
        {
            foreach (var group in Groups)
            {
                write(VolumeKey(group), _volume[group].ToString("0.###", CultureInfo.InvariantCulture));
                write(MutedKey(group), _muted[group] ? "1" : "0");
            }
        }

        static float Clamp01(float v) => Math.Min(1, Math.Max(0, v));
    }
}
