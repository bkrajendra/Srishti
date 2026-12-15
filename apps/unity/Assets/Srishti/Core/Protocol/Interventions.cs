// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using Srishti.Core.Json;

namespace Srishti.Core.Protocol
{
    /// <summary>An observer act on the world; also the body of <c>POST /v1/world/interventions</c>.</summary>
    [JsonConverter(typeof(InterventionConverter))]
    public abstract class Intervention
    {
        public string Act;
    }

    public sealed class DroughtAct : Intervention
    {
        public int Days;
        public DroughtAct() { Act = "drought"; }
    }

    public sealed class BountyAct : Intervention
    {
        public int Days;
        public BountyAct() { Act = "bounty"; }
    }

    public sealed class SpawnResourceAct : Intervention
    {
        public ResourceKind Kind;
        public float X;
        public float Y;
        public SpawnResourceAct() { Act = "spawn_resource"; }
    }

    public sealed class SpawnAnimalsAct : Intervention
    {
        public Species Species;
        public int Count;
        public float X;
        public float Y;
        public SpawnAnimalsAct() { Act = "spawn_animals"; }
    }

    /// <summary>A dream or vision sent to one person (deity mode).</summary>
    public sealed class MessageAct : Intervention
    {
        public long Entity;
        public Revelation Revelation;
        public MessageAct() { Act = "message"; }
    }

    public sealed class OmenAct : Intervention
    {
        public OmenAct() { Act = "omen"; }
    }

    public sealed class UnknownAct : Intervention
    {
        [JsonIgnore] public JObject Raw;
    }

    public sealed class InterventionConverter : TaggedConverter<Intervention>
    {
        static readonly Dictionary<string, Func<Intervention>> Acts = new()
        {
            ["drought"] = () => new DroughtAct(),
            ["bounty"] = () => new BountyAct(),
            ["spawn_resource"] = () => new SpawnResourceAct(),
            ["spawn_animals"] = () => new SpawnAnimalsAct(),
            ["message"] = () => new MessageAct(),
            ["omen"] = () => new OmenAct(),
        };

        public InterventionConverter() : base("act", Acts, raw => new UnknownAct { Raw = raw }) { }
    }

    [JsonConverter(typeof(RevelationConverter))]
    public abstract class Revelation
    {
        public string Type;
    }

    public sealed class GoalRevelation : Revelation
    {
        public GoalKind Goal;
        public long? Target;
        public GoalRevelation() { Type = "goal"; }
    }

    public sealed class BeliefRevelation : Revelation
    {
        public Cause Cause;
        public BeliefRevelation() { Type = "belief"; }
    }

    public sealed class UnknownRevelation : Revelation
    {
        [JsonIgnore] public JObject Raw;
    }

    public sealed class RevelationConverter : TaggedConverter<Revelation>
    {
        static readonly Dictionary<string, Func<Revelation>> Types = new()
        {
            ["goal"] = () => new GoalRevelation(),
            ["belief"] = () => new BeliefRevelation(),
        };

        public RevelationConverter() : base("type", Types, raw => new UnknownRevelation { Raw = raw }) { }
    }
}
