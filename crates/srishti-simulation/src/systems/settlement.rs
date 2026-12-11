//! Homes, shared stores and emergent settlements (M4a, spec 13.3). Once a night, at 2 AM,
//! people who sleep under a roof take it as home; stored food spoils a little; and groups of
//! finished buildings that people live in are recognised as settlements. Settlements are
//! labels on these facts: nothing is spawned for them.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{ActivityKind as K, EntityId, EventKind, Position, ResourceKind, Settlement};

use crate::components::*;
use crate::rules::*;

/// Buildings closer than this belong to the same place.
pub const LINK: f32 = 16.0;
/// A settlement needs this many finished shelters...
pub const MIN_HOMES: usize = 2;
/// ...and this many people who live in them to be recognised...
pub const MIN_RESIDENTS: usize = 5;
/// ...and keep at least this many to stay recognised.
pub const KEEP_RESIDENTS: usize = 2;
/// Nights under another roof before someone moves home.
pub const MOVE_AFTER: u16 = 3;
/// Nights away before a person gives up a home.
pub const NIGHTS_AWAY: u16 = 10;
/// Days a settlement may fall short of the conditions before it counts as abandoned.
pub const QUIET_DAYS: u32 = 30;
/// Distance at which a sleeper counts as under a roof.
pub const ROOF: f32 = 2.5;
/// Abandoned settlements kept in the record.
const KEEP_ABANDONED: usize = 64;

const SUFFIX: &[&str] = &["pur", "gaon", "pada", "vali", "kot", "khed", "ghar", "wadi"];
const SYLLABLES: &[&str] = &[
    "Ama", "Bhi", "Chan", "Dev", "Gan", "Har", "Ila", "Jai", "Kan", "Lak", "Man", "Nan", "Pal",
    "Ram", "Sar", "Tal", "Uma", "Van", "Yam", "Kal",
];

/// The tick each day when homes and settlements are taken stock of.
pub fn is_stocktake(clock: &Clock) -> bool {
    let tpd = u64::from(clock.ticks_per_day);
    clock.tick > 0 && clock.tick % tpd == tpd / 12
}

fn new_name(rng: &mut SimRng, used: &BTreeSet<String>) -> String {
    for attempt in 0.. {
        let mut name = SYLLABLES[rng.0.random_range(0..SYLLABLES.len())].to_string();
        if attempt >= 20 {
            name.push_str(&SYLLABLES[rng.0.random_range(0..SYLLABLES.len())].to_lowercase());
        }
        name.push_str(SUFFIX[rng.0.random_range(0..SUFFIX.len())]);
        if !used.contains(&name) {
            return name;
        }
    }
    unreachable!()
}

struct Cluster {
    structures: Vec<(EntityId, Position)>,
    homes: usize,
    residents: Vec<EntityId>,
    food: u32,
}

