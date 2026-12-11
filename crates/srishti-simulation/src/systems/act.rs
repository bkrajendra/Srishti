//! Phase 8 (work): agents at their target carry out the activity and its effects happen.

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use bevy_ecs::query::QueryData;
use rand::RngExt;
use srishti_domain::{
    ActivityKind as K, DeathCause, EntityId, EventKind, GoalKind, KnowledgeState, Pregnancy,
    ResourceKind, Role, Sex, Species,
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
    social: &'static mut Social,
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
        ..srishti_domain::Tie::new(tick)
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
        ResMut<Trade>,
        ResMut<Settlements>,
        ResMut<WolfAttacks>,
    ),
) {
    let (terrain, recipes, mut discoveries, mut ids, mut economy, mut settlements, mut attacks) =
        making;
    let book = &recipes.0;
    let tick = clock.tick;
    // Effects on other people, applied after everyone has acted.
    let mut watched: Vec<(Entity, String)> = Vec::new();
    let mut finished_by: Vec<(Vec<EntityId>, String)> = Vec::new();
    let mut founded: Vec<srishti_domain::Position> = Vec::new();
    let mut cleared: Vec<EntityId> = Vec::new();
    // (witness, thief): applied after everyone has acted.
    let mut grudges: Vec<(EntityId, EntityId)> = Vec::new();
    // (one, other, why): fights, settled after everyone has acted (M5f).
    let mut fights: Vec<(EntityId, EntityId, srishti_domain::FightCause)> = Vec::new();
    // Lessons given, and who keeps a school (M5g).
    let mut taught: Vec<(EntityId, EntityId)> = Vec::new();
    let schools: BTreeSet<EntityId> = settlements
        .0
        .iter()
        .filter(|s| s.active())
        .flat_map(|s| s.schools.iter().map(|x| x.teacher))
        .collect();
    // Settled people who saw a wolf go for someone last tick may think of a palisade.
    let alarms = std::mem::take(&mut attacks.0);
    // (subject, recognised by, role): someone saw or benefited from the subject's work.
    let mut recognitions: Vec<(EntityId, EntityId, Role)> = Vec::new();
    let mut meat_for: Vec<(EntityId, u32)> = Vec::new();
    // Who is hunting what, for shared hunts.
    let hunters: Vec<(EntityId, EntityId, srishti_domain::Position)> = people
        .iter()
        .filter(|p| p.act.0.kind == K::Hunt)
        .filter_map(|p| p.act.0.target.map(|t| (p.id.0, t, p.pos.0)))
        .collect();
    let mut killed: BTreeSet<EntityId> = BTreeSet::new();
    // Gatherings being held (host, belief and its cause) and who is at each (M5d).
    let called: Vec<(EntityId, Option<(String, srishti_domain::Cause)>)> = people
        .iter()
        .filter_map(|p| {
            let g = p
                .social
                .0
                .hosting
                .as_ref()
                .filter(|g| tick < g.until_tick)?;
            let belief = g
                .belief
                .as_ref()
                .and_then(|n| p.social.0.beliefs.get(n).map(|b| (n.clone(), b.cause)));
            Some((p.id.0, belief))
        })
        .collect();
    let at_rites: Vec<(EntityId, EntityId, srishti_domain::Position)> = people
        .iter()
        .filter(|p| p.act.0.kind == K::Ritual && p.loco.0.target.is_none())
        .filter_map(|p| p.act.0.target.map(|h| (h, p.id.0, p.pos.0)))
        .collect();
    let mut joined: Vec<(EntityId, EntityId)> = Vec::new();
    let mut bonds: Vec<(EntityId, EntityId)> = Vec::new();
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
            K::Defend => {
                // Running at a wolf: done once there, or when it is gone (M5f). The wolf
                // gives up its attack in `animals`.
                let near = target
                    .and_then(|t| index.mobile_pos(t))
                    .map(|w| w.distance(pos) <= DEFEND_REACH);
                if near != Some(false) {
                    finish(&mut me.act);
                    if near == Some(true) {
                        me.life.0.stats.defended += 1;
                        bump(&mut me.personality.0.courage, 0.01);
                    }
                }
            }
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
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    let tool = me.inventory.0.count(ResourceKind::StoneTool) > 0;
                    // Nobody carries more berries than they can eat before they spoil.
                    let want = (2 + (me.genome.0.strength * 3.0) as u32 + u32::from(tool)).min(
                        FOOD_STOCK
                            .saturating_sub(me.inventory.0.count(node.kind))
                            .max(1),
                    );
                    if tool && rng.0.random_bool(TOOL_BREAK_CHANCE) {
                        me.inventory.0.take(ResourceKind::StoneTool, 1);
                    }
                    let room = (capacity.saturating_sub(me.inventory.0.load()))
                        / srishti_domain::Inventory::weight(node.kind);
                    // A settled person picking a bush that is growing back may connect it
                    // with the seeds that fell there.
                    let regrowing = node.kind == ResourceKind::Berries
                        && (node.depleted || node.quantity < node.capacity * 0.5);
                    let got = harvest(&mut node, *id, want.min(room) as f32, tick, &mut log) as u32;
                    me.inventory.0.add(node.kind, got, capacity);
                    me.life.0.stats.gathered += got;
                    me.social.0.evidence.add(Role::Gatherer, 1.0);
                    if regrowing && me.social.0.home.is_some() {
                        let curiosity = me.personality.0.curiosity;
                        craft::notice(
                            &mut me.mind,
                            book,
                            "regrowth",
                            PLANTING_IDEA_CHANCE * f64::from(0.5 + curiosity),
                            tick,
                            &mut rng.0,
                        );
                    }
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
                me.social.0.evidence.add(Role::Hunter, 0.3);
                let g = me.genome.0;
                let pers = me.personality.0;
                let rules = species(prey.kind);
                // Companions closing in on the same animal make the hunt easier.
                let partners: Vec<EntityId> = hunters
                    .iter()
                    .filter(|(h, t, p)| {
                        *h != me.id.0 && *t == prey_id && p.distance(prey_pos.0) <= 4.0
                    })
                    .map(|(h, ..)| *h)
                    .collect();
                let info = index.animal_info.get(&prey_id).copied();
                let penned = info.and_then(|a| a.pen());
                // A tame animal does not run or fight.
                let chance = if info.is_some_and(|a| a.tameness() >= 0.6) {
                    0.95
                } else {
                    (0.25 + 0.4 * g.strength + 0.15 * pers.courage - rules.hunt_difficulty
                        + 0.15 * partners.len().min(3) as f32)
                        .clamp(0.05, 0.9)
                };
                if rng.0.random_bool(f64::from(chance)) {
                    killed.insert(prey_id);
                    // Young of the same kind left behind may give the hunter the idea of
                    // raising them.
                    let orphans = index.animals.iter().any(|a| {
                        a.id != prey_id
                            && a.kind == prey.kind
                            && a.pos.distance(prey_pos.0) <= 10.0
                            && index.animal_info.get(&a.id).is_some_and(|i| {
                                clock.age_years(i.birth_tick) < rules.maturity_years
                            })
                    });
                    if orphans && prey.kind.is_herbivore() {
                        let curiosity = me.personality.0.curiosity;
                        craft::notice(
                            &mut me.mind,
                            book,
                            "taming",
                            ORPHAN_IDEA_CHANCE * f64::from(0.5 + curiosity),
                            tick,
                            &mut rng.0,
                        );
                    }
                    if penned.is_some() {
                        log.record(
                            tick,
                            EventKind::Slaughtered {
                                entity: me.id.0,
                                animal: prey_id,
                                species: prey.kind,
                            },
                        );
                        me.social.0.evidence.add(Role::Farmer, 1.0);
                    }
                    commands
                        .entity(prey.entity)
                        .insert(Dead(DeathCause::Hunted));
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    // The meat is shared with those who hunted alongside.
                    let share = rules.meat / (partners.len() as u32 + 1);
                    for p in &partners {
                        meat_for.push((*p, share.max(1)));
                        recognitions.push((me.id.0, *p, Role::Hunter));
                        recognitions.push((*p, me.id.0, Role::Hunter));
                    }
                    let mine = rules
                        .meat
                        .saturating_sub(share.max(1) * partners.len() as u32)
                        .max(1);
                    me.social.0.evidence.add(Role::Hunter, 2.0);
                    me.inventory.0.add(ResourceKind::Meat, mine, capacity);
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
            K::Feed | K::Socialise | K::Court | K::Care => {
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
                    K::Feed => feed(&mut a, &mut b, tick, &mut log),
                    K::Care => care(&mut a, &mut b, tick, &mut log),
                    K::Socialise => {
                        if socialise(
                            &mut a,
                            &mut b,
                            tick,
                            &mut rng,
                            &mut log,
                            config.0.speech,
                            &mut fights,
                            (&schools, &mut taught),
                        ) {
                            let traded =
                                trade(&mut a, &mut b, tick, &clock, book, &mut economy.0, &mut log);
                            if traded
                                && let (Some(ha), Some(hb)) = (a.social.0.home, b.social.0.home)
                            {
                                super::faction::count_trade(&mut settlements.0, ha, hb);
                            }
                        }
                    }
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
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    super::craft_ai::drop_for(
                        &mut me.inventory.0,
                        capacity,
                        book,
                        me.act.0.recipe.as_deref(),
                        r.kind,
                    );
                    let room = super::craft_ai::material_room(&me.inventory.0, capacity)
                        / srishti_domain::Inventory::weight(r.kind);
                    // For a craft, take what the recipe needs; for a building, as much as fits.
                    let want = match me.act.0.recipe.as_deref().and_then(|x| book.get(x)) {
                        Some(rec) if rec.structure.is_none() => {
                            super::craft_ai::need_for(book, rec, r.kind, 0)
                                .unwrap_or(1)
                                .saturating_sub(me.inventory.0.count(r.kind))
                                .max(1)
                        }
                        _ => {
                            let tool = u32::from(me.inventory.0.count(ResourceKind::StoneTool) > 0);
                            let axe = craft::axe(&me.inventory.0).is_some();
                            let stick = me.inventory.0.count(ResourceKind::DiggingStick) > 0;
                            let extra = match r.kind {
                                ResourceKind::Wood if axe => AXE_WOOD_BONUS,
                                ResourceKind::Clay if stick => STICK_CLAY_BONUS,
                                _ => 0,
                            };
                            // A cart takes a second load home in the same trip (M5h).
                            let cart = me.inventory.0.count(ResourceKind::Cart) > 0;
                            if cart {
                                craft::wear(
                                    &mut me.inventory.0,
                                    ResourceKind::Cart,
                                    CART_BREAK_CHANCE,
                                    &mut rng.0,
                                );
                            }
                            let base = 1 + (me.genome.0.strength * 2.0) as u32 + tool + extra;
                            if cart { base * 2 } else { base }
                        }
                    };
                    match r.kind {
                        ResourceKind::Wood => {
                            craft::wear_axe(&mut me.inventory.0, &mut rng.0);
                        }
                        ResourceKind::Clay => {
                            craft::wear(
                                &mut me.inventory.0,
                                ResourceKind::DiggingStick,
                                STICK_BREAK_CHANCE,
                                &mut rng.0,
                            );
                        }
                        _ => {}
                    }
                    let got = harvest(&mut r, *id, want.min(room) as f32, tick, &mut log) as u32;
                    me.inventory.0.add(r.kind, got, capacity);
                    me.life.0.stats.gathered += got;
                    me.social.0.evidence.add(Role::Gatherer, 0.5);
                    // Tools wear out with use, so someone has to keep making them.
                    if me.inventory.0.count(ResourceKind::StoneTool) > 0
                        && rng.0.random_bool(TOOL_BREAK_CHANCE)
                    {
                        me.inventory.0.take(ResourceKind::StoneTool, 1);
                    }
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
                    tool: craft::has_tool(&me.inventory.0),
                    at_kiln: craft::kiln_near(&index, pos, WORKSHOP_RANGE),
                };
                // Working in a production area of the craft's own skill helps, and others
                // there see how it is done.
                let workshop =
                    craft::workshop_at(&index, book, recipe.skill, pos, WORKSHOP_RANGE).is_some();
                let skill = me.skills.0.get(recipe.skill);
                let mut chance = recipe.success_chance(skill, here.meet(&recipe.conditions));
                if workshop && chance > 0.0 {
                    chance = (chance + WORKSHOP_SUCCESS_BONUS).min(0.95);
                }
                let watch = if workshop { WORKSHOP_WATCH } else { 4.0 };
                let experiment = me
                    .mind
                    .0
                    .get(&recipe.id)
                    .is_none_or(|k| k.state < KnowledgeState::Discovered);
                me.social.0.evidence.add(Role::Craftsperson, 1.0);
                if experiment {
                    me.social.0.evidence.add(Role::Researcher, 1.0);
                }
                let success = rng.0.random_bool(f64::from(chance));
                if success {
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    for (k, n) in &recipe.output {
                        // Made things are kept even when it means carrying a little more.
                        me.inventory.0.add(*k, *n, capacity + 4);
                    }
                    bump(&mut me.emotions.0.joy, 0.15);
                    for h in index.humans_within(pos, watch) {
                        if h.id != me.id.0 {
                            watched.push((h.entity, recipe.id.clone()));
                            recognitions.push((me.id.0, h.id, Role::Craftsperson));
                            if experiment {
                                recognitions.push((me.id.0, h.id, Role::Researcher));
                            }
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
            K::Experiment => {
                let Some(pair) = me.act.0.recipe.as_deref().and_then(craft::parse_pair) else {
                    finish(&mut me.act);
                    continue;
                };
                if !arrived || !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                if pair.iter().any(|k| me.inventory.0.count(*k) == 0) {
                    continue;
                }
                // Raw materials are used up in the trying; made things are only handled.
                for k in pair.into_iter().filter(|k| craft::is_raw(*k)) {
                    me.inventory.0.take(k, 1);
                }
                me.social.0.notes.insert(craft::pair_key(pair[0], pair[1]));
                me.life.0.stats.experiments += 1;
                me.social.0.evidence.add(Role::Researcher, 0.5);
                if let Some(r) = craft::insight(book, &me.mind, pair) {
                    let mut k = srishti_domain::Knowledge::new(KnowledgeState::Hypothesised, tick);
                    // Tried in the heat of a kiln, they saw that the heat mattered.
                    if r.conditions.contains(&srishti_domain::Condition::AtKiln)
                        && craft::kiln_near(&index, pos, WORKSHOP_RANGE)
                    {
                        k.conditions.push(srishti_domain::Condition::AtKiln);
                    }
                    me.mind.0.insert(r.id.clone(), k);
                    me.life.0.stats.insights += 1;
                    me.social.0.evidence.add(Role::Researcher, 1.0);
                    bump(&mut me.emotions.0.joy, 0.1);
                    log.record(
                        tick,
                        EventKind::Insight {
                            entity: me.id.0,
                            name: me.human.name.clone(),
                            recipe: r.id.clone(),
                            tried: pair.to_vec(),
                        },
                    );
                }
            }
            K::Record | K::Study => {
                let Some(recipe) = me.act.0.recipe.clone() else {
                    finish(&mut me.act);
                    continue;
                };
                if !arrived || !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                let Some(place) = target
                    .and_then(|t| index.structures.iter().find(|s| s.id == t))
                    .filter(|s| s.complete && s.pos.distance(pos) <= REACH + 1.0)
                else {
                    continue;
                };
                let place_id = place.id;
                let Ok((_, _, mut st)) = sites.get_mut(place.entity) else {
                    continue;
                };
                let known = me.mind.0.get(&recipe);
                if kind == K::Record {
                    let able = known.is_some_and(|k| k.state >= KnowledgeState::Reproduced)
                        && me.inventory.0.count(ResourceKind::TallyStick) > 0;
                    if !able || !st.0.records.insert(recipe.clone()) {
                        continue;
                    }
                    me.life.0.stats.recorded += 1;
                    me.social.0.evidence.add(Role::Teacher, 1.0);
                    log.record(
                        tick,
                        EventKind::Recorded {
                            entity: me.id.0,
                            name: me.human.name.clone(),
                            recipe,
                            records: place_id,
                        },
                    );
                } else {
                    let Some(r) = book.get(&recipe) else { continue };
                    if !st.0.records.contains(&recipe)
                        || known.is_some_and(|k| k.state >= KnowledgeState::Taught)
                    {
                        continue;
                    }
                    // Marks keep the whole method: nothing is dropped as in telling.
                    let mut k = srishti_domain::Knowledge::new(KnowledgeState::Taught, tick);
                    k.conditions = r.conditions.clone();
                    me.mind.0.insert(recipe.clone(), k);
                    me.life.0.stats.studied += 1;
                    let recovered = !discoveries.0.contains(&recipe);
                    log.record(
                        tick,
                        EventKind::Studied {
                            entity: me.id.0,
                            name: me.human.name.clone(),
                            recipe,
                            records: place_id,
                            recovered,
                        },
                    );
                }
            }
            K::Store | K::Fetch => {
                if !arrived {
                    continue;
                }
                finish(&mut me.act);
                let Some(store) = target
                    .and_then(|t| index.structures.iter().find(|s| s.id == t))
                    .filter(|s| (s.stores() || s.pantry()) && s.pos.distance(pos) <= REACH + 1.0)
                else {
                    continue;
                };
                // A home's store belongs to those who sleep there.
                let foreign = store.pantry()
                    && !store.household.contains(&me.id.0)
                    && me.social.0.home != Some(store.id);
                if kind == K::Store && foreign {
                    continue;
                }
                let (home_id, household) = (store.id, store.household.clone());
                let Ok((_, _, mut st)) = sites.get_mut(store.entity) else {
                    continue;
                };
                let st = &mut st.0;
                if kind == K::Store {
                    // A fired pot goes to a shared store: more room, slower spoiling.
                    let pots = st.stock.get(&ResourceKind::Pot).copied().unwrap_or(0);
                    if st.capacity == 0
                        && pots < MAX_POTS
                        && me.inventory.0.take(ResourceKind::Pot, 1) == 1
                    {
                        *st.stock.entry(ResourceKind::Pot).or_default() += 1;
                        st.store_capacity += POT_STORE;
                        me.social.0.evidence.add(Role::Craftsperson, 0.5);
                    }
                    // Keep a little on hand; the rest goes to everyone.
                    let mut keep = STORE_KEEP;
                    for k in [ResourceKind::Meat, ResourceKind::Berries] {
                        let have = me.inventory.0.count(k);
                        let own = have.min(keep);
                        keep -= own;
                        let room = st.store_capacity.saturating_sub(st.stored_food());
                        let n = me.inventory.0.take(k, (have - own).min(room));
                        if n > 0 {
                            *st.stock.entry(k).or_default() += n;
                            *st.given.entry(me.id.0).or_default() += n;
                            me.social.0.evidence.add(Role::Gatherer, 0.5);
                        }
                    }
                    // A full store is hard to keep in one's head: someone may think of
                    // notching a stick to keep count (M5h).
                    if st.stored_food() >= COUNTING_STOCK {
                        craft::notice(
                            &mut me.mind,
                            book,
                            "counting",
                            COUNTING_IDEA,
                            tick,
                            &mut rng.0,
                        );
                    }
                } else {
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    // Raiders carry off all they can (M5f).
                    let raiding = me
                        .social
                        .0
                        .raid
                        .clone()
                        .filter(|r| r.store == home_id && tick < r.until_tick);
                    if raiding.is_some() {
                        me.social.0.raid = None;
                    }
                    let mut want = if raiding.is_some() {
                        capacity
                    } else {
                        FETCH_UNITS
                    };
                    let asked = want;
                    for k in [ResourceKind::Meat, ResourceKind::Berries] {
                        let room = capacity.saturating_sub(me.inventory.0.load())
                            / srishti_domain::Inventory::weight(k);
                        let n = st.stock.get(&k).copied().unwrap_or(0).min(want).min(room);
                        if n > 0 {
                            *st.stock.entry(k).or_default() -= n;
                            me.inventory.0.add(k, n, capacity);
                            want -= n;
                        }
                    }
                    st.stock.retain(|_, n| *n > 0);
                    let took = asked - want;
                    if took > 0 {
                        *st.taken.entry(me.id.0).or_default() += took;
                    }
                    if foreign && took > 0 {
                        // Taken from another household. Those of it close enough see who.
                        let noticed_by: Vec<EntityId> = household
                            .iter()
                            .copied()
                            .filter(|h| {
                                index
                                    .human(*h)
                                    .is_some_and(|x| x.pos.distance(pos) <= THEFT_NOTICE)
                            })
                            .collect();
                        for w in &noticed_by {
                            grudges.push((*w, me.id.0));
                        }
                        // A seen theft is a case for the robbed home's settlement (M5g).
                        if !noticed_by.is_empty()
                            && let Some(s) = settlements
                                .0
                                .iter_mut()
                                .find(|s| s.active() && s.structures.contains(&home_id))
                        {
                            s.cases.push(srishti_domain::Case {
                                accused: me.id.0,
                                norm: srishti_domain::Norm::LeaveOthersStores,
                                tick,
                                home: Some(home_id),
                                amount: took,
                            });
                        }
                        log.record(
                            tick,
                            EventKind::Stole {
                                thief: me.id.0,
                                home: home_id,
                                amount: took,
                                noticed_by,
                            },
                        );
                    }
                    // Raiders are met by the raided place's people near the store (M5f).
                    if let Some(raid) = raiding.filter(|_| took > 0) {
                        let guards = settlements
                            .0
                            .iter()
                            .find(|s| s.id == raid.settlement)
                            .map(|s| s.residents.clone())
                            .unwrap_or_default();
                        for g in guards {
                            if index
                                .human(g)
                                .is_some_and(|h| h.pos.distance(raid.pos) <= RAID_GUARD)
                            {
                                fights.push((g, me.id.0, srishti_domain::FightCause::Raid));
                            }
                        }
                        let mine = settlements
                            .0
                            .iter_mut()
                            .find(|s| s.active() && s.residents.contains(&me.id.0));
                        if let Some(s) = mine
                            && let Some(r) =
                                s.relations.iter_mut().find(|r| r.other == raid.settlement)
                        {
                            r.loot += took;
                        }
                    }
                }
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
                        stock: Default::default(),
                        store_capacity: spec.store + spec.pantry,
                        crop: None,
                        pen_capacity: spec.pen,
                        given: Default::default(),
                        taken: Default::default(),
                        records: Default::default(),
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
                if site_pos.0.distance(pos) > REACH + 1.0 {
                    finish(&mut me.act);
                    continue;
                }
                if st.0.complete {
                    // Repair: one unit of the building's main material patches the weather
                    // damage. A ruin is past repair.
                    finish(&mut me.act);
                    let material = (!spec.field).then(|| spec.repair_material()).flatten();
                    if let Some(m) = material
                        && st.0.condition > 0.0
                        && st.0.condition < REPAIR_BELOW
                        && me.inventory.0.take(m, 1) == 1
                    {
                        st.0.condition = (st.0.condition + 0.3).min(1.0);
                        me.social.0.evidence.add(Role::Builder, 1.0);
                        for h in index.humans_within(pos, 6.0) {
                            if h.id != me.id.0 {
                                recognitions.push((me.id.0, h.id, Role::Builder));
                            }
                        }
                    }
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
                if delivered {
                    me.social.0.evidence.add(Role::Builder, 1.0);
                }
                if delivered || !st.0.materials_complete() {
                    finish(&mut me.act);
                    continue;
                }
                let skill = me.skills.0.get(recipe.skill);
                let axe = if craft::axe(&me.inventory.0).is_some() {
                    AXE_BUILD_SPEED
                } else {
                    1.0
                };
                st.0.progress +=
                    clock.minutes_per_tick() / (spec.work_hours * 60.0) * (0.5 + skill) * axe;
                if st.0.progress >= 1.0 {
                    st.0.progress = 1.0;
                    st.0.complete = true;
                    if spec.field {
                        // The seed berries go into the ground.
                        st.0.crop = Some(srishti_domain::Crop::sown(tick));
                    }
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
                    craft::wear_axe(&mut me.inventory.0, &mut rng.0);
                    me.social.0.evidence.add(Role::Builder, 1.0);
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
            K::Salvage => {
                if !arrived {
                    continue;
                }
                let ruin = target
                    .and_then(|t| index.structures.iter().find(|s| s.id == t))
                    .filter(|s| s.ruin() && s.pos.distance(pos) <= REACH + 1.0);
                let Some(ruin) = ruin else {
                    finish(&mut me.act);
                    continue;
                };
                let (ruin_id, ruin_entity) = (ruin.id, ruin.entity);
                if !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                let Ok((_, _, mut st)) = sites.get_mut(ruin_entity) else {
                    continue;
                };
                // Take what the purpose needs first, then anything else that fits.
                let wanted: Vec<ResourceKind> = me
                    .act
                    .0
                    .recipe
                    .as_deref()
                    .and_then(|x| book.get(x))
                    .map(|r| match &r.structure {
                        Some(spec) => spec.materials.keys().copied().collect(),
                        None => r.inputs.keys().copied().collect(),
                    })
                    .unwrap_or_default();
                let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                let mut kinds: Vec<ResourceKind> = st.0.delivered.keys().copied().collect();
                kinds.sort_by_key(|k| (!wanted.contains(k), *k));
                if let Some(first) = kinds.first() {
                    super::craft_ai::drop_for(
                        &mut me.inventory.0,
                        capacity,
                        book,
                        me.act.0.recipe.as_deref(),
                        *first,
                    );
                }
                let mut took = 0;
                for k in kinds {
                    let room = super::craft_ai::material_room(&me.inventory.0, capacity)
                        / srishti_domain::Inventory::weight(k);
                    let have = st.0.delivered.get(&k).copied().unwrap_or(0);
                    let n = room.min(have).min(4);
                    if n > 0 {
                        me.inventory.0.add(k, n, capacity);
                        *st.0.delivered.entry(k).or_default() -= n;
                        took += n;
                    }
                }
                st.0.delivered.retain(|_, n| *n > 0);
                if took > 0 {
                    me.social.0.evidence.add(Role::Builder, 0.5);
                }
                if st.0.delivered.is_empty() && !cleared.contains(&ruin_id) {
                    cleared.push(ruin_id);
                    commands.entity(ruin_entity).despawn();
                    log.record(
                        tick,
                        EventKind::RuinCleared {
                            entity: ruin_id,
                            structure: st.0.kind.clone(),
                        },
                    );
                }
            }
            K::Tend | K::Harvest => {
                if !arrived {
                    continue;
                }
                let field = target
                    .and_then(|t| index.structures.iter().find(|s| s.id == t))
                    .filter(|s| s.pos.distance(pos) <= REACH + 1.0);
                let Some(field) = field else {
                    finish(&mut me.act);
                    continue;
                };
                let (field_id, field_entity) = (field.id, field.entity);
                if !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                let Ok((_, _, mut st)) = sites.get_mut(field_entity) else {
                    continue;
                };
                let Some(crop) = st.0.crop.as_mut() else {
                    continue;
                };
                crop.tended_tick = tick;
                if me.inventory.0.count(ResourceKind::DiggingStick) > 0 {
                    // A digging stick turns the soil deeper.
                    if kind == K::Tend {
                        crop.growth = (crop.growth + STICK_TEND_GROWTH).min(0.99);
                    }
                    craft::wear(
                        &mut me.inventory.0,
                        ResourceKind::DiggingStick,
                        STICK_BREAK_CHANCE,
                        &mut rng.0,
                    );
                }
                let skill = me.skills.0.get_mut(srishti_domain::Skill::Farming);
                *skill = (*skill + 0.02 * (1.0 - *skill)).min(1.0);
                me.social.0.evidence.add(Role::Farmer, 1.0);
                if kind == K::Harvest && crop.ripe > 0 {
                    let capacity = capacity_of(&clock, me.human, &me.inventory.0);
                    let room = capacity.saturating_sub(me.inventory.0.load())
                        / srishti_domain::Inventory::weight(ResourceKind::Berries);
                    let got = room.min(crop.ripe);
                    crop.ripe -= got;
                    if crop.ripe == 0 {
                        // Picked clean: some of the crop is sown again.
                        crop.growth = 0.0;
                        crop.harvests += 1;
                    }
                    me.inventory.0.add(ResourceKind::Berries, got, capacity);
                    me.life.0.stats.gathered += got;
                    if got > 0 {
                        log.record(
                            tick,
                            EventKind::Harvested {
                                entity: me.id.0,
                                field: field_id,
                                amount: got,
                            },
                        );
                    }
                }
                // Young animals hanging about the field may give someone the idea of keeping
                // them.
                let calves = index
                    .animals
                    .iter()
                    .filter(|a| a.kind.is_herbivore() && a.pos.distance(pos) <= 15.0)
                    .any(|a| {
                        index.animal_info.get(&a.id).is_some_and(|i| {
                            clock.age_years(i.birth_tick) < species(a.kind).maturity_years
                        })
                    });
                if calves {
                    let curiosity = me.personality.0.curiosity;
                    craft::notice(
                        &mut me.mind,
                        book,
                        "taming",
                        TAMING_IDEA_CHANCE * f64::from(0.5 + curiosity),
                        tick,
                        &mut rng.0,
                    );
                }
                // Neighbours see the work, and some start to wonder about planting.
                for h in index.humans_within(pos, 5.0) {
                    if h.id != me.id.0 {
                        watched.push((h.entity, "field".to_string()));
                        recognitions.push((me.id.0, h.id, Role::Farmer));
                    }
                }
            }
            K::Tame => {
                let Some(aid) = target else {
                    finish(&mut me.act);
                    continue;
                };
                let Some(animal) = index.animal(aid).copied() else {
                    finish(&mut me.act);
                    continue;
                };
                let Ok((_, apos, _)) = animals.get(animal.entity) else {
                    finish(&mut me.act);
                    continue;
                };
                if apos.0.distance(pos) > REACH || !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                if me.inventory.0.take(ResourceKind::Berries, 1) == 0 {
                    continue;
                }
                let mut t = index
                    .animal_info
                    .get(&aid)
                    .and_then(|i| i.tame)
                    .unwrap_or_default();
                let before = t.level;
                t.level = (t.level + TAMING_PER_FEED * (0.5 + me.personality.0.empathy)).min(1.0);
                t.keeper = Some(me.id.0);
                commands.entity(animal.entity).insert(Tame(t));
                me.social.0.evidence.add(Role::Farmer, 0.5);
                if before < 1.0 && t.level >= 1.0 {
                    log.record(
                        tick,
                        EventKind::Tamed {
                            entity: me.id.0,
                            animal: aid,
                            species: animal.kind,
                        },
                    );
                }
                for h in index.humans_within(pos, 5.0) {
                    if h.id != me.id.0 {
                        watched.push((h.entity, "pen".to_string()));
                    }
                }
            }
            K::Graze => finish(&mut me.act),
            K::Ritual => {
                if !arrived {
                    continue;
                }
                let Some(host) = target else {
                    finish(&mut me.act);
                    continue;
                };
                let Some(g) = called.iter().find(|g| g.0 == host) else {
                    finish(&mut me.act);
                    continue;
                };
                if !work_done(&mut me.act) {
                    continue;
                }
                finish(&mut me.act);
                if host == me.id.0 {
                    continue;
                }
                // Those who came grieve less and feel closer to everyone else there.
                bump(&mut me.emotions.0.joy, 0.1);
                me.emotions.0.sadness = (me.emotions.0.sadness - 0.15).max(0.0);
                for (h, other, at) in &at_rites {
                    if *h == host && *other != me.id.0 && at.distance(pos) <= 6.0 {
                        bonds.push((me.id.0, *other));
                    }
                }
                if let Some((name, cause)) = &g.1 {
                    super::belief::hear_belief(&mut me.social.0, name, *cause, BELIEF_SPREAD, tick);
                }
                joined.push((host, me.id.0));
            }
        }
    }
    // Gatherings: the host is credited and told who came; those there grow closer.
    for (host, who) in joined {
        if let Some(&e) = index.by_id.get(&host)
            && let Ok(mut p) = people.get_mut(e)
        {
            if let Some(g) = p.social.0.hosting.as_mut()
                && !g.attendees.contains(&who)
            {
                g.attendees.push(who);
            }
            p.social.0.evidence.add(Role::RitualLeader, 1.0);
            p.social.0.evidence.recognise(Role::RitualLeader, who, tick);
        }
    }
    for (a, b) in bonds {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(&e) = index.by_id.get(&x)
                && let Ok(mut p) = people.get_mut(e)
            {
                tie(&mut p.relations, y, tick, RITUAL_AFFINITY, 0.01);
            }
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
    // Shared meat and recognition of each other's work.
    for (who, n) in meat_for {
        if let Some(&e) = index.by_id.get(&who)
            && let Ok(mut p) = people.get_mut(e)
        {
            p.inventory.0.add(ResourceKind::Meat, n, ADULT_CAPACITY + 4);
        }
    }
    for (subject, by, role) in recognitions {
        if let Some(&e) = index.by_id.get(&subject)
            && let Ok(mut p) = people.get_mut(e)
        {
            p.social.0.evidence.recognise(role, by, tick);
            tie(&mut p.relations, by, tick, 0.01, 0.0);
        }
        if let Some(&e) = index.by_id.get(&by)
            && let Ok(mut p) = people.get_mut(e)
        {
            tie(&mut p.relations, subject, tick, 0.02, 0.02);
        }
    }
    // Seen stealing from someone's home: they trust and like the thief less, and are angry.
    // Those who hold that others' stores are theirs take it harder (M5d).
    let mut broken: std::collections::BTreeMap<EntityId, Vec<EntityId>> = Default::default();
    for (witness, thief) in grudges {
        if let Some(&e) = index.by_id.get(&witness)
            && let Ok(mut p) = people.get_mut(e)
        {
            let held = super::belief::norm(&p.social.0, srishti_domain::Norm::LeaveOthersStores);
            let extra = if held >= NORM_NOTICE {
                broken.entry(thief).or_default().push(witness);
                NORM_THEFT_TRUST * held
            } else {
                0.0
            };
            tie(
                &mut p.relations,
                thief,
                tick,
                -THEFT_AFFINITY - extra,
                -THEFT_TRUST - extra,
            );
            bump(&mut p.emotions.0.anger, 0.3);
            // A bold or angry one confronts the thief (M5f).
            let pe = p.personality.0;
            if clock.age_years(p.human.birth_tick) >= ADULT_AGE
                && pe.aggression + 0.5 * p.emotions.0.anger >= CONFRONT
            {
                fights.push((witness, thief, srishti_domain::FightCause::Theft));
            }
        }
    }
    for (thief, seen_by) in broken {
        log.record(
            tick,
            EventKind::NormBroken {
                entity: thief,
                norm: srishti_domain::Norm::LeaveOthersStores,
                seen_by,
            },
        );
    }
    // Lessons count towards a school where the teacher lives (M5g).
    for (teacher, pupil) in taught {
        if let Some(s) = settlements
            .0
            .iter_mut()
            .find(|s| s.active() && s.residents.contains(&teacher))
        {
            s.lessons.push((teacher, pupil, tick));
            if let Some(x) = s.schools.iter_mut().find(|x| x.teacher == teacher) {
                x.lessons += 1;
            }
        }
    }
    settle_fights(
        fights,
        &clock,
        &index,
        &mut people,
        &mut killed,
        &mut rng,
        &mut log,
        &mut commands,
    );
    // Settled people who saw a wolf go for someone may think of a palisade (M5f).
    for at in alarms {
        for h in index.humans_within(at, HUMAN_PERCEPTION) {
            if let Ok(mut p) = people.get_mut(h.entity)
                && p.social.0.home.is_some()
            {
                let curiosity = p.personality.0.curiosity;
                craft::notice(
                    &mut p.mind,
                    book,
                    "predators",
                    PALISADE_IDEA_CHANCE * f64::from(0.5 + curiosity),
                    tick,
                    &mut rng.0,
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

/// Fights (M5f): each strikes once; a blow lands half the time and hurts by strength, rarely
/// gravely. Both like and trust each other less. A killing is seen by those near, who trust
/// the killer far less; so do the dead person's family.
#[allow(clippy::too_many_arguments)]
fn settle_fights(
    fights: Vec<(EntityId, EntityId, srishti_domain::FightCause)>,
    clock: &Clock,
    index: &Index,
    people: &mut Query<Person, Without<Dead>>,
    killed: &mut BTreeSet<EntityId>,
    rng: &mut SimRng,
    log: &mut EventLog,
    commands: &mut Commands,
) {
    let tick = clock.tick;
    let mut seen: BTreeSet<(EntityId, EntityId)> = BTreeSet::new();
    for (x, y, cause) in fights {
        // One fight per pair per tick; nobody fights after they are dead.
        if x == y
            || !seen.insert((x.min(y), x.max(y)))
            || killed.contains(&x)
            || killed.contains(&y)
        {
            continue;
        }
        let (Some(&ex), Some(&ey)) = (index.by_id.get(&x), index.by_id.get(&y)) else {
            continue;
        };
        let Ok([mut a, mut b]) = people.get_many_mut([ex, ey]) else {
            continue;
        };
        // Children do not come to blows.
        if clock.age_years(a.human.birth_tick) < ADULT_AGE
            || clock.age_years(b.human.birth_tick) < ADULT_AGE
        {
            continue;
        }
        let mut hurt = Vec::new();
        for (striker, struck) in [(&a, &b), (&b, &a)] {
            if rng.0.random_bool(BLOW_CHANCE) {
                let grave = rng.0.random_bool(GRAVE_BLOW_CHANCE);
                let base = if grave { GRAVE_BLOW_HURT } else { BLOW_HURT };
                hurt.push((struck.id.0, base * (0.5 + striker.genome.0.strength)));
            }
        }
        let mut dead = None;
        for (who, by) in &hurt {
            let p = if *who == a.id.0 { &mut a } else { &mut b };
            p.vitals.0.health -= by;
            if p.vitals.0.health <= 0.0 {
                if dead.is_none() {
                    p.vitals.0.health = 0.0;
                    dead = Some((*who, p.entity));
                } else {
                    // Two cannot both fall to the same exchange.
                    p.vitals.0.health = 0.01;
                }
            }
        }
        for (me, other) in [(&mut a, y), (&mut b, x)] {
            tie(
                &mut me.relations,
                other,
                tick,
                -FIGHT_AFFINITY,
                -FIGHT_TRUST,
            );
            bump(&mut me.emotions.0.anger, 0.2);
            bump(&mut me.emotions.0.fear, 0.1);
            me.life.0.stats.fights += 1;
        }
        let at = a.pos.0;
        let mut witnesses = Vec::new();
        let mut family = Vec::new();
        if let Some((victim, entity)) = dead {
            killed.insert(victim);
            commands.entity(entity).insert(Dead(DeathCause::Violence));
            let (killer, v) = if victim == x {
                (&mut b, &a)
            } else {
                (&mut a, &b)
            };
            let r = &v.relations.0;
            family.extend(r.partner);
            family.extend(r.mother);
            family.extend(r.father);
            family.extend(r.children.iter().copied());
            killer.social.0.reputation = (killer.social.0.reputation - 0.2).max(0.0);
            bump(&mut killer.emotions.0.fear, 0.3);
            let killer_id = killer.id.0;
            witnesses = index
                .humans_within(at, WITNESS_RANGE)
                .map(|h| h.id)
                .filter(|h| *h != x && *h != y)
                .collect();
            for w in witnesses.iter().chain(&family) {
                if let Some(&e) = index.by_id.get(w)
                    && let Ok(mut p) = people.get_mut(e)
                {
                    tie(
                        &mut p.relations,
                        killer_id,
                        tick,
                        -KILLING_AFFINITY,
                        -KILLING_TRUST,
                    );
                    bump(&mut p.emotions.0.fear, 0.3);
                    bump(&mut p.emotions.0.anger, 0.3);
                }
            }
        }
        log.record(
            tick,
            EventKind::Fought {
                a: x,
                b: y,
                cause,
                hurt: hurt.iter().map(|h| h.0).collect(),
                killed: dead.map(|d| d.0),
                witnesses,
                x: at.x,
                y: at.y,
            },
        );
    }
}

fn capacity_of(clock: &Clock, human: &Human, inv: &srishti_domain::Inventory) -> u32 {
    craft::carry_capacity(clock.age_years(human.birth_tick) >= ADULT_AGE, inv)
}

fn feed(giver: &mut PersonItem, child: &mut PersonItem, tick: u64, log: &mut EventLog) {
    let Some(f) = giver.inventory.0.food() else {
        return;
    };
    // The other parent notices who keeps the family fed.
    let role = if f == ResourceKind::Meat {
        Role::Hunter
    } else {
        Role::Gatherer
    };
    for parent in [child.relations.0.mother, child.relations.0.father]
        .into_iter()
        .flatten()
    {
        if parent != giver.id.0 {
            giver.social.0.evidence.recognise(role, parent, tick);
        }
    }
    // Feeding one's own young is care; feeding anyone else is sharing, and is noticed.
    if !giver.relations.0.children.contains(&child.id.0) {
        giver.social.0.evidence.recognise(role, child.id.0, tick);
        if let Some(t) = child.relations.0.ties.get_mut(&giver.id.0) {
            t.help_received += 1;
        }
        if let Some(t) = giver.relations.0.ties.get_mut(&child.id.0) {
            t.help_given += 1;
        }
        log.record(
            tick,
            EventKind::Shared {
                giver: giver.id.0,
                receiver: child.id.0,
            },
        );
    }
    giver.inventory.0.take(f, 1);
    // Being fed teaches that one's own share food (M5d).
    super::belief::learn_norm(
        &mut child.social.0,
        srishti_domain::Norm::ShareWithKin,
        SHARE_NORM,
    );
    child.needs.0.hunger = (child.needs.0.hunger - food_value(f)).max(0.0);
    child.life.0.stats.meals += 1;
    bump(&mut giver.emotions.0.joy, 0.1);
    bump(&mut child.emotions.0.affection, 0.1);
    tie(&mut child.relations, giver.id.0, tick, 0.05, 0.05);
    tie(&mut giver.relations, child.id.0, tick, 0.03, 0.0);
}

/// Time together: a quarrel, or teaching, words, news and beliefs. Returns true when it
/// went well.
#[allow(clippy::too_many_arguments)]
fn socialise<'w, 's>(
    a: &mut PersonItem<'w, 's>,
    b: &mut PersonItem<'w, 's>,
    tick: u64,
    rng: &mut SimRng,
    log: &mut EventLog,
    speech: bool,
    fights: &mut Vec<(EntityId, EntityId, srishti_domain::FightCause)>,
    (schools, taught): (&BTreeSet<EntityId>, &mut Vec<(EntityId, EntityId)>),
) -> bool {
    let (pa, pb) = (a.personality.0, b.personality.0);
    let tension =
        (pa.aggression + pb.aggression) / 2.0 * (1.0 + a.emotions.0.anger + b.emotions.0.anger);
    let conflict = rng
        .0
        .random_bool(f64::from((0.02 + 0.1 * tension).min(0.6)));
    let (ida, idb) = (a.id.0, b.id.0);
    if conflict {
        log.record(
            tick,
            EventKind::Quarrelled {
                a: ida.min(idb),
                b: ida.max(idb),
            },
        );
        for (me, other) in [(&mut *a, idb), (&mut *b, ida)] {
            if let Some(t) = me.relations.0.ties.get_mut(&other) {
                t.quarrels += 1;
            }
        }
        // A quarrel can go too far, the more so between people with bad blood (M5f).
        let trust_of = |p: &PersonItem, o: EntityId| p.relations.0.ties.get(&o).map(|t| t.trust);
        let grudge = trust_of(a, idb).is_some_and(|t| t < GRUDGE_TRUST)
            || trust_of(b, ida).is_some_and(|t| t < GRUDGE_TRUST);
        let chance =
            FIGHT_CHANCE * (tension - FIGHT_TENSION).max(0.0) * if grudge { 2.0 } else { 1.0 };
        if chance > 0.0 && rng.0.random_bool(f64::from(chance.min(0.9))) {
            let cause = if grudge {
                srishti_domain::FightCause::Grudge
            } else {
                srishti_domain::FightCause::Quarrel
            };
            fights.push((ida, idb, cause));
        }
    } else {
        // Time together is when skills are passed on, in both directions.
        let pairs = [(ida, idb), (idb, ida)];
        for (teacher, learner) in pairs {
            let (t, l) = if teacher == ida {
                (&*a, &mut *b)
            } else {
                (&*b, &mut *a)
            };
            let lc = l.personality.0.curiosity;
            // Respected people are listened to; those who want to teach try harder.
            let wants = t
                .social
                .0
                .goal
                .as_ref()
                .is_some_and(|g| g.kind == GoalKind::TeachOthers);
            // Teaching goes by words: the fewer they share, the less gets across (M5c).
            let shared = crate::language::understanding(&t.social.0.lexicon, &l.social.0.lexicon);
            // A teacher who keeps a school teaches better (M5g).
            let school = if schools.contains(&teacher) {
                SCHOOL_BOOST
            } else {
                1.0
            };
            let boost = (0.5 + t.social.0.reputation)
                * school
                * if wants { 1.5 } else { 1.0 }
                * (0.3 + 0.7 * shared);
            if let Some((recipe, faithful)) = craft::teach(
                &t.mind,
                teacher,
                t.personality.0.empathy,
                boost,
                &mut l.mind,
                lc,
                tick,
                &mut rng.0,
            ) {
                taught.push((teacher, learner));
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
    if !conflict {
        // A spare tool goes to a companion who has none; the maker is remembered for it.
        if !give_tool(a, b, tick, log) {
            give_tool(b, a, tick, log);
        }
        // Words: each picks up a couple of the other's, more readily from someone trusted.
        for first in [true, false] {
            let (speaker, listener) = if first {
                (&*a, &mut *b)
            } else {
                (&*b, &mut *a)
            };
            let trust = listener
                .relations
                .0
                .ties
                .get(&speaker.id.0)
                .map_or(0.3, |t| t.trust);
            crate::language::hear(
                &speaker.social.0.lexicon,
                &mut listener.social.0.lexicon,
                2,
                crate::language::ADULT_SLIP,
                crate::language::ACCOMMODATE * f64::from(0.5 + trust),
                &mut rng.0,
            );
            if speech {
                pass_on_beliefs(&speaker.social.0, &mut listener.social.0, trust, tick);
            }
        }
        // News: each passes on a food place the other does not know of (M5c).
        if speech {
            a.life.0.stats.told +=
                super::speech::tell(ida, &a.social.0, &mut b.social.0, &b.relations.0, b.pos.0);
            b.life.0.stats.told +=
                super::speech::tell(idb, &b.social.0, &mut a.social.0, &a.relations.0, a.pos.0);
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
    !conflict
}

/// Materials the recipes someone knows call for.
fn materials_used(mind: &Mind, book: &crate::recipes::Book) -> BTreeSet<ResourceKind> {
    let mut out = BTreeSet::new();
    for id in mind.0.keys() {
        if let Some(r) = book.get(id) {
            out.extend(r.inputs.keys().copied());
            if let Some(s) = &r.structure {
                out.extend(s.materials.keys().copied());
            }
        }
    }
    out
}

/// Barter (M5e): people who are not close kin swap goods when both come out ahead by their
/// own lights. Kin share instead. Exactly what is agreed changes hands.
fn trade<'w, 's>(
    a: &mut PersonItem<'w, 's>,
    b: &mut PersonItem<'w, 's>,
    tick: u64,
    clock: &Clock,
    book: &crate::recipes::Book,
    economy: &mut srishti_domain::Economy,
    log: &mut EventLog,
) -> bool {
    let (ida, idb) = (a.id.0, b.id.0);
    let r = &a.relations.0;
    if r.partner == Some(idb)
        || r.mother == Some(idb)
        || r.father == Some(idb)
        || r.children.contains(&idb)
    {
        return false;
    }
    let trust = |p: &PersonItem, o: EntityId| p.relations.0.ties.get(&o).map_or(0.3, |t| t.trust);
    if trust(a, idb) < TRADE_TRUST || trust(b, ida) < TRADE_TRUST {
        return false;
    }
    let (ua, ub) = (materials_used(&a.mind, book), materials_used(&b.mind, book));
    let (ca, cb) = (
        capacity_of(clock, a.human, &a.inventory.0),
        capacity_of(clock, b.human, &b.inventory.0),
    );
    let deal = {
        let sa = crate::economy::Side {
            inv: &a.inventory.0,
            uses: &ua,
            saleability: &a.social.0.saleability,
            capacity: ca,
        };
        let sb = crate::economy::Side {
            inv: &b.inventory.0,
            uses: &ub,
            saleability: &b.social.0.saleability,
            capacity: cb,
        };
        crate::economy::best_deal(&sa, &sb, MIN_TRADE_GAIN)
    };
    let Some(d) = deal else { return false };
    let out_a = a.inventory.0.take(d.gives, d.gives_n);
    let out_b = b.inventory.0.take(d.gets, d.gets_n);
    let in_a = a.inventory.0.add(d.gets, out_b, ca);
    let in_b = b.inventory.0.add(d.gives, out_a, cb);
    debug_assert_eq!(
        (out_a, out_b, in_a, in_b),
        (d.gives_n, d.gets_n, d.gets_n, d.gives_n)
    );
    for (p, got, n) in [(&mut *a, d.gets, d.gets_n), (&mut *b, d.gives, d.gives_n)] {
        p.life.0.stats.trades += 1;
        if got.is_food() {
            p.life.0.stats.food_by_trade += n;
        }
        for k in [d.gives, d.gets] {
            let s = p.social.0.saleability.entry(k).or_insert(0.0);
            *s = (*s + SALEABILITY_STEP).min(1.0);
        }
    }
    tie(&mut a.relations, idb, tick, 0.0, 0.01);
    tie(&mut b.relations, ida, tick, 0.0, 0.01);
    economy.exchanges += 1;
    *economy.traded.entry(d.gives).or_default() += u64::from(d.gives_n);
    *economy.traded.entry(d.gets).or_default() += u64::from(d.gets_n);
    // Rates: food given for a good, in berries' worth.
    let worth =
        |k: ResourceKind, n: u32| (food_value(k) / food_value(ResourceKind::Berries)) as u32 * n;
    let priced = match (d.gives.is_food(), d.gets.is_food()) {
        (true, false) => Some((d.gets, worth(d.gives, d.gives_n), d.gets_n)),
        (false, true) => Some((d.gives, worth(d.gets, d.gets_n), d.gives_n)),
        _ => None,
    };
    if let Some((good, food, units)) = priced {
        let e = economy.season.entry(good).or_default();
        e.0 += food;
        e.1 += units;
        e.2 += 1;
    }
    if d.a_for_passing_on {
        *economy.indirect.entry(d.gets).or_default() += d.gets_n as f32;
    }
    if d.b_for_passing_on {
        *economy.indirect.entry(d.gives).or_default() += d.gives_n as f32;
    }
    economy.recent.push((tick, a.pos.0));
    log.record(
        tick,
        EventKind::Exchanged {
            a: ida,
            b: idb,
            gave: d.gives,
            gave_n: d.gives_n,
            got: d.gets,
            got_n: d.gets_n,
        },
    );
    true
}

/// Beliefs and norms travel in talk (M5d): the speaker's strongest belief, scaled by how
/// firmly they hold it, how far they are trusted and how well they are understood; and each
/// norm the speaker holds more firmly than the listener, a tenth of the gap.
fn pass_on_beliefs(
    speaker: &srishti_domain::SocialState,
    listener: &mut srishti_domain::SocialState,
    trust: f32,
    tick: u64,
) {
    let shared = crate::language::understanding(&speaker.lexicon, &listener.lexicon);
    if let Some((name, b)) = speaker
        .beliefs
        .iter()
        .max_by(|x, y| x.1.strength.total_cmp(&y.1.strength).then(y.0.cmp(x.0)))
    {
        let amount = BELIEF_SPREAD * b.strength * trust * shared;
        super::belief::hear_belief(listener, name, b.cause, amount, tick);
    }
    for (&n, &v) in &speaker.norms {
        let gap = v - super::belief::norm(listener, n);
        if gap > 0.0 {
            super::belief::learn_norm(listener, n, gap * NORM_SPREAD);
        }
    }
}

/// Sitting with someone who is sick eases the illness (M5d).
fn care(carer: &mut PersonItem, patient: &mut PersonItem, tick: u64, log: &mut EventLog) {
    if patient.vitals.0.illness <= 0.0 {
        return;
    }
    patient.vitals.0.illness = (patient.vitals.0.illness - CARE_RELIEF).max(0.0);
    carer.social.0.evidence.add(Role::Healer, 1.0);
    carer
        .social
        .0
        .evidence
        .recognise(Role::Healer, patient.id.0, tick);
    bump(&mut patient.emotions.0.affection, 0.1);
    tie(&mut patient.relations, carer.id.0, tick, 0.05, 0.05);
    tie(&mut carer.relations, patient.id.0, tick, 0.02, 0.0);
    log.record(
        tick,
        EventKind::Cared {
            carer: carer.id.0,
            patient: patient.id.0,
        },
    );
}

fn give_tool<'w, 's>(
    giver: &mut PersonItem<'w, 's>,
    taker: &mut PersonItem<'w, 's>,
    tick: u64,
    log: &mut EventLog,
) -> bool {
    if giver.inventory.0.count(ResourceKind::StoneTool) < 2
        || taker.inventory.0.count(ResourceKind::StoneTool) > 0
    {
        return false;
    }
    // A spare is a gift for kin and friends; anyone else is offered a trade (M5e).
    let r = &giver.relations.0;
    let other = taker.id.0;
    let close = r.partner == Some(other)
        || r.mother == Some(other)
        || r.father == Some(other)
        || r.children.contains(&other)
        || r.ties
            .get(&other)
            .is_some_and(|t| t.affinity >= GIFT_AFFINITY);
    if !close {
        return false;
    }
    giver.inventory.0.take(ResourceKind::StoneTool, 1);
    taker
        .inventory
        .0
        .add(ResourceKind::StoneTool, 1, ADULT_CAPACITY + 4);
    giver
        .social
        .0
        .evidence
        .recognise(Role::Craftsperson, taker.id.0, tick);
    if let Some(t) = taker.relations.0.ties.get_mut(&giver.id.0) {
        t.help_received += 1;
        t.trust = (t.trust + 0.05).min(1.0);
    }
    log.record(
        tick,
        EventKind::Shared {
            giver: giver.id.0,
            receiver: taker.id.0,
        },
    );
    true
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
    loco: &'static mut Loco,
}

/// Animal work: grazing, drinking and predation.
#[allow(clippy::too_many_arguments)]
pub fn animals(
    clock: Res<Clock>,
    config: Res<Config>,
    index: Res<Index>,
    recipes: Res<Recipes>,
    mut attacks: ResMut<WolfAttacks>,
    mut rng: ResMut<SimRng>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut beasts: Query<Beast, (Without<Dead>, Without<Human>)>,
    mut people: Query<
        (&Id, &Pos, &Activity, &mut Vitals, &mut Emotions),
        (With<Human>, Without<Animal>, Without<Dead>),
    >,
    mut resources: Query<(&Id, &mut ResourceNode)>,
) {
    let tick = clock.tick;
    let mut killed: BTreeSet<EntityId> = BTreeSet::new();
    // Large kills feed the whole pack nearby.
    let mut feasts: Vec<(EntityId, srishti_domain::Position)> = Vec::new();
    let walled = super::palisades(&index, &recipes.0);
    // People running at a wolf: (who, where, which wolf) (M5f).
    let charging: Vec<(EntityId, srishti_domain::Position, EntityId)> = people
        .iter()
        .filter(|(_, _, a, ..)| a.0.kind == K::Defend)
        .filter_map(|(id, pos, a, ..)| a.0.target.map(|t| (id.0, pos.0, t)))
        .collect();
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
                // A person behind a palisade, or with others close by who run at the wolf, is
                // let be (M5f).
                if index.human(prey_id).is_some() {
                    let behind_wall = walled.iter().any(|(g, r)| g.distance(prey_pos) <= *r);
                    let defenders: Vec<EntityId> = if config.0.defence {
                        let mut d: Vec<EntityId> = index
                            .humans
                            .iter()
                            .filter(|h| h.id != prey_id)
                            .filter(|h| {
                                h.pos.distance(pos) <= DEFEND_REACH
                                    || h.pos.distance(prey_pos) <= DEFEND_REACH
                            })
                            .map(|h| h.id)
                            .chain(
                                charging
                                    .iter()
                                    .filter(|(_, at, w)| {
                                        *w == me.id.0 && at.distance(pos) <= CHARGE_REACH
                                    })
                                    .map(|c| c.0),
                            )
                            .collect();
                        d.sort_unstable();
                        d.dedup();
                        d
                    } else {
                        Vec::new()
                    };
                    if behind_wall || !defenders.is_empty() {
                        attacks.0.push(prey_pos);
                        let mut wounded = false;
                        for _ in &defenders {
                            if rng.0.random_bool(DEFEND_WOUND) {
                                wounded = true;
                                me.vitals.0.health -= DEFEND_WOUND_HURT;
                            }
                        }
                        if !defenders.is_empty() {
                            log.record(
                                tick,
                                EventKind::DroveOff {
                                    animal: me.id.0,
                                    species: me.animal.species,
                                    prey: prey_id,
                                    defenders,
                                    wounded,
                                    x: pos.x,
                                    y: pos.y,
                                },
                            );
                        }
                        if me.vitals.0.health <= 0.0 {
                            me.vitals.0.health = 0.0;
                            killed.insert(me.id.0);
                            commands.entity(e).insert(Dead(DeathCause::Injury));
                            continue;
                        }
                        let (dx, dy) = (pos.x - prey_pos.x, pos.y - prey_pos.y);
                        let len = (dx * dx + dy * dy).sqrt().max(0.1);
                        me.act.0 = srishti_domain::Activity {
                            kind: K::Flee,
                            target: None,
                            since_tick: tick,
                            timer: 0,
                            reason: "driven off".into(),
                            recipe: None,
                        };
                        me.loco.0.target = Some(srishti_domain::Position::new(
                            pos.x + dx / len * 12.0,
                            pos.y + dy / len * 12.0,
                        ));
                        me.loco.0.path.clear();
                        continue;
                    }
                }
                if prey_pos.distance(pos) > REACH || !work_done(&mut me.act) {
                    continue;
                }
                // One pounce per chase: on a miss the prey escapes and the wolf rests.
                let mut fed = 0.0;
                if let Some(h) = index.human(prey_id).copied() {
                    // People fight back: a wolf that attacks risks injury and retreats.
                    let Ok((_, _, _, mut vitals, mut emotions)) = people.get_mut(h.entity) else {
                        continue;
                    };
                    bump(&mut emotions.0.fear, 0.5);
                    attacks.0.push(prey_pos);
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
                        if a.kind != Species::Rabbit {
                            feasts.push((me.id.0, a.pos));
                        }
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
                        WOLF_RESTS.into()
                    },
                    recipe: None,
                };
            }
            _ => {}
        }
    }
    if feasts.is_empty() {
        return;
    }
    for mut b in &mut beasts {
        if b.animal.species != Species::Wolf || killed.contains(&b.id.0) {
            continue;
        }
        if feasts
            .iter()
            .any(|(hunter, at)| *hunter != b.id.0 && at.distance(b.pos.0) <= PACK_SHARE_RANGE)
        {
            b.needs.0.hunger = (b.needs.0.hunger - 0.8).max(0.0);
        }
    }
}

/// Wolves this close to a pack-mate's large kill eat from it.
const PACK_SHARE_RANGE: f32 = 8.0;
