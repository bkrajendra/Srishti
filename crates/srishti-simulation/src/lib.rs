//! Authoritative Srishti simulation: a `bevy_ecs` world advanced by a fixed-step schedule.
//!
//! The simulation knows nothing about wall-clock time, networking or databases. The host
//! decides how many logical ticks to run; this crate guarantees that the same snapshot and
//! the same number of ticks produce the same result on the same build and platform.

// ECS system signatures are long by nature; splitting them into aliases hurts readability.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

pub mod cognition;
mod components;
pub mod deity;
pub mod economy;
mod genetics;
pub mod landform;
pub mod language;
pub mod nav;
pub mod recipes;
mod rules;
mod systems;
pub mod worldgen;

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use bevy_ecs::query::QueryData;
use bevy_ecs::schedule::SingleThreadedExecutor;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    AnimalState, Body, EntityId, EntityRecord, EventKind, HistoryEvent, HumanState, Intervention,
    InterventionMode, LifeStage, Locomotion, MIN_SNAPSHOT_SCHEMA_VERSION, Position, ResourceKind,
    SIM_VERSION, SNAPSHOT_SCHEMA_VERSION, Sex, TerrainGrid, WorldConfig, WorldSnapshot, WorldStats,
    WorldTime,
};

use components::*;

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("invalid world config: {0}")]
    Config(#[from] srishti_domain::ConfigError),
    #[error("snapshot schema {found} is not supported (expected {min}..={expected})")]
    SchemaVersion { found: u32, min: u32, expected: u32 },
    #[error("snapshot is inconsistent: {0}")]
    Inconsistent(String),
    #[error("rng state could not be (de)serialised: {0}")]
    Rng(#[from] serde_json::Error),
    #[error("intervention not allowed: {0}")]
    NotAllowed(String),
    #[error("invalid intervention: {0}")]
    InvalidIntervention(String),
}

/// One mobile entity as an observer frame shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoverView {
    pub id: EntityId,
    pub pos: Position,
    pub target: Option<Position>,
    pub activity: Option<srishti_domain::ActivityKind>,
    /// What a person has in hand or carries for what they are doing, so it can be drawn.
    pub held: Option<srishti_domain::ResourceKind>,
    /// The tool a person works with for what they are doing.
    pub tool: Option<srishti_domain::ResourceKind>,
}

/// Entity counts for status and metrics.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Census {
    pub humans: u32,
    pub animals: BTreeMap<String, u32>,
    pub resources: BTreeMap<String, u32>,
    /// Living humans by life stage.
    pub stages: BTreeMap<String, u32>,
    pub pregnancies: u32,
    pub max_generation: u32,
    pub stats: WorldStats,
    /// Finished buildings by kind.
    pub structures: BTreeMap<String, u32>,
    /// Building sites still under construction.
    pub sites: u32,
    /// Buildings fallen to ruin and not yet cleared.
    pub ruins: u32,
    /// Living people who can reliably do each recipe (discovered or better).
    pub knowledge: BTreeMap<String, u32>,
    /// Recipes known to at least one living person or ever discovered and not yet lost.
    pub discoveries: Vec<String>,
    /// Living people currently recognised in each role.
    pub roles: BTreeMap<String, u32>,
    /// Settlements people live in now.
    pub settlements: u32,
    /// Food held in shared stores.
    pub stored_food: u32,
}

pub struct Simulation {
    world: World,
    schedule: Schedule,
}

