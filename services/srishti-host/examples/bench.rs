//! M6a scale benchmark for one population size. Run each size in its own process so the
//! memory figure is that world's alone:
//!
//! `cargo run --release -p srishti-host --example bench -- <humans> [days] [seed] [ticks_per_day]`
//!
//! The map grows with the population (about 50 people per 96 x 96 tiles, as in the default
//! world), and so does the animal count. Every simulated hour the offline scripted mind
//! answers everyone waiting to deliberate, with no budget or concurrency cap, so the call
//! count is the demand a model would see. Tokens are estimated at four characters per token
//! of the real prompt and reply.

use std::time::{Duration, Instant};

use srishti_cognition::{prompt, scripted::Scripted, think_traced};
use srishti_domain::WorldConfig;
use srishti_simulation::Simulation;

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<f64>().ok())
        })
        .map_or(f64::NAN, |kb| kb / 1024.0)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: u64| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let humans = arg(1, 100) as u32;
    let days = arg(2, 3);
    let seed = arg(3, 42);
    let tpd = arg(4, 1440) as u32;
    // BENCH_CEILING sets the deliberation ceiling factor; the host default is 10.
    let ceiling: f32 = std::env::var("BENCH_CEILING")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10.0);
    let side = ((96.0 * (f64::from(humans) / 50.0).sqrt()).round() as u32).clamp(96, 1024);
    let animals = humans.clamp(10, 1000);
    let config = WorldConfig {
        seed,
        humans,
        max_humans: (humans * 2).max(200),
        animals_min: animals,
        animals_max: animals * 3 / 2,
        max_animals: (animals * 4).min(5000 - (humans * 2).max(200)),
        width: side,
        height: side,
        ticks_per_day: tpd,
        ..Default::default()
    };
    let mut sim = Simulation::create("bench", config).expect("valid config");
    let system_chars = prompt::system_prompt().len();
    let hour = u64::from(tpd / 24).max(1);
    let backend = Scripted;
    let (mut calls, mut chars_in, mut chars_out) = (0u64, 0u64, 0u64);
    let mut ticks = Vec::with_capacity((u64::from(tpd) * days) as usize);
    let mut think_time = Duration::ZERO;
    let started = Instant::now();
    for t in 0..u64::from(tpd) * days {
        let s = Instant::now();
        sim.step(1);
        ticks.push(s.elapsed());
        if t % hour == hour - 1 {
            let s = Instant::now();
            for r in sim.deliberation_requests_within(usize::MAX, 3.0, ceiling) {
                let (out, tr) = think_traced(
                    &backend,
                    "scripted",
                    &r,
                    Duration::from_secs(5),
                    std::future::pending(),
                )
                .await;
                chars_out += tr.reply.as_ref().map_or(0, String::len) as u64;
                chars_in += (system_chars + tr.user.len()) as u64;
                calls += 1;
                sim.deliberate(out);
            }
            think_time += s.elapsed();
        }
    }
    let wall = started.elapsed();
    let census = sim.census();
    let s = Instant::now();
    let snap = sim.snapshot().expect("snapshot");
    let snap_take = s.elapsed();
    let s = Instant::now();
    let bytes = serde_json::to_vec(&snap).expect("json");
    let snap_json = s.elapsed();

    if let Some(path) = std::env::var_os("BENCH_SNAPSHOT_FILE") {
        std::fs::write(path, &bytes).expect("write snapshot");
    }
    if std::env::var_os("BENCH_SNAPSHOT_PARTS").is_some() {
        let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        let mut parts: Vec<(String, usize)> = v
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, x)| (k.clone(), x.to_string().len()))
            .collect();
        let mut kinds: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        for e in v["entities"].as_array().into_iter().flatten() {
            let body = &e["body"];
            let kind = body["kind"]
                .as_str()
                .or(body["type"].as_str())
                .unwrap_or("?")
                .to_string();
            let k = kinds.entry(kind).or_default();
            k.0 += 1;
            k.1 += e.to_string().len();
            if let Some(o) = body.as_object() {
                for (f, x) in o {
                    let k = kinds.entry(format!("  .{f}")).or_default();
                    k.0 += 1;
                    k.1 += x.to_string().len();
                }
            }
        }
        for (k, (c, n)) in &kinds {
            if *n > 100_000 {
                println!("  {k}: {c} x, {:.1} MB", *n as f64 / 1_048_576.0);
            }
        }
        parts.sort_by_key(|p| std::cmp::Reverse(p.1));
        for (k, n) in parts.iter().take(8) {
            println!("  snapshot.{k}: {:.1} MB", *n as f64 / 1_048_576.0);
        }
    }
    let n = ticks.len();
    let total: Duration = ticks.iter().sum();
    ticks.sort_unstable();
    let pct = |p: f64| ticks[((n as f64 * p) as usize).min(n - 1)].as_secs_f64() * 1000.0;
    let mean = total.as_secs_f64() * 1000.0 / n as f64;
    let per_day = |v: u64| v as f64 / days as f64;
    println!(
        "humans {humans} -> {} (animals {}), map {side}x{side}, {days} days at {tpd} ticks/day, seed {seed}",
        census.humans,
        census.animals.values().sum::<u32>()
    );
    println!(
        "tick ms: mean {mean:.3}, p50 {:.3}, p99 {:.3}, max {:.3}; {:.0} ticks/s; budget at 100x {:.0}% used",
        pct(0.5),
        pct(0.99),
        pct(1.0),
        1000.0 / mean,
        mean / 10.0 * 100.0
    );
    println!(
        "memory {:.0} MB RSS; snapshot {:.1} MB json, take {:.1} ms, encode {:.1} ms",
        rss_mb(),
        bytes.len() as f64 / 1_048_576.0,
        snap_take.as_secs_f64() * 1000.0,
        snap_json.as_secs_f64() * 1000.0
    );
    println!(
        "deliberations per day {:.0} (ceiling factor {ceiling}, {} routine held back), est. tokens in {:.0}k out {:.1}k per day; scripted mind {:.1} s of {:.1} s wall",
        per_day(calls),
        sim.deliberation_load().2,
        per_day(chars_in) / 4000.0,
        per_day(chars_out) / 4000.0,
        think_time.as_secs_f64(),
        wall.as_secs_f64()
    );
}
