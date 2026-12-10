use serde::{Deserialize, Serialize};

use crate::entity::{EntityId, ResourceKind};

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
}

impl EventKind {
    pub fn name(&self) -> &'static str {
        match self {
            EventKind::WorldCreated { .. } => "world_created",
            EventKind::ResourceDepleted { .. } => "resource_depleted",
            EventKind::ResourceReplenished { .. } => "resource_replenished",
        }
    }
}