/// Documented system order for one logical tick (spec section 16.4, `docs/simulation-model.md`).
/// Commands (spawns, deaths) are applied between chained systems.
fn build_schedule() -> Schedule {
    use systems::*;
    let mut schedule = Schedule::default();
    schedule.set_executor(SingleThreadedExecutor::new());
    schedule.add_systems(
        (
            (
                environment::advance_clock,        // 1. clock
                environment::regenerate_resources, // 2. environment
                // 3. perception: built from the state at the start of the tick, so a
                // restored world sees exactly what an uninterrupted one would.
                index::build_index,
                needs::update_humans, // 4. biology
                needs::update_animals,
                needs::illness,
                social::daily,
                belief::daily,   // beliefs, gatherings, norms (M5d)
                exchange::daily, // trade rates, markets, money (M5e)
                social::weather_structures,
                farming::grow_fields,
                farming::keep_animals,
                settlement::stocktake,
                governance::govern,
                faction::daily,   // factions, fission, relations (M5f)
                law::daily,       // rules, hearings, schools, federations (M5g)
                speech::perceive, // sight, warnings (M5c)
                human_ai::decide, // 5. decisions
                animal_ai::decide,
            )
                .chain(),
            (
                movement::move_entities, // 6. movement
                act::humans,             // 7. work and interaction
                act::animals,
                crowd::separate,    // after work, so no tick ends with people stacked
                life::human_births, // 8. life cycle
                life::grow,
                life::animal_births,
                ecology::migrate,
                death::resolve,        // 9. death and legacy
                social::digest_events, // 10. memory and chronicle
            )
                .chain(),
        )
            .chain(),
    );
    schedule
}

/// State restored alongside entities that is not part of world generation.
#[derive(Default)]
struct Extras {
    weather: srishti_domain::Weather,
    stats: WorldStats,
    influenced: bool,
    names: std::collections::BTreeSet<String>,
    discoveries: std::collections::BTreeSet<String>,
    chronicle: Vec<HistoryEvent>,
    settlements: Vec<srishti_domain::Settlement>,
    economy: srishti_domain::Economy,
}

