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
        /// <summary>Beyond this many times its own pace a walk looks frantic, so people run.</summary>
        const float FastestWalk = 2.6f;
        /// <summary>A runner keeps running down to this, so that small changes of speed don't switch back and forth.</summary>
        const float SlowestRun = 2.1f;
        /// <summary>
        /// At the clock's normal speed a minute passes each second, and people of true size cover about
        /// 10 m in it. Legs keep up to here; above it, feet slide.
        /// </summary>
        public const float FastestRun = 4.5f;

        /// <param name="activity">Unknown before the host has said.</param>
        /// <param name="speed">Over the ground as drawn, in metres per second for someone of adult size.</param>
        /// <param name="id">Decides between two clips that show the same.</param>
        /// <param name="current">The clip playing now, or null.</param>
        public static ClipChoice Choose(ActivityKind activity, float speed, bool injured, bool tired, long id, string current)
        {
            if (speed > Moving)
            {
                if (activity is ActivityKind.Flee or ActivityKind.Hunt) return AsRun(MathF.Max(speed, 1.6f));
                var carries = activity is ActivityKind.Store or ActivityKind.Fetch;
                var (clip, pace) = injured ? ("injured", Limp) : carries ? ("walk_carry", WalkCarry) : ("walk", Walk);
                if (speed > Walk * (current == "run" ? SlowestRun : FastestWalk)) return AsRun(speed);
                return new ClipChoice(clip, Math.Clamp(speed / pace, 0.5f, speed > pace * FastestWalk ? FastestRun : FastestWalk));
            }
            return new ClipChoice(Standing(activity, injured, tired, id % 2 == 0));
        }

        static ClipChoice AsRun(float speed) => new("run", Math.Clamp(speed / Run, 0.7f, FastestRun));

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

        const float Moving = 0.05f, FastestWalk = 2.4f, SlowestRun = 1.9f;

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
        public ClipChoice Choose(ActivityKind activity, float speed, string current)
        {
            if (speed > Moving)
                return activity is ActivityKind.Flee or ActivityKind.Hunt || speed > Walk * (current == "run" ? SlowestRun : FastestWalk)
                    ? new ClipChoice("run", Math.Clamp(speed / Run, 0.6f, HumanClips.FastestRun))
                    : new ClipChoice("walk", Math.Clamp(speed / Walk, 0.5f, FastestWalk));
            return new ClipChoice(activity switch
            {
                ActivityKind.Sleep => "sleep",
                ActivityKind.Graze or ActivityKind.Eat or ActivityKind.Drink or ActivityKind.Forage or ActivityKind.Feed => "graze",
                _ => "idle",
            });
        }
    }
}
