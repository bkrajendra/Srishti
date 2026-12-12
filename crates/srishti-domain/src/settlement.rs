//! Emergent settlements (spec 13.3): recognised from where people sleep and build, never
//! spawned. A settlement is a label on facts the simulation already has.

use serde::{Deserialize, Serialize};

use crate::entity::{EntityId, Position};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settlement {
    pub id: u32,
    pub name: String,
    pub founded_tick: u64,
    /// Mean position of its buildings.
    pub center: Position,
    /// Distance from the centre to the farthest building, in tiles.
    pub radius: f32,
    /// Finished buildings (shelters and stores) in it.
    pub structures: Vec<EntityId>,
    /// People whose home is one of its shelters.
    pub residents: Vec<EntityId>,
    pub peak_residents: u32,
    /// Food in its stores at the last count.
    #[serde(default)]
    pub stored_food: u32,
    /// Days in a row it has not met the conditions of a settlement.
    #[serde(default)]
    pub quiet_days: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abandoned_tick: Option<u64>,
    /// 0..=1: how much its people need someone to coordinate them, smoothed over days.
    #[serde(default)]
    pub pressure: f32,
    /// The person its residents chose to lead them, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub office: Option<Office>,
    /// Tick an announced election will be held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub election_tick: Option<u64>,
    /// Tick of the latest proposal or end of office, so elections are not called every day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_change_tick: Option<u64>,
    /// Elections held here.
    #[serde(default)]
    pub elections: u32,
    /// Groups of residents who trust each other, largest first (M5f).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factions: Vec<Faction>,
    /// How its people stand with other settlements' people (M5f).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<Relation>,
    /// Tick a group last left to found a new place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_split_tick: Option<u64>,
    /// How it is governed now, and everyone who has held its office, in order (M5g).
    #[serde(default)]
    pub form: GovernanceForm,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub past_leaders: Vec<EntityId>,
    /// Elections in a row won by kin of the leader before.
    #[serde(default)]
    pub kin_streak: u32,
    /// Norms its office has declared its rules (M5g).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::social::Norm>,
    /// Breaches seen and waiting for a hearing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<Case>,
    /// Hearings each person has lost here, and those sent away for good.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub convictions: Vec<(EntityId, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exiled: Vec<EntityId>,
    /// Lessons given by its residents lately: (teacher, pupil, tick).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lessons: Vec<(EntityId, EntityId, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schools: Vec<School>,
    /// The federation it belongs to: the lowest id among its members (M5g).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<u32>,
}

/// A breach of a norm, seen by others, waiting to be heard (M5g).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub accused: EntityId,
    pub norm: crate::social::Norm,
    pub tick: u64,
    /// The home that was robbed, and how much was taken, for a theft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<EntityId>,
    #[serde(default)]
    pub amount: u32,
}

/// What a hearing decided (M5g).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Not their rule yet, or a first breach of a minor one: a warning.
    Warned,
    /// They give back what they took, as far as they can.
    Compensation,
    /// They may no longer live there.
    Exile,
}

/// A teacher with regular pupils, known as a school (M5g). It outlives its founder: when the
/// teacher dies or leaves, their ablest pupil living there carries it on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct School {
    pub teacher: EntityId,
    pub founded_tick: u64,
    pub founder: EntityId,
    /// Everyone who has taught there, in order.
    pub masters: Vec<EntityId>,
    /// Lessons given there since it was recognised.
    #[serde(default)]
    pub lessons: u32,
    /// Days in a row the teacher has not lived there.
    #[serde(default)]
    pub away_days: u16,
}

/// Residents bound by mutual trust (M5f): a connected group in which each tie is trusted both
/// ways.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Faction {
    pub members: Vec<EntityId>,
    /// The member the others trust most.
    pub head: EntityId,
    /// Mean trust between members.
    pub cohesion: f32,
}

/// One settlement's standing with another (M5f).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub other: u32,
    /// Mean trust its residents place in the other's residents they know; 0.3 when none.
    pub trust: f32,
    /// Exchanges and pairings between residents of the two, ever.
    #[serde(default)]
    pub trades: u32,
    #[serde(default)]
    pub marriages: u32,
    pub stance: Stance,
    /// Raids this place has sent against the other, ever, and when the recent ones were
    /// (M5f).
    #[serde(default)]
    pub raids: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raid_ticks: Vec<u64>,
    /// Food its raiders have carried off from the other.
    #[serde(default)]
    pub loot: u32,
    /// The two are at war: raids back and forth until a year passes without one.
    #[serde(default)]
    pub at_war: bool,
    /// Wrongs this place holds against the other (thefts, fights, killings, raids by its
    /// people, competition for food in lean times), fading with time; subtracted from trust
    /// when judging the stance.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub grievance: f32,
    /// When its people were killed by the other's people, over the last year: a place that
    /// has lost enough is weary and sends no more raids there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub losses: Vec<u64>,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    Hostile,
    Wary,
    Neutral,
    Friendly,
    Allied,
}

/// Recognised authority (spec 14.1): a record of who residents chose, not a power. It lasts
/// while they keep trusting the leader, for one term at most.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Office {
    pub leader: EntityId,
    pub since_tick: u64,
    pub term_ends_tick: u64,
    /// Residents' mean trust in the leader, recomputed daily.
    pub acceptance: f32,
    /// Days in a row acceptance has been below the floor.
    #[serde(default)]
    pub low_days: u16,
    /// Days in a row the leader has not lived here.
    #[serde(default)]
    pub away_days: u16,
    /// What the leader asked the settlement to focus on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<crate::social::GoalKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority_tick: Option<u64>,
    /// Others who share the office when the place chose a council (M5g).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub council: Vec<EntityId>,
    /// Who takes over if the leader dies (M5g): their own kin first, else whom they trust most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heir: Option<EntityId>,
    /// Passed down in the family and held for life (M5g).
    #[serde(default)]
    pub hereditary: bool,
}

/// How a settlement is governed (M5g). Never scripted: it follows from how votes and
/// successions went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GovernanceForm {
    /// Nobody holds office.
    #[default]
    None,
    /// One leader, chosen by vote for a term.
    Chief,
    /// A few chosen together, when no one carried the vote.
    Council,
    /// A leader's family keeps the office, for life: a chief who rules as a king or queen.
    Hereditary,
}

/// Votes one candidate received.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub candidate: EntityId,
    pub votes: u32,
}

impl Settlement {
    pub fn active(&self) -> bool {
        self.abandoned_tick.is_none()
    }
}
