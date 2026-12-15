// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using Srishti.Core.Json;

namespace Srishti.Core.Protocol
{
    // Mirror of the entity types in crates/srishti-domain. Optional references are null when absent;
    // optional collections are empty.

    /// <summary>A place in tile units; (0,0) is the north-west corner of the map.</summary>
    public struct Position
    {
        public float X;
        public float Y;
    }

    public sealed class EntityRecord
    {
        public long Id;
        public Position Position;
        public Body Body;
        /// <summary>Present for people and animals.</summary>
        public Locomotion Locomotion;
        /// <summary>The stream leaves out ties, memories, knowledge, social state, inventory and skills; fetch the person for those.</summary>
        public HumanState Human;
        public AnimalState Animal;
    }

    public sealed class Locomotion
    {
        /// <summary>Tiles per simulated minute.</summary>
        public float Speed;
        public Position? Target;
        public int IdleTicks;
        public List<Position> Path = new();
    }

    [JsonConverter(typeof(BodyConverter))]
    public abstract class Body
    {
        public string Type;
    }

    public sealed class HumanBody : Body
    {
        public string Name;
        public Sex Sex;
        /// <summary>Negative for founders, born before the world began.</summary>
        public long BirthTick;
    }

    public sealed class AnimalBody : Body
    {
        public Species Species;
        public Sex Sex;
        public long BirthTick;
    }

    public sealed class ResourceBody : Body
    {
        public ResourceKind Kind;
        public float Quantity;
        public float Capacity;
        public float RegenPerDay;
        public bool Depleted;
    }

    /// <summary>
    /// A building site, finished building or ruin. <see cref="Kind"/> is a recipe id such as <c>lean_to</c>.
    /// The stream sends it again only when it is started, finished, ruined or harvested: progress, condition,
    /// stock and crop growth are as of then. Fetch the entity for current values.
    /// </summary>
    public sealed class StructureBody : Body
    {
        public string Kind;
        public Dictionary<string, int> Needed = new();
        public Dictionary<string, int> Delivered = new();
        public float Progress;
        public float Condition;
        public int Capacity;
        public bool Complete;
        public long Founder;
        public List<long> Builders = new();
        public Dictionary<string, int> Stock = new();
        public int StoreCapacity;
        public Crop Crop;
        public int PenCapacity;
        /// <summary>Pairs of person id and food units put in.</summary>
        public List<long[]> Given = new();
        /// <summary>Pairs of person id and food units taken out.</summary>
        public List<long[]> Taken = new();
        public List<string> Records = new();
    }

    /// <summary>A kind of entity this client does not know yet.</summary>
    public sealed class UnknownBody : Body
    {
        [JsonIgnore] public JObject Raw;
    }

    public sealed class BodyConverter : TaggedConverter<Body>
    {
        static readonly Dictionary<string, Func<Body>> Types = new()
        {
            ["human"] = () => new HumanBody(),
            ["animal"] = () => new AnimalBody(),
            ["resource"] = () => new ResourceBody(),
            ["structure"] = () => new StructureBody(),
        };

        public BodyConverter() : base("type", Types, raw => new UnknownBody { Raw = raw }) { }
    }

    public sealed class Crop
    {
        /// <summary>0..1 towards ripeness.</summary>
        public float Growth;
        public int Ripe;
        public long PlantedTick;
        public long TendedTick;
        public int Harvests;
    }

    public class Personality
    {
        public float Curiosity;
        public float Courage;
        public float Empathy;
        public float Aggression;
        public float Patience;
        public float Sociability;
    }

    public sealed class Genome : Personality
    {
        public float Strength;
        public float Endurance;
        public float Longevity;
        public float Fertility;
    }

    /// <summary>0 is satisfied, 1 is critical.</summary>
    public sealed class Needs
    {
        public float Hunger;
        public float Thirst;
        public float Fatigue;
        public float Social;
        public float Safety;
    }

    public sealed class Vitals
    {
        public float Health;
        public float Illness;
    }

    public sealed class Emotions
    {
        public float Fear;
        public float Joy;
        public float Sadness;
        public float Anger;
        public float Curiosity;
        public float Affection;
        public float Trust;
    }

    public sealed class Inventory
    {
        public Dictionary<string, int> Items = new();
    }

    public sealed class Tie
    {
        public float Affinity;
        public float Trust;
        public int Interactions;
        public long LastTick;
        public int HelpReceived;
        public int HelpGiven;
        public int Quarrels;
    }

