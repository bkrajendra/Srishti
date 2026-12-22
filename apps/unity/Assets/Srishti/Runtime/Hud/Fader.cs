using System.Collections.Generic;
using Srishti.Core.Hud;
using Srishti.Runtime.View;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>Fades the panels when nobody is at them, and brings them back on any movement.</summary>
    public sealed class Fader
    {
        /// <summary>A little longer than the fade in Hud.uss.</summary>
        const float FadeSeconds = 0.36f;
        const string FadeKey = "srishti.panels.fade", IdleKey = "srishti.panels.idle-seconds";

        public static readonly int[] IdleChoices = { 2, 4, 8, 15, 30 };

        sealed class Panel
        {
            public VisualElement Element;
            public bool Stays, Hovered;
            public float FadedAt = float.PositiveInfinity;
        }

        readonly List<Panel> _panels = new();
        readonly Presence _presence = new();
        Vector2 _pointer;

        public bool IsOn { get; private set; } = PlayerPrefs.GetInt(FadeKey, 1) != 0;
        public int IdleSeconds { get; private set; } = PlayerPrefs.GetInt(IdleKey, 4);

        public void Choose(bool isOn, int idleSeconds)
        {
            (IsOn, IdleSeconds) = (isOn, idleSeconds);
            PlayerPrefs.SetInt(FadeKey, isOn ? 1 : 0);
            PlayerPrefs.SetInt(IdleKey, idleSeconds);
            PlayerPrefs.Save();
        }

        /// <param name="stays">It is being read, so it only fades when the viewer is elsewhere.</param>
        public void Add(VisualElement element, bool stays = false)
        {
            var panel = new Panel { Element = element, Stays = stays };
            element.AddToClassList("fade");
            element.RegisterCallback<PointerEnterEvent>(_ => panel.Hovered = true);
            element.RegisterCallback<PointerLeaveEvent>(_ => panel.Hovered = false);
            _panels.Add(panel);
        }

        /// <summary>Changes whether a panel only fades when the viewer is elsewhere.</summary>
        public void Keep(VisualElement element, bool stays) => _panels.Find(p => p.Element == element).Stays = stays;

        /// <param name="awake">The viewer has had nothing to do so far, which is not being idle.</param>
        public void Update(VisualElement focused, bool awake = false)
        {
            var isActive = awake || (Keyboard.current?.anyKey.isPressed ?? false) || (Touchscreen.current?.primaryTouch.press.isPressed ?? false);
            var isHere = Application.isFocused;
            // A finger leaves no pointer behind that could be elsewhere.
            if (Mouse.current is { } mouse && !Fingers.SpeakForMouse)
            {
                var at = mouse.position.ReadValue();
                isActive |= at != _pointer || mouse.leftButton.isPressed || mouse.rightButton.isPressed || mouse.middleButton.isPressed || mouse.scroll.ReadValue() != Vector2.zero;
                _pointer = at;
                isHere &= at.x >= 0 && at.y >= 0 && at.x < Screen.width && at.y < Screen.height;
            }
            _presence.Advance(Time.unscaledTimeAsDouble, isActive, isHere, IsOn, IdleSeconds);
            foreach (var panel in _panels)
            {
                var fades = _presence.Now == Presence.State.Away
                    || _presence.Now == Presence.State.Asleep && !panel.Stays && !panel.Hovered && !(focused != null && panel.Element.Contains(focused));
                if (!fades) panel.FadedAt = float.PositiveInfinity;
                else if (float.IsInfinity(panel.FadedAt)) panel.FadedAt = Time.unscaledTime;
                panel.Element.EnableInClassList("asleep", fades);
                // Once it can't be seen it isn't drawn, nor in the way of a click on the world.
                panel.Element.EnableInClassList("gone", Time.unscaledTime - panel.FadedAt > FadeSeconds);
            }
        }
    }
}
