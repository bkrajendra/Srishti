//! Natural ecology between births and deaths (M5a): when a species has died out or dwindled
//! on the map, a few of its kind may wander in from beyond the edge, as animals do from the
//! wider land around any valley. This is part of nature, not an observer act, and is
//! recorded as `animals_arrived`. Wolves only come where there is prey to live on.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{EventKind, Locomotion, Position, Sex, Species};

use crate::components::*;
use crate::genetics;

/// Below this many on the map, a species may be joined by newcomers.
fn floor(s: Species) -> usize {
    if s.is_predator() { 2 } else { 4 }
}

/// Daily chance that newcomers arrive while a species is below its floor.
const ARRIVAL_CHANCE: f64 = 1.0 / 45.0;
/// Wolves need at least this many herbivores in the land they would enter.
const PREY_FOR_WOLVES: usize = 20;

const SPECIES: [Species; 4] = [Species::Deer, Species::Rabbit, Species::Boar, Species::Wolf];

#[allow(clippy::too_many_arguments)]
pub fn migrate(
    clock: Res<Clock>,
    config: Res<Config>,
    nav: Res<Nav>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<IdAllocator>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
) {
    if !super::settlement::is_stocktake(&clock) {
        return;
    }
    let Some(largest) = nav.0.largest() else {
        return;
    };
    // Prey by region: wolves come to where the herds are, if it reaches the map edge.
    let mut prey: std::collections::BTreeMap<u32, usize> = Default::default();
    for a in index.animals.iter().filter(|a| a.kind.is_herbivore()) {
        *prey.entry(nav.0.at(a.pos)).or_default() += 1;
    }
    let mut total = index.animals.len();
    let max = config.0.max_animals as usize;
    let tick = clock.tick;
    for s in SPECIES {
        let here = index.animals.iter().filter(|a| a.kind == s).count();
        if here >= floor(s) || total + 2 > max {
            continue;
        }
        let region = if s.is_predator() {
            match prey
                .iter()
                .filter(|(r, n)| **n >= PREY_FOR_WOLVES && !nav.0.edge_tiles(**r).is_empty())
                .max_by_key(|(r, n)| (**n, std::cmp::Reverse(**r)))
            {
                Some((r, _)) => *r,
                None => continue,
            }
        } else {
            largest
        };
        let edge = nav.0.edge_tiles(region);
        if edge.is_empty() || !rng.0.random_bool(ARRIVAL_CHANCE) {
            continue;
        }
        let (tx, ty) = edge[rng.0.random_range(0..edge.len())];
        let at = Position::new(tx as f32 + 0.5, ty as f32 + 0.5);
        let n = if s.is_predator() {
            2
        } else {
            rng.0.random_range(2..=4)
        }
        .min(max - total);
        for i in 0..n {
            // The first two are a pair, so the newcomers can breed.
            let sex = match i {
                0 => Sex::Female,
                1 => Sex::Male,
                _ if rng.0.random_bool(0.5) => Sex::Female,
                _ => Sex::Male,
            };
            let mut state = genetics::new_animal_state(&mut rng.0, s, 0, None);
            // Grown animals, of mixed ages.
            let rules = crate::rules::species(s);
            let age_years = rng
                .0
                .random_range(rules.maturity_years..(rules.lifespan_years * 0.6));
            let born = tick as i64 - (age_years * 365.0 * clock.ticks_per_day as f32) as i64;
            state.life.generation = 0;
            let id = ids.alloc();
            commands
                .spawn((
                    Id(id),
                    Pos(at),
                    Animal {
                        species: s,
                        sex,
                        birth_tick: born,
                    },
                    Loco(Locomotion {
                        speed: s.speed(),
                        target: None,
                        idle_ticks: 0,
                        path: Vec::new(),
                    }),
                ))
                .insert(animal_bundle(state));
        }
        total += n;
        log.record(
            tick,
            EventKind::AnimalsArrived {
                species: s,
                count: n as u32,
                x: at.x,
                y: at.y,
            },
        );
    }
}
