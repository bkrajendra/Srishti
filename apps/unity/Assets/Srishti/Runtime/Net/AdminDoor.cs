using System;
using Srishti.Core.Net;
using UnityEngine;

namespace Srishti.Runtime.Net
{
    /// <summary>
    /// Whether this viewer may change the world. The host decides: it is asked on every connection, with the
    /// saved token if there is one, and a token is only kept once the host has accepted it.
    /// </summary>
    public sealed class AdminDoor
    {
        const float AskAgainSeconds = 10;
        const string NoLongerAccepted = "The host no longer accepts the admin token. Sign in again.";

        HostAddress _host;
        HostApi _api;
        bool _isDue, _asking;
        float _askAt;

        public AdminAccess Access { get; private set; }
        /// <summary>The controls that change the world may be shown.</summary>
        public bool IsOpen => Access is AdminAccess.Granted or AdminAccess.NotNeeded;
        /// <summary>Why the viewer is not signed in any more; empty when there is nothing to say.</summary>
        public string Problem { get; private set; } = "";
        public event Action Changed;

        /// <summary>Another host, or none when both are null.</summary>
        internal void Meet(HostAddress host, HostApi api)
        {
            (_host, _api, _asking) = (host, api, false);
            Recheck();
            Set(AdminAccess.Unknown);
        }

        /// <summary>The host may have restarted with another token.</summary>
        internal void Recheck() => (_isDue, _askAt) = (true, 0);

        internal void Update(bool isConnected)
        {
            if (isConnected && _isDue && !_asking && _api != null && Time.unscaledTime >= _askAt) Ask();
        }

        async void Ask()
        {
            var api = _api;
            var token = api.AdminToken;
            _asking = true;
            _askAt = Time.unscaledTime + AskAgainSeconds;
            var access = await api.Check(token);
            if (api != _api) return;
            _asking = false;
            // Signed in or out meanwhile, or no clear answer: it stays due if nothing else settled it.
            if (token != api.AdminToken || access == AdminAccess.Unknown) return;
            _isDue = false;
            if (access == AdminAccess.Locked) Lock(string.IsNullOrEmpty(token) ? "" : NoLongerAccepted);
            else Set(access);
        }

        /// <summary>Tries a token at the host. Null when it was accepted, else what to tell the viewer.</summary>
        public async Awaitable<string> SignIn(string token)
        {
            var (host, api) = (_host, _api);
            token = token?.Trim();
            if (string.IsNullOrEmpty(token)) return "Enter the admin token.";
            if (api == null) return "Not connected to the host.";
            var access = Admin.CanBeToken(token) ? await api.Check(token) : AdminAccess.Locked;
            if (api != _api) return "The host was changed meanwhile.";
            if (access == AdminAccess.Locked) return "The host did not accept this token.";
            if (access == AdminAccess.Unknown) return "The host did not answer. Try again.";
            SavedHost.SetToken(host, token);
            api.AdminToken = token;
            _isDue = false;
            Set(access);
            return null;
        }

        /// <summary>Forgets the token on this computer.</summary>
        public void SignOut()
        {
            Lock("");
            Recheck();
        }

        /// <summary>The host answered a command with 401.</summary>
        public void Refused(HostApi by)
        {
            if (by == _api && Access != AdminAccess.Locked) Lock(NoLongerAccepted);
        }

        void Lock(string problem)
        {
            if (_api != null)
            {
                SavedHost.SetToken(_host, null);
                _api.AdminToken = null;
            }
            Set(AdminAccess.Locked, problem);
        }

        void Set(AdminAccess access, string problem = "")
        {
            if (access == Access && problem == Problem) return;
            (Access, Problem) = (access, problem);
            Changed?.Invoke();
        }
    }
}
