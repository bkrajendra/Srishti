//! Social life (M3a): memories and community chronicle formed from history events,
//! daily reputation, role recognition from evidence, and medium-term goals.

use std::collections::{BTreeMap, HashMap};

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{
    EntityId, EventKind, Goal, GoalKind, GoalSource, HistoryEvent, KnowledgeState, MemoryItem,
    MemoryKind, Role, RoleEvidence, Trigger,
};

use super::sorted;
use crate::components::*;

pub const MEMORY_CAPACITY: usize = 24;
pub const CHRONICLE_CAPACITY: usize = 100;
/// Half-life of role behaviour evidence, in days.
pub const EVIDENCE_HALF_LIFE_DAYS: f32 = 60.0;
/// Recognition by someone expires after this many days without renewal.
pub const RECOGNITION_DAYS: f32 = 120.0;
/// A routine goal is reconsidered after this many days.
pub const GOAL_DAYS: f32 = 10.0;

/// Remember something, forgetting the weakest memory when full.
pub fn remember(mem: &mut Memory, item: MemoryItem) {
    mem.0.push(item);
    if mem.0.len() > MEMORY_CAPACITY {
        let weakest = mem
            .0
            .iter()
            .enumerate()
            .min_by(|a, b| {
                a.1.salience
                    .total_cmp(&b.1.salience)
                    .then(a.1.tick.cmp(&b.1.tick))
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        mem.0.remove(weakest);
    }
}

fn item(
    tick: u64,
    kind: MemoryKind,
    about: Option<EntityId>,
    detail: Option<&str>,
    salience: f32,
) -> MemoryItem {
    MemoryItem {
        tick,
        kind,
        about,
        detail: detail.map(str::to_string),
        salience,
    }
}

/// Minimum behaviour (decayed count) before others can see someone in a role.
pub fn role_floor(role: Role) -> f32 {
    match role {
        Role::Gatherer => 60.0,
        Role::Hunter => 8.0,
        Role::Craftsperson => 10.0,
        Role::Builder => 5.0,
        Role::Teacher => 3.0,
        Role::Researcher => 6.0,
        Role::Farmer => 6.0,
        Role::Healer => 3.0,
        Role::RitualLeader => 4.0,
    }
}

type PersonRow = (
    Entity,
    &'static Id,
    &'static Human,
    &'static mut Memory,
    &'static mut Social,
    &'static Mind,
    &'static Relations,
);
type People<'w, 's> = Query<'w, 's, PersonRow, Without<Dead>>;

fn with(
    people: &mut People,
    by_id: &HashMap<EntityId, Entity>,
    id: EntityId,
    f: &mut dyn FnMut(&mut Memory, &mut Social, &Mind),
) {
    if let Some(&e) = by_id.get(&id)
        && let Ok((_, _, _, mut m, mut s, mind, _)) = people.get_mut(e)
    {
        f(&mut m, &mut s, mind);
    }
}

/// End of tick: turn this tick's history events into personal memories, role evidence and
/// the community chronicle. Runs every tick so results do not depend on when the host drains.
pub fn digest_events(
    log: Res<EventLog>,
    mut chronicle: ResMut<Chronicle>,
    mut ponder: ResMut<Ponder>,
    mut settlements: ResMut<Settlements>,
    mut people: People,
) {
    if log.next_seq <= chronicle.cursor {
        return;
    }
    let new: Vec<HistoryEvent> = log
        .pending
        .iter()
        .filter(|e| e.seq >= chronicle.cursor)
        .cloned()
        .collect();
    chronicle.cursor = log.next_seq;
    super::faction::note_wrongs(&new, &mut settlements.0);
    let by_id: HashMap<EntityId, Entity> = people.iter().map(|p| (p.1.0, p.0)).collect();
    let pp = &mut people;
    macro_rules! with {
        ($id:expr, $f:expr) => {
            with(pp, &by_id, $id, &mut $f)
        };
    }
    for ev in &new {
        let t = ev.tick;
        let mut chronicle_it = false;
        match &ev.kind {
            EventKind::WorldCreated { .. }
            | EventKind::KnowledgeLost { .. }
            | EventKind::InterventionModeChanged { .. }
            | EventKind::Intervened { .. }
            | EventKind::SettlementFounded { .. }
            | EventKind::SettlementAbandoned { .. }
            | EventKind::LeadershipProposed { .. }
            | EventKind::LeadershipEnded { .. }
            | EventKind::PriorityChosen { .. }
            | EventKind::AnimalsArrived { .. }
            | EventKind::FieldWentWild { .. }
            | EventKind::Tamed { .. } => chronicle_it = true,
            EventKind::LeaderElected { leader, .. } => {
                // The new leader thinks about what the place should focus on.
                ponder.want(*leader, Trigger::Lead, t);
                chronicle.notable.insert(*leader);
                chronicle_it = true;
            }
            EventKind::Born {
                entity,
                name: Some(_),
                mother,
                father,
                ..
            } => {
                for p in [mother, father].into_iter().flatten() {
                    with!(*p, |m, _, _| remember(
                        m,
                        item(t, MemoryKind::ChildBorn, Some(*entity), None, 0.9)
                    ));
                }
            }
            EventKind::Died {
                entity,
                name: Some(_),
                ..
            } => {
                // Everyone with a bond to the dead remembers the loss.
                let mut mourners = Vec::new();
                for (_, id, _, _, _, _, rel) in pp.iter() {
                    let r = &rel.0;
                    let family = r.mother == Some(*entity)
                        || r.father == Some(*entity)
                        || r.partner == Some(*entity)
                        || r.children.contains(entity);
                    let affinity = r.ties.get(entity).map_or(0.0, |t| t.affinity.max(0.0));
                    let s = 0.4 * affinity + if family { 0.5 } else { 0.0 };
                    if s >= 0.15 {
                        mourners.push((id.0, s.min(1.0)));
                    }
                }
                for (id, s) in mourners {
                    if s >= 0.4 {
                        ponder.want(id, Trigger::Bereaved, t);
                    }
                    with!(id, |m, _, _| remember(
                        m,
                        item(t, MemoryKind::Bereaved, Some(*entity), None, s)
                    ));
                }
                chronicle_it = chronicle.notable.contains(entity);
            }
            EventKind::PairBonded { a, b } => {
                with!(*a, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::Partnered, Some(*b), None, 0.8)
                ));
                with!(*b, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::Partnered, Some(*a), None, 0.8)
                ));
            }
            EventKind::Discovered {
                entity,
                recipe,
                first_in_world,
                ..
            } => {
                let mut teacher = None;
                ponder.want(*entity, Trigger::Discovered, t);
                with!(*entity, |m, s, mind| {
                    remember(
                        m,
                        item(
                            t,
                            MemoryKind::Discovered,
                            None,
                            Some(recipe),
                            if *first_in_world { 0.9 } else { 0.6 },
                        ),
                    );
                    if *first_in_world {
                        s.0.evidence.add(Role::Researcher, 3.0);
                    }
                    teacher = mind.0.get(recipe).and_then(|k| k.taught_by);
                });
                // Teaching is credited when the learner succeeds, not when words were spoken.
                if let Some(teacher) = teacher {
                    with!(teacher, |_, s, _| {
                        s.0.evidence.add(Role::Teacher, 2.0);
                        s.0.evidence.recognise(Role::Teacher, *entity, t);
                    });
                }
                chronicle_it = *first_in_world;
            }
            EventKind::Taught {
                teacher,
                learner,
                recipe,
                ..
            } => {
                with!(*learner, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::WasTaught, Some(*teacher), Some(recipe), 0.4)
                ));
                with!(*teacher, |m, s, _| {
                    remember(
                        m,
                        item(t, MemoryKind::Taught, Some(*learner), Some(recipe), 0.3),
                    );
                    s.0.evidence.add(Role::Teacher, 0.5);
                });
            }
            EventKind::StructureCompleted {
                structure,
                builders,
                ..
            } => {
                for b in builders {
                    with!(*b, |m, s, _| {
                        remember(m, item(t, MemoryKind::Built, None, Some(structure), 0.6));
                        s.0.evidence.add(Role::Builder, 2.0);
                        for other in builders.iter().filter(|o| *o != b) {
                            s.0.evidence.recognise(Role::Builder, *other, t);
                        }
                    });
                }
                chronicle_it = !chronicle.entries.iter().any(|c| {
                    matches!(&c.kind, EventKind::StructureCompleted { structure: s, .. } if s == structure)
                });
            }
            EventKind::Quarrelled { a, b } => {
                ponder.want(*a, Trigger::Quarrel, t);
                ponder.want(*b, Trigger::Quarrel, t);
                with!(*a, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::Quarrel, Some(*b), None, 0.4)
                ));
                with!(*b, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::Quarrel, Some(*a), None, 0.4)
                ));
            }
            EventKind::Hunted {
                hunter, success, ..
            } => {
                let (kind, s) = if *success {
                    (MemoryKind::HuntedWell, 0.3)
                } else {
                    (MemoryKind::Injured, 0.6)
                };
                with!(*hunter, |m, _, _| remember(m, item(t, kind, None, None, s)));
            }
            EventKind::Shared { giver, receiver } => {
                with!(*receiver, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::WasHelped, Some(*giver), None, 0.3)
                ));
            }
            EventKind::Cared { carer, patient } => {
                with!(*patient, |m, _, _| remember(
                    m,
                    item(t, MemoryKind::WasHelped, Some(*carer), None, 0.4)
                ));
            }
            EventKind::BeliefFormed { cause, .. } => {
                chronicle_it = !chronicle.entries.iter().any(
                    |c| matches!(&c.kind, EventKind::BeliefFormed { cause: k, .. } if k == cause),
                );
            }
            EventKind::RitualHeld {
                host,
                ritual,
                belief,
                for_whom,
                attendees,
            } => {
                for who in std::iter::once(host).chain(attendees) {
                    with!(*who, |m, _, _| remember(
                        m,
                        item(
                            t,
                            MemoryKind::Gathered,
                            for_whom.or(Some(*host)),
                            belief.as_deref(),
                            0.5,
                        )
                    ));
                }
                chronicle_it = !attendees.is_empty()
                    && !chronicle.entries.iter().any(|c| {
                        matches!(&c.kind, EventKind::RitualHeld { ritual: k, attendees: a, .. } if k == ritual && !a.is_empty())
                    });
            }
            EventKind::Stole {
                thief, noticed_by, ..
            } => {
                for w in noticed_by {
                    ponder.want(*w, Trigger::Quarrel, t);
                    with!(*w, |m, s, _| {
                        remember(m, item(t, MemoryKind::Robbed, Some(*thief), None, 0.7));
                        // Being robbed teaches that others' stores are theirs (M5d).
                        super::belief::learn_norm(
                            &mut s.0,
                            srishti_domain::Norm::LeaveOthersStores,
                            crate::rules::THEFT_NORM,
                        );
                    });
                }
            }
            EventKind::Fought {
                a,
                b,
                killed,
                witnesses,
                ..
            } => {
                for (me, other) in [(a, b), (b, a)] {
                    ponder.want(*me, Trigger::Quarrel, t);
                    with!(*me, |m, _, _| remember(
                        m,
                        item(t, MemoryKind::Fought, Some(*other), None, 0.7)
                    ));
                }
                if let Some(dead) = killed {
                    for w in witnesses {
                        with!(*w, |m, _, _| remember(
                            m,
                            item(t, MemoryKind::SawKilling, Some(*dead), None, 0.9)
                        ));
                    }
                    let killer = if dead == a { *b } else { *a };
                    chronicle.notable.insert(killer);
                }
                // The first killing in the world, and any killing of someone notable.
                chronicle_it = killed.is_some_and(|d| {
                    chronicle.notable.contains(&d)
                        || !chronicle.entries.iter().any(|c| {
                            matches!(
                                &c.kind,
                                EventKind::Fought {
                                    killed: Some(_),
                                    ..
                                }
                            )
                        })
                });
            }
            EventKind::DroveOff {
                prey, defenders, ..
            } => {
                for d in defenders {
                    with!(*d, |m, _, _| remember(
                        m,
                        item(t, MemoryKind::DroveOff, Some(*prey), None, 0.6)
                    ));
                }
                with!(*prey, |m, _, _| remember(
                    m,
                    item(
                        t,
                        MemoryKind::DroveOff,
                        defenders.first().copied(),
                        None,
                        0.8
                    )
                ));
                chronicle_it = !chronicle
                    .entries
                    .iter()
                    .any(|c| matches!(&c.kind, EventKind::DroveOff { .. }));
            }
            EventKind::Raided { from, target, .. } => {
                // The first raid of one place on another.
                chronicle_it = !chronicle.entries.iter().any(|c| {
                    matches!(&c.kind, EventKind::Raided { from: f, target: g, .. } if f == from && g == target)
                });
            }
            EventKind::WarBegan { .. } | EventKind::PeaceMade { .. } => chronicle_it = true,
            EventKind::RoleRecognised { entity, role, .. } => {
                chronicle_it = !chronicle.entries.iter().any(
                    |c| matches!(&c.kind, EventKind::RoleRecognised { role: r, .. } if r == role),
                );
                chronicle.notable.insert(*entity);
            }
            _ => {}
        }
        if chronicle_it {
            chronicle.entries.push(ev.clone());
            if chronicle.entries.len() > CHRONICLE_CAPACITY {
                // Keep the world's creation; drop the oldest after it.
                chronicle.entries.remove(1);
            }
        }
    }
}

