//! Beliefs, rituals and norms (M5d).
//!
//! A belief is a named explanation a person gives to a hardship they keep living through:
//! hunger in dry times, sickness, a death, a predator's attack. It forms in one head, grows
//! while the hardship lasts, fades when it does not, and spreads in conversation (see
//! `act::socialise`). Strong believers call rites; the bereaved call mournings. Gatherings
//! live on the host's social state, so they survive a save and restore with the person;
//! memories of them are made from the `RitualHeld` event in `social::digest_events`.

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{
    Belief, Cause, EntityId, EventKind, Gathering, MemoryKind, Norm, Position, RitualKind,
};

use super::sorted;
use crate::components::*;
use crate::rules::*;

type Row = (
    Entity,
    &'static Id,
    &'static Pos,
    &'static Human,
    &'static Personality,
    &'static Needs,
    &'static Vitals,
    &'static Inventory,
    &'static mut Relations,
    &'static mut Memory,
    &'static mut Social,
);

/// Hardships a person is living through now.
fn pressures(
    drought: bool,
    needs: &srishti_domain::Needs,
    ill: bool,
    kin_ill: bool,
    mem: &Memory,
    since: u64,
) -> Vec<Cause> {
    let mut out = Vec::new();
    if (drought && needs.hunger.max(needs.thirst) > 0.4) || needs.hunger > HARDSHIP_HUNGER {
        out.push(Cause::Drought);
    }
    if ill || kin_ill {
        out.push(Cause::Sickness);
    }
    let recent = |k: MemoryKind| mem.0.iter().any(|m| m.kind == k && m.tick >= since);
    if recent(MemoryKind::Bereaved) {
        out.push(Cause::Death);
    }
    if recent(MemoryKind::Injured) {
        out.push(Cause::Predator);
    }
    out
}

/// Name of the belief this person holds about `cause`, if any.
pub fn held(social: &srishti_domain::SocialState, cause: Cause) -> Option<&str> {
    social
        .beliefs
        .iter()
        .find(|(_, b)| b.cause == cause)
        .map(|(n, _)| n.as_str())
}

/// Take in a belief told by someone else: strengthen it if already held, adopt it if the
/// listener has no explanation of that hardship yet, ignore it if they hold a rival one.
pub fn hear_belief(
    social: &mut srishti_domain::SocialState,
    name: &str,
    cause: Cause,
    amount: f32,
    tick: u64,
) -> bool {
    if let Some(b) = social.beliefs.get_mut(name) {
        b.strength = (b.strength + amount).min(1.0);
        return false;
    }
    if held(social, cause).is_some() || amount < 0.01 {
        return false;
    }
    social.beliefs.insert(
        name.to_string(),
        Belief {
            cause,
            strength: amount,
            since_tick: tick,
        },
    );
    true
}

/// Strengthen a norm by `by`.
pub fn learn_norm(social: &mut srishti_domain::SocialState, norm: Norm, by: f32) {
    let v = social.norms.entry(norm).or_insert(0.0);
    *v = (*v + by).clamp(0.0, 1.0);
}

pub fn norm(social: &srishti_domain::SocialState, norm: Norm) -> f32 {
    social.norms.get(&norm).copied().unwrap_or(0.0)
}

