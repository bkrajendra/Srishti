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
