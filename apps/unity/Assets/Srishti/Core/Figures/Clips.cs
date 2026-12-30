using System;
using Srishti.Core.Protocol;

namespace Srishti.Core.Figures
{
    /// <summary>A movement to show, by its name in the model, how fast to play it, and the things that belong to it.</summary>
    public readonly struct ClipChoice
    {
        public readonly string Clip;
        public readonly float Rate;
        /// <summary>What is in the hands and on the head.</summary>
        public readonly Prop Right, Left, Head;
        /// <summary>What is in the left hand lies across the lap instead of standing upright.</summary>
        public readonly bool Across;

        public ClipChoice(string clip, float rate = 1, Prop right = Prop.None, Prop left = Prop.None, Prop head = Prop.None, bool across = false)
        {
            Clip = clip;
            Across = across;
            Rate = rate;
            Right = right;
            Left = left;
            Head = head;
        }
    }

    /// <summary>A thing people hold or carry, by the name of its mesh in Props.fbx (assets/blender/human-mpfb/props.py).</summary>
    public enum Prop : byte
    {
        None, Logs, Stone, Ore, Clay, Pot, Bundle, Hammerstone, Core, StoneTool, StoneAxe, CopperAxe, DiggingStick, Pole, Berries, Fibre, Cord,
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
            "hunt_ready", "curious", "frightened", "think",
            "carry_wood", "carry_wood_idle", "carry_head", "carry_head_idle", "pick_up", "knap", "dig",
        };

        /// <summary>Those in which feet go over the ground.</summary>
        public static readonly string[] Gaits = { "walk", "run", "walk_carry", "injured", "carry_wood", "carry_head" };

        // Metres per second at which the feet of an adult don't slide, at the clip's own pace.
        public const float Walk = 0.78f, Run = 2.4f, WalkCarry = 0.56f, Limp = 0.45f;

        /// <summary>Slower than this is standing.</summary>
        public const float Moving = 0.08f;
        const float BriskLimp = 1.6f;
        /// <summary>How slowly those who are very tired stand about.</summary>
        public const float WearyRate = 0.6f;

        /// <param name="activity">Unknown before the host has said.</param>
        /// <param name="speed">Over the ground as drawn, in metres per second for someone of adult size.</param>
        /// <param name="id">Decides between two clips that show the same.</param>
        /// <param name="held">What they have in hand or carry, when the host says so.</param>
        /// <param name="tool">What they work with, or make; hosts say both since 0.26.</param>
        public static ClipChoice Choose(ActivityKind activity, float speed, bool injured, bool tired, long id, ResourceKind? held = null, ResourceKind? tool = null)
        {
            if (speed <= Moving) return Standing(activity, injured, tired, id % 2 == 0, held, tool);
            var inHand = activity == ActivityKind.Craft ? Prop.None : ToolOf(tool);
            if (TimeLapse.Runs(activity)) return new ClipChoice("run", TimeLapse.Rate(speed, Run, 0.7f, TimeLapse.BriskRun), inHand);
            if (injured) return new ClipChoice("injured", TimeLapse.Rate(speed, Limp, 0.6f, BriskLimp));
            var load = LoadOf(held);
            switch (load)
            {
                case Prop.None:
                    return held == null && activity is (ActivityKind.Store or ActivityKind.Fetch)
                        ? new ClipChoice("walk_carry", TimeLapse.Rate(speed, WalkCarry, 0.6f, TimeLapse.BriskWalk))
                        : new ClipChoice("walk", TimeLapse.Rate(speed, Walk, 0.5f, TimeLapse.BriskWalk), inHand);
                case Prop.Logs:
                    return new ClipChoice("carry_wood", TimeLapse.Rate(speed, WalkCarry, 0.6f, TimeLapse.BriskWalk), load);
                case Prop.Bundle:
                    return new ClipChoice("walk_carry", TimeLapse.Rate(speed, WalkCarry, 0.6f, TimeLapse.BriskWalk), load);
                default:
                    return new ClipChoice("carry_head", TimeLapse.Rate(speed, Walk, 0.5f, TimeLapse.BriskWalk), head: load);
            }
        }

        /// <summary>How something is carried: logs on the shoulder, what is heavy on the head, the rest in a hide before the body.</summary>
        public static Prop LoadOf(ResourceKind? held) => held switch
        {
            null or ResourceKind.Unknown or ResourceKind.StoneTool or ResourceKind.StoneAxe or ResourceKind.CopperAxe
                or ResourceKind.DiggingStick or ResourceKind.Cart or ResourceKind.Wheel => Prop.None,
            ResourceKind.Wood => Prop.Logs,
            ResourceKind.Stone => Prop.Stone,
            ResourceKind.Ore or ResourceKind.Copper => Prop.Ore,
            ResourceKind.Clay or ResourceKind.Brick => Prop.Clay,
            ResourceKind.Pot or ResourceKind.Water => Prop.Pot,
            _ => Prop.Bundle,
        };

