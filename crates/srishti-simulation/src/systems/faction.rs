//! Factions, fission and relations between settlements (M5f, spec 13.3 and 14.2). Once a
//! day, after governance: each settlement's adults are grouped by mutual trust; when two
//! groups are at odds and the place is crowded (or they are badly at odds), the smaller group
//! leaves with its children for a spot with water and food, and builds anew there. Between
//! settlements, residents' trust in each other's people, their trades and their pairings set
//! how the places stand. Nothing is scripted beyond these thresholds.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use srishti_domain::{
    EntityId, EventKind, Faction, Position, Relation, ResourceKind, Settlement, Stance,
};

use super::settlement::is_stocktake;
use crate::components::*;
use crate::rules::*;

/// Count an exchange between people whose homes are in two different settlements.
pub fn count_trade(settlements: &mut [Settlement], home_a: EntityId, home_b: EntityId) {
    let of = |h: EntityId| {
        settlements
            .iter()
            .find(|s| s.active() && s.structures.contains(&h))
            .map(|s| s.id)
    };
    let (Some(a), Some(b)) = (of(home_a), of(home_b)) else {
        return;
    };
    if a == b {
        return;
    }
    for (from, to) in [(a, b), (b, a)] {
        if let Some(s) = settlements.iter_mut().find(|s| s.id == from) {
            relation(s, to).trades += 1;
        }
    }
}

fn relation(s: &mut Settlement, other: u32) -> &mut Relation {
    let i = match s.relations.iter().position(|r| r.other == other) {
        Some(i) => i,
        None => {
            s.relations.push(Relation {
                other,
                trust: STRANGER_TRUST,
                trades: 0,
                marriages: 0,
                stance: Stance::Neutral,
            });
            s.relations.len() - 1
        }
    };
    &mut s.relations[i]
}

/// How two places stand, from trust and dealings.
pub fn stance(trust: f32, trades: u32, marriages: u32) -> Stance {
    if trust < HOSTILE_TRUST {
        Stance::Hostile
    } else if trust < WARY_TRUST {
        Stance::Wary
    } else if trust >= ALLY_TRUST && trades + ALLY_MARRIAGE_WEIGHT * marriages >= ALLY_DEALINGS {
        Stance::Allied
    } else if trust >= FRIENDLY_TRUST {
        Stance::Friendly
    } else {
        Stance::Neutral
    }
}

/// The stance after `prev`, moving only when trust is clear of the threshold by a margin, so
/// places do not flip back and forth as people come and go.
pub fn next_stance(prev: Stance, trust: f32, trades: u32, marriages: u32) -> Stance {
    let now = stance(trust, trades, marriages);
    let sure = if now > prev {
        stance(trust - STANCE_MARGIN, trades, marriages) >= now
    } else {
        stance(trust + STANCE_MARGIN, trades, marriages) <= now
    };
    if now == prev || sure { now } else { prev }
}

