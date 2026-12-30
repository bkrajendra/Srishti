use super::*;
use srishti_domain::{
    DeathCause, DeliberationOutcome, GoalKind, GoalSource, Proposal, ResourceKind, Species, Trigger,
};
use std::collections::{BTreeMap, BTreeSet};

fn small() -> WorldConfig {
    WorldConfig {
        width: 48,
        height: 48,
        ticks_per_day: 288,
        ..Default::default()
    }
}

/// Default-sized valley with short days so tests cover many simulated days quickly.
fn valley(seed: u64, ticks_per_day: u32) -> WorldConfig {
    WorldConfig {
        seed,
        ticks_per_day,
        ..Default::default()
    }
}

/// Walkable and reachable on foot from `from` (not across a river or range).
fn on_foot(t: &srishti_domain::TerrainGrid, from: Position, p: Position) -> bool {
    t.walkable(p.x, p.y) && crate::nav::Regions::build(t).reachable(from, p)
}

fn day(sim: &Simulation) -> u64 {
    u64::from(sim.config().ticks_per_day)
}

#[test]
fn create_emits_world_created() {
    let mut sim = Simulation::create("w", small()).unwrap();
    let ev = sim.drain_events();
    assert_eq!(ev.len(), 1);
    assert!(matches!(ev[0].kind, EventKind::WorldCreated { .. }));
    assert!(sim.drain_events().is_empty());
}

#[test]
fn clock_advances_exactly() {
    let mut sim = Simulation::create("w", small()).unwrap();
    sim.step(1000);
    assert_eq!(sim.tick(), 1000);
    assert_eq!(sim.time().day, 1000 / 288);
}

#[test]
fn founders_have_inner_state() {
    let mut sim = Simulation::create("w", small()).unwrap();
    let humans: Vec<_> = sim
        .entities()
        .into_iter()
        .filter(|e| matches!(e.body, Body::Human { .. }))
        .collect();
    assert_eq!(humans.len(), 10);
    for h in &humans {
        let s = h.human.as_ref().expect("human state");
        assert_eq!(s.relations.ties.len(), 9, "founders know each other");
        assert!(s.life.lifespan_days > 365 * 30);
    }
}

#[test]
fn entities_move_and_act() {
    let mut sim = Simulation::create("w", small()).unwrap();
    let before = sim.entities();
    sim.step(200);
    let after = sim.entities();
    let moved = before
        .iter()
        .zip(&after)
        .filter(|(a, b)| a.locomotion.is_some() && a.position != b.position)
        .count();
    assert!(moved > 5, "only {moved} entities moved");
    let busy = after
        .iter()
        .filter_map(|e| e.human.as_ref())
        .filter(|h| !h.activity.reason.is_empty())
        .count();
    assert!(busy > 0, "no human has chosen an activity");
}

#[test]
fn same_seed_same_trajectory() {
    let mut a = Simulation::create("w", valley(9, 96)).unwrap();
    let mut b = Simulation::create("w", valley(9, 96)).unwrap();
    a.step(96 * 20);
    b.step(96 * 20);
    assert_eq!(a.snapshot().unwrap(), b.snapshot().unwrap());
    assert_eq!(a.drain_events(), b.drain_events());
}

#[test]
fn snapshot_restore_continues_identically() {
    let mut straight = Simulation::create("w", valley(5, 96)).unwrap();
    straight.step(96 * 25);
    let mut split = Simulation::create("w", valley(5, 96)).unwrap();
    split.step(96 * 11 + 17);
    let snap = split.snapshot().unwrap();
    let json = serde_json::to_string(&snap).unwrap();
    let mut restored = Simulation::restore(serde_json::from_str(&json).unwrap()).unwrap();
    restored.step(96 * 14 - 17);
    assert_eq!(straight.snapshot().unwrap(), restored.snapshot().unwrap());
}

#[test]
fn schema_1_snapshot_is_upgraded() {
    let mut sim = Simulation::create("w", small()).unwrap();
    sim.step(50);
    let mut snap = sim.snapshot().unwrap();
    snap.schema_version = 1;
    for e in &mut snap.entities {
        e.human = None;
        e.animal = None;
    }
    snap.names.clear();
    let mut a = Simulation::restore(snap.clone()).unwrap();
    let mut b = Simulation::restore(snap).unwrap();
    assert!(
        a.entities()
            .iter()
            .all(|e| !matches!(e.body, Body::Human { .. }) || e.human.is_some())
    );
    a.step(500);
    b.step(500);
    assert_eq!(
        a.snapshot().unwrap(),
        b.snapshot().unwrap(),
        "upgrade must be deterministic"
    );
}

#[test]
fn restore_rejects_bad_schema() {
    let mut sim = Simulation::create("w", small()).unwrap();
    let mut snap = sim.snapshot().unwrap();
    snap.schema_version = 999;
    assert!(matches!(
        Simulation::restore(snap),
        Err(SimError::SchemaVersion { .. })
    ));
}

#[test]
fn founders_survive_the_first_month() {
    for seed in [3, 42] {
        let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
        sim.step(96 * 30);
        let deaths: Vec<_> = sim
            .drain_events()
            .into_iter()
            .filter(|e| matches!(e.kind, EventKind::Died { name: Some(_), .. }))
            .collect();
        assert!(deaths.is_empty(), "seed {seed}: {deaths:?}");
        let fed = sim
            .entities()
            .iter()
            .filter_map(|e| e.human.as_ref())
            .filter(|h| h.life.stats.meals > 0)
            .count();
        assert_eq!(fed, 10, "seed {seed}: everyone should have eaten");
    }
}

#[test]
fn resources_deplete_and_regenerate() {
    let mut sim = Simulation::create("w", small()).unwrap();
    sim.step(288 * 20);
    let events = sim.drain_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::ResourceDepleted { .. })),
        "nothing was depleted in 20 days"
    );
    for (i, e) in events.iter().enumerate() {
        assert_eq!(e.seq, i as u64, "event sequence numbers are gap-free");
    }
}

#[test]
fn interventions_need_a_mode_and_are_recorded() {
    let mut sim = Simulation::create("w", small()).unwrap();
    sim.drain_events();
    assert!(matches!(
        sim.intervene(Intervention::Bounty { days: 3 }),
        Err(SimError::NotAllowed(_))
    ));
    assert!(!sim.influenced());
    sim.set_intervention_mode(InterventionMode::Nature).unwrap();
    assert!(sim.influenced());
    assert!(
        sim.set_intervention_mode(InterventionMode::Observer)
            .is_err(),
        "mode cannot be lowered"
    );
    sim.intervene(Intervention::Drought { days: 2 }).unwrap();
    let land = sim
        .entities()
        .into_iter()
        .find(|e| matches!(e.body, Body::Human { .. }))
        .unwrap()
        .position;
    let before = sim.census().animals.values().sum::<u32>();
    sim.intervene(Intervention::SpawnAnimals {
        species: Species::Deer,
        count: 3,
        x: land.x,
        y: land.y,
    })
    .unwrap();
    assert_eq!(sim.census().animals.values().sum::<u32>(), before + 3);
    sim.intervene(Intervention::SpawnResource {
        kind: ResourceKind::Berries,
        x: land.x,
        y: land.y,
    })
    .unwrap();
    assert!(
        sim.intervene(Intervention::SpawnResource {
            kind: ResourceKind::Water,
            x: land.x,
            y: land.y
        })
        .is_err()
    );
    let kinds: Vec<_> = sim
        .drain_events()
        .into_iter()
        .map(|e| e.kind.name())
        .collect();
    assert_eq!(
        kinds,
        [
            "intervention_mode_changed",
            "intervened",
            "intervened",
            "intervened"
        ]
    );
    // The flag and mode survive a snapshot.
    let snap = sim.snapshot().unwrap();
    assert!(snap.influenced);
    assert_eq!(
        Simulation::restore(snap)
            .unwrap()
            .config()
            .intervention_mode,
        InterventionMode::Nature
    );
}

#[test]
fn many_days_keep_invariants() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    for _ in 0..40 {
        sim.step(day(&sim));
        check_invariants(&mut sim);
    }
    assert_eq!(sim.time().day, 40);
}

/// Phase 2 exit condition: people find out how to make things, repeat it, pass it on and put
/// up a building from gathered materials.
#[test]
fn crafts_are_discovered_and_shelter_is_built() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let (mut discovered, mut completed, mut started) = (BTreeSet::new(), 0, 0);
    for _ in 0..10 {
        sim.step(day(&sim) * 20);
        check_invariants(&mut sim);
        for e in sim.drain_events() {
            match e.kind {
                EventKind::Discovered {
                    recipe,
                    first_in_world: true,
                    ..
                } => {
                    discovered.insert(recipe);
                }
                EventKind::StructureStarted { .. } => started += 1,
                EventKind::StructureCompleted { builders, .. } => {
                    assert!(!builders.is_empty());
                    completed += 1;
                }
                _ => {}
            }
        }
    }
    let c = sim.census();
    assert!(
        discovered.contains("stone_tool"),
        "discovered {discovered:?}"
    );
    assert!(
        started >= 1 && completed >= 1,
        "started {started}, completed {completed}"
    );
    assert!(c.structures.values().sum::<u32>() >= 1);
    let reproduced = sim
        .entities()
        .iter()
        .filter_map(|e| e.human.as_ref())
        .flat_map(|h| h.knowledge.values())
        .any(|k| k.state >= srishti_domain::KnowledgeState::Reproduced);
    assert!(reproduced, "nobody repeated a technique");
    let spread = c.knowledge.values().max().copied().unwrap_or(0);
    assert!(
        spread >= 3,
        "knowledge stayed with too few people: {:?}",
        c.knowledge
    );
}

/// Phase 3 (social part): people remember, trust and recognise each other, hold goals, and
/// roles come from behaviour seen by others.
#[test]
fn social_life_and_roles_emerge() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let (mut roles, mut goals) = (0, 0);
    for _ in 0..12 {
        sim.step(day(&sim) * 30);
        for e in sim.drain_events() {
            match e.kind {
                EventKind::RoleRecognised { .. } => roles += 1,
                EventKind::GoalAdopted { .. } => goals += 1,
                _ => {}
            }
        }
    }
    assert!(roles >= 1, "no role was ever recognised");
    assert!(goals >= 10, "goals adopted: {goals}");
    let people: Vec<_> = sim
        .entities()
        .into_iter()
        .filter_map(|e| e.human.map(|h| (e.id, h)))
        .collect();
    assert!(
        people.iter().any(|(_, h)| h.memory.len() >= 5),
        "nobody remembers much"
    );
    assert!(
        people.iter().any(|(_, h)| h.social.reputation > 0.5),
        "nobody is trusted"
    );
    for (id, h) in &people {
        assert!(h.memory.len() <= systems::social::MEMORY_CAPACITY);
        for r in &h.social.roles {
            assert!(
                h.social.evidence.behaviour(*r) > 0.0,
                "{id} holds {r:?} without evidence"
            );
        }
        for t in h.relations.ties.values() {
            assert!((-1.0..=1.0).contains(&t.affinity) && (0.0..=1.0).contains(&t.trust));
        }
    }
    let chron = sim.chronicle();
    assert!(matches!(chron[0].kind, EventKind::WorldCreated { .. }));
    assert!(chron.iter().any(|e| matches!(
        e.kind,
        EventKind::Discovered {
            first_in_world: true,
            ..
        }
    )));
}

fn check_invariants(sim: &mut Simulation) {
    let ents = sim.entities();
    let ids: Vec<_> = ents.iter().map(|e| e.id).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "ids sorted and unique");
    let partners: BTreeMap<EntityId, Option<EntityId>> = ents
        .iter()
        .filter_map(|e| e.human.as_ref().map(|h| (e.id, h.relations.partner)))
        .collect();
    for e in &ents {
        match &e.body {
            Body::Resource {
                quantity,
                capacity,
                kind,
                ..
            } => {
                assert!(
                    *quantity >= 0.0 && *quantity <= *capacity + f32::EPSILON,
                    "{kind:?} {quantity}"
                );
                if *kind == ResourceKind::Water {
                    assert!(!sim.terrain().walkable(e.position.x, e.position.y));
                }
            }
            _ => assert!(
                sim.terrain().walkable(e.position.x, e.position.y),
                "{} in water",
                e.id
            ),
        }
        if let Body::Structure(st) = &e.body {
            assert!((0.0..=1.0).contains(&st.progress));
            for (k, n) in &st.delivered {
                assert!(
                    *n <= st.needed.get(k).copied().unwrap_or(0),
                    "over-delivered {k:?}"
                );
            }
            assert!(!st.complete || st.materials_complete());
        }
        if let Some(h) = &e.human {
            for v in [
                h.needs.hunger,
                h.needs.thirst,
                h.needs.fatigue,
                h.needs.social,
                h.vitals.health,
            ] {
                assert!((0.0..=1.0).contains(&v), "{} out of range: {v}", e.id);
            }
            if let Some(p) = h.relations.partner
                && let Some(back) = partners.get(&p)
            {
                assert_eq!(*back, Some(e.id), "partnership must be mutual");
            }
        }
    }
}

/// Thirty simulated years: the band persists, has children and grandchildren, and the world
/// stays consistent. Slow in debug builds; CI runs it with `--release -- --ignored`.
#[test]
#[ignore]
fn thirty_year_soak() {
    let mut sim = Simulation::create("w", valley(7, 48)).unwrap();
    let mut causes: BTreeMap<DeathCause, u32> = BTreeMap::new();
    let (mut taught, mut roles) = (0, 0);
    for _ in 0..30 {
        sim.step(day(&sim) * 365);
        check_invariants(&mut sim);
        for e in sim.drain_events() {
            match e.kind {
                EventKind::Died {
                    name: Some(_),
                    cause,
                    ..
                } => *causes.entry(cause).or_default() += 1,
                EventKind::Taught { .. } => taught += 1,
                EventKind::RoleRecognised { .. } => roles += 1,
                _ => {}
            }
        }
    }
    let c = sim.census();
    println!("after 30 years: {c:?}, human deaths by cause {causes:?}");
    assert!(c.humans >= 10, "band dwindled to {}", c.humans);
    assert!(c.max_generation >= 2, "no grandchildren");
    assert!(c.stats.human_births > 5);
    assert!(taught > 0, "nobody was ever taught");
    assert!(roles >= 3, "only {roles} roles recognised in 30 years");
    assert!(c.knowledge.len() >= 3, "knowledge {:?}", c.knowledge);
}

