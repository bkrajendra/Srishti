//! Diagnostic: what people know and carry after N days, and how they spent their time.
//! `cargo run --release -p srishti-simulation --example minds -- [days]`
use srishti_domain::{Body, WorldConfig};
use srishti_simulation::Simulation;
fn main() {
    let days: u64 = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let mut sim = Simulation::create(
        "d",
        WorldConfig {
            seed: 42,
            ticks_per_day: 96,
            ..Default::default()
        },
    )
    .unwrap();
    let mut counts = std::collections::BTreeMap::new();
    for _ in 0..days * 24 {
        sim.step(4);
        for e in sim.entities() {
            if let Some(h) = &e.human {
                *counts
                    .entry(format!(
                        "{:?} {}",
                        h.activity.kind,
                        h.activity.reason.split(" (").next().unwrap()
                    ))
                    .or_insert(0) += 1;
            }
        }
    }
    for e in sim.entities() {
        if let (Body::Human { name, .. }, Some(h)) = (&e.body, &e.human) {
            println!(
                "{name} cur {:.2} inv {:?} mind {:?}",
                h.personality.curiosity,
                h.inventory.items,
                h.knowledge
                    .iter()
                    .map(|(k, v)| (k.clone(), v.state, v.attempts, v.successes))
                    .collect::<Vec<_>>()
            );
        }
    }
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by_key(|x| -x.1);
    for (k, n) in v.iter().take(30) {
        println!("{n:>7} {k}");
    }
}
