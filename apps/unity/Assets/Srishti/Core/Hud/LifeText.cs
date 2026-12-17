// The only static here is a list that never changes, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>What someone remembers, knows, says and believes, in words, as in the web observer (apps/web/src/ui/narrate.ts).</summary>
    public static class LifeText
    {
        /// <summary>The words worth showing first.</summary>
        static readonly string[] EverydayWords = { "wolf", "water", "berries", "fire", "mother", "stone", "deer" };

        /// <summary>A personal memory, to follow "Remembers".</summary>
        public static string Recall(MemoryItem m, Func<long, string> who)
        {
            var other = m.About is long about ? who(about) : "someone";
            var thing = string.IsNullOrEmpty(m.Detail) ? "something" : Wording.Recipe(m.Detail);
            return m.Kind switch
            {
                MemoryKind.ChildBorn => $"the birth of {other}",
                MemoryKind.Bereaved => $"losing {other}",
                MemoryKind.Partnered => $"pairing with {other}",
                MemoryKind.Discovered => $"first making {thing}",
                MemoryKind.WasTaught => $"{other} teaching them {thing}",
                MemoryKind.Taught => $"teaching {other} {thing}",
                MemoryKind.Built => $"finishing {thing}",
                MemoryKind.Quarrel => $"a quarrel with {other}",
                MemoryKind.Injured => "being hurt on a hunt",
                MemoryKind.HuntedWell => "a good hunt",
                MemoryKind.WasHelped => $"{other} sharing with them",
                MemoryKind.Robbed => $"{other} taking food from their home",
                MemoryKind.Gathered => string.IsNullOrEmpty(m.Detail) ? $"mourning {other}" : $"a rite for {m.Detail}",
                MemoryKind.Fought => $"coming to blows with {other}",
                MemoryKind.SawKilling => $"seeing {other} killed",
                MemoryKind.DroveOff => $"driving off a wolf with {other}",
                _ => "something they cannot put in words",
            };
        }

        public static string KnowsOf(IReadOnlyCollection<Lore> lore, Func<long, string> who)
        {
            var food = lore?.Where(l => l.Topic == Topic.Food).ToList();
            if (food == null || food.Count == 0) return "no food places in mind";
            var line = Wording.Count(food.Count, "food place");
            var heard = food.Where(l => l.HeardFrom != null).ToList();
            if (heard.Count == 0) return line;
            var far = heard.Max(l => l.Hops);
            return $"{line}, {heard.Count} heard from {string.Join(" and ", heard.Select(l => l.HeardFrom.Value).Distinct().Take(2).Select(who))}"
                + (far > 1 ? $" (up to {far} tellings away)" : "");
        }

        /// <summary>A warning about a predator heard in the last <paramref name="fresh"/> ticks, or null.</summary>
        public static string WarnedBy(IEnumerable<Lore> lore, long now, long fresh, Func<long, string> who)
        {
            var last = lore?.Where(l => l.Topic == Topic.Danger && l.HeardFrom != null && now < l.SeenTick + fresh).OrderByDescending(l => l.SeenTick).FirstOrDefault();
            return last == null ? null : $"warned of a wolf by {who(last.HeardFrom.Value)}";
        }

        /// <summary>"wolf: tesu, water: mika".</summary>
        public static string Words(IReadOnlyDictionary<string, string> lexicon, int most = 4)
        {
            var words = EverydayWords.Where(w => lexicon != null && lexicon.TryGetValue(w, out var said) && !string.IsNullOrEmpty(said)).Take(most).Select(w => $"{w}: {lexicon[w]}").ToList();
            return words.Count > 0 ? string.Join(", ", words) : "no words yet";
        }

        /// <summary>Strongest first: "Tesu, who sends sickness (strong)"; null without any.</summary>
        public static string Believes(IReadOnlyDictionary<string, Belief> beliefs) =>
            beliefs == null || beliefs.Count == 0 ? null
                : string.Join("; ", beliefs.OrderByDescending(b => b.Value.Strength).Select(b => $"{b.Key}, {Wording.Cause(b.Value.Cause)} ({Firmness(b.Value.Strength)})"));

        static string Firmness(float strength) => strength >= 0.7f ? "strong" : strength >= 0.35f ? "firm" : "faint";

        /// <summary>The norms held at least a little firmly; null without any.</summary>
        public static string HoldsTo(IReadOnlyDictionary<string, float> norms)
        {
            var held = norms?.Where(n => n.Value >= 0.2f).Select(n => Wording.Norm(n.Key switch
            {
                "share_with_kin" => Norm.ShareWithKin,
                "leave_others_stores" => Norm.LeaveOthersStores,
                _ => Norm.Unknown,
            })).Distinct().ToList();
            return held == null || held.Count == 0 ? null : string.Join("; ", held);
        }

        /// <summary>"12 meals, 40 gathered, 2 of 5 hunts".</summary>
        public static string SoFar(LifeStats s)
        {
            var parts = new List<string> { Wording.Count(s.Meals, "meal"), $"{Wording.Count(s.Gathered)} gathered" };
            if (s.Hunts > 0) parts.Add($"caught something on {s.Kills} of {Wording.Count(s.Hunts, "hunt")}");
            if (s.Warnings > 0) parts.Add($"{Wording.Count(s.Warnings, "warning")} called");
            if (s.Told > 0) parts.Add($"{Wording.Count(s.Told, "place")} passed on");
            if (s.Trades > 0) parts.Add($"{Wording.Count(s.Trades, "trade")} ({Wording.Count(s.FoodByTrade)} food got by trading)");
            if (s.Fights > 0) parts.Add(Wording.Count(s.Fights, "fight"));
            if (s.Defended > 0) parts.Add($"{Wording.Count(s.Defended, "wolf", "wolves")} faced");
            return string.Join(", ", parts);
        }
    }
}
