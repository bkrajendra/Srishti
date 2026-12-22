using System.Collections.Generic;
using Srishti.Core.View;
using UnityEngine;
using UnityEngine.InputSystem.EnhancedTouch;
using Finger = Srishti.Core.View.Finger;
using TouchPhase = UnityEngine.InputSystem.TouchPhase;

namespace Srishti.Runtime.View
{
    /// <summary>The fingers on the screen, on devices that have a touch screen.</summary>
    static class Fingers
    {
        /// <summary>A browser repeats a tap as a mouse click a moment later.</summary>
        const float MouseEchoSeconds = 1;

        static readonly List<Finger> _down = new();
        static float _lastTouch = float.NegativeInfinity;

        /// <summary>What the mouse does now is the echo of a touch.</summary>
        public static bool SpeakForMouse => Time.unscaledTime - _lastTouch < MouseEchoSeconds;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Begin()
        {
            _lastTouch = float.NegativeInfinity;
            if (!EnhancedTouchSupport.enabled) EnhancedTouchSupport.Enable();
        }

        /// <summary>Those on the screen in this frame, the ones being lifted among them. Read once a frame.</summary>
        public static IReadOnlyList<Finger> Read()
        {
            _down.Clear();
            foreach (var touch in UnityEngine.InputSystem.EnhancedTouch.Touch.activeTouches)
            {
                var lifts = touch.phase is TouchPhase.Ended or TouchPhase.Canceled;
                _down.Add(new Finger(touch.touchId, new System.Numerics.Vector2(touch.screenPosition.x, touch.screenPosition.y), lifts));
            }
            if (_down.Count > 0) _lastTouch = Time.unscaledTime;
            return _down;
        }
    }
}
