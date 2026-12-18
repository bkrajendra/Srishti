using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>Asks before the program closes. Leaving only ends the watching: the host is told nothing.</summary>
    sealed class ExitPrompt
    {
        readonly VisualElement _prompt;

        public ExitPrompt(VisualElement hud)
        {
            _prompt = hud.Q("exit-prompt");
            hud.Q<Button>("exit-yes").clicked += Exit;
            hud.Q<Button>("exit-no").clicked += Close;
            // A click beside the question means no.
            _prompt.RegisterCallback<PointerDownEvent>(e =>
            {
                if (e.target == _prompt) Close();
            });
        }

        public bool IsOpen => Parts.Shown(_prompt);

        public void Open() => Parts.Show(_prompt, true);
        public void Close() => Parts.Show(_prompt, false);

        /// <summary>Enter and Escape answer the question while it is open.</summary>
        public void ReadKeys(Keyboard keys)
        {
            if (keys.escapeKey.wasPressedThisFrame) Close();
            else if (keys.enterKey.wasPressedThisFrame || keys.numpadEnterKey.wasPressedThisFrame) Exit();
        }

        static void Exit()
        {
#if UNITY_EDITOR
            UnityEditor.EditorApplication.isPlaying = false;
#else
            Application.Quit();
#endif
        }
    }
}
