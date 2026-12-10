use super::*;
use srishti_domain::{DeathCause, ResourceKind, Species};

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
    for _ in 0..30 {
        sim.step(day(&sim) * 365);
        check_invariants(&mut sim);
        for e in sim.drain_events() {
            if let EventKind::Died {
                name: Some(_),
                cause,
                ..
            } = e.kind
            {
                *causes.entry(cause).or_default() += 1;
            }
        }
    }
    let c = sim.census();
    println!("after 30 years: {c:?}, human deaths by cause {causes:?}");
    assert!(c.humans >= 10, "band dwindled to {}", c.humans);
    assert!(c.max_generation >= 2, "no grandchildren");
    assert!(c.stats.human_births > 5);
}
