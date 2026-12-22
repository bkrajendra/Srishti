using System;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.Net
{
    /// <summary>
    /// What the program was started with: <c>-srishti-host address</c>, <c>-srishti-tour</c> to go on the
    /// drone tour as soon as a world is there, and <c>-srishti-fps 30</c> to draw no more frames than that,
    /// which leaves room for a program that streams the picture. A web page starts the tour with <c>?tour</c>.
    /// </summary>
    public static class LaunchOptions
    {
        const int LeastFps = 10, MostFps = 240, LeastLoop = 60;

        public static string Host => Value("-srishti-host");
        public static bool Tour => WebPage.IsOne ? HasQuery("tour") : Array.IndexOf(Environment.GetCommandLineArgs(), "-srishti-tour") >= 0;

        static string Value(string option)
        {
            var args = Environment.GetCommandLineArgs();
            var at = Array.IndexOf(args, option);
            return at >= 0 && at + 1 < args.Length ? args[at + 1] : null;
        }

        static bool HasQuery(string name)
        {
            if (!Uri.TryCreate(Application.absoluteURL, UriKind.Absolute, out var page)) return false;
            foreach (var part in page.Query.TrimStart('?').Split('&'))
                if (part == name || part.StartsWith(name + "=", StringComparison.Ordinal)) return true;
            return false;
        }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void LimitFrames()
        {
            if (Value("-srishti-fps") is not { } asked) return;
            if (!int.TryParse(asked, out var fps) || fps < LeastFps || fps > MostFps)
            {
                Debug.LogWarning($"-srishti-fps takes a number from {LeastFps} to {MostFps}, not {asked}");
                return;
            }
            QualitySettings.vSyncCount = 0;
            // The game runs on at 60 or more and draws only some of its frames: held to 30 itself, it now and
            // then waited 0.4 s for the graphics card (seen in the Editor, on a GTX 1050 Ti).
            var every = (LeastLoop + fps - 1) / fps;
            Application.targetFrameRate = fps * every;
            OnDemandRendering.renderFrameInterval = every;
        }
    }
}
