using System;
using System.Collections.Generic;
using System.Numerics;

namespace Srishti.Core.View
{
    /// <summary>A finger on the screen, in pixels from the bottom left.</summary>
    public readonly struct Finger
    {
        public readonly int Id;
        public readonly Vector2 At;
        /// <summary>It is being lifted in this frame.</summary>
        public readonly bool Lifts;

        public Finger(int id, Vector2 at, bool lifts = false)
        {
            Id = id;
            At = at;
            Lifts = lifts;
        }
    }

    /// <summary>
    /// Reads fingers as moves of the camera: one finger drags or taps, two pinch and twist, or slide
    /// together. Only fingers seen in two frames running move anything, so that one more or one less on the
    /// screen never makes the view jump.
    /// </summary>
    public sealed class TouchGesture
    {
        enum Pair { Undecided, Pinches, Slides }

        readonly Dictionary<int, Vector2> _before = new();
        readonly List<(Vector2 From, Vector2 To)> _kept = new();
        Vector2 _start, _slid, _parted;
        bool _touching, _onWorld, _mayTap, _dragging;
        Pair _pair;

        /// <summary>Pixels one finger dragged in this frame.</summary>
        public Vector2 Drag { get; private set; }
        /// <summary>Pixels two fingers slid together in this frame.</summary>
        public Vector2 Slide { get; private set; }
        /// <summary>How much farther apart two fingers are than in the last frame; 1 when they aren't pinching.</summary>
        public float Spread { get; private set; } = 1;
        /// <summary>Degrees two fingers turned clockwise in this frame.</summary>
        public float Twist { get; private set; }
        /// <summary>The middle of two fingers that pinch.</summary>
        public Vector2 Middle { get; private set; }
        /// <summary>Where a short touch has just ended that moved nothing.</summary>
        public Vector2? Tap { get; private set; }

        /// <param name="slop">Pixels a finger may stray before it counts as moving.</param>
        /// <param name="onWorld">Whether the world, not a panel, is at this place. Asked when the first finger lands.</param>
        public void Read(IReadOnlyList<Finger> fingers, float slop, Func<Vector2, bool> onWorld)
        {
            Drag = Slide = Vector2.Zero;
            Spread = 1;
            Twist = 0;
            Tap = null;
            if (fingers.Count == 0)
            {
                _before.Clear();
                _touching = false;
                return;
            }
            if (!_touching)
            {
                _touching = true;
                _start = fingers[0].At;
                _onWorld = onWorld(_start);
                _mayTap = true;
                _dragging = false;
            }
            if (fingers.Count > 1) _mayTap = false;

            _kept.Clear();
            foreach (var finger in fingers)
                if (_before.TryGetValue(finger.Id, out var from)) _kept.Add((from, finger.At));
            // The order of the fingers may change from frame to frame.
            if (fingers.Count == 2 && fingers[0].Id > fingers[1].Id) _kept.Reverse();
            var steady = _kept.Count == fingers.Count && _kept.Count == _before.Count;
            if (_onWorld && fingers.Count == 1) One(fingers[0], steady, slop);
            else if (_onWorld && fingers.Count == 2 && steady) Two(slop);
            if (fingers.Count != 2 || !steady)
            {
                _pair = Pair.Undecided;
                _slid = _parted = Vector2.Zero;
            }

            _before.Clear();
            foreach (var finger in fingers)
                if (!finger.Lifts) _before[finger.Id] = finger.At;
            if (_before.Count == 0) _touching = false;
        }

        void One(Finger finger, bool steady, float slop)
        {
            // What is left of a pinch goes on as a drag at once.
            if (!_dragging && (!_mayTap || Vector2.Distance(finger.At, _start) > slop))
            {
                _dragging = true;
                _mayTap = false;
            }
            else if (_dragging && steady) Drag = _kept[0].To - _kept[0].From;
            if (finger.Lifts && _mayTap) Tap = finger.At;
        }

        void Two(float slop)
        {
            var from = _kept[1].From - _kept[0].From;
            var to = _kept[1].To - _kept[0].To;
            Middle = (_kept[0].To + _kept[1].To) / 2;
            var slid = Middle - (_kept[0].From + _kept[1].From) / 2;
            if (_pair == Pair.Undecided)
            {
                // Whichever goes far enough first: the middle of the fingers, or the fingers around it.
                _slid += slid;
                _parted += (to - from) / 2;
                if (Math.Max(_slid.Length(), _parted.Length()) <= slop) return;
                _pair = _slid.Length() > _parted.Length() ? Pair.Slides : Pair.Pinches;
            }
            if (_pair == Pair.Slides) Slide = slid;
            else
            {
                Spread = Math.Max(to.Length(), 1) / Math.Max(from.Length(), 1);
                Twist = Clockwise(from, to);
            }
        }

        static float Clockwise(Vector2 from, Vector2 to) =>
            (float)(Math.Atan2(from.X * -to.Y + from.Y * to.X, from.X * to.X + from.Y * to.Y) * 180 / Math.PI);
    }
}
