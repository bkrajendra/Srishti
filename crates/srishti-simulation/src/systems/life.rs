//! Phase 9: births, coming of age and animal reproduction.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{EventKind, Locomotion, Sex, Tie};

use super::sorted;
use crate::components::*;
use crate::genetics;
use crate::rules::*;
use crate::worldgen::random_walkable_near;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn human_births(
    clock: Res<Clock>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<IdAllocator>,
    mut names: ResMut<Names>,
    mut stats: ResMut<Stats>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut q: Query<
        (
            Entity,
            &Id,
            &Pos,
            &Human,
            &mut Life,
            &mut Relations,
            &mut Vitals,
            &mut Needs,
        ),
        Without<Dead>,
    >,
) {
    let tick = clock.tick;
    for e in sorted(q.iter().map(|r| (r.0, r.1))) {
        let Ok((_, id, pos, human, mut life, mut rel, mut vitals, mut needs)) = q.get_mut(e) else {
            continue;
        };
        let mother = id.0;
        if clock.daily_for(mother) && clock.age_days(human.birth_tick) == (ADULT_AGE * 365.0) as u32
        {
            log.record(
                tick,
                EventKind::Matured {
                    entity: mother,
                    name: human.name.clone(),
                },
            );
        }
        let Some(preg) = life.0.pregnancy.filter(|p| p.due_tick <= tick) else {
            continue;
        };
        life.0.pregnancy = None;
        life.0.last_birth_tick = Some(tick);
        vitals.0.health = (vitals.0.health - 0.1).max(0.05);
        needs.0.hunger = (needs.0.hunger + 0.1).min(1.0);
        let generation = life.0.generation + 1;
        let child = ids.alloc();
        rel.0.children.push(child);
        rel.0.ties.insert(
            child,
            Tie {
                affinity: 0.8,
                trust: 0.8,
                interactions: 0,
                last_tick: tick,
                ..srishti_domain::Tie::new(tick)
            },
        );
        let at = pos.0;

        let name = genetics::unique_name(&mut rng.0, &mut names.0);
        let sex = if rng.0.random_bool(0.5) {
            Sex::Female
        } else {
            Sex::Male
        };
        let mut relations = srishti_domain::Relations {
            mother: Some(mother),
            father: Some(preg.father),
            ..Default::default()
        };
        for parent in [mother, preg.father] {
            relations.ties.insert(
                parent,
                Tie {
                    affinity: 0.6,
                    trust: 0.8,
                    interactions: 0,
                    last_tick: tick,
                    ..srishti_domain::Tie::new(tick)
                },
            );
        }
        let mut state =
            genetics::new_human_state(&mut rng.0, preg.child_genome, relations, generation);
        state.needs.hunger = 0.0;
        state.needs.thirst = 0.0;
        commands
            .spawn((
                Id(child),
                Pos(at),
                Human {
                    name: name.clone(),
                    sex,
                    birth_tick: tick as i64,
                },
                Loco(Locomotion {
                    speed: 0.6,
                    target: None,
                    idle_ticks: 0,
                    path: Vec::new(),
                }),
            ))
            .insert(human_bundle(state));
        stats.0.human_births += 1;
        log.record(
            tick,
            EventKind::Born {
                entity: child,
                name: Some(name),
                species: None,
                mother: Some(mother),
                father: Some(preg.father),
                generation,
            },
        );

        // The father learns of the child.
        if let Some(fe) = q.iter().find(|r| r.1.0 == preg.father).map(|r| r.0)
            && let Ok((.., mut frel, _, _)) = q.get_mut(fe)
        {
            frel.0.children.push(child);
            frel.0.ties.insert(
                child,
                Tie {
                    affinity: 0.7,
                    trust: 0.8,
                    interactions: 0,
                    last_tick: tick,
                    ..srishti_domain::Tie::new(tick)
                },
            );
        }
    }
}

