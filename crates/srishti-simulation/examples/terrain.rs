//! Print a generated map and its terrain mix: `cargo run -p srishti-simulation --example terrain -- [seed] [size]`.
//! `TERRAIN_DUMP=file` also writes width, height (u32 LE), elevations (f32 LE) and tile codes (u8).
//! Legend: `~` water, `^` mountain, `n` hill, `#` rock, `T` forest, `c` clay, `.` grass, `@` founders.

use srishti_domain::{Body, Terrain, WorldConfig};
use srishti_simulation::{nav::Regions, worldgen};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(42);
    let size: u32 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(96);
    let config = WorldConfig {
        seed,
        width: size,
        height: size,
        ..Default::default()
    };
    let g = worldgen::generate(&config);
    let t = &g.terrain;
    if let Some(path) = std::env::var_os("TERRAIN_DUMP") {
        let mut out = Vec::new();
        out.extend(t.width.to_le_bytes());
        out.extend(t.height.to_le_bytes());
        for e in &t.elevation {
            out.extend(e.to_le_bytes());
        }
        out.extend(t.tiles.iter().map(|k| k.code()));
        std::fs::write(path, out).expect("write dump");
    }
    let founders: Vec<(i64, i64)> = g
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Human { .. }))
        .map(|e| (e.position.x as i64, e.position.y as i64))
        .collect();
    for y in 0..t.height as i64 {
        let row: String = (0..t.width as i64)
            .map(|x| {
                if founders.contains(&(x, y)) {
                    return '@';
                }
                match t.get(x, y).unwrap() {
                    Terrain::Water => '~',
                    Terrain::Mountain => '^',
                    Terrain::Hill => 'n',
                    Terrain::Rock => '#',
                    Terrain::Forest => 'T',
                    Terrain::Clay => 'c',
                    Terrain::Grass => '.',
                }
            })
            .collect();
        println!("{row}");
    }
    let n = t.tiles.len() as f32;
    let share = |k: Terrain| t.tiles.iter().filter(|x| **x == k).count() as f32 / n * 100.0;
    let (lo, hi) = t
        .elevation
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), e| (a.min(*e), b.max(*e)));
    let regions = Regions::build(t);
    let largest = regions.largest().map_or(0, |r| regions.size(r));
    println!(
        "water {:.1}% mountain {:.1}% hill {:.1}% rock {:.1}% forest {:.1}% clay {:.1}% grass {:.1}%",
        share(Terrain::Water),
        share(Terrain::Mountain),
        share(Terrain::Hill),
        share(Terrain::Rock),
        share(Terrain::Forest),
        share(Terrain::Clay),
        share(Terrain::Grass)
    );
    println!(
        "elevation {lo:.0}..{hi:.0} m; largest walkable region {:.0}% of land; resources {}",
        largest as f32 / regions.land().max(1) as f32 * 100.0,
        g.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Resource { .. }))
            .count()
    );
}
