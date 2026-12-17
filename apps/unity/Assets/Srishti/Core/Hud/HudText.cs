using System;
using System.Globalization;
using Srishti.Core.Net;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>The words of the status bar, as in the web observer (apps/web/src/ui/format.ts, TopBar.tsx).</summary>
    public static class HudText
    {
        /// <summary>The speeds that can be chosen, over the clock's normal pace.</summary>
        public static readonly double[] Speeds = { 0.1, 1, 10, 100, 1000 };

        public static string Clock(int minuteOfDay) => $"{minuteOfDay / 60:00}:{minuteOfDay % 60:00}";

        /// <summary>Years and days count from 1.</summary>
        public static string Date(WorldStatus status) =>
            (status.Season == Season.Unknown ? "" : $"Year {status.Year + 1} · {status.Season} · ") + $"Day {status.Day + 1}, {Clock(status.MinuteOfDay)}";

        public static string Speed(double speed) => speed.ToString(speed >= 1 ? "0" : "0.##", CultureInfo.InvariantCulture) + "×";

        public static string Pace(WorldStatus status) => status.Paused ? "Paused" : status.MaxSpeed ? "Max speed" : Speed(status.Speed);

        public static string Connection(ConnectionState state) => state.Phase switch
        {
            ConnectionPhase.Connected => "Live",
            ConnectionPhase.Connecting => state.Attempt > 0 ? $"Reconnecting, try {state.Attempt + 1}" : "Connecting",
            ConnectionPhase.Disconnected => $"Offline, next try in {Math.Max(1, Math.Ceiling(state.RetryIn.TotalSeconds)):0} s",
            _ => "Can't connect: " + state.Reason,
        };

        /// <summary>Whether this is the speed the world runs at, which may have been set elsewhere.</summary>
        public static bool IsSpeed(WorldStatus status, double speed) => !status.MaxSpeed && Math.Abs(status.Speed - speed) < speed * 1e-6;

        public static string Percent(float share) => $"{Math.Round(Math.Clamp(share, 0, 1) * 100):0} %";

        /// <summary>A wire name in words.</summary>
        public static string Words(string id) => id == "lean_to" ? "lean-to" : id?.Replace('_', ' ') ?? "";

        /// <summary>An enum member in words: StoneAxe is "stone axe".</summary>
        public static string Words(Enum member)
        {
            var words = new System.Text.StringBuilder();
            foreach (var c in member.ToString())
            {
                if (char.IsUpper(c) && words.Length > 0) words.Append(' ');
                words.Append(char.ToLowerInvariant(c));
            }
            return words.ToString();
        }

        public static string Capital(string text) => string.IsNullOrEmpty(text) ? "" : char.ToUpperInvariant(text[0]) + text[1..];
    }
}
