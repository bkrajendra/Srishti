using System;

namespace Srishti.Core.View
{
    /// <summary>
    /// Chooses the share of the screen's resolution the world is drawn at, so that it moves smoothly on
    /// graphics hardware nobody knows beforehand. Goes down quickly and up carefully.
    /// </summary>
    public sealed class Sharpness
    {
        public const float Least = 0.5f, Most = 1f, Step = 0.1f;
        const double SlowMs = 36, FastMs = 22;
        /// <summary>How long a share is tried, and how long one that was too slow is left alone.</summary>
        const double TrialSeconds = 1.5, RestSeconds = 60;

        double _seconds, _clock, _heavyUntil = double.NegativeInfinity;
        int _frames;
        float _heavy = float.PositiveInfinity;

        public float Share { get; private set; } = Most;

        /// <summary>After each frame; true when <see cref="Share"/> has changed.</summary>
        public bool Drew(double seconds)
        {
            _clock += seconds;
            // A page in the background, or a hitch while something loads, says nothing about drawing.
            if (seconds > 0.25) return false;
            _seconds += seconds;
            _frames++;
            if (_seconds < TrialSeconds) return false;
            var ms = _seconds * 1000 / _frames;
            (_seconds, _frames) = (0, 0);
            if (ms > SlowMs)
            {
                (_heavy, _heavyUntil) = (Share, _clock + RestSeconds);
                // Twice too slow needs more than one step.
                return Set(Share - (ms > 2 * SlowMs ? 2 : 1) * Step);
            }
            if (ms >= FastMs) return false;
            var more = Share + Step;
            return (more < _heavy - 0.01f || _clock > _heavyUntil) && Set(more);
        }

        bool Set(float share)
        {
            share = (float)Math.Round(Math.Min(Math.Max(share, Least), Most), 2);
            if (share == Share) return false;
            Share = share;
            return true;
        }
    }
}
