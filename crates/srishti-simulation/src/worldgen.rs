//! Seeded world generation. Pure function of [`WorldConfig`]; no wall-clock or OS randomness.

use std::collections::BTreeSet;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    Body, EntityId, EntityRecord, Locomotion, Position, Relations, ResourceKind, Sex, Species,
    Terrain, TerrainGrid, Tie, WorldConfig,
};

use crate::genetics;

/// Simulated days per year, used for founder ages.
pub const DAYS_PER_YEAR: i64 = 365;

pub struct Generated {
    pub terrain: TerrainGrid,
    pub entities: Vec<EntityRecord>,
    pub next_entity_id: u64,
    pub rng: ChaCha8Rng,
    pub humans: u32,
    pub animals: u32,
    pub names: BTreeSet<String>,
}

pub fn generate(config: &WorldConfig) -> Generated {
    let mut rng = ChaCha8Rng::seed_from_u64(config.seed);
    let terrain = generate_terrain(config, &mut rng);
    let mut ids = 0u64;
    let mut next_id = || {
        let id = EntityId(ids);
        ids += 1;
        id
    };
    let mut entities = Vec::new();

    place_resources(&terrain, &mut rng, &mut entities, &mut next_id);

    let home = choose_home(&terrain, &mut rng);
    // A large founding population starts as several bands of at most `BAND_SIZE`, each at
    // its own camp (M6a). Extra camps come from their own stream, so a one-band world is
    // generated exactly as before.
    let bands = (config.humans as usize)
        .div_ceil(crate::rules::BAND_SIZE)
        .max(1);
    let camps = band_camps(
        &terrain,
        &mut ChaCha8Rng::seed_from_u64(config.seed ^ 0x4241_4e44),
        home,
        bands,
    );
    let band_of = |i: u32| i as usize * bands / (config.humans.max(1) as usize);
    let ticks_per_year = DAYS_PER_YEAR * i64::from(config.ticks_per_day);
    let females = (config.humans as f32 * config.female_ratio).round() as u32;
    let mut names = BTreeSet::new();
    let first_human = entities.len() as u64;
    let founder_ids: Vec<EntityId> = (0..u64::from(config.humans))
        .map(|k| EntityId(first_human + k))
        .collect();
    // The founders share one language (M5c), drawn from its own stream so the rest of world
    // generation is unchanged.
    let words =
        crate::language::founding(&mut ChaCha8Rng::seed_from_u64(config.seed ^ 0x5752_4453));
    for i in 0..config.humans {
        let id = next_id();
        let camp = camps[band_of(i)];
        let position = random_walkable_near(&terrain, &mut rng, camp, 4.0).unwrap_or(camp);
        let age_years = rng.random_range(18..=35i64);
        let name = genetics::unique_name(&mut rng, &mut names);
        // Founders are small bands whose members already know each other a little.
        let mut relations = Relations::default();
        let band = band_of(i);
        for other in founder_ids
            .iter()
            .enumerate()
            .filter(|(k, o)| **o != id && band_of(*k as u32) == band)
            .map(|(_, o)| o)
        {
            relations.ties.insert(
                *other,
                Tie {
                    affinity: rng.random_range(0.0..0.35),
                    trust: rng.random_range(0.2..0.4),
                    interactions: 0,
                    last_tick: 0,
                    ..srishti_domain::Tie::new(0)
                },
            );
        }
        let genome = genetics::founder_genome(&mut rng);
        let mut state = genetics::new_human_state(&mut rng, genome, relations, 0);
        state.social.lexicon = words.clone();
        let min_lifespan = ((age_years + 10) * DAYS_PER_YEAR) as u32;
        state.life.lifespan_days = state.life.lifespan_days.max(min_lifespan);
        entities.push(EntityRecord {
            id,
            position,
            body: Body::Human {
                name,
                sex: if i < females { Sex::Female } else { Sex::Male },
                birth_tick: -(age_years * ticks_per_year + rng.random_range(0..ticks_per_year)),
            },
            locomotion: Some(Locomotion {
                speed: 1.0,
                target: None,
                idle_ticks: rng.random_range(0..30),
                path: Vec::new(),
            }),
            human: Some(Box::new(state)),
            animal: None,
        });
    }

    let animal_count = rng.random_range(config.animals_min..=config.animals_max);
    let predators = config.predators_max.min(animal_count / 12);
    let herbivores = [Species::Deer, Species::Rabbit, Species::Boar];
    for i in 0..animal_count {
        let species = if i < predators {
            Species::Wolf
        } else {
            herbivores[rng.random_range(0..herbivores.len())]
        };
        let min_dist = if species.is_predator() { 30.0 } else { 12.0 };
        let position = random_walkable_far(&terrain, &mut rng, &camps, min_dist);
        let state = genetics::new_animal_state(&mut rng, species, 0, None);
        // Starting animals are young or middle-aged adults for their species.
        let rules = crate::rules::species(species);
        let age_days = rng.random_range(
            rules.maturity_years
                ..(rules
                    .maturity_years
                    .max(state.life.lifespan_days as f32 / 365.0 * 0.5))
                    + 0.01,
        ) * 365.0;
        entities.push(EntityRecord {
            id: next_id(),
            position,
            body: Body::Animal {
                species,
                sex: if rng.random_bool(0.5) {
                    Sex::Female
                } else {
                    Sex::Male
                },
                birth_tick: -((age_days as i64) * i64::from(config.ticks_per_day)),
            },
            locomotion: Some(Locomotion {
                speed: species.speed(),
                target: None,
                idle_ticks: rng.random_range(0..30),
                path: Vec::new(),
            }),
            human: None,
            animal: Some(Box::new(state)),
        });
    }

    // Ore (M5h) comes last, from its own stream, so everything above is as before.
    place_ore(
        &terrain,
        &mut ChaCha8Rng::seed_from_u64(config.seed ^ 0x4f52_4521),
        home,
        &mut entities,
        &mut next_id,
    );

    Generated {
        terrain,
        entities,
        next_entity_id: ids,
        rng,
        humans: config.humans,
        animals: animal_count,
        names,
    }
}

