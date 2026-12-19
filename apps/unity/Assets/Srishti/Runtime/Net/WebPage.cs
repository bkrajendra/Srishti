using Srishti.Core.Net;
using UnityEngine;

namespace Srishti.Runtime.Net
{
    /// <summary>The web page the client runs in, if it does.</summary>
    public static class WebPage
    {
        public static bool IsOne => Application.platform == RuntimePlatform.WebGLPlayer;

        /// <summary>The host beside the page; null outside a browser.</summary>
        public static string Host => IsOne ? HostAddress.BesidePage(Application.absoluteURL) : null;
    }
}
