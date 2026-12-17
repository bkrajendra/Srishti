// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using System.Globalization;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>Readable names for what the host sends as ids, as in the web observer (apps/web/src/ui/narrate.ts).</summary>
    public static class Wording
    {
        static readonly Dictionary<string, string> Recipes = new()
        {
            ["stone_tool"] = "a stone tool",
            ["brick"] = "sun-dried bricks",
            ["lean_to"] = "a lean-to",
            ["brick_hut"] = "a brick hut",
            ["store_pit"] = "a storage pit",
            ["field"] = "a planted field",
            ["pen"] = "an animal pen",
            ["palisade"] = "a palisade",
            ["cord"] = "cord",
            ["stone_axe"] = "a stone axe",
            ["digging_stick"] = "a digging stick",
            ["workshop"] = "a workshop",
            ["kiln"] = "a kiln",
            ["pot"] = "fired pots",
            ["copper"] = "copper from ore",
            ["copper_axe"] = "a copper axe",
            ["wheel"] = "a wheel",
            ["cart"] = "a cart",
            ["tally"] = "a tally stick",
            ["records"] = "a record house",
        };

        /// <summary>One and many of what can be carried; those missing are the same in both.</summary>
        static readonly Dictionary<ResourceKind, (string One, string Many)> Countable = new()
        {
            [ResourceKind.Brick] = ("brick", "bricks"),
            [ResourceKind.StoneTool] = ("stone tool", "stone tools"),
            [ResourceKind.Cord] = ("cord", "cords"),
            [ResourceKind.StoneAxe] = ("stone axe", "stone axes"),
            [ResourceKind.DiggingStick] = ("digging stick", "digging sticks"),
            [ResourceKind.Pot] = ("pot", "pots"),
            [ResourceKind.CopperAxe] = ("copper axe", "copper axes"),
            [ResourceKind.Wheel] = ("wheel", "wheels"),
            [ResourceKind.Cart] = ("cart", "carts"),
            [ResourceKind.TallyStick] = ("tally stick", "tally sticks"),
        };

        /// <summary>Digits grouped as in India: 12,34,567.</summary>
        static readonly NumberFormatInfo Grouped = new() { NumberGroupSizes = new[] { 3, 2 }, NumberGroupSeparator = ",", NumberDecimalSeparator = ".", NegativeSign = "-" };

        /// <summary>With its article: "a kiln".</summary>
        public static string Recipe(string id) => id == null ? "something" : Recipes.TryGetValue(id, out var name) ? name : HudText.Words(id);

        /// <summary>Without its article: "kiln".</summary>
        public static string Thing(string id)
        {
            var name = Recipe(id);
            return name.StartsWith("an ", StringComparison.Ordinal) ? name[3..] : name.StartsWith("a ", StringComparison.Ordinal) ? name[2..] : name;
        }

        /// <summary>"3 berries", "a stone tool", "1 clay".</summary>
        public static string Goods(ResourceKind kind, int count)
        {
            if (!Countable.TryGetValue(kind, out var name)) return $"{count} {HudText.Words(kind)}";
            return count == 1 ? $"a {name.One}" : $"{count} {name.Many}";
        }

        /// <summary>"stone tools", with no number.</summary>
        public static string Goods(ResourceKind kind) => Countable.TryGetValue(kind, out var name) ? name.Many : HudText.Words(kind);

        public static string Role(Role role) => role == Protocol.Role.RitualLeader ? "keeper of rites" : HudText.Words(role);

        public static string Goal(GoalKind goal) => goal switch
        {
            GoalKind.ProvideFamily => "provide for the family",
            GoalKind.MasterCraft => "get better at making things",
            GoalKind.BuildShelter => "build and keep up shelter",
            GoalKind.TeachOthers => "teach others",
            GoalKind.BeWithPeople => "be among people",
            GoalKind.Explore => "explore",
            GoalKind.HonourBelief => "keep the rites",
            _ => "do something new",
        };

        /// <summary>A goal as a whole settlement's focus.</summary>
        public static string Priority(GoalKind goal) => goal switch
        {
            GoalKind.ProvideFamily => "filling the stores",
            GoalKind.MasterCraft => "getting better at crafts",
            GoalKind.BuildShelter => "building homes",
            GoalKind.TeachOthers => "teaching skills",
            GoalKind.BeWithPeople => "time together",
            GoalKind.Explore => "ranging further",
            GoalKind.HonourBelief => "the rites",
            _ => "something new",
        };

        /// <summary>What a belief explains: "Tesu, who sends sickness".</summary>
        public static string Cause(Cause cause) => cause switch
        {
            Protocol.Cause.Drought => "who holds back the rain and the fruit",
            Protocol.Cause.Sickness => "who sends sickness",
            Protocol.Cause.Death => "who takes the dead",
            Protocol.Cause.Predator => "who sends the wolves",
            _ => "who is behind it all",
        };

        public static string Norm(Norm norm) => norm switch
        {
            Protocol.Norm.ShareWithKin => "food is shared with one's own",
            Protocol.Norm.LeaveOthersStores => "another home's store is theirs",
            _ => "an unwritten rule",
        };

        public static string Trigger(Trigger trigger) => trigger switch
        {
            Protocol.Trigger.Lead => "newly chosen to lead",
            Protocol.Trigger.Bereaved => "grieving",
            Protocol.Trigger.Quarrel => "after a quarrel",
            Protocol.Trigger.Discovered => "after a discovery",
            Protocol.Trigger.Reconsider => "taking stock",
            _ => "thinking",
        };

        /// <summary>A cause of death as a heading, from its wire name.</summary>
        public static string Death(string cause) => cause switch
        {
            "starvation" => "Hunger",
            "dehydration" => "Thirst",
            "predation" => "Predators",
            _ => HudText.Capital(HudText.Words(cause)),
        };

        public static string Count(long number) => number.ToString("N0", Grouped);

        /// <summary>"1 child", "3 children".</summary>
        public static string Count(long number, string one, string many = null) => $"{Count(number)} {(number == 1 ? one : many ?? one + "s")}";

        /// <summary>To the paisa from ₹1 up, with more digits for the tiny cost of a single call.</summary>
        public static string Rupees(double amount)
        {
            if (amount == 0) return "₹0";
            if (Math.Abs(amount) < 0.0001) return "<₹0.0001";
            if (Math.Abs(amount) >= 1) return "₹" + amount.ToString("N2", Grouped);
            var decimals = Math.Clamp(1 - (int)Math.Floor(Math.Log10(Math.Abs(amount))), 0, 15);
            return "₹" + Math.Round(amount, decimals).ToString("0.######", CultureInfo.InvariantCulture);
        }

        /// <summary>Counted from 1, as in the status bar.</summary>
        public static long Day(long tick, WorldStatus status) => tick / Math.Max(1, status.TicksPerDay) + 1;

        /// <summary>"Day 12, 06:30".</summary>
        public static string When(long tick, WorldStatus status)
        {
            var day = Math.Max(1, status.TicksPerDay);
            return $"Day {tick / day + 1}, {HudText.Clock((int)(tick % day * 1440 / day))}";
        }
    }
}
