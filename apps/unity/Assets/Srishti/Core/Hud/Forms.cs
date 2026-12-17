using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>One model a person can be given to think with.</summary>
    public readonly struct ModelChoice
    {
        /// <summary>Null for the world default.</summary>
        public readonly string Id;
        public readonly string Label;
        public readonly bool IsAvailable;
        /// <summary>Why it cannot be used now, if it cannot.</summary>
        public readonly string Reason;

        public ModelChoice(string id, string label, bool isAvailable, string reason = null) => (Id, Label, IsAvailable, Reason) = (id, label, isAvailable, reason);
    }

    /// <summary>What the forms that change the world accept, and what they say, as in the web observer (apps/web/src/ui/Spend.tsx, Limits.tsx and Mind.tsx).</summary>
    public static class Forms
    {
        public const string NeedsToken = "Admin token required: enter it in Settings.";
        public const string BadCap = "Enter an amount in ₹, or 0 for no cap.";
        public const string BadLimits = "Enter whole numbers above 0; people and animals together at most 5,000.";

        /// <summary>The host's answer to a refused change, in words for the viewer.</summary>
        public static string Refusal(long status, string message) => status == 401 ? NeedsToken : string.IsNullOrWhiteSpace(message) ? $"The host refused ({status})." : message;

        /// <summary>A monthly cap in rupees; 0 means none.</summary>
        public static bool TryCap(string text, out double rupees, out string problem)
        {
            problem = null;
            var trimmed = (text ?? "").Trim().TrimStart('₹').Trim();
            if (trimmed.Length > 0 && double.TryParse(trimmed, NumberStyles.Float, CultureInfo.InvariantCulture, out rupees) && rupees >= 0 && !double.IsInfinity(rupees)) return true;
            rupees = 0;
            problem = BadCap;
            return false;
        }

        /// <summary>New population ceilings; an empty field keeps its limit, but one of them must change.</summary>
        public static bool TryLimits(string humans, string animals, out int? maxHumans, out int? maxAnimals, out string problem)
        {
            problem = null;
            var ok = TryLimit(humans, out maxHumans) & TryLimit(animals, out maxAnimals);
            if (ok && (maxHumans != null || maxAnimals != null)) return true;
            (maxHumans, maxAnimals, problem) = (null, null, BadLimits);
            return false;
        }

        static bool TryLimit(string text, out int? limit)
        {
            limit = null;
            var trimmed = (text ?? "").Trim();
            if (trimmed.Length == 0) return true;
            if (!int.TryParse(trimmed, NumberStyles.None, CultureInfo.InvariantCulture, out var n) || n <= 0) return false;
            limit = n;
            return true;
        }

        /// <summary>The world default first, then every model the host knows; those it cannot use now say so.</summary>
        public static List<ModelChoice> Models(ModelsResponse registry)
        {
            var choices = new List<ModelChoice> { new(null, $"world default ({registry.DefaultModel})", true) };
            choices.AddRange(registry.Models.Select(m => new ModelChoice(m.Id, $"{m.Id} ({m.Provider}{(m.Available ? "" : ", unavailable")})", m.Available, m.Reason)));
            return choices;
        }

        /// <summary>Which of the choices a person thinks with now; a model the host no longer lists counts as the default.</summary>
        public static int Chosen(IReadOnlyList<ModelChoice> choices, string model)
        {
            for (var i = 0; i < choices.Count; i++)
                if (choices[i].Id == model) return i;
            return 0;
        }

        /// <summary>The population limits as they stand, or nothing when the host sets none.</summary>
        public static List<Block> Limits(WorldStatus status)
        {
            var blocks = new List<Block>();
            if (status == null || status.MaxHumans <= 0) return blocks;
            var animals = status.Animals.Values.Sum();
            blocks.Add(Block.Note($"People {Wording.Count(status.Humans)} of {Wording.Count(status.MaxHumans)} · animals {Wording.Count(animals)} of {Wording.Count(status.MaxAnimals)}"));
            if (status.Humans >= status.MaxHumans) blocks.Add(Block.Note("At the limit: no new births until someone dies or it is raised.", Tone.Fair));
            if (status.Cognition is { Enabled: true, DailyCeiling: > 0 } c)
                blocks.Add(Block.Note($"Deliberations today {Wording.Count(c.ThoughtsToday)} of {Wording.Count(c.DailyCeiling)}"
                    + (c.HeldBack > 0 ? $" · {Wording.Count(c.HeldBack)} routine held back" : "")));
            return blocks;
        }
    }
}
