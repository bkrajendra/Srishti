using System.Linq;

namespace Srishti.Core.Net
{
    /// <summary>What this viewer may do at the host.</summary>
    public enum AdminAccess
    {
        /// <summary>The host has not said yet; counts as watching only.</summary>
        Unknown,
        /// <summary>Watching only: the host wants an admin token.</summary>
        Locked,
        /// <summary>The host accepted this viewer's token.</summary>
        Granted,
        /// <summary>The host has no token; anyone who reaches it may change the world.</summary>
        NotNeeded,
    }

    public static class Admin
    {
        /// <summary>
        /// Reads the host's answer to a step of no ticks. The host looks at the token first (401), and only
        /// then refuses the step (422), so asking never changes the world. Any other answer, such as that of a
        /// proxy in between, says nothing about the token.
        /// </summary>
        public static AdminAccess Read(long status, bool withToken) => status switch
        {
            401 => AdminAccess.Locked,
            422 => withToken ? AdminAccess.Granted : AdminAccess.NotNeeded,
            _ => AdminAccess.Unknown,
        };

        /// <summary>Whether the text can be sent as a token at all: visible ASCII, no spaces.</summary>
        public static bool CanBeToken(string text) => !string.IsNullOrEmpty(text) && text.All(c => c > ' ' && c < 127);
    }
}
