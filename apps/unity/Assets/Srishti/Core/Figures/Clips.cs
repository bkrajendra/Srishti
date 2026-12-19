using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Figures
{
    /// <summary>A movement to show, by its name in the model, and how fast to play it.</summary>
    public readonly struct ClipChoice
    {
        public readonly string Clip;
        public readonly float Rate;

        public ClipChoice(string clip, float rate = 1)
        {
            Clip = clip;
            Rate = rate;
        }
    }

    /// <summary>
    /// How movement looks when the clock runs faster than legs can follow. At its normal speed a minute
    /// passes each second and people of true size cover about 10 m in it. Legs stop at a brisk pace and the
    /// body glides on, as in a time-lapse; far beyond that they go calmly while the land goes by. What
    /// someone does decides whether they run, never how fast the clock takes them along.
    /// </summary>
    public static class TimeLapse
    {
        /// <summary>Fastest a walk is played, over its own pace: one made in a hurry, not a frantic one.</summary>
        public const float BriskWalk = 1.9f;
        /// <summary>The same for a run.</summary>
        public const float BriskRun = 1.3f;
        /// <summary>Metres per second, for someone full grown, from which legs calm down, and at which they have.</summary>
        const float CalmFrom = 15, Calm = 40;

        /// <summary>How fast to play a movement whose feet hold the ground at <paramref name="own"/> metres per second.</summary>
        public static float Rate(float speed, float own, float least, float most)
        {
            var rate = Math.Clamp(speed / own, least, most);
            return rate + (1 - rate) * Math.Clamp((speed - CalmFrom) / (Calm - CalmFrom), 0, 1);
        }

        public static bool Runs(ActivityKind activity) => activity is ActivityKind.Flee or ActivityKind.Hunt or ActivityKind.Defend;
    }

    /// <summary>
    /// Which movement shows what a person is doing, as in the web observer (apps/web/src/world3d/humans.ts).
    /// </summary>
    public static class HumanClips
    {
        /// <summary>Every clip of the human model that can be chosen.</summary>
        public static readonly string[] All =
        {
            "idle", "walk", "run", "walk_carry", "injured", "talk", "listen", "talk_expressive", "comfort",
            "seated_idle", "craft", "sleeping", "mourn", "forage", "gather", "eat", "drink", "chop", "build",
            "hunt_ready", "curious", "frightened", "tired", "think",
        };

        // Metres per second at which the feet of an adult don't slide, at the clip's own pace.
        public const float Walk = 0.78f, Run = 2.4f, WalkCarry = 0.56f, Limp = 0.45f;

        /// <summary>Slower than this is standing.</summary>
        public const float Moving = 0.08f;
        const float BriskLimp = 1.6f;

        /// <param name="activity">Unknown before the host has said.</param>
        /// <param name="speed">Over the ground as drawn, in metres per second for someone of adult size.</param>
        /// <param name="id">Decides between two clips that show the same.</param>
        public static ClipChoice Choose(ActivityKind activity, float speed, bool injured, bool tired, long id)
        {
            if (speed <= Moving) return new ClipChoice(Standing(activity, injured, tired, id % 2 == 0));
            if (TimeLapse.Runs(activity)) return new ClipChoice("run", TimeLapse.Rate(speed, Run, 0.7f, TimeLapse.BriskRun));
            if (injured) return new ClipChoice("injured", TimeLapse.Rate(speed, Limp, 0.6f, BriskLimp));
            if (activity is ActivityKind.Store or ActivityKind.Fetch) return new ClipChoice("walk_carry", TimeLapse.Rate(speed, WalkCarry, 0.6f, TimeLapse.BriskWalk));
            return new ClipChoice("walk", TimeLapse.Rate(speed, Walk, 0.5f, TimeLapse.BriskWalk));
        }

        static string Standing(ActivityKind activity, bool injured, bool tired, bool even) => activity switch
        {
            ActivityKind.Sleep => "sleeping",
            ActivityKind.Eat => "eat",
            ActivityKind.Drink => "drink",
            ActivityKind.Forage or ActivityKind.Harvest or ActivityKind.Tend => "forage",
            ActivityKind.Gather or ActivityKind.Salvage or ActivityKind.Store or ActivityKind.Fetch => "gather",
            ActivityKind.Craft or ActivityKind.Experiment or ActivityKind.Record => "craft",
            ActivityKind.Build => even ? "build" : "chop",
            ActivityKind.Study => "seated_idle",
            ActivityKind.Socialise => even ? "talk" : "listen",
            ActivityKind.Court => "talk_expressive",
            ActivityKind.Feed or ActivityKind.Tame or ActivityKind.Care => "comfort",
            ActivityKind.Ritual => "mourn",
            ActivityKind.Hunt or ActivityKind.Defend => "hunt_ready",
            ActivityKind.Flee => "frightened",
            ActivityKind.Wander => "curious",
            _ => tired ? "tired" : injured ? "mourn" : "idle",
        };
    }

    /// <summary>The same for animals (apps/web/src/world3d/animals.ts).</summary>
    public sealed class AnimalClips
    {
        public static readonly string[] All = { "idle", "walk", "run", "graze", "sleep" };

        /// <summary>Metres per second at which the feet of a grown animal don't slide.</summary>
        public readonly float Walk, Run;
        /// <summary>Years until it is full grown.</summary>
        public readonly float Grown;

        const float Moving = 0.05f;

        AnimalClips(float walk, float run, float grown)
        {
            Walk = walk;
            Run = run;
            Grown = grown;
        }

        static readonly AnimalClips Deer = new(0.98f, 3.6f, 1.5f), Boar = new(0.85f, 3.2f, 1.5f), Wolf = new(0.99f, 3.3f, 1), Rabbit = new(0.47f, 1.5f, 0.3f);

        /// <summary>A species this client does not know moves like a deer.</summary>
        public static AnimalClips Of(Species species) => species switch
        {
            Species.Boar => Boar,
            Species.Wolf => Wolf,
            Species.Rabbit => Rabbit,
            _ => Deer,
        };

        /// <param name="speed">Over the ground as drawn, in metres per second for a grown animal.</param>
        public ClipChoice Choose(ActivityKind activity, float speed)
        {
            if (speed > Moving)
                return TimeLapse.Runs(activity)
                    ? new ClipChoice("run", TimeLapse.Rate(speed, Run, 0.6f, TimeLapse.BriskRun))
                    : new ClipChoice("walk", TimeLapse.Rate(speed, Walk, 0.5f, TimeLapse.BriskWalk));
            return new ClipChoice(activity switch
            {
                ActivityKind.Sleep => "sleep",
                ActivityKind.Graze or ActivityKind.Eat or ActivityKind.Drink or ActivityKind.Forage or ActivityKind.Feed => "graze",
                _ => "idle",
            });
        }
    }
}
