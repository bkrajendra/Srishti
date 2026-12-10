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
}

impl Settlement {
    pub fn active(&self) -> bool {
        self.abandoned_tick.is_none()
    }
}
