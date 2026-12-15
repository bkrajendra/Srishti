using System;

namespace Srishti.Core.View
{
    /// <summary>
    /// Timing for sliding people and animals between host frames, as in the web observer
    /// (apps/web/src/world3d/interp.ts). Positions only change when the world ticks, and at low speeds
    /// the host ticks less often than it sends frames, so a slide spans the longer of the two. All times
    /// are in milliseconds.
    /// </summary>
    public sealed class FrameClock
    {
        const double LongestSlide = 15000;

        double? _lastAt;
        /// <summary>Smoothed time between frames that moved the world.</summary>
        double _gap;
        /// <summary>Time per tick from the host's clock; 0 when unknown or unbounded.</summary>
        double _tick;

        public FrameClock(double initialGap = 250) => _gap = initialGap;

        /// <summary>Expected length of the current slide.</summary>
        public double Interval => Math.Min(LongestSlide, Math.Max(_gap, _tick));

        /// <summary>How far the current slide has come, 0 to 1; 1 before any frame.</summary>
        public float Progress(double now) => _lastAt is double last ? (float)Math.Min(1, (now - last) / Interval) : 1;

        /// <summary>
        /// Call once when a frame with a new tick arrives, before moving anything. Returns how far the
        /// slide before it had come: that is where each figure is drawn now, and where its next slide
        /// must start.
        /// </summary>
        public float Frame(double now)
        {
            var reached = Progress(now);
            if (_lastAt is double last) _gap = _gap * 0.8 + Math.Min(2000, Math.Max(30, now - last)) * 0.2;
            _lastAt = now;
            return reached;
        }

        /// <summary>Ticks per real second, or null when paused or at maximum speed.</summary>
        public void SetTickRate(double? ticksPerSecond) => _tick = ticksPerSecond > 0 ? 1000 / ticksPerSecond.Value : 0;

        /// <summary>After a snapshot: things stand where they are until the next frame.</summary>
        public void Reset() => _lastAt = null;
    }
}
