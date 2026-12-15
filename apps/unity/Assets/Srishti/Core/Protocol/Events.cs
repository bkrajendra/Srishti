// The only statics here are lookup tables that never change, so Play mode has nothing to reset.
#pragma warning disable UAL0010, UAL0013

using System;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using Srishti.Core.Json;

namespace Srishti.Core.Protocol
{
    // Mirror of crates/srishti-domain/src/event.rs. Core.Tests fails when a Rust event kind is missing here.

    /// <summary>A significant world event. Switch on the concrete type; new kinds arrive as <see cref="UnknownEvent"/>.</summary>
    [JsonConverter(typeof(HistoryEventConverter))]
    public abstract class HistoryEvent
    {
        public long Seq;
        public long Tick;
        /// <summary>Wire name, for example <c>pair_bonded</c>.</summary>
        public string Kind;
    }

    /// <summary>An event kind this client does not know yet.</summary>
    public sealed class UnknownEvent : HistoryEvent
    {
        [JsonIgnore] public JObject Raw;
    }

    public sealed class WorldCreatedEvent : HistoryEvent
    {
        public ulong Seed;
        public int Humans;
        public int Animals;
    }

    public sealed class ResourceDepletedEvent : HistoryEvent
    {
        public long Entity;
        public ResourceKind Resource;
    }

    public sealed class ResourceReplenishedEvent : HistoryEvent
    {
        public long Entity;
        public ResourceKind Resource;
    }

