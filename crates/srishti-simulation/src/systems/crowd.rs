//! Soft separation (M4): people and animals do not stand on one another. Each tick, movers
//! closer than their personal space are nudged apart, and anyone loitering in a building's
//! doorway steps aside. Bounded pushes, never into water; no physics engine.

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use srishti_domain::{ActivityKind as K, EntityId, Position};

use crate::components::*;

/// Personal space radius, in tiles. Two movers keep about twice this apart.
pub const PERSONAL_SPACE: f32 = 0.3;
/// People not using a building keep this far from its centre.
pub const DOORWAY: f32 = 0.8;
/// Largest nudge in one tick, in tiles.
pub const MAX_PUSH: f32 = 0.25;

fn spread_angle(a: EntityId, b: EntityId) -> f32 {
    // Deterministic direction for two movers on exactly the same spot.
    let (lo, hi) = if a < b { (a.0, b.0) } else { (b.0, a.0) };
    let h = lo.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ hi.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    (h % 6283) as f32 / 1000.0
}

pub fn separate(
    terrain: Res<Terrain>,
    buildings: Query<(&Id, &Pos), With<Structure>>,
    mut movers: Query<
        (Entity, &Id, &mut Pos, &Activity),
        (
            Without<Dead>,
            Without<Structure>,
            Or<(With<Human>, With<Animal>)>,
        ),
    >,
) {
    let mut all: Vec<(EntityId, Entity, Position, K, Option<EntityId>)> = movers
        .iter()
        .map(|(e, id, p, a)| (id.0, e, p.0, a.0.kind, a.0.target))
        .collect();
    if all.len() < 2 && buildings.is_empty() {
        return;
    }
    all.sort_unstable_by_key(|m| m.0);
    let cell = |p: Position| ((p.x / 1.0).floor() as i32, (p.y / 1.0).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, m) in all.iter().enumerate() {
        grid.entry(cell(m.2)).or_default().push(i);
    }
    let mut doors: HashMap<(i32, i32), Vec<(EntityId, Position)>> = HashMap::new();
    for (id, p) in &buildings {
        doors.entry(cell(p.0)).or_default().push((id.0, p.0));
    }
    let min_gap = 2.0 * PERSONAL_SPACE;
    let mut pushes = Vec::new();
    for (i, &(id, entity, p, kind, target)) in all.iter().enumerate() {
        let (cx, cy) = cell(p);
        let (mut px, mut py) = (0.0f32, 0.0f32);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &j in grid.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                    if j == i {
                        continue;
                    }
                    let (oid, _, q, ..) = all[j];
                    let (vx, vy) = (p.x - q.x, p.y - q.y);
                    let d = (vx * vx + vy * vy).sqrt();
                    if d >= min_gap {
                        continue;
                    }
                    let (ux, uy) = if d > 1e-4 {
                        (vx / d, vy / d)
                    } else {
                        let a = spread_angle(id, oid);
                        let s = if id < oid { 1.0 } else { -1.0 };
                        (a.cos() * s, a.sin() * s)
                    };
                    let overlap = (min_gap - d) * 0.5;
                    px += ux * overlap;
                    py += uy * overlap;
                }
                // Step out of a doorway unless sleeping there or working on that building.
                for &(bid, b) in doors.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                    let using = kind == K::Sleep
                        || (matches!(kind, K::Build | K::Store | K::Fetch | K::Tend | K::Harvest)
                            && target == Some(bid));
                    if using {
                        continue;
                    }
                    let (vx, vy) = (p.x - b.x, p.y - b.y);
                    let d = (vx * vx + vy * vy).sqrt();
                    if d >= DOORWAY {
                        continue;
                    }
                    let (ux, uy) = if d > 1e-4 {
                        (vx / d, vy / d)
                    } else {
                        let a = spread_angle(id, bid);
                        (a.cos(), a.sin())
                    };
                    px += ux * (DOORWAY - d);
                    py += uy * (DOORWAY - d);
                }
            }
        }
        let len = (px * px + py * py).sqrt();
        if len < 1e-4 {
            continue;
        }
        let k = (len.min(MAX_PUSH)) / len;
        pushes.push((entity, p, px * k, py * k));
    }
    for (entity, p, dx, dy) in pushes {
        let Ok((_, _, mut pos, _)) = movers.get_mut(entity) else {
            continue;
        };
        // Pushed against water (a crowd at the shore), slide along it instead.
        let to = [
            Position::new(p.x + dx, p.y + dy),
            Position::new(p.x + dx, p.y),
            Position::new(p.x, p.y + dy),
            Position::new(p.x - dy, p.y + dx),
            Position::new(p.x + dy, p.y - dx),
        ]
        .into_iter()
        .find(|c| terrain.0.walkable(c.x, c.y));
        if let Some(c) = to {
            pos.0 = c;
        }
    }
}
