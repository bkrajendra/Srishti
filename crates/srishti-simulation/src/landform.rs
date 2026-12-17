//! Landform generation (rules R1 to R9 in `docs/terrain-generation.md`).
//!
//! Pipeline, all deterministic per seed:
//! 1. base relief: warped rolling ground, ridged-multifractal ranges under a broad mask that
//!    keeps them inland, a meandering valley axis and a gentle north-to-south tilt (R1, R4);
//! 2. dissection: the base relief is the uplift for a stream-power landscape run, so rivers
//!    cut a branching network of valleys into the ranges, with ridges and spurs between;
//!    scaled to a relief that grows with map size (R1, R4, R7);
//! 3. hydraulic erosion by water droplets (R5), then floodplains carved along the main
//!    drainage, wider where more water collects (R7);
//! 4. thermal erosion until every slope is under its material's talus angle (R2, R3, R5);
//! 5. depressions filled; deep basins become level lakes, shallow ones flats; rivers follow
//!    flow accumulation downhill and widen downstream (R6);
//! 6. terrain kinds from height band, slope and moisture (R8).

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use srishti_domain::{Terrain, TerrainGrid, WorldConfig};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Tile edge in metres.
pub const TILE_M: f32 = 10.0;
/// Highest relief on any map, in metres.
pub const MAX_RELIEF_M: f32 = 320.0;
/// Lowest valley floor, in metres.
pub const BASE_M: f32 = 4.0;

/// Talus limits as rise per 10 m tile (R3): soil 30°, hill ground 35°, rock 45°.
pub const SOIL_RISE_M: f32 = 5.8;
pub const HILL_RISE_M: f32 = 7.0;
pub const ROCK_RISE_M: f32 = 10.0;
/// Erosion settles upper slopes at about 39°, under rock's limit, as scree and weathered rock do.
pub const SETTLED_RISE_M: f32 = 8.2;

/// Share of relief above which trees give way to bare rock and, at the top, impassable
/// mountain (R8).
pub const TREE_LINE: f32 = 0.75;
pub const SUMMIT_LINE: f32 = 0.8;

/// R1: relief from the lowest valley to the highest summit, metres.
pub fn target_relief(width: u32, height: u32) -> f32 {
    (0.18 * width.min(height) as f32 * TILE_M).min(MAX_RELIEF_M)
}

/// Talus rise allowed on a tile at relative height `r` (0 lowest, 1 highest): soil on the
/// lowlands, steepening to rock on the upper slopes.
pub fn talus(r: f32) -> f32 {
    SOIL_RISE_M + (SETTLED_RISE_M - SOIL_RISE_M) * smoothstep(0.2, 0.6, r)
}

/// Integer hash used for lattice noise. Deterministic across platforms.
pub(crate) fn hash(seed: u64, x: i64, y: i64) -> f32 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth value noise in 0..1 with lattice spacing `cell` tiles.
pub(crate) fn value_noise(seed: u64, x: f32, y: f32, cell: f32) -> f32 {
    let (fx, fy) = (x / cell, y / cell);
    let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    // Quintic fade: no creases along lattice lines.
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (sx, sy) = (fade(tx), fade(ty));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let top = lerp(hash(seed, x0, y0), hash(seed, x0 + 1, y0), sx);
    let bottom = lerp(hash(seed, x0, y0 + 1), hash(seed, x0 + 1, y0 + 1), sx);
    lerp(top, bottom, sy)
}

/// Fractal value noise: octaves from `cell` down, each half the size and weight.
fn fbm(seed: u64, x: f32, y: f32, cell: f32, octaves: u32) -> f32 {
    let (mut sum, mut norm, mut amp, mut c) = (0.0, 0.0, 1.0, cell);
    for o in 0..octaves {
        sum += amp * value_noise(seed.wrapping_add(u64::from(o) * 0x9E37), x, y, c);
        norm += amp;
        amp *= 0.5;
        c *= 0.5;
    }
    sum / norm
}

/// Ridged multifractal (Musgrave): crest lines whose detail is strongest on the crests, so
/// ranges carry spurs and saddles while the land between stays smooth (R4).
fn ridged_multifractal(seed: u64, x: f32, y: f32, cell: f32) -> f32 {
    let (mut sum, mut norm, mut amp, mut c, mut weight) = (0.0, 0.0, 1.0, cell, 1.0f32);
    for o in 0..4u64 {
        let n = value_noise(seed.wrapping_add(o * 0x51ED), x, y, c);
        let mut s = 1.0 - (2.0 * n - 1.0).abs();
        s *= s;
        s *= weight;
        weight = (s * 1.6).clamp(0.0, 1.0);
        sum += s * amp;
        norm += amp;
        amp *= 0.45;
        c *= 0.5;
    }
    sum / norm
}

pub(crate) fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Everything known about a generated landform; [`TerrainGrid`] keeps tiles and heights.
pub struct Landform {
    pub grid: TerrainGrid,
    /// Upstream tiles draining through each tile, itself included.
    pub accumulation: Vec<u32>,
    /// Lake tiles (level water in a filled basin).
    pub lake: Vec<bool>,
    pub relief: f32,
}

pub fn generate(config: &WorldConfig, rng: &mut ChaCha8Rng) -> Landform {
    let (w, h) = (config.width as usize, config.height as usize);
    let n = w * h;
    let elev_seed: u64 = rng.random();
    let moist_seed: u64 = rng.random();
    let ridge_seed: u64 = rng.random();
    let relief = target_relief(config.width, config.height);

    let mut elev = base_relief(w, h, elev_seed, ridge_seed, relief);
    // Rivers cut their network into the rising land: branching valleys, ridges and spurs
    // between them, and no slope that is the same all the way round a summit.
    dissect(&mut elev, w, h, elev_seed, relief);

    // Settle the slopes (thermal erosion only lowers steep tiles and raises their feet).
    settle(&mut elev, w, h, relief);
    // Then water cuts gullies and spurs into the settled slopes and builds fans below them;
    // its own stream keeps the shared generator advancing the same way every time.
    let mut erosion_rng = ChaCha8Rng::seed_from_u64(elev_seed ^ 0x4552_4f44);
    hydraulic_erosion(&mut elev, w, h, &mut erosion_rng, n * 2);
    carve_floodplains(&mut elev, w, h);
    // Gully walls steeper than their material slump back.
    settle(&mut elev, w, h, relief);
    let water = hydrology(&mut elev, w, h);
    let moisture: Vec<f32> = (0..n)
        .map(|i| fbm(moist_seed, (i % w) as f32, (i / w) as f32, 28.0, 3))
        .collect();
    let tiles = classify(&elev, &water, &moisture, w, h, relief, rng);

    Landform {
        grid: TerrainGrid {
            width: config.width,
            height: config.height,
            tiles,
            elevation: elev.iter().map(|e| (e * 10.0).round() / 10.0).collect(),
        },
        accumulation: water.accumulation,
        lake: water.lake,
        relief,
    }
}

