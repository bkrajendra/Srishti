//! Human utility AI: score every option from needs, personality and surroundings, add a
//! little noise, and commit to the best. Agents only reconsider when their activity ends,
//! when danger appears, or after a time limit, so behaviour is stable and explainable.

use bevy_ecs::prelude::*;
use bevy_ecs::query::QueryData;
use rand::RngExt;
use srishti_domain::{ActivityKind as K, EntityId, LifeStage, Position, ResourceKind, Sex, Topic};

use super::{Plan, is_free, sorted, wander_target};
use crate::components::*;
use crate::rules::*;

/// Longest any activity runs before the agent reconsiders.
pub const MAX_ACTIVITY_MINUTES: u32 = 240;

#[derive(QueryData)]
#[query_data(mutable)]
pub struct Me {
    entity: Entity,
    id: &'static Id,
    pos: &'static Pos,
    human: &'static Human,
    personality: &'static Personality,
    needs: &'static Needs,
    vitals: &'static Vitals,
    inventory: &'static Inventory,
    mind: &'static Mind,
    social: &'static Social,
    relations: &'static Relations,
    life: &'static Life,
    act: &'static mut Activity,
    loco: &'static mut Loco,
}

/// What others can see of a person when deciding.
#[derive(Clone, Copy)]
struct Peer {
    id: EntityId,
    pos: Position,
    sex: Sex,
    age: f32,
    hunger: f32,
    pregnant: bool,
    partner: Option<EntityId>,
    /// Prey this person is hunting, so friends can join.
    hunting: Option<EntityId>,
    has_food: bool,
    illness: f32,
    home: Option<EntityId>,
    /// Where this person sleeps, or is on the way to sleep.
    bed: Option<Position>,
}

/// A gathering someone is hosting, as others nearby know of it.
struct Called {
    host: EntityId,
    kind: srishti_domain::RitualKind,
    pos: Position,
    until: u64,
    belief: Option<String>,
    for_whom: Option<EntityId>,
    attendees: Vec<EntityId>,
}