/// Integer hash used for lattice noise. Deterministic across platforms.
fn hash(seed: u64, x: i64, y: i64) -> f32 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn value_noise(seed: u64, x: f32, y: f32, cell: f32) -> f32 {
    let (fx, fy) = (x / cell, y / cell);
    let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (smooth(tx), smooth(ty));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let top = lerp(hash(seed, x0, y0), hash(seed, x0 + 1, y0), sx);
    let bottom = lerp(hash(seed, x0, y0 + 1), hash(seed, x0 + 1, y0 + 1), sx);
    lerp(top, bottom, sy)
}

fn fractal(seed: u64, x: f32, y: f32) -> f32 {
    0.55 * value_noise(seed, x, y, 24.0)
        + 0.3 * value_noise(seed ^ 0xA5, x, y, 10.0)
        + 0.15 * value_noise(seed ^ 0x5A, x, y, 4.0)
}

/// Highest peak, in metres. Lowlands sit around 10-40 m, hills 80-150 m, ranges above that.
pub const MAX_ELEVATION_M: f32 = 320.0;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Sharp-crested noise for mountain ranges: 1 on the crest line, falling off either side.
fn ridged(seed: u64, x: f32, y: f32) -> f32 {
    let r = |s: u64, cell: f32| 1.0 - (2.0 * value_noise(s, x, y, cell) - 1.0).abs();
    let v = 0.65 * r(seed, 22.0) + 0.35 * r(seed ^ 0x3C, 9.0);
    v * v * v
}

