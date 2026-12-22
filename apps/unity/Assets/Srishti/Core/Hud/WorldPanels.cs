// The only static here is a list that never changes, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Protocol;
using Srishti.Core.View;

namespace Srishti.Core.Hud
{
    /// <summary>What the rail's panels say, as in the web observer (apps/web/src/ui/shell/Panels.tsx).</summary>
    public static class WorldPanels
    {
        static readonly string[] Stages = { "infant", "child", "adolescent", "adult", "elder" };

        public static string Title(PanelId panel) => panel switch
        {
            PanelId.Overview => "World overview",
            PanelId.Nature => "Animals and land",
            PanelId.Minds => "Minds and spend",
            _ => panel.ToString(),
        };

        public static string Icon(PanelId panel) => panel switch
        {
            PanelId.Overview => "home",
            PanelId.People => "people",
            PanelId.Settlements => "settlement",
            PanelId.Nature => "paw",
            PanelId.History => "book",
            PanelId.Minds => "chart",
            _ => "sliders",
        };

        public static List<Block> Overview(WorldStatus status)
        {
            var pop = status.Population;
            var built = new List<string>(pop.Structures.OrderByDescending(s => s.Value).Select(s => $"{s.Value} × {Wording.Thing(s.Key)}"));
            if (pop.Sites > 0) built.Add($"{pop.Sites} under construction");
            if (pop.Ruins > 0) built.Add($"{pop.Ruins} in ruins");
            var blocks = new List<Block>
            {
                Block.Row("people", "Population", Wording.Count(status.Humans), new Link(PanelId.People)),
                Block.Row("paw", "Animals", Wording.Count(status.Animals.Values.Sum()), new Link(PanelId.Nature)),
                Block.Row("settlement", "Settlements", Wording.Count(pop.Settlements.Count), new Link(PanelId.Settlements)),
                Block.Row("home", "Buildings", Wording.Count(pop.Structures.Values.Sum()), new Link(PanelId.Settlements)),
                Block.Row("scroll", "Generation", Wording.Count(pop.MaxGeneration)),
                Block.Fact("Know-how", pop.Discoveries.Count == 0
                    ? "nothing discovered yet"
                    : string.Join(", ", pop.Discoveries.Select(r => $"{Wording.Thing(r)} ({(pop.Knowledge.TryGetValue(r, out var n) ? n : 0)} can)"))),
                Block.Fact("Buildings", built.Count > 0 ? string.Join(", ", built) : "none"),
                Block.Fact("Roles", pop.Roles.Count > 0 ? Roles(pop) : "none recognised yet"),
            };
            if (pop.Trade is { Exchanges: > 0 } trade) blocks.Add(Block.Fact("Trade", Trade(trade)));
            return blocks;
        }

        public static List<Block> People(WorldStatus status)
        {
            var pop = status.Population;
            var line = string.Join(", ", Stages.Where(s => pop.Stages.TryGetValue(s, out var n) && n > 0)
                .Select(s => Wording.Count(pop.Stages[s], s, s == "child" ? "children" : null)));
            if (line.Length == 0) line = "nobody";
            if (pop.Pregnancies > 0) line += $" · {pop.Pregnancies} expecting";
            return new List<Block>
            {
                Block.Numbers(("Living", Wording.Count(status.Humans)), ("Born", Wording.Count(pop.Totals.HumanBirths)), ("Died", Wording.Count(pop.Totals.HumanDeaths))),
                Block.Note($"{line} · generation {pop.MaxGeneration}"),
            };
        }

        public static List<Block> Settlements(WorldStatus status, Pick chosen)
        {
            if (status.Population.Settlements.Count == 0)
                return new List<Block> { Block.Note("None yet. People need homes and a place to come back to.") };
            return status.Population.Settlements.Select(s =>
            {
                var pick = Pick.Settlement(s.Id);
                var line = $"{s.Residents} living · {Wording.Count(s.Structures, "building")} · {Wording.Count(s.StoredFood)} food · since day {Wording.Day(s.FoundedTick, status)}";
                return Block.Item(s.Name, s.Relations.Any(r => r.AtWar) ? line + " · at war" : line, new Link(pick), pick.Equals(chosen));
            }).ToList();
        }