/// Groups of people linked by ties trusted both ways at `min` or more; groups of at least
/// `size`, largest first.
pub fn factions(
    people: &[EntityId],
    trust: &dyn Fn(EntityId, EntityId) -> Option<f32>,
    min: f32,
    size: usize,
) -> Vec<Faction> {
    let index: BTreeMap<EntityId, usize> =
        people.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let mut parent: Vec<usize> = (0..people.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for (i, a) in people.iter().enumerate() {
        for b in &people[i + 1..] {
            let both =
                trust(*a, *b).is_some_and(|t| t >= min) && trust(*b, *a).is_some_and(|t| t >= min);
            if both {
                let (ra, rb) = (root(&mut parent, i), root(&mut parent, index[b]));
                if ra != rb {
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<EntityId>> = BTreeMap::new();
    for (i, p) in people.iter().enumerate() {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(*p);
    }
    let mut out: Vec<Faction> = groups
        .into_values()
        .filter(|g| g.len() >= size)
        .map(|members| {
            let trusted = |m: EntityId| -> f32 {
                members
                    .iter()
                    .filter(|o| **o != m)
                    .filter_map(|o| trust(*o, m))
                    .sum()
            };
            let head = *members
                .iter()
                .max_by(|a, b| trusted(**a).total_cmp(&trusted(**b)).then(b.cmp(a)))
                .expect("non-empty");
            let pairs: Vec<f32> = members
                .iter()
                .flat_map(|a| {
                    members
                        .iter()
                        .filter(move |b| *b != a)
                        .map(move |b| (*a, *b))
                })
                .filter_map(|(a, b)| trust(a, b))
                .collect();
            let cohesion = pairs.iter().sum::<f32>() / pairs.len().max(1) as f32;
            Faction {
                members,
                head,
                cohesion: (cohesion * 1000.0).round() / 1000.0,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then(a.head.cmp(&b.head))
    });
    out
}

/// A walkable place by water with berries about, far enough from `from` and from every
/// other settlement, that can be walked to.
fn new_place(
    index: &Index,
    nav: &crate::nav::Regions,
    from: Position,
    others: &[Position],
) -> Option<Position> {
    let mut best: Option<(usize, f32, Position)> = None;
    for w in index
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Water)
    {
        let d = w.pos.distance(from);
        if !(SPLIT_MIN_DISTANCE..=SPLIT_MAX_DISTANCE).contains(&d)
            || others
                .iter()
                .any(|o| o.distance(w.pos) < SPLIT_MIN_DISTANCE)
        {
            continue;
        }
        let bushes: Vec<&SeenResource> = index
            .resources
            .iter()
            .filter(|r| r.kind == ResourceKind::Berries && r.pos.distance(w.pos) <= 20.0)
            .collect();
        if bushes.len() < SPLIT_MIN_BUSHES {
            continue;
        }
        // Stand among the bushes nearest the water: always on land.
        let Some(spot) = bushes
            .iter()
            .min_by(|a, b| {
                a.pos
                    .distance(w.pos)
                    .total_cmp(&b.pos.distance(w.pos))
                    .then(a.id.cmp(&b.id))
            })
            .map(|b| b.pos)
        else {
            continue;
        };
        if !nav.reachable(from, spot) {
            continue;
        }
        let better = best
            .as_ref()
            .is_none_or(|(n, bd, _)| bushes.len() > *n || (bushes.len() == *n && d < *bd));
        if better {
            best = Some((bushes.len(), d, spot));
        }
    }
    best.map(|b| b.2)
}

type Row = (
    &'static Id,
    &'static Pos,
    &'static Human,
    &'static Relations,
    &'static mut Social,
);

#[allow(clippy::too_many_arguments)]
pub fn daily(
    clock: Res<Clock>,
    index: Res<Index>,
    nav: Res<Nav>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    buildings: Query<(&Id, &Structure)>,
    mut people: Query<Row, Without<Dead>>,
) {
    if !is_stocktake(&clock) {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);

    // Those who have reached their new place stop heading there.
    for (_, pos, _, _, mut s) in &mut people {
        if s.0.bound_for.is_some_and(|b| b.distance(pos.0) <= ARRIVED) {
            s.0.bound_for = None;
        }
    }

    let ages: BTreeMap<EntityId, f32> = people
        .iter()
        .map(|(id, _, h, ..)| (id.0, clock.age_years(h.birth_tick)))
        .collect();
    let ties: BTreeMap<EntityId, BTreeMap<EntityId, f32>> = people
        .iter()
        .map(|(id, _, _, r, _)| (id.0, r.0.ties.iter().map(|(o, t)| (*o, t.trust)).collect()))
        .collect();
    let partners: BTreeMap<EntityId, EntityId> = people
        .iter()
        .filter_map(|(id, _, _, r, _)| r.0.partner.map(|p| (id.0, p)))
        .collect();
    let children: BTreeMap<EntityId, Vec<EntityId>> = people
        .iter()
        .map(|(id, _, _, r, _)| (id.0, r.0.children.clone()))
        .collect();
    let trust = |a: EntityId, b: EntityId| ties.get(&a).and_then(|t| t.get(&b)).copied();
    let beds: BTreeMap<EntityId, u32> = buildings
        .iter()
        .filter(|(_, s)| s.0.complete && s.0.capacity > 0)
        .map(|(id, s)| (id.0, s.0.capacity))
        .collect();

    // Factions.
    for s in settlements.0.iter_mut().filter(|s| s.active()) {
        let adults: Vec<EntityId> = s
            .residents
            .iter()
            .copied()
            .filter(|r| ages.get(r).is_some_and(|a| *a >= ADULT_AGE))
            .collect();
        s.factions = factions(&adults, &trust, FACTION_TRUST, FACTION_MIN);
    }

    // Relations between places.
    let active: Vec<(u32, String, BTreeSet<EntityId>)> = settlements
        .0
        .iter()
        .filter(|s| s.active() && !s.residents.is_empty())
        .map(|s| (s.id, s.name.clone(), s.residents.iter().copied().collect()))
        .collect();
    let mut changes = Vec::new();
    for (a, a_name, ra) in &active {
        for (b, b_name, rb) in &active {
            if a == b {
                continue;
            }
            let known: Vec<f32> = ra
                .iter()
                .flat_map(|x| rb.iter().filter_map(move |y| trust(*x, *y)))
                .collect();
            let fresh = (!known.is_empty()).then(|| known.iter().sum::<f32>() / known.len() as f32);
            let marriages = ra
                .iter()
                .filter(|x| partners.get(x).is_some_and(|p| rb.contains(p)))
                .count() as u32;
            let Some(s) = settlements.0.iter_mut().find(|s| s.id == *a) else {
                continue;
            };
            let r = relation(s, *b);
            // Opinion of a whole place moves slowly; with nobody known over there just now,
            // the last view stands.
            if let Some(t) = fresh {
                let t = r.trust + (t - r.trust) * RELATION_SMOOTHING;
                r.trust = (t * 1000.0).round() / 1000.0;
            }
            // Pairings across the two: the most seen at once, so couples moving between
            // the places do not make the count flicker.
            r.marriages = r.marriages.max(marriages);
            let now = next_stance(r.stance, r.trust, r.trades, r.marriages);
            if now != r.stance {
                r.stance = now;
                // Each pair is told once, from the lower id's side.
                if a < b {
                    changes.push((*a, *b, a_name.clone(), b_name.clone(), now));
                }
            }
        }
    }
    for (a, b, a_name, b_name, stance) in changes {
        log.record(
            tick,
            EventKind::StanceChanged {
                a,
                b,
                a_name,
                b_name,
                stance,
            },
        );
    }
    // Forget relations with abandoned places (one briefly empty at a stocktake keeps them).
    let live: BTreeSet<u32> = settlements
        .0
        .iter()
        .filter(|s| s.active())
        .map(|s| s.id)
        .collect();
    for s in settlements.0.iter_mut() {
        s.relations.retain(|r| live.contains(&r.other));
    }

    // Fission: the smaller of two groups at odds leaves.
    let centres: Vec<Position> = settlements
        .0
        .iter()
        .filter(|s| s.active())
        .map(|s| s.center)
        .collect();
    let mut leaving: Vec<(Vec<EntityId>, Position)> = Vec::new();
    for s in settlements.0.iter_mut().filter(|s| s.active()) {
        if s.factions.len() < 2
            || s.last_split_tick
                .is_some_and(|t| tick < t + SPLIT_COOLDOWN_DAYS * day)
        {
            continue;
        }
        let (big, small) = (&s.factions[0], &s.factions[1]);
        let across: Vec<f32> = big
            .members
            .iter()
            .flat_map(|x| small.members.iter().map(move |y| (*x, *y)))
            .flat_map(|(x, y)| [trust(x, y), trust(y, x)])
            .map(|t| t.unwrap_or(STRANGER_TRUST))
            .collect();
        let rift = across.iter().sum::<f32>() / across.len().max(1) as f32;
        let bed_count: u32 = s.structures.iter().filter_map(|b| beds.get(b)).sum();
        let crowded = s.residents.len() as u32 > bed_count;
        let reason = if rift < BITTER_RIFT {
            "the two groups no longer trust each other"
        } else if rift < SPLIT_RIFT && crowded {
            "too many people for the homes, and two groups at odds"
        } else {
            continue;
        };
        let Some(to) = new_place(&index, &nav.0, s.center, &centres) else {
            continue;
        };
        let mut members = small.members.clone();
        // Young children go with a parent who leaves.
        for m in &small.members {
            for c in children.get(m).into_iter().flatten() {
                if ages.get(c).is_some_and(|a| *a < ADULT_AGE) && !members.contains(c) {
                    members.push(*c);
                }
            }
        }
        members.sort();
        s.residents.retain(|r| !members.contains(r));
        s.last_split_tick = Some(tick);
        log.record(
            tick,
            EventKind::FactionLeft {
                settlement: s.id,
                name: s.name.clone(),
                members: members.clone(),
                head: small.head,
                x: to.x,
                y: to.y,
                reason: reason.into(),
            },
        );
        s.factions.remove(1);
        leaving.push((members, to));
    }
    for (members, to) in leaving {
        for (id, _, _, _, mut s) in &mut people {
            if members.contains(&id.0) {
                s.0.home = None;
                s.0.nights_away = 0;
                s.0.bound_for = Some(to);
            }
        }
    }
}
