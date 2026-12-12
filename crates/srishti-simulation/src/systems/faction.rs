//! Factions, fission and relations between settlements (M5f, spec 13.3 and 14.2). Once a
//! day, after governance: each settlement's adults are grouped by mutual trust; when two
//! groups are at odds and the place is crowded (or they are badly at odds), the smaller group
//! leaves with its children for a spot with water and food, and builds anew there. Between
//! settlements, residents' trust in each other's people, their trades and their pairings set
//! how the places stand. Nothing is scripted beyond these thresholds.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use srishti_domain::{
    EntityId, EventKind, Faction, HistoryEvent, Position, Relation, ResourceKind, Settlement,
    Stance,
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
                raids: 0,
                raid_ticks: Vec::new(),
                loot: 0,
                at_war: false,
                grievance: 0.0,
                losses: Vec::new(),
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
    &'static Personality,
);

#[allow(clippy::too_many_arguments)]
pub fn daily(
    clock: Res<Clock>,
    index: Res<Index>,
    nav: Res<Nav>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    buildings: Query<(&Id, &Pos, &Structure)>,
    mut people: Query<Row, Without<Dead>>,
) {
    if !is_stocktake(&clock) {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);

    // Those who have made a home at their new place stop heading there.
    let homes: BTreeMap<EntityId, Position> =
        buildings.iter().map(|(id, pos, _)| (id.0, pos.0)).collect();
    for (_, _, _, _, mut s, _) in &mut people {
        let settled_in = s.0.bound_for.is_some_and(|b| {
            s.0.home
                .and_then(|h| homes.get(&h))
                .is_some_and(|h| h.distance(b) <= NEW_PLACE_RADIUS)
        });
        if settled_in {
            s.0.bound_for = None;
        }
        if s.0.raid.as_ref().is_some_and(|r| tick >= r.until_tick) {
            s.0.raid = None;
        }
    }

    let ages: BTreeMap<EntityId, f32> = people
        .iter()
        .map(|(id, _, h, ..)| (id.0, clock.age_years(h.birth_tick)))
        .collect();
    let ties: BTreeMap<EntityId, BTreeMap<EntityId, f32>> = people
        .iter()
        .map(|(id, _, _, r, _, _)| (id.0, r.0.ties.iter().map(|(o, t)| (*o, t.trust)).collect()))
        .collect();
    let partners: BTreeMap<EntityId, EntityId> = people
        .iter()
        .filter_map(|(id, _, _, r, _, _)| r.0.partner.map(|p| (id.0, p)))
        .collect();
    let children: BTreeMap<EntityId, Vec<EntityId>> = people
        .iter()
        .map(|(id, _, _, r, _, _)| (id.0, r.0.children.clone()))
        .collect();
    let trust = |a: EntityId, b: EntityId| ties.get(&a).and_then(|t| t.get(&b)).copied();
    let beds: BTreeMap<EntityId, u32> = buildings
        .iter()
        .filter(|(_, _, s)| s.0.complete && s.0.capacity > 0)
        .map(|(id, _, s)| (id.0, s.0.capacity))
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
    grievances_daily(&mut settlements.0, &buildings);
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
            let now = next_stance(r.stance, r.trust - r.grievance, r.trades, r.marriages);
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
    raids(
        tick,
        day,
        &ages,
        &buildings,
        &mut settlements.0,
        &mut people,
        &mut log,
    );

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
        for (id, _, _, _, mut s, _) in &mut people {
            if members.contains(&id.0) {
                s.0.home = None;
                s.0.nights_away = 0;
                s.0.bound_for = Some(to);
            }
        }
    }
}

/// Food held in a place's stores and home pantries, and its fullest store.
/// Add to what place `wronged` holds against place `against`.
fn grieve(settlements: &mut [Settlement], wronged: u32, against: u32, amount: f32) {
    if wronged == against {
        return;
    }
    if let Some(s) = settlements
        .iter_mut()
        .find(|s| s.id == wronged && s.active())
    {
        let r = relation(s, against);
        r.grievance = round3((r.grievance + amount).min(GRIEVANCE_MAX));
    }
}

fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// Once a day: grievances fade, and a place short of food resents its near neighbours, who
/// forage the same land.
fn grievances_daily(settlements: &mut [Settlement], buildings: &Query<(&Id, &Pos, &Structure)>) {
    for s in settlements.iter_mut() {
        for r in &mut s.relations {
            r.grievance = round3(r.grievance * GRIEVANCE_KEEP);
        }
    }
    let places: Vec<(u32, Position, bool)> = settlements
        .iter()
        .filter(|s| s.active() && !s.residents.is_empty())
        .map(|s| {
            let food = larder(s, buildings).0 as f32;
            (s.id, s.center, food < LEAN_FOOD * s.residents.len() as f32)
        })
        .collect();
    let mut sores = Vec::new();
    for (a, pa, lean) in &places {
        if !lean {
            continue;
        }
        for (b, pb, _) in &places {
            let d = pa.distance(*pb);
            if a != b && d < COMPETE_RANGE {
                sores.push((*a, *b, GRIEVE_COMPETE * (1.0 - d / COMPETE_RANGE)));
            }
        }
    }
    for (a, b, amount) in sores {
        grieve(settlements, a, b, amount);
    }
}

/// Wrongs done by people of one place to people of another become grievances between the
/// places: a theft from a home there, any fight between the two, and above all a killing.
pub fn note_wrongs(events: &[HistoryEvent], settlements: &mut [Settlement]) {
    let place_of = |s: &[Settlement], p: EntityId| {
        s.iter()
            .find(|s| s.active() && s.residents.contains(&p))
            .map(|s| s.id)
    };
    let place_of_home = |s: &[Settlement], h: EntityId| {
        s.iter()
            .find(|s| s.active() && s.structures.contains(&h))
            .map(|s| s.id)
    };
    for ev in events {
        match &ev.kind {
            EventKind::Stole { thief, home, .. } => {
                let by = place_of(settlements, *thief);
                let to = place_of_home(settlements, *home);
                if let (Some(by), Some(to)) = (by, to) {
                    grieve(settlements, to, by, GRIEVE_THEFT);
                }
            }
            EventKind::Fought { a, b, killed, .. } => {
                let (Some(pa), Some(pb)) = (place_of(settlements, *a), place_of(settlements, *b))
                else {
                    continue;
                };
                if pa == pb {
                    continue;
                }
                grieve(settlements, pa, pb, GRIEVE_FIGHT);
                grieve(settlements, pb, pa, GRIEVE_FIGHT);
                if let Some(k) = killed {
                    let (dead, killer) = if k == a { (pa, pb) } else { (pb, pa) };
                    grieve(settlements, dead, killer, GRIEVE_KILLING);
                    if let Some(s) = settlements.iter_mut().find(|s| s.id == dead) {
                        relation(s, killer).losses.push(ev.tick);
                    }
                }
            }
            _ => {}
        }
    }
}

fn larder(
    s: &Settlement,
    buildings: &Query<(&Id, &Pos, &Structure)>,
) -> (u32, Option<(EntityId, Position, u32)>) {
    let mut total = 0;
    let mut best: Option<(EntityId, Position, u32)> = None;
    for (id, pos, st) in buildings.iter() {
        if !st.0.complete || !s.structures.contains(&id.0) {
            continue;
        }
        let food = st.0.stored_food();
        total += food;
        if best.is_none_or(|b| food > b.2 || (food == b.2 && id.0 < b.0)) {
            best = Some((id.0, pos.0, food));
        }
    }
    (total, best)
}