fn generate_terrain(config: &WorldConfig, rng: &mut ChaCha8Rng) -> TerrainGrid {
    let (w, h) = (config.width as i64, config.height as i64);
    let elev_seed: u64 = rng.random();
    let moist_seed: u64 = rng.random();
    let ridge_seed: u64 = rng.random();

    // A meandering river from north to south guarantees fresh water in every world. It is
    // laid out first so the land can be shaped into a valley around it.
    let mut river = Vec::with_capacity(h as usize);
    let mut rx = w / 2 + rng.random_range(-(w / 6)..=(w / 6));
    for _ in 0..h {
        river.push(rx);
        rx = (rx + rng.random_range(-1..=1)).clamp(2, w - 3);
    }

    let n = (w * h) as usize;
    let mut raw = Vec::with_capacity(n);
    let mut moisture = Vec::with_capacity(n);
    let mut hollow = Vec::with_capacity(n);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            // Rolling ground everywhere, rising towards the east and west edges.
            let edge = ((fx / w as f32) - 0.5).abs() * 2.0;
            let rolling = fractal(elev_seed, fx, fy);
            // Mountain ranges only where a broad mask allows, so some regions stay open.
            let mask = smoothstep(0.35, 0.62, value_noise(ridge_seed ^ 0x77, fx, fy, 36.0));
            let range = ridged(ridge_seed, fx, fy) * mask * (0.55 + 0.45 * edge);
            // The river valley: a broad floor that climbs to the surrounding hills.
            let d = (x - river[y as usize]).abs() as f32;
            let valley = smoothstep(1.5, 16.0, d);
            let e = (0.45 * rolling + 0.25 * edge + 0.9 * range) * (0.3 + 0.7 * valley);
            raw.push(e);
            hollow.push(rolling < 0.2 && d > 6.0);
            moisture.push(fractal(moist_seed, fx, fy));
        }
    }
    // Normalise so every seed spans the full relief, then bend the curve so lowlands are
    // broad and peaks are sharp.
    let (lo, hi) = raw
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), e| (a.min(*e), b.max(*e)));
    let span = (hi - lo).max(f32::EPSILON);
    let elevation: Vec<f32> = raw.iter().map(|e| ((e - lo) / span).powf(1.35)).collect();

    let mut tiles: Vec<Terrain> = elevation
        .iter()
        .zip(&moisture)
        .zip(&hollow)
        .map(|((&e, &m), &hollow)| match () {
            // Ponds and lakes collect in hollows of the rolling ground.
            _ if hollow && e < 0.3 => Terrain::Water,
            _ if e > 0.6 => Terrain::Mountain,
            _ if e > 0.42 && m < 0.5 => Terrain::Rock,
            _ if e > 0.3 => Terrain::Hill,
            _ if m > 0.56 => Terrain::Forest,
            _ => Terrain::Grass,
        })
        .collect();
    for (y, &rx) in river.iter().enumerate() {
        for dx in 0..2 {
            let x = (rx + dx).clamp(0, w - 1);
            tiles[y * w as usize + x as usize] = Terrain::Water;
        }
    }

    // Clay forms on damp banks next to water.
    let snapshot = tiles.clone();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if !matches!(snapshot[i], Terrain::Grass | Terrain::Forest) {
                continue;
            }
            let near_water = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0
                        && ny >= 0
                        && nx < w
                        && ny < h
                        && snapshot[(ny * w + nx) as usize] == Terrain::Water
                })
            });
            if near_water && moisture[i] > 0.5 && rng.random_bool(0.35) {
                tiles[i] = Terrain::Clay;
            }
        }
    }

    let elevation_m = elevation
        .iter()
        .map(|e| (4.0 + e * (MAX_ELEVATION_M - 4.0)).round())
        .collect();
    TerrainGrid {
        width: config.width,
        height: config.height,
        tiles,
        elevation: elevation_m,
    }
}

