//! Phase 8 (work): agents at their target carry out the activity and its effects happen.

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use bevy_ecs::query::QueryData;
use rand::RngExt;
use srishti_domain::{
    ActivityKind as K, DeathCause, EntityId, EventKind, Pregnancy, ResourceKind, Sex, Species,
};

use super::environment::harvest;
use super::{craft, finish, sorted};
use crate::components::*;
use crate::genetics;
use crate::rules::*;

#[derive(QueryData)]
#[query_data(mutable)]
pub struct Person {
    entity: Entity,
    id: &'static Id,
    pos: &'static Pos,
    human: &'static Human,
    genome: &'static Genome,
    personality: &'static mut Personality,
    needs: &'static mut Needs,
    vitals: &'static mut Vitals,
    emotions: &'static mut Emotions,
    inventory: &'static mut Inventory,
    relations: &'static mut Relations,
    life: &'static mut Life,
    act: &'static mut Activity,
    loco: &'static Loco,
    skills: &'static mut Skills,
    mind: &'static mut Mind,
}

fn bump(v: &mut f32, by: f32) {
    *v = (*v + by).clamp(0.0, 1.0);
}

fn tie(rel: &mut Relations, other: EntityId, tick: u64, affinity: f32, trust: f32) {
    let t = rel.0.ties.entry(other).or_insert(srishti_domain::Tie {
        affinity: 0.0,
        trust: 0.3,
        interactions: 0,
        last_tick: tick,
    });
    t.affinity = (t.affinity + affinity).clamp(-1.0, 1.0);
    t.trust = (t.trust + trust).clamp(0.0, 1.0);
    t.interactions += 1;
    t.last_tick = tick;
}

/// Ticks needed at the target are counted down here; returns true when the work completes.
fn work_done(act: &mut Activity) -> bool {
    if act.0.timer > 0 {
        act.0.timer -= 1;
        false
    } else {
        true
    }
}

