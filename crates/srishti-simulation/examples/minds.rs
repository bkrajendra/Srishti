//! Diagnostic: what people know, carry and are seen as after N days, and how they spent their time.
//! `cargo run --release -p srishti-simulation --example minds -- [days] [seed]`
use srishti_domain::{Body, WorldConfig};
use srishti_simulation::Simulation;

fn main() {
    let days: u64 = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let seed: u64 = std::env::args()
        .nth(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(42);
    let config = WorldConfig {
        seed,
        ticks_per_day: 96,
        ..Default::default()
    };
    let mut sim = Simulation::create("d", config).unwrap();
    let mut counts = std::collections::BTreeMap::new();
    // Sample activities a few times a day; ticks run in between.
    for _ in 0..days * 4 {
        sim.step(24);
        for e in sim.entities() {
            if let Some(h) = &e.human {
                let reason = h.activity.reason.split(" (").next().unwrap_or_default();
                *counts
                    .entry(format!("{:?} {reason}", h.activity.kind))
                    .or_insert(0) += 1;
            }
        }
    }
    for e in sim.entities() {
        if let (Body::Human { name, .. }, Some(h)) = (&e.body, &e.human) {
            let mind: Vec<_> = h
                .knowledge
                .iter()
                .map(|(k, v)| (k.clone(), v.state, v.attempts, v.successes))
                .collect();
            println!("{name} inv {:?} mind {mind:?}", h.inventory.items);
            let s = &h.social;
            let ev: Vec<_> = s
                .evidence
                .behaviour
                .iter()
                .map(|(r, v)| format!("{r:?}:{v:.1}"))
                .collect();
            let rec: Vec<_> = s
                .evidence
                .recognised_by
                .iter()
                .map(|(r, v)| format!("{r:?}:{}", v.len()))
                .collect();
            println!(
                "    rep {:.2} roles {:?} goal {:?} memories {} evidence {ev:?} recognised {rec:?}",
                s.reputation,
                s.roles,
                s.goal.as_ref().map(|g| g.kind),
                h.memory.len()
            );
        }
    }
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by_key(|x| -x.1);
    for (k, n) in v.iter().take(30) {
        println!("{n:>7} {k}");
    }
}
