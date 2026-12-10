//! ECS components and resources. Components are thin wrappers so that the domain crate
//! stays free of ECS dependencies.

use bevy_ecs::prelude::*;
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    EntityId, EventKind, HistoryEvent, Locomotion, Position, ResourceKind, Sex, Species,
    TerrainGrid, WorldConfig,
};

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(pub EntityId);

#[derive(Component, Debug, Clone, Copy)]
pub struct Pos(pub Position);

#[derive(Component, Debug, Clone)]
pub struct Human {
    pub name: String,
    pub sex: Sex,
    pub birth_tick: i64,
}

#[derive(Component, Debug, Clone)]
pub struct Animal {
    pub species: Species,
    pub sex: Sex,
    pub birth_tick: i64,
}

#[derive(Component, Debug, Clone)]
pub struct ResourceNode {
    pub kind: ResourceKind,
    pub quantity: f32,
    pub capacity: f32,
    pub regen_per_day: f32,
    pub depleted: bool,
}

#[derive(Component, Debug, Clone)]
pub struct Loco(pub Locomotion);

/// Authoritative logical clock. Advanced only by the schedule.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Clock {
    pub tick: u64,
    pub ticks_per_day: u32,
}

#[derive(Resource)]
pub struct SimRng(pub ChaCha8Rng);

#[derive(Resource)]
pub struct Terrain(pub TerrainGrid);

#[derive(Resource, Clone)]
pub struct Config(pub WorldConfig);

#[derive(Resource, Debug, Clone)]
pub struct WorldIdentity(pub String);

#[derive(Resource, Debug, Default)]
pub struct IdAllocator {
    pub next: u64,
}

/// Significant events produced during ticks, waiting to be drained by the host.
#[derive(Resource, Debug, Default)]
pub struct EventLog {
    pub next_seq: u64,
    pub pending: Vec<HistoryEvent>,
}

impl EventLog {
    pub fn record(&mut self, tick: u64, kind: EventKind) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.pending.push(HistoryEvent { seq, tick, kind });
    }
}