        static Prop ToolOf(ResourceKind? tool) => tool switch
        {
            ResourceKind.StoneTool => Prop.StoneTool,
            ResourceKind.StoneAxe => Prop.StoneAxe,
            ResourceKind.CopperAxe => Prop.CopperAxe,
            ResourceKind.DiggingStick => Prop.DiggingStick,
            _ => Prop.None,
        };

        static bool IsAxe(Prop prop) => prop is Prop.StoneAxe or Prop.CopperAxe;

        static ClipChoice Standing(ActivityKind activity, bool injured, bool tired, bool even, ResourceKind? held, ResourceKind? tool)
        {
            var load = LoadOf(held);
            var inHand = ToolOf(tool);
            switch (activity)
            {
                case ActivityKind.Gather or ActivityKind.Salvage or ActivityKind.Forage or ActivityKind.Harvest:
                    if (IsAxe(inHand)) return new ClipChoice("chop", right: inHand);
                    if (inHand == Prop.DiggingStick) return new ClipChoice("dig", right: inHand);
                    if (held == ResourceKind.Berries) return new ClipChoice("gather", left: Prop.Berries);
                    if (held == ResourceKind.Fibre) return new ClipChoice("gather", left: Prop.Fibre);
                    if (load != Prop.None) return new ClipChoice("pick_up", right: load);
                    return new ClipChoice(activity is ActivityKind.Forage or ActivityKind.Harvest ? "forage" : "gather");
                case ActivityKind.Store or ActivityKind.Fetch:
                    return load != Prop.None ? new ClipChoice("pick_up", right: load) : new ClipChoice("gather");
                case ActivityKind.Tend:
                    return inHand == Prop.DiggingStick ? new ClipChoice("dig", right: inHand) : new ClipChoice("forage");
                case ActivityKind.Craft:
                    return Making(tool);
                case ActivityKind.Build:
                    // Those with an axe hew, the others drive poles in.
                    return IsAxe(inHand) && !even ? new ClipChoice("chop", right: inHand) : new ClipChoice("build", right: Prop.Hammerstone, left: Prop.Pole);
                case ActivityKind.Hunt or ActivityKind.Defend:
                    return new ClipChoice("hunt_ready", right: inHand);
                case ActivityKind.Idle or ActivityKind.Wander or ActivityKind.Follow when load == Prop.Logs:
                    return new ClipChoice("carry_wood_idle", right: load);
                case ActivityKind.Idle or ActivityKind.Wander or ActivityKind.Follow when load is not (Prop.None or Prop.Bundle):
                    return new ClipChoice("carry_head_idle", head: load);
                default:
                    var still = Still(activity, injured, even);
                    // The model's own clip for the tired has a hand at the neck, which bends the arm out of shape.
                    return new ClipChoice(still, tired && still == "idle" ? WearyRate : 1);
            }
        }

        /// <summary>Stone is struck with stone; what else is made is worked by hand.</summary>
        static ClipChoice Making(ResourceKind? made) => made switch
        {
            ResourceKind.StoneTool => new ClipChoice("knap", right: Prop.Hammerstone, left: Prop.Core),
            ResourceKind.StoneAxe or ResourceKind.CopperAxe => new ClipChoice("knap", right: Prop.Hammerstone, left: ToolOf(made), across: true),
            ResourceKind.DiggingStick => new ClipChoice("craft", right: Prop.StoneTool, left: Prop.DiggingStick, across: true),
            ResourceKind.Cord => new ClipChoice("craft", left: Prop.Cord),
            ResourceKind.Pot => new ClipChoice("craft", left: Prop.Pot),
            ResourceKind.Brick => new ClipChoice("craft", left: Prop.Clay),
            _ => new ClipChoice("craft"),
        };

        static string Still(ActivityKind activity, bool injured, bool even) => activity switch
        {
            ActivityKind.Sleep => "sleeping",
            ActivityKind.Eat => "eat",
            ActivityKind.Drink => "drink",
            ActivityKind.Experiment or ActivityKind.Record => "craft",
            ActivityKind.Study => "seated_idle",
            ActivityKind.Socialise => even ? "talk" : "listen",
            ActivityKind.Court => "talk_expressive",
            ActivityKind.Feed or ActivityKind.Tame or ActivityKind.Care => "comfort",
            ActivityKind.Ritual => "mourn",
            ActivityKind.Flee => "frightened",
            ActivityKind.Wander => "curious",
            _ => injured ? "mourn" : "idle",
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