/// Each tick: close finished gatherings. Once a day per person: beliefs form, grow and fade;
/// mournings and rites are called; hoarding beside hungry kin is noticed.
#[allow(clippy::too_many_arguments)]
pub fn daily(
    clock: Res<Clock>,
    weather: Res<Weather>,
    mut rng: ResMut<SimRng>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    mut people: Query<Row, Without<Dead>>,
) {
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);
    let drought = tick < weather.0.drought_until_tick;
    let order = sorted(people.iter().map(|p| (p.0, p.1)));

    // Close gatherings that have run their time.
    for &e in &order {
        let Ok((_, id, _, _, _, _, _, _, _, _, mut social)) = people.get_mut(e) else {
            continue;
        };
        let Some(g) = social.0.hosting.as_ref() else {
            continue;
        };
        if tick < g.until_tick {
            continue;
        }
        let g = social.0.hosting.take().expect("checked above");
        if let Some(b) = g.belief.as_ref()
            && let Some(belief) = social.0.beliefs.get_mut(b)
        {
            belief.strength = (belief.strength + RITUAL_BELIEF_GAIN).min(1.0);
        }
        log.record(
            tick,
            EventKind::RitualHeld {
                host: id.0,
                ritual: g.kind,
                belief: g.belief,
                for_whom: g.for_whom,
                attendees: g.attendees,
            },
        );
    }

    // What everyone can see of everyone else.
    struct Seen {
        id: EntityId,
        pos: Position,
        ill: bool,
        hunger: f32,
        hosting: Option<Position>,
        leads_rites: bool,
    }
    let seen: Vec<Seen> = people
        .iter()
        .map(|p| Seen {
            id: p.1.0,
            pos: p.2.0,
            ill: p.6.0.illness > 0.0,
            hunger: p.5.0.hunger,
            hosting: p.10.0.hosting.as_ref().map(|g| g.pos),
            leads_rites: p.10.0.roles.contains(&srishti_domain::Role::RitualLeader),
        })
        .collect();
    let find = |id: EntityId| seen.iter().find(|s| s.id == id);
    let gathering_near = |pos: Position| {
        seen.iter()
            .filter_map(|s| s.hosting)
            .any(|g| g.distance(pos) <= GATHERING_RANGE)
    };
    // (who broke it, norm, who saw it): trust is adjusted after the loop.
    let mut breaches: Vec<(EntityId, Norm, Vec<EntityId>)> = Vec::new();
    let mut called: Vec<Position> = Vec::new();

    for &e in &order {
        let Ok((_, id, pos, human, pers, needs, vitals, inv, rel, mem, mut social)) =
            people.get_mut(e)
        else {
            continue;
        };
        // Beliefs once a day; gatherings at a daytime slot, so no rite is called while
        // everyone sleeps.
        let (daily, daytime) = (clock.daily_for(id.0), clock.daytime_for(id.0));
        if !(daily || daytime) || clock.age_years(human.birth_tick) < BELIEF_AGE {
            continue;
        }
        let (id, pos) = (id.0, pos.0);
        let kin: Vec<EntityId> = rel
            .0
            .partner
            .into_iter()
            .chain(rel.0.mother)
            .chain(rel.0.father)
            .chain(rel.0.children.iter().copied())
            .collect();
        let kin_ill = kin.iter().any(|k| find(*k).is_some_and(|s| s.ill));
        let since = tick.saturating_sub(PRESSURE_DAYS * day);
        let now = pressures(
            drought,
            &needs.0,
            vitals.0.illness > 0.0,
            kin_ill,
            &mem,
            since,
        );
        let s = &mut social.0;

        if daily {
            // Beliefs grow under their hardship and fade without it.
            for b in s.beliefs.values_mut() {
                if now.contains(&b.cause) {
                    b.strength = (b.strength + BELIEF_GROWTH).min(1.0);
                } else {
                    b.strength *= BELIEF_DECAY;
                }
            }
            s.beliefs.retain(|_, b| b.strength >= BELIEF_FORGET);
            // An unexplained hardship may get an explanation; the curious and the fearful
            // reach for one sooner.
            let p = pers.0;
            let readiness = f64::from((p.curiosity + (1.0 - p.courage)) / 2.0);
            for &cause in &now {
                if held(s, cause).is_some() || s.beliefs.len() >= MAX_BELIEFS {
                    continue;
                }
                if rng.0.random_bool((BELIEF_FORM_CHANCE * readiness).min(1.0)) {
                    let mut name = crate::language::coin(&mut rng.0);
                    if let Some(first) = name.get_mut(0..1) {
                        first.make_ascii_uppercase();
                    }
                    s.beliefs.insert(
                        name.clone(),
                        Belief {
                            cause,
                            strength: BELIEF_FORMED,
                            since_tick: tick,
                        },
                    );
                    log.record(
                        tick,
                        EventKind::BeliefFormed {
                            entity: id,
                            name,
                            cause,
                        },
                    );
                }
            }
        }

        // Gatherings. One at a time within reach of each other.
        if daytime
            && s.hosting.is_none()
            && !gathering_near(pos)
            && !called.iter().any(|c| c.distance(pos) <= GATHERING_RANGE)
        {
            let mourned = |who: EntityId| {
                mem.0
                    .iter()
                    .any(|m| m.kind == MemoryKind::Gathered && m.about == Some(who))
            };
            let grief = mem
                .0
                .iter()
                .filter(|m| m.kind == MemoryKind::Bereaved && m.tick >= since)
                .filter_map(|m| m.about)
                .find(|who| !mourned(*who));
            let rite = s
                .beliefs
                .iter()
                .filter(|(_, b)| b.strength >= RITE_STRENGTH && now.contains(&b.cause))
                .max_by(|a, b| a.1.strength.total_cmp(&b.1.strength).then(b.0.cmp(a.0)))
                .map(|(n, _)| n.clone())
                // Once someone is known for leading rites, others leave it to them.
                .filter(|_| {
                    s.roles.contains(&srishti_domain::Role::RitualLeader)
                        || !seen.iter().any(|o| {
                            o.leads_rites && o.id != id && o.pos.distance(pos) <= GATHERING_RANGE
                        })
                })
                .filter(|_| {
                    !mem.0.iter().any(|m| {
                        m.kind == MemoryKind::Gathered
                            && m.about == Some(id)
                            && tick < m.tick + RITE_EVERY_DAYS * day
                    })
                });
            let gathering = if let Some(who) = grief {
                Some(Gathering {
                    kind: RitualKind::Mourning,
                    pos,
                    start_tick: tick,
                    until_tick: tick + u64::from(clock.minutes(GATHERING_MINUTES)),
                    belief: held(s, Cause::Death).map(str::to_string),
                    for_whom: Some(who),
                    attendees: Vec::new(),
                })
            } else {
                rite.map(|name| Gathering {
                    kind: RitualKind::Rite,
                    pos,
                    start_tick: tick,
                    until_tick: tick + u64::from(clock.minutes(GATHERING_MINUTES)),
                    belief: Some(name),
                    for_whom: None,
                    attendees: Vec::new(),
                })
            };
            if let Some(g) = gathering {
                called.push(pos);
                s.hosting = Some(g);
            }
        }

        // Keeping food from hungry kin, in front of people who expect sharing.
        let food: u32 = inv
            .0
            .items
            .iter()
            .filter(|(k, _)| k.is_food())
            .map(|(_, n)| *n)
            .sum();
        if daily
            && food >= HOARD_FOOD
            && kin.iter().any(|k| {
                find(*k).is_some_and(|o| o.hunger > HUNGRY_KIN && o.pos.distance(pos) <= 10.0)
            })
        {
            let near: Vec<EntityId> = seen
                .iter()
                .filter(|o| o.id != id && o.pos.distance(pos) <= 10.0)
                .map(|o| o.id)
                .collect();
            breaches.push((id, Norm::ShareWithKin, near));
        }
    }

    // A breach costs trust with those who hold the norm, in proportion to how firmly.
    let mut noticed: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
    for (who, n, near) in &breaches {
        for &w in near {
            let Some(e) = people.iter().find(|p| p.1.0 == w).map(|p| p.0) else {
                continue;
            };
            let Ok((_, _, _, _, _, _, _, _, mut rel, _, social)) = people.get_mut(e) else {
                continue;
            };
            let strength = norm(&social.0, *n);
            if strength < NORM_NOTICE {
                continue;
            }
            if let Some(t) = rel.0.ties.get_mut(who) {
                t.trust = (t.trust - NORM_TRUST * strength).max(0.0);
                t.affinity = (t.affinity - NORM_TRUST * strength).max(-1.0);
            }
            noticed.entry(*who).or_default().push(w);
        }
    }
    for (who, seen_by) in noticed {
        // A case for their settlement's office to hear (M5g).
        if let Some(s) = settlements
            .0
            .iter_mut()
            .find(|s| s.active() && s.residents.contains(&who))
        {
            s.cases.push(srishti_domain::Case {
                accused: who,
                norm: Norm::ShareWithKin,
                tick,
                home: None,
                amount: 0,
            });
        }
        log.record(
            tick,
            EventKind::NormBroken {
                entity: who,
                norm: Norm::ShareWithKin,
                seen_by,
            },
        );
    }
}
