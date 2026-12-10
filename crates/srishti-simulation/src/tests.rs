use super::*;
use srishti_domain::{
    DeathCause, DeliberationOutcome, GoalKind, GoalSource, Proposal, ResourceKind, Species, Trigger,
};
use std::collections::BTreeSet;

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
