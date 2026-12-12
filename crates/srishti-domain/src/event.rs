use serde::{Deserialize, Serialize};

use crate::agent::{DeathCause, Intervention, InterventionMode};
use crate::entity::{EntityId, ResourceKind, Species};

/// An append-only, significant world event. Low-level movement is never recorded here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEvent {
    /// Monotonic per-world sequence number, assigned by the simulation.
    pub seq: u64,
    pub tick: u64,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventKind {
    WorldCreated {
        seed: u64,
        humans: u32,
        animals: u32,
    },
    ResourceDepleted {
        entity: EntityId,
        resource: ResourceKind,
    },
    ResourceReplenished {
        entity: EntityId,
        resource: ResourceKind,
    },
    Born {
        entity: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        species: Option<Species>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mother: Option<EntityId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        father: Option<EntityId>,
        generation: u32,
    },
    /// Legacy record of a life (spec 5.3). The individual stays in history after removal.
    Died {
        entity: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        species: Option<Species>,
        age_days: u32,
        cause: DeathCause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mother: Option<EntityId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        father: Option<EntityId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        partner: Option<EntityId>,
        #[serde(default)]
        children: Vec<EntityId>,
        #[serde(default)]
        meals: u32,
        #[serde(default)]
        hunts: u32,
        #[serde(default)]
        kills: u32,
    },
    /// A child became an independent adolescent.
    Matured {
        entity: EntityId,
        name: String,
    },
    PairBonded {
        a: EntityId,
        b: EntityId,
    },
    Hunted {
        hunter: EntityId,
        prey: EntityId,
        species: Species,
        success: bool,
    },
    Intervened {
        intervention: Intervention,
    },
    /// Someone succeeded with a recipe for the first time.
    Discovered {
        entity: EntityId,
        name: String,
        recipe: String,
        /// Nobody in this world had done it before.
        first_in_world: bool,
    },
    Taught {
        teacher: EntityId,
        learner: EntityId,
        recipe: String,
        /// False when the learner misunderstood part of the method.
        faithful: bool,
    },
    /// The last living person who knew a recipe died.
    KnowledgeLost {
        recipe: String,
    },
    StructureStarted {
        entity: EntityId,
        structure: String,
        founder: EntityId,
    },
    StructureCompleted {
        entity: EntityId,
        structure: String,
        builders: Vec<EntityId>,
    },
    InterventionModeChanged {
        from: InterventionMode,
        to: InterventionMode,
    },
    /// The operator changed the population ceilings (M6a). Births stop at the human limit;
    /// nobody is removed when it is lowered.
    PopulationLimitChanged {
        humans: (u32, u32),
        animals: (u32, u32),
    },
    /// Two people fell out while spending time together.
    Quarrelled {
        a: EntityId,
        b: EntityId,
    },
    /// Food given to someone who needed it.
    Shared {
        giver: EntityId,
        receiver: EntityId,
    },
    /// Others now see this person in a role, on the evidence of what they do.
    RoleRecognised {
        entity: EntityId,
        name: String,
        role: crate::social::Role,
    },
    RoleLost {
        entity: EntityId,
        name: String,
        role: crate::social::Role,
    },
    /// A person settled on a new medium-term goal.
    GoalAdopted {
        entity: EntityId,
        goal: crate::social::GoalKind,
        source: crate::social::GoalSource,
    },
    /// A model thought for someone. Recorded whether or not the proposal was accepted, so
    /// replays never call a model.
    Deliberated {
        entity: EntityId,
        trigger: crate::cognition::Trigger,
        model: String,
        prompt_version: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        goal: Option<crate::social::GoalKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<EntityId>,
        accepted: bool,
        /// Explanation when accepted; the reason otherwise.
        text: String,
        tokens_in: u32,
        tokens_out: u32,
        latency_ms: u32,
    },
    /// People who live, build and store in one place are recognised as a settlement.
    SettlementFounded {
        settlement: u32,
        name: String,
        x: f32,
        y: f32,
        residents: u32,
        structures: u32,
    },
    /// A settlement nobody lives in any more, or one that grew into another.
    SettlementAbandoned {
        settlement: u32,
        name: String,
        reason: String,
    },
    /// A respected resident asked the settlement to choose a leader; the vote follows.
    LeadershipProposed {
        settlement: u32,
        name: String,
        proposer: EntityId,
        pressure: f32,
        election_tick: u64,
        reason: String,
    },
    /// Every adult resident voted; plurality won. All counts are kept.
    LeaderElected {
        settlement: u32,
        name: String,
        leader: EntityId,
        voters: u32,
        tally: Vec<crate::settlement::Tally>,
    },
    /// The office ended: term over, lost support, died, moved away or place abandoned.
    LeadershipEnded {
        settlement: u32,
        name: String,
        leader: EntityId,
        reason: String,
    },
    /// The leader asked the settlement to focus on something.
    PriorityChosen {
        settlement: u32,
        name: String,
        leader: EntityId,
        priority: crate::social::GoalKind,
        text: String,
    },
    /// Wild animals wandered in from beyond the map edge where their kind had died out
    /// (a natural event, not an intervention).
    AnimalsArrived {
        species: Species,
        count: u32,
        x: f32,
        y: f32,
    },
    /// Someone picked a ripe field.
    Harvested {
        entity: EntityId,
        field: EntityId,
        amount: u32,
    },
    /// Someone fed a young animal until it no longer feared people.
    Tamed {
        entity: EntityId,
        animal: EntityId,
        species: Species,
    },
    /// Someone killed an animal from a pen for meat.
    Slaughtered {
        entity: EntityId,
        animal: EntityId,
        species: Species,
    },
    /// A field nobody tended for too long went back to wild bushes.
    FieldWentWild {
        field: EntityId,
        x: f32,
        y: f32,
    },
    /// A building nobody kept up fell to ruin; half its materials can be salvaged (M5b).
    StructureRuined {
        entity: EntityId,
        structure: String,
    },
    /// The last of a ruin was carried away.
    RuinCleared {
        entity: EntityId,
        structure: String,
    },
    /// Someone took food from another household's home store (M5b). Those of the household
    /// who saw it remember who.
    Stole {
        thief: EntityId,
        home: EntityId,
        amount: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        noticed_by: Vec<EntityId>,
    },
    /// Someone came to believe something new explains their troubles (M5d).
    BeliefFormed {
        entity: EntityId,
        name: String,
        cause: crate::social::Cause,
    },
    /// A mourning or rite ended (M5d).
    RitualHeld {
        host: EntityId,
        ritual: crate::social::RitualKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        belief: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        for_whom: Option<EntityId>,
        attendees: Vec<EntityId>,
    },
    /// Someone acted against what others expect, and was seen (M5d).
    NormBroken {
        entity: EntityId,
        norm: crate::social::Norm,
        seen_by: Vec<EntityId>,
    },
    /// Someone sat with a person who was ill (M5d).
    Cared {
        carer: EntityId,
        patient: EntityId,
    },
    /// Two people swapped goods (M5e): `a` gave `gave` and got `got`.
    Exchanged {
        a: EntityId,
        b: EntityId,
        gave: crate::entity::ResourceKind,
        gave_n: u32,
        got: crate::entity::ResourceKind,
        got_n: u32,
    },
    /// So much trade happens in one place that it is known as a market (M5e).
    MarketRecognised {
        market: u32,
        x: f32,
        y: f32,
        exchanges: u32,
    },
    /// A faction left a settlement to start a new place (M5f).
    FactionLeft {
        settlement: u32,
        name: String,
        members: Vec<EntityId>,
        head: EntityId,
        x: f32,
        y: f32,
        reason: String,
    },
    /// How two settlements stand with each other changed (M5f).
    StanceChanged {
        a: u32,
        b: u32,
        a_name: String,
        b_name: String,
        stance: crate::settlement::Stance,
    },
    /// Two people came to blows (M5f). `hurt` were injured; `killed` died of it.
    Fought {
        a: EntityId,
        b: EntityId,
        cause: crate::social::FightCause,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hurt: Vec<EntityId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        killed: Option<EntityId>,
        /// Those who saw a killing.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        witnesses: Vec<EntityId>,
        x: f32,
        y: f32,
    },
    /// People drove off a wolf that was going for someone (M5f).
    DroveOff {
        animal: EntityId,
        species: Species,
        prey: EntityId,
        defenders: Vec<EntityId>,
        wounded: bool,
        x: f32,
        y: f32,
    },
    /// Hungry people of one place set out to take food from a hostile neighbour (M5f).
    Raided {
        from: u32,
        target: u32,
        from_name: String,
        target_name: String,
        raiders: Vec<EntityId>,
        store: EntityId,
    },
    /// Raids back and forth have become a war (M5f).
    WarBegan {
        a: u32,
        b: u32,
        a_name: String,
        b_name: String,
        raids: u32,
    },
    /// A year without raids between two places at war (M5f).
    PeaceMade {
        a: u32,
        b: u32,
        a_name: String,
        b_name: String,
    },
    /// The office passed to the leader's heir without a vote (M5g).
    Succeeded {
        settlement: u32,
        name: String,
        from: EntityId,
        to: EntityId,
        reason: String,
    },
    /// How a settlement is governed changed (M5g).
    GovernanceChanged {
        settlement: u32,
        name: String,
        form: crate::settlement::GovernanceForm,
        reason: String,
    },
    /// The office declared a norm the settlement's rule (M5g).
    RuleDeclared {
        settlement: u32,
        name: String,
        norm: crate::social::Norm,
        by: EntityId,
    },
    /// A breach was heard by the office (M5g).
    HearingHeld {
        settlement: u32,
        name: String,
        accused: EntityId,
        judge: EntityId,
        norm: crate::social::Norm,
        verdict: crate::settlement::Verdict,
        #[serde(default)]
        returned: u32,
    },
    /// A teacher's regular lessons are recognised as a school, or it passes to a new
    /// teacher (M5g).
    SchoolFounded {
        settlement: u32,
        name: String,
        teacher: EntityId,
        pupils: u32,
    },
    SchoolPassed {
        settlement: u32,
        name: String,
        from: EntityId,
        to: EntityId,
    },
    /// Settlements that are all allies of one another form a federation (M5g).
    FederationFormed {
        members: Vec<u32>,
        names: Vec<String>,
    },
    /// A deliberate experiment with two materials gave someone the idea of a craft (M5h).
    Insight {
        entity: EntityId,
        name: String,
        recipe: String,
        tried: Vec<crate::entity::ResourceKind>,
    },
    /// Someone marked a craft into a settlement's records (M5h).
    Recorded {
        entity: EntityId,
        name: String,
        recipe: String,
        records: EntityId,
    },
    /// Someone learned a craft from records rather than from a person (M5h). `recovered`
    /// when nobody living could do it any more: the records brought it back.
    Studied {
        entity: EntityId,
        name: String,
        recipe: String,
        records: EntityId,
        recovered: bool,
    },
    /// A dream or vision came to someone (M5i), and whether they believed it. `why` says
    /// what came of it, or why it came to nothing.
    Revealed {
        entity: EntityId,
        name: String,
        /// A vision (awake) rather than a dream (asleep).
        vision: bool,
        revelation: crate::agent::Revelation,
        believed: bool,
        why: String,
    },
    /// A sign in the sky during a drought or a time of plenty (M5i): how many saw it and
    /// how many it moved.
    OmenSeen {
        /// `drought` or `bounty`.
        during: String,
        saw: u32,
        moved: u32,
    },
    /// One good is now taken mostly to pass on: commodity money (M5e).
    MoneyEmerged {
        good: crate::entity::ResourceKind,
    },
    /// An observer chose which model thinks for this person (None: the world default).
    ModelAssigned {
        entity: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
}

impl EventKind {
    pub fn name(&self) -> &'static str {
        match self {
            EventKind::WorldCreated { .. } => "world_created",
            EventKind::ResourceDepleted { .. } => "resource_depleted",
            EventKind::ResourceReplenished { .. } => "resource_replenished",
            EventKind::Born { .. } => "born",
            EventKind::Died { .. } => "died",
            EventKind::Matured { .. } => "matured",
            EventKind::PairBonded { .. } => "pair_bonded",
            EventKind::Hunted { .. } => "hunted",
            EventKind::Intervened { .. } => "intervened",
            EventKind::Discovered { .. } => "discovered",
            EventKind::Taught { .. } => "taught",
            EventKind::KnowledgeLost { .. } => "knowledge_lost",
            EventKind::StructureStarted { .. } => "structure_started",
            EventKind::StructureCompleted { .. } => "structure_completed",
            EventKind::InterventionModeChanged { .. } => "intervention_mode_changed",
            EventKind::PopulationLimitChanged { .. } => "population_limit_changed",
            EventKind::Quarrelled { .. } => "quarrelled",
            EventKind::Shared { .. } => "shared",
            EventKind::RoleRecognised { .. } => "role_recognised",
            EventKind::RoleLost { .. } => "role_lost",
            EventKind::GoalAdopted { .. } => "goal_adopted",
            EventKind::Deliberated { .. } => "deliberated",
            EventKind::ModelAssigned { .. } => "model_assigned",
            EventKind::SettlementFounded { .. } => "settlement_founded",
            EventKind::SettlementAbandoned { .. } => "settlement_abandoned",
            EventKind::LeadershipProposed { .. } => "leadership_proposed",
            EventKind::LeaderElected { .. } => "leader_elected",
            EventKind::LeadershipEnded { .. } => "leadership_ended",
            EventKind::PriorityChosen { .. } => "priority_chosen",
            EventKind::AnimalsArrived { .. } => "animals_arrived",
            EventKind::Harvested { .. } => "harvested",
            EventKind::Tamed { .. } => "tamed",
            EventKind::Slaughtered { .. } => "slaughtered",
            EventKind::FieldWentWild { .. } => "field_went_wild",
            EventKind::StructureRuined { .. } => "structure_ruined",
            EventKind::RuinCleared { .. } => "ruin_cleared",
            EventKind::Stole { .. } => "stole",
            EventKind::BeliefFormed { .. } => "belief_formed",
            EventKind::RitualHeld { .. } => "ritual_held",
            EventKind::NormBroken { .. } => "norm_broken",
            EventKind::Cared { .. } => "cared",
            EventKind::Exchanged { .. } => "exchanged",
            EventKind::MarketRecognised { .. } => "market_recognised",
            EventKind::MoneyEmerged { .. } => "money_emerged",
            EventKind::FactionLeft { .. } => "faction_left",
            EventKind::StanceChanged { .. } => "stance_changed",
            EventKind::Fought { .. } => "fought",
            EventKind::Succeeded { .. } => "succeeded",
            EventKind::RuleDeclared { .. } => "rule_declared",
            EventKind::HearingHeld { .. } => "hearing_held",
            EventKind::SchoolFounded { .. } => "school_founded",
            EventKind::SchoolPassed { .. } => "school_passed",
            EventKind::FederationFormed { .. } => "federation_formed",
            EventKind::GovernanceChanged { .. } => "governance_changed",
            EventKind::DroveOff { .. } => "drove_off",
            EventKind::Raided { .. } => "raided",
            EventKind::WarBegan { .. } => "war_began",
            EventKind::PeaceMade { .. } => "peace_made",
            EventKind::Insight { .. } => "insight",
            EventKind::Recorded { .. } => "recorded",
            EventKind::Studied { .. } => "studied",
            EventKind::Revealed { .. } => "revealed",
            EventKind::OmenSeen { .. } => "omen_seen",
        }
    }
}