pub fn resource_params(kind: ResourceKind) -> (f32, f32) {
    // (capacity, regeneration per day)
    match kind {
        ResourceKind::Water => (1000.0, 1000.0),
        ResourceKind::Berries => (20.0, 4.0),
        ResourceKind::Fibre => (30.0, 6.0),
        ResourceKind::Wood => (50.0, 1.0),
        ResourceKind::Stone => (200.0, 0.0),
        ResourceKind::Clay => (100.0, 0.5),
        _ => (10.0, 0.0),
    }
}

fn place_resources(
    terrain: &TerrainGrid,
    rng: &mut ChaCha8Rng,
    out: &mut Vec<EntityRecord>,
    next_id: &mut impl FnMut() -> EntityId,
) {
    let (w, h) = (terrain.width as i64, terrain.height as i64);
    for y in 0..h {
        for x in 0..w {
            let t = terrain.tiles[(y * w + x) as usize];
            let shore = t == Terrain::Water
                && [(0, 1), (1, 0), (0, -1), (-1, 0)]
                    .iter()
                    .any(|(dx, dy)| terrain.get(x + dx, y + dy).is_some_and(Terrain::walkable));
            let kind = match t {
                Terrain::Water if shore && rng.random_bool(0.12) => Some(ResourceKind::Water),
                Terrain::Grass if rng.random_bool(0.02) => Some(ResourceKind::Berries),
                Terrain::Grass if rng.random_bool(0.02) => Some(ResourceKind::Fibre),
                Terrain::Forest if rng.random_bool(0.10) => Some(ResourceKind::Wood),
                Terrain::Forest if rng.random_bool(0.03) => Some(ResourceKind::Berries),
                Terrain::Rock | Terrain::Hill if rng.random_bool(0.08) => Some(ResourceKind::Stone),
                Terrain::Clay if rng.random_bool(0.3) => Some(ResourceKind::Clay),
                _ => None,
            };
            if let Some(kind) = kind {
                let (capacity, regen_per_day) = resource_params(kind);
                let quantity = if regen_per_day > 0.0 {
                    capacity * rng.random_range(0.5..=1.0)
                } else {
                    capacity
                };
                out.push(EntityRecord {
                    id: next_id(),
                    position: Position::new(x as f32 + 0.5, y as f32 + 0.5),
                    body: Body::Resource {
                        kind,
                        quantity,
                        capacity,
                        regen_per_day,
                        depleted: false,
                    },
                    locomotion: None,
                    human: None,
                    animal: None,
                });
            }
        }
    }
}

/// Copper ore (M5h): finite deposits on hill and rock tiles at the foot of mountains. If none
/// lies within a long walk of the founders, one goes on the nearest bare rock or hill past
/// the edge of camp, so every world can find it in time.
fn place_ore(
    terrain: &TerrainGrid,
    rng: &mut ChaCha8Rng,
    home: Position,
    out: &mut Vec<EntityRecord>,
    next_id: &mut impl FnMut() -> EntityId,
) {
    use crate::rules::{ORE_CHANCE, ORE_UNITS};
    let (w, h) = (terrain.width as i64, terrain.height as i64);
    let rocky = |t: Terrain| matches!(t, Terrain::Rock | Terrain::Hill);
    let taken: BTreeSet<(i64, i64)> = out
        .iter()
        .filter(|e| matches!(e.body, Body::Resource { .. }))
        .map(|e| (e.position.x.floor() as i64, e.position.y.floor() as i64))
        .collect();
    let mut spots = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if !terrain.get(x, y).is_some_and(rocky) || taken.contains(&(x, y)) {
                continue;
            }
            let foothill = (-2..=2).any(|dy| {
                (-2..=2).any(|dx| terrain.get(x + dx, y + dy) == Some(Terrain::Mountain))
            });
            if foothill && rng.random_bool(ORE_CHANCE) {
                spots.push((x, y));
            }
        }
    }
    let centre = |(x, y): (i64, i64)| Position::new(x as f32 + 0.5, y as f32 + 0.5);
    if !spots.iter().any(|s| centre(*s).distance(home) <= 60.0) {
        let mut best: Option<((i64, i64), f32)> = None;
        for y in 0..h {
            for x in 0..w {
                let d = centre((x, y)).distance(home);
                if d < 15.0 || !terrain.get(x, y).is_some_and(rocky) || taken.contains(&(x, y)) {
                    continue;
                }
                if best.is_none_or(|(_, b)| d < b) {
                    best = Some(((x, y), d));
                }
            }
        }
        spots.extend(best.map(|(s, _)| s));
    }
    for s in spots {
        out.push(EntityRecord {
            id: next_id(),
            position: centre(s),
            body: Body::Resource {
                kind: ResourceKind::Ore,
                quantity: ORE_UNITS,
                capacity: ORE_UNITS,
                regen_per_day: 0.0,
                depleted: false,
            },
            locomotion: None,
            human: None,
            animal: None,
        });
    }
}

