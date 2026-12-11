use serde::{Deserialize, Serialize};

use crate::{config::WorldConfig, entity::EntityRecord, terrain::TerrainGrid};

/// Bump on any incompatible change to [`WorldSnapshot`]; add a migration in the loader.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 6;

/// Oldest snapshot schema the loader can upgrade.
pub const MIN_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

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
    #[serde(default)]
    pub weather: Weather,
    #[serde(default)]
    pub stats: WorldStats,
    /// True once any intervention mode above `observer` was ever enabled.
    #[serde(default)]
    pub influenced: bool,
    /// Recipes anyone in this world has ever succeeded with.
    #[serde(default)]
    pub discoveries: std::collections::BTreeSet<String>,
    /// Every human name ever used, so names never repeat.
    #[serde(default)]
    pub names: std::collections::BTreeSet<String>,
    /// Community memory: the most salient shared events, oldest first.
    #[serde(default)]
    pub chronicle: Vec<crate::event::HistoryEvent>,
    /// Every settlement ever recognised, abandoned ones included. Schema 5.
    #[serde(default)]
    pub settlements: Vec<crate::settlement::Settlement>,
    /// Trade record (M5e).
    #[serde(default)]
    pub economy: crate::economy::Economy,
}

/// Temporary environmental modifiers, set by nature interventions.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Weather {
    pub drought_until_tick: u64,
    pub bounty_until_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WorldStats {
    pub human_births: u32,
    pub human_deaths: u32,
    pub animal_births: u32,
    pub animal_deaths: u32,
    pub deaths_by_cause: std::collections::BTreeMap<crate::agent::DeathCause, u32>,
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
