use serde::{Deserialize, Serialize};

use crate::{config::WorldConfig, entity::EntityRecord, terrain::TerrainGrid};

/// Bump on any incompatible change to [`WorldSnapshot`]; add a migration in the loader.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// A complete, internally consistent copy of authoritative world state at one tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub schema_version: u32,
    pub sim_version: String,
    pub world_id: String,
    pub config: WorldConfig,
    pub tick: u64,
    pub next_entity_id: u64,
    pub next_event_seq: u64,
    /// Serialized RNG state, so replay continues the same random stream.
    pub rng: serde_json::Value,
    pub terrain: TerrainGrid,
    /// Sorted by entity id.
    pub entities: Vec<EntityRecord>,
}

/// Operator-controlled runtime settings persisted with each checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RuntimeState {
    pub tick: u64,
    pub paused: bool,
    /// Multiplier on the baseline tick rate.
    pub speed: f64,
    /// Ignore real-time pacing and run as fast as the host allows.
    pub max_speed: bool,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            tick: 0,
            paused: false,
            speed: 1.0,
            max_speed: false,
        }
    }
}
