//! Long-run sanity check: `cargo run --release -p srishti-simulation --example soak -- [years] [seed] [ticks_per_day]`.

use srishti_domain::{EventKind, WorldConfig};
use srishti_simulation::Simulation;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let years: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(10);
    let seed: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(42);
    let tpd: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(288);
    let days: u64 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(365);
    let config = WorldConfig {
        seed,
        ticks_per_day: tpd,
        ..Default::default()
    };
    let mut sim = Simulation::create("soak", config).unwrap();
    let started = std::time::Instant::now();
    for year in 1..=(years * 365 / days) {
        sim.step(u64::from(tpd) * days);
        let events = sim.drain_events();
        let mut causes = std::collections::BTreeMap::new();
        let mut acauses = std::collections::BTreeMap::new();
        let (mut born, mut bonded, mut hunted, mut taught) = (0, 0, 0, 0);
        let mut made: Vec<String> = Vec::new();
        for e in &events {
            match &e.kind {
                EventKind::Died {
                    name: Some(_),
                    cause,
                    ..
                } => *causes.entry(format!("{cause:?}")).or_insert(0) += 1,
                EventKind::Died {
                    species: Some(s),
                    cause,
                    ..
                } => *acauses.entry(format!("{s:?}/{cause:?}")).or_insert(0) += 1,
                EventKind::Born { name: Some(_), .. } => born += 1,
                EventKind::PairBonded { .. } => bonded += 1,
                EventKind::Hunted { success: true, .. } => hunted += 1,
                EventKind::Taught { .. } => taught += 1,
                EventKind::Discovered {
                    recipe,
                    first_in_world: true,
                    name,
                    ..
                } => made.push(format!("{name} discovered {recipe}")),
                EventKind::StructureCompleted { structure, .. } => {
                    made.push(format!("built {structure}"))
                }
                EventKind::KnowledgeLost { recipe } => made.push(format!("lost {recipe}")),
                EventKind::RoleRecognised { name, role, .. } => {
                    made.push(format!("{name}:{role:?}"))
                }
                EventKind::RoleLost { name, role, .. } => {
                    made.push(format!("{name} no longer {role:?}"))
                }
                _ => {}
            }
        }
        let c = sim.census();
        println!(
            "{:>5} {year:>3}: humans {:>3} {:?} preg {} gen {} | born {born} bonded {bonded} hunts {hunted} deaths {causes:?} | animals {:?} {acauses:?}",
            if days == 365 { "year" } else { "per" },
            c.humans,
            c.stages,
            c.pregnancies,
            c.max_generation,
            c.animals
        );
        println!(
            "          knowledge {:?} taught {taught} | buildings {:?} sites {} | roles {:?}",
            c.knowledge, c.structures, c.sites, c.roles
        );
    }
    println!("elapsed {:?}", started.elapsed());
}