#[allow(clippy::too_many_arguments)]
pub fn humans(
    clock: Res<Clock>,
    config: Res<Config>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut people: Query<Person, Without<Dead>>,
    animals: Query<(&Id, &Pos, &Animal), (Without<Dead>, Without<Human>)>,
    mut resources: Query<(&Id, &Pos, &mut ResourceNode)>,
    mut sites: Query<(&Id, &Pos, &mut Structure)>,
    making: (
        Res<Terrain>,
        Res<Recipes>,
        ResMut<Discoveries>,
        ResMut<IdAllocator>,
    ),
) {
    let (terrain, recipes, mut discoveries, mut ids) = making;
    let book = &recipes.0;
    let tick = clock.tick;
    // Effects on other people, applied after everyone has acted.
    let mut watched: Vec<(Entity, String)> = Vec::new();
    let mut finished_by: Vec<(Vec<EntityId>, String)> = Vec::new();
    let mut founded: Vec<srishti_domain::Position> = Vec::new();
    let mut killed: BTreeSet<EntityId> = BTreeSet::new();
    let pregnancies = people
        .iter()
        .filter(|p| p.life.0.pregnancy.is_some())
        .count();
    let mut room_for_births = index.humans.len() + pregnancies < config.0.max_humans as usize;

    for e in sorted(people.iter().map(|p| (p.entity, p.id))) {
        let Ok(mut me) = people.get_mut(e) else {
            continue;
        };
        let kind = me.act.0.kind;
        let target = me.act.0.target;
        let pos = me.pos.0;
        let arrived = me.loco.0.target.is_none();
        match kind {
            K::Idle => {
                if me.act.0.timer > 0 {
                    me.act.0.timer -= 1;
                    // Idle hands: a rest is when ideas come.
                    if me.act.0.timer == 0 {
                        let curiosity = me.personality.0.curiosity;
                        craft::wonder(
                            &mut me.mind,
                            &me.inventory.0,
                            book,
                            curiosity,
                            tick,
                            &mut rng.0,
                        );
                    }
                }
            }
            K::Wander | K::Flee => {
                if arrived {
                    finish(&mut me.act);
                }
            }
            K::Sleep | K::Follow => {}
            K::Eat => {
                if work_done(&mut me.act) {
                    let mut ate = false;
                    while me.needs.0.hunger > 0.05
                        && let Some(f) = me.inventory.0.food()
                    {
                        me.inventory.0.take(f, 1);
                        me.needs.0.hunger = (me.needs.0.hunger - food_value(f)).max(0.0);
                        me.life.0.stats.meals += 1;
                        ate = true;
                    }
                    if ate {
                        bump(&mut me.emotions.0.joy, 0.1);
                    }
                    finish(&mut me.act);
                }
            }
            K::Drink | K::Forage => {
                if !arrived {
                    continue;
                }
                let Some(rid) = target else {
                    finish(&mut me.act);
                    continue;
                };
                let near = index
                    .resource(rid)
                    .is_some_and(|r| r.pos.distance(pos) <= REACH + 0.5);
                if !near {
                    finish(&mut me.act);
                    continue;
                }
                if !work_done(&mut me.act) {
                    continue;
                }
                if kind == K::Drink {
                    me.needs.0.thirst = 0.0;
                } else if let Some(&entity) = index.by_id.get(&rid)
                    && let Ok((id, _, mut node)) = resources.get_mut(entity)
                {
                    let capacity = if clock.age_years(me.human.birth_tick) < ADULT_AGE {
                        CHILD_CAPACITY
                    } else {
                        ADULT_CAPACITY
                    };
                    let want = 2 + (me.genome.0.strength * 3.0) as u32;
                    let room = (capacity.saturating_sub(me.inventory.0.load()))
                        / srishti_domain::Inventory::weight(node.kind);
                    let got = harvest(&mut node, *id, want.min(room) as f32, tick, &mut log) as u32;
                    me.inventory.0.add(node.kind, got, capacity);
                    me.life.0.stats.gathered += got;
                }
                finish(&mut me.act);
            }
            K::Hunt => {
                let Some(prey_id) = target else {
                    finish(&mut me.act);
                    continue;
                };
                let prey = index.animal(prey_id).filter(|_| !killed.contains(&prey_id));
                let Some(prey) = prey.copied() else {
                    finish(&mut me.act);
                    continue;
                };
                let Ok((_, prey_pos, _)) = animals.get(prey.entity) else {
                    finish(&mut me.act);
                    continue;
                };
                if prey_pos.0.distance(pos) > REACH || !work_done(&mut me.act) {
                    continue;
                }
                me.act.0.timer = clock.minutes(10);
                me.life.0.stats.hunts += 1;
                let g = me.genome.0;
                let pers = me.personality.0;
                let rules = species(prey.kind);
                let chance = (0.25 + 0.4 * g.strength + 0.15 * pers.courage
                    - rules.hunt_difficulty)
                    .clamp(0.05, 0.9);
                if rng.0.random_bool(f64::from(chance)) {
                    killed.insert(prey_id);
                    commands
                        .entity(prey.entity)
                        .insert(Dead(DeathCause::Hunted));
                    let capacity = ADULT_CAPACITY;
                    me.inventory.0.add(ResourceKind::Meat, rules.meat, capacity);
                    me.life.0.stats.kills += 1;
                    bump(&mut me.emotions.0.joy, 0.3);
                    bump(&mut me.personality.0.courage, 0.01);
                    log.record(
                        tick,
                        EventKind::Hunted {
                            hunter: me.id.0,
                            prey: prey_id,
                            species: prey.kind,
                            success: true,
                        },
                    );
                    finish(&mut me.act);
                } else if prey.kind == Species::Boar && rng.0.random_bool(0.15) {
                    me.vitals.0.health -= 0.2 * (1.0 - g.strength * 0.5);
                    bump(&mut me.emotions.0.fear, 0.3);
                    log.record(
                        tick,
                        EventKind::Hunted {
                            hunter: me.id.0,
                            prey: prey_id,
                            species: prey.kind,
                            success: false,
                        },
                    );
                    if me.vitals.0.health <= 0.0 {
                        me.vitals.0.health = 0.0;
                        commands.entity(e).insert(Dead(DeathCause::Injury));
                    }
                    finish(&mut me.act);
                }
            }
            K::Feed | K::Socialise | K::Court => {
                let Some(other_id) = target else {
                    finish(&mut me.act);
                    continue;
                };
                let Some(other) = index.human(other_id).copied() else {
                    finish(&mut me.act);
                    continue;
                };
                if other.pos.distance(pos) > REACH + 0.5 || !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                let Ok([mut a, mut b]) = people.get_many_mut([e, other.entity]) else {
                    continue;
                };
                match kind {
                    K::Feed => feed(&mut a, &mut b, tick),
                    K::Socialise => socialise(&mut a, &mut b, tick, &mut rng, &mut log),
                    _ => {
                        if court(
                            &mut a,
                            &mut b,
                            tick,
                            room_for_births,
                            &clock,
                            &config,
                            &mut rng,
                            &mut log,
                        ) {
                            room_for_births =
                                index.humans.len() + pregnancies + 1 < config.0.max_humans as usize;
                        }
                    }
                }
            }
            K::Gather => {
                if !arrived {
                    continue;
                }
                let node = target
                    .and_then(|t| index.resource(t))
                    .filter(|r| r.pos.distance(pos) <= REACH + 0.5)
                    .copied();
                let Some(node) = node else {
                    finish(&mut me.act);
                    continue;
                };
                if !work_done(&mut me.act) {
                    continue;
                }
                if let Ok((id, _, mut r)) = resources.get_mut(node.entity) {
                    let capacity = capacity_of(&clock, me.human);
                    let room = super::craft_ai::material_room(&me.inventory.0, capacity)
                        / srishti_domain::Inventory::weight(r.kind);
                    // For a craft, take what the recipe needs; for a building, as much as fits.
                    let want = match me.act.0.recipe.as_deref().and_then(|x| book.get(x)) {
                        Some(rec) if rec.structure.is_none() => rec
                            .inputs
                            .get(&r.kind)
                            .copied()
                            .unwrap_or(1)
                            .saturating_sub(me.inventory.0.count(r.kind))
                            .max(1),
                        _ => {
                            let tool = u32::from(me.inventory.0.count(ResourceKind::StoneTool) > 0);
                            1 + (me.genome.0.strength * 2.0) as u32 + tool
                        }
                    };
                    let got = harvest(&mut r, *id, want.min(room) as f32, tick, &mut log) as u32;
                    me.inventory.0.add(r.kind, got, capacity);
                    me.life.0.stats.gathered += got;
                }
                let curiosity = me.personality.0.curiosity;
                craft::wonder(
                    &mut me.mind,
                    &me.inventory.0,
                    book,
                    curiosity,
                    tick,
                    &mut rng.0,
                );
                finish(&mut me.act);
            }
            K::Craft => {
                let Some(recipe) = me.act.0.recipe.as_deref().and_then(|x| book.get(x)) else {
                    finish(&mut me.act);
                    continue;
                };
                if !arrived || !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                if recipe
                    .inputs
                    .iter()
                    .any(|(k, n)| me.inventory.0.count(*k) < *n)
                {
                    continue;
                }
                for (k, n) in &recipe.inputs {
                    me.inventory.0.take(*k, *n);
                }
                let here = craft::Circumstances {
                    near_water: craft::water_near(&index, pos),
                    daylight: clock.is_daylight(),
                    tool: me.inventory.0.count(ResourceKind::StoneTool) > 0,
                };
                let skill = me.skills.0.get(recipe.skill);
                let chance = recipe.success_chance(skill, here.meet(&recipe.conditions));
                let success = rng.0.random_bool(f64::from(chance));
                if success {
                    let capacity = capacity_of(&clock, me.human);
                    for (k, n) in &recipe.output {
                        // Made things are kept even when it means carrying a little more.
                        me.inventory.0.add(*k, *n, capacity + 4);
                    }
                    bump(&mut me.emotions.0.joy, 0.15);
                    for h in index.humans_within(pos, 4.0) {
                        if h.id != me.id.0 {
                            watched.push((h.entity, recipe.id.clone()));
                        }
                    }
                } else {
                    bump(&mut me.emotions.0.anger, 0.05);
                }
                let name = me.human.name.clone();
                craft::record_attempt(
                    &mut me.mind,
                    &mut me.skills,
                    recipe,
                    success,
                    tick,
                    (me.id.0, &name),
                    &mut discoveries,
                    &mut log,
                );
            }
            K::Build => {
                let Some(recipe) = me.act.0.recipe.as_deref().and_then(|x| book.get(x)) else {
                    finish(&mut me.act);
                    continue;
                };
                let Some(spec) = recipe.structure.as_ref() else {
                    finish(&mut me.act);
                    continue;
                };
                if !arrived {
                    continue;
                }
                let Some(site_id) = target else {
                    // Found a new site here, unless another building is already close.
                    finish(&mut me.act);
                    let crowded = index.structures.iter().any(|s| s.pos.distance(pos) < 2.5)
                        || founded.iter().any(|f| f.distance(pos) < 2.5);
                    if crowded || !terrain.0.walkable(pos.x, pos.y) {
                        continue;
                    }
                    founded.push(pos);
                    let id = ids.alloc();
                    let state = srishti_domain::StructureState {
                        kind: recipe.id.clone(),
                        needed: spec.materials.clone(),
                        delivered: Default::default(),
                        progress: 0.0,
                        condition: 1.0,
                        capacity: spec.capacity,
                        complete: false,
                        founder: me.id.0,
                        builders: vec![me.id.0],
                    };
                    commands.spawn((Id(id), Pos(pos), Structure(state)));
                    log.record(
                        tick,
                        EventKind::StructureStarted {
                            entity: id,
                            structure: recipe.id.clone(),
                            founder: me.id.0,
                        },
                    );
                    continue;
                };
                let Some(site) = index.structures.iter().find(|s| s.id == site_id) else {
                    finish(&mut me.act);
                    continue;
                };
                let Ok((_, site_pos, mut st)) = sites.get_mut(site.entity) else {
                    finish(&mut me.act);
                    continue;
                };
                if st.0.complete || site_pos.0.distance(pos) > REACH + 1.0 {
                    finish(&mut me.act);
                    continue;
                }
                if !st.0.builders.contains(&me.id.0) {
                    st.0.builders.push(me.id.0);
                }
                // Deliver whatever is needed and carried.
                let mut delivered = false;
                let kinds: Vec<ResourceKind> = st.0.needed.keys().copied().collect();
                for k in kinds {
                    let n = me.inventory.0.take(k, st.0.missing(k));
                    if n > 0 {
                        *st.0.delivered.entry(k).or_default() += n;
                        delivered = true;
                    }
                }
                if delivered || !st.0.materials_complete() {
                    finish(&mut me.act);
                    continue;
                }
                let skill = me.skills.0.get(recipe.skill);
                st.0.progress +=
                    clock.minutes_per_tick() / (spec.work_hours * 60.0) * (0.5 + skill);
                if st.0.progress >= 1.0 {
                    st.0.progress = 1.0;
                    st.0.complete = true;
                    finish(&mut me.act);
                    log.record(
                        tick,
                        EventKind::StructureCompleted {
                            entity: site_id,
                            structure: recipe.id.clone(),
                            builders: st.0.builders.clone(),
                        },
                    );
                    finished_by.push((st.0.builders.clone(), recipe.id.clone()));
                    for h in index.humans_within(pos, 4.0) {
                        if !st.0.builders.contains(&h.id) {
                            watched.push((h.entity, recipe.id.clone()));
                        }
                    }
                } else if work_done(&mut me.act) {
                    // End of a work session: a clumsy one can undo part of the work.
                    finish(&mut me.act);
                    let ok = rng
                        .0
                        .random_bool(f64::from(recipe.success_chance(skill, true)));
                    if !ok {
                        st.0.progress = (st.0.progress - 0.05).max(0.0);
                    }
                    let name = me.human.name.clone();
                    craft::record_attempt(
                        &mut me.mind,
                        &mut me.skills,
                        recipe,
                        ok,
                        tick,
                        (me.id.0, &name),
                        &mut discoveries,
                        &mut log,
                    );
                }
            }
            K::Graze => finish(&mut me.act),
        }
    }

    // Builders of a finished building have proven they can build one.
    for (builders, rid) in finished_by {
        let Some(recipe) = book.get(&rid) else {
            continue;
        };
        for b in builders {
            let Some(&e) = index.by_id.get(&b) else {
                continue;
            };
            if let Ok(mut p) = people.get_mut(e) {
                let name = p.human.name.clone();
                craft::record_attempt(
                    &mut p.mind,
                    &mut p.skills,
                    recipe,
                    true,
                    tick,
                    (b, &name),
                    &mut discoveries,
                    &mut log,
                );
            }
        }
    }
    // Watching someone succeed plants the idea, with part of the method.
    watched.sort_by(|a, b| a.1.cmp(&b.1));
    for (e, rid) in watched {
        if let (Some(recipe), Ok(mut p)) = (book.get(&rid), people.get_mut(e)) {
            craft::observe(&mut p.mind, recipe, tick, &mut rng.0);
        }
    }
}

