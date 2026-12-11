//! Customary law, schools and federations (M5g part 2, spec 14.2 and 13.2). Once a day, at
//! the stocktake after factions: an office declares as rules the norms its people hold, and
//! hears the breaches seen since (a warning, giving back what was taken, or exile after a
//! third conviction). A teacher with regular pupils is recognised as a school, which outlives
//! its founder. Settlements that are all allies of each other form a federation. Nothing here
//! is scripted beyond these thresholds.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use srishti_domain::{
    EntityId, EventKind, Norm, ResourceKind, School, Settlement, Stance, Verdict,
};

use super::settlement::is_stocktake;
use crate::components::*;
use crate::rules::*;

/// Cases nobody holds office to hear are forgotten after this many days.
const CASE_DAYS: u64 = 30;

type Row = (
    &'static Id,
    &'static Human,
    &'static mut Inventory,
    &'static mut Social,
    &'static Mind,
);

#[allow(clippy::too_many_arguments)]
pub fn daily(
    clock: Res<Clock>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    mut people: Query<Row, Without<Dead>>,
    mut buildings: Query<(&Id, &mut Structure)>,
) {
    if !is_stocktake(&clock) {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);
    // Who is alive, an adult, holds which norms and knows how much.
    let mut adults: BTreeMap<EntityId, (BTreeMap<Norm, f32>, usize)> = BTreeMap::new();
    let mut alive: BTreeSet<EntityId> = BTreeSet::new();
    for (id, h, _, s, mind) in people.iter() {
        alive.insert(id.0);
        if clock.age_years(h.birth_tick) >= ADULT_AGE {
            let known = mind.0.values().filter(|k| k.proven()).count();
            adults.insert(id.0, (s.0.norms.clone().into_iter().collect(), known));
        }
    }
    let mut exiles: Vec<EntityId> = Vec::new();
    let mut returns: Vec<(EntityId, EntityId, u32)> = Vec::new();
    for s in settlements.0.iter_mut().filter(|s| s.active()) {
        let leader = s.office.as_ref().map(|o| o.leader);
        rules(s, leader, &adults, tick, &mut log);
        hearings(s, leader, tick, day, &mut exiles, &mut returns, &mut log);
        schools(s, &alive, &adults, tick, day, &mut log);
    }
    federations(&mut settlements.0, &mut log, tick);

    // Exile: they give up their home here.
    for (id, _, _, mut social, _) in &mut people {
        if exiles.contains(&id.0) {
            social.0.home = None;
            social.0.nights_away = 0;
        }
    }
    // Compensation: what they carry of food goes back to the home they took from.
    for (accused, home, amount) in returns {
        let mut moved = 0;
        for (id, _, mut inv, _, _) in &mut people {
            if id.0 != accused {
                continue;
            }
            for k in [ResourceKind::Meat, ResourceKind::Berries] {
                moved += inv.0.take(k, amount - moved);
            }
        }
        if moved == 0 {
            continue;
        }
        for (id, mut st) in &mut buildings {
            if id.0 == home {
                *st.0.stock.entry(ResourceKind::Berries).or_default() += moved;
            }
        }
    }
}

/// The office declares as rules the norms adult residents hold firmly enough on average.
fn rules(
    s: &mut Settlement,
    leader: Option<EntityId>,
    adults: &BTreeMap<EntityId, (BTreeMap<Norm, f32>, usize)>,
    tick: u64,
    log: &mut EventLog,
) {
    let Some(by) = leader else { return };
    let here: Vec<&BTreeMap<Norm, f32>> = s
        .residents
        .iter()
        .filter_map(|r| adults.get(r).map(|a| &a.0))
        .collect();
    if here.is_empty() {
        return;
    }
    for norm in [Norm::ShareWithKin, Norm::LeaveOthersStores] {
        if s.rules.contains(&norm) {
            continue;
        }
        let held = here
            .iter()
            .map(|n| n.get(&norm).copied().unwrap_or(0.0))
            .sum::<f32>()
            / here.len() as f32;
        if held >= RULE_SUPPORT {
            s.rules.push(norm);
            log.record(
                tick,
                EventKind::RuleDeclared {
                    settlement: s.id,
                    name: s.name.clone(),
                    norm,
                    by,
                },
            );
        }
    }
}

/// The office hears the cases waiting. Breaking a declared rule is a conviction: a third
/// sends the person away; a theft before that is paid back from what they carry. A breach
/// of a norm that is not a rule here is only a warning.
#[allow(clippy::too_many_arguments)]
fn hearings(
    s: &mut Settlement,
    leader: Option<EntityId>,
    tick: u64,
    day: u64,
    exiles: &mut Vec<EntityId>,
    returns: &mut Vec<(EntityId, EntityId, u32)>,
    log: &mut EventLog,
) {
    let Some(judge) = leader else {
        s.cases.retain(|c| tick < c.tick + CASE_DAYS * day);
        return;
    };
    let cases = std::mem::take(&mut s.cases);
    for c in cases {
        if c.accused == judge || s.exiled.contains(&c.accused) {
            continue;
        }
        let verdict = if !s.rules.contains(&c.norm) {
            Verdict::Warned
        } else {
            let n = match s.convictions.iter_mut().find(|x| x.0 == c.accused) {
                Some(x) => {
                    x.1 += 1;
                    x.1
                }
                None => {
                    s.convictions.push((c.accused, 1));
                    1
                }
            };
            if n >= EXILE_AFTER {
                Verdict::Exile
            } else if c.home.is_some() && c.amount > 0 {
                Verdict::Compensation
            } else {
                Verdict::Warned
            }
        };
        match verdict {
            Verdict::Exile => {
                s.exiled.push(c.accused);
                s.residents.retain(|r| *r != c.accused);
                exiles.push(c.accused);
            }
            Verdict::Compensation => {
                if let Some(h) = c.home {
                    returns.push((c.accused, h, c.amount));
                }
            }
            Verdict::Warned => {}
        }
        log.record(
            tick,
            EventKind::HearingHeld {
                settlement: s.id,
                name: s.name.clone(),
                accused: c.accused,
                judge,
                norm: c.norm,
                verdict,
                returned: if verdict == Verdict::Compensation {
                    c.amount
                } else {
                    0
                },
            },
        );
    }
}

