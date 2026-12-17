using System;
using System.Collections.Generic;
using System.Linq;
using Srishti.Core.Protocol;

namespace Srishti.Core.Hud
{
    /// <summary>The words for the log of model calls, as in the web observer (apps/web/src/ui/LlmCalls.tsx).</summary>
    public static class CallText
    {
        /// <summary>More than this of one text is not drawn.</summary>
        const int LongestText = 6000;

        /// <param name="who">Names an entity; null leaves the thinker out, where it is clear who that is.</param>
        public static string Line(LlmCall c, WorldStatus status, Func<long, string> who)
        {
            var parts = new List<string> { $"Day {Wording.Day(c.Tick, status)}" };
            if (who != null) parts.Add(who(c.Entity));
            parts.Add(Wording.Trigger(c.Trigger));
            parts.Add(string.IsNullOrEmpty(c.FallbackFrom) ? c.Model : $"{c.Model} (fallback for {c.FallbackFrom})");
            parts.Add($"{c.TokensIn}/{c.TokensOut} tok");
            parts.Add($"{c.LatencyMs} ms");
            if (c.CostInr > 0) parts.Add(Wording.Rupees(c.CostInr));
            if (c.Attempts > 1) parts.Add("retried");
            if (!string.IsNullOrEmpty(c.FinishReason) && c.FinishReason != "stop") parts.Add($"finish {c.FinishReason}");
            return string.Join(" · ", parts);
        }

        public static string Summary(LlmCall c, Func<long, string> who) =>
            c.Outcome == CallOutcome.Accepted && c.Goal is { } goal
                ? $"{(c.Trigger == Trigger.Lead ? "settlement focus" : "goal")}: {Wording.Goal(goal)}{(c.Target is long target ? $" ({who(target)})" : "")}. “{c.Detail}”"
                : c.Detail ?? "";

        public static Tone ToneOf(CallOutcome outcome) => outcome switch
        {
            CallOutcome.Accepted => Tone.Good,
            CallOutcome.Skipped or CallOutcome.Unknown => Tone.Plain,
            CallOutcome.Rejected => Tone.Fair,
            _ => Tone.Bad,
        };

        /// <summary>"40 shown, 12,345 tokens, ₹1.20".</summary>
        public static string Total(IReadOnlyCollection<LlmCall> calls)
        {
            var cost = calls.Sum(c => c.CostInr);
            return $"{calls.Count} shown, {Wording.Count(calls.Sum(c => (long)c.TokensIn + c.TokensOut))} tokens" + (cost > 0 ? $", {Wording.Rupees(cost)}" : "");
        }

        /// <summary>All that the host kept of one call.</summary>
        public static List<Block> Details(LlmCall c)
        {
            var facts = new List<string>
            {
                DateTimeOffset.FromUnixTimeMilliseconds(c.WallMs).LocalDateTime.ToString("g"),
                $"{c.Provider}/{(string.IsNullOrEmpty(c.ModelName) ? c.Model : c.ModelName)}",
                $"prompt v{c.PromptVersion}",
                $"asked at tick {Wording.Count(c.Tick)}" + (c.AppliedTick is long applied ? $", applied at {Wording.Count(applied)}" : ""),
            };
            if (!string.IsNullOrEmpty(c.FinishReason)) facts.Add($"finish reason {c.FinishReason}");
            if (c.Attempts > 1) facts.Add($"{c.Attempts} attempts");
            if (!string.IsNullOrEmpty(c.AnsweredBy)) facts.Add($"answered by {c.AnsweredBy}");
            if (c.CostInr > 0) facts.Add($"cost {Wording.Rupees(c.CostInr)}");
            var blocks = new List<Block> { Block.Note(string.Join(" · ", facts)) };
            if (c.FromReasoning) blocks.Add(Block.Note("The reply text was empty; the answer was read from the model's reasoning.", Tone.Fair));
            if (c.Redacted) blocks.Add(Block.Note(string.IsNullOrEmpty(c.UserPrompt) ? "Text not kept: this host records metadata only." : "Text was cut to the host's size limit."));
            void Text(string name, string text)
            {
                if (string.IsNullOrEmpty(text)) return;
                blocks.Add(Block.Heading(name));
                blocks.Add(Block.Note(text.Length > LongestText ? text[..LongestText] + "\n… (more in the web observer)" : text, Tone.Quote));
            }
            Text("Reply", c.Response == "" ? "(empty: the model returned no answer text)" : c.Response);
            Text("First reply (unreadable, retried)", c.FirstResponse == "" ? "(empty)" : c.FirstResponse);
            Text("Reasoning (the model's thinking, not its answer)", c.Reasoning);
            Text("Prompt", c.UserPrompt);
            Text("System prompt", c.SystemPrompt);
            Text("Raw provider response", c.RawResponse);
            return blocks;
        }
    }
}