impl Simulation {
    /// Generate a brand new world from its config and seed.
    pub fn create(world_id: impl Into<String>, config: WorldConfig) -> Result<Self, SimError> {
        config.validate()?;
        let g = worldgen::generate(&config);
        let extras = Extras {
            names: g.names,
            influenced: config.intervention_mode > InterventionMode::Observer,
            ..Default::default()
        };
        let mut sim = Self::assemble(
            world_id.into(),
            config.clone(),
            0,
            g.next_entity_id,
            0,
            g.rng,
            g.terrain,
            g.entities,
            extras,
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
        // The world's beginning opens its chronicle, even if the host drains events before
        // the first tick.
        let created = log.pending.last().cloned();
        let next = log.next_seq;
        let mut chronicle = sim.world.resource_mut::<Chronicle>();
        chronicle.entries.extend(created);
        chronicle.cursor = next;
        Ok(sim)
    }

    /// Rebuild a world from a snapshot. Pending events are not part of a snapshot; the host
    /// must persist drained events together with the snapshot it pairs them with.
    /// Schema 1 worlds (before agents had inner state) are upgraded deterministically.
    pub fn restore(snapshot: WorldSnapshot) -> Result<Self, SimError> {
        if !(MIN_SNAPSHOT_SCHEMA_VERSION..=SNAPSHOT_SCHEMA_VERSION)
            .contains(&snapshot.schema_version)
        {
            return Err(SimError::SchemaVersion {
                found: snapshot.schema_version,
                min: MIN_SNAPSHOT_SCHEMA_VERSION,
                expected: SNAPSHOT_SCHEMA_VERSION,
            });
        }
        let rng: ChaCha8Rng = serde_json::from_value(snapshot.rng)?;
        let mut entities = snapshot.entities;
        let mut names = snapshot.names;
        for e in &mut entities {
            upgrade_record(
                e,
                snapshot.config.seed,
                snapshot.tick,
                snapshot.config.ticks_per_day,
            );
            if let Body::Human { name, .. } = &e.body {
                names.insert(name.clone());
            }
        }
        let extras = Extras {
            weather: snapshot.weather,
            stats: snapshot.stats,
            influenced: snapshot.influenced,
            names,
            discoveries: snapshot.discoveries,
            chronicle: snapshot.chronicle,
            settlements: snapshot.settlements,
            economy: snapshot.economy,
        };
        Self::assemble(
            snapshot.world_id,
            snapshot.config,
            snapshot.tick,
            snapshot.next_entity_id,
            snapshot.next_event_seq,
            rng,
            snapshot.terrain,
            entities,
            extras,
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
        extras: Extras,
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
        world.insert_resource(Nav(nav::Regions::build(&terrain)));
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
        world.insert_resource(Weather(extras.weather));
        world.insert_resource(Stats(extras.stats));
        world.insert_resource(Influenced(extras.influenced));
        world.insert_resource(Names(extras.names));
        world.insert_resource(Discoveries(extras.discoveries));
        world.insert_resource(Chronicle {
            notable: extras
                .chronicle
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::RoleRecognised { entity, .. } => Some(*entity),
                    _ => None,
                })
                .collect(),
            entries: extras.chronicle,
            cursor: next_event_seq,
        });
        world.insert_resource(Recipes(recipes::Book::load()));
        world.insert_resource(Index::default());
        world.insert_resource(Ponder::default());
        world.insert_resource(ThinkLimit::default());
        world.insert_resource(Settlements(extras.settlements));
        world.insert_resource(Trade(extras.economy));
        world.insert_resource(WolfAttacks::default());
        for record in entities {
            spawn_record(&mut world, record)?;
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

    /// True once interventions were ever allowed in this world.
    pub fn influenced(&self) -> bool {
        self.world.resource::<Influenced>().0
    }

    /// Take events produced since the last drain. The caller owns persisting them.
    /// Community memory: the most salient shared events, oldest first.
    pub fn chronicle(&self) -> &[HistoryEvent] {
        &self.world.resource::<Chronicle>().entries
    }

    /// Every settlement ever recognised, abandoned ones included, in founding order.
    /// The trade record (M5e).
    pub fn economy(&self) -> &srishti_domain::Economy {
        &self.world.resource::<Trade>().0
    }

    pub fn settlements(&self) -> &[srishti_domain::Settlement] {
        &self.world.resource::<Settlements>().0
    }

    pub fn drain_events(&mut self) -> Vec<HistoryEvent> {
        let pending = std::mem::take(&mut self.world.resource_mut::<EventLog>().pending);
        // Events recorded between ticks (interventions, a leader's priority) would otherwise
        // be drained before the end-of-tick digest sees them. They carry no memories, so
        // only the chronicle needs catching up.
        let next = self.world.resource::<EventLog>().next_seq;
        let mut chronicle = self.world.resource_mut::<Chronicle>();
        let cursor = chronicle.cursor;
        for e in pending.iter().filter(|e| e.seq >= cursor) {
            if matches!(
                e.kind,
                EventKind::Intervened { .. }
                    | EventKind::InterventionModeChanged { .. }
                    | EventKind::PriorityChosen { .. }
            ) {
                chronicle.entries.push(e.clone());
                if chronicle.entries.len() > systems::social::CHRONICLE_CAPACITY {
                    chronicle.entries.remove(1);
                }
            }
        }
        chronicle.cursor = chronicle.cursor.max(next);
        pending
    }

    /// All entities in ascending id order.
    pub fn entities(&mut self) -> Vec<EntityRecord> {
        let mut q = self.world.query::<Row>();
        let mut out: Vec<EntityRecord> = q.iter(&self.world).filter_map(to_record).collect();
        out.sort_by_key(|e| e.id);
        out
    }

    /// Ids of every entity, ascending: the set [`Self::entities`] would return, without
    /// building the records (M6b).
    pub fn entity_ids(&mut self) -> Vec<EntityId> {
        let mut q = self.world.query::<&Id>();
        let mut out: Vec<EntityId> = q.iter(&self.world).map(|id| id.0).collect();
        out.sort_unstable();
        out
    }

    /// Records for the given ids, ascending; ids that no longer exist are skipped.
    pub fn entities_in(&mut self, ids: &std::collections::BTreeSet<EntityId>) -> Vec<EntityRecord> {
        let mut q = self.world.query::<Row>();
        let mut out: Vec<EntityRecord> = q
            .iter(&self.world)
            .filter(|r| ids.contains(&r.id.0))
            .filter_map(to_record)
            .collect();
        out.sort_by_key(|e| e.id);
        out
    }

    /// Where every mobile entity is, where it is heading and what it is doing, ascending by
    /// id: what an observer frame needs, without building full records (M6b).
    pub fn movers(&mut self) -> Vec<MoverView> {
        use std::collections::HashMap;
        let mut targets: HashMap<EntityId, Option<ResourceKind>> = HashMap::new();
        let mut q = self.world.query::<&Activity>();
        for a in q.iter(&self.world) {
            if let Some(t) = a.0.target {
                targets.insert(t, None);
            }
        }
        if !targets.is_empty() {
            let mut q = self.world.query::<(&Id, &ResourceNode)>();
            for (id, r) in q.iter(&self.world) {
                if let Some(kind) = targets.get_mut(&id.0) {
                    *kind = Some(r.kind);
                }
            }
        }
        let mut q = self
            .world
            .query::<(&Id, &Pos, &Loco, Option<&Activity>, Option<&Inventory>)>();
        let book = &self.world.resource::<Recipes>().0;
        let mut out: Vec<MoverView> = q
            .iter(&self.world)
            .map(|(id, p, l, a, inv)| {
                let (held, tool) = match (a, inv) {
                    (Some(a), Some(inv)) => {
                        let node = a.0.target.and_then(|t| targets.get(&t).copied().flatten());
                        let recipe = a.0.recipe.as_deref().and_then(|r| book.get(r));
                        in_hand(a.0.kind, l.0.target.is_some(), node, &inv.0, recipe)
                    }
                    _ => (None, None),
                };
                MoverView {
                    id: id.0,
                    pos: p.0,
                    target: l.0.target,
                    activity: a.map(|a| a.0.kind),
                    held,
                    tool,
                }
            })
            .collect();
        out.sort_unstable_by_key(|m| m.id);
        out
    }

    /// Current quantity of every resource node, ascending by id.
    pub fn resource_levels(&mut self) -> Vec<(EntityId, f32)> {
        let mut q = self.world.query::<(&Id, &ResourceNode)>();
        let mut out: Vec<(EntityId, f32)> = q
            .iter(&self.world)
            .map(|(id, r)| (id.0, r.quantity))
            .collect();
        out.sort_unstable_by_key(|r| r.0);
        out
    }

    pub fn entity(&mut self, id: EntityId) -> Option<EntityRecord> {
        let mut q = self.world.query::<Row>();
        q.iter(&self.world)
            .find(|row| row.id.0 == id)
            .and_then(to_record)
    }

    pub fn census(&mut self) -> Census {
        let clock = *self.world.resource::<Clock>();
        let mut c = Census {
            stats: self.world.resource::<Stats>().0.clone(),
            ..Default::default()
        };
        let mut q = self.world.query::<(
            Option<&Human>,
            Option<&Life>,
            Option<&Animal>,
            Option<&ResourceNode>,
            Option<&Structure>,
            Option<&Mind>,
            Option<&Social>,
        )>();
        for (h, life, a, r, st, mind, social) in q.iter(&self.world) {
            for role in social.map(|s| s.0.roles.as_slice()).unwrap_or_default() {
                *c.roles.entry(enum_name(role)).or_default() += 1;
            }
            if let Some(st) = st {
                c.stored_food += st.0.stored_food();
                if st.0.complete && st.0.condition <= 0.0 && st.0.crop.is_none() {
                    c.ruins += 1;
                } else if st.0.complete {
                    *c.structures.entry(st.0.kind.clone()).or_default() += 1;
                } else {
                    c.sites += 1;
                }
            }
            if let Some(m) = mind {
                for (id, k) in &m.0 {
                    if k.proven() {
                        *c.knowledge.entry(id.clone()).or_default() += 1;
                    }
                }
            }
            if let Some(h) = h {
                c.humans += 1;
                let stage = LifeStage::human(clock.age_years(h.birth_tick));
                *c.stages.entry(enum_name(&stage)).or_default() += 1;
                if let Some(l) = life {
                    c.pregnancies += u32::from(l.0.pregnancy.is_some());
                    c.max_generation = c.max_generation.max(l.0.generation);
                }
            }
            if let Some(a) = a {
                *c.animals.entry(enum_name(&a.species)).or_default() += 1;
            }
            if let Some(r) = r {
                *c.resources.entry(enum_name(&r.kind)).or_default() += 1;
            }
        }
        let s = &self.world.resource::<Settlements>().0;
        c.settlements = s.iter().filter(|s| s.active()).count() as u32;
        c.discoveries = self
            .world
            .resource::<Discoveries>()
            .0
            .iter()
            .cloned()
            .collect();
        c
    }

    /// Raise the intervention mode. Lowering is refused so a world's history stays honest:
    /// once influenced, always marked influenced.
    pub fn set_intervention_mode(&mut self, mode: InterventionMode) -> Result<(), SimError> {
        let from = self.config().intervention_mode;
        if mode < from {
            return Err(SimError::NotAllowed(format!(
                "intervention mode can only be raised (currently {})",
                enum_name(&from)
            )));
        }
        if mode == from {
            return Ok(());
        }
        self.world.resource_mut::<Config>().0.intervention_mode = mode;
        self.world.resource_mut::<Influenced>().0 = true;
        let tick = self.tick();
        self.world
            .resource_mut::<EventLog>()
            .record(tick, EventKind::InterventionModeChanged { from, to: mode });
        Ok(())
    }

    /// Change the population ceilings (M6a, decision 2). Either may be left unchanged. The
    /// result must still be a valid configuration (together at most 5,000, and no lower
    /// than the founding counts). Lowering below the living count stops births and animal
    /// arrivals only; nobody is removed. Recorded in history; does not mark the world
    /// influenced, since it is an operating limit and not an act in the world.
    pub fn set_population_limits(
        &mut self,
        max_humans: Option<u32>,
        max_animals: Option<u32>,
    ) -> Result<(), SimError> {
        let old = self.config().clone();
        let mut new = old.clone();
        new.max_humans = max_humans.unwrap_or(old.max_humans);
        new.max_animals = max_animals.unwrap_or(old.max_animals);
        new.validate()?;
        if (new.max_humans, new.max_animals) == (old.max_humans, old.max_animals) {
            return Ok(());
        }
        let mut cfg = self.world.resource_mut::<Config>();
        cfg.0.max_humans = new.max_humans;
        cfg.0.max_animals = new.max_animals;
        let tick = self.tick();
        self.world.resource_mut::<EventLog>().record(
            tick,
            EventKind::PopulationLimitChanged {
                humans: (old.max_humans, new.max_humans),
                animals: (old.max_animals, new.max_animals),
            },
        );
        Ok(())
    }

    /// Apply an observer intervention at the current tick. Recorded in history.
    pub fn intervene(&mut self, act: Intervention) -> Result<(), SimError> {
        if self.config().intervention_mode < InterventionMode::Nature {
            return Err(SimError::NotAllowed(
                "this world is in observer mode".into(),
            ));
        }
        if matches!(act, Intervention::Message { .. } | Intervention::Omen)
            && self.config().intervention_mode < InterventionMode::Deity
        {
            return Err(SimError::NotAllowed(
                "dreams, visions and omens need deity mode".into(),
            ));
        }
        let tick = self.tick();
        let tpd = u64::from(self.config().ticks_per_day);
        let walkable = |t: &TerrainGrid, x: f32, y: f32| t.walkable(x, y);
        match &act {
            Intervention::Message { entity, revelation } => self.reveal(*entity, revelation)?,
            Intervention::Omen => self.omen()?,
            Intervention::Drought { days } | Intervention::Bounty { days } => {
                if !(1..=365).contains(days) {
                    return Err(SimError::InvalidIntervention("days must be 1..=365".into()));
                }
                let until = tick + u64::from(*days) * tpd;
                let mut w = self.world.resource_mut::<Weather>();
                if matches!(act, Intervention::Drought { .. }) {
                    w.0.drought_until_tick = until;
                    w.0.bounty_until_tick = 0;
                } else {
                    w.0.bounty_until_tick = until;
                    w.0.drought_until_tick = 0;
                }
            }
            Intervention::SpawnResource { kind, x, y } => {
                let t = self.terrain();
                let ok = match kind {
                    ResourceKind::Water => {
                        t.get(x.floor() as i64, y.floor() as i64)
                            == Some(srishti_domain::Terrain::Water)
                    }
                    ResourceKind::Meat => false,
                    _ => walkable(t, *x, *y),
                };
                if !ok {
                    return Err(SimError::InvalidIntervention(
                        "resource cannot be placed on that tile".into(),
                    ));
                }
                let (capacity, regen_per_day) = worldgen::resource_params(*kind);
                let id = self.world.resource_mut::<IdAllocator>().alloc();
                let pos = Position::new(x.floor() + 0.5, y.floor() + 0.5);
                spawn_record(
                    &mut self.world,
                    EntityRecord {
                        id,
                        position: pos,
                        body: Body::Resource {
                            kind: *kind,
                            quantity: capacity,
                            capacity,
                            regen_per_day,
                            depleted: false,
                        },
                        locomotion: None,
                        human: None,
                        animal: None,
                    },
                )?;
            }
            Intervention::SpawnAnimals {
                species,
                count,
                x,
                y,
            } => {
                let living = self.census().animals.values().sum::<u32>();
                let max = self.config().max_animals;
                if *count == 0 || *count > 10 || living + count > max {
                    return Err(SimError::InvalidIntervention(format!(
                        "count must be 1..=10 and stay within max_animals ({max})"
                    )));
                }
                if !walkable(self.terrain(), *x, *y) {
                    return Err(SimError::InvalidIntervention(
                        "animals must arrive on land".into(),
                    ));
                }
                let terrain = self.terrain().clone();
                for _ in 0..*count {
                    let mut rng = self.world.resource_mut::<SimRng>();
                    let rules = rules::species(*species);
                    let state = genetics::new_animal_state(&mut rng.0, *species, 0, None);
                    let age_days = rng
                        .0
                        .random_range(rules.maturity_years..rules.maturity_years * 2.0 + 0.01)
                        * 365.0;
                    let sex = if rng.0.random_bool(0.5) {
                        Sex::Female
                    } else {
                        Sex::Male
                    };
                    let centre = Position::new(*x, *y);
                    let at = worldgen::random_walkable_near(&terrain, &mut rng.0, centre, 2.0)
                        .unwrap_or(centre);
                    let id = self.world.resource_mut::<IdAllocator>().alloc();
                    spawn_record(
                        &mut self.world,
                        EntityRecord {
                            id,
                            position: at,
                            body: Body::Animal {
                                species: *species,
                                sex,
                                birth_tick: tick as i64 - (age_days as i64) * tpd as i64,
                            },
                            locomotion: Some(Locomotion {
                                speed: species.speed(),
                                target: None,
                                idle_ticks: 0,
                                path: Vec::new(),
                            }),
                            human: None,
                            animal: Some(Box::new(state)),
                        },
                    )?;
                }
            }
        }
        self.world
            .resource_mut::<EventLog>()
            .record(tick, EventKind::Intervened { intervention: act });
        Ok(())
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
            weather: self.world.resource::<Weather>().0,
            stats: self.world.resource::<Stats>().0.clone(),
            influenced: self.influenced(),
            names: self.world.resource::<Names>().0.clone(),
            discoveries: self.world.resource::<Discoveries>().0.clone(),
            chronicle: self.world.resource::<Chronicle>().entries.clone(),
            settlements: self.world.resource::<Settlements>().0.clone(),
            economy: self.world.resource::<Trade>().0.clone(),
        })
    }
}