        public static List<Block> Nature(WorldStatus status)
        {
            var totals = status.Population.Totals;
            var blocks = new List<Block> { Block.Heading("Animals") };
            if (status.Animals.Values.Sum() == 0) blocks.Add(Block.Note("None left."));
            blocks.AddRange(Most(status.Animals).Select(a => Block.Row("paw", HudText.Capital(HudText.Words(a.Key)), Wording.Count(a.Value))));
            blocks.Add(Block.Note($"{Wording.Count(totals.AnimalBirths)} born, {Wording.Count(totals.AnimalDeaths)} died"));
            blocks.Add(Block.Heading("Land"));
            blocks.AddRange(Most(status.Resources).Select(r => Block.Row("leaf", HudText.Capital(HudText.Words(r.Key)), Wording.Count(r.Value))));
            var deaths = Most(totals.DeathsByCause).ToList();
            if (deaths.Count > 0) blocks.Add(Block.Heading("How people died"));
            blocks.AddRange(deaths.Select(d => Block.Row("moon", Wording.Death(d.Key), Wording.Count(d.Value))));
            return blocks;
        }

        public static List<Block> Minds(WorldStatus status)
        {
            if (!(status.Cognition is { Enabled: true } c)) return new List<Block> { Block.Note("Model minds are off; people decide by built-in rules.") };
            var line = $"Default model {c.DefaultModel} · {Wording.Count(c.Rejected)} refused, {Wording.Count(c.Failed)} failed, {Wording.Count(c.Skipped)} skipped · {Wording.Count(c.TokensToday)} tokens today";
            if (c.DailyCeiling > 0) line += $" · deliberations {Wording.Count(c.ThoughtsToday)} of {Wording.Count(c.DailyCeiling)}";
            var blocks = new List<Block>
            {
                Block.Numbers(("Thinking", Wording.Count(c.InFlight)), ("Waiting", Wording.Count(c.Waiting)), ("Choices", Wording.Count(c.Accepted))),
                Block.Note(line),
                Block.Heading("Model spend"),
                Block.Note($"{Wording.Rupees(c.SpentMonthInr)} {(c.MonthlyCapInr > 0 ? $"of {Wording.Rupees(c.MonthlyCapInr)}" : "(no cap)")} in {(string.IsNullOrEmpty(c.Month) ? "this month" : c.Month)} (UTC)"
                    + $" · cap from {(c.CapSource == "admin" ? "admin" : "config")}"),
            };
            if (IsAtCap(c)) blocks.Add(Block.Note("Cap reached: priced models are skipped; free models still run.", Tone.Bad));
            if (c.Fallback.Count > 0) blocks.Add(Block.Note($"Fallback order: {string.Join(" → ", c.Fallback)}"));
            blocks.AddRange(c.Models.Where(m => m.RestingSecs > 0).Select(m => Block.Note($"{m.Id} resting {m.RestingSecs} s after {Wording.Count(m.Strikes, "failure")}", Tone.Fair)));
            return blocks;
        }

        /// <param name="canExit">Not in a browser, where a tab is closed instead.</param>
        public static List<Block> Keys(bool canExit, bool canRun)
        {
            var keys = new List<Block>
            {
                Block.Fact("1 to 7", "open a panel"),
                Block.Fact("Esc", "close the panel, then the selection"),
                Block.Fact("H", "hide everything, or show it again"),
                Block.Fact("W A S D", "move; so do the arrows, faster with Shift"),
                Block.Fact("Drag", "move the land; with Alt, or right drag, turn"),
                Block.Fact("Wheel", "nearer or further"),
                Block.Fact("C, F", "go to the selection, follow it"),
                Block.Fact("G", "walk on the ground, or look from above"),
                Block.Fact("Home", "the whole world"),
                Block.Fact("T", "start or stop the drone tour"),
                Block.Fact("?", "all keys and mouse moves"),
            };
            if (canRun) keys.Insert(3, Block.Fact("Space", "play or pause"));
            if (canExit) keys.Add(Block.Fact("Ctrl + Q", "exit"));
            return keys;
        }