#[test]
fn deliberation_is_validated_and_recorded() {
    use srishti_domain::{DeliberationOutcome, GoalSource, Proposal, Trigger};
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    sim.step(day(&sim) * 20);
    sim.drain_events();
    let reqs = sim.deliberation_requests(4, 3.0);
    assert!(!reqs.is_empty(), "nobody wanted to think after 20 days");
    assert!(reqs.len() <= 4);
    let r = &reqs[0];
    let ctx = &r.context;
    assert!(ctx.age_years >= 14);
    assert!(ctx.people.len() <= 8 && ctx.memories.len() <= 6);
    assert!(!ctx.allowed_goals.is_empty());
    // Taken requests leave the waiting list.
    assert!(
        sim.deliberation_requests(100, 3.0)
            .iter()
            .all(|x| x.entity != r.entity)
    );

    let outcome = |result| DeliberationOutcome {
        entity: r.entity,
        trigger: r.trigger,
        model: "test".into(),
        prompt_version: 1,
        tokens_in: 10,
        tokens_out: 5,
        latency_ms: 1,
        result,
    };
    // A stranger as target is refused; nothing changes but the record.
    let before = sim.entity(r.entity).unwrap().human.unwrap().social.goal;
    let bad = Proposal {
        goal: srishti_domain::GoalKind::BeWithPeople,
        target: Some(EntityId(9_999_999)),
        explanation: "x".into(),
    };
    assert!(!sim.deliberate(outcome(Ok(bad))));
    let h = sim.entity(r.entity).unwrap().human.unwrap();
    assert_eq!(h.social.goal, before);
    assert!(!h.social.thought.as_ref().unwrap().accepted);

    // A valid proposal is adopted as a deliberated goal.
    let good = Proposal {
        goal: srishti_domain::GoalKind::BeWithPeople,
        target: ctx.people.first().map(|p| p.id),
        explanation: "I miss them\n".into(),
    };
    assert!(sim.deliberate(outcome(Ok(good))));
    let h = sim.entity(r.entity).unwrap().human.unwrap();
    let g = h.social.goal.unwrap();
    assert_eq!(g.source, GoalSource::Deliberated);
    assert_eq!(g.why, "I miss them");
    // A failed call is recorded, and the routine goal stands.
    assert!(!sim.deliberate(outcome(Err("timeout".into()))));
    let ev = sim.drain_events();
    let delib: Vec<_> = ev
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Deliberated {
                accepted,
                text,
                trigger,
                ..
            } => Some((*accepted, text.clone(), *trigger)),
            _ => None,
        })
        .collect();
    assert_eq!(delib.len(), 3);
    assert_eq!(
        delib.iter().map(|d| d.0).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert!(delib[0].1.contains("not a living person"), "{}", delib[0].1);
    assert!(matches!(
        delib[0].2,
        Trigger::Bereaved | Trigger::Quarrel | Trigger::Discovered | Trigger::Reconsider
    ));
    assert!(ev.iter().any(|e| matches!(
        e.kind,
        EventKind::GoalAdopted {
            source: GoalSource::Deliberated,
            ..
        }
    )));

    // Model assignment is recorded and survives a snapshot.
    sim.assign_model(r.entity, Some("scripted".into())).unwrap();
    assert!(sim.assign_model(EntityId(9_999_999), None).is_err());
    let snap = sim.snapshot().unwrap();
    let mut back = Simulation::restore(snap).unwrap();
    let h = back.entity(r.entity).unwrap().human.unwrap();
    assert_eq!(h.social.model.as_deref(), Some("scripted"));
    assert!(h.social.thought.is_some());
}

#[test]
fn people_do_not_stand_on_one_another() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    // Put everyone on one spot, then let them sort themselves out.
    let mut snap = sim.snapshot().unwrap();
    let spot = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .unwrap()
        .position;
    for e in snap.entities.iter_mut().filter(|e| e.human.is_some()) {
        e.position = spot;
    }
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(4);
    let crowded = |sim: &mut Simulation| {
        let hs: Vec<_> = sim
            .entities()
            .into_iter()
            .filter(|e| e.human.is_some())
            .map(|e| e.position)
            .collect();
        let mut n = 0;
        for i in 0..hs.len() {
            for j in (i + 1)..hs.len() {
                n += usize::from(hs[i].distance(hs[j]) < 0.2);
            }
        }
        n
    };
    assert_eq!(crowded(&mut sim), 0, "people still stacked after 4 ticks");
    for _ in 0..30 {
        sim.step(day(&sim) * 3);
        // Two who reach the same spot on a river bank in the same tick touch for that tick;
        // the next ticks part them.
        if crowded(&mut sim) > 0 {
            sim.step(2);
        }
        assert_eq!(crowded(&mut sim), 0);
    }
}

#[test]
fn a_settlement_emerges_with_homes_and_a_store() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    let mut founded = Vec::new();
    for _ in 0..8 {
        sim.step(day(&sim) * 90);
        for e in sim.drain_events() {
            if let EventKind::SettlementFounded {
                name, residents, ..
            } = e.kind
            {
                founded.push((name, residents));
            }
        }
    }
    assert!(!founded.is_empty(), "no settlement in two years");
    assert!(founded.iter().all(|f| f.1 >= 5));
    let places: Vec<_> = sim
        .settlements()
        .iter()
        .filter(|s| s.active())
        .cloned()
        .collect();
    assert!(!places.is_empty());
    let s = &places[0];
    assert!(s.residents.len() >= 2 && s.structures.len() >= 2);
    let people = sim.entities();
    let homes = people
        .iter()
        .filter_map(|e| e.human.as_ref())
        .filter(|h| h.social.home.is_some_and(|h| s.structures.contains(&h)))
        .count();
    assert_eq!(homes, s.residents.len());
    let census = sim.census();
    assert!(
        census.structures.get("store_pit").copied().unwrap_or(0) >= 1,
        "{census:?}"
    );
    assert!(census.stored_food > 0);
    assert!(
        sim.chronicle()
            .iter()
            .any(|e| matches!(e.kind, EventKind::SettlementFounded { .. }))
    );
    // Settlements and homes survive a snapshot.
    let snap = sim.snapshot().unwrap();
    assert_eq!(snap.schema_version, 6);
    let back = Simulation::restore(snap).unwrap();
    assert_eq!(back.settlements(), sim.settlements());
}

#[test]
fn votes_follow_trust_and_ties_go_to_reputation() {
    use crate::systems::governance::{PersonView, elect};
    use std::collections::BTreeMap;
    let view = |rep: f32, ties: &[(u64, f32)]| PersonView {
        age: 30.0,
        reputation: rep,
        competence: 0.0,
        quarrels: 0,
        knows: BTreeSet::new(),
        ties: ties
            .iter()
            .map(|(o, t)| (EntityId(*o), (*t, 0.0)))
            .collect(),
        kin: BTreeSet::new(),
    };
    let place = |residents: &[u64]| srishti_domain::Settlement {
        id: 1,
        name: "Testpur".into(),
        founded_tick: 0,
        center: srishti_domain::Position::new(0.0, 0.0),
        radius: 1.0,
        structures: vec![],
        residents: residents.iter().map(|r| EntityId(*r)).collect(),
        peak_residents: 0,
        stored_food: 0,
        quiet_days: 0,
        abandoned_tick: None,
        pressure: 0.0,
        office: None,
        election_tick: None,
        last_change_tick: None,
        elections: 0,
        factions: vec![],
        relations: vec![],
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
    };
    // 1 and 2 stand; 3, 4 and 5 trust 2 far more than 1.
    let mut people = BTreeMap::new();
    people.insert(EntityId(1), view(0.6, &[]));
    people.insert(EntityId(2), view(0.5, &[]));
    for v in 3..=5 {
        people.insert(EntityId(v), view(0.1, &[(1, 0.2), (2, 0.9)]));
    }
    let (winner, voters, tally) = elect(&place(&[1, 2, 3, 4, 5]), &people).unwrap();
    assert_eq!(winner, EntityId(2));
    assert_eq!(voters, 5);
    assert_eq!(tally.iter().map(|t| t.votes).sum::<u32>(), voters);
    assert_eq!(tally.len(), 3, "three candidates on the ballot");

    // Two candidates with one vote each: the more respected wins.
    let mut people = BTreeMap::new();
    people.insert(EntityId(1), view(0.4, &[]));
    people.insert(EntityId(2), view(0.7, &[]));
    let (winner, _, tally) = elect(&place(&[1, 2]), &people).unwrap();
    assert_eq!(winner, EntityId(2));
    assert!(tally.iter().all(|t| t.votes == 1));
    // Children do not stand or vote.
    let mut people = BTreeMap::new();
    people.insert(
        EntityId(1),
        PersonView {
            age: 9.0,
            ..view(0.9, &[])
        },
    );
    assert!(elect(&place(&[1]), &people).is_none());
}

#[test]
fn a_settlement_chooses_a_leader_who_sets_a_priority() {
    let mut config = valley(42, 96);
    config.governance.term_days = 60;
    let mut sim = Simulation::create("w", config).unwrap();
    let mut proposed = 0;
    let mut elected = None;
    let mut ended = Vec::new();
    for _ in 0..12 {
        sim.step(day(&sim) * 30);
        for e in sim.drain_events() {
            match e.kind {
                EventKind::LeadershipProposed { .. } => proposed += 1,
                EventKind::LeaderElected {
                    leader,
                    voters,
                    tally,
                    ..
                } if elected.is_none() => {
                    assert!(proposed > 0, "a vote without a proposal");
                    assert_eq!(tally.iter().map(|t| t.votes).sum::<u32>(), voters);
                    assert!(tally.iter().any(|t| t.candidate == leader));
                    elected = Some(leader);
                }
                EventKind::LeadershipEnded { reason, .. } => ended.push(reason),
                _ => {}
            }
        }
        if elected.is_some() && !ended.is_empty() {
            break;
        }
    }
    assert!(elected.is_some(), "no leader in a year");
    assert!(
        ended.iter().any(|r| r == "term ended"),
        "a 60-day term should end: {ended:?}"
    );

    // Whoever leads now is asked what the place should focus on.
    let s = sim
        .settlements()
        .iter()
        .find(|s| s.office.is_some() || s.election_tick.is_some())
        .cloned()
        .unwrap();
    if s.office.is_none() {
        sim.step(day(&sim) * 4);
    }
    sim.step(1);
    let leader = sim
        .settlements()
        .iter()
        .find_map(|s| s.office.clone())
        .unwrap()
        .leader;
    let reqs = sim.deliberation_requests(1000, 3.0);
    let r = reqs
        .iter()
        .find(|r| r.entity == leader && r.trigger == Trigger::Lead)
        .expect("the leader deliberates");
    let brief = r.context.leads.as_ref().unwrap();
    assert!(brief.residents >= 2);
    assert_eq!(r.context.allowed_goals, srishti_domain::PRIORITIES.to_vec());

    let outcome = |entity, goal| DeliberationOutcome {
        entity,
        trigger: Trigger::Lead,
        model: "scripted".into(),
        prompt_version: 2,
        tokens_in: 0,
        tokens_out: 0,
        latency_ms: 0,
        result: Ok(Proposal {
            goal,
            target: None,
            explanation: "We need roofs.".into(),
        }),
    };
    // Exploring is not a priority, and only the leader can set one.
    assert!(!sim.deliberate(outcome(leader, GoalKind::Explore)));
    let other = sim
        .settlements()
        .iter()
        .flat_map(|s| s.residents.clone())
        .find(|r| *r != leader)
        .unwrap();
    assert!(!sim.deliberate(outcome(other, GoalKind::BuildShelter)));
    assert!(sim.deliberate(outcome(leader, GoalKind::BuildShelter)));
    let office = sim
        .settlements()
        .iter()
        .find_map(|s| s.office.clone())
        .unwrap();
    assert_eq!(office.priority, Some(GoalKind::BuildShelter));
    let events = sim.drain_events();
    assert!(events.iter().any(|e| matches!(
        e.kind,
        EventKind::PriorityChosen {
            priority: GoalKind::BuildShelter,
            ..
        }
    )));
    // The leader's own goal is not replaced by the settlement's priority.
    assert!(!events.iter().any(|e| matches!(
        e.kind,
        EventKind::GoalAdopted { entity, source: GoalSource::Deliberated, .. } if entity == leader
    )));
    assert!(
        sim.chronicle()
            .iter()
            .any(|e| matches!(e.kind, EventKind::LeaderElected { .. }))
    );
    // Recorded between ticks and drained at once, as the host does: still chronicled.
    assert!(
        sim.chronicle()
            .iter()
            .any(|e| matches!(e.kind, EventKind::PriorityChosen { .. }))
    );
    let back = Simulation::restore(sim.snapshot().unwrap()).unwrap();
    assert_eq!(back.settlements(), sim.settlements());
}

/// A finished field record at `pos`, sown at `tick`.
fn field_at(id: EntityId, pos: Position, tick: u64) -> EntityRecord {
    let book = crate::recipes::Book::load();
    let spec = book.get("field").unwrap().structure.clone().unwrap();
    EntityRecord {
        id,
        position: pos,
        body: srishti_domain::Body::Structure(Box::new(srishti_domain::StructureState {
            kind: "field".into(),
            delivered: spec.materials.clone(),
            needed: spec.materials,
            progress: 1.0,
            condition: 1.0,
            capacity: 0,
            complete: true,
            founder: id,
            builders: Vec::new(),
            stock: Default::default(),
            store_capacity: 0,
            crop: Some(srishti_domain::Crop::sown(tick)),
            pen_capacity: 0,
            given: Default::default(),
            taken: Default::default(),
            records: Default::default(),
        })),
        locomotion: None,
        human: None,
        animal: None,
    }
}

fn crop_of(sim: &mut Simulation, id: EntityId) -> Option<srishti_domain::Crop> {
    sim.entity(id).and_then(|e| match e.body {
        srishti_domain::Body::Structure(st) => st.crop,
        _ => None,
    })
}

#[test]
fn a_tended_field_by_water_ripens_and_a_neglected_one_goes_wild() {
    use crate::rules::*;
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    // Nobody about, so only the test tends the fields.
    snap.entities
        .retain(|e| matches!(e.body, srishti_domain::Body::Resource { .. }));
    let waters: Vec<Position> = snap
        .entities
        .iter()
        .filter(|e| {
            matches!(
                e.body,
                srishti_domain::Body::Resource {
                    kind: ResourceKind::Water,
                    ..
                }
            )
        })
        .map(|e| e.position)
        .collect();
    let terrain = snap.terrain.clone();
    let walk = |p: &Position| terrain.walkable(p.x, p.y);
    let wet = (0..terrain.width)
        .flat_map(|x| {
            (0..terrain.height).map(move |y| Position::new(x as f32 + 0.5, y as f32 + 0.5))
        })
        .find(|p| walk(p) && waters.iter().any(|w| w.distance(*p) <= 2.5))
        .unwrap();
    let dry = (0..terrain.width)
        .flat_map(|x| {
            (0..terrain.height).map(move |y| Position::new(x as f32 + 0.5, y as f32 + 0.5))
        })
        .find(|p| {
            walk(p)
                && waters
                    .iter()
                    .all(|w| w.distance(*p) > FIELD_WATER_RANGE + 2.0)
        })
        .unwrap();
    let (a, b) = (
        EntityId(snap.next_entity_id),
        EntityId(snap.next_entity_id + 1),
    );
    snap.next_entity_id += 2;
    snap.entities.push(field_at(a, wet, snap.tick));
    snap.entities.push(field_at(b, dry, snap.tick));
    let mut sim = Simulation::restore(snap).unwrap();
    let d = day(&sim);
    let mut wild = 0;

    // Tend the wet field every two days through spring: it ripens in about 45 / 1.2 days.
    let mut ripe_on = None;
    for n in 1..=60 {
        sim.step(d);
        if n % 2 == 0 {
            wild += sim
                .drain_events()
                .iter()
                .filter(|e| matches!(e.kind, EventKind::FieldWentWild { .. }))
                .count();
            let mut snap = sim.snapshot().unwrap();
            for e in &mut snap.entities {
                if e.id == a
                    && let srishti_domain::Body::Structure(st) = &mut e.body
                {
                    st.crop.as_mut().unwrap().tended_tick = snap.tick;
                }
            }
            sim = Simulation::restore(snap).unwrap();
        }
        if ripe_on.is_none() && crop_of(&mut sim, a).unwrap().ripe > 0 {
            ripe_on = Some(n);
        }
    }
    let ripe_on = ripe_on.expect("a tended, watered field ripens in spring");
    assert!((30..=45).contains(&ripe_on), "ripened on day {ripe_on}");
    assert_eq!(crop_of(&mut sim, a).unwrap().ripe, FIELD_YIELD);
    let dry_crop = crop_of(&mut sim, b).unwrap();
    assert!(dry_crop.ripe == 0 && dry_crop.growth < 0.5, "{dry_crop:?}");

    // Left alone, both go back to wild bushes (the dry one, never tended, already has).
    sim.step(d * (FIELD_WILD_DAYS + 1));
    assert!(sim.entity(a).is_none() && sim.entity(b).is_none());
    wild += sim
        .drain_events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::FieldWentWild { .. }))
        .count();
    assert_eq!(wild, 2);
    let bushes = sim
        .entities()
        .into_iter()
        .filter(|e| {
            matches!(
                e.body,
                srishti_domain::Body::Resource {
                    kind: ResourceKind::Berries,
                    ..
                }
            ) && (e.position.distance(wet) < 0.01 || e.position.distance(dry) < 0.01)
        })
        .count();
    assert_eq!(bushes, 2);
}