fn enum_name<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Give schema-1 agents an inner state, seeded from the world seed and entity id so the
/// upgrade is deterministic.
fn upgrade_record(e: &mut EntityRecord, seed: u64, tick: u64, ticks_per_day: u32) {
    let mut rng = ChaCha8Rng::seed_from_u64(
        seed ^ e.id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5352_4953_4854_4932,
    );
    match &e.body {
        Body::Human { birth_tick, .. } if e.human.is_none() => {
            let genome = genetics::founder_genome(&mut rng);
            let mut state: HumanState = genetics::new_human_state(
                &mut rng,
                genome,
                srishti_domain::Relations::default(),
                0,
            );
            let age_days = ((tick as i64 - birth_tick).max(0) / i64::from(ticks_per_day)) as u32;
            state.life.lifespan_days = state.life.lifespan_days.max(age_days + 3650);
            e.human = Some(Box::new(state));
        }
        Body::Animal {
            species,
            birth_tick,
            ..
        } if e.animal.is_none() => {
            let mut state: AnimalState = genetics::new_animal_state(&mut rng, *species, 0, None);
            let age_days = ((tick as i64 - birth_tick).max(0) / i64::from(ticks_per_day)) as u32;
            state.life.lifespan_days = state.life.lifespan_days.max(age_days + 365);
            e.animal = Some(Box::new(state));
        }
        _ => {}
    }
}

