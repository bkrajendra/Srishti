using System;

namespace Srishti.Core.Landscape
{
    /// <summary>
    /// The time of day to draw. The host reports the time a few times a second; this glides after it so
    /// the sun doesn't jump, and never runs ahead of it. It stands still when the host does.
    /// </summary>
    public sealed class SkyClock
    {
        const double MinutesPerDay = 1440;
        const double DaysPerYear = 365;
        /// <summary>Most of a step is made up in this many seconds.</summary>
        const double GlideSeconds = 0.4;

        bool _set;
        double _host;

        /// <summary>Minutes since the world began, as drawn.</summary>
        public double Minutes { get; private set; }
        public double MinuteOfDay => Minutes % MinutesPerDay;
        public double DayOfYear => Minutes / MinutesPerDay % DaysPerYear;

        public void Follow(long tick, int ticksPerDay)
        {
            _host = tick * MinutesPerDay / Math.Max(ticksPerDay, 1);
            // Another world, or a long gap: nothing to glide through.
            if (_set && _host >= Minutes && _host - Minutes <= MinutesPerDay) return;
            Minutes = _host;
            _set = true;
        }

        public void Advance(double seconds) => Minutes += (_host - Minutes) * (1 - Math.Exp(-Math.Max(seconds, 0) / GlideSeconds));
    }
}
