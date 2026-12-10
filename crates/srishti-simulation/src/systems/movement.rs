use bevy_ecs::prelude::*;
use srishti_domain::{ActivityKind as K, Position};

use super::{chases, finish};
use crate::components::*;
use crate::rules::REACH;

/// Phase 7: chase moving targets, then step towards the destination. Movement never enters
/// water; a blocked step slides along one axis, and a blocked agent next to its target
/// (such as water at the shore) counts as arrived.
pub fn move_entities(
    clock: Res<Clock>,
    terrain: Res<Terrain>,
    index: Res<Index>,
    mut q: Query<(&mut Pos, &mut Loco, &mut Activity), Without<Dead>>,
) {
    for (mut pos, mut loco, mut act) in &mut q {
        if act.0.kind == K::Sleep {
            loco.0.target = None;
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
        // Speed is in tiles per simulated minute, so behaviour does not depend on tick length.
        let mut budget = loco.0.speed * clock.minutes_per_tick();
        while budget > 0.0 {
            let stride = budget.min(0.5);
            budget -= stride;
            let d = pos.0.distance(target);
            if d <= stride && terrain.0.walkable(target.x, target.y) {
                pos.0 = target;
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
                Some(next) => pos.0 = next,
                None => {
                    loco.0.target = None;
                    if d > REACH + 0.5 {
                        finish(&mut act);
                    }
                    break;
                }
            }
        }
    }
}
