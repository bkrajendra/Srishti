//! Social life: memories, goals, reputation and evidence-based role labels (spec 7.1, 9, 12).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::entity::EntityId;

/// Something a person remembers. Salience fades; the weakest is forgotten when memory is full.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryItem {
    pub tick: u64,
    pub kind: MemoryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<EntityId>,
    /// Recipe or building kind, where relevant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 0..=1. How strongly it is remembered.
    pub salience: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    ChildBorn,
    Bereaved,
    Partnered,
    Discovered,
    WasTaught,
    Taught,
    Built,
    Quarrel,
    Injured,
    HuntedWell,
    WasHelped,
    /// Someone took food from their home (M5b).
    Robbed,
    /// They took part in a mourning or a rite (M5d).
    Gathered,
    /// They came to blows with someone (M5f).
    Fought,
    /// They saw someone killed (M5f).
    SawKilling,
    /// They helped drive off a wolf, or were saved from one (M5f).
    DroveOff,
}

/// Why two people came to blows (M5f).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FightCause {
    /// A quarrel that went too far.
    Quarrel,
    /// Bad blood: one no longer trusts the other at all.
    Grudge,
    /// Caught taking food from a home.
    Theft,
    /// Defending a store against raiders from another place.
    Raid,
}

/// A raid someone has joined: take food from another place's store (M5f).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Raid {
    pub settlement: u32,
    pub store: crate::entity::EntityId,
    pub pos: crate::entity::Position,
    pub until_tick: u64,
}

/// Medium-term aim that biases routine choices (spec 7.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    ProvideFamily,
    MasterCraft,
    BuildShelter,
    TeachOthers,
    BeWithPeople,
    Explore,
    /// Keep faith with something they believe: hold or join its rites (M5d).
    HonourBelief,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalSource {
    /// Chosen by routine (tier 1) from personality and circumstances.
    Routine,
    /// Adopted from a validated deliberation (tier 2).
    Deliberated,
    /// Taken up from a dream or vision they believed (M5i), checked like a deliberation.
    Revealed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub kind: GoalKind,
    pub since_tick: u64,
    pub source: GoalSource,
    /// Short reason, for inspection.
    #[serde(default)]
    pub why: String,
    /// The person the goal is about, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
}

/// Descriptive social labels derived from behaviour and recognition, never assigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Gatherer,
    Hunter,
    Craftsperson,
    Builder,
    Teacher,
    Researcher,
    Farmer,
    /// Sits with the sick (M5d).
    Healer,
    /// Calls people together for mourning and rites (M5d).
    RitualLeader,
}

impl Role {
    pub const ALL: [Role; 9] = [
        Role::Gatherer,
        Role::Hunter,
        Role::Craftsperson,
        Role::Builder,
        Role::Teacher,
        Role::Researcher,
        Role::Farmer,
        Role::Healer,
        Role::RitualLeader,
    ];
}

/// Behaviour evidence per role (decaying counters) and who recognises it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RoleEvidence {
    pub behaviour: BTreeMap<Role, f32>,
    /// People who benefited, with the tick they last did.
    pub recognised_by: BTreeMap<Role, BTreeMap<EntityId, u64>>,
}

impl RoleEvidence {
    pub fn add(&mut self, role: Role, amount: f32) {
        *self.behaviour.entry(role).or_default() += amount;
    }

    pub fn recognise(&mut self, role: Role, by: EntityId, tick: u64) {
        self.recognised_by.entry(role).or_default().insert(by, tick);
    }

    pub fn recognisers(&self, role: Role) -> usize {
        self.recognised_by.get(&role).map_or(0, BTreeMap::len)
    }

    pub fn behaviour(&self, role: Role) -> f32 {
        self.behaviour.get(&role).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SocialState {
    /// 0..=1: how much the people who know this person trust them.
    pub reputation: f32,
    /// A researcher's notes (M5h): pairs of materials already tried together, as `a+b`
    /// keys, so nobody repeats a dead end they remember.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub notes: BTreeSet<String>,
    pub roles: Vec<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
    pub evidence: RoleEvidence,
    /// Model assigned for deliberation, by registry id. None means the world default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The shelter they have been sleeping under, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<EntityId>,
    /// Nights in a row spent away from home; the home is given up after a while.
    #[serde(default)]
    pub nights_away: u16,
    /// The latest deliberation, accepted or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought: Option<crate::cognition::Thought>,
    /// Places and dangers this person knows of, seen or heard (M5c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lore: Vec<Lore>,
    /// The words this person uses, by concept (a resource, animal, recipe or kin term). Coined,
    /// copied from others and changed a little in the copying (M5c part 2).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lexicon: BTreeMap<String, String>,
    /// Where they are heading to start a new place with their faction (M5f).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bound_for: Option<crate::entity::Position>,
    /// A raid they have joined (M5f).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raid: Option<Raid>,
    /// How readily they think each good can be passed on to someone else, 0..1 (M5e).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub saleability: BTreeMap<crate::entity::ResourceKind, f32>,
    /// What they believe causes their troubles, by the belief's name (M5d).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub beliefs: BTreeMap<String, Belief>,
    /// How strongly they expect others to behave in certain ways, 0..=1 (M5d).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub norms: BTreeMap<Norm, f32>,
    /// A mourning or rite they have called and are holding (M5d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosting: Option<Gathering>,
}

/// What a belief explains (M5d).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The land gives little: bushes stop growing back.
    Drought,
    /// People fall ill.
    Sickness,
    /// People die.
    Death,
    /// Wolves take people.
    Predator,
}

impl Cause {
    pub const ALL: [Cause; 4] = [
        Cause::Drought,
        Cause::Sickness,
        Cause::Death,
        Cause::Predator,
    ];
}

/// A belief as one person holds it. The name is made in the world, from the words of
/// whoever first held it; never a real religion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Belief {
    pub cause: Cause,
    /// 0..=1.
    pub strength: f32,
    pub since_tick: u64,
}

/// Expectations that grow from what people do and how others react (M5d).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Norm {
    /// Food is shared with one's own.
    ShareWithKin,
    /// What is in another household's home is theirs.
    LeaveOthersStores,
}

/// What kind of gathering (M5d).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RitualKind {
    /// After a death, those close come together.
    Mourning,
    /// A rite for a belief, in hard times.
    Rite,
}

/// A gathering someone has called (M5d).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gathering {
    pub kind: RitualKind,
    pub pos: crate::entity::Position,
    pub start_tick: u64,
    pub until_tick: u64,
    /// The belief a rite is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub belief: Option<String>,
    /// Who died, for a mourning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_whom: Option<EntityId>,
    /// Who has come, in order of arrival.
    #[serde(default)]
    pub attendees: Vec<EntityId>,
}

/// What a piece of lore is about (M5c).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    /// Berries to pick.
    Food,
    /// A predator about.
    Danger,
}

/// Something known about a place: seen with one's own eyes or heard from someone (M5c). Heard
/// lore can be stale or wrong; it is dropped once seen to be so.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lore {
    pub topic: Topic,
    pub pos: crate::entity::Position,
    /// The thing itself (a berry bush, a wolf), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<EntityId>,
    /// When it was last seen to be so, by whoever saw it.
    pub seen_tick: u64,
    /// Who told this person; `None` when they saw it themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_from: Option<EntityId>,
    /// How many tellings away from someone who saw it (0 = seen).
    #[serde(default)]
    pub hops: u8,
    /// 0..=1: how much it is believed.
    pub confidence: f32,
}