/// Raids and war (M5f). A hungry place with a hostile neighbour whose store is full sends its
/// boldest adults to take from it. Raids back and forth make a war; a quiet year ends it.
fn raids(
    tick: u64,
    day: u64,
    ages: &BTreeMap<EntityId, f32>,
    buildings: &Query<(&Id, &Pos, &Structure)>,
    settlements: &mut [Settlement],
    people: &mut Query<Row, Without<Dead>>,
    log: &mut EventLog,
) {
    let year = WAR_QUIET_DAYS * day;
    let larders: BTreeMap<u32, (u32, Option<(EntityId, Position, u32)>)> = settlements
        .iter()
        .filter(|s| s.active())
        .map(|s| (s.id, larder(s, buildings)))
        .collect();
    let names: BTreeMap<u32, String> = settlements.iter().map(|s| (s.id, s.name.clone())).collect();
    let mut bold: BTreeMap<EntityId, f32> = BTreeMap::new();
    let mut busy: BTreeSet<EntityId> = BTreeSet::new();
    for (id, _, _, _, s, p) in people.iter() {
        if s.0.raid.is_some() || s.0.bound_for.is_some() {
            busy.insert(id.0);
        }
        bold.insert(id.0, p.0.aggression);
    }
    let mut sent: Vec<(Vec<EntityId>, srishti_domain::Raid)> = Vec::new();
    let mut raided: Vec<(u32, u32)> = Vec::new();
    for s in settlements
        .iter_mut()
        .filter(|s| s.active() && !s.residents.is_empty())
    {
        let Some((food, _)) = larders.get(&s.id) else {
            continue;
        };
        if (*food as f32) >= RAID_SCARCITY * s.residents.len() as f32 {
            continue;
        }
        // The richest hostile neighbour not raided lately, unless this place has lost too
        // many to it this year.
        let adults = s
            .residents
            .iter()
            .filter(|r| ages.get(r).is_some_and(|a| *a >= ADULT_AGE))
            .count();
        let weary = WEARY_MIN.max((adults as f32 * WEARY_SHARE).ceil() as usize);
        let target = s
            .relations
            .iter()
            .filter(|r| r.stance == Stance::Hostile || r.at_war)
            .filter(|r| r.losses.iter().filter(|t| tick < *t + year).count() < weary)
            .filter(|r| {
                r.raid_ticks
                    .last()
                    .is_none_or(|t| tick >= t + RAID_COOLDOWN_DAYS * day)
            })
            .filter_map(|r| {
                let store = larders.get(&r.other)?.1?;
                (store.2 >= RAID_MIN_LOOT).then_some((r.other, store))
            })
            .max_by(|a, b| a.1.2.cmp(&b.1.2).then(b.0.cmp(&a.0)));
        let Some((other, (store, pos, _))) = target else {
            continue;
        };
        let mut party: Vec<(f32, EntityId)> = s
            .residents
            .iter()
            .filter(|r| ages.get(r).is_some_and(|a| *a >= ADULT_AGE) && !busy.contains(r))
            .filter_map(|r| bold.get(r).map(|b| (*b, *r)))
            .filter(|(b, _)| *b >= RAID_AGGRESSION)
            .collect();
        party.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        party.truncate(RAID_PARTY);
        if party.len() < 2 {
            continue;
        }
        let mut raiders: Vec<EntityId> = party.into_iter().map(|p| p.1).collect();
        raiders.sort_unstable();
        let r = relation(s, other);
        r.raids += 1;
        r.raid_ticks.push(tick);
        log.record(
            tick,
            EventKind::Raided {
                from: s.id,
                target: other,
                from_name: s.name.clone(),
                target_name: names.get(&other).cloned().unwrap_or_default(),
                raiders: raiders.clone(),
                store,
            },
        );
        raided.push((s.id, other));
        sent.push((
            raiders,
            srishti_domain::Raid {
                settlement: other,
                store,
                pos,
                until_tick: tick + RAID_DAYS * day,
            },
        ));
    }
    for (raiders, raid) in sent {
        for (id, _, _, _, mut s, _) in people.iter_mut() {
            if raiders.contains(&id.0) {
                s.0.raid = Some(raid.clone());
            }
        }
    }
    // The raided think less of the raiders' place, and hold it against them.
    for (from, to) in raided {
        if let Some(s) = settlements.iter_mut().find(|s| s.id == to) {
            let r = relation(s, from);
            r.trust = (r.trust - RAID_TRUST).max(0.0);
        }
        grieve(settlements, to, from, GRIEVE_RAID);
    }
    // War and peace, judged from both sides' raids in the last year.
    for s in settlements.iter_mut() {
        for r in &mut s.relations {
            r.raid_ticks.retain(|t| tick < t + year);
            r.losses.retain(|t| tick < t + year);
        }
    }
    let recent: BTreeMap<(u32, u32), usize> = settlements
        .iter()
        .flat_map(|s| {
            s.relations
                .iter()
                .map(move |r| ((s.id, r.other), r.raid_ticks.len()))
        })
        .collect();
    let mut news = Vec::new();
    for s in settlements.iter_mut() {
        let me = s.id;
        for r in &mut s.relations {
            let both = recent.get(&(me, r.other)).copied().unwrap_or(0)
                + recent.get(&(r.other, me)).copied().unwrap_or(0);
            let was = r.at_war;
            if !was && both >= WAR_RAIDS {
                r.at_war = true;
            } else if was && both == 0 {
                r.at_war = false;
                r.grievance = round3(r.grievance * PEACE_FORGIVES);
            }
            if r.at_war != was && me < r.other {
                news.push((me, r.other, r.at_war, both as u32));
            }
        }
    }
    for (a, b, war, n) in news {
        let (a_name, b_name) = (
            names.get(&a).cloned().unwrap_or_default(),
            names.get(&b).cloned().unwrap_or_default(),
        );
        log.record(
            tick,
            if war {
                EventKind::WarBegan {
                    a,
                    b,
                    a_name,
                    b_name,
                    raids: n,
                }
            } else {
                EventKind::PeaceMade {
                    a,
                    b,
                    a_name,
                    b_name,
                }
            },
        );
    }
}