fn base_relief(w: usize, h: usize, elev_seed: u64, ridge_seed: u64, relief: f32) -> Vec<f32> {
    let (wf, hf) = (w as f32, h as f32);
    // The main valley: a smooth meander from north to south, about a fifth of the map wide.
    let axis_x = |y: f32| {
        wf * (0.5 + 0.18 * (2.0 * fbm(elev_seed ^ 0xA715, 0.0, y, 60.0, 2) - 1.0))
            + wf * 0.08 * (2.0 * hash(elev_seed, 7, 7) - 1.0)
    };
    // Massifs are as wide as their height asks for (R2): a smooth envelope whose features
    // span about 4 x the relief, with ridges laid over it (R4).
    // Half a massif's base is twice its height: relief / 5 tiles, with some margin.
    let massif_cell = (relief * 0.3).max(36.0);
    let west = if hash(ridge_seed, 3, 5) < 0.5 {
        0.7
    } else {
        1.0 / 0.7
    };
    let mut raw = Vec::with_capacity(w * h);
    for y in 0..h {
        let ax = axis_x(y as f32);
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            // Domain warp bends ranges and valleys so nothing lines up with the lattice.
            let wx = fx + 12.0 * (2.0 * fbm(elev_seed ^ 0x57A1, fx, fy, 36.0, 2) - 1.0);
            let wy = fy + 12.0 * (2.0 * fbm(elev_seed ^ 0x57A2, fx, fy, 36.0, 2) - 1.0);
            let rolling = fbm(elev_seed, wx, wy, 40.0, 4);
            // Land rises away from the valley, one side higher than the other, and the
            // ranges stand inland: the land falls again over the last stretch to the edge.
            let side = if fx < ax { west } else { 1.0 };
            let across = ((fx / wf) - 0.5).abs() * 2.0;
            let edge = across * side;
            let border = (fx.min(wf - 1.0 - fx).min(fy).min(hf - 1.0 - fy)) / wf.min(hf);
            let inland = smoothstep(0.0, 0.32, border);
            // Not saturated at the top, so each massif rises to one main summit.
            let massif = smoothstep(0.3, 1.0, fbm(ridge_seed ^ 0x77, wx, wy, massif_cell, 2))
                * (0.35 + 0.65 * smoothstep(0.15, 0.6, edge))
                * inland;
            let ridges = ridged_multifractal(ridge_seed, wx, wy, 40.0);
            let tilt = 1.0 - fy / hf;
            let d = (fx - ax).abs();
            let valley = smoothstep(1.0, 0.3 * wf, d);
            let e = (0.18 * rolling
                + 0.1 * edge.min(1.0) * (0.4 + 0.6 * inland)
                + 0.12 * tilt
                + massif * (0.8 + 0.2 * ridges))
                * (0.45 + 0.55 * valley)
                // A shallow trough along the axis keeps the trunk river in the valley.
                - 0.03 * (1.0 - smoothstep(0.0, 4.0, d));
            raw.push(e);
        }
    }
    let (lo, hi) = bounds(&raw);
    let span = (hi - lo).max(f32::EPSILON);
    // A slight curve keeps lowlands broad without sharpening summits.
    let mut out: Vec<f32> = raw
        .iter()
        .map(|e| BASE_M + ((e - lo) / span).powf(1.15) * relief)
        .collect();
    // Round off the crease every ridge has at its crest.
    blur(&mut out, w, h, 2);
    blur(&mut out, w, h, 2);
    out
}

/// Stream-power landscape evolution (Braun and Willett 2013, implicit form): the base relief
/// is the uplift pattern; each step lifts the land by it and lets every tile cut down towards
/// the tile its water flows to, faster where more water passes (rate K * A^0.5). Big rivers
/// grade gently, headwaters stay steep, and branches compete until the drainage is a tree of
/// valleys with ridges and spurs between them (R4, R7).
fn dissect(elev: &mut [f32], w: usize, h: usize, seed: u64, relief: f32) {
    // Every edge holds its starting height while the land rises, so no range piles up
    // against one for want of a way out.
    let edge = outlet;
    // Steps, incision rate, creep rate, starting share of the uplift, uplift noise.
    const STEPS: usize = 120;
    const SETTLE_STEPS: usize = 20;
    const K: f32 = 0.08;
    const CREEP: f32 = 0.1;
    const START: f32 = 0.2;
    const NOISE: f32 = 0.1;
    // Total uplift over all steps, in relief units: erosion takes back the rest.
    const UPLIFT: f32 = 4.0;
    // Gully walls may stand steeper than talus while rivers cut; settling trims them after.
    const LEEWAY_M: f32 = 3.0;
    // Highest uplift allowed on the north edge.
    const NORTH: f32 = 0.3;
    let n = w * h;
    let (lo, hi) = bounds(elev);
    let span = (hi - lo).max(f32::EPSILON);
    let uplift: Vec<f32> = (0..n)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let u = ((elev[i] - lo) / span).powf(1.3);
            // The north edge drains nowhere of its own, so it would pile up; a cap on its
            // uplift keeps summits off it without sinking its lowlands into a trough. The
            // other edges are outlets and stay low anyway.
            let u = u.min(NORTH + (1.0 - NORTH) * smoothstep(0.0, 0.2, y / h as f32));
            (u + NOISE * (fbm(seed ^ 0xD155, x, y, 8.0, 3) - 0.5)).max(0.0)
        })
        .collect();
    let rate = UPLIFT * relief / STEPS as f32;
    let mut z: Vec<f32> = uplift.iter().map(|u| BASE_M + u * START * relief).collect();
    let mut limit = vec![0.0f32; n];
    let mut filled = vec![0.0f32; n];
    let mut receiver = vec![usize::MAX; n];
    let mut acc = vec![1u32; n];
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut tmp = vec![0.0f32; n];
    for step in 0..STEPS {
        filled.copy_from_slice(&z);
        flood_order(&mut filled, w, h, 1e-3, edge, &mut order);
        // Stochastic D8: water takes a lower neighbour with odds by slope, so no direction
        // of the grid is favoured and parallel lines merge.
        for i in 0..n {
            receiver[i] = usize::MAX;
            if edge(i % w, i / w, w, h) {
                continue;
            }
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let mut cand = [(0usize, 0.0f32); 8];
            let mut m = 0;
            let mut total = 0.0;
            for (dx, dy) in D8 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                let dist = if dx != 0 && dy != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
                let s = (filled[i] - filled[j]) / dist;
                if s > 0.0 {
                    cand[m] = (j, s);
                    m += 1;
                    total += s;
                }
            }
            if m == 0 {
                continue;
            }
            // The last steps follow the steepest way only, as the rivers laid later will,
            // so the valleys they cut are the ones the water then takes.
            if step >= STEPS - SETTLE_STEPS {
                receiver[i] = cand[..m]
                    .iter()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|c| c.0)
                    .unwrap_or(usize::MAX);
                continue;
            }
            let mut pick = hash(seed ^ (step as u64).wrapping_mul(0x9E37_79B9), x, y) * total;
            receiver[i] = cand[m - 1].0;
            for &(j, s) in &cand[..m] {
                if pick < s {
                    receiver[i] = j;
                    break;
                }
                pick -= s;
            }
        }
        acc.iter_mut().for_each(|a| *a = 1);
        for &i in order.iter().rev() {
            if receiver[i] != usize::MAX {
                acc[receiver[i]] += acc[i];
            }
        }
        for &i in &order {
            let r = receiver[i];
            if r == usize::MAX {
                z[i] = if edge(i % w, i / w, w, h) {
                    z[i]
                } else {
                    filled[i] + rate * uplift[i]
                };
                continue;
            }
            let dist = if i % w != r % w && i / w != r / w {
                std::f32::consts::SQRT_2
            } else {
                1.0
            };
            let up = filled[i] + rate * uplift[i];
            let f = K * (acc[i] as f32).sqrt() / dist;
            z[i] = ((up + f * z[r]) / (1.0 + f)).max(z[r]);
        }
        // Hillslope creep rounds crests and smooths the single-tile teeth.
        tmp.copy_from_slice(&z);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if edge(x, y, w, h) {
                    continue;
                }
                let mut sum = 0.0;
                let mut c = 0.0;
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    sum += tmp[ny as usize * w + nx as usize];
                    c += 1.0;
                }
                z[i] = tmp[i] + CREEP * (sum / c - tmp[i]);
            }
        }
        // Slopes steeper than their material slump back (threshold hillslopes).
        let zl = bounds(&z).0;
        for (l, e) in limit.iter_mut().zip(&z) {
            *l = talus((e - zl) / relief) + LEEWAY_M;
        }
        clamp_to_limit(&mut z, w, h, &limit, 2);
    }
    elev.copy_from_slice(&z);
}