fn capacity_of(clock: &Clock, human: &Human) -> u32 {
    if clock.age_years(human.birth_tick) < ADULT_AGE {
        CHILD_CAPACITY
    } else {
        ADULT_CAPACITY
    }
}

fn feed(giver: &mut PersonItem, child: &mut PersonItem, tick: u64) {
    let Some(f) = giver.inventory.0.food() else {
        return;
    };
    giver.inventory.0.take(f, 1);
    child.needs.0.hunger = (child.needs.0.hunger - food_value(f)).max(0.0);
    child.life.0.stats.meals += 1;
    bump(&mut giver.emotions.0.joy, 0.1);
    bump(&mut child.emotions.0.affection, 0.1);
    tie(&mut child.relations, giver.id.0, tick, 0.05, 0.05);
    tie(&mut giver.relations, child.id.0, tick, 0.03, 0.0);
}

fn socialise<'w, 's>(
    a: &mut PersonItem<'w, 's>,
    b: &mut PersonItem<'w, 's>,
    tick: u64,
    rng: &mut SimRng,
    log: &mut EventLog,
) {
    let (pa, pb) = (a.personality.0, b.personality.0);
    let tension =
        (pa.aggression + pb.aggression) / 2.0 * (1.0 + a.emotions.0.anger + b.emotions.0.anger);
    let conflict = rng
        .0
        .random_bool(f64::from((0.02 + 0.1 * tension).min(0.6)));
    let (ida, idb) = (a.id.0, b.id.0);
    if !conflict {
        // Time together is when skills are passed on, in both directions.
        let pairs = [(ida, idb), (idb, ida)];
        for (teacher, learner) in pairs {
            let (t, l) = if teacher == ida {
                (&*a, &mut *b)
            } else {
                (&*b, &mut *a)
            };
            let lc = l.personality.0.curiosity;
            if let Some((recipe, faithful)) = craft::teach(
                &t.mind,
                t.personality.0.empathy,
                &mut l.mind,
                lc,
                tick,
                &mut rng.0,
            ) {
                log.record(
                    tick,
                    EventKind::Taught {
                        teacher,
                        learner,
                        recipe,
                        faithful,
                    },
                );
            }
        }
    }
    for (me, other, p) in [(a, idb, pa), (b, ida, pb)] {
        if conflict {
            tie(&mut me.relations, other, tick, -0.1, -0.05);
            bump(&mut me.emotions.0.anger, 0.3);
            me.needs.0.social = (me.needs.0.social - 0.2).max(0.0);
            bump(&mut me.personality.0.aggression, 0.005);
        } else {
            tie(
                &mut me.relations,
                other,
                tick,
                0.05 * (0.5 + p.sociability),
                0.03,
            );
            bump(&mut me.emotions.0.joy, 0.15);
            bump(&mut me.emotions.0.trust, 0.05);
            me.needs.0.social = (me.needs.0.social - 0.6).max(0.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn court<'w, 's>(
    a: &mut PersonItem<'w, 's>,
    b: &mut PersonItem<'w, 's>,
    tick: u64,
    room: bool,
    clock: &Clock,
    config: &Config,
    rng: &mut SimRng,
    log: &mut EventLog,
) -> bool {
    if a.human.sex == b.human.sex {
        return false;
    }
    let free = |p: &PersonItem, other: EntityId| p.relations.0.partner.is_none_or(|x| x == other);
    if !free(a, b.id.0) || !free(b, a.id.0) {
        return false;
    }
    if a.relations.0.partner.is_none() {
        a.relations.0.partner = Some(b.id.0);
        b.relations.0.partner = Some(a.id.0);
        let (x, y) = if a.id.0 < b.id.0 {
            (a.id.0, b.id.0)
        } else {
            (b.id.0, a.id.0)
        };
        log.record(tick, EventKind::PairBonded { a: x, b: y });
    }
    let (ida, idb) = (a.id.0, b.id.0);
    for (me, other) in [(&mut *a, idb), (&mut *b, ida)] {
        tie(&mut me.relations, other, tick, 0.05, 0.05);
        bump(&mut me.emotions.0.joy, 0.3);
        bump(&mut me.emotions.0.affection, 0.3);
        me.needs.0.social = 0.0;
    }
    let (mother, father) = if a.human.sex == Sex::Female {
        (a, b)
    } else {
        (b, a)
    };
    let spaced = mother
        .life
        .0
        .last_birth_tick
        .is_none_or(|t| tick >= t + clock.ticks(BIRTH_SPACING_DAYS));
    let m_age = clock.age_years(mother.human.birth_tick);
    if !room
        || mother.life.0.pregnancy.is_some()
        || !spaced
        || !(FERTILE_FEMALE.0..FERTILE_FEMALE.1).contains(&m_age)
    {
        return false;
    }
    let chance = 0.2 * (0.5 + mother.genome.0.fertility) * (0.5 + father.genome.0.fertility);
    if !rng.0.random_bool(f64::from(chance.min(0.9))) {
        return false;
    }
    let child_genome = genetics::child_genome(&mut rng.0, &mother.genome.0, &father.genome.0);
    mother.life.0.pregnancy = Some(Pregnancy {
        father: father.id.0,
        due_tick: tick + clock.ticks(config.0.gestation_days as f32),
        child_genome,
    });
    true
}

#[derive(QueryData)]
#[query_data(mutable)]
pub struct Beast {
    entity: Entity,
    id: &'static Id,
    pos: &'static Pos,
    animal: &'static Animal,
    needs: &'static mut Needs,
    vitals: &'static mut Vitals,
    act: &'static mut Activity,
    loco: &'static Loco,
}

/// Animal work: grazing, drinking and predation.
#[allow(clippy::too_many_arguments)]
pub fn animals(
    clock: Res<Clock>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut beasts: Query<Beast, (Without<Dead>, Without<Human>)>,
    mut people: Query<(&mut Vitals, &mut Emotions), (With<Human>, Without<Animal>, Without<Dead>)>,
    mut resources: Query<(&Id, &mut ResourceNode)>,
) {
    let tick = clock.tick;
    let mut killed: BTreeSet<EntityId> = BTreeSet::new();
    for e in sorted(beasts.iter().map(|b| (b.entity, b.id))) {
        let Ok(mut me) = beasts.get_mut(e) else {
            continue;
        };
        if killed.contains(&me.id.0) {
            continue;
        }
        let pos = me.pos.0;
        let arrived = me.loco.0.target.is_none();
        match me.act.0.kind {
            K::Idle => {
                if me.act.0.timer > 0 {
                    me.act.0.timer -= 1;
                }
            }
            K::Wander | K::Flee => {
                if arrived {
                    finish(&mut me.act);
                }
            }
            K::Drink | K::Graze => {
                if !arrived {
                    continue;
                }
                let node = me
                    .act
                    .0
                    .target
                    .and_then(|t| index.resource(t))
                    .filter(|r| r.pos.distance(pos) <= REACH + 0.5)
                    .copied();
                let Some(node) = node else {
                    finish(&mut me.act);
                    continue;
                };
                if !work_done(&mut me.act) {
                    continue;
                }
                if me.act.0.kind == K::Drink {
                    me.needs.0.thirst = 0.0;
                    finish(&mut me.act);
                    continue;
                }
                let Ok((id, mut r)) = resources.get_mut(node.entity) else {
                    finish(&mut me.act);
                    continue;
                };
                if harvest(&mut r, *id, 1.0, tick, &mut log) >= 1.0 {
                    me.needs.0.hunger = (me.needs.0.hunger - 0.25).max(0.0);
                }
                if me.needs.0.hunger > 0.05 && r.quantity >= 1.0 {
                    me.act.0.timer = clock.minutes(10);
                } else {
                    finish(&mut me.act);
                }
            }
            K::Hunt => {
                let Some(prey_id) = me.act.0.target else {
                    finish(&mut me.act);
                    continue;
                };
                let Some(prey_pos) = index
                    .mobile_pos(prey_id)
                    .filter(|_| !killed.contains(&prey_id))
                else {
                    finish(&mut me.act);
                    continue;
                };
                if prey_pos.distance(pos) > REACH || !work_done(&mut me.act) {
                    continue;
                }
                // One pounce per chase: on a miss the prey escapes and the wolf rests.
                let mut fed = 0.0;
                if let Some(h) = index.human(prey_id).copied() {
                    // People fight back: a wolf that attacks risks injury and retreats.
                    let Ok((mut vitals, mut emotions)) = people.get_mut(h.entity) else {
                        continue;
                    };
                    bump(&mut emotions.0.fear, 0.5);
                    if rng.0.random_bool(0.4) {
                        me.vitals.0.health -= 0.35;
                        if me.vitals.0.health <= 0.0 {
                            me.vitals.0.health = 0.0;
                            killed.insert(me.id.0);
                            commands.entity(e).insert(Dead(DeathCause::Injury));
                        }
                    }
                    if rng.0.random_bool(0.3) {
                        vitals.0.health -= 0.25;
                        if vitals.0.health <= 0.0 {
                            vitals.0.health = 0.0;
                            killed.insert(prey_id);
                            commands
                                .entity(h.entity)
                                .insert(Dead(DeathCause::Predation));
                            fed = 1.0;
                        }
                    }
                } else if let Some(a) = index.animal(prey_id).copied() {
                    let (chance, food) = match a.kind {
                        Species::Rabbit => (0.5, 0.4),
                        Species::Boar => (0.25, 1.0),
                        _ => (0.35, 1.0),
                    };
                    if rng.0.random_bool(chance) {
                        killed.insert(prey_id);
                        commands
                            .entity(a.entity)
                            .insert(Dead(DeathCause::Predation));
                        fed = food;
                    }
                }
                me.needs.0.hunger = (me.needs.0.hunger - fed).max(0.0);
                me.act.0 = srishti_domain::Activity {
                    kind: K::Idle,
                    target: None,
                    since_tick: tick,
                    timer: clock.minutes(if fed > 0.0 { 240 } else { 120 }),
                    reason: if fed > 0.0 {
                        "fed".into()
                    } else {
                        "the prey escaped".into()
                    },
                    recipe: None,
                };
            }
            _ => {}
        }
    }
}
