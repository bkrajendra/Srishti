//! Leadership (M4b, spec 14.1). Once a day, after the stocktake, each settlement weighs how
//! much its people need coordinating. Under enough pressure a respected resident proposes
//! choosing a leader; a few days later every adult resident votes from trust, affinity and
//! reputation. The winner holds an office record, not a power: it lasts while residents keep
//! trusting them, for one term at most. Nothing here is scripted beyond these thresholds.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use srishti_domain::{
    EntityId, EventKind, GovernanceConfig, GovernanceForm, MemoryKind, Office, Position,
    Settlement, SettlementBrief, StructureState, Tally,
};

use crate::components::*;
use crate::rules::ADULT_AGE;

/// Days over which pressure is smoothed.
const SMOOTHING_DAYS: f32 = 10.0;
/// Candidates on the ballot.
const CANDIDATES: usize = 3;
/// Trust assumed towards someone never met.
const STRANGER_TRUST: f32 = 0.3;
/// Window for counting quarrels.
const QUARREL_DAYS: u64 = 30;
/// Unfinished buildings within this distance of the settlement's edge count against it.
const SITE_MARGIN: f32 = 8.0;
/// Days a leader may live elsewhere before the office lapses.
const AWAY_GRACE_DAYS: u16 = 10;
/// Residents younger than this are not counted as able to learn a craft.
const LEARNING_AGE: f32 = 10.0;
/// With at least COUNCIL_VOTERS voting, when no candidate wins half the votes and another
/// has a quarter or more, those with a quarter or more share the office as a council (M5g).
const COUNCIL_VOTERS: u32 = 4;
const COUNCIL_SHARE: f32 = 0.5;
const COUNCIL_SEAT: f32 = 0.25;
/// Elections in a row won by kin of the leader before, after which the office stays in the
/// family for life (M5g).
const HEREDITARY_STREAK: u32 = 2;

/// What a settlement's governance needs to know about one living person.
pub struct PersonView {
    pub age: f32,
    pub reputation: f32,
    pub competence: f32,
    pub quarrels: u32,
    pub knows: BTreeSet<String>,
    /// (trust, affinity) towards others.
    pub ties: BTreeMap<EntityId, (f32, f32)>,
    /// Parents, partner and children.
    pub kin: BTreeSet<EntityId>,
}

impl PersonView {
    pub fn new(
        clock: &Clock,
        human: &Human,
        memory: &Memory,
        social: &Social,
        relations: &Relations,
        skills: &Skills,
        mind: &Mind,
    ) -> Self {
        let since = clock
            .tick
            .saturating_sub(QUARREL_DAYS * u64::from(clock.ticks_per_day));
        let s = skills.0;
        Self {
            age: clock.age_years(human.birth_tick),
            reputation: social.0.reputation,
            competence: s
                .toolmaking
                .max(s.brickmaking)
                .max(s.building)
                .max(s.farming)
                + 0.05 * social.0.roles.len() as f32,
            quarrels: memory
                .0
                .iter()
                .filter(|m| m.kind == MemoryKind::Quarrel && m.tick >= since)
                .count() as u32,
            knows: mind
                .0
                .iter()
                .filter(|(_, k)| k.proven())
                .map(|(r, _)| r.clone())
                .collect(),
            ties: relations
                .0
                .ties
                .iter()
                .map(|(o, t)| (*o, (t.trust, t.affinity)))
                .collect(),
            kin: {
                let r = &relations.0;
                [r.mother, r.father, r.partner]
                    .into_iter()
                    .flatten()
                    .chain(r.children.iter().copied())
                    .collect()
            },
        }
    }

    fn trust(&self, other: EntityId) -> f32 {
        self.ties.get(&other).map_or(STRANGER_TRUST, |t| t.0)
    }

    fn affinity(&self, other: EntityId) -> f32 {
        self.ties.get(&other).map_or(0.0, |t| t.1)
    }
}