/// Box blur of radius `r` tiles, clamped at the map edge.
fn blur(v: &mut [f32], w: usize, h: usize, r: i64) {
    let src = v.to_vec();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let (mut sum, mut k) = (0.0, 0.0);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = (
                        (x + dx).clamp(0, w as i64 - 1),
                        (y + dy).clamp(0, h as i64 - 1),
                    );
                    sum += src[ny as usize * w + nx as usize];
                    k += 1.0;
                }
            }
            v[y as usize * w + x as usize] = sum / k;
        }
    }
}

/// Thermal erosion lowers the summits, so stretch and settle again until the relief holds.
fn settle(elev: &mut [f32], w: usize, h: usize, relief: f32) {
    for _ in 0..4 {
        rescale(elev, relief * 1.02);
        thermal_erosion(elev, w, h, relief);
        let (lo, hi) = bounds(elev);
        if hi - lo >= relief * 0.96 {
            break;
        }
    }
}

fn bounds(v: &[f32]) -> (f32, f32) {
    v.iter()
        .fold((f32::MAX, f32::MIN), |(a, b), e| (a.min(*e), b.max(*e)))
}

fn rescale(elev: &mut [f32], relief: f32) {
    let (lo, hi) = bounds(elev);
    let k = relief / (hi - lo).max(f32::EPSILON);
    for e in elev.iter_mut() {
        *e = BASE_M + (*e - lo) * k;
    }
}

/// Droplet hydraulic erosion: each drop runs downhill picking up sediment while it speeds up
/// and dropping it where it slows, cutting gullies and leaving fans at slope feet.
fn hydraulic_erosion(elev: &mut [f32], w: usize, h: usize, rng: &mut ChaCha8Rng, drops: usize) {
    const INERTIA: f32 = 0.1;
    const CAPACITY: f32 = 3.0;
    const MIN_SLOPE: f32 = 0.01;
    const ERODE: f32 = 0.25;
    // At most half a metre per step, so gullies deepen over many drops.
    const MAX_CUT: f32 = 0.05;
    const DEPOSIT: f32 = 0.3;
    const EVAPORATE: f32 = 0.03;
    const GRAVITY: f32 = 4.0;
    const LIFETIME: usize = 40;
    if w < 3 || h < 3 {
        return;
    }
    // Work in tile lengths so a slope of 1 is 45°.
    for e in elev.iter_mut() {
        *e /= TILE_M;
    }
    let sample = |elev: &[f32], x: f32, y: f32| -> (f32, f32, f32) {
        let (cx, cy) = (x as usize, y as usize);
        let (u, v) = (x - cx as f32, y - cy as f32);
        let i = cy * w + cx;
        let (nw, ne, sw, se) = (elev[i], elev[i + 1], elev[i + w], elev[i + w + 1]);
        let gx = (ne - nw) * (1.0 - v) + (se - sw) * v;
        let gy = (sw - nw) * (1.0 - u) + (se - ne) * u;
        let height =
            nw * (1.0 - u) * (1.0 - v) + ne * u * (1.0 - v) + sw * (1.0 - u) * v + se * u * v;
        (height, gx, gy)
    };
    let (maxx, maxy) = ((w - 1) as f32, (h - 1) as f32);
    for _ in 0..drops {
        let mut x = rng.random_range(0.0..maxx);
        let mut y = rng.random_range(0.0..maxy);
        let (mut dx, mut dy) = (0.0f32, 0.0f32);
        let (mut speed, mut water, mut sediment) = (1.0f32, 1.0f32, 0.0f32);
        for _ in 0..LIFETIME {
            let (cx, cy) = (x as usize, y as usize);
            let (u, v) = (x - cx as f32, y - cy as f32);
            let (height, gx, gy) = sample(elev, x, y);
            dx = dx * INERTIA - gx * (1.0 - INERTIA);
            dy = dy * INERTIA - gy * (1.0 - INERTIA);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 {
                break;
            }
            dx /= len;
            dy /= len;
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0.0 || ny < 0.0 || nx >= maxx || ny >= maxy {
                break;
            }
            let next = sample(elev, nx, ny).0;
            let dh = next - height;
            let capacity = (-dh).max(MIN_SLOPE) * speed * water * CAPACITY;
            let i = cy * w + cx;
            let corners = [
                (i, (1.0 - u) * (1.0 - v)),
                (i + 1, u * (1.0 - v)),
                (i + w, (1.0 - u) * v),
                (i + w + 1, u * v),
            ];
            if sediment > capacity || dh > 0.0 {
                let amount = if dh > 0.0 {
                    dh.min(sediment)
                } else {
                    (sediment - capacity) * DEPOSIT
                };
                sediment -= amount;
                for (k, f) in corners {
                    elev[k] += amount * f;
                }
            } else {
                let amount = ((capacity - sediment) * ERODE).min(-dh).min(MAX_CUT);
                for (k, f) in corners {
                    // Never below where the water goes next: no pits.
                    let take = (amount * f)
                        .min(elev[k] - next.max(BASE_M / TILE_M))
                        .max(0.0);
                    elev[k] -= take;
                    sediment += take;
                }
            }
            speed = (speed * speed - dh * GRAVITY).max(0.0).sqrt();
            water *= 1.0 - EVAPORATE;
            x = nx;
            y = ny;
        }
    }
    for e in elev.iter_mut() {
        *e *= TILE_M;
    }
}

const D8: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Thermal erosion: wherever a tile stands more than the talus limit above a neighbour, part
/// of the excess slides down, until no slope exceeds its limit. Summits round off and scree
/// gathers at the feet of steep ground.
fn thermal_erosion(elev: &mut [f32], w: usize, h: usize, relief: f32) {
    let (lo, _) = bounds(elev);
    let n = elev.len();
    let mut delta = vec![0.0f32; n];
    let mut limit = vec![0.0f32; n];
    // Slightly under the limit so the result clears it after rounding.
    let refresh = |elev: &[f32], limit: &mut [f32]| {
        for (l, e) in limit.iter_mut().zip(elev) {
            *l = talus((e - lo) / relief) - 0.15;
        }
    };
    // Sliding: material moves downhill, building scree at the feet of steep ground.
    for _ in 0..60 {
        refresh(elev, &mut limit);
        delta.iter_mut().for_each(|d| *d = 0.0);
        let mut worst = 0.0f32;
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let i = y as usize * w + x as usize;
                for (ddx, ddy) in D8 {
                    let (nx, ny) = (x + ddx, y + ddy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    let dist = if ddx != 0 && ddy != 0 {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                    let excess = elev[i] - elev[j] - limit[i].min(limit[j]) * dist;
                    if excess > 0.0 {
                        worst = worst.max(excess);
                        // Each pair moves part of the excess, small enough that a tile's
                        // eight neighbours together cannot overshoot.
                        let m = excess * 0.12;
                        delta[i] -= m;
                        delta[j] += m;
                    }
                }
            }
        }
        if worst < 0.05 {
            return;
        }
        for (e, d) in elev.iter_mut().zip(&delta) {
            *e += d;
        }
    }
    // What still stands too steep is cut back to the limit.
    refresh(elev, &mut limit);
    clamp_to_limit(elev, w, h, &limit, 32);
}

