using System.Runtime.InteropServices;

namespace Srishti.Runtime.View
{
    /// <summary>What someone has asked of all programs on this computer.</summary>
    public static class Comfort
    {
        static bool? _lessMotion, _byTouch;

        /// <summary>Animations are switched off in Windows, or less motion is asked for in the browser.</summary>
        public static bool LessMotion => _lessMotion ??= Ask();
        /// <summary>Fingers are the main way to point here. A tablet's browser may call itself a computer, so it is asked.</summary>
        public static bool ByTouch => _byTouch ??= AskTouch();

        /// <summary>Height of the view in a web page's pixels, which look about the same size on every device.</summary>
        public static float PageHeight => AskHeight();

#if UNITY_WEBGL && !UNITY_EDITOR
        [DllImport("__Internal")] static extern int SrishtiLessMotion();

        [DllImport("__Internal")] static extern int SrishtiByTouch();

        static bool Ask() => SrishtiLessMotion() != 0;
        [DllImport("__Internal")] static extern int SrishtiPageHeight();

        static bool AskTouch() => SrishtiByTouch() != 0;
        static float AskHeight() => SrishtiPageHeight();
#elif UNITY_STANDALONE_WIN || UNITY_EDITOR_WIN
        const uint GetClientAreaAnimation = 0x1042;

        [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint action, uint parameter, ref int value, uint change);

        static bool Ask()
        {
            var animates = 1;
            return SystemParametersInfoW(GetClientAreaAnimation, 0, ref animates, 0) && animates == 0;
        }

        static bool AskTouch() => false;
        static float AskHeight() => UnityEngine.Screen.height;
#else
        static bool Ask() => false;
        static bool AskTouch() => UnityEngine.Application.isMobilePlatform;
        static float AskHeight() => UnityEngine.Screen.height;
#endif
    }
}