/// The settlement's circumstances, as residents and a leader would see them.
pub fn brief(
    s: &Settlement,
    people: &BTreeMap<EntityId, PersonView>,
    buildings: &[(EntityId, Position, &StructureState)],
) -> SettlementBrief {
    let residents: Vec<&PersonView> = s.residents.iter().filter_map(|r| people.get(r)).collect();
    let mine: BTreeSet<EntityId> = s.structures.iter().copied().collect();
    let beds = buildings
        .iter()
        .filter(|b| mine.contains(&b.0) && b.2.complete)
        .map(|b| b.2.capacity)
        .sum();
    let unfinished = buildings
        .iter()
        .filter(|b| !b.2.complete && b.1.distance(s.center) <= s.radius + SITE_MARGIN)
        .count() as u32;
    let known: BTreeSet<&String> = residents.iter().flat_map(|p| p.knows.iter()).collect();
    let could_learn = residents
        .iter()
        .filter(|p| p.age >= LEARNING_AGE && p.knows.len() < known.len())
        .count() as u32;
    // Each quarrel is remembered by both sides.
    let quarrels = residents
        .iter()
        .map(|p| p.quarrels)
        .sum::<u32>()
        .div_ceil(2);
    SettlementBrief {
        name: s.name.clone(),
        residents: residents.len() as u32,
        beds,
        stored_food: s.stored_food,
        quarrels,
        unfinished,
        could_learn,
    }
}

/// Today's coordination pressure, 0..=1, before smoothing.
pub fn raw_pressure(b: &SettlementBrief, g: &GovernanceConfig) -> f32 {
    let n = b.residents.max(1) as f32;
    let size = (n / (2.0 * g.min_residents.max(1) as f32)).min(1.0);
    let quarrels = (2.0 * b.quarrels as f32 / n).min(1.0);
    // About three days of food each is a comfortable store.
    let hunger = 1.0 - (b.stored_food as f32 / (3.0 * n)).min(1.0);
    let crowding = if b.beds == 0 {
        1.0
    } else {
        ((n - b.beds as f32) / b.beds as f32).clamp(0.0, 1.0)
    };
    let sites = (b.unfinished as f32 / 2.0).min(1.0);
    (0.25 * size + 0.25 * quarrels + 0.25 * hunger + 0.15 * crowding + 0.10 * sites).clamp(0.0, 1.0)
}