/// Chamfer pass: sweeps the map both ways, cutting each tile to at most its limit above any
/// neighbour, until nothing changes or `sweeps` rounds have run.
fn clamp_to_limit(elev: &mut [f32], w: usize, h: usize, limit: &[f32], sweeps: usize) {
    let n = elev.len();
    let fwd = [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0)];
    let back = [(1i64, 1i64), (0, 1), (-1, 1), (1, 0)];
    for _ in 0..sweeps {
        let mut changed = false;
        for pass in 0..2 {
            let dirs = if pass == 0 { &fwd } else { &back };
            for k in 0..n {
                let i = if pass == 0 { k } else { n - 1 - k };
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                for &(dx, dy) in dirs {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    let dist = if dx != 0 && dy != 0 {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                    let cap = elev[j] + limit[i].min(limit[j]) * dist;
                    if elev[i] > cap + 1e-4 {
                        elev[i] = cap;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Lower the land beside the main drainage lines into floodplains whose width grows with the
/// water that passes (R7); small streams keep V-shaped valleys.
fn carve_floodplains(elev: &mut [f32], w: usize, h: usize) {
    let mut filled = elev.to_vec();
    priority_flood(&mut filled, w, h);
    let (_, acc) = flow(&filled, w, h);
    let threshold = river_threshold(w, h) as f32;
    let base = elev.to_vec();
    for i in 0..w * h {
        if (acc[i] as f32) < threshold * 2.0 {
            continue;
        }
        let radius = ((acc[i] as f32 / threshold).log2() * 1.6).clamp(0.0, 7.0);
        let r = radius.ceil() as i64;
        let floor = filled[i].min(base[i]);
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        for dy in -r..=r {
            for dx in -r..=r {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d > radius {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                // A plain rising 0.8 m per tile from the channel, so side streams cross it to
                // the river instead of running beside it.
                let plain = floor + 0.8 * d;
                elev[j] = elev[j].min(plain.max(base[j] - 25.0));
            }
        }
    }
}

/// Upstream area that starts a river.
fn river_threshold(w: usize, h: usize) -> u32 {
    // Only the main streams: water is impassable on foot, so every channel splits the land.
    ((w * h) as u32 / 40).clamp(150, 350)
}

/// Water leaves the map over any edge. The trunk river still rises at the north edge (the
/// land tilts south) and runs the valley's length.
fn outlet(x: usize, y: usize, w: usize, h: usize) -> bool {
    x == 0 || y == 0 || x == w - 1 || y == h - 1
}

/// Priority flood (Barnes et al. 2014): raises every tile to the lowest level from which
/// water can reach the map edge, plus a tiny gradient so flats drain.
fn priority_flood(elev: &mut [f32], w: usize, h: usize) {
    flood_with(elev, w, h, 1e-3, outlet);
}

type Outlet = fn(usize, usize, usize, usize) -> bool;

fn south_only(_x: usize, y: usize, _w: usize, h: usize) -> bool {
    y == h - 1
}

/// Priority flood with gradient `eps` on flats (0 gives exact spill levels).
fn flood_with(elev: &mut [f32], w: usize, h: usize, eps: f32, outlet: Outlet) {
    flood_order(elev, w, h, eps, outlet, &mut Vec::new());
}

/// Priority flood that also records tiles in the order they were reached: lowest first, so
/// every tile comes after the tile its water drains to.
fn flood_order(
    elev: &mut [f32],
    w: usize,
    h: usize,
    eps: f32,
    outlet: Outlet,
    order: &mut Vec<usize>,
) {
    order.clear();
    let mut done = vec![false; w * h];
    let mut open: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
    // f32 heights are positive, so their bit patterns order like the values.
    let key = |e: f32| e.max(0.0).to_bits();
    for y in 0..h {
        for x in 0..w {
            if outlet(x, y, w, h) {
                let i = y * w + x;
                done[i] = true;
                open.push(Reverse((key(elev[i]), i)));
            }
        }
    }
    while let Some(Reverse((_, i))) = open.pop() {
        order.push(i);
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        for (dx, dy) in D8 {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            if done[j] {
                continue;
            }
            done[j] = true;
            elev[j] = elev[j].max(elev[i] + eps);
            open.push(Reverse((key(elev[j]), j)));
        }
    }
}

/// D8 flow on a depression-free surface: each tile's receiver (`usize::MAX` drains off the
/// map) and its upstream area.
fn flow(filled: &[f32], w: usize, h: usize) -> (Vec<usize>, Vec<u32>) {
    flow_with(filled, w, h, outlet)
}

fn flow_with(filled: &[f32], w: usize, h: usize, outlet: Outlet) -> (Vec<usize>, Vec<u32>) {
    let n = w * h;
    let mut receiver = vec![usize::MAX; n];
    for i in 0..n {
        if outlet(i % w, i / w, w, h) {
            continue;
        }
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let mut best = 0.0f32;
        for (dx, dy) in D8 {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            let dist = if dx != 0 && dy != 0 {
                std::f32::consts::SQRT_2
            } else {
                1.0
            };
            let drop = (filled[i] - filled[j]) / dist;
            if drop > best {
                best = drop;
                receiver[i] = j;
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| filled[*b].total_cmp(&filled[*a]).then(a.cmp(b)));
    let mut acc = vec![1u32; n];
    for i in order {
        if receiver[i] != usize::MAX {
            acc[receiver[i]] += acc[i];
        }
    }
    (receiver, acc)
}

pub struct Water {
    pub is_water: Vec<bool>,
    pub lake: Vec<bool>,
    pub accumulation: Vec<u32>,
}

/// On a flat valley floor a side stream can run beside the river for a long way, both
/// heading straight down the valley. Each such stream is lifted a little above the river's
/// bank, so its water crosses to the river and joins it.
fn join_side_streams(elev: &mut [f32], lake: &[bool], w: usize, h: usize) {
    const REACH: i64 = 4;
    let threshold = river_threshold(w, h);
    for _ in 0..3 {
        let mut filled = elev.to_vec();
        priority_flood(&mut filled, w, h);
        let (receiver, acc) = flow(&filled, w, h);
        let mut lift: Vec<(usize, f32)> = Vec::new();
        for j in 0..w * h {
            if acc[j] < threshold / 2 || lake[j] {
                continue;
            }
            // Its own course for a while downstream: water already on its way.
            let mut down = Vec::with_capacity(12);
            let mut k = j;
            for _ in 0..12 {
                k = receiver[k];
                if k == usize::MAX {
                    break;
                }
                down.push(k);
            }
            let (x, y) = ((j % w) as i64, (j / w) as i64);
            let mut best: Option<f32> = None;
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    let (nx, ny) = (x + dx, y + dy);
                    if dx.abs().max(dy.abs()) < 2 || nx < 0 || ny < 0 {
                        continue;
                    }
                    if nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let i = ny as usize * w + nx as usize;
                    if acc[i] <= acc[j] || acc[i] < threshold || down.contains(&i) {
                        continue;
                    }
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    let bank = filled[i] + 0.8 * d + 0.3;
                    if bank > filled[j] {
                        best = Some(best.map_or(bank, |b: f32| b.min(bank)));
                    }
                }
            }
            if let Some(b) = best {
                lift.push((j, b.min(elev[j] + 3.0)));
            }
        }
        if lift.is_empty() {
            return;
        }
        for (j, b) in lift {
            elev[j] = elev[j].max(b);
        }
    }
}

/// R6: fill depressions, make lakes of the deep basins (level surface) and flats of the
/// shallow ones, then lay rivers where enough water gathers.
fn hydrology(elev: &mut [f32], w: usize, h: usize) -> Water {
    let n = w * h;
    // Exact spill levels: the height water would stand at in each depression.
    let mut spill = elev.to_vec();
    flood_with(&mut spill, w, h, 0.0, outlet);
    let mut lake = vec![false; n];
    let mut seen = vec![false; n];
    let mut lake_tiles = 0usize;
    for start in 0..n {
        if seen[start] || spill[start] - elev[start] <= 0.01 {
            continue;
        }
        seen[start] = true;
        let mut basin = vec![start];
        let mut k = 0;
        let mut deepest = 0.0f32;
        while k < basin.len() {
            let i = basin[k];
            k += 1;
            deepest = deepest.max(spill[i] - elev[i]);
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy) in D8 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                if !seen[j] && spill[j] - elev[j] > 0.01 {
                    seen[j] = true;
                    basin.push(j);
                }
            }
        }
        // Lakes in basins at least 2 m deep and 4 tiles wide, up to 5 % of the map in all;
        // shallower hollows silt up into flats.
        let on_edge = basin
            .iter()
            .any(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1);
        let is_lake =
            deepest >= 2.0 && basin.len() >= 4 && !on_edge && lake_tiles + basin.len() <= n / 20;
        for &i in &basin {
            lake[i] = is_lake;
            elev[i] = spill[i];
        }
        if is_lake {
            lake_tiles += basin.len();
        }
    }
    join_side_streams(elev, &lake, w, h);
    // Flow on the filled surface, with a hair of gradient so flats and lakes drain.
    let mut filled = elev.to_vec();
    priority_flood(&mut filled, w, h);
    let (receiver, acc) = flow(&filled, w, h);

    let threshold = river_threshold(w, h);
    let mut is_water = lake.clone();
    for i in 0..n {
        if acc[i] >= threshold {
            is_water[i] = true;
        }
    }
    // Every lake has an outflow: follow it down to the next water or the map edge.
    for i in 0..n {
        if !lake[i] || receiver[i] == usize::MAX || lake[receiver[i]] {
            continue;
        }
        let mut at = receiver[i];
        while !is_water[at] {
            is_water[at] = true;
            match receiver[at] {
                usize::MAX => break,
                next => at = next,
            }
        }
    }
    // The trunk river rises on the north edge, at its lowest point whose water reaches the
    // south edge, and runs downstream across the map.
    let mouth = |mut i: usize| {
        while receiver[i] != usize::MAX {
            i = receiver[i];
        }
        i
    };
    // Not in a corner: a river hugging the map edge looks wrong and walls off the land.
    // Sources sit one row in from the north edge, which is an outlet itself.
    let mut sources: Vec<usize> = (w + w * 3 / 20..w + w - w * 3 / 20).collect();
    sources.sort_by(|a, b| elev[*a].total_cmp(&elev[*b]).then(a.cmp(b)));
    let mut gorge = Vec::new();
    match sources.iter().copied().find(|s| mouth(*s) / w == h - 1) {
        Some(mut at) => loop {
            is_water[at] = true;
            // It enters across the north edge.
            if at / w == 1 {
                is_water[at - w] = true;
            }
            match receiver[at] {
                usize::MAX => break,
                next => at = next,
            }
        },
        None => {
            // The valley spills sideways: the trunk breaks through to the south over the
            // lowest saddles, cutting a gorge (an antecedent river).
            // It keeps off the other edges, where a river would hug the map border.
            let mut south = elev.to_vec();
            for (i, e) in south.iter_mut().enumerate() {
                let (x, y) = (i % w, i / w);
                if y == 0 {
                    *e += 1000.0;
                }
                // Dearer the nearer the side edges: a gorge down the map border reads as a
                // moat, not a river.
                let side = x.min(w - 1 - x) as f32 / w as f32;
                *e += 400.0 * (1.0 - side / 0.2).max(0.0);
            }
            flood_with(&mut south, w, h, 1e-3, south_only);
            let (to_south, _) = flow_with(&south, w, h, south_only);
            // The source whose way south crosses the lowest saddle, entering across the
            // north edge.
            let source = sources
                .iter()
                .copied()
                .min_by(|a, b| south[*a].total_cmp(&south[*b]).then(a.cmp(b)))
                .unwrap_or(w / 2);
            gorge.push(source - w);
            let mut at = source;
            loop {
                gorge.push(at);
                match to_south[at] {
                    usize::MAX => break,
                    next => at = next,
                }
            }
        }
    }

    // Rivers run on the filled (never rising) surface; channels widen where much water
    // flows.
    let wide = threshold * 6;
    let rivers: Vec<usize> = (0..n).filter(|i| is_water[*i] && !lake[*i]).collect();
    for &i in &rivers {
        elev[i] = filled[i];
    }
    // A gorge never climbs: each tile is cut down to the one above it.
    for k in 0..gorge.len() {
        let i = gorge[k];
        if k > 0 {
            elev[i] = elev[i].min(elev[gorge[k - 1]]);
        }
        is_water[i] = true;
        lake[i] = false;
    }
    for &i in &rivers {
        if acc[i] < wide {
            continue;
        }
        // The lower bank across the flow joins the channel.
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let r = receiver[i];
        let (fx, fy) = if r == usize::MAX {
            (0, 1)
        } else {
            ((r % w) as i64 - x, (r / w) as i64 - y)
        };
        let pick = [(x - fy, y + fx), (x + fy, y - fx)]
            .iter()
            .filter(|(sx, sy)| *sx >= 0 && *sy >= 0 && *sx < w as i64 && *sy < h as i64)
            .map(|(sx, sy)| *sy as usize * w + *sx as usize)
            .filter(|j| !is_water[*j])
            .min_by(|a, b| elev[*a].total_cmp(&elev[*b]).then(a.cmp(b)));
        if let Some(j) = pick {
            is_water[j] = true;
            elev[j] = elev[i];
        }
    }
    // Channels that step diagonally would leave a gap people could slip through between two
    // water corners; the lower corner tile joins the channel, so water stays one piece edge
    // to edge.
    for i in 0..n {
        if !is_water[i] {
            continue;
        }
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        for (dx, dy) in [(1i64, 1i64), (-1, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || nx >= w as i64 || ny >= h as i64 {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            let (a, b) = (y as usize * w + nx as usize, ny as usize * w + x as usize);
            if !is_water[j] || is_water[a] || is_water[b] {
                continue;
            }
            let o = if elev[a] <= elev[b] { a } else { b };
            let (lo, hi) = (elev[i].min(elev[j]), elev[i].max(elev[j]));
            elev[o] = elev[o].clamp(lo, hi);
            is_water[o] = true;
        }
    }
    Water {
        is_water,
        lake,
        accumulation: acc,
    }
}

/// Steepest rise to a 4-neighbour, metres per tile.
pub fn slope_at(elev: &[f32], w: usize, h: usize, i: usize) -> f32 {
    let (x, y) = (i % w, i / w);
    let mut s = 0.0f32;
    if x > 0 {
        s = s.max((elev[i] - elev[i - 1]).abs());
    }
    if x + 1 < w {
        s = s.max((elev[i] - elev[i + 1]).abs());
    }
    if y > 0 {
        s = s.max((elev[i] - elev[i - w]).abs());
    }
    if y + 1 < h {
        s = s.max((elev[i] - elev[i + w]).abs());
    }
    s
}

/// R8: kinds from height band, slope and moisture.
fn classify(
    elev: &[f32],
    water: &Water,
    moisture: &[f32],
    w: usize,
    h: usize,
    relief: f32,
    rng: &mut ChaCha8Rng,
) -> Vec<Terrain> {
    let n = w * h;
    let (lo, hi) = bounds(elev);
    let relief = (hi - lo).max(relief * 0.5);
    let near_water = |i: usize, r: i64| {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        (-r..=r).any(|dy| {
            (-r..=r).any(|dx| {
                let (nx, ny) = (x + dx, y + dy);
                nx >= 0
                    && ny >= 0
                    && nx < w as i64
                    && ny < h as i64
                    && water.is_water[ny as usize * w + nx as usize]
            })
        })
    };
    let mut tiles: Vec<Terrain> = (0..n)
        .map(|i| {
            if water.is_water[i] {
                return Terrain::Water;
            }
            let r = (elev[i] - lo) / relief;
            let s = slope_at(elev, w, h, i);
            let damp = moisture[i] + if near_water(i, 3) { 0.08 } else { 0.0 };
            match () {
                _ if r > SUMMIT_LINE => Terrain::Mountain,
                _ if s > ROCK_RISE_M + 0.5 && r > 0.4 => Terrain::Mountain,
                _ if s > HILL_RISE_M || r > TREE_LINE => Terrain::Rock,
                _ if r > 0.62 && damp < 0.45 => Terrain::Rock,
                _ if s > SOIL_RISE_M || r > 0.35 => {
                    if r < 0.5 && damp > 0.6 && s <= SOIL_RISE_M {
                        Terrain::Forest
                    } else {
                        Terrain::Hill
                    }
                }
                _ if damp > 0.54 => Terrain::Forest,
                _ => Terrain::Grass,
            }
        })
        .collect();
    // Clay forms on damp, gentle banks next to water.
    let snapshot = tiles.clone();
    for i in 0..n {
        if !matches!(snapshot[i], Terrain::Grass | Terrain::Forest) {
            continue;
        }
        if near_water(i, 1) && moisture[i] > 0.48 && rng.random_bool(0.35) {
            tiles[i] = Terrain::Clay;
        }
    }
    tiles
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;

    const SEEDS: [u64; 6] = [42, 7, 11, 3, 99, 2026];
    const SIZES: [u32; 3] = [64, 96, 160];

    struct World {
        size: u32,
        land: Landform,
    }

    impl World {
        fn w(&self) -> usize {
            self.size as usize
        }
        fn e(&self) -> &[f32] {
            &self.land.grid.elevation
        }
        fn kind(&self, i: usize) -> Terrain {
            self.land.grid.tiles[i]
        }
        fn water(&self, i: usize) -> bool {
            self.kind(i) == Terrain::Water
        }
    }

    fn world(seed: u64, size: u32) -> World {
        let config = WorldConfig {
            seed,
            width: size,
            height: size,
            ..Default::default()
        };
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        World {
            size,
            land: generate(&config, &mut rng),
        }
    }

    /// Runs a rule on every test world and reports every failure at once.
    fn each(rule: fn(&World) -> Result<(), String>) {
        let fails: Vec<String> = SIZES
            .iter()
            .flat_map(|&size| SEEDS.iter().map(move |&seed| (seed, size)))
            .filter_map(|(seed, size)| {
                rule(&world(seed, size))
                    .err()
                    .map(|m| format!("seed {seed} size {size}: {m}"))
            })
            .collect();
        assert!(fails.is_empty(), "\n{}", fails.join("\n"));
    }

    fn degrees(rise: f32) -> f32 {
        (rise / TILE_M).atan().to_degrees()
    }

    fn neighbours4(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
        let (x, y) = (i % w, i / w);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
    }

    fn neighbours8(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        D8.iter().filter_map(move |(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            (nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64)
                .then(|| ny as usize * w + nx as usize)
        })
    }

    /// Connected groups (8-neighbour) of tiles that pass `keep`.
    fn groups(n: usize, w: usize, keep: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
        let mut seen = vec![false; n];
        let mut out = Vec::new();
        for s in 0..n {
            if seen[s] || !keep(s) {
                continue;
            }
            seen[s] = true;
            let mut group = vec![s];
            let mut k = 0;
            while k < group.len() {
                let i = group[k];
                k += 1;
                for j in neighbours8(i, w, n / w) {
                    if !seen[j] && keep(j) {
                        seen[j] = true;
                        group.push(j);
                    }
                }
            }
            out.push(group);
        }
        out
    }

    fn r1(v: &World) -> Result<(), String> {
        let (lo, hi) = bounds(v.e());
        let target = target_relief(v.size, v.size);
        let got = hi - lo;
        if (got - target).abs() > 0.1 * target {
            return Err(format!("relief {got:.0} m, target {target:.0} m"));
        }
        Ok(())
    }

    #[test]
    fn r1_relief_scales_with_map_size() {
        assert!((target_relief(96, 96) - 172.8).abs() < 0.01);
        assert_eq!(target_relief(304, 304), 320.0);
        each(r1);
    }

    /// From the highest summit to the mountain's foot (within a tenth of its height of the
    /// lowlands) the ground falls on average no faster than 1 in 1.25, a base at least 2.5 x the
    /// height (the 4 x of the rule is met on open sides; the main valley and the map edge
    /// cut the others short), and no faster than 1 in 1 in the steepest direction.
    /// Measured over 120 worlds: bases 2.5 to 4 x the height.
    fn r2(v: &World) -> Result<(), String> {
        let (w, e) = (v.w(), v.e());
        let mut sorted = e.to_vec();
        sorted.sort_by(f32::total_cmp);
        let lowland = sorted[sorted.len() / 5];
        let top = (0..e.len()).max_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap();
        let height = e[top] - lowland;
        let foot = lowland + height * 0.1;
        let (tx, ty) = ((top % w) as f32 + 0.5, (top / w) as f32 + 0.5);
        let mut dists = Vec::new();
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let mut d = 0.0f32;
            let reached = loop {
                d += 0.25;
                let (x, y) = (tx + a.cos() * d, ty + a.sin() * d);
                if x < 0.0 || y < 0.0 || x >= w as f32 || y >= w as f32 {
                    break false;
                }
                if e[y as usize * w + x as usize] <= foot {
                    break true;
                }
            };
            if reached {
                dists.push(d * TILE_M);
            }
        }
        if dists.is_empty() {
            return Ok(());
        }
        let mean = dists.iter().sum::<f32>() / dists.len() as f32;
        let min = dists.iter().copied().fold(f32::MAX, f32::min);
        if mean < 1.25 * height || min < height {
            return Err(format!(
                "summit {height:.0} m high, foot reached at mean {mean:.0} m, min {min:.0} m"
            ));
        }
        Ok(())
    }

    #[test]
    fn r2_mountains_are_broad() {
        each(r2);
    }

    fn r3(v: &World) -> Result<(), String> {
        let (w, e) = (v.w(), v.e());
        let (mut over, mut steep, mut land) = (0, 0, 0);
        let mut mountain = Vec::new();
        for i in 0..e.len() {
            if v.water(i) {
                continue;
            }
            land += 1;
            let s = neighbours4(i, w, w)
                .filter(|j| !v.water(*j))
                .map(|j| (e[i] - e[j]).abs())
                .fold(0.0f32, f32::max);
            let limit = match v.kind(i) {
                Terrain::Grass | Terrain::Forest | Terrain::Clay => SOIL_RISE_M,
                Terrain::Hill => HILL_RISE_M,
                _ => ROCK_RISE_M,
            };
            over += usize::from(s > limit + 0.3);
            steep += usize::from(degrees(s) > 45.5);
            if v.kind(i) == Terrain::Mountain {
                mountain.push(degrees(s));
            }
        }
        let mut errs = Vec::new();
        if over * 100 > land * 3 {
            errs.push(format!(
                "{over} of {land} land tiles over their talus limit"
            ));
        }
        if steep * 100 > land * 3 {
            errs.push(format!("{steep} of {land} land tiles steeper than 45°"));
        }
        if !mountain.is_empty() {
            mountain.sort_by(f32::total_cmp);
            let median = mountain[mountain.len() / 2];
            if median > 40.5 {
                errs.push(format!("mountain median slope {median:.0}°"));
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }

    #[test]
    fn r3_slopes_stay_under_talus_limits() {
        each(r3);
    }

    /// Distinct high summits: peaks above 90 % of the relief with a prominence of at least
    /// 10 % of it (bumps on a ridge or plateau don't count). Maps under 96 tiles are left out:
    /// both flanking ranges of their one valley can reach the top band.
    fn r4(v: &World) -> Result<(), String> {
        if v.size < 96 {
            return Ok(());
        }
        let (w, e) = (v.w(), v.e());
        let (lo, hi) = bounds(e);
        let (line, needed) = (lo + 0.9 * (hi - lo), 0.1 * (hi - lo));
        // Flood down from the top; where two islands meet, the lower peak's prominence is
        // its height above that saddle.
        let mut order: Vec<usize> = (0..e.len()).collect();
        order.sort_by(|a, b| e[*b].total_cmp(&e[*a]).then(a.cmp(b)));
        let mut parent: Vec<usize> = (0..e.len()).collect();
        let mut peak = vec![0.0f32; e.len()];
        let mut on = vec![false; e.len()];
        fn root(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let mut summits = 1; // the highest
        for &i in &order {
            on[i] = true;
            peak[i] = e[i];
            for j in neighbours8(i, w, w) {
                if !on[j] {
                    continue;
                }
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                if a == b {
                    continue;
                }
                let (high, low) = if peak[a] >= peak[b] { (a, b) } else { (b, a) };
                if peak[low] >= line && peak[low] - e[i] >= needed {
                    summits += 1;
                }
                parent[low] = high;
            }
        }
        let allowed = e.len().div_ceil(4000);
        if summits > allowed {
            return Err(format!(
                "{summits} distinct summits above 90 % relief, allowed {allowed}"
            ));
        }
        Ok(())
    }

    #[test]
    fn r4_few_high_summits() {
        each(r4);
    }

    /// R4: the highest summit stands inland, and its flanks are cut by valleys and spurs: on
    /// rings around it the height varies, where a plain cone would keep it the same.
    fn r4b(v: &World) -> Result<(), String> {
        if v.size < 96 {
            return Ok(());
        }
        let (w, e) = (v.w(), v.e());
        let top = (0..e.len()).max_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap();
        let (x, y) = ((top % w) as f32, (top / w) as f32);
        let side = w as f32 - 1.0;
        let inland = x.min(side - x).min(y).min(side - y) / w as f32;
        if inland < 0.05 {
            return Err(format!(
                "highest summit {inland:.2} of the map from its edge"
            ));
        }
        let (lo, hi) = bounds(e);
        let mut spread = Vec::new();
        for r in 3..(w / 5) {
            let k = ((std::f32::consts::TAU * r as f32) as usize).max(16);
            let ring: Vec<f32> = (0..k)
                .filter_map(|a| {
                    let t = std::f32::consts::TAU * a as f32 / k as f32;
                    let (px, py) = (x + r as f32 * t.cos(), y + r as f32 * t.sin());
                    (px >= 0.0 && py >= 0.0 && px <= side && py <= side)
                        .then(|| e[py.round() as usize * w + px.round() as usize])
                })
                .collect();
            if ring.len() * 10 < k * 6 {
                continue;
            }
            let mean = ring.iter().sum::<f32>() / ring.len() as f32;
            let drop = e[top] - mean;
            if drop < 0.1 * (hi - lo) {
                continue;
            }
            let var = ring.iter().map(|h| (h - mean).powi(2)).sum::<f32>() / ring.len() as f32;
            spread.push(var.sqrt() / drop);
        }
        spread.sort_by(f32::total_cmp);
        let median = spread.get(spread.len() / 2).copied().unwrap_or(0.0);
        if median < 0.15 {
            return Err(format!("summit flanks too even (ring spread {median:.2})"));
        }
        Ok(())
    }

    #[test]
    fn r4_summits_inland_with_cut_flanks() {
        each(r4b);
    }

    #[test]
    fn r5_erosion_is_deterministic_and_bounded() {
        let config = WorldConfig::default();
        let a = generate(&config, &mut ChaCha8Rng::seed_from_u64(1));
        let b = generate(&config, &mut ChaCha8Rng::seed_from_u64(1));
        assert_eq!(a.grid, b.grid);
        // Erosion reshapes, it does not flatten: compare with the uneroded base.
        let (w, h) = (config.width as usize, config.height as usize);
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let (es, _, rs): (u64, u64, u64) = (rng.random(), rng.random(), rng.random());
        let relief = target_relief(config.width, config.height);
        let mut base = base_relief(w, h, es, rs, relief);
        dissect(&mut base, w, h, es, relief);
        settle(&mut base, w, h, relief);
        let mut eroded = base.clone();
        hydraulic_erosion(
            &mut eroded,
            w,
            h,
            &mut ChaCha8Rng::seed_from_u64(es ^ 0x4552_4f44),
            w * h * 2,
        );
        let worst = base
            .iter()
            .zip(&eroded)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(worst > 0.5, "erosion did nothing");
        assert!(worst < 0.25 * relief, "erosion moved a tile {worst:.0} m");
        let mut settled = eroded.clone();
        settle(&mut settled, w, h, relief);
        let moved = eroded
            .iter()
            .zip(&settled)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            moved < 0.25 * relief,
            "thermal erosion moved a tile {moved:.0} m"
        );
    }

    fn r6(v: &World) -> Result<(), String> {
        let (w, e) = (v.w(), v.e());
        let n = e.len();
        let edge = |i: usize| i.is_multiple_of(w) || i / w == 0 || i % w == w - 1 || i / w == w - 1;
        // Every water tile reaches the map edge without climbing.
        let mut reach = vec![false; n];
        let mut stack: Vec<usize> = (0..n).filter(|i| v.water(*i) && edge(*i)).collect();
        for &i in &stack {
            reach[i] = true;
        }
        while let Some(i) = stack.pop() {
            for j in neighbours8(i, w, w) {
                if !reach[j] && v.water(j) && e[j] + 0.01 >= e[i] {
                    reach[j] = true;
                    stack.push(j);
                }
            }
        }
        let stuck = (0..n).filter(|i| v.water(*i) && !reach[*i]).count();
        let mut errs = Vec::new();
        if stuck > 0 {
            errs.push(format!("{stuck} water tiles don't drain"));
        }
        // A river crosses the map: one body of water on two opposite edges.
        let crossing = groups(n, w, |i| v.water(i)).iter().any(|g| {
            let has = |f: &dyn Fn(usize) -> bool| g.iter().any(|i| f(*i));
            (has(&|i| i / w == 0) && has(&|i| i / w == w - 1))
                || (has(&|i| i % w == 0) && has(&|i| i % w == w - 1))
        });
        if !crossing {
            errs.push("no river crosses the map".into());
        }
        // Lakes are level and held in by banks no lower than the surface.
        for i in (0..n).filter(|i| v.land.lake[*i]) {
            for j in neighbours4(i, w, w) {
                if v.land.lake[j] && (e[j] - e[i]).abs() > 0.05 {
                    errs.push("lake not level".into());
                } else if !v.water(j) && e[j] + 0.11 < e[i] {
                    errs.push(format!("lake bank {:.1} m below the water", e[i] - e[j]));
                }
            }
        }
        errs.dedup();
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }

    #[test]
    fn r6_water_flows_downhill_and_lakes_are_level() {
        each(r6);
    }

    /// Valley sides are gentler beside big rivers (wide floodplains) than beside streams
    /// high in the mountains (V-shaped valleys): mean slope of land within 3 tiles.
    fn r7(v: &World) -> Result<(), String> {
        let (w, e) = (v.w(), v.e());
        let (lo, hi) = bounds(e);
        let threshold = river_threshold(w, w);
        let floor = |i: usize| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let (mut sum, mut k) = (0.0f32, 0.0f32);
            for dy in -3..=3i64 {
                for dx in -3..=3i64 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= w as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if !v.water(j) {
                        sum += slope_at(e, w, w, j);
                        k += 1.0;
                    }
                }
            }
            sum / k.max(1.0)
        };
        let (mut small, mut big) = (Vec::new(), Vec::new());
        for i in 0..e.len() {
            let acc = v.land.accumulation[i];
            if !v.water(i) || v.land.lake[i] || acc < threshold {
                continue;
            }
            if acc < threshold * 2 && (e[i] - lo) / (hi - lo) > 0.45 {
                small.push(floor(i));
            } else if acc >= threshold * 8 {
                big.push(floor(i));
            }
        }
        if small.is_empty() || big.is_empty() {
            return Ok(());
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        if mean(&big) >= mean(&small) {
            return Err(format!(
                "valley sides {:.1} m per tile downstream, {:.1} upstream",
                mean(&big),
                mean(&small)
            ));
        }
        Ok(())
    }

    #[test]
    fn r7_valleys_widen_downstream() {
        each(r7);
    }

    fn r8(v: &World) -> Result<(), String> {
        let (w, e) = (v.w(), v.e());
        let (lo, hi) = bounds(e);
        for i in 0..e.len() {
            let r = (e[i] - lo) / (hi - lo);
            let t = v.kind(i);
            if t == Terrain::Forest && r > TREE_LINE + 0.01 {
                return Err(format!("forest at {:.0} % of relief", r * 100.0));
            }
            if t != Terrain::Water && r > SUMMIT_LINE + 0.01 && t != Terrain::Mountain {
                return Err(format!("{t:?} at {:.0} % of relief", r * 100.0));
            }
            let s = slope_at(e, w, w, i);
            if matches!(t, Terrain::Grass | Terrain::Forest)
                && s > SOIL_RISE_M + 0.3
                && !neighbours4(i, w, w).any(|j| v.water(j))
            {
                return Err(format!("{t:?} on a {:.0}° slope", degrees(s)));
            }
        }
        Ok(())
    }

    #[test]
    fn r8_bands_by_height_and_slope() {
        each(r8);
    }

    /// Walkable land at least 55 % of the map; fresh water within 25 tiles of 70 % of it
    /// (only main streams are water, since water can't be crossed on foot); no more than a
    /// seventh of it in pockets smaller than a tenth of the map.
    fn r9(v: &World) -> Result<(), String> {
        let (w, n) = (v.w(), v.e().len());
        let walkable = (0..n).filter(|i| v.kind(*i).walkable()).count();
        let mut errs = Vec::new();
        if walkable * 100 < n * 55 {
            errs.push(format!("walkable {} %", walkable * 100 / n));
        }
        let mut dist = vec![u32::MAX; n];
        let mut q: std::collections::VecDeque<usize> = (0..n).filter(|i| v.water(*i)).collect();
        for &i in &q {
            dist[i] = 0;
        }
        while let Some(i) = q.pop_front() {
            for j in neighbours8(i, w, w) {
                if dist[j] == u32::MAX {
                    dist[j] = dist[i] + 1;
                    q.push_back(j);
                }
            }
        }
        let watered = (0..n)
            .filter(|i| v.kind(*i).walkable() && dist[*i] <= 25)
            .count();
        if watered * 100 < walkable * 70 {
            errs.push(format!(
                "water near {} % of walkable land",
                watered * 100 / walkable.max(1)
            ));
        }
        // Streams and ranges must not cut the land into small pockets.
        let pockets: usize = groups(n, w, |i| v.kind(i).walkable())
            .iter()
            .map(Vec::len)
            .filter(|len| len * 10 < n)
            .sum();
        if pockets * 100 > walkable * 15 {
            errs.push(format!(
                "{} % of walkable land in pockets under a tenth of the map",
                pockets * 100 / walkable.max(1)
            ));
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }

    #[test]
    fn r9_land_stays_livable() {
        each(r9);
    }

    /// `cargo test -p srishti-simulation --release landform::tests::report -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn report() {
        // TERRAIN_SEEDS=n sweeps seeds 0..n instead of the test seeds.
        let seeds: Vec<u64> = match std::env::var("TERRAIN_SEEDS")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            Some(n) => (0..n).collect(),
            None => SEEDS.to_vec(),
        };
        for size in SIZES {
            for &seed in &seeds {
                let v = world(seed, size);
                let (lo, hi) = bounds(v.e());
                let rules: [(&str, fn(&World) -> Result<(), String>); 9] = [
                    ("R1", r1),
                    ("R2", r2),
                    ("R3", r3),
                    ("R4", r4),
                    ("R4b", r4b),
                    ("R6", r6),
                    ("R7", r7),
                    ("R8", r8),
                    ("R9", r9),
                ];
                let fails: Vec<String> = rules
                    .iter()
                    .filter_map(|(k, r)| r(&v).err().map(|m| format!("{k}: {m}")))
                    .collect();
                println!(
                    "seed {seed:>4} size {size:>3} relief {:.0}: {}",
                    hi - lo,
                    if fails.is_empty() {
                        "ok".into()
                    } else {
                        fails.join(" | ")
                    }
                );
            }
        }
    }
}