/// Recent lessons make a school of a teacher with regular pupils; a school whose teacher is
/// gone passes to the adult resident who knows most, or closes with nobody to carry it on.
fn schools(
    s: &mut Settlement,
    alive: &BTreeSet<EntityId>,
    adults: &BTreeMap<EntityId, (BTreeMap<Norm, f32>, usize)>,
    tick: u64,
    day: u64,
    log: &mut EventLog,
) {
    s.lessons.retain(|l| tick < l.2 + SCHOOL_DAYS * day);
    let mut by_teacher: BTreeMap<EntityId, (BTreeSet<EntityId>, usize)> = BTreeMap::new();
    for (t, p, _) in &s.lessons {
        let e = by_teacher.entry(*t).or_default();
        e.0.insert(*p);
        e.1 += 1;
    }
    for (t, (pupils, n)) in &by_teacher {
        let known = s.schools.iter().any(|x| x.teacher == *t);
        if known || pupils.len() < SCHOOL_PUPILS || *n < SCHOOL_LESSONS {
            continue;
        }
        if !s.residents.contains(t) {
            continue;
        }
        s.schools.push(School {
            teacher: *t,
            founded_tick: tick,
            founder: *t,
            masters: vec![*t],
            lessons: *n as u32,
            away_days: 0,
        });
        log.record(
            tick,
            EventKind::SchoolFounded {
                settlement: s.id,
                name: s.name.clone(),
                teacher: *t,
                pupils: pupils.len() as u32,
            },
        );
    }
    let teachers: BTreeSet<EntityId> = s.schools.iter().map(|x| x.teacher).collect();
    let mut closed = Vec::new();
    for (i, school) in s.schools.iter_mut().enumerate() {
        // Residence flickers as people sleep in different clusters; only a teacher dead or
        // gone for a month gives up the school.
        if s.residents.contains(&school.teacher) {
            school.away_days = 0;
        } else {
            school.away_days = school.away_days.saturating_add(1);
        }
        if alive.contains(&school.teacher) && school.away_days <= SCHOOL_AWAY_DAYS {
            continue;
        }
        let next = s
            .residents
            .iter()
            .filter(|r| !teachers.contains(r))
            .filter_map(|r| adults.get(r).map(|a| (*r, a.1)))
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|a| a.0);
        match next {
            Some(to) => {
                log.record(
                    tick,
                    EventKind::SchoolPassed {
                        settlement: s.id,
                        name: s.name.clone(),
                        from: school.teacher,
                        to,
                    },
                );
                school.teacher = to;
                school.masters.push(to);
                school.away_days = 0;
            }
            None => closed.push(i),
        }
    }
    for i in closed.into_iter().rev() {
        s.schools.remove(i);
    }
}

/// Groups of settlements that are all allies of one another. Each member records the
/// group by its lowest id; a group that is new, or has grown, is announced.
pub(crate) fn federations(settlements: &mut [Settlement], log: &mut EventLog, tick: u64) {
    let active: Vec<u32> = settlements
        .iter()
        .filter(|s| s.active())
        .map(|s| s.id)
        .collect();
    let allied = |a: u32, b: u32| {
        settlements.iter().find(|s| s.id == a).is_some_and(|s| {
            s.relations
                .iter()
                .any(|r| r.other == b && r.stance == Stance::Allied)
        })
    };
    // Greedy, in id order: each settlement joins the first group whose members are all
    // its allies, both ways.
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for &a in &active {
        match groups
            .iter_mut()
            .find(|g| g.iter().all(|&b| allied(a, b) && allied(b, a)))
        {
            Some(g) => g.push(a),
            None => groups.push(vec![a]),
        }
    }
    let mut formed = Vec::new();
    for g in groups {
        let fed = (g.len() >= 2).then(|| g[0]);
        let mut grew = false;
        for s in settlements.iter_mut().filter(|s| g.contains(&s.id)) {
            if s.federation != fed {
                grew |= fed.is_some();
                s.federation = fed;
            }
        }
        if grew {
            let names = settlements
                .iter()
                .filter(|s| g.contains(&s.id))
                .map(|s| s.name.clone())
                .collect();
            formed.push((g, names));
        }
    }
    for s in settlements.iter_mut().filter(|s| !s.active()) {
        s.federation = None;
    }
    for (members, names) in formed {
        log.record(tick, EventKind::FederationFormed { members, names });
    }
}