/// Pick a walkable starting area within a few tiles of water, preferring the map centre and
/// avoiding small pockets walled in by mountains and water.
fn choose_home(terrain: &TerrainGrid, rng: &mut ChaCha8Rng) -> Position {
    let (w, h) = (terrain.width as i64, terrain.height as i64);
    let regions = crate::nav::Regions::build(terrain);
    let roomy = regions.land() / 5;
    let near_water = |x: i64, y: i64| {
        (-4..=4).any(|dy| (-4..=4).any(|dx| terrain.get(x + dx, y + dy) == Some(Terrain::Water)))
    };
    for radius in [w / 6, w / 3, w] {
        for _ in 0..400 {
            let x = w / 2 + rng.random_range(-radius..=radius);
            let y = h / 2 + rng.random_range(-radius..=radius);
            let p = Position::new(x as f32 + 0.5, y as f32 + 0.5);
            if terrain.get(x, y).is_some_and(Terrain::walkable)
                && near_water(x, y)
                && regions.size(regions.at(p)) >= roomy
            {
                return p;
            }
        }
    }
    Position::new(w as f32 / 2.0, h as f32 / 2.0)
}

/// Camps for `bands` founding bands: the first is `home`; the others are walkable spots by
/// water, in land joined to home, kept apart from each other where the map allows.
fn band_camps(
    terrain: &TerrainGrid,
    rng: &mut ChaCha8Rng,
    home: Position,
    bands: usize,
) -> Vec<Position> {
    let mut camps = vec![home];
    if bands <= 1 {
        return camps;
    }
    let regions = crate::nav::Regions::build(terrain);
    let (w, h) = (terrain.width as f32, terrain.height as f32);
    let near_water = |x: i64, y: i64| {
        (-4..=4).any(|dy| (-4..=4).any(|dx| terrain.get(x + dx, y + dy) == Some(Terrain::Water)))
    };
    // Spread the camps over the land: start far apart and settle for less on crowded maps.
    let mut apart = (w * h / bands as f32).sqrt() * 0.8;
    while camps.len() < bands {
        let mut placed = false;
        for _ in 0..600 {
            let p = Position::new(
                rng.random_range(2.0..w - 2.0).floor() + 0.5,
                rng.random_range(2.0..h - 2.0).floor() + 0.5,
            );
            if terrain.walkable(p.x, p.y)
                && near_water(p.x as i64, p.y as i64)
                && regions.reachable(home, p)
                && camps.iter().all(|c| c.distance(p) >= apart)
            {
                camps.push(p);
                placed = true;
                break;
            }
        }
        if !placed {
            apart *= 0.8;
            if apart < 4.0 {
                // Nowhere else fits: share the camps already found.
                let have = camps.len();
                for k in have..bands {
                    camps.push(camps[k % have]);
                }
            }
        }
    }
    camps
}

