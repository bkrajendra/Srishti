//! Shared, backend-neutral domain types for Srishti.
//!
//! Nothing in this crate depends on ECS, database drivers or transport. Types that are
//! persisted carry explicit schema versions so old worlds can be migrated.

pub mod agent;
pub mod config;
pub mod entity;
pub mod event;
pub mod snapshot;
pub mod terrain;
pub mod time;

pub use agent::{
    Activity, ActivityKind, AnimalState, DeathCause, Emotions, Genome, HumanState, Intervention,
    InterventionMode, Inventory, Life, LifeStage, LifeStats, Needs, Personality, Pregnancy,
    Relations, Tie, Vitals,
};
pub use config::{ConfigError, WorldConfig};
pub use entity::{Body, EntityId, EntityRecord, Locomotion, Position, ResourceKind, Sex, Species};
pub use event::{EventKind, HistoryEvent};
pub use snapshot::{
    MIN_SNAPSHOT_SCHEMA_VERSION, RuntimeState, SNAPSHOT_SCHEMA_VERSION, Weather, WorldSnapshot,
    WorldStats,
};
pub use terrain::{Terrain, TerrainGrid};
pub use time::WorldTime;

/// Version of the simulation rules. Bump when a rule change alters outcomes for the same seed.
pub const SIM_VERSION: &str = "0.2.0";

/// Stable identifier of a persisted world.
pub type WorldId = String;