#[test]
fn people_pick_a_ripe_field_nearby() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let near = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .unwrap()
        .position;
    let spot = (0..60)
        .map(|i| {
            let (a, d) = (i as f32 * 0.7, 2.0 + (i % 12) as f32 * 0.5);
            Position::new(near.x + a.cos() * d, near.y + a.sin() * d)
        })
        .find(|p| on_foot(&snap.terrain, near, *p))
        .unwrap();
    let id = EntityId(snap.next_entity_id);
    snap.next_entity_id += 1;
    let mut f = field_at(id, spot, snap.tick);
    if let srishti_domain::Body::Structure(st) = &mut f.body {
        let c = st.crop.as_mut().unwrap();
        c.growth = 1.0;
        c.ripe = crate::rules::FIELD_YIELD;
    }
    snap.entities.push(f);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim) * 4);
    let picked: u32 = sim
        .drain_events()
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::Harvested { field, amount, .. } if field == id => Some(amount),
            _ => None,
        })
        .sum();
    assert!(picked > 0, "nobody picked the field");
    let crop = crop_of(&mut sim, id).unwrap();
    if crop.harvests == 0 {
        assert_eq!(crop.ripe + picked, crate::rules::FIELD_YIELD);
    } else {
        assert!(picked >= crate::rules::FIELD_YIELD && crop.ripe == 0);
    }
}

#[test]
fn a_pen_keeps_tame_animals_that_breed_there() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    // No people or wild animals, so only the pen's herd is about.
    snap.entities.retain(|e| {
        !matches!(
            e.body,
            srishti_domain::Body::Human { .. } | srishti_domain::Body::Animal { .. }
        )
    });
    let water: Vec<Position> = snap
        .entities
        .iter()
        .filter(|e| {
            matches!(
                e.body,
                srishti_domain::Body::Resource {
                    kind: ResourceKind::Water,
                    ..
                }
            )
        })
        .map(|e| e.position)
        .collect();
    let terrain = snap.terrain.clone();
    let spot = (0..terrain.width)
        .flat_map(|x| {
            (0..terrain.height).map(move |y| Position::new(x as f32 + 0.5, y as f32 + 0.5))
        })
        // Open ground all round, so the herd has room to graze by the pen.
        .find(|p| {
            (-3..=3).all(|dy| (-3..=3).all(|dx| terrain.walkable(p.x + dx as f32, p.y + dy as f32)))
                && water.iter().any(|w| w.distance(*p) <= 4.0)
        })
        .unwrap();
    let pen = EntityId(snap.next_entity_id);
    snap.next_entity_id += 1;
    let mut rec = field_at(pen, spot, snap.tick);
    if let srishti_domain::Body::Structure(st) = &mut rec.body {
        st.kind = "pen".into();
        st.crop = None;
        st.pen_capacity = 6;
    }
    snap.entities.push(rec);
    let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(3);
    for (i, sex) in [Sex::Female, Sex::Female, Sex::Male]
        .into_iter()
        .enumerate()
    {
        let id = EntityId(snap.next_entity_id);
        snap.next_entity_id += 1;
        let mut state = crate::genetics::new_animal_state(&mut rng, Species::Boar, 1, None);
        state.tame = Some(srishti_domain::Tameness {
            level: 1.0,
            keeper: None,
            pen: Some(pen),
        });
        snap.entities.push(EntityRecord {
            id,
            position: Position::new(spot.x + i as f32 * 0.3, spot.y),
            body: srishti_domain::Body::Animal {
                species: Species::Boar,
                sex,
                birth_tick: -(4 * 365 * i64::from(snap.config.ticks_per_day)),
            },
            locomotion: Some(Locomotion {
                speed: Species::Boar.speed(),
                target: None,
                idle_ticks: 0,
                path: Vec::new(),
            }),
            human: None,
            animal: Some(Box::new(state)),
        });
    }
    let mut sim = Simulation::restore(snap).unwrap();
    // Spring and summer: they stay near the pen, and the sows farrow there.
    for _ in 0..12 {
        sim.step(day(&sim) * 15);
        for e in sim.entities() {
            if let Some(a) = &e.animal
                && a.tame.is_some_and(|t| t.pen == Some(pen))
                && a.activity.kind == srishti_domain::ActivityKind::Idle
                // One that has just run from a wolf wandering in goes back next.
                && a.activity.reason != "startled"
            {
                assert!(e.position.distance(spot) <= 3.5, "{} strayed", e.id);
            }
        }
    }
    let kept: Vec<_> = sim
        .entities()
        .into_iter()
        .filter(|e| {
            e.animal
                .as_ref()
                .is_some_and(|a| a.tame.is_some_and(|t| t.pen == Some(pen)))
        })
        .collect();
    assert!(kept.len() > 3, "no births in the pen ({} kept)", kept.len());
    assert!(kept.len() <= 6, "pen over capacity ({})", kept.len());
    // Kept animals survive a snapshot.
    let snap = sim.snapshot().unwrap();
    let mut back = Simulation::restore(snap).unwrap();
    assert_eq!(
        back.entities()
            .into_iter()
            .filter(|e| e.animal.as_ref().is_some_and(|a| a.tame.is_some()))
            .count(),
        sim.entities()
            .into_iter()
            .filter(|e| e.animal.as_ref().is_some_and(|a| a.tame.is_some()))
            .count()
    );
}

#[test]
fn someone_who_knows_about_pens_hand_feeds_a_young_animal() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let keeper = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .unwrap();
    // One person, and one young boar close by.
    snap.entities.retain(|e| {
        e.id == keeper.0
            || !matches!(
                e.body,
                srishti_domain::Body::Human { .. } | srishti_domain::Body::Animal { .. }
            )
    });
    let tick = snap.tick;
    let tpd = i64::from(snap.config.ticks_per_day);
    for e in &mut snap.entities {
        if let Some(h) = e.human.as_mut() {
            for (id, state) in [
                ("field", srishti_domain::KnowledgeState::Reproduced),
                ("pen", srishti_domain::KnowledgeState::Hypothesised),
            ] {
                h.knowledge
                    .insert(id.into(), srishti_domain::Knowledge::new(state, tick));
            }
            h.personality.empathy = 1.0;
            h.inventory.add(ResourceKind::Berries, 8, 40);
        }
    }
    let boar = EntityId(snap.next_entity_id);
    snap.next_entity_id += 1;
    let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(5);
    let state = crate::genetics::new_animal_state(&mut rng, Species::Boar, 1, None);
    let at = (0..120)
        .map(|i| {
            let (a, d) = (i as f32 * 0.7, 3.0 + (i % 12) as f32 * 0.5);
            Position::new(keeper.1.x + a.cos() * d, keeper.1.y + a.sin() * d)
        })
        .find(|p| on_foot(&snap.terrain, keeper.1, *p) && p.distance(keeper.1) >= 3.0)
        .unwrap();
    snap.entities.push(EntityRecord {
        id: boar,
        position: at,
        body: srishti_domain::Body::Animal {
            species: Species::Boar,
            sex: Sex::Female,
            birth_tick: tick as i64 - 60 * tpd,
        },
        locomotion: Some(Locomotion {
            speed: Species::Boar.speed(),
            target: None,
            idle_ticks: 0,
            path: Vec::new(),
        }),
        human: None,
        animal: Some(Box::new(state)),
    });
    snap.entities.sort_by_key(|e| e.id);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim) * 30);
    let tame = sim
        .entity(boar)
        .and_then(|e| e.animal)
        .and_then(|a| a.tame)
        .expect("the boar was fed");
    assert_eq!(tame.keeper, Some(keeper.0));
    assert!(tame.level >= crate::rules::UNAFRAID, "{tame:?}");
}

/// A finished building of `kind` at `pos`.
fn built(id: EntityId, pos: Position, kind: &str) -> EntityRecord {
    let book = crate::recipes::Book::load();
    let spec = book.get(kind).unwrap().structure.clone().unwrap();
    EntityRecord {
        id,
        position: pos,
        body: srishti_domain::Body::Structure(Box::new(srishti_domain::StructureState {
            kind: kind.into(),
            delivered: spec.materials.clone(),
            needed: spec.materials,
            progress: 1.0,
            condition: 1.0,
            capacity: spec.capacity,
            complete: true,
            founder: id,
            builders: Vec::new(),
            stock: Default::default(),
            store_capacity: spec.store,
            crop: None,
            pen_capacity: spec.pen,
            given: Default::default(),
            taken: Default::default(),
            records: Default::default(),
        })),
        locomotion: None,
        human: None,
        animal: None,
    }
}

#[test]
fn a_potter_fires_pots_at_the_kiln_and_takes_them_to_the_store() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let potter = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .unwrap();
    snap.entities
        .retain(|e| e.id == potter.0 || !matches!(e.body, srishti_domain::Body::Human { .. }));
    let tick = snap.tick;
    for e in &mut snap.entities {
        if let Some(h) = e.human.as_mut() {
            for id in ["brick", "kiln", "pot", "lean_to", "store_pit"] {
                h.knowledge.insert(
                    id.into(),
                    srishti_domain::Knowledge::new(
                        srishti_domain::KnowledgeState::Reproduced,
                        tick,
                    ),
                );
            }
            h.knowledge.get_mut("pot").unwrap().conditions =
                vec![srishti_domain::Condition::AtKiln];
            h.personality.patience = 1.0;
            h.inventory.add(ResourceKind::Clay, 4, 40);
            h.inventory.add(ResourceKind::Wood, 2, 40);
        }
    }
    let spot = |d: f32| {
        (0..40)
            .map(|i| {
                let a = i as f32 * 0.7;
                Position::new(potter.1.x + a.cos() * d, potter.1.y + a.sin() * d)
            })
            .find(|p| on_foot(&snap.terrain, potter.1, *p))
            .unwrap()
    };
    let (kiln, store) = (
        EntityId(snap.next_entity_id),
        EntityId(snap.next_entity_id + 1),
    );
    snap.next_entity_id += 2;
    snap.entities.push(built(kiln, spot(4.0), "kiln"));
    snap.entities.push(built(store, spot(7.0), "store_pit"));
    snap.entities.sort_by_key(|e| e.id);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim) * 20);
    let st = match sim.entity(store).unwrap().body {
        srishti_domain::Body::Structure(st) => st,
        _ => unreachable!(),
    };
    let pots = st.stock.get(&ResourceKind::Pot).copied().unwrap_or(0);
    assert!(pots >= 1, "no pot reached the store: {st:?}");
    assert_eq!(st.store_capacity, 40 + pots * crate::rules::POT_STORE);
}

fn structure_of(sim: &mut Simulation, id: EntityId) -> Option<srishti_domain::StructureState> {
    sim.entity(id).and_then(|e| match e.body {
        srishti_domain::Body::Structure(st) => Some(*st),
        _ => None,
    })
}

/// One person, alone, with `knows` proven and `carry` in hand, and the given buildings
/// placed at increasing distances.
fn alone_with(
    seed: u64,
    knows: &[&str],
    carry: &[(ResourceKind, u32)],
    buildings: &[(&str, f32, f32)],
) -> (Simulation, EntityId, Vec<EntityId>) {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let me = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .unwrap();
    snap.entities
        .retain(|e| e.id == me.0 || !matches!(e.body, srishti_domain::Body::Human { .. }));
    let tick = snap.tick;
    for e in &mut snap.entities {
        if let Some(h) = e.human.as_mut() {
            for id in knows {
                h.knowledge.insert(
                    (*id).into(),
                    srishti_domain::Knowledge::new(
                        srishti_domain::KnowledgeState::Reproduced,
                        tick,
                    ),
                );
            }
            for (k, n) in carry {
                h.inventory.add(*k, *n, 40);
            }
            h.personality.empathy = 1.0;
            h.personality.patience = 1.0;
        }
    }
    let mut ids = Vec::new();
    for (kind, d, condition) in buildings {
        let at = (0..60)
            .map(|i| {
                let a = i as f32 * 0.7;
                Position::new(me.1.x + a.cos() * d, me.1.y + a.sin() * d)
            })
            .find(|p| on_foot(&snap.terrain, me.1, *p))
            .unwrap();
        let id = EntityId(snap.next_entity_id);
        snap.next_entity_id += 1;
        let mut b = built(id, at, kind);
        if let srishti_domain::Body::Structure(st) = &mut b.body {
            st.condition = *condition;
        }
        snap.entities.push(b);
        ids.push(id);
    }
    snap.entities.sort_by_key(|e| e.id);
    (Simulation::restore(snap).unwrap(), me.0, ids)
}

#[test]
fn a_worn_hut_is_repaired_with_bricks() {
    let (mut sim, _, ids) = alone_with(
        42,
        &["brick", "lean_to", "brick_hut"],
        &[(ResourceKind::Brick, 3)],
        &[("brick_hut", 4.0, 0.4)],
    );
    sim.step(day(&sim) * 5);
    let hut = structure_of(&mut sim, ids[0]).unwrap();
    assert!(hut.condition >= 0.65, "{}", hut.condition);
}

#[test]
fn a_neglected_building_falls_to_ruin_and_is_salvaged() {
    let (mut sim, _, ids) = alone_with(
        42,
        &["lean_to"],
        &[],
        &[("lean_to", 45.0, 0.001), ("store_pit", 45.0, 1.0)],
    );
    let (ruin, store) = (ids[0], ids[1]);
    sim.step(day(&sim) + 1);
    let st = structure_of(&mut sim, ruin).expect("still there");
    assert_eq!(st.condition, 0.0);
    // Half of 6 wood and 4 fibre is left.
    assert_eq!(st.delivered.get(&ResourceKind::Wood), Some(&3));
    assert_eq!(st.delivered.get(&ResourceKind::Fibre), Some(&2));
    let events = sim.drain_events();
    assert!(events.iter().any(
        |e| matches!(&e.kind, EventKind::StructureRuined { entity, structure } if *entity == ruin && structure == "lean_to")
    ));
    assert_eq!(sim.census().ruins, 1);
    let _ = store;

    // Someone who needs wood for a lean-to takes it from a ruin rather than the forest.
    let (mut sim, me, ids) = alone_with(42, &["lean_to"], &[], &[("lean_to", 6.0, 0.0)]);
    // A building site nearby that wants wood and fibre.
    let mut snap = sim.snapshot().unwrap();
    let pos = snap.entities.iter().find(|e| e.id == me).unwrap().position;
    let site = EntityId(snap.next_entity_id);
    snap.next_entity_id += 1;
    let at = (0..60)
        .map(|i| {
            Position::new(
                pos.x + (i as f32 * 0.7).cos() * 3.0,
                pos.y + (i as f32 * 0.7).sin() * 3.0,
            )
        })
        .find(|p| on_foot(&snap.terrain, pos, *p))
        .unwrap();
    let mut b = built(site, at, "lean_to");
    if let srishti_domain::Body::Structure(st) = &mut b.body {
        st.complete = false;
        st.progress = 0.0;
        st.delivered.clear();
    }
    snap.entities.push(b);
    snap.entities.sort_by_key(|e| e.id);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim) * 6);
    let left = structure_of(&mut sim, ids[0]);
    assert!(
        left.as_ref()
            .is_none_or(|r| r.delivered.values().sum::<u32>() < 5),
        "the ruin was not salvaged: {left:?}"
    );
    let events = sim.drain_events();
    if left.is_none() {
        assert!(events.iter().any(
            |e| matches!(&e.kind, EventKind::RuinCleared { entity, .. } if *entity == ids[0])
        ));
    }
}

