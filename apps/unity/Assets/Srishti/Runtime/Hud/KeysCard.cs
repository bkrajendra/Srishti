using Srishti.Core.Hud;
using Srishti.Runtime.View;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// A see-through card listing the keys and mouse moves. It comes up by itself once, when the first world
    /// has arrived, and after that from the ? button or the ? key. The world stays live behind it.
    /// </summary>
    sealed class KeysCard
    {
        const string SeenKey = "srishti.keys-seen";

        readonly VisualElement _card;
        readonly Button _button;
        bool _offered;

        public KeysCard(VisualElement hud, Button button, bool inPage)
        {
            // "keys" is the short list in Settings.
            (_card, _button) = (hud.Q("keys-card"), button);
            var columns = _card.Q("keys-columns");
            // A phone held upright has no room for them side by side.
            columns.EnableInClassList("stacked", Comfort.ByTouch);
            if (Comfort.ByTouch) _card.Q<Label>("keys-title").text = "Moving around";
            foreach (var group in KeyHelp.Groups(inPage, Comfort.ByTouch))
            {
                var column = Parts.Box(columns, "keys-column");
                Parts.Text(column, "keys-heading", group.Title);
                foreach (var (keys, does) in group.Rows)
                {
                    var row = Parts.Box(column, "keys-row");
                    var chips = Parts.Box(row, "keys-chips");
                    foreach (var key in keys.Split(" / ")) Parts.Text(chips, "key", key);
                    Parts.Text(row, "keys-does", does);
                }
            }
            hud.Q<Button>("keys-close").clicked += Close;
            button.clicked += Toggle;
        }

        public bool IsOpen => Parts.Shown(_card);

        /// <summary>Brings the card up the first time a world is on screen on this computer.</summary>
        public void OfferOnce(bool worldShown)
        {
            if (_offered || !worldShown) return;
            _offered = true;
            if (PlayerPrefs.GetInt(SeenKey, 0) == 0) Show(true);
        }

        public void Toggle() => Show(!IsOpen);

        public void Close() => Show(false);

        /// <summary>Escape, Enter and ? put it away; every other key still reaches the world.</summary>
        public bool ReadKeys(Keyboard keys)
        {
            var asked = keys.slashKey.wasPressedThisFrame && keys.shiftKey.isPressed;
            if (!IsOpen)
            {
                if (asked) Show(true);
                return asked;
            }
            if (!asked && !keys.escapeKey.wasPressedThisFrame && !keys.enterKey.wasPressedThisFrame && !keys.numpadEnterKey.wasPressedThisFrame) return false;
            Close();
            return true;
        }

        void Show(bool open)
        {
            Parts.Show(_card, open);
            _button.EnableInClassList("chosen", open);
            if (open || PlayerPrefs.GetInt(SeenKey, 0) == 1) return;
            // Seen once it has been put away, so that a program closed while loading shows it next time.
            PlayerPrefs.SetInt(SeenKey, 1);
            PlayerPrefs.Save();
        }
    }
}
