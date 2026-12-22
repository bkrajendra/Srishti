using System;

namespace Srishti.Core.Net
{
    /// <summary>
    /// Where a host lives. Accepts what people type: <c>host:port</c>, http(s) or ws(s) addresses, with or
    /// without a base path (a host served behind a proxy under <c>/live</c>, for example). A pasted stream
    /// address (<c>…/v1/world/stream</c>) is understood too. Query strings and fragments are ignored.
    /// </summary>
    public sealed class HostAddress
    {
        /// <summary>The public world. A host of one's own is set in Settings, or with <c>-srishti-host</c>.</summary>
        public const string Default = "https://srishti.rajendrakhope.com/live";
        /// <summary>What a host started on this computer answers at.</summary>
        public const string Local = "127.0.0.1:8080";
        const string PublicHost = "srishti.rajendrakhope.com";
        const string StreamPath = "v1/world/stream";

        /// <summary>For API calls, with the base path; ends with a slash, so relative paths such as <c>v1/world/pause</c> stay under it.</summary>
        public Uri Http { get; }
        public Uri Stream { get; }
        /// <summary>Names this host for saved settings: host and port, plus the base path when there is one.</summary>
        public string Key { get; }

        HostAddress(string scheme, string host, int port, string basePath)
        {
            Http = new UriBuilder(scheme, host, port, basePath).Uri;
            Stream = new UriBuilder(scheme == "https" ? "wss" : "ws", host, port, basePath + StreamPath).Uri;
            Key = basePath == "/" ? Http.Authority : Http.Authority + basePath.TrimEnd('/');
        }

        public static bool TryParse(string text, out HostAddress address)
        {
            address = null;
            text = text?.Trim();
            if (string.IsNullOrEmpty(text)) return false;
            if (!text.Contains("://")) text = "http://" + text;
            if (!Uri.TryCreate(text, UriKind.Absolute, out var uri) || uri.Host.Length == 0) return false;
            string scheme;
            switch (uri.Scheme)
            {
                case "http":
                case "ws":
                    scheme = "http";
                    break;
                case "https":
                case "wss":
                    scheme = "https";
                    break;
                default:
                    return false;
            }
            var basePath = BasePath(uri.AbsolutePath);
            // The public site has its landing page at the root and the world under /live, over https only.
            if (basePath == "/" && uri.IsDefaultPort && uri.Host == PublicHost) return TryParse(Default, out address);
            address = new HostAddress(scheme, uri.Host, uri.Port > 0 ? uri.Port : scheme == "https" ? 443 : 80, basePath);
            return true;
        }

        /// <summary>The host that belongs to a web page: on the same site, under <c>/live</c>. Null for a page that is on none.</summary>
        public static string BesidePage(string page) =>
            Uri.TryCreate(page, UriKind.Absolute, out var uri) && uri.Scheme is "http" or "https" ? uri.GetLeftPart(UriPartial.Authority) + "/live" : null;

        /// <summary>The path a host is served under, starting and ending with a slash.</summary>
        static string BasePath(string path)
        {
            path = path.TrimEnd('/');
            if (path.EndsWith("/" + StreamPath, StringComparison.OrdinalIgnoreCase)) path = path[..^(StreamPath.Length + 1)];
            path = path.TrimEnd('/');
            return path.Length == 0 ? "/" : (path.StartsWith("/") ? path : "/" + path) + "/";
        }
    }
}