/// A hungry thief and a home-owner beside a full home with no other food about. The owner
/// holds the norm that others' stores are theirs at `norm`. Returns the thief, the owner,
/// the owner's (affinity, trust) in the thief before, the theft event, the events of that
/// tick and the next, and the owner then.
fn robbery(
    norm: f32,
) -> (
    EntityId,
    EntityId,
    (f32, f32),
    srishti_domain::HistoryEvent,
    Vec<srishti_domain::HistoryEvent>,
    srishti_domain::HumanState,
) {
    let sim = Simulation::create("w", valley(42, 96)).unwrap();
    let mut snap = {
        let mut s = sim;
        s.snapshot().unwrap()
    };
    let people: Vec<(EntityId, Position)> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .take(2)
        .collect();
    let (thief, owner) = (people[0].0, people[1].0);
    snap.entities.retain(|e| {
        e.id == thief || e.id == owner || !matches!(e.body, srishti_domain::Body::Human { .. })
    });
    // No berries anywhere: the only food is in the owner's home.
    snap.entities.retain(|e| {
        !matches!(
            e.body,
            srishti_domain::Body::Resource {
                kind: ResourceKind::Berries,
                ..
            }
        )
    });
    let home = EntityId(snap.next_entity_id);
    snap.next_entity_id += 1;
    let at = (0..60)
        .map(|i| {
            let a = i as f32 * 0.7;
            Position::new(people[0].1.x + a.cos() * 3.0, people[0].1.y + a.sin() * 3.0)
        })
        .find(|p| on_foot(&snap.terrain, people[0].1, *p))
        .unwrap();
    let mut hut = built(home, at, "brick_hut");
    if let srishti_domain::Body::Structure(st) = &mut hut.body {
        st.store_capacity = 12;
        st.stock.insert(ResourceKind::Berries, 12);
    }
    snap.entities.push(hut);
    for e in &mut snap.entities {
        if e.id == owner {
            e.position = at;
        }
        if let Some(h) = e.human.as_mut() {
            h.inventory = Default::default();
            if e.id == thief {
                h.needs.hunger = 0.9;
                h.personality.empathy = 0.0;
                h.personality.aggression = 1.0;
            } else {
                h.social.home = Some(home);
                h.needs.hunger = 0.0;
                if norm > 0.0 {
                    h.social
                        .norms
                        .insert(srishti_domain::Norm::LeaveOthersStores, norm);
                }
            }
        }
    }
    snap.entities.sort_by_key(|e| e.id);
    // The pair may already know each other from the founding band.
    let before = snap
        .entities
        .iter()
        .find(|e| e.id == owner)
        .and_then(|e| e.human.as_ref())
        .and_then(|h| h.relations.ties.get(&thief))
        .map_or((0.0, 0.3), |t| (t.affinity, t.trust));
    let mut sim = Simulation::restore(snap).unwrap();
    let mut stole = None;
    let mut after = Vec::new();
    for _ in 0..(day(&sim) * 2) {
        sim.step(1);
        let events = sim.drain_events();
        if let Some(e) = events
            .iter()
            .find(|e| matches!(e.kind, EventKind::Stole { .. }))
        {
            stole = Some(e.clone());
            after = events;
            break;
        }
    }
    let Some(ev) = stole else {
        panic!("nobody took food from the home");
    };
    sim.step(1);
    after.extend(sim.drain_events());
    let o = sim.entity(owner).unwrap().human.unwrap();
    (thief, owner, before, ev, after, *o)
}

#[test]
fn taking_from_another_home_is_remembered_by_those_who_see_it() {
    let (thief, owner, before, ev, _, o) = robbery(0.0);
    let EventKind::Stole {
        thief: t,
        noticed_by,
        amount,
        ..
    } = ev.kind
    else {
        unreachable!()
    };
    assert_eq!(t, thief);
    assert!(amount > 0);
    assert_eq!(noticed_by, vec![owner]);
    let tie = o
        .relations
        .ties
        .get(&thief)
        .expect("the owner knows the thief now");
    assert!(
        tie.trust <= (before.1 - 0.3_f32).max(0.0) && tie.affinity <= before.0 - 0.25,
        "{before:?} -> {tie:?}"
    );
    assert!(
        o.memory
            .iter()
            .any(|m| m.kind == srishti_domain::MemoryKind::Robbed && m.about == Some(thief))
    );
    // Being robbed teaches the norm (M5d).
    let learned = o
        .social
        .norms
        .get(&srishti_domain::Norm::LeaveOthersStores)
        .copied()
        .unwrap_or(0.0);
    assert!(learned >= 0.3, "norm after a theft {learned}");
}

#[test]
fn a_thief_loses_more_with_those_who_hold_the_norm() {
    let (thief, owner, before, _, after, o) = robbery(1.0);
    let tie = o.relations.ties.get(&thief).unwrap();
    // The plain loss (0.3 trust) plus the norm's (0.3 at full strength).
    assert!(
        tie.trust <= (before.1 - 0.55_f32).max(0.0) && tie.affinity <= before.0 - 0.5,
        "{before:?} -> {tie:?}"
    );
    let broken: Vec<_> = after
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::NormBroken {
                entity,
                norm,
                seen_by,
            } => Some((*entity, *norm, seen_by.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        broken,
        vec![(thief, srishti_domain::Norm::LeaveOthersStores, vec![owner])]
    );
}

/// Six people alone in a ring around a starving wolf with nothing else to eat, at midday.
/// Returns how often the wolf bites someone in a day, or None if the seed has no wolf.
fn wolf_ring(seed: u64, speech: bool) -> Option<u32> {
    let cfg = WorldConfig {
        speech,
        ..valley(seed, 1440)
    };
    let mut sim = Simulation::create("w", cfg).unwrap();
    sim.step(720);
    let mut snap = sim.snapshot().unwrap();
    let (wolf, at) = snap.entities.iter().find_map(|e| match e.body {
        srishti_domain::Body::Animal {
            species: Species::Wolf,
            ..
        } => Some((e.id, e.position)),
        _ => None,
    })?;
    let people: Vec<EntityId> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| e.id)
        .take(6)
        .collect();
    let spots: Vec<Position> = (0..360)
        .map(|d| {
            let a = (d as f32).to_radians();
            Position::new(at.x + a.cos() * 18.0, at.y + a.sin() * 18.0)
        })
        .filter(|p| on_foot(&snap.terrain, at, *p))
        .collect();
    let mut placed: Vec<Position> = Vec::new();
    for p in spots {
        if placed.len() < people.len() && placed.iter().all(|q| q.distance(p) > 6.0) {
            placed.push(p);
        }
    }
    if placed.len() < people.len() {
        return None;
    }
    snap.entities.retain(|e| match &e.body {
        srishti_domain::Body::Human { .. } => people.contains(&e.id),
        srishti_domain::Body::Animal { .. } => e.id == wolf,
        _ => true,
    });
    for e in &mut snap.entities {
        if let Some(i) = people.iter().position(|p| *p == e.id) {
            e.position = placed[i];
            let h = e.human.as_mut().unwrap();
            h.vitals.health = 1.0;
            h.needs = Default::default();
            h.activity = Default::default();
            h.social.lore.clear();
        }
        if e.id == wolf {
            let a = e.animal.as_mut().unwrap();
            a.needs.hunger = 0.99;
            a.needs.thirst = 0.0;
            a.needs.fatigue = 0.0;
            a.activity = Default::default();
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    // Count the wolf's bites: health falling by a fifth or more in one tick.
    let mut health: Vec<f32> = vec![1.0; people.len()];
    let mut bites = 0;
    // The first three hours: the wolf's approach.
    for _ in 0..day(&sim) / 8 {
        sim.step(1);
        for (i, p) in people.iter().enumerate() {
            let now = sim
                .entity(*p)
                .and_then(|e| e.human)
                .map_or(0.0, |h| h.vitals.health);
            if health[i] - now >= 0.2 {
                bites += 1;
            }
            health[i] = now;
        }
    }
    Some(bites)
}

#[test]
fn a_warning_call_spares_people_from_a_hungry_wolf() {
    // Bites are rare, so many seeds are needed to see the gap clear of chance (sim 0.26:
    // 10 bites with warnings against 21 without, over 118 seeds).
    let (mut with, mut without, mut runs) = (0, 0, 0);
    for seed in 1..=150 {
        if let (Some(a), Some(b)) = (wolf_ring(seed, true), wolf_ring(seed, false)) {
            with += a;
            without += b;
            runs += 1;
        }
    }
    assert!(runs >= 50, "only {runs} seeds with a wolf");
    assert!(
        with * 10 < without * 7,
        "bites with warnings {with}, without {without} over {runs} seeds"
    );
}

/// Tellings of a far bush that reached the band within eight days, from one founder who knows
/// it, and the most hops any took; each must be traced to someone in the band.
fn news_heard(seed: u64) -> (usize, u8) {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let band: Vec<(EntityId, Position)> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .collect();
    let k = band.len() as f32;
    let centre = Position::new(
        band.iter().map(|b| b.1.x).sum::<f32>() / k,
        band.iter().map(|b| b.1.y).sum::<f32>() / k,
    );
    // The farthest bush in the valley: nobody will see it while the test runs.
    let (bush, at) = snap
        .entities
        .iter()
        .filter_map(|e| match e.body {
            srishti_domain::Body::Resource {
                kind: ResourceKind::Berries,
                ..
            } => Some((e.id, e.position)),
            _ => None,
        })
        .max_by(|a, b| a.1.distance(centre).total_cmp(&b.1.distance(centre)))
        .unwrap();
    assert!(at.distance(centre) > 45.0);
    let first = band[0].0;
    for e in &mut snap.entities {
        if e.id == first {
            e.human
                .as_mut()
                .unwrap()
                .social
                .lore
                .push(srishti_domain::Lore {
                    topic: srishti_domain::Topic::Food,
                    pos: at,
                    about: Some(bush),
                    seen_tick: snap.tick,
                    heard_from: None,
                    hops: 0,
                    confidence: 1.0,
                });
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut known = Vec::new();
    for _ in 0..8 {
        sim.step(day(&sim));
        known = band
            .iter()
            .filter_map(|(id, _)| {
                let h = sim.entity(*id)?.human?;
                let l = h
                    .social
                    .lore
                    .iter()
                    .find(|l| l.about == Some(bush))
                    .copied()?;
                Some((*id, l))
            })
            .collect();
    }
    let heard: Vec<_> = known.iter().filter(|(_, l)| l.hops > 0).collect();
    // Each telling is traced to someone in the band (who may since have forgotten it).
    for (_, l) in &heard {
        let from = l.heard_from.unwrap();
        assert!(band.iter().any(|(id, _)| *id == from));
    }
    (
        heard.len(),
        heard.iter().map(|(_, l)| l.hops).max().unwrap_or(0),
    )
}

#[test]
fn news_of_a_far_berry_bush_spreads_through_the_band_in_hops() {
    let heard: Vec<(usize, u8)> = [42, 3, 7, 11].into_iter().map(news_heard).collect();
    // About four tellings in eight days on a typical seed; a single seed can fall short.
    assert!(
        heard.iter().filter(|(n, _)| *n >= 3).count() >= 3,
        "{heard:?}"
    );
    // Passed on by someone who heard it themselves.
    assert!(heard.iter().any(|(_, hops)| *hops >= 2), "{heard:?}");
}

#[test]
fn news_of_a_bush_found_bare_is_dropped_and_its_teller_trusted_less() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let people: Vec<(EntityId, Position)> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .take(2)
        .collect();
    let (me, teller) = (people[0].0, people[1].0);
    let (bush, at) = snap
        .entities
        .iter()
        .filter_map(|e| match e.body {
            srishti_domain::Body::Resource {
                kind: ResourceKind::Berries,
                ..
            } => Some((e.id, e.position)),
            _ => None,
        })
        .min_by(|a, b| {
            a.1.distance(people[0].1)
                .total_cmp(&b.1.distance(people[0].1))
        })
        .unwrap();
    for e in &mut snap.entities {
        if e.id == bush
            && let srishti_domain::Body::Resource { quantity, .. } = &mut e.body
        {
            *quantity = 0.0;
        }
        if e.id == me {
            let h = e.human.as_mut().unwrap();
            h.relations.ties.insert(
                teller,
                srishti_domain::Tie {
                    trust: 0.5,
                    ..srishti_domain::Tie::new(0)
                },
            );
            h.social.lore.push(srishti_domain::Lore {
                topic: srishti_domain::Topic::Food,
                pos: at,
                about: Some(bush),
                seen_tick: snap.tick,
                heard_from: Some(teller),
                hops: 1,
                confidence: 0.75,
            });
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim) / 12);
    let h = sim.entity(me).unwrap().human.unwrap();
    assert!(!h.social.lore.iter().any(|l| l.about == Some(bush)));
    assert!(h.relations.ties[&teller].trust < 0.5);
}

/// Lessons a skilled founder gets across to a novice companion in ten days; `foreign` gives
/// the novice words of their own for everything.
fn lessons(seed: u64, foreign: bool) -> usize {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let pair: Vec<EntityId> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| e.id)
        .take(2)
        .collect();
    snap.entities
        .retain(|e| pair.contains(&e.id) || !matches!(e.body, srishti_domain::Body::Human { .. }));
    let tick = snap.tick;
    let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed + 100);
    for e in &mut snap.entities {
        let Some(h) = e.human.as_mut() else { continue };
        h.knowledge.clear();
        if e.id == pair[0] {
            for id in ["lean_to", "stone_tool", "brick", "store_pit"] {
                h.knowledge.insert(
                    id.into(),
                    srishti_domain::Knowledge::new(
                        srishti_domain::KnowledgeState::Reproduced,
                        tick,
                    ),
                );
                h.social.lexicon.insert(id.into(), "taku".into());
            }
            h.personality.empathy = 1.0;
        } else if foreign {
            for w in h.social.lexicon.values_mut() {
                *w = crate::language::coin(&mut rng);
            }
            for id in ["lean_to", "stone_tool", "brick", "store_pit"] {
                h.social.lexicon.insert(id.into(), "mirovu".into());
            }
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut taught = 0;
    for _ in 0..10 {
        sim.step(day(&sim));
        taught += sim
            .drain_events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Taught { .. }))
            .count();
    }
    taught
}

#[test]
fn strangers_with_other_words_teach_each_other_less() {
    // Two lessons a run or so, so it takes 30 seeds to see the gap clear of chance
    // (sim 0.26: 49 against 38; over 60 seeds 104 against 74).
    let same: usize = (1..=30).map(|s| lessons(s, false)).sum();
    let foreign: usize = (1..=30).map(|s| lessons(s, true)).sum();
    assert!(same >= 24, "same words {same}, foreign {foreign}");
    assert!(
        foreign * 5 < same * 4,
        "same words {same}, foreign {foreign}"
    );
}

/// A founding band where the first founder holds the belief "Tesu" about sickness at
/// `strength`, everyone else holds `others` of it, and everyone starts ill at `ill`.
/// Runs `days` and returns the world and its events.
fn believers(
    seed: u64,
    strength: f32,
    others: f32,
    ill: f32,
    days: u64,
) -> (Simulation, Vec<srishti_domain::HistoryEvent>) {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let tick = snap.tick;
    let first = snap.entities.iter().find(|e| e.human.is_some()).unwrap().id;
    for e in &mut snap.entities {
        let Some(h) = e.human.as_mut() else { continue };
        let s = if e.id == first { strength } else { others };
        if s > 0.0 {
            h.social.beliefs.insert(
                "Tesu".into(),
                srishti_domain::Belief {
                    cause: srishti_domain::Cause::Sickness,
                    strength: s,
                    since_tick: tick,
                },
            );
        }
        h.vitals.illness = ill;
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut events = Vec::new();
    for _ in 0..days {
        sim.step(day(&sim));
        events.extend(sim.drain_events());
    }
    (sim, events)
}

#[test]
fn a_belief_about_sickness_spreads_through_a_sick_band() {
    let (mut holders, mut band, mut rites) = (0, 0, 0);
    let seeds: usize = 5;
    for seed in 1..=seeds as u64 {
        let (mut sim, events) = believers(seed, 1.0, 0.0, 0.6, 40);
        for e in sim.entities() {
            let (Some(h), srishti_domain::Body::Human { birth_tick, .. }) = (e.human, e.body)
            else {
                continue;
            };
            let age = (sim.tick() as i64 - birth_tick) as f32 / (96.0 * 365.0);
            if age < crate::rules::BELIEF_AGE {
                continue;
            }
            band += 1;
            holders += usize::from(h.social.beliefs.contains_key("Tesu"));
        }
        rites += events
            .iter()
            .filter(|e| {
                matches!(&e.kind, EventKind::RitualHeld { belief: Some(b), attendees, .. }
                    if b == "Tesu" && !attendees.is_empty())
            })
            .count();
    }
    // From one believer per band to three or more, through talk and rites, while the
    // sickness lasts (it wears off in days here, so adoption stays partial).
    assert!(
        holders >= 3 * seeds,
        "holders {holders} of {band}, rites {rites}"
    );
}

/// Mean liking between people old enough to hold beliefs.
fn closeness(sim: &mut Simulation) -> f32 {
    let people: Vec<_> = sim.entities().into_iter().filter_map(|e| e.human).collect();
    let ids: Vec<EntityId> = sim
        .entities()
        .into_iter()
        .filter(|e| e.human.is_some())
        .map(|e| e.id)
        .collect();
    let (mut sum, mut n) = (0.0, 0);
    for h in &people {
        for id in &ids {
            if let Some(t) = h.relations.ties.get(id) {
                sum += t.affinity;
                n += 1;
            }
        }
    }
    sum / n.max(1) as f32
}

#[test]
fn rites_bring_those_who_come_closer() {
    let (mut with, mut without, mut drew) = (0.0, 0.0, 0);
    for seed in 1..=10 {
        let (mut a, events) = believers(seed, 1.0, 0.8, 0.6, 10);
        let (mut b, _) = believers(seed, 0.0, 0.0, 0.6, 10);
        drew += usize::from(events.iter().any(
            |e| matches!(&e.kind, EventKind::RitualHeld { attendees, .. } if attendees.len() >= 3),
        ));
        with += closeness(&mut a);
        without += closeness(&mut b);
    }
    assert!(drew >= 8, "a rite drew three people on {drew} of 10 seeds");
    assert!(
        with > without * 1.05,
        "with rites {with:.3}, without {without:.3}"
    );
}

#[test]
fn recurring_droughts_give_rise_to_a_shared_belief() {
    let (mut formed, mut majority) = (0, 0);
    let mut seen = Vec::new();
    for seed in 1..=6 {
        let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
        sim.set_intervention_mode(InterventionMode::Nature).unwrap();
        let mut events = Vec::new();
        for _ in 0..4 {
            sim.intervene(Intervention::Drought { days: 20 }).unwrap();
            for _ in 0..25 {
                sim.step(day(&sim));
                events.extend(sim.drain_events());
            }
        }
        let names: Vec<String> = events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::BeliefFormed {
                    name,
                    cause: srishti_domain::Cause::Drought,
                    ..
                } => Some(name.clone()),
                _ => None,
            })
            .collect();
        formed += usize::from(!names.is_empty());
        // Those old enough to hold a belief.
        let now = sim.tick() as i64;
        let people: Vec<_> = sim
            .entities()
            .into_iter()
            .filter_map(|e| match (e.human, e.body) {
                (Some(h), srishti_domain::Body::Human { birth_tick, .. })
                    if (now - birth_tick) as f32 / (96.0 * 365.0) >= crate::rules::BELIEF_AGE =>
                {
                    Some(h)
                }
                _ => None,
            })
            .collect();
        let best = names
            .iter()
            .map(|n| {
                people
                    .iter()
                    .filter(|h| h.social.beliefs.contains_key(n))
                    .count()
            })
            .max()
            .unwrap_or(0);
        seen.push((seed, names.len(), best, people.len()));
        majority += usize::from(best * 2 > people.len());
    }
    // (seed, drought beliefs formed, widest held by, of how many)
    assert!(formed >= 3, "{seen:?}");
    assert!(majority >= 1, "{seen:?}");
}

