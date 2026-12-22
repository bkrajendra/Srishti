using Srishti.Core.Tour;
using Srishti.Runtime.View;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;
using Cursor = UnityEngine.Cursor;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// The screen on a drone tour: the panels and the pointer are gone, a caption names each place, notices
    /// still tell the news, and a button to stop comes up while someone is at the mouse or the screen.
    /// </summary>
    sealed class TourScreen
    {
        const float ButtonSeconds = 3;
        /// <summary>A little longer than the fade in Hud.uss.</summary>
        const float FadeSeconds = 1;

        readonly VisualElement _hud, _caption;
        readonly Label _title, _detail;
        readonly Button _start, _stop;
        readonly CameraRig _rig;
        Shot _named;
        Vector2 _pointer;
        float _buttonUntil, _captionGoneAt;
        bool _isOn;

        public TourScreen(VisualElement hud, CameraRig rig)
        {
            (_hud, _rig) = (hud, rig);
            _caption = hud.Q("tour-caption");
            _title = hud.Q<Label>("tour-title");
            _detail = hud.Q<Label>("tour-detail");
            _start = hud.Q<Button>("tour");
            _stop = hud.Q<Button>("tour-stop");
            _start.clicked += rig.StartTour;
            _stop.clicked += rig.StopTour;
        }

        public void Update(bool worldShown)
        {
            _start.SetEnabled(worldShown);
            if (_rig.IsTouring != _isOn) Show(_rig.IsTouring);
            if (!_isOn) return;
            if (IsTouched()) _buttonUntil = Time.unscaledTime + ButtonSeconds;
            var asked = Time.unscaledTime < _buttonUntil;
            Parts.Show(_stop, asked);
            Cursor.visible = asked;

            var shot = _rig.TourCaption;
            if (shot != null && shot != _named)
            {
                _title.text = shot.Title;
                _detail.text = shot.Detail;
                Parts.Show(_detail, shot.Detail.Length > 0);
            }
            if (shot == null && _named != null) _captionGoneAt = Time.unscaledTime + FadeSeconds;
            _named = shot;
            _caption.EnableInClassList("asleep", shot == null);
            _caption.EnableInClassList("gone", shot == null && Time.unscaledTime > _captionGoneAt);
        }

        void Show(bool isOn)
        {
            _isOn = isOn;
            _hud.EnableInClassList("touring", isOn);
            _named = null;
            _captionGoneAt = 0;
            _buttonUntil = isOn ? Time.unscaledTime + ButtonSeconds : 0;
            Parts.Show(_stop, isOn);
            _caption.AddToClassList("asleep");
            _caption.AddToClassList("gone");
            Cursor.visible = true;
            // It may have been hidden for a clean picture.
            if (!isOn) Parts.Show(_hud, true);
        }

        /// <summary>The mouse moved or something was pressed since the last look.</summary>
        bool IsTouched()
        {
            var touched = Touchscreen.current?.primaryTouch.press.isPressed ?? false;
            if (Mouse.current is not { } mouse) return touched;
            var at = mouse.position.ReadValue();
            touched |= (at - _pointer).sqrMagnitude > 4 || mouse.leftButton.isPressed;
            _pointer = at;
            return touched;
        }
    }
}