pub fn decide(
    clock: Res<Clock>,
    config: Res<Config>,
    terrain: Res<Terrain>,
    nav: Res<Nav>,
    index: Res<Index>,
    recipes: Res<Recipes>,
    settlements: Res<Settlements>,
    mut rng: ResMut<SimRng>,
    mut q: Query<Me, Without<Dead>>,
    beasts: Query<(&Id, &Pos, &Animal, &Activity), (Without<Dead>, Without<Human>)>,
) {
    let tick = clock.tick;
    // Wolves going for a person: (wolf, where it is, its prey) (M5f).
    let mut attacks: Vec<(EntityId, Position, EntityId)> = if config.0.defence {
        beasts
            .iter()
            .filter(|(_, _, a, act)| a.species.is_predator() && act.0.kind == K::Hunt)
            .filter_map(|(id, pos, _, act)| {
                let prey = act.0.target.filter(|t| index.human(*t).is_some())?;
                Some((id.0, pos.0, prey))
            })
            .collect()
    } else {
        Vec::new()
    };
    attacks.sort_unstable_by_key(|a| a.0);
    let walls = super::palisades(&index, &recipes.0);
    let warn_ttl = u64::from(clock.minutes(DANGER_TTL_MINUTES));
    let mut peers: Vec<Peer> = q
        .iter()
        .map(|m| Peer {
            id: m.id.0,
            pos: m.pos.0,
            sex: m.human.sex,
            age: clock.age_years(m.human.birth_tick),
            hunger: m.needs.0.hunger,
            pregnant: m.life.0.pregnancy.is_some(),
            partner: m.relations.0.partner,
            hunting: (m.act.0.kind == K::Hunt)
                .then_some(m.act.0.target)
                .flatten(),
            has_food: m.inventory.0.food().is_some(),
            illness: m.vitals.0.illness,
            home: m.social.0.home,
            bed: (m.act.0.kind == K::Sleep).then(|| m.loco.0.target.unwrap_or(m.pos.0)),
        })
        .collect();
    let called: Vec<Called> = q
        .iter()
        .filter_map(|m| {
            let g = m.social.0.hosting.as_ref()?;
            (tick < g.until_tick).then(|| Called {
                host: m.id.0,
                kind: g.kind,
                pos: g.pos,
                until: g.until_tick,
                belief: g.belief.clone(),
                for_whom: g.for_whom,
                attendees: g.attendees.clone(),
            })
        })
        .collect();
    peers.sort_unstable_by_key(|p| p.id);
    let peer = |id: EntityId| {
        peers
            .binary_search_by_key(&id, |p| p.id)
            .ok()
            .map(|i| peers[i])
    };
    let pregnancies = peers.iter().filter(|p| p.pregnant).count();
    let room_for_births = peers.len() + pregnancies < config.0.max_humans as usize;
    let limit = u64::from(clock.minutes(MAX_ACTIVITY_MINUTES));

    for e in sorted(q.iter().map(|m| (m.entity, m.id))) {
        let Ok(mut me) = q.get_mut(e) else { continue };
        let id = me.id.0;
        let pos = me.pos.0;
        let age = clock.age_years(me.human.birth_tick);
        let stage = LifeStage::human(age);
        let n = me.needs.0;
        let p = me.personality.0;
        let rel = &me.relations.0;

        if stage == LifeStage::Infant {
            let carer = [rel.mother, rel.father]
                .into_iter()
                .flatten()
                .find(|c| peer(*c).is_some())
                .or_else(|| {
                    peers
                        .iter()
                        .filter(|o| o.age >= ADULT_AGE)
                        .min_by(|a, b| a.pos.distance(pos).total_cmp(&b.pos.distance(pos)))
                        .map(|o| o.id)
                });
            let carer = carer.and_then(peer);
            // Asleep whenever their carer is, in the same place; they sleep on while someone
            // who is up stays close, and go along when they leave.
            let asleep = me.act.0.kind == K::Sleep;
            let tired = n.fatigue > if asleep { 0.02 } else { 0.25 };
            let night = !clock.is_daylight();
            if let Some(c) = carer {
                if let Some(bed) = c.bed.filter(|_| night || tired) {
                    let lies = me.loco.0.target.unwrap_or(pos);
                    if !asleep || lies.distance(bed) > NURSING_RANGE {
                        let spot = infant_spot(&terrain.0, &index, bed);
                        Plan::new(K::Sleep, "asleep beside a carer").to(spot).apply(
                            tick,
                            &mut me.act,
                            &mut me.loco,
                        );
                    }
                    continue;
                }
                if asleep && tired && c.pos.distance(pos) <= NURSING_RANGE {
                    continue;
                }
            }
            if let Some(c) = carer.map(|c| c.id)
                && (me.act.0.kind != K::Follow || me.act.0.target != Some(c))
            {
                let mut plan = Plan::new(K::Follow, "stays close to a carer");
                plan.target = Some(c);
                plan.apply(tick, &mut me.act, &mut me.loco);
            }
            continue;
        }

        let warning = super::speech::warned(&me.social.0, tick, warn_ttl);
        let act = &me.act.0;
        let danger = (n.safety > 0.5
            || warning
                .is_some_and(|w| w.heard_from.is_some() && w.pos.distance(pos) <= WARNED_FLEE))
            && act.kind != K::Flee;
        // Someone nearby being gone for by a wolf: an adult stops what they are doing (M5f).
        let alarm = age >= ADULT_AGE
            && act.kind != K::Defend
            && attacks.iter().any(|(_, _, prey)| {
                *prey != id && peer(*prey).is_some_and(|v| v.pos.distance(pos) <= DEFEND_SIGHT)
            });
        let danger = danger || alarm;
        if act.kind == K::Sleep {
            let wake = n.thirst > 0.85
                || n.hunger > 0.9
                || danger
                || (n.fatigue <= 0.02 && clock.is_daylight());
            if !wake {
                continue;
            }
        } else if act.kind == K::Idle && act.timer > 0 {
            if !danger && n.thirst < 0.6 && n.hunger < 0.6 {
                continue;
            }
        } else if !is_free(&me.act) && !danger && tick < act.since_tick + limit {
            continue;
        }

        // Survival comes first: leisure and courtship fade when hunger or thirst is pressing.
        let leisure = if n.hunger.max(n.thirst) > 0.7 {
            0.3
        } else {
            1.0
        };
        let mut best: Option<(f32, Plan)> = None;
        let (cur_kind, cur_target) = (me.act.0.kind, me.act.0.target);
        let goal = me.social.0.goal.as_ref().map(|g| g.kind);
        let priority = super::governance::followed_priority(
            &settlements.0,
            id,
            me.social.0.home,
            &me.relations.0,
            config.0.governance.follow_trust,
        );
        let mut consider = |score: f32, plan: Plan, rng: &mut SimRng| {
            // A medium-term goal tips the balance towards matching work, never over survival;
            // so, more gently, does the priority of a leader they trust.
            let score = score
                + (super::social::goal_bonus(goal, plan.kind)
                    + super::social::priority_bonus(priority, plan.kind))
                    * leisure;
            // Hysteresis: carrying on with the current activity is slightly preferred.
            let keep = if plan.kind == cur_kind && plan.target == cur_target && cur_kind != K::Idle
            {
                0.15
            } else {
                0.0
            };
            let s = score + keep + rng.0.random_range(0.0..0.05);
            if best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, plan));
            }
        };

        // Safety. Inside a palisade there is no need to run (M5f).
        let walled = walls.iter().any(|(g, r)| g.distance(pos) <= *r);
        if !walled
            && n.safety > 0.3
            && let Some(wolf) =
                index.nearest_animal(pos, HUMAN_PERCEPTION, |a| a.kind.is_predator())
        {
            let (dx, dy) = (pos.x - wolf.pos.x, pos.y - wolf.pos.y);
            let len = (dx * dx + dy * dy).sqrt();
            let away =
                (len > 0.1).then(|| Position::new(pos.x + dx / len * 8.0, pos.y + dy / len * 8.0));
            // Someone who has been warned runs to the nearest person within 10 tiles (a wolf
            // only attacks someone alone); otherwise run directly away when possible, or
            // anywhere that is further from the wolf.
            let together = warning
                .filter(|w| w.heard_from.is_some())
                .and_then(|_| {
                    index
                        .humans_within(pos, 10.0)
                        .filter(|h| h.id != id)
                        .min_by(|a, b| {
                            a.pos
                                .distance(pos)
                                .total_cmp(&b.pos.distance(pos))
                                .then(a.id.cmp(&b.id))
                        })
                        .map(|h| h.pos)
                })
                .filter(|c| c.distance(pos) > 2.5);
            let goto = together
                .or(away)
                .filter(|a| terrain.0.walkable(a.x, a.y) && nav.0.reachable(pos, *a))
                .or_else(|| {
                    (0..4)
                        .filter_map(|_| wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 8.0))
                        .find(|g| g.distance(wolf.pos) > len + 2.0)
                });
            if let Some(g) = goto {
                consider(
                    n.safety * (1.3 - p.courage * 0.6) * 1.5,
                    Plan::new(K::Flee, "a wolf is near").to(g),
                    &mut rng,
                );
            }
        } else if !walled
            && let Some(w) = warning
            && w.heard_from.is_some()
            && w.pos.distance(pos) <= WARNED_FLEE
        {
            // Warned of a predator nearby: keep close to someone (a wolf only goes for a
            // person on their own), or with nobody near, get away from where it was.
            let company = index
                .humans_within(pos, 20.0)
                .filter(|h| h.id != id)
                .min_by(|a, b| {
                    a.pos
                        .distance(pos)
                        .total_cmp(&b.pos.distance(pos))
                        .then(a.id.cmp(&b.id))
                })
                .map(|h| h.pos);
            let (dx, dy) = (pos.x - w.pos.x, pos.y - w.pos.y);
            let len = (dx * dx + dy * dy).sqrt().max(0.1);
            let mine = w.pos.distance(pos);
            let away = match company {
                Some(c) if c.distance(pos) <= 2.5 => None,
                Some(c) => Some(c),
                None => Some(Position::new(
                    pos.x + dx / len * 14.0,
                    pos.y + dy / len * 14.0,
                ))
                .filter(|a| terrain.0.walkable(a.x, a.y) && nav.0.reachable(pos, *a))
                .or_else(|| {
                    (0..6)
                        .filter_map(|_| wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 14.0))
                        .find(|g| g.distance(w.pos) > mine + 4.0)
                }),
            };
            if let Some(away) = away {
                let near = 1.0 - w.pos.distance(pos) / WARNED_FLEE;
                consider(
                    (0.5 + 0.6 * near) * (1.3 - p.courage * 0.6) * w.confidence,
                    Plan::new(K::Flee, "warned of a wolf nearby").to(away),
                    &mut rng,
                );
            }
        }

        // Someone a wolf is going for: an adult close by may run at it to drive it off, all
        // the more for their own family (M5f).
        if age >= ADULT_AGE {
            for (wolf, wpos, prey) in &attacks {
                let Some(victim) = peer(*prey).filter(|v| v.id != id) else {
                    continue;
                };
                if victim.pos.distance(pos) > DEFEND_SIGHT || !nav.0.reachable(pos, *wpos) {
                    continue;
                }
                let family = rel.partner == Some(*prey)
                    || rel.children.contains(prey)
                    || rel.mother == Some(*prey)
                    || rel.father == Some(*prey);
                let score = 0.5 + 0.8 * p.courage + if family { 0.4 } else { 0.0 };
                consider(
                    score,
                    Plan::new(K::Defend, "running to drive off a wolf").at(*wolf, *wpos),
                    &mut rng,
                );
            }
        }
        // A raid they joined: go and take food from the other place's store (M5f).
        if let Some(raid) = me.social.0.raid.as_ref().filter(|r| tick < r.until_tick)
            && age >= ADULT_AGE
            && nav.0.reachable(pos, raid.pos)
        {
            consider(
                RAID_PULL * leisure.max(0.6),
                Plan::new(K::Fetch, "raiding another place's store").at(raid.store, raid.pos),
                &mut rng,
            );
        }

        // Water. With none in sight, search for it.
        if n.thirst > 0.3 {
            // A person knows the way back to the water they have lived by: past the usual
            // sight range, real thirst sends them to the nearest water they can reach (M6a,
            // found when big worlds let people settle far from it).
            let water = index.nearest_water(&nav.0, pos).or_else(|| {
                (n.thirst > crate::rules::FAR_WATER_THIRST).then(|| {
                    index.nearest_reachable(&nav.0, pos, crate::rules::FAR_WATER_RANGE, |r| {
                        r.kind == ResourceKind::Water
                    })
                })?
            });
            match water {
                Some(w) => {
                    let plan = Plan::new(K::Drink, format!("thirsty ({:.0}%)", n.thirst * 100.0))
                        .at(w.id, w.pos);
                    consider(0.2 + n.thirst, plan, &mut rng);
                }
                None => {
                    if let Some(g) = wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 12.0) {
                        consider(
                            0.1 + n.thirst * 0.9,
                            Plan::new(K::Wander, "searching for water").to(g),
                            &mut rng,
                        );
                    }
                }
            }
        }

        // Food.
        let food = me.inventory.0.food();
        if food.is_some() && n.hunger > 0.2 {
            consider(
                0.25 + n.hunger,
                Plan::new(K::Eat, "hungry and carrying food").work(clock.minutes(10)),
                &mut rng,
            );
        }
        let capacity = super::craft::carry_capacity(age >= ADULT_AGE, &me.inventory.0);
        let hungry_child = if stage.is_independent() {
            peers
                .iter()
                .filter(|c| c.age < 12.0 && c.hunger > 0.5 && c.pos.distance(pos) < 25.0)
                .filter(|c| c.age >= 1.0 || rel.children.contains(&c.id))
                .max_by(|a, b| {
                    let own = |c: &Peer| rel.children.contains(&c.id) as u8;
                    own(a)
                        .cmp(&own(b))
                        .then(a.hunger.total_cmp(&b.hunger))
                        .then(b.id.cmp(&a.id))
                })
                .copied()
        } else {
            None
        };
        // A shared store nearby: somewhere to put surplus, and to fall back on when hungry.
        let store = index.structure_near(pos, STORE_RANGE, |s| {
            s.stores() && nav.0.reachable(pos, s.pos)
        });
        let carried_food =
            me.inventory.0.count(ResourceKind::Berries) + me.inventory.0.count(ResourceKind::Meat);
        let store_low = store.is_some_and(|s| s.stored * 2 < s.store_capacity);
        // Home's own store (M5b): a household keeps food by for itself, and eats from it
        // first.
        let home = me
            .social
            .0
            .home
            .and_then(|h| index.structures.iter().find(|s| s.id == h))
            .filter(|s| {
                s.pantry() && s.pos.distance(pos) <= STORE_RANGE && nav.0.reachable(pos, s.pos)
            });
        let family = rel.partner.is_some() || !rel.children.is_empty();
        if let Some(h) = home {
            if food.is_none() && n.hunger > 0.3 && h.stored > 0 {
                let plan = Plan::new(K::Fetch, "hungry, taking food from home").at(h.id, h.pos);
                consider(0.1 + n.hunger * 1.15, plan, &mut rng);
            }
            if family
                && stage.is_independent()
                && carried_food >= FOOD_STOCK - STORE_KEEP
                && h.stored < h.store_capacity
            {
                let plan = Plan::new(K::Store, "putting food by at home").at(h.id, h.pos);
                consider((0.25 + 0.3 * p.empathy) * leisure, plan, &mut rng);
            }
        }
        // Taking from another household: only someone hungry, with nothing carried, nothing
        // at home and no shared store to turn to, and the less they care for others the
        // sooner.
        let nothing_shared = store.is_none_or(|s| s.stored == 0);
        let nothing_home = home.is_none_or(|h| h.stored == 0);
        if food.is_none() && n.hunger > THEFT_HUNGER && nothing_shared && nothing_home {
            let other = index.structure_near(pos, STORE_RANGE, |s| {
                s.pantry()
                    && s.stored > 0
                    && !s.household.contains(&id)
                    && Some(s.id) != me.social.0.home
                    && nav.0.reachable(pos, s.pos)
            });
            if let Some(o) = other {
                let plan =
                    Plan::new(K::Fetch, "hungry, taking food from another home").at(o.id, o.pos);
                let reluctance = 0.5 * p.empathy + 0.3 * (1.0 - p.aggression);
                consider(n.hunger * 1.1 - reluctance, plan, &mut rng);
            }
        }
        if let Some(s) = store {
            if food.is_none() && n.hunger > 0.3 && s.stored > 0 {
                let plan =
                    Plan::new(K::Fetch, "hungry, taking food from the store").at(s.id, s.pos);
                consider(0.05 + n.hunger * 1.15, plan, &mut rng);
            }
            if stage.is_independent()
                && carried_food >= FOOD_STOCK - STORE_KEEP
                && s.stored < s.store_capacity
            {
                let plan = Plan::new(K::Store, "putting spare food in the store").at(s.id, s.pos);
                consider((0.2 + 0.3 * p.empathy) * leisure, plan, &mut rng);
            }
        }
        // Berries in sight, or else the nearest place this person knows of or has been told
        // about (M5c). What was heard may be stale; they find out when they get there.
        let berries = index
            .nearest_reachable(&nav.0, pos, FOOD_SIGHT, |r| {
                r.kind == ResourceKind::Berries && r.quantity >= 1.0
            })
            .or_else(|| {
                me.social
                    .0
                    .lore
                    .iter()
                    .filter(|l| l.topic == Topic::Food && l.confidence >= HEARD_MIN_CONFIDENCE)
                    .filter(|l| l.pos.distance(pos) <= 60.0 && nav.0.reachable(pos, l.pos))
                    .min_by(|a, b| {
                        (a.pos.distance(pos) / a.confidence)
                            .total_cmp(&(b.pos.distance(pos) / b.confidence))
                            .then(a.about.cmp(&b.about))
                    })
                    .and_then(|l| l.about.and_then(|a| index.resource(a)).copied())
            });
        if berries.is_none()
            && n.hunger > 0.3
            && me.inventory.0.food().is_none()
            && let Some(g) = wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 15.0)
        {
            // Nothing in sight and nothing known: go and look.
            consider(
                n.hunger * 0.8,
                Plan::new(K::Wander, "looking for food").to(g),
                &mut rng,
            );
        }
        if me.inventory.0.load() < capacity
            && let Some(b) = berries
        {
            let near = if b.pos.distance(pos) <= 20.0 {
                1.0
            } else {
                0.8
            };
            let stock = if me.inventory.0.count(ResourceKind::Berries) < 4 {
                0.15 * (1.0 - n.hunger)
            } else if store_low && carried_food < FOOD_STOCK && stage.is_independent() {
                // Filling the common store.
                (0.05 + 0.15 * p.empathy) * (1.0 - n.hunger) * leisure
            } else {
                0.0
            };
            let family = if hungry_child.is_some() && food.is_none() {
                0.2 + 0.3 * p.empathy
            } else {
                0.0
            };
            if n.hunger > 0.15 || stock + family > 0.0 {
                let plan = Plan::new(
                    K::Forage,
                    format!("gathering berries (hunger {:.0}%)", n.hunger * 100.0),
                )
                .at(b.id, b.pos)
                .work(clock.minutes(20));
                consider((n.hunger * 1.1 + stock + family) * near, plan, &mut rng);
            }
        }
        if berries.is_none()
            && food.is_none()
            && n.hunger > 0.4
            && let Some(g) = wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 15.0)
        {
            consider(
                0.1 + n.hunger * 0.6,
                Plan::new(K::Wander, "searching for food").to(g),
                &mut rng,
            );
        }
        if age >= ADULT_AGE
            && food.is_none()
            && n.hunger > 0.4
            && let Some(prey) = index.nearest_animal(pos, HUMAN_PERCEPTION * 1.5, |a| {
                // Animals people keep or are taming are not game.
                a.kind.is_herbivore()
                    && index
                        .animal_info
                        .get(&a.id)
                        .is_none_or(|i| i.tameness() < UNAFRAID)
            })
        {
            let plan = Plan::new(K::Hunt, format!("hunting a {:?}", prey.kind).to_lowercase())
                .at(prey.id, prey.pos);
            consider(n.hunger * 0.8 * (0.6 + p.courage * 0.6), plan, &mut rng);
        }
        // A pen with animals to spare: kill one for meat, keeping the young and the mothers.
        if age >= ADULT_AGE
            && food.is_none()
            && n.hunger > 0.35
            && let Some(prey) = spare_animal(&index, &clock, &nav.0, pos)
        {
            let plan = Plan::new(K::Hunt, "killing an animal from the pen").at(prey.0, prey.1);
            // Below drinking: a thirsty person drinks first.
            consider(0.05 + n.hunger * 0.9, plan, &mut rng);
        }
        if let Some(child) = hungry_child
            && food.is_some()
        {
            let own = rel.children.contains(&child.id);
            let score = 0.4 + child.hunger * 0.6 * (0.5 + p.empathy) + if own { 0.2 } else { 0.0 };
            let plan = Plan::new(
                K::Feed,
                if own {
                    "feeding own child"
                } else {
                    "feeding a hungry child"
                },
            )
            .at(child.id, child.pos)
            .work(clock.minutes(5));
            consider(score, plan, &mut rng);
        }

        // Sharing: a well-stocked adult helps a hungry friend or relative who has nothing.
        if age >= ADULT_AGE
            && me.inventory.0.count(ResourceKind::Berries)
                + me.inventory.0.count(ResourceKind::Meat)
                >= 3
            && n.hunger < 0.5
        {
            let close = |o: &Peer| {
                rel.partner == Some(o.id)
                    || rel.mother == Some(o.id)
                    || rel.father == Some(o.id)
                    || rel.ties.get(&o.id).is_some_and(|t| t.affinity > 0.2)
            };
            let needy = peers
                .iter()
                .filter(|o| {
                    o.id != id
                        && o.age >= 3.0
                        && o.hunger > 0.45
                        && !o.has_food
                        && o.pos.distance(pos) <= 15.0
                        && close(o)
                })
                .max_by(|a, b| a.hunger.total_cmp(&b.hunger).then(b.id.cmp(&a.id)))
                .copied();
            if let Some(o) = needy {
                let plan = Plan::new(K::Feed, "sharing food with someone hungry")
                    .at(o.id, o.pos)
                    .work(clock.minutes(5));
                consider(0.3 + 0.4 * p.empathy + 0.3 * o.hunger, plan, &mut rng);
            }
        }
        // Joining a trusted companion's hunt.
        if age >= ADULT_AGE && n.hunger < 0.8 {
            let lead = peers
                .iter()
                .filter(|o| o.id != id && o.pos.distance(pos) <= HUMAN_PERCEPTION)
                .filter(|o| {
                    rel.ties
                        .get(&o.id)
                        .is_some_and(|t| t.affinity > 0.2 && t.trust > 0.3)
                })
                .find_map(|o| {
                    o.hunting
                        .and_then(|prey| index.animal(prey))
                        .map(|a| (o.id, *a))
                });
            if let Some((_, prey)) = lead {
                let plan = Plan::new(K::Hunt, "joining a companion's hunt").at(prey.id, prey.pos);
                consider((0.25 + 0.3 * p.courage) * leisure, plan, &mut rng);
            }
        }

        // Rest, under a roof when there is one nearby.
        // Home first, then the nearest roof.
        // Children with no home of their own yet go to that of their parents.
        let parents_home = || {
            [rel.mother, rel.father]
                .into_iter()
                .flatten()
                .filter(|_| !stage.is_independent())
                .find_map(|p| peer(p)?.home)
        };
        let home = me.social.0.home.or_else(parents_home).and_then(|h| {
            index
                .structures
                .iter()
                .find(|s| s.id == h && s.shelters() && s.pos.distance(pos) <= HOME_RANGE)
                .filter(|s| nav.0.reachable(pos, s.pos))
        });
        // Someone moving to a new place does not go back to sleep in the old one (M5f).
        let bound = me.social.0.bound_for;
        let shelter = home
            .or_else(|| {
                index.structure_near(pos, 15.0, |s| s.shelters() && nav.0.reachable(pos, s.pos))
            })
            .map(|s| s.pos)
            .filter(|s| bound.is_none_or(|b| s.distance(b) <= NEW_PLACE_RADIUS));
        if !clock.is_daylight() && n.fatigue > 0.25 {
            let plan = match shelter {
                Some(s) if s.distance(pos) > 1.5 => {
                    let spot = sleeping_spot(&terrain.0, s, id);
                    Plan::new(K::Sleep, "night and tired, sleeping in shelter").to(spot)
                }
                _ => Plan::new(K::Sleep, "night and tired"),
            };
            consider(0.5 + n.fatigue, plan, &mut rng);
        } else if n.fatigue > 0.8 {
            consider(n.fatigue, Plan::new(K::Sleep, "exhausted"), &mut rng);
        }

        // Company. A goal about someone (to teach or comfort them) draws them to that person.
        let sought = me
            .social
            .0
            .goal
            .as_ref()
            .and_then(|g| g.target)
            .filter(|t| {
                peers
                    .iter()
                    .any(|o| o.id == *t && o.pos.distance(pos) <= HUMAN_PERCEPTION)
            });
        if n.social > 0.3 || (sought.is_some() && n.social > 0.15) {
            let friend = peers
                .iter()
                .filter(|o| o.id != id && o.age >= 3.0 && o.pos.distance(pos) <= HUMAN_PERCEPTION)
                .max_by(|a, b| {
                    let aff = |o: &Peer| {
                        rel.ties.get(&o.id).map_or(0.0, |t| t.affinity)
                            + if Some(o.id) == sought { 2.0 } else { 0.0 }
                    };
                    aff(a).total_cmp(&aff(b)).then(b.id.cmp(&a.id))
                });
            if let Some(f) = friend {
                let plan = Plan::new(K::Socialise, "wants company")
                    .at(f.id, f.pos)
                    .work(clock.minutes(30));
                consider(
                    n.social * (0.3 + 0.4 * p.sociability) * leisure,
                    plan,
                    &mut rng,
                );
            }
        }

        let kin = |who: EntityId| {
            rel.partner == Some(who)
                || rel.mother == Some(who)
                || rel.father == Some(who)
                || rel.children.contains(&who)
        };
        // Moving to a new place with one's faction (M5f).
        if let Some(to) = me.social.0.bound_for
            && to.distance(pos) > ARRIVED
        {
            consider(
                MOVING_PULL,
                Plan::new(K::Wander, "moving to start a new place").to(to),
                &mut rng,
            );
        }

        // Trading for food (M5e): someone hungry with goods to spare looks for a
        // non-relative carrying food, instead of going to gather it.
        let spare = me.inventory.0.items.iter().any(|(k, n)| {
            !k.is_food() && *k != ResourceKind::Water && (*n > 1 || !k.is_tool()) && *n > 0
        });
        if spare
            && n.hunger > TRADE_HUNGER
            && me.inventory.0.food().is_none()
            && let Some(o) = peers
                .iter()
                .filter(|o| {
                    o.id != id
                        && o.has_food
                        && o.age >= ADULT_AGE
                        && !kin(o.id)
                        && rel.ties.get(&o.id).is_none_or(|t| t.trust >= TRADE_TRUST)
                        && o.pos.distance(pos) <= HUMAN_PERCEPTION
                })
                .min_by(|a, b| {
                    a.pos
                        .distance(pos)
                        .total_cmp(&b.pos.distance(pos))
                        .then(a.id.cmp(&b.id))
                })
        {
            let plan = Plan::new(K::Socialise, "goes to trade for food")
                .at(o.id, o.pos)
                .work(clock.minutes(20));
            consider(n.hunger * TRADE_PULL, plan, &mut rng);
        }

        // Gatherings (M5d). A mourning draws those close to the dead or to the host; a rite
        // draws those who share its belief, or who like the one calling it.
        for g in &called {
            if age < SPEAKING_AGE || g.pos.distance(pos) > GATHERING_RANGE {
                continue;
            }
            let hosting = g.host == id;
            if !hosting && g.attendees.contains(&id) {
                continue;
            }
            let fondness = |who: EntityId| rel.ties.get(&who).map_or(0.0, |t| t.affinity);
            let (pull, why) = if hosting {
                (0.8, "calls people together")
            } else {
                match g.kind {
                    srishti_domain::RitualKind::Mourning => {
                        let close = g
                            .for_whom
                            .is_some_and(|w| kin(w) || fondness(w) > 0.2 || kin(g.host));
                        if close {
                            (0.6, "comes to mourn")
                        } else if fondness(g.host) > 0.2 {
                            (0.3 + 0.3 * fondness(g.host), "comes to mourn with a friend")
                        } else {
                            (0.0, "")
                        }
                    }
                    srishti_domain::RitualKind::Rite => {
                        let held = g
                            .belief
                            .as_ref()
                            .and_then(|b| me.social.0.beliefs.get(b))
                            .map_or(0.0, |b| b.strength);
                        if held > 0.0 {
                            (0.3 + 0.4 * held, "joins the rite")
                        } else if fondness(g.host) > 0.3 {
                            (0.2 + 0.2 * fondness(g.host), "joins a friend's rite")
                        } else {
                            (0.0, "")
                        }
                    }
                }
            };
            if pull <= 0.0 {
                continue;
            }
            let stay = if hosting {
                (g.until - tick) as u32
            } else {
                clock.minutes(RITUAL_MINUTES)
            };
            let mut plan = Plan::new(K::Ritual, why)
                .to(gathering_spot(&terrain.0, g.pos, id, hosting))
                .work(stay);
            plan.target = Some(g.host);
            consider(pull * leisure, plan, &mut rng);
        }

        // Caring for the sick: the kind, and kin, sit with them.
        if age >= ADULT_AGE
            && let Some(o) = peers
                .iter()
                .filter(|o| {
                    o.id != id && o.illness > CARE_ILLNESS && o.pos.distance(pos) <= CARE_RANGE
                })
                .max_by(|a, b| a.illness.total_cmp(&b.illness).then(b.id.cmp(&a.id)))
        {
            let family = if kin(o.id) { 0.2 } else { 0.0 };
            let plan = Plan::new(K::Care, "tends someone who is sick")
                .at(o.id, o.pos)
                .work(clock.minutes(60));
            consider(
                (0.15 + 0.35 * p.empathy + family) * o.illness * leisure,
                plan,
                &mut rng,
            );
        }

        // Courtship and partnership.
        let fertile = |sex: Sex, age: f32| {
            let (lo, hi) = if sex == Sex::Female {
                FERTILE_FEMALE
            } else {
                FERTILE_MALE
            };
            (lo..hi).contains(&age)
        };
        if room_for_births
            && fertile(me.human.sex, age)
            && n.hunger < 0.5
            && n.thirst < 0.5
            && !(me.life.0.pregnancy.is_some())
        {
            let day = u64::from(clock.ticks_per_day);
            let mate = peers
                .iter()
                .filter(|o| {
                    o.id != id && o.sex != me.human.sex && fertile(o.sex, o.age) && !o.pregnant
                })
                .filter(|o| {
                    o.pos.distance(pos)
                        <= if rel.partner == Some(o.id) {
                            30.0
                        } else {
                            HUMAN_PERCEPTION
                        }
                })
                .filter(|o| match rel.partner {
                    Some(partner) => partner == o.id,
                    None => o.partner.is_none(),
                })
                .filter_map(|o| rel.ties.get(&o.id).map(|t| (o, t)))
                .filter(|(o, t)| {
                    t.affinity > if rel.partner == Some(o.id) { 0.2 } else { 0.5 }
                        && tick >= t.last_tick + day
                })
                .max_by(|(a, ta), (b, tb)| {
                    ta.affinity.total_cmp(&tb.affinity).then(b.id.cmp(&a.id))
                });
            if let Some((o, t)) = mate {
                let plan = Plan::new(K::Court, "drawn to a close companion")
                    .at(o.id, o.pos)
                    .work(clock.minutes(30));
                consider((0.35 + 0.3 * t.affinity) * leisure, plan, &mut rng);
            }
        }

        // Idle tendencies.
        let band: Vec<Position> = index
            .humans_within(pos, 25.0)
            .filter(|h| h.id != id)
            .map(|h| h.pos)
            .collect();
        let centre = if band.is_empty() {
            pos
        } else {
            let k = band.len() as f32;
            Position::new(
                band.iter().map(|b| b.x).sum::<f32>() / k,
                band.iter().map(|b| b.y).sum::<f32>() / k,
            )
        };
        let anchor = if centre.distance(pos) > 8.0 {
            centre
        } else {
            pos
        };
        if let Some(g) = wander_target(&terrain.0, &nav.0, &mut rng.0, anchor, 6.0) {
            consider(
                0.1 + 0.15 * p.curiosity,
                Plan::new(K::Wander, "exploring nearby").to(g),
                &mut rng,
            );
        }
        // Making things.
        if age >= 12.0 {
            let ctx = super::craft_ai::Ctx {
                me: id,
                clock: &clock,
                index: &index,
                nav: &nav,
                book: &recipes.0,
                pos,
                inv: &me.inventory.0,
                mind: me.mind,
                personality: p,
                capacity,
                leisure,
                // Those starting a new place build there.
                anchor: bound
                    .filter(|b| b.distance(pos) <= NEW_PLACE_RADIUS)
                    .unwrap_or(centre),
                band: index.humans_within(pos, 35.0).count().max(1),
                goal,
                notes: &me.social.0.notes,
                records: config.0.records,
                leaving: bound.is_some(),
            };
            let mut options = Vec::new();
            super::craft_ai::options(&ctx, &mut options);
            for (score, plan) in options {
                consider(score, plan, &mut rng);
            }
        }
        let rest = clock.minutes(rng.0.random_range(20..60));
        consider(
            0.08 + 0.12 * p.patience,
            Plan::new(K::Idle, "resting").work(rest),
            &mut rng,
        );

        if let Some((_, plan)) = best {
            plan.adopt(tick, &mut me.act, &mut me.loco);
        }
    }
}

