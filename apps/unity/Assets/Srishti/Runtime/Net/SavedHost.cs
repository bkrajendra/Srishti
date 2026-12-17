using Srishti.Core.Net;
using UnityEngine;

namespace Srishti.Runtime.Net
{
    /// <summary>
    /// The host address and its admin token as this computer remembers them. PlayerPrefs are plain text in
    /// the user's profile; on Windows, the registry.
    /// </summary>
    public static class SavedHost
    {
        const string AddressKey = "srishti.host", TokenKey = "srishti.admin-token@";

        /// <summary>Null when none was saved.</summary>
        public static string Address
        {
            get => PlayerPrefs.GetString(AddressKey, "") is { Length: > 0 } saved ? saved : null;
            set => Put(AddressKey, value);
        }

        /// <summary>Each host has its own, so that one host's token is never sent to another.</summary>
        public static string Token(HostAddress host) => PlayerPrefs.GetString(TokenKey + host.Http.Authority, "");

        public static void SetToken(HostAddress host, string token) => Put(TokenKey + host.Http.Authority, token);

        static void Put(string key, string value)
        {
            if (string.IsNullOrWhiteSpace(value)) PlayerPrefs.DeleteKey(key);
            else PlayerPrefs.SetString(key, value.Trim());
            PlayerPrefs.Save();
        }
    }
}
