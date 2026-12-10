use super::*;
use srishti_domain::ResourceKind;

fn small() -> WorldConfig {
    WorldConfig {
        width: 48,
        height: 48,
        ticks_per_day: 288,
        ..Default::default()
    }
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
fn entities_move() {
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
}

#[test]
fn same_seed_same_trajectory() {
    let mut a = Simulation::create("w", small()).unwrap();
    let mut b = Simulation::create("w", small()).unwrap();
    a.step(3000);
    b.step(3000);
    assert_eq!(a.snapshot().unwrap(), b.snapshot().unwrap());
    assert_eq!(a.drain_events(), b.drain_events());
}

#[test]
fn snapshot_restore_continues_identically() {
    let mut straight = Simulation::create("w", small()).unwrap();
    straight.step(2500);
    let mut split = Simulation::create("w", small()).unwrap();
    split.step(1200);
    let snap = split.snapshot().unwrap();
    let json = serde_json::to_string(&snap).unwrap();
    let mut restored = Simulation::restore(serde_json::from_str(&json).unwrap()).unwrap();
    restored.step(1300);
    assert_eq!(straight.snapshot().unwrap(), restored.snapshot().unwrap());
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
        "no grazing depletion in 20 days"
    );
    // Event sequence numbers are gap-free and ordered.
    for (i, e) in events.iter().enumerate() {
        assert_eq!(e.seq, i as u64);
    }
}

#[test]
fn many_days_keep_invariants() {
    let mut sim = Simulation::create("w", WorldConfig::default()).unwrap();
    let ids: Vec<_> = sim.entities().iter().map(|e| e.id).collect();
    for _ in 0..30 {
        sim.step(u64::from(sim.config().ticks_per_day));
        let ents = sim.entities();
        assert_eq!(ents.iter().map(|e| e.id).collect::<Vec<_>>(), ids);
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
                    "{e:?} in water"
                ),
            }
        }
    }
    assert_eq!(sim.time().day, 30);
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
