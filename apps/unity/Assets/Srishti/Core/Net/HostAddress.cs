using System;

namespace Srishti.Core.Net
{
    /// <summary>Where a host lives. Accepts what people type: <c>host:port</c>, http(s) or ws(s) addresses.</summary>
    public sealed class HostAddress
    {
        public const string Default = "127.0.0.1:8080";

        /// <summary>For API calls; ends with a slash.</summary>
        public Uri Http { get; }
        public Uri Stream { get; }

        HostAddress(string scheme, string host, int port)
        {
            Http = new UriBuilder(scheme, host, port, "/").Uri;
            Stream = new UriBuilder(scheme == "https" ? "wss" : "ws", host, port, "/v1/world/stream").Uri;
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
            address = new HostAddress(scheme, uri.Host, uri.Port > 0 ? uri.Port : scheme == "https" ? 443 : 80);
            return true;
        }
    }
}