fn adults<'a>(
    s: &'a Settlement,
    people: &'a BTreeMap<EntityId, PersonView>,
) -> impl Iterator<Item = (EntityId, &'a PersonView)> + 'a {
    s.residents
        .iter()
        .filter_map(|r| people.get(r).map(|p| (*r, p)))
        .filter(|(_, p)| p.age >= ADULT_AGE)
}

fn standing(p: &PersonView) -> f32 {
    p.reputation + 0.1 * p.competence
}

/// The most respected adult resident; ties go to the lower id.
fn most_respected(s: &Settlement, people: &BTreeMap<EntityId, PersonView>) -> Option<EntityId> {
    adults(s, people)
        .max_by(|a, b| standing(a.1).total_cmp(&standing(b.1)).then(b.0.cmp(&a.0)))
        .map(|a| a.0)
}

/// Mean trust adult residents place in the leader.
fn acceptance(s: &Settlement, leader: EntityId, people: &BTreeMap<EntityId, PersonView>) -> f32 {
    let trusts: Vec<f32> = adults(s, people)
        .filter(|(id, _)| *id != leader)
        .map(|(_, p)| p.trust(leader))
        .collect();
    if trusts.is_empty() {
        return 1.0;
    }
    trusts.iter().sum::<f32>() / trusts.len() as f32
}

/// Hold the vote: candidates are the most respected adults; each adult resident votes for the
/// one they rate highest. Returns the winner and every count, or None with no candidates.
pub fn elect(
    s: &Settlement,
    people: &BTreeMap<EntityId, PersonView>,
) -> Option<(EntityId, u32, Vec<Tally>)> {
    let mut candidates: Vec<(EntityId, &PersonView)> = adults(s, people).collect();
    candidates.sort_by(|a, b| standing(b.1).total_cmp(&standing(a.1)).then(a.0.cmp(&b.0)));
    candidates.truncate(CANDIDATES);
    if candidates.is_empty() {
        return None;
    }
    let mut votes: BTreeMap<EntityId, u32> = candidates.iter().map(|c| (c.0, 0)).collect();
    let mut voters = 0;
    for (v, view) in adults(s, people) {
        let rate = |(c, cv): &(EntityId, &PersonView)| {
            if *c == v {
                0.5 + 0.3 * cv.reputation
            } else {
                0.45 * view.trust(*c)
                    + 0.25 * view.affinity(*c)
                    + 0.2 * cv.reputation
                    + 0.1 * cv.competence.min(1.0)
            }
        };
        let choice = candidates
            .iter()
            .max_by(|a, b| rate(a).total_cmp(&rate(b)).then(b.0.cmp(&a.0)))
            .map(|c| c.0);
        if let Some(c) = choice {
            *votes.entry(c).or_default() += 1;
            voters += 1;
        }
    }
    // Plurality; a tie goes to the more respected, then the lower id.
    let winner = candidates
        .iter()
        .max_by(|a, b| {
            votes[&a.0]
                .cmp(&votes[&b.0])
                .then(standing(a.1).total_cmp(&standing(b.1)))
                .then(b.0.cmp(&a.0))
        })
        .map(|c| c.0)?;
    let tally = candidates
        .iter()
        .map(|c| Tally {
            candidate: c.0,
            votes: votes[&c.0],
        })
        .collect();
    Some((winner, voters, tally))
}

pub fn govern(
    clock: Res<Clock>,
    config: Res<Config>,
    mut log: ResMut<EventLog>,
    mut settlements: ResMut<Settlements>,
    people: Query<(&Id, &Human, &Memory, &Social, &Relations, &Skills, &Mind), Without<Dead>>,
    buildings: Query<(&Id, &Pos, &Structure)>,
) {
    if !super::settlement::is_stocktake(&clock) || settlements.0.is_empty() {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);
    let g = &config.0.governance;
    let views: BTreeMap<EntityId, PersonView> = people
        .iter()
        .map(|(id, h, mem, soc, rel, sk, mind)| {
            (id.0, PersonView::new(&clock, h, mem, soc, rel, sk, mind))
        })
        .collect();
    let mut sites: Vec<(EntityId, Position, &StructureState)> = buildings
        .iter()
        .map(|(id, p, s)| (id.0, p.0, &s.0))
        .collect();
    sites.sort_unstable_by_key(|b| b.0);

    for s in settlements.0.iter_mut() {
        if !s.active() {
            if let Some(o) = s.office.take() {
                ended(&mut log, tick, s, o.leader, "the settlement was abandoned");
            }
            s.election_tick = None;
            continue;
        }
        let b = brief(s, &views, &sites);
        s.pressure += (raw_pressure(&b, g) - s.pressure) / SMOOTHING_DAYS;
        s.pressure = (s.pressure * 1000.0).round() / 1000.0;

        // The office: does the leader still live here, and do people still trust them?
        let accepted = s
            .office
            .as_ref()
            .map(|o| (acceptance(s, o.leader, &views) * 1000.0).round() / 1000.0);
        let leader_home = s.office.as_ref().map(|o| s.residents.contains(&o.leader));
        if let (Some(o), Some(acc), Some(at_home)) = (s.office.as_mut(), accepted, leader_home) {
            let leader = o.leader;
            let reason = if !views.contains_key(&leader) {
                Some("died")
            } else if !at_home && o.away_days >= AWAY_GRACE_DAYS {
                Some("moved away")
            } else if tick >= o.term_ends_tick {
                Some("term ended")
            } else {
                o.away_days = if at_home { 0 } else { o.away_days + 1 };
                o.acceptance = acc;
                if o.acceptance < g.acceptance_floor {
                    o.low_days += 1;
                } else {
                    o.low_days = 0;
                }
                (u32::from(o.low_days) > g.acceptance_grace_days).then_some("lost support")
            };
            if let Some(reason) = reason {
                let old = s.office.take().expect("office");
                s.last_change_tick = Some(tick);
                ended(&mut log, tick, s, leader, reason);
                if reason == "lost support" && old.hereditary {
                    s.kin_streak = 0;
                }
                // A leader who dies is followed by their heir, if the heir lives here.
                let heir = old.heir.filter(|h| {
                    reason == "died"
                        && s.residents.contains(h)
                        && views.get(h).is_some_and(|p| p.age >= ADULT_AGE)
                });
                if let Some(h) = heir {
                    s.office = Some(Office {
                        leader: h,
                        since_tick: tick,
                        term_ends_tick: old.term_ends_tick,
                        acceptance: (acceptance(s, h, &views) * 1000.0).round() / 1000.0,
                        low_days: 0,
                        away_days: 0,
                        priority: old.priority,
                        priority_tick: old.priority_tick,
                        council: old.council.iter().copied().filter(|c| *c != h).collect(),
                        heir: None,
                        hereditary: old.hereditary,
                    });
                    s.past_leaders.push(h);
                    log.record(
                        tick,
                        EventKind::Succeeded {
                            settlement: s.id,
                            name: s.name.clone(),
                            from: leader,
                            to: h,
                            reason: if old.hereditary {
                                "the office passes in the family".into()
                            } else {
                                "the heir the leader named serves out the term".into()
                            },
                        },
                    );
                    continue;
                }
                // A finished term goes straight back to the vote.
                if reason == "term ended" {
                    propose(&mut log, tick, day, g, s, &views, "the term ended");
                }
            }
        }

        // Council members who died or left drop out; the leader names an heir.
        if let Some(o) = s.office.as_mut() {
            o.council
                .retain(|c| views.contains_key(c) && s.residents.contains(c));
            o.heir = heir(o, &s.residents, &views);
        }

        // The vote.
        if s.election_tick.is_some_and(|t| tick >= t) {
            s.election_tick = None;
            s.last_change_tick = Some(tick);
            if let Some((leader, voters, tally)) = elect(s, &views) {
                s.elections += 1;
                let previous = s.past_leaders.last().copied();
                let kin_of_last = previous.is_some_and(|p| {
                    p != leader && views.get(&leader).is_some_and(|v| v.kin.contains(&p))
                });
                s.kin_streak = if kin_of_last { s.kin_streak + 1 } else { 0 };
                let (form, council, why) = choose_form(leader, voters, &tally, s.kin_streak);
                let hereditary = form == GovernanceForm::Hereditary;
                s.past_leaders.push(leader);
                let mut office = Office {
                    leader,
                    since_tick: tick,
                    term_ends_tick: if hereditary {
                        u64::MAX
                    } else {
                        tick + u64::from(g.term_days) * day
                    },
                    acceptance: (acceptance(s, leader, &views) * 1000.0).round() / 1000.0,
                    low_days: 0,
                    away_days: 0,
                    priority: None,
                    priority_tick: None,
                    council,
                    heir: None,
                    hereditary,
                };
                office.heir = heir(&office, &s.residents, &views);
                s.office = Some(office);
                if form != s.form {
                    s.form = form;
                    log.record(
                        tick,
                        EventKind::GovernanceChanged {
                            settlement: s.id,
                            name: s.name.clone(),
                            form,
                            reason: why.into(),
                        },
                    );
                }
                log.record(
                    tick,
                    EventKind::LeaderElected {
                        settlement: s.id,
                        name: s.name.clone(),
                        leader,
                        voters,
                        tally,
                    },
                );
            }
        }

        // A proposal, when the place is big enough, under pressure and has had time to settle.
        let rested = s
            .last_change_tick
            .is_none_or(|t| tick >= t + u64::from(g.cooldown_days) * day);
        if s.office.is_none()
            && s.election_tick.is_none()
            && rested
            && b.residents >= g.min_residents
            && s.pressure >= g.pressure_threshold
        {
            let why = reason(&b);
            propose(&mut log, tick, day, g, s, &views, &why);
        }
    }
}

/// The form an election makes (M5g): the office stays in the family once voters have kept
/// choosing the last leader's kin; with no clear winner, the leading candidates share it.
pub fn choose_form(
    leader: EntityId,
    voters: u32,
    tally: &[Tally],
    kin_streak: u32,
) -> (GovernanceForm, Vec<EntityId>, &'static str) {
    if kin_streak >= HEREDITARY_STREAK {
        return (
            GovernanceForm::Hereditary,
            Vec::new(),
            "people kept choosing the last leader's family",
        );
    }
    let share = |v: u32| v as f32 / voters.max(1) as f32;
    let top = tally
        .iter()
        .find(|t| t.candidate == leader)
        .map_or(0, |t| t.votes);
    let seats: Vec<EntityId> = tally
        .iter()
        .filter(|t| t.candidate != leader && share(t.votes) >= COUNCIL_SEAT)
        .map(|t| t.candidate)
        .collect();
    if voters >= COUNCIL_VOTERS && share(top) < COUNCIL_SHARE && !seats.is_empty() {
        return (
            GovernanceForm::Council,
            seats,
            "no one carried the vote, so the leading candidates share the office",
        );
    }
    (
        GovernanceForm::Chief,
        Vec::new(),
        "one candidate carried the vote",
    )
}

/// Whom a leader would have follow them: kin living here first (the eldest, in a family
/// office), else the adult resident they trust most.
fn heir(
    o: &Office,
    residents: &[EntityId],
    views: &BTreeMap<EntityId, PersonView>,
) -> Option<EntityId> {
    let me = views.get(&o.leader)?;
    let adults: Vec<(EntityId, &PersonView)> = residents
        .iter()
        .filter(|r| **r != o.leader)
        .filter_map(|r| views.get(r).map(|p| (*r, p)))
        .filter(|(_, p)| p.age >= ADULT_AGE)
        .collect();
    let kin: Vec<&(EntityId, &PersonView)> =
        adults.iter().filter(|(r, _)| me.kin.contains(r)).collect();
    if o.hereditary
        && let Some(k) = kin
            .iter()
            .max_by(|a, b| a.1.age.total_cmp(&b.1.age).then(b.0.cmp(&a.0)))
    {
        return Some(k.0);
    }
    let pool: Vec<&(EntityId, &PersonView)> = if kin.is_empty() {
        adults.iter().collect()
    } else {
        kin
    };
    pool.iter()
        .max_by(|a, b| me.trust(a.0).total_cmp(&me.trust(b.0)).then(b.0.cmp(&a.0)))
        .map(|p| p.0)
}

/// What weighs most on the place, in a proposer's words.
fn reason(b: &SettlementBrief) -> String {
    let n = b.residents.max(1);
    if b.stored_food < 3 * n {
        "food runs short".into()
    } else if b.quarrels * 2 >= n {
        "people keep quarrelling".into()
    } else if b.residents > b.beds {
        "there are not enough roofs".into()
    } else {
        "the place has grown large".into()
    }
}

fn propose(
    log: &mut EventLog,
    tick: u64,
    day: u64,
    g: &GovernanceConfig,
    s: &mut Settlement,
    views: &BTreeMap<EntityId, PersonView>,
    why: &str,
) {
    let Some(proposer) = most_respected(s, views) else {
        return;
    };
    let at = tick + u64::from(g.campaign_days) * day;
    s.election_tick = Some(at);
    s.last_change_tick = Some(tick);
    log.record(
        tick,
        EventKind::LeadershipProposed {
            settlement: s.id,
            name: s.name.clone(),
            proposer,
            pressure: s.pressure,
            election_tick: at,
            reason: why.into(),
        },
    );
}

fn ended(log: &mut EventLog, tick: u64, s: &Settlement, leader: EntityId, reason: &str) {
    log.record(
        tick,
        EventKind::LeadershipEnded {
            settlement: s.id,
            name: s.name.clone(),
            leader,
            reason: reason.into(),
        },
    );
}

/// Settlement priority for a person: Some when their home's leader set one and they trust
/// that leader enough to follow it (leaders always follow their own priority).
pub fn followed_priority(
    settlements: &[Settlement],
    me: EntityId,
    home: Option<EntityId>,
    ties: &srishti_domain::Relations,
    follow_trust: f32,
) -> Option<srishti_domain::GoalKind> {
    let home = home?;
    let s = settlements
        .iter()
        .find(|s| s.active() && s.structures.contains(&home))?;
    let o = s.office.as_ref()?;
    let p = o.priority?;
    (o.leader == me
        || ties
            .ties
            .get(&o.leader)
            .is_some_and(|t| t.trust >= follow_trust))
    .then_some(p)
}
