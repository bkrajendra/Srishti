// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Net;

namespace Srishti.Core.Hud
{
    /// <summary>What must happen before the world can be shown, in order.</summary>
    public enum LoadStage { Connect, Receive, Shape, Land, Plants, Stones, Buildings, People }

    /// <summary>
    /// How far the world has loaded, from what the parts of the client report. It never goes back
    /// until another world is asked for.
    /// </summary>
    public sealed class LoadProgress
    {
        /// <summary>Each stage's part of the whole, about as long as it takes, and what the viewer reads meanwhile.</summary>
        public static readonly IReadOnlyList<(LoadStage Stage, float Weight, string Line)> Stages = new[]
        {
            (LoadStage.Connect, 0.08f, "Connecting to host…"),
            (LoadStage.Receive, 0.08f, "Receiving the world…"),
            (LoadStage.Shape, 0.30f, "Shaping the land…"),
            (LoadStage.Land, 0.16f, "Building land and water…"),
            (LoadStage.Plants, 0.22f, "Planting forests…"),
            (LoadStage.Stones, 0.06f, "Placing stones…"),
            (LoadStage.Buildings, 0.05f, "Raising buildings…"),
            (LoadStage.People, 0.05f, "Waking people…"),
        };

        /// <summary>The bar crosses the whole in no less than this, so that each leaf is seen to grow.</summary>
        public const float LeastSeconds = 2.4f;

        readonly float[] _shares = new float[Stages.Count];

        /// <summary>From 0 to 1, what is truly done.</summary>
        public float Done { get; private set; }
        /// <summary>What the bar shows: follows <see cref="Done"/> smoothly and never passes it.</summary>
        public float Shown { get; private set; }
        public bool IsComplete => _shares.All(s => s >= 1);

        /// <summary>What is being done now: the first stage that is not finished.</summary>
        public string Line
        {
            get
            {
                for (var i = 0; i < _shares.Length; i++)
                    if (_shares[i] < 1) return Stages[i].Line;
                return "Ready";
            }
        }

        /// <summary>A stage is this far, from 0 to 1. Less than was said before changes nothing.</summary>
        public void Report(LoadStage stage, float share)
        {
            if (float.IsNaN(share)) return;
            share = Math.Clamp(share, 0, 1);
            if (share <= _shares[(int)stage]) return;
            _shares[(int)stage] = share;
            var done = 0f;
            for (var i = 0; i < _shares.Length; i++) done += Stages[i].Weight * _shares[i];
            // The weights add up to 1 but for rounding, and the end must be reached exactly.
            Done = IsComplete ? 1 : Math.Min(Math.Max(Done, done), 0.999f);
        }

        public void Advance(float seconds)
        {
            var gap = Done - Shown;
            if (gap <= 0 || seconds <= 0) return;
            // Eases into place, but not faster than the leaves can be followed.
            var step = Math.Min(seconds / LeastSeconds, gap * (1 - (float)Math.Exp(-seconds * 6)) + seconds * 0.02f);
            Shown = Math.Min(Done, Shown + step);
        }

        /// <summary>Another world is on its way.</summary>
        public void Restart()
        {
            Array.Clear(_shares, 0, _shares.Length);
            Done = Shown = 0;
        }
    }

    /// <summary>Finds out when loading is stuck and says why, so the viewer is never left with a bar that stands still.</summary>
    public sealed class LoadProblem
    {
        /// <summary>A host that says nothing for this long gets a word about it.</summary>
        public const float PatienceSeconds = 12;

        float _waited;
        string _said;

        /// <summary>What is wrong, or null. It stays while the client tries again, and goes once that worked.</summary>
        public string Text { get; private set; }
        /// <summary>When the next try is, or that it is under way; null when there is none.</summary>
        public string Next { get; private set; }

        /// <param name="address">The address as it was typed.</param>
        /// <param name="isAddress">Whether that can be an address at all.</param>
        /// <param name="received">The world has come.</param>
        public void Advance(string address, bool isAddress, ConnectionState state, bool received, float seconds)
        {
            if (!isAddress)
            {
                (Text, Next) = ($"“{address}” is not a host address. It looks like {HostAddress.Local} or {HostAddress.Default}.", null);
                return;
            }
            if (received)
            {
                Restart();
                return;
            }
            switch (state.Phase)
            {
                case ConnectionPhase.Incompatible:
                    (Text, Next) = ($"This client can't show the world at {address}. {Sentence(state.Reason)}", null);
                    return;
                case ConnectionPhase.Disconnected:
                    _waited = 0;
                    _said = $"Can't reach the host at {address}. {Sentence(state.Reason)}".TrimEnd();
                    Text = _said;
                    Next = $"Next try in {Math.Max(1, Math.Ceiling(state.RetryIn.TotalSeconds)):0} s.";
                    return;
                case ConnectionPhase.Connecting:
                    if (_said != null)
                    {
                        Next = "Trying again…";
                        return;
                    }
                    _waited += seconds;
                    if (_waited < PatienceSeconds) return;
                    (Text, Next) = ($"The host at {address} has not answered yet.", "Still trying…");
                    return;
                default:
                    // Connected: what went wrong before is over, but the world should come soon.
                    if (_said != null) _waited = 0;
                    _said = null;
                    _waited += seconds;
                    (Text, Next) = _waited < PatienceSeconds ? (null, null) : ($"The host at {address} answers, but its world has not come yet.", "Still waiting…");
                    return;
            }
        }

        public void Restart()
        {
            _waited = 0;
            _said = Text = Next = null;
        }

        static string Sentence(string reason)
        {
            // Windows ends its messages with line ends and padding.
            reason = string.Join(" ", (reason ?? "").Split(new[] { ' ', '\t', '\r', '\n', '\0' }, StringSplitOptions.RemoveEmptyEntries));
            if (reason.Length == 0) return "";
            return reason[^1] is '.' or '!' or '?' ? reason : reason + ".";
        }
    }
}