/// Once per simulated day: memories fade, ties not renewed cool, reputation is recomputed,
/// role labels are re-derived from evidence and goals are chosen.
pub fn daily(
    clock: Res<Clock>,
    mut rng: ResMut<SimRng>,
    recipes: Res<Recipes>,
    mut log: ResMut<EventLog>,
    mut ponder: ResMut<Ponder>,
    mut people: Query<
        (
            Entity,
            &Id,
            &Human,
            &Personality,
            &mut Relations,
            &mut Memory,
            &mut Social,
            &Mind,
            &Skills,
        ),
        Without<Dead>,
    >,
) {
    if !clock.tick.is_multiple_of(u64::from(clock.ticks_per_day)) || clock.tick == 0 {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);
    let decay = 0.5f32.powf(1.0 / EVIDENCE_HALF_LIFE_DAYS);
    let expiry = clock.ticks(RECOGNITION_DAYS);

    // Trust others place in each person, weighted by how well they know them.
    let mut trust_in: BTreeMap<EntityId, (f32, f32)> = BTreeMap::new();
    for (_, _, _, _, rel, ..) in people.iter() {
        for (other, t) in &rel.0.ties {
            if t.interactions >= 3 {
                let w = t.interactions.min(20) as f32;
                let e = trust_in.entry(*other).or_default();
                e.0 += t.trust * w;
                e.1 += w;
            }
        }
    }

    // Band means of behaviour, so roles mean "does more of this than most".
    let mut sums: BTreeMap<Role, f32> = BTreeMap::new();
    let mut adults = 0usize;
    for (_, _, h, _, _, _, s, ..) in people.iter() {
        if clock.age_years(h.birth_tick) >= 12.0 {
            adults += 1;
            for r in Role::ALL {
                *sums.entry(r).or_default() += s.0.evidence.behaviour(r) * decay;
            }
        }
    }
    let mean = |r: Role| sums.get(&r).copied().unwrap_or(0.0) / adults.max(1) as f32;
    // Behaviour of the person at the edge of the most active third, per role.
    let mut top_third: BTreeMap<Role, f32> = BTreeMap::new();
    let mut top_half: BTreeMap<Role, f32> = BTreeMap::new();
    for r in Role::ALL {
        let mut v: Vec<f32> = people
            .iter()
            .filter(|p| clock.age_years(p.2.birth_tick) >= 12.0)
            .map(|p| p.6.0.evidence.behaviour(r) * decay)
            .collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let k = v.len().div_ceil(3).max(1);
        top_third.insert(r, v.get(k - 1).copied().unwrap_or(0.0));
        top_half.insert(
            r,
            v.get(v.len().div_ceil(2).max(1) - 1)
                .copied()
                .unwrap_or(0.0),
        );
    }

    for e in sorted(people.iter().map(|p| (p.0, p.1))) {
        let Ok((_, id, human, pers, mut rel, mut mem, mut social, mind, skills)) =
            people.get_mut(e)
        else {
            continue;
        };
        // Memories fade; grief fades slower.
        for m in &mut mem.0 {
            m.salience *= if m.kind == MemoryKind::Bereaved {
                0.995
            } else {
                0.99
            };
        }
        mem.0.retain(|m| m.salience >= 0.05);
        // Ties not renewed for two months cool a little; forgotten acquaintances drop.
        rel.0
            .ties
            .retain(|_, t| t.interactions >= 3 || tick < t.last_tick + 365 * day);
        for t in rel.0.ties.values_mut() {
            if tick > t.last_tick + 60 * day {
                t.affinity *= 0.99;
            }
        }
        cap_ties(&mut rel.0);

        let s = &mut social.0;
        s.reputation = trust_in
            .get(&id.0)
            .map_or(0.0, |(sum, w)| if *w > 0.0 { sum / w } else { 0.0 });
        decay_evidence(&mut s.evidence, decay, tick, expiry);

        // Roles: enough behaviour compared with the band, and recognised by others.
        let age = clock.age_years(human.birth_tick);
        for r in Role::ALL {
            let threshold = role_floor(r).max(1.2 * mean(r));
            let b = s.evidence.behaviour(r);
            let seen = s.evidence.recognisers(r);
            let has = s.roles.contains(&r);
            let leading = b >= top_third.get(&r).copied().unwrap_or(0.0);
            if !has && age >= 12.0 && b >= threshold && leading && seen >= 2 {
                s.roles.push(r);
                s.roles.sort();
                log.record(
                    tick,
                    EventKind::RoleRecognised {
                        entity: id.0,
                        name: human.name.clone(),
                        role: r,
                    },
                );
            } else if has
                && (b < 0.6 * threshold
                    || seen == 0
                    || b < top_half.get(&r).copied().unwrap_or(0.0))
            {
                s.roles.retain(|x| *x != r);
                log.record(
                    tick,
                    EventKind::RoleLost {
                        entity: id.0,
                        name: human.name.clone(),
                        role: r,
                    },
                );
            }
        }

        // Goals.
        if age < 14.0 {
            continue;
        }
        let stale = s.goal.as_ref().is_none_or(|g| {
            let days = (tick - g.since_tick) as f32 / day as f32;
            days >= GOAL_DAYS
                * if g.source == GoalSource::Deliberated {
                    1.0
                } else {
                    0.5
                }
        });
        if !stale {
            continue;
        }
        // A deliberating mind may pick something better; the routine choice stands meanwhile.
        ponder.want(id.0, Trigger::Reconsider, tick);
        let p = pers.0;
        let young_children = rel.0.children.len() as f32;
        let crafts = mind.0.values().filter(|k| k.proven()).count() as f32;
        let can_teach = mind
            .0
            .values()
            .any(|k| k.state >= KnowledgeState::Reproduced);
        let builds = recipes
            .0
            .0
            .iter()
            .any(|r| r.structure.is_some() && mind.0.contains_key(&r.id));
        let weights = [
            (
                GoalKind::ProvideFamily,
                if young_children > 0.0 {
                    0.6 + p.empathy
                } else {
                    0.1
                },
                "has a family to feed",
            ),
            (
                GoalKind::MasterCraft,
                if crafts > 0.0 {
                    0.3 + p.curiosity * 0.5 + p.patience * 0.5
                } else {
                    0.1 * p.curiosity
                },
                "wants to get better at making things",
            ),
            (
                GoalKind::BuildShelter,
                if builds { 0.3 + skills.0.building } else { 0.0 },
                "wants a roof over the band",
            ),
            (
                GoalKind::TeachOthers,
                if can_teach {
                    0.2 + 0.4 * (p.empathy + p.sociability)
                } else {
                    0.0
                },
                "wants to pass on what they know",
            ),
            (
                GoalKind::BeWithPeople,
                0.2 + 0.6 * p.sociability,
                "values company",
            ),
            (
                GoalKind::Explore,
                0.1 + 0.4 * p.curiosity + 0.2 * p.courage,
                "restless and curious",
            ),
        ];
        let total: f32 = weights.iter().map(|w| w.1).sum();
        let mut pick = rng.0.random_range(0.0..total.max(f32::EPSILON));
        let (kind, _, why) = *weights
            .iter()
            .find(|w| {
                pick -= w.1;
                pick <= 0.0
            })
            .unwrap_or(&weights[4]);
        let changed = s.goal.as_ref().is_none_or(|g| g.kind != kind);
        s.goal = Some(Goal {
            kind,
            since_tick: tick,
            source: GoalSource::Routine,
            why: why.to_string(),
            target: None,
        });
        if changed {
            log.record(
                tick,
                EventKind::GoalAdopted {
                    entity: id.0,
                    goal: kind,
                    source: GoalSource::Routine,
                },
            );
        }
    }
}