/// A toolmaker with spare tools and no food, and a forager with berries and no tool, side by
/// side with no bushes about. Returns the world and the pair.
fn market_pair(seed: u64) -> (Simulation, EntityId, EntityId) {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let people: Vec<(EntityId, Position)> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| (e.id, e.position))
        .take(2)
        .collect();
    let (maker, forager) = (people[0].0, people[1].0);
    snap.entities.retain(|e| {
        people.iter().any(|p| p.0 == e.id)
            || !matches!(
                e.body,
                srishti_domain::Body::Human { .. }
                    | srishti_domain::Body::Resource {
                        kind: ResourceKind::Berries,
                        ..
                    }
            )
    });
    for e in &mut snap.entities {
        if e.id == forager {
            e.position = people[0].1;
        }
        if let Some(h) = e.human.as_mut() {
            h.inventory = Default::default();
            h.relations.partner = None;
            h.relations.ties.clear();
            h.needs = Default::default();
            if e.id == maker {
                h.inventory.add(ResourceKind::StoneTool, 3, 40);
                h.needs.hunger = 0.6;
            } else {
                h.inventory.add(ResourceKind::Berries, 10, 40);
                h.needs.social = 0.6;
            }
        }
    }
    (Simulation::restore(snap).unwrap(), maker, forager)
}

fn carried(sim: &mut Simulation, id: EntityId, k: ResourceKind) -> u32 {
    sim.entity(id)
        .and_then(|e| e.human)
        .map_or(0, |h| h.inventory.count(k))
}

#[test]
fn a_hungry_toolmaker_trades_a_spare_tool_for_food_and_nothing_is_lost() {
    let mut deals = 0;
    for seed in 1..=5 {
        let (mut sim, maker, forager) = market_pair(seed);
        for _ in 0..day(&sim) {
            let before: Vec<u32> = [maker, forager]
                .iter()
                .flat_map(|p| [ResourceKind::StoneTool, ResourceKind::Berries].map(|k| (*p, k)))
                .map(|(p, k)| carried(&mut sim, p, k))
                .collect();
            sim.step(1);
            let ev = sim.drain_events().into_iter().find_map(|e| match e.kind {
                EventKind::Exchanged {
                    a,
                    b,
                    gave,
                    gave_n,
                    got,
                    got_n,
                } => Some((a, b, gave, gave_n, got, got_n)),
                _ => None,
            });
            let Some((a, _, gave, gave_n, got, got_n)) = ev else {
                continue;
            };
            // Who gave what, from the toolmaker's side.
            let (tools, food) = if a == maker {
                assert_eq!(
                    (gave, got),
                    (ResourceKind::StoneTool, ResourceKind::Berries)
                );
                (gave_n, got_n)
            } else {
                assert_eq!(
                    (gave, got),
                    (ResourceKind::Berries, ResourceKind::StoneTool)
                );
                (got_n, gave_n)
            };
            let after = [
                carried(&mut sim, maker, ResourceKind::StoneTool),
                carried(&mut sim, maker, ResourceKind::Berries),
                carried(&mut sim, forager, ResourceKind::StoneTool),
                carried(&mut sim, forager, ResourceKind::Berries),
            ];
            assert_eq!(
                after,
                [
                    before[0] - tools,
                    before[1] + food,
                    before[2] + tools,
                    before[3] - food
                ],
                "seed {seed}"
            );
            deals += 1;
            break;
        }
    }
    assert!(deals >= 4, "deals on {deals} of 5 seeds");
}

#[test]
fn trade_that_gathers_in_one_place_makes_a_market_and_a_good_passed_on_becomes_money() {
    let mut sim = Simulation::create("w", valley(3, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let at = snap
        .entities
        .iter()
        .find(|e| e.human.is_some())
        .unwrap()
        .position;
    let tick = snap.tick;
    snap.economy.recent = (0..45)
        .map(|i| (tick, Position::new(at.x + (i % 5) as f32, at.y)))
        .collect();
    snap.economy
        .indirect
        .insert(ResourceKind::Fibre, crate::rules::MONEY_MIN + 5.0);
    snap.economy.indirect.insert(ResourceKind::Berries, 4.0);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim));
    let events = sim.drain_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::MarketRecognised { .. }))
    );
    assert!(events.iter().any(|e| matches!(
        e.kind,
        EventKind::MoneyEmerged {
            good: ResourceKind::Fibre
        }
    )));
    let eco = sim.economy();
    assert_eq!(eco.markets.len(), 1);
    assert_eq!(eco.money, Some(ResourceKind::Fibre));
    // Recognised once only.
    sim.step(day(&sim));
    assert_eq!(sim.economy().markets.len(), 1);
}

/// A world with a settlement of at least eight adults, and those adults.
fn settled(seed: u64) -> Option<(Simulation, u32, Vec<EntityId>)> {
    let mut sim = Simulation::create("w", valley(seed, 96)).unwrap();
    for _ in 0..400 {
        sim.step(day(&sim));
        sim.drain_events();
        let now = sim.tick() as i64;
        let adults: BTreeMap<EntityId, bool> = sim
            .entities()
            .into_iter()
            .filter_map(|e| match e.body {
                srishti_domain::Body::Human { birth_tick, .. } => Some((
                    e.id,
                    (now - birth_tick) as f32 / (96.0 * 365.0) >= crate::rules::ADULT_AGE,
                )),
                _ => None,
            })
            .collect();
        if let Some(s) = sim.settlements().iter().find(|s| {
            s.active()
                && s.residents
                    .iter()
                    .filter(|r| adults.get(r) == Some(&true))
                    .count()
                    >= 8
        }) {
            let id = s.id;
            let mut grown: Vec<EntityId> = s
                .residents
                .iter()
                .copied()
                .filter(|r| adults.get(r) == Some(&true))
                .collect();
            grown.sort();
            return Some((sim, id, grown));
        }
    }
    None
}

/// Set trust between `group` members and everyone else in `all`.
fn set_trust(
    snap: &mut WorldSnapshot,
    all: &[EntityId],
    group: &[EntityId],
    inside: f32,
    across: f32,
) {
    let tick = snap.tick;
    for e in &mut snap.entities {
        let Some(h) = e.human.as_mut() else { continue };
        if !all.contains(&e.id) {
            continue;
        }
        let mine = group.contains(&e.id);
        for o in all {
            if *o == e.id {
                continue;
            }
            let t = if group.contains(o) == mine {
                inside
            } else {
                across
            };
            let tie = h
                .relations
                .ties
                .entry(*o)
                .or_insert_with(|| srishti_domain::Tie::new(tick));
            tie.trust = t;
            tie.affinity = t - 0.3;
            tie.interactions = tie.interactions.max(5);
        }
    }
}

#[test]
fn a_faction_at_odds_with_the_rest_leaves_to_start_a_new_place() {
    let (mut sim, place, adults) = settled(3).expect("a settlement within 400 days");
    let mut snap = sim.snapshot().unwrap();
    // The smaller group: fewer than half.
    let (stay, go) = adults.split_at(adults.len() - (adults.len() - 1) / 2);
    let go: Vec<EntityId> = go.to_vec();
    assert!(go.len() >= 3 && stay.len() > go.len(), "{stay:?} {go:?}");
    set_trust(&mut snap, &adults, &go, 0.9, 0.05);
    let mut sim = Simulation::restore(snap).unwrap();
    let mut left = None;
    for _ in 0..3 {
        sim.step(day(&sim));
        left = left.or_else(|| {
            sim.drain_events().into_iter().find_map(|e| match e.kind {
                EventKind::FactionLeft {
                    settlement,
                    members,
                    head,
                    x,
                    y,
                    ..
                } => Some((settlement, members, head, Position::new(x, y))),
                _ => None,
            })
        });
    }
    let (from, members, head, to) = left.expect("the smaller group left");
    assert_eq!(from, place);
    for g in &go {
        assert!(members.contains(g), "{g:?} stayed; left: {members:?}");
    }
    assert!(go.contains(&head));
    assert!(stay.iter().all(|s| !members.contains(s)));
    let s = sim.settlements().iter().find(|s| s.id == place).unwrap();
    assert!(members.iter().all(|m| !s.residents.contains(m)));
    // The faction structure is in the settlement record (and so the API).
    assert!(
        s.factions
            .iter()
            .any(|f| stay.iter().all(|m| f.members.contains(m)))
    );
    // A month on, most of those who left are at the new place.
    for _ in 0..30 {
        sim.step(day(&sim));
    }
    let there = members
        .iter()
        .filter_map(|m| sim.entity(*m))
        .filter(|e| e.position.distance(to) <= 20.0)
        .count();
    assert!(
        there * 2 > members.len(),
        "{there} of {} at the new place",
        members.len()
    );
}

#[test]
fn a_leader_whose_people_stop_trusting_them_loses_office() {
    let (mut sim, place, adults) = settled(3).expect("a settlement within 400 days");
    let mut snap = sim.snapshot().unwrap();
    let leader = adults[0];
    let tick = snap.tick;
    let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
    s.office = Some(srishti_domain::Office {
        leader,
        since_tick: tick,
        term_ends_tick: tick + 3650 * 96,
        acceptance: 0.8,
        low_days: 0,
        away_days: 0,
        priority: None,
        priority_tick: None,
        council: Vec::new(),
        heir: None,
        hereditary: false,
    });
    // Trust in the leader has worn away (as quarrels, theft and broken norms do).
    set_trust(&mut snap, &adults, &[leader], 0.6, 0.05);
    let mut sim = Simulation::restore(snap).unwrap();
    let mut ended = None;
    for _ in 0..60 {
        sim.step(day(&sim));
        ended = ended.or_else(|| {
            sim.drain_events().into_iter().find_map(|e| match e.kind {
                EventKind::LeadershipEnded {
                    leader: l, reason, ..
                } if l == leader => Some(reason),
                _ => None,
            })
        });
    }
    assert_eq!(ended.as_deref(), Some("lost support"));
}

