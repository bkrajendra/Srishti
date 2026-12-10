//! Authoritative Srishti simulation: a `bevy_ecs` world advanced by a fixed-step schedule.
//!
//! The simulation knows nothing about wall-clock time, networking or databases. The host
//! decides how many logical ticks to run; this crate guarantees that the same snapshot and
//! the same number of ticks produce the same result on the same build and platform.

mod components;
mod systems;
pub mod worldgen;

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::SingleThreadedExecutor;
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    Body, EntityId, EntityRecord, EventKind, HistoryEvent, SIM_VERSION, SNAPSHOT_SCHEMA_VERSION,
    TerrainGrid, WorldConfig, WorldSnapshot, WorldTime,
};

use components::*;

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("invalid world config: {0}")]
    Config(#[from] srishti_domain::ConfigError),
    #[error("snapshot schema {found} is not supported (expected {expected})")]
    SchemaVersion { found: u32, expected: u32 },
    #[error("snapshot is inconsistent: {0}")]
    Inconsistent(String),
    #[error("rng state could not be (de)serialised: {0}")]
    Rng(#[from] serde_json::Error),
}

/// Entity counts for status and metrics.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Census {
    pub humans: u32,
    pub animals: BTreeMap<String, u32>,
    pub resources: BTreeMap<String, u32>,
}

pub struct Simulation {
    world: World,
    schedule: Schedule,
}

/// Documented system order for one logical tick (spec section 16.4). Later phases slot in
/// between these without reordering existing ones.
fn build_schedule() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.set_executor(SingleThreadedExecutor::new());
    schedule.add_systems(
        (
            systems::advance_clock,        // 1. clock
            systems::regenerate_resources, // 2. environment
            systems::choose_destinations,  // 5. routine behaviour
            systems::move_entities,        // 7. movement
            systems::graze,                // 7. work: consumption
        )
            .chain(),
    );
    schedule
}

impl Simulation {
    /// Generate a brand new world from its config and seed.
    pub fn create(world_id: impl Into<String>, config: WorldConfig) -> Result<Self, SimError> {
        config.validate()?;
        let g = worldgen::generate(&config);
        let mut sim = Self::assemble(
            world_id.into(),
            config.clone(),
            0,
            g.next_entity_id,
            0,
            g.rng,
            g.terrain,
            g.entities,
        )?;
        let mut log = sim.world.resource_mut::<EventLog>();
        log.record(
            0,
            EventKind::WorldCreated {
                seed: config.seed,
                humans: g.humans,
                animals: g.animals,
            },
        );
        Ok(sim)
    }

    /// Rebuild a world from a snapshot. Pending events are not part of a snapshot; the host
    /// must persist drained events together with the snapshot it pairs them with.
    pub fn restore(snapshot: WorldSnapshot) -> Result<Self, SimError> {
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(SimError::SchemaVersion {
                found: snapshot.schema_version,
                expected: SNAPSHOT_SCHEMA_VERSION,
            });
        }
        let rng: ChaCha8Rng = serde_json::from_value(snapshot.rng)?;
        Self::assemble(
            snapshot.world_id,
            snapshot.config,
            snapshot.tick,
            snapshot.next_entity_id,
            snapshot.next_event_seq,
            rng,
            snapshot.terrain,
            snapshot.entities,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn assemble(
        world_id: String,
        config: WorldConfig,
        tick: u64,
        next_entity_id: u64,
        next_event_seq: u64,
        rng: ChaCha8Rng,
        terrain: TerrainGrid,
        mut entities: Vec<EntityRecord>,
    ) -> Result<Self, SimError> {
        if terrain.tiles.len() != (terrain.width * terrain.height) as usize
            || terrain.elevation.len() != terrain.tiles.len()
        {
            return Err(SimError::Inconsistent(
                "terrain size does not match dimensions".into(),
            ));
        }
        entities.sort_by_key(|e| e.id);
        if entities.windows(2).any(|w| w[0].id == w[1].id) {
            return Err(SimError::Inconsistent("duplicate entity id".into()));
        }
        if entities.last().is_some_and(|e| e.id.0 >= next_entity_id) {
            return Err(SimError::Inconsistent("entity id beyond allocator".into()));
        }

        let mut world = World::new();
        world.insert_resource(Clock {
            tick,
            ticks_per_day: config.ticks_per_day,
        });
        world.insert_resource(SimRng(rng));
        world.insert_resource(Terrain(terrain));
        world.insert_resource(Config(config));
        world.insert_resource(WorldIdentity(world_id));
        world.insert_resource(IdAllocator {
            next: next_entity_id,
        });
        world.insert_resource(EventLog {
            next_seq: next_event_seq,
            pending: Vec::new(),
        });
        for record in entities {
            spawn_record(&mut world, record);
        }
        Ok(Self {
            world,
            schedule: build_schedule(),
        })
    }

    /// Run exactly `ticks` logical ticks.
    pub fn step(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.schedule.run(&mut self.world);
        }
    }