/// Once per simulated day: finished buildings weather and need repair.
pub fn weather_structures(
    clock: Res<Clock>,
    mut log: ResMut<EventLog>,
    mut q: Query<(&Id, &mut Structure)>,
) {
    if !clock.tick.is_multiple_of(u64::from(clock.ticks_per_day)) {
        return;
    }
    let mut rows: Vec<_> = q.iter_mut().collect();
    rows.sort_by_key(|(id, _)| id.0);
    for (id, mut s) in rows {
        // Fields wear out by neglect instead (see `farming`).
        if !s.0.complete || s.0.crop.is_some() || s.0.condition <= 0.0 {
            continue;
        }
        s.0.condition = (s.0.condition - 1.0 / crate::rules::STRUCTURE_LIFETIME_DAYS).max(0.0);
        if s.0.condition <= 0.0 {
            // Fallen in: what was stored is spoilt, and only part of the materials is
            // worth carrying away.
            let st = &mut s.0;
            for n in st.delivered.values_mut() {
                *n = (*n as f32 * crate::rules::SALVAGE_KEEP).floor() as u32;
            }
            st.delivered.retain(|_, n| *n > 0);
            st.stock.clear();
            log.record(
                clock.tick,
                srishti_domain::EventKind::StructureRuined {
                    entity: id.0,
                    structure: st.kind.clone(),
                },
            );
        }
    }
}