        /// <param name="history">Newest first.</param>
        public static List<Block> Events(IEnumerable<HistoryEvent> history, WorldStatus status, Func<long, string> who, string whenEmpty)
        {
            var blocks = history.Select(e => Block.Item(Narrator.Tell(e, who), Wording.When(e.Tick, status))).ToList();
            if (blocks.Count == 0) blocks.Add(Block.Note(whenEmpty));
            return blocks;
        }

        /// <summary>The top bar's small print.</summary>
        public static List<Block> Details(WorldStatus status)
        {
            var blocks = new List<Block> { Block.Fact("Tick", FormattableString.Invariant($"{Wording.Count(status.Tick)} · {status.MeasuredTicksPerSecond:0.#} ticks/s")) };
            if (status.Durability is { } d)
                blocks.Add(Block.Fact("Saved", HudText.Words(d.State) + (d.LastCheckpointTick is long at ? $" at tick {Wording.Count(at)}" : "") + $" ({Storage(d.Backend)})"));
            if (status.Durability?.LastError is { Length: > 0 } error) blocks.Add(Block.Note(error, Tone.Bad));
            blocks.Add(Block.Fact("Seed", $"{status.Seed}"));
            blocks.Add(Block.Fact("Simulation", $"v{status.SimVersion}"));
            blocks.Add(Block.Fact("Watching", Wording.Count(status.Observers, "viewer")));
            if (status.DroppedTicks > 0) blocks.Add(Block.Fact("Dropped", $"{Wording.Count(status.DroppedTicks)} ticks (host could not keep up)"));
            if (status.Cognition is { Enabled: true } c)
                blocks.Add(Block.Fact("Minds", $"{Wording.Count(c.Accepted)} choices, {Wording.Count(c.Rejected)} refused, {Wording.Count(c.Failed)} failed · {Wording.Count(c.TokensToday)} tokens today"));
            return blocks;
        }

        public static string Storage(string backend) => backend switch { "sqlite" => "SQLite", "postgres" => "PostgreSQL", "memory" => "Memory", _ => backend ?? "" };

        /// <summary>How worried to be about how the world is saved.</summary>
        public static Tone SavedTone(Durability d) => d?.State switch { DurabilityState.Failed => Tone.Bad, DurabilityState.Degraded => Tone.Fair, _ => Tone.Plain };

        /// <summary>"₹12.50 / ₹500.00", or null when no money is involved.</summary>
        public static string Spend(CognitionStatus c) =>
            c == null || !c.Enabled || c.SpentMonthInr <= 0 && c.MonthlyCapInr <= 0 ? null
                : Wording.Rupees(c.SpentMonthInr) + (c.MonthlyCapInr > 0 ? $" / {Wording.Rupees(c.MonthlyCapInr)}" : "");

        public static Tone SpendTone(CognitionStatus c) => c == null || c.MonthlyCapInr <= 0 ? Tone.Plain : IsAtCap(c) ? Tone.Bad : c.SpentMonthInr >= 0.8 * c.MonthlyCapInr ? Tone.Fair : Tone.Plain;

        static bool IsAtCap(CognitionStatus c) => c.MonthlyCapInr > 0 && c.SpentMonthInr >= c.MonthlyCapInr;

        static string Roles(Population pop) => string.Join(", ", pop.Roles.OrderByDescending(r => r.Value).Select(r => r.Key == "ritual_leader"
            ? $"{Wording.Count(r.Value, "keeper")} of rites"
            : Wording.Count(r.Value, HudText.Words(r.Key), r.Key == "craftsperson" ? "craftspeople" : null)));

        public static string Trade(TradeSummary trade) =>
            Wording.Count(trade.Exchanges, "swap") + (trade.Markets > 0 ? $" · {Wording.Count(trade.Markets, "meeting place")}" : "")
            + (trade.Money is { } money ? $" · {HudText.Words(money)} used as money" : "");

        static IEnumerable<KeyValuePair<string, int>> Most(Dictionary<string, int> counts) => counts.Where(c => c.Value > 0).OrderByDescending(c => c.Value);
    }
}
