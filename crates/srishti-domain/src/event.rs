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
    InterventionModeChanged {
        from: InterventionMode,
        to: InterventionMode,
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
            EventKind::InterventionModeChanged { .. } => "intervention_mode_changed",
        }
    }
}
