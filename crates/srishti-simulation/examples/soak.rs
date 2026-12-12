//! Long-run sanity check: `cargo run --release -p srishti-simulation --example soak -- [years] [seed] [ticks_per_day] [days_per_report]`.
//! `SOAK_HUMANS=100` starts with that many founders on a map scaled to match.

use srishti_domain::{DeliberationOutcome, EventKind, GoalKind, Proposal, Trigger, WorldConfig};
use srishti_simulation::Simulation;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let years: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(10);
    let seed: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(42);
    let tpd: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(288);
    let days: u64 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(365);
    // SOAK_HUMANS starts a bigger world (M6a bands); the map grows as in the bench.
    let humans: u32 = std::env::var("SOAK_HUMANS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    // SOAK_PER_MAP: founders per default-sized (96 x 96) map's worth of land; 16 by default,
    // so bands start apart with room to grow.
    let per_map: f64 = std::env::var("SOAK_PER_MAP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16.0);
    let side = ((96.0 * (f64::from(humans) / per_map).sqrt()).round() as u32).clamp(96, 1024);
    let config = WorldConfig {
        seed,
        ticks_per_day: tpd,
        humans,
        max_humans: (humans * 4).max(200),
        animals_min: humans.max(10),
        animals_max: (humans * 2).max(20),
        max_animals: (humans * 8).max(80),
        width: side,
        height: side,
        // A comparison run without records (M5h).
        records: std::env::var_os("SOAK_NO_RECORDS").is_none(),
        ..Default::default()
    };
    let mut sim = Simulation::create("soak", config).unwrap();
    let started = std::time::Instant::now();
    for year in 1..=(years * 365 / days) {
        let mut events = Vec::new();
        for _ in 0..days {
            if std::env::var_os("SOAK_THIRST").is_some() {
                for _ in 0..8 {
                    sim.step(u64::from(tpd) / 8);
                    thirst_probe(&mut sim);
                }
                sim.step(u64::from(tpd) % 8);
            } else {
                sim.step(u64::from(tpd));
            }
            events.extend(sim.drain_events());
            lead(&mut sim);
        }
        let mut causes = std::collections::BTreeMap::new();
        let mut acauses = std::collections::BTreeMap::new();
        let (mut born, mut bonded, mut hunted, mut taught) = (0, 0, 0, 0);
        let mut made: Vec<String> = Vec::new();
        let (mut harvested, mut slaughtered) = (0u32, 0u32);
        let (mut ruined, mut cleared, mut thefts, mut seen) = (0u32, 0u32, 0u32, 0u32);
        let (mut formed, mut rites, mut mournings, mut came, mut cared, mut breaches) =
            (0u32, 0u32, 0u32, 0usize, 0u32, 0u32);
        let mut swaps = 0u32;
        let (mut fights, mut killings, mut drove, mut raids) = (0u32, 0u32, 0u32, 0u32);
        let (mut insights, mut recorded, mut studied, mut recovered, mut lost) =
            (0u32, 0u32, 0u32, 0u32, 0u32);
        let mut goods: std::collections::BTreeMap<String, u32> = Default::default();
        for e in &events {
            match &e.kind {
                EventKind::BeliefFormed { .. } => formed += 1,
                EventKind::RitualHeld {
                    ritual, attendees, ..
                } => {
                    match ritual {
                        srishti_domain::RitualKind::Rite => rites += 1,
                        srishti_domain::RitualKind::Mourning => mournings += 1,
                    }
                    came += attendees.len();
                }
                EventKind::Cared { .. } => cared += 1,
                EventKind::Exchanged { gave, got, .. } => {
                    swaps += 1;
                    *goods.entry(format!("{gave:?}")).or_insert(0) += 1;
                    *goods.entry(format!("{got:?}")).or_insert(0) += 1;
                }
                EventKind::MarketRecognised { .. } => made.push("market recognised".into()),
                EventKind::MoneyEmerged { good } => made.push(format!("money: {good:?}")),
                EventKind::FactionLeft {
                    name,
                    members,
                    reason,
                    ..
                } => made.push(format!("{} left {name}: {reason}", members.len())),
                EventKind::StanceChanged {
                    a_name,
                    b_name,
                    stance,
                    ..
                } => made.push(format!("{a_name}-{b_name} {stance:?}")),
                EventKind::NormBroken { .. } => breaches += 1,
                EventKind::Fought { killed, .. } => {
                    fights += 1;
                    killings += u32::from(killed.is_some());
                }
                EventKind::DroveOff { .. } => drove += 1,
                EventKind::Raided { .. } => raids += 1,
                EventKind::Succeeded { name, .. } => made.push(format!("{name}: heir took over")),
                EventKind::RuleDeclared { name, norm, .. } => {
                    made.push(format!("{name} rule {norm:?}"))
                }
                EventKind::HearingHeld { name, verdict, .. } => {
                    made.push(format!("{name} hearing {verdict:?}"))
                }
                EventKind::SchoolFounded { name, .. } => made.push(format!("{name} school")),
                EventKind::SchoolPassed { name, .. } => made.push(format!("{name} school passed")),
                EventKind::FederationFormed { names, .. } => {
                    made.push(format!("federation {}", names.join("+")))
                }
                EventKind::GovernanceChanged { name, form, .. } => {
                    made.push(format!("{name} form {form:?}"))
                }
                EventKind::WarBegan { a_name, b_name, .. } => {
                    made.push(format!("war {a_name}-{b_name}"))
                }
                EventKind::PeaceMade { a_name, b_name, .. } => {
                    made.push(format!("peace {a_name}-{b_name}"))
                }
                EventKind::StructureRuined { .. } => ruined += 1,
                EventKind::RuinCleared { .. } => cleared += 1,
                EventKind::Stole { noticed_by, .. } => {
                    thefts += 1;
                    seen += u32::from(!noticed_by.is_empty());
                }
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
                EventKind::KnowledgeLost { recipe } => {
                    lost += 1;
                    made.push(format!("lost {recipe}"))
                }
                EventKind::Insight { name, recipe, .. } => {
                    insights += 1;
                    made.push(format!("{name} idea {recipe}"))
                }
                EventKind::Recorded { .. } => recorded += 1,
                EventKind::Studied {
                    recipe,
                    recovered: r,
                    ..
                } => {
                    studied += 1;
                    if *r {
                        recovered += 1;
                        made.push(format!("recovered {recipe} from records"))
                    }
                }
                EventKind::SettlementFounded {
                    name, residents, ..
                } => made.push(format!("founded {name} ({residents})")),
                EventKind::SettlementAbandoned { name, reason, .. } => {
                    made.push(format!("{name} {reason}"))
                }
                EventKind::LeadershipProposed {
                    name,
                    pressure,
                    reason,
                    ..
                } => made.push(format!("{name}: leader proposed ({reason}, {pressure:.2})")),
                EventKind::LeaderElected {
                    name,
                    leader,
                    voters,
                    tally,
                    ..
                } => made.push(format!(
                    "{name}: {} elected by {voters} {:?}",
                    leader.0,
                    tally
                        .iter()
                        .map(|t| (t.candidate.0, t.votes))
                        .collect::<Vec<_>>()
                )),
                EventKind::LeadershipEnded {
                    name,
                    leader,
                    reason,
                    ..
                } => made.push(format!("{name}: {} ended, {reason}", leader.0)),
                EventKind::AnimalsArrived { species, count, .. } => {
                    made.push(format!("{count} {species:?} arrived"))
                }
                EventKind::Harvested { amount, .. } => harvested += amount,
                EventKind::Tamed { species, .. } => made.push(format!("tamed a {species:?}")),
                EventKind::Slaughtered { .. } => slaughtered += 1,
                EventKind::FieldWentWild { .. } => made.push("a field went wild".into()),
                EventKind::PriorityChosen { name, priority, .. } => {
                    made.push(format!("{name}: priority {priority:?}"))
                }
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
            "          knowledge {:?} taught {taught} | buildings {:?} sites {} store {} harvested {harvested} slaughtered {slaughtered} | ruins {} ruined {ruined} cleared {cleared} thefts {thefts} seen {seen} | fights {fights} killings {killings} wolves driven off {drove} raids {raids} | roles {:?}",
            c.knowledge, c.structures, c.sites, c.stored_food, c.ruins, c.roles
        );
        {
            let all = sim.entities();
            let hs: Vec<_> = all.iter().filter_map(|e| e.human.as_ref()).collect();
            let held = |k: srishti_domain::ResourceKind| {
                hs.iter().filter(|h| h.inventory.count(k) > 0).count()
            };
            let records: usize = all
                .iter()
                .filter_map(|e| match &e.body {
                    srishti_domain::Body::Structure(st) if st.kind == "records" => {
                        Some(st.records.len())
                    }
                    _ => None,
                })
                .sum();
            println!(
                "          research: experiments {} (living, lifetime) insights {insights} | copper axes {} carts {} tallies {} | records hold {records} crafts, recorded {recorded} studied {studied} recovered {recovered} lost {lost}",
                hs.iter().map(|h| h.life.stats.experiments).sum::<u32>(),
                held(srishti_domain::ResourceKind::CopperAxe),
                held(srishti_domain::ResourceKind::Cart),
                held(srishti_domain::ResourceKind::TallyStick),
            );
        }
        {
            let all = sim.entities();
            let people: Vec<_> = all
                .iter()
                .filter_map(|e| e.human.as_ref().map(|h| (e.position, &h.social.lexicon)))
                .collect();
            let (mut near, mut nn, mut far, mut nf) = (0.0, 0, 0.0, 0);
            for (i, a) in people.iter().enumerate() {
                for b in &people[i + 1..] {
                    let u = srishti_simulation::language::understanding(a.1, b.1);
                    let d = a.0.distance(b.0);
                    if d <= 15.0 {
                        near += u;
                        nn += 1;
                    } else if d >= 40.0 {
                        far += u;
                        nf += 1;
                    }
                }
            }
            let mut wolf: Vec<&String> = people.iter().filter_map(|p| p.1.get("wolf")).collect();
            wolf.sort();
            wolf.dedup();
            println!(
                "          words: shared near {:.2} ({nn} pairs), far {:.2} ({nf} pairs) | words for wolf {:?}",
                if nn > 0 { near / nn as f32 } else { 0.0 },
                if nf > 0 { far / nf as f32 } else { 0.0 },
                wolf.iter().take(6).collect::<Vec<_>>()
            );
        }
        {
            let hs: Vec<_> = sim.entities().into_iter().filter_map(|e| e.human).collect();
            let n = hs.len().max(1) as f32;
            let warnings: u32 = hs.iter().map(|h| h.life.stats.warnings).sum();
            let told: u32 = hs.iter().map(|h| h.life.stats.told).sum();
            let lore: usize = hs.iter().map(|h| h.social.lore.len()).sum();
            let heard: usize = hs
                .iter()
                .map(|h| {
                    h.social
                        .lore
                        .iter()
                        .filter(|l| l.heard_from.is_some())
                        .count()
                })
                .sum();
            let hops = hs
                .iter()
                .flat_map(|h| h.social.lore.iter().map(|l| l.hops))
                .max()
                .unwrap_or(0);
            println!(
                "          speech: warnings {warnings} told {told} (living, lifetime) | lore per person {:.1}, heard {:.1}, max hops {hops}",
                lore as f32 / n,
                heard as f32 / n
            );
        }
        {
            let hs: Vec<_> = sim.entities().into_iter().filter_map(|e| e.human).collect();
            let n = hs.len().max(1) as f32;
            let mut held: std::collections::BTreeMap<String, usize> = Default::default();
            for h in &hs {
                for (name, b) in &h.social.beliefs {
                    *held.entry(format!("{name}/{:?}", b.cause)).or_default() += 1;
                }
            }
            let mut held: Vec<_> = held.into_iter().collect();
            held.sort_by_key(|h| std::cmp::Reverse(h.1));
            held.truncate(3);
            let norm = |k: srishti_domain::Norm| {
                hs.iter()
                    .map(|h| h.social.norms.get(&k).copied().unwrap_or(0.0))
                    .sum::<f32>()
                    / n
            };
            println!(
                "          beliefs: formed {formed}, rites {rites}, mournings {mournings}, came {came}, cared {cared}, breaches {breaches} | held {held:?} | norms share {:.2} stores {:.2}",
                norm(srishti_domain::Norm::ShareWithKin),
                norm(srishti_domain::Norm::LeaveOthersStores)
            );
        }
        {
            let hs: Vec<_> = sim.entities().into_iter().filter_map(|e| e.human).collect();
            let spec: Vec<_> = hs
                .iter()
                .filter(|h| h.social.roles.contains(&srishti_domain::Role::Craftsperson))
                .map(|h| &**h)
                .collect();
            let share = |v: &[&srishti_domain::HumanState]| {
                let by: u32 = v.iter().map(|h| h.life.stats.food_by_trade).sum();
                let ate: u32 = v.iter().map(|h| h.life.stats.meals).sum();
                by as f32 / ate.max(1) as f32
            };
            let all: Vec<_> = hs.iter().map(|h| &**h).collect();
            let eco = sim.economy();
            println!(
                "          trade: {swaps} swaps {goods:?} | food by trade: craftspeople {:.2} ({}), everyone {:.2} | markets {} money {:?} indirect {:?} | last rates {:?}",
                share(&spec),
                spec.len(),
                share(&all),
                eco.markets.len(),
                eco.money,
                eco.indirect
                    .iter()
                    .map(|(k, v)| format!("{k:?} {v:.0}"))
                    .collect::<Vec<_>>(),
                eco.ratios
                    .iter()
                    .rev()
                    .take(3)
                    .map(|r| format!("{:?} {:.1}", r.good, r.food_per_unit))
                    .collect::<Vec<_>>()
            );
        }
        let places: Vec<String> = sim
            .settlements()
            .iter()
            .filter(|s| s.active())
            .map(|s| {
                format!(
                    "{} {}p {}b {:?} pressure {:.2} {}",
                    s.name,
                    s.residents.len(),
                    s.structures.len(),
                    s.form,
                    s.pressure,
                    s.office.as_ref().map_or("no leader".into(), |o| format!(
                        "led by {} (acceptance {:.2}, {:?})",
                        o.leader.0, o.acceptance, o.priority
                    ))
                ) + &format!(
                    " factions {:?} relations {:?}",
                    s.factions
                        .iter()
                        .map(|f| f.members.len())
                        .collect::<Vec<_>>(),
                    s.relations
                        .iter()
                        .map(|r| format!(
                            "{}:{:?} {:.2} g{:.2} t{} m{} raids {} loot {}{}",
                            r.other,
                            r.stance,
                            r.trust,
                            r.grievance,
                            r.trades,
                            r.marriages,
                            r.raids,
                            r.loot,
                            if r.at_war { " WAR" } else { "" }
                        ))
                        .collect::<Vec<_>>()
                )
            })
            .collect();
        let crowd = {
            let hs: Vec<_> = sim
                .entities()
                .into_iter()
                .filter(|e| e.human.is_some())
                .map(|e| e.position)
                .collect();
            let mut n = 0;
            for i in 0..hs.len() {
                for j in (i + 1)..hs.len() {
                    if hs[i].distance(hs[j]) < 0.2 {
                        n += 1;
                    }
                }
            }
            n
        };
        println!("          settlements {places:?} | overlapping pairs {crowd} | {made:?}");
    }
    println!("elapsed {:?}", started.elapsed());
}

/// Stand-in for the offline mind, for new leaders only: name what the place lacks most.
/// Other deliberations are dropped, which leaves routine goals in place.
fn lead(sim: &mut Simulation) {
    for r in sim.deliberation_requests(usize::MAX, 3.0) {
        let (Trigger::Lead, Some(b)) = (r.trigger, &r.context.leads) else {
            continue;
        };
        let goal = if b.stored_food < b.residents * 2 {
            GoalKind::ProvideFamily
        } else if b.residents > b.beds || b.unfinished > 0 {
            GoalKind::BuildShelter
        } else if b.could_learn * 3 >= b.residents {
            GoalKind::TeachOthers
        } else {
            GoalKind::MasterCraft
        };
        sim.deliberate(DeliberationOutcome {
            entity: r.entity,
            trigger: r.trigger,
            model: "soak".into(),
            prompt_version: 0,
            tokens_in: 0,
            tokens_out: 0,
            latency_ms: 0,
            result: Ok(Proposal {
                goal,
                target: None,
                explanation: format!("{} needs this most.", b.name),
            }),
        });
    }
}

/// Debug aid: the very thirsty, what they are doing and how far water is.
fn thirst_probe(sim: &mut Simulation) {
    use srishti_domain::{Body, ResourceKind};
    let es = sim.entities();
    let water: Vec<_> = es
        .iter()
        .filter(|e| {
            matches!(
                e.body,
                Body::Resource {
                    kind: ResourceKind::Water,
                    ..
                }
            )
        })
        .map(|e| e.position)
        .collect();
    for e in &es {
        let Some(h) = &e.human else { continue };
        if h.needs.thirst < 0.95 {
            continue;
        }
        let d = water
            .iter()
            .map(|p| p.distance(e.position))
            .fold(f32::MAX, f32::min);
        println!(
            "THIRST t{} id {} {:.2} hp {:.2} {:?} [{}] water {d:.1} at ({:.0},{:.0}) to {:?} walk {}",
            sim.tick(),
            e.id.0,
            h.needs.thirst,
            h.vitals.health,
            h.activity.kind,
            h.activity.reason,
            e.position.x,
            e.position.y,
            e.locomotion.as_ref().and_then(|l| l.target),
            sim.terrain().walkable(e.position.x, e.position.y)
        );
    }
}
