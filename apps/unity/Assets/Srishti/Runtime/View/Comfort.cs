using System.Runtime.InteropServices;

namespace Srishti.Runtime.View
{
    /// <summary>What someone has asked of all programs on this computer.</summary>
    public static class Comfort
    {
        static bool? _lessMotion;

        /// <summary>Animations are switched off in Windows, or less motion is asked for in the browser.</summary>
        public static bool LessMotion => _lessMotion ??= Ask();

#if UNITY_WEBGL && !UNITY_EDITOR
        [DllImport("__Internal")] static extern int SrishtiLessMotion();

        static bool Ask() => SrishtiLessMotion() != 0;
#elif UNITY_STANDALONE_WIN || UNITY_EDITOR_WIN
        const uint GetClientAreaAnimation = 0x1042;

        [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint action, uint parameter, ref int value, uint change);

        static bool Ask()
        {
            var animates = 1;
            return SystemParametersInfoW(GetClientAreaAnimation, 0, ref animates, 0) && animates == 0;
        }
#else
        static bool Ask() => false;
#endif
    }
}