    public sealed class Relations
    {
        public long? Mother;
        public long? Father;
        public long? Partner;
        public List<long> Children = new();
        public Dictionary<long, Tie> Ties = new();
    }

    public sealed class Activity
    {
        public ActivityKind Kind;
        public long? Target;
        public long SinceTick;
        public int Timer;
        public string Reason;
        public string Recipe;
    }

    public sealed class Pregnancy
    {
        public long Father;
        public long DueTick;
        public Genome ChildGenome;
    }

    public sealed class LifeStats
    {
        public int Meals;
        public int Gathered;
        public int Hunts;
        public int Kills;
        public int Warnings;
        public int Told;
        public int Trades;
        public int FoodByTrade;
        public int Fights;
        public int Defended;
        public int Experiments;
        public int Insights;
        public int Recorded;
        public int Studied;
    }

    public sealed class Life
    {
        public int LifespanDays;
        public int Generation;
        public Pregnancy Pregnancy;
        public long? LastBirthTick;
        public LifeStats Stats = new();
    }

    public sealed class Skills
    {
        public float Toolmaking;
        public float Brickmaking;
        public float Building;
        public float Farming;
        public float Metalwork;
    }

    public sealed class Knowledge
    {
        public KnowledgeState State;
        public int Attempts;
        public int Successes;
        public List<Condition> Conditions = new();
        public long SinceTick;
        public long? TaughtBy;
    }

    public sealed class HumanState
    {
        public Skills Skills = new();
        /// <summary>By recipe id.</summary>
        public Dictionary<string, Knowledge> Knowledge = new();
        public Genome Genome;
        public Personality Personality;
        public Needs Needs;
        public Vitals Vitals;
        public Emotions Emotions;
        public Inventory Inventory = new();
        public Relations Relations = new();
        public Activity Activity;
        public Life Life;
        public List<MemoryItem> Memory = new();
        public SocialState Social = new();
    }

    public sealed class AnimalState
    {
        public Needs Needs;
        public Vitals Vitals;
        public Activity Activity;
        public Life Life;
        public long? Mother;
        public Tameness Tame;
    }

    public sealed class Tameness
    {
        public float Level;
        public long? Keeper;
        public long? Pen;
    }

    public sealed class MemoryItem
    {
        public long Tick;
        public MemoryKind Kind;
        public long? About;
        public string Detail;
        public float Salience;
    }

    public sealed class Goal
    {
        public GoalKind Kind;
        public long SinceTick;
        public GoalSource Source;
        public string Why = "";
        public long? Target;
    }

    public sealed class RoleEvidence
    {
        /// <summary>By role wire name.</summary>
        public Dictionary<string, float> Behaviour = new();
        /// <summary>By role wire name, then person id; the value is the tick they last benefited.</summary>
        public Dictionary<string, Dictionary<long, long>> RecognisedBy = new();
    }

    public sealed class Thought
    {
        public long Tick;
        public Trigger Trigger;
        public string Model;
        public GoalKind? Goal;
        public long? Target;
        public bool Accepted;
        public string Text;
    }

    public sealed class Lore
    {
        public Topic Topic;
        public Position Pos;
        public long? About;
        public long SeenTick;
        public long? HeardFrom;
        public int Hops;
        public float Confidence;
    }

    public sealed class Raid
    {
        public int Settlement;
        public long Store;
        public Position Pos;
        public long UntilTick;
    }

    public sealed class Belief
    {
        public Cause Cause;
        public float Strength;
        public long SinceTick;
    }

    public sealed class Gathering
    {
        public RitualKind Kind;
        public Position Pos;
        public long StartTick;
        public long UntilTick;
        public string Belief;
        public long? ForWhom;
        public List<long> Attendees = new();
    }

    public sealed class SocialState
    {
        public float Reputation;
        public List<string> Notes = new();
        public List<Role> Roles = new();
        public Goal Goal;
        public RoleEvidence Evidence = new();
        /// <summary>Model assigned for deliberation; null means the world default.</summary>
        public string Model;
        public long? Home;
        public int NightsAway;
        public Thought Thought;
        public List<Lore> Lore = new();
        public Dictionary<string, string> Lexicon = new();
        public Position? BoundFor;
        public Raid Raid;
        public Dictionary<string, float> Saleability = new();
        public Dictionary<string, Belief> Beliefs = new();
        public Dictionary<string, float> Norms = new();
        public Gathering Hosting;
    }
}