/// Each person's own place under a roof, so a household does not pile onto one point.
fn sleeping_spot(
    terrain: &srishti_domain::TerrainGrid,
    shelter: Position,
    who: EntityId,
) -> Position {
    let h = who.0.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let angle = (h % 6283) as f32 / 1000.0;
    let radius = 0.9 + ((h >> 16) % 600) as f32 / 1000.0;
    let spot = Position::new(
        shelter.x + angle.cos() * radius,
        shelter.y + angle.sin() * radius,
    );
    if terrain.walkable(spot.x, spot.y) {
        spot
    } else {
        shelter
    }
}

/// Where an infant sleeps: under the roof its carer sleeps under, between them and the middle
/// of it, or else right where they lie in the open.
fn infant_spot(terrain: &srishti_domain::TerrainGrid, index: &Index, bed: Position) -> Position {
    index
        .structure_near(bed, super::settlement::ROOF, |s| s.shelters())
        .map(|s| Position::new((s.pos.x + bed.x) / 2.0, (s.pos.y + bed.y) / 2.0))
        .filter(|p| terrain.walkable(p.x, p.y))
        .unwrap_or(bed)
}

/// Where someone stands at a gathering: the host at its centre, others in a loose ring.
fn gathering_spot(
    terrain: &srishti_domain::TerrainGrid,
    centre: Position,
    who: EntityId,
    host: bool,
) -> Position {
    if host {
        return centre;
    }
    let h = who.0.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let angle = (h % 6283) as f32 / 1000.0;
    let radius = 1.5 + ((h >> 16) % 1500) as f32 / 1000.0;
    let spot = Position::new(
        centre.x + angle.cos() * radius,
        centre.y + angle.sin() * radius,
    );
    if terrain.walkable(spot.x, spot.y) {
        spot
    } else {
        centre
    }
}

/// An adult from the nearest pen holding at least three, males first, then the oldest.
fn spare_animal(
    index: &Index,
    clock: &Clock,
    nav: &crate::nav::Regions,
    from: Position,
) -> Option<(EntityId, Position)> {
    let pen = index
        .structures
        .iter()
        .filter(|s| s.pen_capacity > 0 && s.penned >= 3 && s.pos.distance(from) <= 30.0)
        .filter(|s| nav.reachable(from, s.pos))
        .min_by(|a, b| {
            a.pos
                .distance(from)
                .total_cmp(&b.pos.distance(from))
                .then(a.id.cmp(&b.id))
        })?;
    index
        .animals
        .iter()
        .filter_map(|a| index.animal_info.get(&a.id).map(|i| (a, i)))
        .filter(|(a, i)| {
            i.pen() == Some(pen.id)
                && nav.reachable(from, a.pos)
                && clock.age_years(i.birth_tick) >= species(a.kind).maturity_years
        })
        .min_by_key(|(a, i)| (i.sex != srishti_domain::Sex::Male, i.birth_tick, a.id))
        .map(|(a, _)| (a.id, a.pos))
}