fn spawn_record(world: &mut World, r: EntityRecord) -> Result<(), SimError> {
    let id = r.id;
    let mut e = world.spawn((Id(r.id), Pos(r.position)));
    match r.body {
        Body::Human {
            name,
            sex,
            birth_tick,
        } => {
            let state = r
                .human
                .ok_or_else(|| SimError::Inconsistent(format!("human {id} has no state")))?;
            e.insert((
                Human {
                    name,
                    sex,
                    birth_tick,
                },
                human_bundle(*state),
            ));
        }
        Body::Animal {
            species,
            sex,
            birth_tick,
        } => {
            let state = r
                .animal
                .ok_or_else(|| SimError::Inconsistent(format!("animal {id} has no state")))?;
            if let Some(m) = state.mother {
                e.insert(Mother(m));
            }
            if let Some(t) = state.tame {
                e.insert(Tame(t));
            }
            e.insert((
                Animal {
                    species,
                    sex,
                    birth_tick,
                },
                animal_bundle(*state),
            ));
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
        Body::Structure(state) => {
            e.insert(Structure(*state));
        }
    }
    if let Some(l) = r.locomotion {
        e.insert(Loco(l));
    }
    Ok(())
}

#[derive(QueryData)]
struct Row {
    id: &'static Id,
    pos: &'static Pos,
    loco: Option<&'static Loco>,
    human: Option<&'static Human>,
    animal: Option<&'static Animal>,
    resource: Option<&'static ResourceNode>,
    genome: Option<&'static Genome>,
    personality: Option<&'static Personality>,
    needs: Option<&'static Needs>,
    vitals: Option<&'static Vitals>,
    emotions: Option<&'static Emotions>,
    inventory: Option<&'static Inventory>,
    relations: Option<&'static Relations>,
    activity: Option<&'static Activity>,
    life: Option<&'static Life>,
    mother: Option<&'static Mother>,
    tame: Option<&'static Tame>,
    structure: Option<&'static Structure>,
    skills: Option<&'static Skills>,
    mind: Option<&'static Mind>,
    memory: Option<&'static Memory>,
    social: Option<&'static Social>,
}

fn to_record(r: RowItem<'_, '_>) -> Option<EntityRecord> {
    let mut human = None;
    let mut animal = None;
    let body = if let Some(h) = r.human {
        human = Some(Box::new(HumanState {
            genome: r.genome?.0,
            personality: r.personality?.0,
            needs: r.needs?.0,
            vitals: r.vitals?.0,
            emotions: r.emotions?.0,
            inventory: r.inventory?.0.clone(),
            relations: r.relations?.0.clone(),
            activity: r.activity?.0.clone(),
            life: r.life?.0.clone(),
            skills: r.skills.map(|s| s.0).unwrap_or_default(),
            knowledge: r.mind.map(|m| m.0.clone()).unwrap_or_default(),
            memory: r.memory.map(|m| m.0.clone()).unwrap_or_default(),
            social: r.social.map(|m| m.0.clone()).unwrap_or_default(),
        }));
        Body::Human {
            name: h.name.clone(),
            sex: h.sex,
            birth_tick: h.birth_tick,
        }
    } else if let Some(a) = r.animal {
        animal = Some(Box::new(AnimalState {
            needs: r.needs?.0,
            vitals: r.vitals?.0,
            activity: r.activity?.0.clone(),
            life: r.life?.0.clone(),
            mother: r.mother.map(|m| m.0),
            tame: r.tame.map(|t| t.0),
        }));
        Body::Animal {
            species: a.species,
            sex: a.sex,
            birth_tick: a.birth_tick,
        }
    } else if let Some(st) = r.structure {
        Body::Structure(Box::new(st.0.clone()))
    } else {
        let n = r.resource?;
        Body::Resource {
            kind: n.kind,
            quantity: n.quantity,
            capacity: n.capacity,
            regen_per_day: n.regen_per_day,
            depleted: n.depleted,
        }
    };
    Some(EntityRecord {
        id: r.id.0,
        position: r.pos.0,
        body,
        locomotion: r.loco.map(|l| l.0.clone()),
        human,
        animal,
    })
}

#[cfg(test)]
mod tests;

/// What someone holds and works with while doing `kind`: on the way anywhere, the bulkiest
/// load they carry; at the work, the stuff they gather; and the tool that fits the work, if
/// they own one. Only what observers draw; the rules ignore it.
fn in_hand(
    kind: srishti_domain::ActivityKind,
    moving: bool,
    node: Option<ResourceKind>,
    inv: &srishti_domain::Inventory,
    recipe: Option<&recipes::Recipe>,
) -> (Option<ResourceKind>, Option<ResourceKind>) {
    use ResourceKind as R;
    use srishti_domain::ActivityKind as A;
    let has = |k: R| inv.items.get(&k).is_some_and(|n| *n > 0);
    let axe = [R::CopperAxe, R::StoneAxe].into_iter().find(|k| has(*k));
    let bulkiest = || {
        inv.items
            .iter()
            .filter(|(k, n)| **n > 0 && !is_tool(**k))
            .max_by_key(|(k, n)| (srishti_domain::Inventory::weight(**k) * **n, **k))
            .map(|(k, _)| *k)
    };
    if moving {
        let tool = match kind {
            A::Gather | A::Salvage | A::Build => axe,
            A::Harvest | A::Forage => has(R::DiggingStick).then_some(R::DiggingStick),
            A::Hunt => has(R::StoneTool).then_some(R::StoneTool),
            _ => None,
        };
        return (bulkiest(), tool);
    }
    match kind {
        A::Gather | A::Forage | A::Harvest | A::Salvage => {
            let tool = match (kind, node) {
                (_, Some(R::Wood)) | (A::Salvage, _) => axe,
                (A::Harvest | A::Forage, _) => has(R::DiggingStick).then_some(R::DiggingStick),
                _ => None,
            };
            (node.or_else(bulkiest), tool)
        }
        A::Store | A::Fetch => (bulkiest(), None),
        A::Build => (None, axe),
        A::Craft => (None, recipe.and_then(|r| r.output.keys().next().copied())),
        A::Hunt => (None, has(R::StoneTool).then_some(R::StoneTool)),
        _ => (None, None),
    }
}

fn is_tool(k: ResourceKind) -> bool {
    use ResourceKind as R;
    matches!(
        k,
        R::StoneTool | R::StoneAxe | R::CopperAxe | R::DiggingStick | R::Cord | R::TallyStick
    )
}
