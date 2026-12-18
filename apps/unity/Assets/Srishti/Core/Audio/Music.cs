using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using Newtonsoft.Json.Linq;

namespace Srishti.Core.Audio
{
    public readonly struct Track
    {
        /// <summary>A file name in the music folder.</summary>
        public readonly string File;
        public readonly string Title;

        public Track(string file, string title) => (File, Title) = (file, title);
    }

    /// <summary>The music beds and how one hands over to the next, as in the web's player (apps/web/src/audio/music.ts).</summary>
    public static class Music
    {
        /// <summary>Seconds of overlap when one bed hands over to the next.</summary>
        public const double CrossfadeSeconds = 6;
        /// <summary>Fade used for starting, stopping and volume changes.</summary>
        public const double FadeSeconds = 0.8;

        static readonly Regex SafeFile = new(@"^[\w.-]+\.(mp3|ogg|m4a|opus|wav)$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

        /// <summary>Reads playlist.json. Bad entries are dropped; a file can't name a path outside the music folder.</summary>
        public static List<Track> Parse(string json)
        {
            var tracks = new List<Track>();
            JToken root;
            try
            {
                root = JToken.Parse(json ?? "");
            }
            catch (Exception)
            {
                return tracks;
            }
            if (root is not JObject o || o["tracks"] is not JArray list) return tracks;
            foreach (var t in list)
            {
                if (t is not JObject entry || entry["file"] is not JValue { Type: JTokenType.String } fileValue) continue;
                var file = (string)fileValue;
                if (!SafeFile.IsMatch(file) || file.StartsWith(".", StringComparison.Ordinal)) continue;
                var title = entry["title"] is JValue { Type: JTokenType.String } t2 ? (string)t2 : file;
                tracks.Add(new Track(file, title));
            }
            return tracks;
        }

        /// <summary>The next playable track after <paramref name="current"/>, skipping ones that failed to load; -1 when none can play.</summary>
        public static int Next(int current, int count, ICollection<int> failed)
        {
            for (var step = 1; step <= count; step++)
            {
                var i = ((current + step) % count + count) % count;
                if (!failed.Contains(i)) return i;
            }
            return -1;
        }

        /// <summary>Whether the next bed should start now, so the two overlap rather than cut.</summary>
        public static bool ShouldHandOver(double length, double position, bool ended) =>
            ended || length > 0 && length - position <= CrossfadeSeconds;

        /// <summary>How long the overlap lasts with this much of the old bed left.</summary>
        public static double CrossfadeSpan(double secondsLeft) => Math.Max(0.5, Math.Min(CrossfadeSeconds, double.IsNaN(secondsLeft) || secondsLeft < 0 ? 0 : secondsLeft));

        /// <summary>A step toward <paramref name="target"/> that gets most of the way in <paramref name="fade"/> seconds.</summary>
        public static float Approach(float now, float target, double fade, double seconds)
        {
            if (fade <= 0) return target;
            // As the web's setTargetAtTime with a time constant of a quarter of the fade.
            var share = 1 - Math.Exp(-seconds / (fade / 4));
            return (float)(now + (target - now) * share);
        }
    }

    /// <summary>
    /// Music steps back while an alert plays (docs/audio-plan.md section 4: stingers duck music
    /// by 6 dB with a 150 ms attack and a 1.5 s release).
    /// </summary>
    public sealed class Ducker
    {
        public const double Attack = 0.15, Release = 1.5;
        /// <summary>Six decibels down.</summary>
        public const float Ducked = 0.5f;

        double _until = double.NegativeInfinity;
        float _gain = 1;

        public float Gain => _gain;

        /// <summary>An alert starts that lasts <paramref name="seconds"/>.</summary>
        public void Duck(double now, double seconds) => _until = Math.Max(_until, now + seconds);

        public float Advance(double now, double seconds)
        {
            var target = now < _until ? Ducked : 1;
            var speed = target < _gain ? Attack : Release;
            var step = (float)(seconds / speed * (1 - Ducked));
            _gain = target < _gain ? Math.Max(target, _gain - step) : Math.Min(target, _gain + step);
            return _gain;
        }
    }
}