/// A wolf at its hungriest among six adults standing ten tiles from it and from each other,
/// each alone as far as a wolf is concerned. Returns bites in the first three hours and
/// how many times the wolf was driven off (M5f).
fn wolf_trial(seed: u64, defence: bool, palisade: Option<bool>) -> Option<(u32, u32)> {
    let cfg = WorldConfig {
        speech: false,
        defence,
        ..valley(seed, 1440)
    };
    let mut sim = Simulation::create("w", cfg).unwrap();
    sim.step(720);
    let mut snap = sim.snapshot().unwrap();
    let (wolf, at) = snap.entities.iter().find_map(|e| match e.body {
        srishti_domain::Body::Animal {
            species: Species::Wolf,
            ..
        } => Some((e.id, e.position)),
        _ => None,
    })?;
    let now = snap.tick as i64;
    let people: Vec<EntityId> = snap
        .entities
        .iter()
        .filter(|e| {
            e.human.is_some()
                && matches!(e.body, srishti_domain::Body::Human { birth_tick, .. }
                    if (now - birth_tick) as f32 / (1440.0 * 365.0) >= crate::rules::ADULT_AGE)
        })
        .map(|e| e.id)
        .take(6)
        .collect();
    // With `palisade` set, they stand six tiles round a spot fourteen tiles from the wolf,
    // walled (Some(true)) or not (Some(false)); otherwise ten tiles round the wolf.
    let (centre, radius) = match palisade {
        None => (at, 10.0),
        Some(_) => {
            let c = (0..36)
                .map(|d| {
                    let a = (d as f32 * 10.0).to_radians();
                    Position::new(at.x + a.cos() * 14.0, at.y + a.sin() * 14.0)
                })
                .find(|c| {
                    (0..12).all(|k| {
                        let a = (k as f32 * 30.0).to_radians();
                        snap.terrain
                            .walkable(c.x + a.cos() * 6.0, c.y + a.sin() * 6.0)
                    })
                })?;
            (c, 6.0)
        }
    };
    let mut placed: Vec<Position> = Vec::new();
    for d in 0..360 {
        let a = (d as f32).to_radians();
        let p = Position::new(centre.x + a.cos() * radius, centre.y + a.sin() * radius);
        if placed.len() < people.len()
            && snap.terrain.walkable(p.x, p.y)
            && placed.iter().all(|q| q.distance(p) > radius * 0.6)
        {
            placed.push(p);
        }
    }
    if people.len() < 6 || placed.len() < people.len() {
        return None;
    }
    snap.entities.retain(|e| match &e.body {
        srishti_domain::Body::Human { .. } => people.contains(&e.id),
        srishti_domain::Body::Animal { .. } => e.id == wolf,
        _ => true,
    });
    for e in &mut snap.entities {
        if let Some(i) = people.iter().position(|p| *p == e.id) {
            e.position = placed[i];
            let h = e.human.as_mut().unwrap();
            h.vitals.health = 1.0;
            h.needs = Default::default();
            h.activity = Default::default();
            // No quarrels to blur the count: every bite is the wolf's.
            h.personality.aggression = 0.0;
            h.emotions.anger = 0.0;
        }
        if e.id == wolf {
            let a = e.animal.as_mut().unwrap();
            a.needs.hunger = 0.99;
            a.needs.thirst = 0.0;
            a.needs.fatigue = 0.0;
            a.activity = Default::default();
        }
    }
    if palisade == Some(true) {
        let id = EntityId(snap.next_entity_id);
        snap.next_entity_id += 1;
        snap.entities.push(built(id, centre, "palisade"));
    }
    snap.entities.sort_by_key(|e| e.id);
    let mut sim = Simulation::restore(snap).unwrap();
    let mut health: Vec<f32> = vec![1.0; people.len()];
    let (mut bites, mut drove) = (0, 0);
    for _ in 0..day(&sim) / 8 {
        sim.step(1);
        drove += sim
            .drain_events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::DroveOff { .. }))
            .count() as u32;
        for (i, p) in people.iter().enumerate() {
            let now = sim
                .entity(*p)
                .and_then(|e| e.human)
                .map_or(0.0, |h| h.vitals.health);
            // Round a palisade's spot, only bites within its reach count.
            let inside = palisade.is_none()
                || sim
                    .entity(*p)
                    .is_some_and(|e| e.position.distance(centre) <= 12.0);
            if health[i] - now >= 0.2 && inside {
                bites += 1;
            }
            health[i] = now;
        }
    }
    Some((bites, drove))
}

#[test]
fn people_run_to_drive_off_a_wolf_going_for_one_of_them() {
    let (mut with, mut without, mut drove, mut runs) = (0, 0, 0, 0);
    for seed in 1..=40 {
        if let (Some(a), Some(b)) = (wolf_trial(seed, true, None), wolf_trial(seed, false, None)) {
            with += a.0;
            drove += a.1;
            without += b.0;
            assert_eq!(b.1, 0, "nobody is driven off without defence");
            runs += 1;
        }
    }
    assert!(runs >= 15, "only {runs} seeds with a wolf");
    assert!(drove > 0, "no wolf was driven off over {runs} seeds");
    assert!(
        with * 2 < without,
        "bites with defence {with}, without {without} over {runs} seeds"
    );
}

#[test]
fn a_wolf_does_not_go_for_anyone_behind_a_palisade() {
    let (mut walled, mut open, mut runs) = (0, 0, 0);
    for seed in 1..=40 {
        if let (Some(a), Some(b)) = (
            wolf_trial(seed, false, Some(true)),
            wolf_trial(seed, false, Some(false)),
        ) {
            walled += a.0;
            open += b.0;
            runs += 1;
        }
    }
    assert!(runs >= 15, "only {runs} seeds with a wolf");
    assert!(open > 0, "the open trials had no bites to compare with");
    assert_eq!(walled, 0, "bites behind a palisade over {runs} seeds");
}

#[test]
fn bad_blood_comes_to_blows_and_leaves_both_trusting_less() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let now = snap.tick as i64;
    let pair: Vec<(EntityId, Position)> = snap
        .entities
        .iter()
        .filter(|e| {
            matches!(e.body, srishti_domain::Body::Human { birth_tick, .. }
                if (now - birth_tick) as f32 / (96.0 * 365.0) >= crate::rules::ADULT_AGE)
        })
        .map(|e| (e.id, e.position))
        .take(2)
        .collect();
    let (a, b) = (pair[0].0, pair[1].0);
    snap.entities.retain(|e| {
        e.id == a || e.id == b || !matches!(e.body, srishti_domain::Body::Human { .. })
    });
    let tick = snap.tick;
    for e in &mut snap.entities {
        let other = if e.id == a { b } else { a };
        if let Some(h) = e.human.as_mut() {
            e.position = pair[0].1;
            h.personality.aggression = 1.0;
            h.personality.sociability = 1.0;
            h.emotions.anger = 1.0;
            h.needs.social = 1.0;
            let t = h
                .relations
                .ties
                .entry(other)
                .or_insert_with(|| srishti_domain::Tie::new(tick));
            t.trust = 0.05;
            t.affinity = -0.3;
            t.interactions = 10;
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut fights = Vec::new();
    let trust = |sim: &mut Simulation| {
        sim.entity(a)
            .and_then(|e| e.human)
            .and_then(|h| h.relations.ties.get(&b).map(|t| t.trust))
    };
    let mut before = None;
    for _ in 0..120 * day(&sim) {
        let t = trust(&mut sim);
        sim.step(1);
        fights.extend(sim.drain_events().into_iter().filter_map(|e| match e.kind {
            EventKind::Fought { cause, .. } => Some(cause),
            _ => None,
        }));
        if !fights.is_empty() {
            before = t;
            break;
        }
    }
    assert!(!fights.is_empty(), "no fight in 120 days");
    assert!(
        fights.iter().all(|f| matches!(
            f,
            srishti_domain::FightCause::Grudge | srishti_domain::FightCause::Quarrel
        )),
        "{fights:?}"
    );
    // Both are alive unless the fight killed one; the survivor trusts the other less.
    if let (Some(before), Some(after)) = (before, trust(&mut sim)) {
        assert!(after < before, "trust {before} -> {after}");
        let h = sim.entity(a).and_then(|e| e.human).unwrap();
        assert!(h.life.stats.fights > 0);
        assert!(
            h.memory
                .iter()
                .any(|m| m.kind == srishti_domain::MemoryKind::Fought && m.about == Some(b))
        );
    }
}

#[test]
fn a_hungry_place_raids_a_hostile_neighbour_whose_people_stand_against_it() {
    // A seed whose first place has built a store by the time it is settled.
    let (mut sim, place, adults) = [3, 7, 11, 42]
        .into_iter()
        .filter_map(settled)
        .find_map(|(mut sim, place, adults)| {
            let snap = sim.snapshot().unwrap();
            let s = snap.settlements.iter().find(|s| s.id == place).unwrap();
            let store = s.structures.iter().any(|id| {
                snap.entities.iter().any(|e| {
                    e.id == *id
                        && matches!(&e.body, srishti_domain::Body::Structure(st) if st.store_capacity > 0 && st.capacity == 0)
                })
            });
            store.then_some((sim, place, adults))
        })
        .expect("a settlement with a store within 400 days");
    let mut snap = sim.snapshot().unwrap();
    let old = snap
        .settlements
        .iter()
        .find(|s| s.id == place)
        .unwrap()
        .clone();
    // Half the adults go to a new cluster of homes 40 tiles away.
    let (_, raiders) = adults.split_at(adults.len() / 2);
    let raiders: Vec<EntityId> = raiders.to_vec();
    let spot = (0..720)
        .map(|d| {
            let a = (d as f32 * 0.5).to_radians();
            Position::new(old.center.x + a.cos() * 40.0, old.center.y + a.sin() * 40.0)
        })
        .find(|p| {
            (0..3).all(|i| {
                let q = Position::new(p.x + i as f32 * 3.0, p.y);
                on_foot(&snap.terrain, old.center, q)
            })
        })
        .expect("room for a second place");
    let mut homes = Vec::new();
    for i in 0..3 {
        let id = EntityId(snap.next_entity_id);
        snap.next_entity_id += 1;
        snap.entities.push(built(
            id,
            Position::new(spot.x + i as f32 * 3.0, spot.y),
            "lean_to",
        ));
        homes.push(id);
    }
    // The old place's fullest store is full; the new place has nothing.
    let store = old
        .structures
        .iter()
        .copied()
        .find(|s| {
            snap.entities.iter().any(|e| {
                e.id == *s
                    && matches!(&e.body, srishti_domain::Body::Structure(st) if st.store_capacity > 0 && st.capacity == 0)
            })
        })
        .expect("a store in the old place");
    for e in &mut snap.entities {
        if let srishti_domain::Body::Structure(st) = &mut e.body {
            if e.id == store {
                st.store_capacity = st.store_capacity.max(30);
                st.stock.insert(ResourceKind::Berries, 30);
            }
            if homes.contains(&e.id) {
                st.stock.clear();
            }
        }
        if let Some(i) = raiders.iter().position(|r| *r == e.id) {
            let h = e.human.as_mut().unwrap();
            let home = homes[i % homes.len()];
            h.social.home = Some(home);
            h.personality.aggression = 0.9;
            h.inventory = Default::default();
            e.position = Position::new(spot.x + (i % 3) as f32 * 3.0, spot.y + 1.0);
        }
    }
    let mut new = old.clone();
    new.id = snap.settlements.iter().map(|s| s.id).max().unwrap() + 1;
    new.name = "Newplace".into();
    new.center = spot;
    new.structures = homes.clone();
    new.residents = raiders.clone();
    new.office = None;
    new.factions.clear();
    let hostile = |other: u32| srishti_domain::Relation {
        other,
        trust: 0.05,
        trades: 0,
        marriages: 0,
        stance: srishti_domain::Stance::Hostile,
        raids: 0,
        raid_ticks: Vec::new(),
        loot: 0,
        at_war: false,
        grievance: 0.0,
        losses: Vec::new(),
    };
    new.relations = vec![hostile(place)];
    for s in &mut snap.settlements {
        if s.id == place {
            s.residents.retain(|r| !raiders.contains(r));
            s.relations = vec![hostile(new.id)];
        }
    }
    let new_id = new.id;
    snap.settlements.push(new);
    set_trust(&mut snap, &adults, &raiders, 0.8, 0.05);
    snap.entities.sort_by_key(|e| e.id);
    // Weary: had the hungry place lost two of its people to the other this year, it would
    // send nobody.
    let mut weary = snap.clone();
    for s in &mut weary.settlements {
        if s.id == new_id {
            s.relations[0].losses = vec![weary.tick, weary.tick];
        }
    }
    let mut calm = Simulation::restore(weary).unwrap();
    for _ in 0..6 {
        calm.step(day(&calm));
        assert!(
            !calm
                .drain_events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Raided { .. })),
            "a weary place raided"
        );
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let (mut raid, mut fights) = (None, 0);
    for _ in 0..6 {
        sim.step(day(&sim));
        for e in sim.drain_events() {
            match e.kind {
                EventKind::Raided {
                    from,
                    target,
                    raiders: r,
                    store: s,
                    ..
                } if raid.is_none() => raid = Some((from, target, r, s)),
                EventKind::Fought {
                    cause: srishti_domain::FightCause::Raid,
                    ..
                } => fights += 1,
                _ => {}
            }
        }
    }
    let (from, target, party, s) = raid.expect("the hungry place raided");
    assert_eq!((from, target, s), (new_id, place, store));
    assert!(party.len() >= 2 && party.iter().all(|p| raiders.contains(p)));
    let rel = sim
        .settlements()
        .iter()
        .find(|s| s.id == new_id)
        .and_then(|s| s.relations.iter().find(|r| r.other == place).cloned())
        .unwrap();
    assert!(rel.raids >= 1);
    assert!(rel.loot > 0, "the raiders carried nothing off");
    assert!(fights > 0, "nobody stood against the raiders");
    // The raided hold it against the raiders' place.
    let held = sim
        .settlements()
        .iter()
        .find(|s| s.id == place)
        .and_then(|s| s.relations.iter().find(|r| r.other == new_id))
        .map_or(0.0, |r| r.grievance);
    assert!(held >= crate::rules::GRIEVE_RAID * 0.9, "grievance {held}");
}

#[test]
fn split_votes_make_a_council_and_kin_chosen_twice_make_a_family_office() {
    use crate::systems::governance::choose_form;
    use srishti_domain::{GovernanceForm, Tally};
    let t = |c: u64, v: u32| Tally {
        candidate: EntityId(c),
        votes: v,
    };
    let clear = [t(1, 6), t(2, 2), t(3, 1)];
    assert_eq!(
        choose_form(EntityId(1), 9, &clear, 0).0,
        GovernanceForm::Chief
    );
    let split = [t(1, 4), t(2, 3), t(3, 2)];
    let (form, council, _) = choose_form(EntityId(1), 9, &split, 0);
    assert_eq!(form, GovernanceForm::Council);
    assert_eq!(council, vec![EntityId(2)]);
    // Too few voters for a council.
    assert_eq!(
        choose_form(EntityId(1), 3, &[t(1, 1), t(2, 1), t(3, 1)], 0).0,
        GovernanceForm::Chief
    );
    assert_eq!(
        choose_form(EntityId(1), 9, &split, 2).0,
        GovernanceForm::Hereditary
    );
}

#[test]
fn when_a_leader_dies_the_heir_they_named_takes_over() {
    let (mut sim, place, adults) = settled(3).expect("a settlement within 400 days");
    let mut snap = sim.snapshot().unwrap();
    let leader = adults[0];
    let tick = snap.tick;
    let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
    s.office = Some(srishti_domain::Office {
        leader,
        since_tick: tick,
        term_ends_tick: tick + 3650 * 96,
        acceptance: 0.8,
        low_days: 0,
        away_days: 0,
        priority: None,
        priority_tick: None,
        council: Vec::new(),
        heir: None,
        hereditary: true,
    });
    s.form = srishti_domain::GovernanceForm::Hereditary;
    set_trust(&mut snap, &adults, &[leader], 0.8, 0.8);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(2 * day(&sim));
    let heir = sim
        .settlements()
        .iter()
        .find(|s| s.id == place)
        .and_then(|s| s.office.as_ref())
        .and_then(|o| o.heir)
        .expect("the leader named an heir");
    assert_ne!(heir, leader);
    // The leader dies.
    let mut snap = sim.snapshot().unwrap();
    snap.entities.retain(|e| e.id != leader);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.drain_events();
    let mut passed = None;
    for _ in 0..2 {
        sim.step(day(&sim));
        passed = passed.or_else(|| {
            sim.drain_events().into_iter().find_map(|e| match e.kind {
                EventKind::Succeeded { from, to, .. } => Some((from, to)),
                _ => None,
            })
        });
    }
    assert_eq!(passed, Some((leader, heir)));
    let s = sim.settlements().iter().find(|s| s.id == place).unwrap();
    let o = s.office.as_ref().expect("the office goes on");
    assert_eq!(o.leader, heir);
    assert!(o.hereditary, "a family office stays in the family");
    assert_eq!(s.past_leaders.last(), Some(&heir));
}