    public sealed class BornEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public Species? Species;
        public long? Mother;
        public long? Father;
        public int Generation;
    }

    /// <summary>Legacy record of a life. The individual stays in history after removal.</summary>
    public sealed class DiedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public Species? Species;
        public int AgeDays;
        public DeathCause Cause;
        public long? Mother;
        public long? Father;
        public long? Partner;
        public List<long> Children = new();
        public int Meals;
        public int Hunts;
        public int Kills;
    }

    /// <summary>A child became an independent adolescent.</summary>
    public sealed class MaturedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
    }

    public sealed class PairBondedEvent : HistoryEvent
    {
        public long A;
        public long B;
    }

    public sealed class HuntedEvent : HistoryEvent
    {
        public long Hunter;
        public long Prey;
        public Species Species;
        public bool Success;
    }

    public sealed class IntervenedEvent : HistoryEvent
    {
        public Intervention Intervention;
    }

    /// <summary>Someone succeeded with a recipe for the first time.</summary>
    public sealed class DiscoveredEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public string Recipe;
        public bool FirstInWorld;
    }

    public sealed class TaughtEvent : HistoryEvent
    {
        public long Teacher;
        public long Learner;
        public string Recipe;
        public bool Faithful;
    }

    /// <summary>The last living person who knew a recipe died.</summary>
    public sealed class KnowledgeLostEvent : HistoryEvent
    {
        public string Recipe;
    }

    public sealed class StructureStartedEvent : HistoryEvent
    {
        public long Entity;
        public string Structure;
        public long Founder;
    }

    public sealed class StructureCompletedEvent : HistoryEvent
    {
        public long Entity;
        public string Structure;
        public List<long> Builders = new();
    }

    public sealed class InterventionModeChangedEvent : HistoryEvent
    {
        public InterventionMode From;
        public InterventionMode To;
    }

    /// <summary>The operator changed the population ceilings. Births stop at the human limit; nobody is removed when it is lowered.</summary>
    public sealed class PopulationLimitChangedEvent : HistoryEvent
    {
        public int[] Humans;
        public int[] Animals;
    }

    /// <summary>Two people fell out while spending time together.</summary>
    public sealed class QuarrelledEvent : HistoryEvent
    {
        public long A;
        public long B;
    }

    /// <summary>Food given to someone who needed it.</summary>
    public sealed class SharedEvent : HistoryEvent
    {
        public long Giver;
        public long Receiver;
    }

    /// <summary>Others now see this person in a role, on the evidence of what they do.</summary>
    public sealed class RoleRecognisedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public Role Role;
    }

    public sealed class RoleLostEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public Role Role;
    }

    /// <summary>A person settled on a new medium-term goal.</summary>
    public sealed class GoalAdoptedEvent : HistoryEvent
    {
        public long Entity;
        public GoalKind Goal;
        public GoalSource Source;
    }

    /// <summary>A model thought for someone. Recorded whether or not the proposal was accepted, so replays never call a model.</summary>
    public sealed class DeliberatedEvent : HistoryEvent
    {
        public long Entity;
        public Trigger Trigger;
        public string Model;
        public int PromptVersion;
        public GoalKind? Goal;
        public long? Target;
        public bool Accepted;
        public string Text;
        public int TokensIn;
        public int TokensOut;
        public int LatencyMs;
    }

    /// <summary>People who live, build and store in one place are recognised as a settlement.</summary>
    public sealed class SettlementFoundedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public float X;
        public float Y;
        public int Residents;
        public int Structures;
    }

    /// <summary>A settlement nobody lives in any more, or one that grew into another.</summary>
    public sealed class SettlementAbandonedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public string Reason;
    }

    /// <summary>A respected resident asked the settlement to choose a leader; the vote follows.</summary>
    public sealed class LeadershipProposedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Proposer;
        public float Pressure;
        public long ElectionTick;
        public string Reason;
    }

    /// <summary>Every adult resident voted; plurality won. All counts are kept.</summary>
    public sealed class LeaderElectedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Leader;
        public int Voters;
        public List<Tally> Tally = new();
    }

    /// <summary>The office ended: term over, lost support, died, moved away or place abandoned.</summary>
    public sealed class LeadershipEndedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Leader;
        public string Reason;
    }

    /// <summary>The leader asked the settlement to focus on something.</summary>
    public sealed class PriorityChosenEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Leader;
        public GoalKind Priority;
        public string Text;
    }

    /// <summary>Wild animals wandered in from beyond the map edge where their kind had died out (a natural event, not an intervention).</summary>
    public sealed class AnimalsArrivedEvent : HistoryEvent
    {
        public Species Species;
        public int Count;
        public float X;
        public float Y;
    }

    /// <summary>Someone picked a ripe field.</summary>
    public sealed class HarvestedEvent : HistoryEvent
    {
        public long Entity;
        public long Field;
        public int Amount;
    }

    /// <summary>Someone fed a young animal until it no longer feared people.</summary>
    public sealed class TamedEvent : HistoryEvent
    {
        public long Entity;
        public long Animal;
        public Species Species;
    }

    /// <summary>Someone killed an animal from a pen for meat.</summary>
    public sealed class SlaughteredEvent : HistoryEvent
    {
        public long Entity;
        public long Animal;
        public Species Species;
    }

    /// <summary>A field nobody tended for too long went back to wild bushes.</summary>
    public sealed class FieldWentWildEvent : HistoryEvent
    {
        public long Field;
        public float X;
        public float Y;
    }

    /// <summary>A building nobody kept up fell to ruin; half its materials can be salvaged.</summary>
    public sealed class StructureRuinedEvent : HistoryEvent
    {
        public long Entity;
        public string Structure;
    }

    /// <summary>The last of a ruin was carried away.</summary>
    public sealed class RuinClearedEvent : HistoryEvent
    {
        public long Entity;
        public string Structure;
    }

    /// <summary>Someone took food from another household's home store. Those of the household who saw it remember who.</summary>
    public sealed class StoleEvent : HistoryEvent
    {
        public long Thief;
        public long Home;
        public int Amount;
        public List<long> NoticedBy = new();
    }

    /// <summary>Someone came to believe something new explains their troubles.</summary>
    public sealed class BeliefFormedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public Cause Cause;
    }

    /// <summary>A mourning or rite ended.</summary>
    public sealed class RitualHeldEvent : HistoryEvent
    {
        public long Host;
        public RitualKind Ritual;
        public string Belief;
        public long? ForWhom;
        public List<long> Attendees = new();
    }

    /// <summary>Someone acted against what others expect, and was seen.</summary>
    public sealed class NormBrokenEvent : HistoryEvent
    {
        public long Entity;
        public Norm Norm;
        public List<long> SeenBy = new();
    }

    /// <summary>Someone sat with a person who was ill.</summary>
    public sealed class CaredEvent : HistoryEvent
    {
        public long Carer;
        public long Patient;
    }

    /// <summary>Two people swapped goods: a gave gave and got got.</summary>
    public sealed class ExchangedEvent : HistoryEvent
    {
        public long A;
        public long B;
        public ResourceKind Gave;
        public int GaveN;
        public ResourceKind Got;
        public int GotN;
    }

    /// <summary>So much trade happens in one place that it is known as a market.</summary>
    public sealed class MarketRecognisedEvent : HistoryEvent
    {
        public int Market;
        public float X;
        public float Y;
        public int Exchanges;
    }

    /// <summary>A faction left a settlement to start a new place.</summary>
    public sealed class FactionLeftEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public List<long> Members = new();
        public long Head;
        public float X;
        public float Y;
        public string Reason;
    }

    /// <summary>How two settlements stand with each other changed.</summary>
    public sealed class StanceChangedEvent : HistoryEvent
    {
        public int A;
        public int B;
        public string AName;
        public string BName;
        public Stance Stance;
    }

    /// <summary>Two people came to blows. hurt were injured; killed died of it.</summary>
    public sealed class FoughtEvent : HistoryEvent
    {
        public long A;
        public long B;
        public FightCause Cause;
        public List<long> Hurt = new();
        public long? Killed;
        public List<long> Witnesses = new();
        public float X;
        public float Y;
    }

    /// <summary>People drove off a wolf that was going for someone.</summary>
    public sealed class DroveOffEvent : HistoryEvent
    {
        public long Animal;
        public Species Species;
        public long Prey;
        public List<long> Defenders = new();
        public bool Wounded;
        public float X;
        public float Y;
    }

    /// <summary>Hungry people of one place set out to take food from a hostile neighbour.</summary>
    public sealed class RaidedEvent : HistoryEvent
    {
        public int From;
        public int Target;
        public string FromName;
        public string TargetName;
        public List<long> Raiders = new();
        public long Store;
    }

    /// <summary>Raids back and forth have become a war.</summary>
    public sealed class WarBeganEvent : HistoryEvent
    {
        public int A;
        public int B;
        public string AName;
        public string BName;
        public int Raids;
    }

    /// <summary>A year without raids between two places at war.</summary>
    public sealed class PeaceMadeEvent : HistoryEvent
    {
        public int A;
        public int B;
        public string AName;
        public string BName;
    }

    /// <summary>The office passed to the leader's heir without a vote.</summary>
    public sealed class SucceededEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long From;
        public long To;
        public string Reason;
    }

    /// <summary>How a settlement is governed changed.</summary>
    public sealed class GovernanceChangedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public GovernanceForm Form;
        public string Reason;
    }

    /// <summary>The office declared a norm the settlement's rule.</summary>
    public sealed class RuleDeclaredEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public Norm Norm;
        public long By;
    }

    /// <summary>A breach was heard by the office.</summary>
    public sealed class HearingHeldEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Accused;
        public long Judge;
        public Norm Norm;
        public Verdict Verdict;
        public int Returned;
    }

    /// <summary>A teacher's regular lessons are recognised as a school, or it passes to a new teacher.</summary>
    public sealed class SchoolFoundedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long Teacher;
        public int Pupils;
    }

    public sealed class SchoolPassedEvent : HistoryEvent
    {
        public int Settlement;
        public string Name;
        public long From;
        public long To;
    }

    /// <summary>Settlements that are all allies of one another form a federation.</summary>
    public sealed class FederationFormedEvent : HistoryEvent
    {
        public List<int> Members = new();
        public List<string> Names = new();
    }

    /// <summary>A deliberate experiment with two materials gave someone the idea of a craft.</summary>
    public sealed class InsightEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public string Recipe;
        public List<ResourceKind> Tried = new();
    }

    /// <summary>Someone marked a craft into a settlement's records.</summary>
    public sealed class RecordedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public string Recipe;
        public long Records;
    }

    /// <summary>Someone learned a craft from records rather than from a person. recovered when nobody living could do it any more: the records brought it back.</summary>
    public sealed class StudiedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public string Recipe;
        public long Records;
        public bool Recovered;
    }

    /// <summary>A dream or vision came to someone, and whether they believed it. why says what came of it, or why it came to nothing.</summary>
    public sealed class RevealedEvent : HistoryEvent
    {
        public long Entity;
        public string Name;
        public bool Vision;
        public Revelation Revelation;
        public bool Believed;
        public string Why;
    }

    /// <summary>A sign in the sky during a drought or a time of plenty: how many saw it and how many it moved.</summary>
    public sealed class OmenSeenEvent : HistoryEvent
    {
        public string During;
        public int Saw;
        public int Moved;
    }

    /// <summary>One good is now taken mostly to pass on: commodity money.</summary>
    public sealed class MoneyEmergedEvent : HistoryEvent
    {
        public ResourceKind Good;
    }

    /// <summary>An observer chose which model thinks for this person (None: the world default).</summary>
    public sealed class ModelAssignedEvent : HistoryEvent
    {
        public long Entity;
        public string Model;
    }

    public sealed class HistoryEventConverter : TaggedConverter<HistoryEvent>
    {
        public static readonly IReadOnlyDictionary<string, Func<HistoryEvent>> Kinds =
            new Dictionary<string, Func<HistoryEvent>>
            {
                ["world_created"] = () => new WorldCreatedEvent(),
                ["resource_depleted"] = () => new ResourceDepletedEvent(),
                ["resource_replenished"] = () => new ResourceReplenishedEvent(),
                ["born"] = () => new BornEvent(),
                ["died"] = () => new DiedEvent(),
                ["matured"] = () => new MaturedEvent(),
                ["pair_bonded"] = () => new PairBondedEvent(),
                ["hunted"] = () => new HuntedEvent(),
                ["intervened"] = () => new IntervenedEvent(),
                ["discovered"] = () => new DiscoveredEvent(),
                ["taught"] = () => new TaughtEvent(),
                ["knowledge_lost"] = () => new KnowledgeLostEvent(),
                ["structure_started"] = () => new StructureStartedEvent(),
                ["structure_completed"] = () => new StructureCompletedEvent(),
                ["intervention_mode_changed"] = () => new InterventionModeChangedEvent(),
                ["population_limit_changed"] = () => new PopulationLimitChangedEvent(),
                ["quarrelled"] = () => new QuarrelledEvent(),
                ["shared"] = () => new SharedEvent(),
                ["role_recognised"] = () => new RoleRecognisedEvent(),
                ["role_lost"] = () => new RoleLostEvent(),
                ["goal_adopted"] = () => new GoalAdoptedEvent(),
                ["deliberated"] = () => new DeliberatedEvent(),
                ["settlement_founded"] = () => new SettlementFoundedEvent(),
                ["settlement_abandoned"] = () => new SettlementAbandonedEvent(),
                ["leadership_proposed"] = () => new LeadershipProposedEvent(),
                ["leader_elected"] = () => new LeaderElectedEvent(),
                ["leadership_ended"] = () => new LeadershipEndedEvent(),
                ["priority_chosen"] = () => new PriorityChosenEvent(),
                ["animals_arrived"] = () => new AnimalsArrivedEvent(),
                ["harvested"] = () => new HarvestedEvent(),
                ["tamed"] = () => new TamedEvent(),
                ["slaughtered"] = () => new SlaughteredEvent(),
                ["field_went_wild"] = () => new FieldWentWildEvent(),
                ["structure_ruined"] = () => new StructureRuinedEvent(),
                ["ruin_cleared"] = () => new RuinClearedEvent(),
                ["stole"] = () => new StoleEvent(),
                ["belief_formed"] = () => new BeliefFormedEvent(),
                ["ritual_held"] = () => new RitualHeldEvent(),
                ["norm_broken"] = () => new NormBrokenEvent(),
                ["cared"] = () => new CaredEvent(),
                ["exchanged"] = () => new ExchangedEvent(),
                ["market_recognised"] = () => new MarketRecognisedEvent(),
                ["faction_left"] = () => new FactionLeftEvent(),
                ["stance_changed"] = () => new StanceChangedEvent(),
                ["fought"] = () => new FoughtEvent(),
                ["drove_off"] = () => new DroveOffEvent(),
                ["raided"] = () => new RaidedEvent(),
                ["war_began"] = () => new WarBeganEvent(),
                ["peace_made"] = () => new PeaceMadeEvent(),
                ["succeeded"] = () => new SucceededEvent(),
                ["governance_changed"] = () => new GovernanceChangedEvent(),
                ["rule_declared"] = () => new RuleDeclaredEvent(),
                ["hearing_held"] = () => new HearingHeldEvent(),
                ["school_founded"] = () => new SchoolFoundedEvent(),
                ["school_passed"] = () => new SchoolPassedEvent(),
                ["federation_formed"] = () => new FederationFormedEvent(),
                ["insight"] = () => new InsightEvent(),
                ["recorded"] = () => new RecordedEvent(),
                ["studied"] = () => new StudiedEvent(),
                ["revealed"] = () => new RevealedEvent(),
                ["omen_seen"] = () => new OmenSeenEvent(),
                ["money_emerged"] = () => new MoneyEmergedEvent(),
                ["model_assigned"] = () => new ModelAssignedEvent(),
            };

        public HistoryEventConverter() : base("kind", Kinds, raw => new UnknownEvent { Raw = raw }) { }
    }
}