pub fn random_walkable_near(
    terrain: &TerrainGrid,
    rng: &mut ChaCha8Rng,
    centre: Position,
    radius: f32,
) -> Option<Position> {
    for _ in 0..16 {
        let p = Position::new(
            (centre.x + rng.random_range(-radius..=radius)).clamp(0.0, terrain.width as f32 - 0.01),
            (centre.y + rng.random_range(-radius..=radius))
                .clamp(0.0, terrain.height as f32 - 0.01),
        );
        if terrain.walkable(p.x, p.y) {
            return Some(p);
        }
    }
    None
}

fn random_walkable_far(
    terrain: &TerrainGrid,
    rng: &mut ChaCha8Rng,
    camps: &[Position],
    min_dist: f32,
) -> Position {
    let mut fallback = camps[0];
    for _ in 0..500 {
        let p = Position::new(
            rng.random_range(0.0..terrain.width as f32),
            rng.random_range(0.0..terrain.height as f32),
        );
        if terrain.walkable(p.x, p.y) {
            fallback = p;
            if camps.iter().all(|c| p.distance(*c) >= min_dist) {
                return p;
            }
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_world() {
        let c = WorldConfig::default();
        let a = generate(&c);
        let b = generate(&c);
        assert_eq!(a.terrain, b.terrain);
        assert_eq!(a.entities, b.entities);
    }

    #[test]
    fn different_seed_different_world() {
        let a = generate(&WorldConfig::default());
        let b = generate(&WorldConfig {
            seed: 7,
            ..Default::default()
        });
        assert_ne!(a.terrain, b.terrain);
    }

    #[test]
    fn population_matches_config_and_is_on_land() {
        let c = WorldConfig::default();
        let g = generate(&c);
        let humans: Vec<_> = g
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Human { .. }))
            .collect();
        let animals = g
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Animal { .. }))
            .count() as u32;
        assert_eq!(humans.len() as u32, c.humans);
        assert!((c.animals_min..=c.animals_max).contains(&animals));
        for e in g.entities.iter().filter(|e| e.locomotion.is_some()) {
            assert!(
                g.terrain.walkable(e.position.x, e.position.y),
                "{e:?} spawned on water"
            );
        }
        // Survivable start: water within a short walk of the founders.
        let water_near = g.entities.iter().any(|e| {
            matches!(
                e.body,
                Body::Resource {
                    kind: ResourceKind::Water,
                    ..
                }
            ) && e.position.distance(humans[0].position) < 15.0
        });
        assert!(water_near);
        for kind in [
            ResourceKind::Berries,
            ResourceKind::Wood,
            ResourceKind::Stone,
            ResourceKind::Clay,
            ResourceKind::Fibre,
        ] {
            assert!(
                g.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Resource { kind: k, .. } if k == kind)),
                "missing {kind:?}"
            );
        }
    }

    #[test]
    fn a_large_founding_population_starts_as_separate_bands() {
        let config = WorldConfig {
            humans: 60,
            max_humans: 200,
            width: 160,
            height: 160,
            ..WorldConfig::default()
        };
        let g = generate(&config);
        let humans: Vec<&EntityRecord> = g.entities.iter().filter(|e| e.human.is_some()).collect();
        assert_eq!(humans.len(), 60);
        // Three bands of 20: each knows only its own 19 others.
        let ids: Vec<EntityId> = humans.iter().map(|h| h.id).collect();
        let mut camps = Vec::new();
        for (k, h) in humans.iter().enumerate() {
            let ties = &h.human.as_ref().unwrap().relations.ties;
            assert_eq!(ties.len(), 19, "founder {k}");
            let band = k / 20;
            assert!(
                ties.keys()
                    .all(|o| ids.iter().position(|x| x == o).unwrap() / 20 == band)
            );
            if k % 20 == 0 {
                camps.push(h.position);
            }
        }
        for (i, a) in camps.iter().enumerate() {
            for b in &camps[i + 1..] {
                assert!(a.distance(*b) > 20.0, "camps {a:?} and {b:?} too close");
            }
        }
    }
}