    pub fn tick(&self) -> u64 {
        self.world.resource::<Clock>().tick
    }

    pub fn time(&self) -> WorldTime {
        let c = self.world.resource::<Clock>();
        WorldTime::from_tick(c.tick, c.ticks_per_day)
    }

    pub fn world_id(&self) -> &str {
        &self.world.resource::<WorldIdentity>().0
    }

    pub fn config(&self) -> &WorldConfig {
        &self.world.resource::<Config>().0
    }

    pub fn terrain(&self) -> &TerrainGrid {
        &self.world.resource::<Terrain>().0
    }

    /// Take events produced since the last drain. The caller owns persisting them.
    pub fn drain_events(&mut self) -> Vec<HistoryEvent> {
        std::mem::take(&mut self.world.resource_mut::<EventLog>().pending)
    }

    /// All entities in ascending id order.
    pub fn entities(&mut self) -> Vec<EntityRecord> {
        let mut q = self.world.query::<(
            &Id,
            &Pos,
            Option<&Human>,
            Option<&Animal>,
            Option<&ResourceNode>,
            Option<&Loco>,
        )>();
        let mut out: Vec<EntityRecord> = q.iter(&self.world).filter_map(to_record).collect();
        out.sort_by_key(|e| e.id);
        out
    }

    pub fn entity(&mut self, id: EntityId) -> Option<EntityRecord> {
        let mut q = self.world.query::<(
            &Id,
            &Pos,
            Option<&Human>,
            Option<&Animal>,
            Option<&ResourceNode>,
            Option<&Loco>,
        )>();
        q.iter(&self.world)
            .find(|row| row.0.0 == id)
            .and_then(to_record)
    }

    pub fn census(&mut self) -> Census {
        let mut c = Census::default();
        let mut q = self
            .world
            .query::<(Option<&Human>, Option<&Animal>, Option<&ResourceNode>)>();
        for (h, a, r) in q.iter(&self.world) {
            if h.is_some() {
                c.humans += 1;
            }
            if let Some(a) = a {
                *c.animals.entry(enum_name(&a.species)).or_default() += 1;
            }
            if let Some(r) = r {
                *c.resources.entry(enum_name(&r.kind)).or_default() += 1;
            }
        }
        c
    }

    /// Consistent copy of the authoritative state at the current tick.
    pub fn snapshot(&mut self) -> Result<WorldSnapshot, SimError> {
        let rng = serde_json::to_value(&self.world.resource::<SimRng>().0)?;
        let entities = self.entities();
        let clock = *self.world.resource::<Clock>();
        Ok(WorldSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            sim_version: SIM_VERSION.to_string(),
            world_id: self.world_id().to_string(),
            config: self.config().clone(),
            tick: clock.tick,
            next_entity_id: self.world.resource::<IdAllocator>().next,
            next_event_seq: self.world.resource::<EventLog>().next_seq,
            rng,
            terrain: self.terrain().clone(),
            entities,
        })
    }
}

fn enum_name<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn spawn_record(world: &mut World, r: EntityRecord) {
    let mut e = world.spawn((Id(r.id), Pos(r.position)));
    match r.body {
        Body::Human {
            name,
            sex,
            birth_tick,
        } => {
            e.insert(Human {
                name,
                sex,
                birth_tick,
            });
        }
        Body::Animal {
            species,
            sex,
            birth_tick,
        } => {
            e.insert(Animal {
                species,
                sex,
                birth_tick,
            });
        }
        Body::Resource {
            kind,
            quantity,
            capacity,
            regen_per_day,
            depleted,
        } => {
            e.insert(ResourceNode {
                kind,
                quantity,
                capacity,
                regen_per_day,
                depleted,
            });
        }
    }
    if let Some(l) = r.locomotion {
        e.insert(Loco(l));
    }
}

type RecordRow<'a> = (
    &'a Id,
    &'a Pos,
    Option<&'a Human>,
    Option<&'a Animal>,
    Option<&'a ResourceNode>,
    Option<&'a Loco>,
);

fn to_record((id, pos, h, a, r, l): RecordRow<'_>) -> Option<EntityRecord> {
    let body = if let Some(h) = h {
        Body::Human {
            name: h.name.clone(),
            sex: h.sex,
            birth_tick: h.birth_tick,
        }
    } else if let Some(a) = a {
        Body::Animal {
            species: a.species,
            sex: a.sex,
            birth_tick: a.birth_tick,
        }
    } else {
        let r = r?;
        Body::Resource {
            kind: r.kind,
            quantity: r.quantity,
            capacity: r.capacity,
            regen_per_day: r.regen_per_day,
            depleted: r.depleted,
        }
    };
    Some(EntityRecord {
        id: id.0,
        position: pos.0,
        body,
        locomotion: l.map(|l| l.0.clone()),
    })
}

#[cfg(test)]
mod tests;