/// A settlement with an office held by its first adult, ready for law (M5g).
fn governed(seed: u64) -> (WorldSnapshot, u32, Vec<EntityId>) {
    try_governed(seed).expect("a settlement within 400 days")
}

fn try_governed(seed: u64) -> Option<(WorldSnapshot, u32, Vec<EntityId>)> {
    let (mut sim, place, adults) = settled(seed)?;
    let mut snap = sim.snapshot().unwrap();
    let tick = snap.tick;
    let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
    s.office = Some(srishti_domain::Office {
        leader: adults[0],
        since_tick: tick,
        term_ends_tick: tick + 3650 * 96,
        acceptance: 0.8,
        low_days: 0,
        away_days: 0,
        priority: None,
        priority_tick: None,
        council: Vec::new(),
        heir: None,
        hereditary: false,
    });
    set_trust(&mut snap, &adults, &[adults[0]], 0.8, 0.8);
    Some((snap, place, adults))
}

#[test]
fn an_office_declares_a_rule_its_people_hold_and_hears_breaches_of_it() {
    let (mut snap, place, adults) = governed(3);
    for e in &mut snap.entities {
        if let Some(h) = e.human.as_mut()
            && adults.contains(&e.id)
        {
            h.social
                .norms
                .insert(srishti_domain::Norm::LeaveOthersStores, 0.6);
        }
    }
    let (first, repeat) = (adults[1], adults[2]);
    let tick = snap.tick;
    let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
    let home = s.structures[0];
    for who in [first, repeat] {
        s.cases.push(srishti_domain::Case {
            accused: who,
            norm: srishti_domain::Norm::LeaveOthersStores,
            tick,
            home: Some(home),
            amount: 3,
        });
    }
    // The repeat offender has lost two hearings here already.
    s.convictions.push((repeat, 2));
    for e in &mut snap.entities {
        if e.id == first {
            let h = e.human.as_mut().unwrap();
            h.inventory = Default::default();
            h.inventory.add(ResourceKind::Berries, 3, 40);
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut declared = false;
    let mut verdicts = BTreeMap::new();
    for _ in 0..2 {
        sim.step(day(&sim));
        for e in sim.drain_events() {
            match e.kind {
                EventKind::RuleDeclared { norm, by, .. } => {
                    assert_eq!(norm, srishti_domain::Norm::LeaveOthersStores);
                    assert_eq!(by, adults[0]);
                    declared = true;
                }
                EventKind::HearingHeld {
                    accused,
                    verdict,
                    judge,
                    ..
                } => {
                    assert_eq!(judge, adults[0]);
                    verdicts.insert(accused, verdict);
                }
                _ => {}
            }
        }
    }
    assert!(declared, "no rule declared");
    assert_eq!(
        verdicts.get(&first),
        Some(&srishti_domain::Verdict::Compensation)
    );
    assert_eq!(verdicts.get(&repeat), Some(&srishti_domain::Verdict::Exile));
    let s = sim.settlements().iter().find(|s| s.id == place).unwrap();
    assert!(s.exiled.contains(&repeat));
    assert!(!s.residents.contains(&repeat));
    // A week on, the exile has not made a home there again.
    for _ in 0..7 {
        sim.step(day(&sim));
    }
    let s = sim
        .settlements()
        .iter()
        .find(|s| s.id == place)
        .unwrap()
        .clone();
    if let Some(h) = sim.entity(repeat).and_then(|e| e.human) {
        assert!(h.social.home.is_none_or(|x| !s.structures.contains(&x)));
    }
}

/// Lessons a teacher gives in `days`, with or without a school recorded for them.
fn lessons_given(seed: u64, school: bool, days: u64) -> Option<usize> {
    let (mut snap, place, adults) = try_governed(seed)?;
    let teacher = adults[1];
    let tick = snap.tick;
    for e in &mut snap.entities {
        if e.id == teacher {
            let h = e.human.as_mut().unwrap();
            // A teacher with little empathy, so the chance of a lesson stays under its cap
            // with or without a school.
            h.personality.empathy = 0.0;
            for r in ["stone_tool", "brick", "lean_to", "cord", "store_pit"] {
                h.knowledge.insert(
                    r.into(),
                    srishti_domain::Knowledge::new(
                        srishti_domain::KnowledgeState::Reproduced,
                        tick,
                    ),
                );
            }
        }
    }
    if school {
        let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
        s.schools.push(srishti_domain::School {
            teacher,
            founded_tick: tick,
            founder: teacher,
            masters: vec![teacher],
            lessons: 0,
            away_days: 0,
        });
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut n = 0;
    for _ in 0..days {
        sim.step(day(&sim));
        n += sim
            .drain_events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Taught { teacher: t, .. } if t == teacher))
            .count();
    }
    Some(n)
}

#[test]
fn a_school_teaches_more_than_the_same_teacher_without_one() {
    // Seeds whose band settles within 400 days.
    let (mut with, mut without, mut runs) = (0, 0, 0);
    for seed in [3, 7, 11, 42, 5, 99] {
        if let (Some(a), Some(b)) = (
            lessons_given(seed, true, 60),
            lessons_given(seed, false, 60),
        ) {
            with += a;
            without += b;
            runs += 1;
        }
    }
    assert!(runs >= 4, "only {runs} seeds settled");
    assert!(
        with as f32 > without as f32 * 1.1,
        "lessons with a school {with}, without {without}"
    );
}

#[test]
fn regular_lessons_make_a_school_that_outlives_its_teacher() {
    let (mut snap, place, adults) = governed(3);
    let teacher = adults[1];
    let tick = snap.tick;
    let s = snap.settlements.iter_mut().find(|s| s.id == place).unwrap();
    for (i, p) in adults[2..5].iter().enumerate() {
        for k in 0..2 {
            s.lessons
                .push((teacher, *p, tick - (i as u64 * 2 + k) * 96));
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    sim.step(day(&sim));
    let founded = sim.drain_events().into_iter().any(|e| {
        matches!(e.kind, EventKind::SchoolFounded { teacher: t, pupils: 3, .. } if t == teacher)
    });
    assert!(founded, "no school recognised");
    // The teacher dies; the school carries on under someone else.
    let mut snap = sim.snapshot().unwrap();
    snap.entities.retain(|e| e.id != teacher);
    let mut sim = Simulation::restore(snap).unwrap();
    sim.drain_events();
    sim.step(day(&sim));
    let passed = sim.drain_events().into_iter().find_map(|e| match e.kind {
        EventKind::SchoolPassed { from, to, .. } => Some((from, to)),
        _ => None,
    });
    let (from, to) = passed.expect("the school passed on");
    assert_eq!(from, teacher);
    let s = sim.settlements().iter().find(|s| s.id == place).unwrap();
    let school = s.schools.iter().find(|x| x.founder == teacher).unwrap();
    assert_eq!(school.teacher, to);
    assert_eq!(school.masters, vec![teacher, to]);
}

#[test]
fn settlements_that_are_all_allies_form_a_federation() {
    let (snap, place, _) = governed(3);
    let base = snap
        .settlements
        .iter()
        .find(|s| s.id == place)
        .unwrap()
        .clone();
    let rel = |other: u32, stance| srishti_domain::Relation {
        other,
        trust: 0.9,
        trades: 50,
        marriages: 2,
        stance,
        raids: 0,
        raid_ticks: Vec::new(),
        loot: 0,
        at_war: false,
        grievance: 0.0,
        losses: Vec::new(),
    };
    use srishti_domain::Stance::{Allied, Neutral};
    let mut places: Vec<srishti_domain::Settlement> = (1..=4)
        .map(|id| {
            let mut s = base.clone();
            s.id = id;
            s.name = format!("P{id}");
            s.federation = None;
            s
        })
        .collect();
    // 1, 2 and 3 are all allies; 4 is allied only with 1.
    let stance = |a: u32, b: u32| match (a.min(b), a.max(b)) {
        (1, 2) | (1, 3) | (2, 3) | (1, 4) => Allied,
        _ => Neutral,
    };
    for s in &mut places {
        let me = s.id;
        s.relations = (1..=4)
            .filter(|o| *o != me)
            .map(|o| rel(o, stance(me, o)))
            .collect();
    }
    let mut log = crate::components::EventLog::default();
    crate::systems::law::federations(&mut places, &mut log, 1);
    let fed: Vec<Option<u32>> = places.iter().map(|s| s.federation).collect();
    assert_eq!(fed, vec![Some(1), Some(1), Some(1), None]);
    let formed: Vec<_> = log
        .pending
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FederationFormed { members, .. } => Some(members.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(formed, vec![vec![1, 2, 3]]);
}

/// `alone_with`, made as curious as can be.
fn curious_alone(
    seed: u64,
    knows: &[&str],
    carry: &[(ResourceKind, u32)],
    buildings: &[(&str, f32, f32)],
) -> (Simulation, EntityId, Vec<EntityId>) {
    let (mut sim, me, ids) = alone_with(seed, knows, carry, buildings);
    let mut snap = sim.snapshot().unwrap();
    for e in &mut snap.entities {
        if let Some(h) = e.human.as_mut() {
            h.personality.curiosity = 1.0;
        }
    }
    (Simulation::restore(snap).unwrap(), me, ids)
}

/// Days until each of `wanted` happens: an `insight` into a recipe or its first success.
fn research_days(sim: &mut Simulation, days: u32) -> Vec<(String, u32)> {
    let mut seen = Vec::new();
    for d in 0..days {
        sim.step(day(sim));
        for e in sim.drain_events() {
            match e.kind {
                EventKind::Insight { recipe, .. } => seen.push((format!("idea:{recipe}"), d)),
                EventKind::Discovered { recipe, .. } => seen.push((format!("made:{recipe}"), d)),
                _ => {}
            }
        }
    }
    seen
}

#[test]
fn trying_ore_with_wood_at_a_kiln_leads_to_smelted_copper() {
    // Seed 3: on seed 42's land (sim 0.26) this one person spends the 40 days on shelter
    // and never gets round to the kiln; six of eight seeds find copper in time.
    let (mut sim, me, _) = curious_alone(
        3,
        &["brick", "kiln", "lean_to", "stone_tool"],
        &[
            (ResourceKind::Ore, 6),
            (ResourceKind::Wood, 6),
            (ResourceKind::Berries, 8),
        ],
        &[("kiln", 4.0, 1.0)],
    );
    let seen = research_days(&mut sim, 40);
    let names: Vec<&str> = seen.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"idea:copper"), "{seen:?}");
    assert!(names.contains(&"made:copper"), "{seen:?}");
    // The pair is in their notes, so it is not tried again.
    let e = sim.entity(me).unwrap();
    let notes = &e.human.unwrap().social.notes;
    assert!(notes.contains("wood+ore"), "{notes:?}");
}

#[test]
fn trying_cord_with_wood_leads_to_the_wheel_and_then_the_cart() {
    let (mut sim, _, _) = curious_alone(
        7,
        &["lean_to", "stone_tool", "cord", "stone_axe"],
        &[
            (ResourceKind::Wood, 4),
            (ResourceKind::Cord, 4),
            (ResourceKind::StoneAxe, 1),
            (ResourceKind::Berries, 8),
        ],
        &[("workshop", 4.0, 1.0)],
    );
    let seen = research_days(&mut sim, 90);
    let names: Vec<&str> = seen.iter().map(|(n, _)| n.as_str()).collect();
    for want in ["idea:wheel", "made:wheel", "made:cart"] {
        assert!(names.contains(&want), "{want} missing from {seen:?}");
    }
}

#[test]
fn a_cart_lets_an_adult_haul_more() {
    use crate::systems::craft::carry_capacity;
    let mut inv = srishti_domain::Inventory::default();
    let walking = carry_capacity(true, &inv);
    inv.add(ResourceKind::Cart, 1, 40);
    assert_eq!(inv.load(), 0, "one cart is pulled, not carried");
    assert_eq!(
        carry_capacity(true, &inv),
        walking + crate::rules::CART_CAPACITY
    );
    assert_eq!(
        carry_capacity(false, &inv),
        crate::rules::CHILD_CAPACITY,
        "children do not pull carts"
    );
}

/// Whether someone with no teacher learns to make a tally stick within `days`, alone beside a
/// records house that does or does not hold the method; `Some(recovered)` if they did. A tally
/// stick's idea comes only from counting a full store, and there is none here, so the records
/// are the only way to it.
fn learns_from_records(seed: u64, written: bool, days: u32) -> Option<bool> {
    let (mut sim, me, ids) = curious_alone(
        seed,
        &["stone_tool", "lean_to"],
        &[(ResourceKind::Berries, 8)],
        &[("records", 4.0, 1.0)],
    );
    let mut snap = sim.snapshot().unwrap();
    for e in &mut snap.entities {
        if let srishti_domain::Body::Structure(st) = &mut e.body
            && e.id == ids[0]
            && written
        {
            st.records.insert("tally".into());
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    let mut recovered = None;
    for _ in 0..days {
        sim.step(day(&sim));
        for e in sim.drain_events() {
            if let EventKind::Studied {
                recipe,
                recovered: r,
                ..
            } = e.kind
                && recipe == "tally"
            {
                recovered = Some(r);
            }
        }
    }
    let knows = sim
        .entity(me)
        .and_then(|e| e.human)
        .and_then(|h| h.knowledge.get("tally").cloned());
    knows.map(|k| {
        assert!(k.state >= srishti_domain::KnowledgeState::Taught);
        assert!(k.taught_by.is_none(), "nobody taught it");
        recovered.unwrap_or(false)
    })
}

#[test]
fn records_bring_back_a_craft_nobody_living_knows() {
    let seeds = [3, 7, 42, 99];
    let with: Vec<_> = seeds
        .iter()
        .map(|s| learns_from_records(*s, true, 10))
        .collect();
    let without: Vec<_> = seeds
        .iter()
        .map(|s| learns_from_records(*s, false, 10))
        .collect();
    // With the method written down, everyone learns it, and it counts as recovered.
    assert!(with.iter().all(|r| *r == Some(true)), "{with:?}");
    assert!(without.iter().all(Option::is_none), "{without:?}");
}

/// A small world in deity mode with two adults: a sceptic (curious, patient, believes
/// nothing) and a believer (holds a strong belief, neither curious nor patient).
fn sceptic_and_believer() -> (Simulation, EntityId, EntityId) {
    let mut sim = Simulation::create("w", small()).unwrap();
    let mut snap = sim.snapshot().unwrap();
    let ids: Vec<EntityId> = snap
        .entities
        .iter()
        .filter(|e| e.human.is_some())
        .map(|e| e.id)
        .take(2)
        .collect();
    for e in &mut snap.entities {
        let Some(h) = e.human.as_mut() else { continue };
        if e.id == ids[0] {
            h.personality.curiosity = 1.0;
            h.personality.patience = 1.0;
            h.social.beliefs.clear();
        } else if e.id == ids[1] {
            h.personality.curiosity = 0.0;
            h.personality.patience = 0.0;
            h.social.beliefs.insert(
                "Ama".into(),
                srishti_domain::Belief {
                    cause: srishti_domain::Cause::Death,
                    strength: 1.0,
                    since_tick: 0,
                },
            );
        }
    }
    let mut sim = Simulation::restore(snap).unwrap();
    sim.set_intervention_mode(InterventionMode::Deity).unwrap();
    sim.drain_events();
    (sim, ids[0], ids[1])
}

fn revealed(sim: &mut Simulation) -> Vec<(EntityId, bool, String)> {
    sim.drain_events()
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::Revealed {
                entity,
                believed,
                why,
                ..
            } => Some((entity, believed, why)),
            _ => None,
        })
        .collect()
}

#[test]
fn dreams_and_omens_need_deity_mode_and_are_recorded() {
    let mut sim = Simulation::create("w", small()).unwrap();
    let someone = sim
        .entities()
        .into_iter()
        .find(|e| e.human.is_some())
        .unwrap()
        .id;
    let dream = Intervention::Message {
        entity: someone,
        revelation: srishti_domain::Revelation::Goal {
            goal: GoalKind::Explore,
            target: None,
        },
    };
    for mode in [InterventionMode::Observer, InterventionMode::Nature] {
        if mode == InterventionMode::Nature {
            sim.set_intervention_mode(mode).unwrap();
        }
        assert!(matches!(
            sim.intervene(dream.clone()),
            Err(SimError::NotAllowed(_))
        ));
        assert!(matches!(
            sim.intervene(Intervention::Omen),
            Err(SimError::NotAllowed(_))
        ));
    }
    sim.drain_events();
    sim.set_intervention_mode(InterventionMode::Deity).unwrap();
    assert!(sim.influenced());
    assert!(
        sim.set_intervention_mode(InterventionMode::Nature).is_err(),
        "mode cannot be lowered"
    );
    sim.intervene(dream).unwrap();
    // An omen needs a drought or a time of plenty under way.
    assert!(matches!(
        sim.intervene(Intervention::Omen),
        Err(SimError::InvalidIntervention(_))
    ));
    // A message to nobody alive is refused.
    assert!(
        sim.intervene(Intervention::Message {
            entity: EntityId(999_999),
            revelation: srishti_domain::Revelation::Belief {
                cause: srishti_domain::Cause::Death
            },
        })
        .is_err()
    );
    let kinds: Vec<_> = sim
        .drain_events()
        .into_iter()
        .map(|e| e.kind.name())
        .collect();
    assert_eq!(
        kinds,
        ["intervention_mode_changed", "revealed", "intervened"],
        "every act is recorded"
    );
}

#[test]
fn a_sceptic_dismisses_a_dream_that_a_believer_acts_on() {
    let (mut sim, sceptic, believer) = sceptic_and_believer();
    let dream = |entity| Intervention::Message {
        entity,
        revelation: srishti_domain::Revelation::Goal {
            goal: GoalKind::Explore,
            target: None,
        },
    };
    for _ in 0..6 {
        sim.intervene(dream(sceptic)).unwrap();
        sim.intervene(dream(believer)).unwrap();
    }
    let seen = revealed(&mut sim);
    assert_eq!(seen.len(), 12);
    assert!(
        seen.iter()
            .filter(|(e, ..)| *e == sceptic)
            .all(|(_, b, _)| !b),
        "{seen:?}"
    );
    assert!(
        seen.iter()
            .filter(|(e, ..)| *e == believer)
            .any(|(_, b, _)| *b),
        "{seen:?}"
    );
    let goal = |sim: &mut Simulation, id| sim.entity(id).unwrap().human.unwrap().social.goal;
    let g = goal(&mut sim, believer).expect("the believer took up the goal");
    assert_eq!(
        (g.kind, g.source),
        (GoalKind::Explore, GoalSource::Revealed)
    );
    assert!(
        goal(&mut sim, sceptic).is_none_or(|g| g.source != GoalSource::Revealed),
        "nothing came to the sceptic"
    );
}

#[test]
fn a_believed_dream_is_still_checked_like_a_deliberation() {
    let (mut sim, sceptic, believer) = sceptic_and_believer();
    let before = sim.entity(believer).unwrap().human.unwrap().social.goal;
    // Urged to teach a stranger they know nothing worth teaching to: believed or not, it
    // cannot become their goal.
    for _ in 0..6 {
        sim.intervene(Intervention::Message {
            entity: believer,
            revelation: srishti_domain::Revelation::Goal {
                goal: GoalKind::TeachOthers,
                target: Some(sceptic),
            },
        })
        .unwrap();
    }
    let seen = revealed(&mut sim);
    let believed: Vec<_> = seen.iter().filter(|(_, b, _)| *b).collect();
    assert!(!believed.is_empty(), "{seen:?}");
    assert!(
        believed.iter().all(|(_, _, why)| why.contains("but")),
        "{believed:?}"
    );
    assert_eq!(
        sim.entity(believer).unwrap().human.unwrap().social.goal,
        before
    );
}

#[test]
fn an_omen_in_a_drought_gives_the_willing_a_belief() {
    let (mut sim, sceptic, believer) = sceptic_and_believer();
    sim.intervene(Intervention::Drought { days: 5 }).unwrap();
    sim.drain_events();
    sim.intervene(Intervention::Omen).unwrap();
    let events = sim.drain_events();
    let (saw, moved) = events
        .iter()
        .find_map(|e| match e.kind {
            EventKind::OmenSeen { saw, moved, .. } => Some((saw, moved)),
            _ => None,
        })
        .expect("omen recorded");
    assert!(saw >= 2 && moved >= 1, "saw {saw}, moved {moved}");
    let beliefs = |sim: &mut Simulation, id| sim.entity(id).unwrap().human.unwrap().social.beliefs;
    assert!(
        beliefs(&mut sim, sceptic).is_empty(),
        "the sceptic reads nothing into it"
    );
    assert!(
        beliefs(&mut sim, believer)
            .values()
            .any(|b| b.cause == srishti_domain::Cause::Drought),
        "the believer finds an explanation for the drought"
    );
}

#[test]
fn the_deliberation_ceiling_holds_back_routine_thoughts_but_not_urgent_ones() {
    let mut sim = Simulation::create("w", valley(42, 48)).unwrap();
    sim.step(1);
    let adults: Vec<EntityId> = sim
        .world
        .resource::<Index>()
        .humans
        .iter()
        .map(|h| h.id)
        .collect();
    assert_eq!(adults.len(), 10);
    let t = sim.tick();
    {
        let mut ponder = sim.world.resource_mut::<Ponder>();
        ponder.0.clear();
        for id in &adults[..8] {
            ponder.want(*id, Trigger::Reconsider, t);
        }
        for id in &adults[8..] {
            ponder.want(*id, Trigger::Bereaved, t);
        }
    }
    // Ten people at factor 1.0 allow ceil(sqrt(10)) = 4 a day: the two grieving first, then
    // two routine ones; the other six are held back.
    let reqs = sim.deliberation_requests_within(100, 3.0, 1.0);
    assert_eq!(reqs.len(), 4);
    assert_eq!(
        reqs.iter()
            .filter(|r| r.trigger == Trigger::Bereaved)
            .count(),
        2
    );
    assert_eq!(sim.deliberation_load(), (4, 4, 6));
    assert_eq!(sim.pondering(), 0);
    // Later that day a quarrel still gets through; another routine thought does not.
    sim.world
        .resource_mut::<Ponder>()
        .want(adults[0], Trigger::Reconsider, t);
    sim.world
        .resource_mut::<Ponder>()
        .want(adults[1], Trigger::Quarrel, t);
    let reqs = sim.deliberation_requests_within(100, 3.0, 1.0);
    let got: Vec<(EntityId, Trigger)> = reqs.iter().map(|r| (r.entity, r.trigger)).collect();
    assert!(got.iter().all(|g| g.1 == Trigger::Quarrel), "{got:?}");
    // A new day resets the count.
    sim.step(day(&sim));
    let t = sim.tick();
    let mut ponder = sim.world.resource_mut::<Ponder>();
    ponder.0.clear();
    ponder.want(adults[2], Trigger::Reconsider, t);
    assert_eq!(sim.deliberation_requests_within(100, 3.0, 1.0).len(), 1);
}

#[test]
fn wrongs_by_outsiders_become_grievances_that_can_turn_friends_hostile() {
    use crate::rules::*;
    use crate::systems::faction::{next_stance, note_wrongs};
    use srishti_domain::{FightCause, HistoryEvent, Settlement, Stance};
    let place = |id: u32, residents: &[u64], homes: &[u64]| Settlement {
        id,
        name: format!("Place{id}"),
        founded_tick: 0,
        center: Position::new(0.0, 0.0),
        radius: 1.0,
        structures: homes.iter().map(|h| EntityId(*h)).collect(),
        residents: residents.iter().map(|r| EntityId(*r)).collect(),
        peak_residents: 0,
        stored_food: 0,
        quiet_days: 0,
        abandoned_tick: None,
        pressure: 0.0,
        office: None,
        election_tick: None,
        last_change_tick: None,
        elections: 0,
        factions: vec![],
        relations: vec![],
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
    };
    let mut places = vec![place(1, &[1, 2, 3], &[100]), place(2, &[4, 5], &[200])];
    let ev = |seq: u64, kind: EventKind| HistoryEvent {
        seq,
        tick: seq,
        kind,
    };
    let fight = |a: u64, b: u64, killed: Option<u64>| EventKind::Fought {
        a: EntityId(a),
        b: EntityId(b),
        cause: FightCause::Quarrel,
        hurt: vec![],
        killed: killed.map(EntityId),
        witnesses: vec![],
        x: 0.0,
        y: 0.0,
    };
    let events = vec![
        // Someone from place 2 steals from a home in place 1.
        ev(
            0,
            EventKind::Stole {
                thief: EntityId(4),
                home: EntityId(100),
                amount: 2,
                noticed_by: vec![],
            },
        ),
        // A fight inside place 1 is nobody else's business.
        ev(1, fight(1, 2, None)),
        // A fight across the two, in which place 1's person dies.
        ev(2, fight(5, 3, Some(3))),
    ];
    note_wrongs(&events, &mut places);
    let held = |p: &[Settlement], by: u32, against: u32| {
        p.iter()
            .find(|s| s.id == by)
            .and_then(|s| s.relations.iter().find(|r| r.other == against))
            .map_or(0.0, |r| r.grievance)
    };
    let one = held(&places, 1, 2);
    let two = held(&places, 2, 1);
    assert!(
        (one - (GRIEVE_THEFT + GRIEVE_FIGHT + GRIEVE_KILLING)).abs() < 1e-3,
        "{one}"
    );
    assert!((two - GRIEVE_FIGHT).abs() < 1e-3, "{two}");
    // Two more killings and place 1 is hostile to place 2 although its people still trust
    // the ones they know there.
    note_wrongs(
        &[ev(3, fight(4, 1, Some(1))), ev(4, fight(5, 2, Some(2)))],
        &mut places,
    );
    let g = held(&places, 1, 2);
    let trust = 0.8;
    assert_eq!(next_stance(Stance::Friendly, trust, 5, 0), Stance::Friendly);
    assert_eq!(
        next_stance(Stance::Friendly, trust - g, 5, 0),
        Stance::Hostile,
        "{g}"
    );
    // Place 1 counts its dead, for war weariness.
    let losses = places[0]
        .relations
        .iter()
        .find(|r| r.other == 2)
        .unwrap()
        .losses
        .len();
    assert_eq!(losses, 3);
    // Nothing is held against a place by itself.
    assert_eq!(held(&places, 1, 1), 0.0);
}

#[test]
fn movers_show_what_is_in_hand() {
    use srishti_domain::{ActivityKind as A, Inventory};
    let mut inv = Inventory::default();
    inv.items.insert(ResourceKind::StoneAxe, 1);
    inv.items.insert(ResourceKind::Wood, 2);
    inv.items.insert(ResourceKind::Berries, 3);
    assert_eq!(
        in_hand(A::Gather, false, Some(ResourceKind::Wood), &inv, None),
        (Some(ResourceKind::Wood), Some(ResourceKind::StoneAxe))
    );
    assert_eq!(
        in_hand(A::Gather, false, Some(ResourceKind::Stone), &inv, None),
        (Some(ResourceKind::Stone), None)
    );
    // Wood (3 each) outweighs berries (1 each); tools are never "carried".
    assert_eq!(
        in_hand(A::Store, false, None, &inv, None),
        (Some(ResourceKind::Wood), None)
    );
    assert_eq!(
        in_hand(A::Build, false, None, &inv, None),
        (None, Some(ResourceKind::StoneAxe))
    );
    assert_eq!(in_hand(A::Sleep, false, None, &inv, None), (None, None));
    // On the way, what they carry shows, whatever they are going to do.
    assert_eq!(
        in_hand(A::Build, true, None, &inv, None),
        (Some(ResourceKind::Wood), Some(ResourceKind::StoneAxe))
    );
    assert_eq!(
        in_hand(A::Wander, true, None, &inv, None),
        (Some(ResourceKind::Wood), None)
    );
    assert_eq!(
        in_hand(
            A::Gather,
            true,
            Some(ResourceKind::Stone),
            &Inventory::default(),
            None
        ),
        (None, None)
    );
    let book = recipes::Book::load();
    let axe = book
        .0
        .iter()
        .find(|r| r.output.contains_key(&ResourceKind::StoneAxe))
        .expect("a stone axe recipe");
    assert_eq!(
        in_hand(A::Craft, false, None, &inv, Some(axe)).1,
        Some(ResourceKind::StoneAxe)
    );

    let mut sim = Simulation::create("w", small()).unwrap();
    let mut seen = false;
    for _ in 0..30 {
        sim.step(100);
        if sim
            .movers()
            .iter()
            .any(|m| m.activity == Some(A::Gather) && m.target.is_none() && m.held.is_some())
        {
            seen = true;
            break;
        }
    }
    assert!(seen, "nobody was seen holding what they gather");
}

#[test]
fn infants_sleep_beside_their_carers_under_the_same_roof() {
    let mut sim = Simulation::create("w", valley(42, 96)).unwrap();
    sim.step(day(&sim) * 180);
    let (mut nights, mut asleep, mut roofed, mut indoors) = (0, 0, 0, 0);
    for _ in 0..540 {
        // Two hours past midnight, with mothers who have been asleep for an hour.
        sim.step(day(&sim) - sim.tick() % day(&sim) + day(&sim) / 12);
        let all = sim.entities();
        let roofs: Vec<Position> = all
            .iter()
            .filter(|e| {
                matches!(&e.body, Body::Structure(s) if s.complete && s.capacity > 0
                    && s.condition >= crate::rules::SHELTER_MIN_CONDITION)
            })
            .map(|e| e.position)
            .collect();
        let under = |p: Position| roofs.iter().any(|r| r.distance(p) <= 1.6);
        for e in &all {
            let (Body::Human { birth_tick, .. }, Some(h)) = (&e.body, &e.human) else {
                continue;
            };
            let age = (sim.tick() as i64 - birth_tick) as f32 / (96.0 * 365.0);
            let mother = h.relations.mother.and_then(|m| {
                all.iter().find(|o| {
                    o.id == m
                        && o.human.as_ref().is_some_and(|h| {
                            h.activity.kind == srishti_domain::ActivityKind::Sleep
                                && h.activity.since_tick + 4 <= sim.tick()
                        })
                        && o.locomotion.as_ref().is_some_and(|l| l.target.is_none())
                })
            });
            let Some(mother) = mother.filter(|_| age < 3.0) else {
                continue;
            };
            nights += 1;
            asleep += u32::from(h.activity.kind == srishti_domain::ActivityKind::Sleep);
            if under(mother.position) {
                roofed += 1;
                indoors += u32::from(under(e.position));
            }
        }
    }
    assert!(
        nights > 100 && roofed > 50,
        "{nights} nights, {roofed} roofed"
    );
    assert!(asleep * 100 >= nights * 98, "{asleep} of {nights} asleep");
    assert!(
        indoors * 100 >= roofed * 95,
        "{indoors} of {roofed} indoors"
    );
}
