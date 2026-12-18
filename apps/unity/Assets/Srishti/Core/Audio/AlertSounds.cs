using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Hud;

namespace Srishti.Core.Audio
{
    /// <summary>The sound of one kind of notice.</summary>
    public readonly struct AlertSound
    {
        /// <summary>A file in the alert folder.</summary>
        public readonly string File;
        /// <summary>1 is the most important; see docs/audio-plan.md section 4.</summary>
        public readonly int Priority;
        public readonly double CooldownSeconds;
        /// <summary>How long it keeps the alert voice busy.</summary>
        public readonly double LengthSeconds;

        public AlertSound(string file, int priority, double cooldown, double length) => (File, Priority, CooldownSeconds, LengthSeconds) = (file, priority, cooldown, length);
    }

    /// <summary>Which sound each notice makes, as in the web observer (apps/web/src/audio/alerts.ts).</summary>
    public static class AlertSounds
    {
        public static readonly IReadOnlyDictionary<AlertKind, AlertSound> ByKind = new Dictionary<AlertKind, AlertSound>
        {
            [AlertKind.Milestone] = new("ui_alert_milestone_01.mp3", 1, 0, 3.2),
            [AlertKind.Season] = new("ui_alert_season_01.mp3", 2, 20, 3.2),
            [AlertKind.Loss] = new("ui_alert_loss_01.mp3", 3, 20, 3.2),
            [AlertKind.Achievement] = new("ui_alert_achievement_01.mp3", 3, 8, 1.5),
            [AlertKind.Dawn] = new("ui_alert_dawn_01.mp3", 4, 60, 3.2),
            [AlertKind.Night] = new("ui_alert_night_01.mp3", 4, 60, 3.2),
            [AlertKind.Chronicle] = new("ui_alert_chronicle_01.mp3", 5, 6, 1.5),
        };

        public static IEnumerable<string> Files => ByKind.Values.Select(s => s.File).Distinct();

        /// <summary>
        /// At speed the news comes too fast to sound every item (docs/audio-plan.md section 8, rule 4):
        /// above 10x only priority 1 and 2 sound, above 100x and at the most the host can do only priority 1.
        /// </summary>
        public static bool HeardAt(AlertKind kind, double speed, bool maxSpeed)
        {
            var priority = ByKind[kind].Priority;
            if (maxSpeed || speed > 100) return priority <= 1;
            return speed <= 10 || priority <= 2;
        }
    }

    /// <summary>
    /// Keeps alert sounds rare (docs/audio-plan.md section 8): one at a time, a cooldown for each kind
    /// and at most <c>budget</c> in any <c>window</c>; a more important sound may cut in. The same
    /// rules as the web's SoundGate.
    /// </summary>
    public sealed class SoundGate
    {
        readonly int _budget;
        readonly double _window;
        readonly Dictionary<string, double> _last = new();
        readonly List<double> _recent = new();
        double _busyUntil = double.NegativeInfinity;
        int _busyPriority = 9;

        public SoundGate(int budget = 4, double windowSeconds = 30) => (_budget, _window) = (budget, windowSeconds);

        /// <summary>True if a sound of <paramref name="kind"/> may start at <paramref name="now"/> seconds; it is then counted.</summary>
        public bool Admit(string kind, double now, int priority, double cooldown, double length)
        {
            if (_last.TryGetValue(kind, out var last) && now - last < cooldown) return false;
            if (now < _busyUntil && priority >= _busyPriority) return false;
            _recent.RemoveAll(t => now - t >= _window);
            if (_recent.Count >= _budget && priority > 1) return false;
            _recent.Add(now);
            _last[kind] = now;
            _busyUntil = now + length;
            _busyPriority = priority;
            return true;
        }

        public bool Admit(AlertKind kind, double now)
        {
            var sound = AlertSounds.ByKind[kind];
            return Admit(kind.ToString(), now, sound.Priority, sound.CooldownSeconds, sound.LengthSeconds);
        }
    }
}
