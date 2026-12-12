use bevy_ecs::prelude::*;
use srishti_domain::{ActivityKind as K, Position};

use super::{chases, finish};
use crate::components::*;
use crate::nav::{CLIMB_TILES_PER_M, find_path, walkable_line};
use crate::rules::REACH;

/// Search limit for one A* query, in expanded tiles.
const PATH_BUDGET: usize = 6000;
/// A second, larger search for a goal known to be reachable: long or winding routes (to
/// water across a large map, say) outgrow the first (M6a).
const LONG_PATH_BUDGET: usize = 120_000;

/// Phase 7: chase moving targets, then step towards the destination. Climbing slows walkers
/// (see [`CLIMB_TILES_PER_M`]). Movement never enters water or mountains; a blocked step slides along one axis, and a blocked agent next to its target
/// (such as water at the shore) counts as arrived.
pub fn move_entities(
    clock: Res<Clock>,
    terrain: Res<Terrain>,
    nav: Res<Nav>,
    index: Res<Index>,
    mut q: Query<(&mut Pos, &mut Loco, &mut Activity), Without<Dead>>,
) {
    for (mut pos, mut loco, mut act) in &mut q {
        if act.0.kind == K::Sleep && loco.0.target.is_none() {
            continue;
        }
        if chases(act.0.kind)
            && let Some(t) = act.0.target
        {
            match index.mobile_pos(t) {
                Some(tp) => {
                    let keep = if act.0.kind == K::Follow {
                        2.5
                    } else {
                        REACH * 0.8
                    };
                    loco.0.target = (tp.distance(pos.0) > keep).then_some(tp);
                }
                None => {
                    loco.0.target = None;
                    finish(&mut act);
                    continue;
                }
            }
        }
        let Some(target) = loco.0.target else {
            continue;
        };
        // Plan a route when the straight line is blocked. Chased targets move, so they are
        // followed directly and re-planned only when blocked.
        if loco.0.path.is_empty() && !walkable_line(&terrain.0, pos.0, target) {
            let path = find_path(&terrain.0, &nav.0, pos.0, target, PATH_BUDGET).or_else(|| {
                nav.0
                    .reachable(pos.0, target)
                    .then(|| find_path(&terrain.0, &nav.0, pos.0, target, LONG_PATH_BUDGET))?
            });
            match path {
                Some(p) => loco.0.path = p,
                None => {
                    loco.0.target = None;
                    // Prey out of reach is given up; people may yet come closer.
                    if !chases(act.0.kind) || matches!(act.0.kind, K::Hunt | K::Tame) {
                        finish(&mut act);
                    }
                    continue;
                }
            }
        }
        // Speed is in tiles per simulated minute, so behaviour does not depend on tick length.
        let mut budget = loco.0.speed * clock.minutes_per_tick();
        while budget > 0.0 {
            let stride = budget.min(0.5);
            budget -= stride;
            let waypoint = loco.0.path.first().copied();
            let target = waypoint.unwrap_or(target);
            let d = pos.0.distance(target);
            if d <= stride && terrain.0.walkable(target.x, target.y) {
                pos.0 = target;
                if waypoint.is_some() {
                    loco.0.path.remove(0);
                    if !loco.0.path.is_empty() || loco.0.target != Some(target) {
                        continue;
                    }
                }
                loco.0.target = None;
                break;
            }
            let step = stride.min(d) / d.max(f32::EPSILON);
            let (dx, dy) = ((target.x - pos.0.x) * step, (target.y - pos.0.y) * step);
            let candidates = [
                Position::new(pos.0.x + dx, pos.0.y + dy),
                Position::new(pos.0.x + dx.signum() * stride, pos.0.y),
                Position::new(pos.0.x, pos.0.y + dy.signum() * stride),
            ];
            match candidates
                .into_iter()
                .find(|c| terrain.0.walkable(c.x, c.y) && c.distance(target) < d)
            {
                Some(next) => {
                    // Climbing eats into this tick's walking; a step it cannot afford is
                    // taken in part.
                    let rise = terrain.0.elevation_at(next.x, next.y)
                        - terrain.0.elevation_at(pos.0.x, pos.0.y);
                    let extra = rise.max(0.0) * CLIMB_TILES_PER_M;
                    let cost = stride + extra;
                    let left = budget + stride;
                    if cost <= left {
                        budget = left - cost;
                        pos.0 = next;
                    } else {
                        let f = left / cost;
                        let part = Position::new(
                            pos.0.x + (next.x - pos.0.x) * f,
                            pos.0.y + (next.y - pos.0.y) * f,
                        );
                        if terrain.0.walkable(part.x, part.y) {
                            pos.0 = part;
                        }
                        break;
                    }
                }
                None => {
                    loco.0.target = None;
                    loco.0.path.clear();
                    if d > REACH + 0.5 {
                        finish(&mut act);
                    }
                    break;
                }
            }
        }
    }
}