/// Nobody keeps track of more than `MAX_TIES` people (M6a): past that the weakest ties go
/// first, never family. Weakest means least feeling either way, then fewest dealings, then
/// longest unseen, then highest id, so the choice is deterministic.
fn cap_ties(r: &mut srishti_domain::Relations) {
    if r.ties.len() <= crate::rules::MAX_TIES {
        return;
    }
    let family = |id: &EntityId| {
        r.partner == Some(*id)
            || r.mother == Some(*id)
            || r.father == Some(*id)
            || r.children.contains(id)
    };
    let mut weak: Vec<(f32, u32, u64, EntityId)> = r
        .ties
        .iter()
        .filter(|(id, _)| !family(id))
        .map(|(id, t)| {
            (
                t.affinity.abs() + t.trust * 0.5,
                t.interactions,
                t.last_tick,
                *id,
            )
        })
        .collect();
    weak.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(b.3.cmp(&a.3))
    });
    let excess = r.ties.len() - crate::rules::MAX_TIES;
    for (.., id) in weak.into_iter().take(excess) {
        r.ties.remove(&id);
    }
}

fn decay_evidence(ev: &mut RoleEvidence, decay: f32, tick: u64, expiry: u64) {
    for v in ev.behaviour.values_mut() {
        *v *= decay;
    }
    ev.behaviour.retain(|_, v| *v >= 0.01);
    for by in ev.recognised_by.values_mut() {
        by.retain(|_, t| tick < *t + expiry);
    }
    ev.recognised_by.retain(|_, by| !by.is_empty());
}

