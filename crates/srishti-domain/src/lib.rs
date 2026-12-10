//! Shared, backend-neutral domain types for Srishti.
//!
//! Nothing in this crate depends on ECS, database drivers or transport. Types that are
//! persisted carry explicit schema versions so old worlds can be migrated.

pub mod config;
pub mod entity;
pub mod event;
pub mod snapshot;
pub mod terrain;
pub mod time;

pub use config::{ConfigError, WorldConfig};
pub use entity::{Body, EntityId, EntityRecord, Locomotion, Position, ResourceKind, Sex, Species};
pub use event::{EventKind, HistoryEvent};
pub use snapshot::{RuntimeState, SNAPSHOT_SCHEMA_VERSION, WorldSnapshot};
pub use terrain::{Terrain, TerrainGrid};
pub use time::WorldTime;

/// Version of the simulation rules. Bump when a rule change alters outcomes for the same seed.
pub const SIM_VERSION: &str = "0.1.0";

/// Stable identifier of a persisted world.
pub type WorldId = String;
