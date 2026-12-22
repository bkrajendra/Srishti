using System;
using Srishti.Core.Net;
using Srishti.Runtime.Net;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>The Admin part of Settings: a token to sign in with, or the way out again.</summary>
    sealed class AdminSignIn
    {
        readonly AdminDoor _door;
        readonly Action<string> _say;
        readonly VisualElement _form;
        readonly TextField _token;
        readonly Button _signIn, _signOut;
        readonly Label _state, _problem;
        bool _asking;

        public AdminSignIn(VisualElement hud, AdminDoor door, Action<string> say)
        {
            (_door, _say) = (door, say);
            _form = hud.Q("admin-form");
            _token = hud.Q<TextField>("token");
            _signIn = hud.Q<Button>("sign-in");
            _signOut = hud.Q<Button>("sign-out");
            _state = hud.Q<Label>("admin-state");
            _problem = hud.Q<Label>("admin-problem");
            hud.Q<Label>("token-note").text = "Once the host accepts it, the token is saved for this host "
                + (WebPage.IsOne ? "in this browser as plain, unencrypted text." : "on this computer as plain, unencrypted text in your user profile.")
                + " Signing out removes it.";
            _signIn.clicked += SignIn;
            _signOut.clicked += door.SignOut;
            _token.RegisterCallback<KeyDownEvent>(e => AdminForms.OnEnter(e, SignIn), TrickleDown.TrickleDown);
            Refresh();
        }

        public void Focus() => _token.Focus();

        /// <summary>Settings was opened or closed: nothing half typed stays.</summary>
        public void Clear()
        {
            _token.SetValueWithoutNotify("");
            AdminForms.Tell(_problem, _door.Problem);
        }

        public void Refresh()
        {
            Parts.Show(_form, !_door.IsOpen);
            Parts.Show(_signOut, _door.Access == AdminAccess.Granted);
            _state.text = _door.Access switch
            {
                AdminAccess.Granted => "Signed in. You can run the clock and change the world.",
                AdminAccess.NotNeeded => "This host has no admin token: anyone who reaches it can change the world.",
                AdminAccess.Locked => "You are watching. Sign in to run the clock and change the world.",
                _ => "Waiting for the host.",
            };
            AdminForms.Tell(_problem, _door.Problem);
        }

        async void SignIn()
        {
            if (_asking) return;
            _asking = true;
            _signIn.SetEnabled(false);
            AdminForms.Tell(_problem, "");
            try
            {
                var problem = await _door.SignIn(_token.value);
                if (problem == null)
                {
                    Clear();
                    _say("Signed in.");
                }
                else AdminForms.Tell(_problem, problem);
            }
            finally
            {
                _asking = false;
                _signIn.SetEnabled(true);
            }
        }
    }
}