/// Bonus a goal gives to an activity, before the leisure factor.
pub fn goal_bonus(goal: Option<GoalKind>, kind: srishti_domain::ActivityKind) -> f32 {
    use srishti_domain::ActivityKind as K;
    let Some(g) = goal else { return 0.0 };
    let fits = match g {
        GoalKind::ProvideFamily => {
            matches!(kind, K::Forage | K::Hunt | K::Feed | K::Harvest | K::Tend)
        }
        GoalKind::MasterCraft => matches!(kind, K::Craft | K::Gather),
        GoalKind::BuildShelter => matches!(kind, K::Build | K::Gather),
        GoalKind::TeachOthers | GoalKind::BeWithPeople => matches!(kind, K::Socialise),
        GoalKind::Explore => matches!(kind, K::Wander | K::Hunt),
        GoalKind::HonourBelief => matches!(kind, K::Ritual),
    };
    if fits { 0.12 } else { 0.0 }
}

/// A settlement priority's pull on a follower: smaller than their own goal, and it includes
/// filling the stores when food is the priority.
pub fn priority_bonus(priority: Option<GoalKind>, kind: srishti_domain::ActivityKind) -> f32 {
    use srishti_domain::ActivityKind as K;
    match priority {
        Some(GoalKind::ProvideFamily) if kind == K::Store => 0.08,
        p => goal_bonus(p, kind) * (0.08 / 0.12),
    }
}

#[cfg(test)]
mod tie_cap_tests {
    use super::*;

    #[test]
    fn ties_beyond_the_cap_drop_the_weakest_and_keep_family() {
        let mut r = srishti_domain::Relations {
            mother: Some(EntityId(0)),
            ..Default::default()
        };
        let cap = crate::rules::MAX_TIES as u64;
        for k in 0..cap + 20 {
            r.ties.insert(
                EntityId(k),
                srishti_domain::Tie {
                    affinity: if k == 0 { 0.0 } else { k as f32 / 1000.0 },
                    trust: 0.0,
                    ..srishti_domain::Tie::new(0)
                },
            );
        }
        cap_ties(&mut r);
        assert_eq!(r.ties.len(), crate::rules::MAX_TIES);
        assert!(r.ties.contains_key(&EntityId(0)), "the mother stays");
        assert!(!r.ties.contains_key(&EntityId(1)));
        assert!(!r.ties.contains_key(&EntityId(20)));
        assert!(r.ties.contains_key(&EntityId(21)));
    }
}