/// Children walk faster as they grow.
pub fn grow(clock: Res<Clock>, mut q: Query<(&Id, &Human, &mut Loco), Without<Dead>>) {
    for (id, human, mut loco) in &mut q {
        if clock.daily_for(id.0) {
            let age = clock.age_years(human.birth_tick);
            loco.0.speed = (0.6 + 0.4 * (age / 12.0)).min(1.0);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animal_births(
    clock: Res<Clock>,
    config: Res<Config>,
    terrain: Res<Terrain>,
    nav: Res<Nav>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<IdAllocator>,
    mut stats: ResMut<Stats>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut q: Query<(Entity, &Id, &Pos, &Animal, &Needs, &mut Life, Option<&Tame>), Without<Dead>>,
) {
    // Room left in each pen, for births there.
    let mut pen_room: std::collections::BTreeMap<srishti_domain::EntityId, u32> = index
        .structures
        .iter()
        .filter(|s| s.pen_capacity > 0)
        .map(|s| (s.id, s.pen_capacity.saturating_sub(s.penned)))
        .collect();
    let tick = clock.tick;
    let mut total = index.animals.len();
    let max = config.0.max_animals as usize;
    let season = clock.season();
    let land = nav.0.land().max(1) as f32;
    let mut counts: std::collections::BTreeMap<(srishti_domain::Species, u32), usize> =
        Default::default();
    let mut herbivores: std::collections::BTreeMap<u32, usize> = Default::default();
    // Kept animals live off what people give them, not the wild land's share.
    for a in index
        .animals
        .iter()
        .filter(|a| index.animal_info.get(&a.id).and_then(|i| i.pen()).is_none())
    {
        let r = nav.0.at(a.pos);
        *counts.entry((a.kind, r)).or_default() += 1;
        if a.kind.is_herbivore() {
            *herbivores.entry(r).or_default() += 1;
        }
    }
    for e in sorted(q.iter().map(|r| (r.0, r.1))) {
        let Ok((_, id, pos, animal, needs, mut life, tame)) = q.get_mut(e) else {
            continue;
        };
        if animal.sex != Sex::Female
            || !clock.daily_for(id.0)
            || needs.0.hunger > 0.6
            || needs.0.thirst > 0.6
        {
            continue;
        }
        let s = animal.species;
        let rules = species(s);
        if clock.age_years(animal.birth_tick) < rules.maturity_years
            || life
                .0
                .last_birth_tick
                .is_some_and(|t| tick < t + clock.ticks(rules.birth_interval_days))
        {
            continue;
        }
        // Births slow as a species fills its share of the land it lives on; predators also
        // need prey around them. Large animals only give birth in the warm half of the year.
        if !breeds_in(s, season) {
            continue;
        }
        let pen = tame.and_then(|t| t.0.pen);
        let region = nav.0.at(pos.0);
        let room = if let Some(p) = pen {
            // In a pen, births need a free place there; kept animals breed readily.
            if pen_room.get(&p).copied().unwrap_or(0) == 0 {
                continue;
            }
            0.5
        } else {
            let area = nav.0.size(region) as f32 / land;
            let mut cap = (max as f32 * habitat_share(s) * area).max(2.0);
            if s.is_predator() {
                let prey = herbivores.get(&region).copied().unwrap_or(0) as f32;
                cap = cap.min(prey / 10.0);
            }
            let same = counts.get(&(s, region)).copied().unwrap_or(0) as f32;
            1.0 - same / cap
        };
        if total >= max || room <= 0.0 || !rng.0.random_bool(f64::from(room) / 10.0) {
            continue;
        }
        life.0.last_birth_tick = Some(tick);
        let generation = life.0.generation + 1;
        // In a pen, only as many young as it has places for.
        let litter = match pen {
            Some(p) => rules.litter.min(pen_room.get(&p).copied().unwrap_or(0)),
            None => rules.litter,
        };
        for _ in 0..litter.min((max - total) as u32) {
            let child = ids.alloc();
            let at = random_walkable_near(&terrain.0, &mut rng.0, pos.0, 1.0).unwrap_or(pos.0);
            let sex = if rng.0.random_bool(0.5) {
                Sex::Female
            } else {
                Sex::Male
            };
            let state = genetics::new_animal_state(&mut rng.0, s, generation, Some(id.0));
            let spawned = commands
                .spawn((
                    Id(child),
                    Pos(at),
                    Animal {
                        species: s,
                        sex,
                        birth_tick: tick as i64,
                    },
                    Loco(Locomotion {
                        speed: s.speed(),
                        target: None,
                        idle_ticks: 0,
                        path: Vec::new(),
                    }),
                    Mother(id.0),
                ))
                .insert(animal_bundle(state))
                .id();
            total += 1;
            if let Some(p) = pen {
                // Born in the pen: used to people from the start, and kept while there is room.
                let free = pen_room.entry(p).or_default();
                let kept = (*free > 0).then_some(p);
                *free = free.saturating_sub(1);
                commands
                    .entity(spawned)
                    .insert(Tame(srishti_domain::Tameness {
                        level: 1.0,
                        keeper: None,
                        pen: kept,
                    }));
            } else {
                *counts.entry((s, region)).or_default() += 1;
                if s.is_herbivore() {
                    *herbivores.entry(region).or_default() += 1;
                }
            }
            stats.0.animal_births += 1;
            log.record(
                tick,
                EventKind::Born {
                    entity: child,
                    name: None,
                    species: Some(s),
                    mother: Some(id.0),
                    father: None,
                    generation,
                },
            );
        }
    }
}
