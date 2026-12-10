//! Tick cost at a given population: `cargo run --release -p srishti-simulation --example perf -- <humans> <days> [ticks_per_day]`.

use srishti_domain::WorldConfig;
use srishti_simulation::Simulation;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let humans: u32 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(200);
    let days: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(5);
    let tpd: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(1440);
    let config = WorldConfig {
        humans,
        max_humans: (humans * 2).max(200),
        width: 160,
        height: 160,
        ticks_per_day: tpd,
        ..Default::default()
    };
    let mut sim = Simulation::create("perf", config).unwrap();
    sim.step(u64::from(tpd)); // warm up
    let started = std::time::Instant::now();
    let ticks = u64::from(tpd) * days;
    sim.step(ticks);
    let secs = started.elapsed().as_secs_f64();
    println!(
        "{} humans, {ticks} ticks: {:.3} ms/tick, {:.0} ticks/s",
        sim.census().humans,
        secs * 1000.0 / ticks as f64,
        ticks as f64 / secs
    );
}