pub fn stocktake(
    clock: Res<Clock>,
    mut rng: ResMut<SimRng>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    mut buildings: Query<(&Id, &Pos, &mut Structure)>,
    mut people: Query<(&Id, &Pos, &Activity, &mut Social), (With<Human>, Without<Dead>)>,
) {
    if !is_stocktake(&clock) {
        return;
    }
    let tick = clock.tick;

    // Stores spoil a little each day.
    for (_, _, mut st) in &mut buildings {
        if st.0.stock.is_empty() {
            continue;
        }
        // Fired pots keep food longer.
        let pots = st.0.stock.get(&ResourceKind::Pot).copied().unwrap_or(0);
        let kept = (1.0 - crate::rules::POT_SPOIL_CUT * pots as f32).max(0.2);
        for (k, n) in st.0.stock.iter_mut() {
            let rate = kept
                * match k {
                    ResourceKind::Meat => STORE_SPOIL_MEAT,
                    ResourceKind::Berries => STORE_SPOIL_BERRIES,
                    _ => 0.0,
                };
            *n -= ((*n as f32 * rate).ceil() as u32).min(*n);
        }
        st.0.stock.retain(|_, n| *n > 0);
    }

    // Finished shelters in repair, and finished stores.
    let mut standing: Vec<(EntityId, Position, bool, u32)> = buildings
        .iter()
        .filter(|(_, _, s)| s.0.complete && s.0.condition > 0.0)
        .filter(|(_, _, s)| {
            s.0.store_capacity > 0 || (s.0.capacity > 0 && s.0.condition >= SHELTER_MIN_CONDITION)
        })
        .map(|(id, p, s)| (id.0, p.0, s.0.capacity > 0, s.0.stored_food()))
        .collect();
    standing.sort_unstable_by_key(|b| b.0);

    // Homes: where people actually sleep.
    let roofs: Vec<(EntityId, Position)> = standing
        .iter()
        .filter(|b| b.2)
        .map(|b| (b.0, b.1))
        .collect();
    let mut home_of: BTreeMap<EntityId, EntityId> = BTreeMap::new();
    // Nobody makes a home in a place that sent them away (M5g).
    let barred: BTreeMap<EntityId, Vec<EntityId>> = settlements
        .0
        .iter()
        .filter(|s| s.active() && !s.exiled.is_empty())
        .flat_map(|s| s.structures.iter().map(|b| (*b, s.exiled.clone())))
        .collect();
    for (id, pos, act, mut social) in &mut people {
        let s = &mut social.0;
        let under = (act.0.kind == K::Sleep)
            .then(|| {
                roofs
                    .iter()
                    .filter(|r| r.1.distance(pos.0) <= ROOF)
                    .min_by(|a, b| a.1.distance(pos.0).total_cmp(&b.1.distance(pos.0)))
            })
            .flatten()
            // Someone on their way to a new place does not settle back in the old one (M5f).
            .filter(|r| {
                s.bound_for
                    .is_none_or(|b| r.1.distance(b) <= crate::rules::NEW_PLACE_RADIUS)
            })
            .filter(|r| barred.get(&r.0).is_none_or(|x| !x.contains(&id.0)));
        match under {
            Some(r) if s.home.is_none_or(|h| h == r.0) => {
                s.home = Some(r.0);
                s.nights_away = 0;
            }
            Some(r) => {
                // Sleeping under someone else's roof; move only if it keeps happening.
                s.nights_away = s.nights_away.saturating_add(1);
                if s.nights_away >= MOVE_AFTER || !roofs.iter().any(|x| Some(x.0) == s.home) {
                    s.home = Some(r.0);
                    s.nights_away = 0;
                }
            }
            None => {
                s.nights_away = s.nights_away.saturating_add(1);
                let gone = s.home.is_some_and(|h| !roofs.iter().any(|r| r.0 == h));
                if s.nights_away > NIGHTS_AWAY || gone {
                    s.home = None;
                }
            }
        }
        if let Some(h) = s.home {
            home_of.insert(id.0, h);
        }
    }

    // Group buildings that stand close together (union-find, in id order).
    let n = standing.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for i in 0..n {
        for j in (i + 1)..n {
            if standing[i].1.distance(standing[j].1) <= LINK {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                if a != b {
                    parent[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Cluster> = BTreeMap::new();
    for (i, b) in standing.iter().enumerate() {
        let r = root(&mut parent, i);
        let c = groups.entry(r).or_insert(Cluster {
            structures: Vec::new(),
            homes: 0,
            residents: Vec::new(),
            food: 0,
        });
        c.structures.push((b.0, b.1));
        c.homes += usize::from(b.2);
        c.food += b.3;
    }
    let mut clusters: Vec<Cluster> = groups.into_values().collect();
    for c in &mut clusters {
        let ids: BTreeSet<EntityId> = c.structures.iter().map(|s| s.0).collect();
        c.residents = home_of
            .iter()
            .filter(|(_, h)| ids.contains(h))
            .map(|(p, _)| *p)
            .collect();
    }
    let qualifies = |c: &Cluster| c.homes >= MIN_HOMES && c.residents.len() >= MIN_RESIDENTS;
    let holds = |c: &Cluster| c.homes >= MIN_HOMES && c.residents.len() >= KEEP_RESIDENTS;

    // Match recognised settlements to today's clusters by shared buildings.
    let mut claimed: Vec<Option<usize>> = vec![None; clusters.len()];
    let used: BTreeSet<String> = settlements.0.iter().map(|s| s.name.clone()).collect();
    let mut abandoned = Vec::new();
    for si in 0..settlements.0.len() {
        if !settlements.0[si].active() {
            continue;
        }
        let known: BTreeSet<EntityId> = settlements.0[si].structures.iter().copied().collect();
        let best = clusters
            .iter()
            .enumerate()
            .map(|(ci, c)| {
                (
                    ci,
                    c.structures.iter().filter(|s| known.contains(&s.0)).count(),
                )
            })
            .filter(|(_, overlap)| *overlap > 0)
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)));
        let s = &mut settlements.0[si];
        match best {
            Some((ci, _)) if claimed[ci].is_some() => {
                // Two places grew together; the older one carries on.
                abandoned.push((si, claimed[ci]));
            }
            Some((ci, _)) if holds(&clusters[ci]) => {
                claimed[ci] = Some(si);
                let c = &clusters[ci];
                let k = c.structures.len() as f32;
                let cx = c.structures.iter().map(|s| s.1.x).sum::<f32>() / k;
                let cy = c.structures.iter().map(|s| s.1.y).sum::<f32>() / k;
                let center = Position::new(cx, cy);
                s.center = center;
                s.radius = c
                    .structures
                    .iter()
                    .map(|b| b.1.distance(center))
                    .fold(0.0, f32::max);
                s.structures = c.structures.iter().map(|b| b.0).collect();
                s.residents = c.residents.clone();
                s.peak_residents = s.peak_residents.max(c.residents.len() as u32);
                s.stored_food = c.food;
                s.quiet_days = 0;
            }
            Some((ci, _)) => {
                // Still standing but too few homes or people: it is fading.
                claimed[ci] = claimed[ci].or(Some(si));
                s.residents = clusters[ci].residents.clone();
                s.quiet_days += 1;
            }
            None => {
                s.residents.clear();
                s.quiet_days += 1;
            }
        }
        if s.quiet_days > QUIET_DAYS {
            abandoned.push((si, None));
        }
    }
    for (si, into) in abandoned {
        let reason = match into {
            Some(o) => format!("grew into {}", settlements.0[o].name),
            None => "left empty".to_string(),
        };
        let s = &mut settlements.0[si];
        if s.abandoned_tick.is_some() {
            continue;
        }
        s.abandoned_tick = Some(tick);
        log.record(
            tick,
            EventKind::SettlementAbandoned {
                settlement: s.id,
                name: s.name.clone(),
                reason,
            },
        );
    }

    // New places.
    for (ci, c) in clusters.iter().enumerate() {
        if claimed[ci].is_some() || !qualifies(c) {
            continue;
        }
        let mut names = used.clone();
        names.extend(settlements.0.iter().map(|s| s.name.clone()));
        let name = new_name(&mut rng, &names);
        let id = settlements.0.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let k = c.structures.len() as f32;
        let center = Position::new(
            c.structures.iter().map(|s| s.1.x).sum::<f32>() / k,
            c.structures.iter().map(|s| s.1.y).sum::<f32>() / k,
        );
        log.record(
            tick,
            EventKind::SettlementFounded {
                settlement: id,
                name: name.clone(),
                x: center.x,
                y: center.y,
                residents: c.residents.len() as u32,
                structures: c.structures.len() as u32,
            },
        );
        settlements.0.push(Settlement {
            id,
            name,
            founded_tick: tick,
            center,
            radius: c
                .structures
                .iter()
                .map(|b| b.1.distance(center))
                .fold(0.0, f32::max),
            structures: c.structures.iter().map(|b| b.0).collect(),
            residents: c.residents.clone(),
            peak_residents: c.residents.len() as u32,
            stored_food: c.food,
            quiet_days: 0,
            abandoned_tick: None,
            pressure: 0.0,
            office: None,
            election_tick: None,
            last_change_tick: None,
            elections: 0,
            factions: Vec::new(),
            relations: Vec::new(),
            last_split_tick: None,
            form: Default::default(),
            past_leaders: Vec::new(),
            kin_streak: 0,
            rules: Vec::new(),
            cases: Vec::new(),
            convictions: Vec::new(),
            exiled: Vec::new(),
            lessons: Vec::new(),
            schools: Vec::new(),
            federation: None,
        });
    }

    // Keep the record bounded: forget the oldest abandoned places first.
    while settlements.0.iter().filter(|s| !s.active()).count() > KEEP_ABANDONED {
        if let Some(i) = settlements.0.iter().position(|s| !s.active()) {
            settlements.0.remove(i);
        }
    }
}
