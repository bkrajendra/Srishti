//! Shared, backend-neutral domain types for Srishti.
//!
//! Nothing in this crate depends on ECS, database drivers or transport. Types that are
//! persisted carry explicit schema versions so old worlds can be migrated.

pub mod agent;
pub mod cognition;
pub mod config;
pub mod economy;
pub mod entity;
pub mod event;
pub mod settlement;
pub mod snapshot;
pub mod social;
pub mod terrain;
pub mod time;

pub use agent::{
    Activity, ActivityKind, AnimalState, Condition, Crop, DeathCause, Emotions, Genome, HumanState,
    Intervention, InterventionMode, Inventory, Knowledge, KnowledgeState, Life, LifeStage,
    LifeStats, Needs, Personality, Pregnancy, Relations, Revelation, Skill, Skills, StructureState,
    Tameness, Tie, Vitals,
};
pub use cognition::{
    AgentContext, BeliefBrief, CallOutcome, DeliberationOutcome, DeliberationRequest, LlmCall,
    MemoryBrief, PRIORITIES, PROPOSAL_SCHEMA_VERSION, PersonBrief, Proposal, SettlementBrief,
    Thought, Trigger,
};
pub use config::{ConfigError, GovernanceConfig, WorldConfig};
pub use economy::{Economy, Market, RatioPoint};
pub use entity::{Body, EntityId, EntityRecord, Locomotion, Position, ResourceKind, Sex, Species};
pub use event::{EventKind, HistoryEvent};
pub use settlement::{
    Case, Faction, GovernanceForm, Office, Relation, School, Settlement, Stance, Tally, Verdict,
};
pub use snapshot::{
    MIN_SNAPSHOT_SCHEMA_VERSION, RuntimeState, SNAPSHOT_SCHEMA_VERSION, Weather, WorldSnapshot,
    WorldStats,
};
pub use social::{
    Belief, Cause, FightCause, Gathering, Goal, GoalKind, GoalSource, Lore, MemoryItem, MemoryKind,
    Norm, Raid, RitualKind, Role, RoleEvidence, SocialState, Topic,
};
pub use terrain::{Terrain, TerrainGrid};
pub use time::{DAYS_PER_YEAR, Season, WorldTime};

/// Version of the simulation rules. Bump when a rule change alters outcomes for the same seed.
pub const SIM_VERSION: &str = "0.22.0";

/// Stable identifier of a persisted world.
pub type WorldId = String;
