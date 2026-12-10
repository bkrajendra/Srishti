use bevy_ecs::prelude::*;
use srishti_domain::EventKind;

use crate::components::*;

/// Phase 1: advance the logical world clock.
pub fn advance_clock(mut clock: ResMut<Clock>) {
    clock.tick += 1;
}

/// Phase 2: renewable resources regenerate towards capacity, modified by weather.
pub fn regenerate_resources(
    clock: Res<Clock>,
    weather: Res<Weather>,
    mut log: ResMut<EventLog>,
    mut q: Query<(&Id, &mut ResourceNode)>,
) {
    let factor = if clock.tick < weather.0.drought_until_tick {
        0.2
    } else if clock.tick < weather.0.bounty_until_tick {
        3.0
    } else {
        1.0
    };
    let per_tick = clock.per_tick(factor);
    let season = crate::rules::plant_growth(clock.season());
    for (id, mut r) in &mut q {
        if r.regen_per_day <= 0.0 || r.quantity >= r.capacity {
            continue;
        }
        // Plants follow the seasons; springs and streams do not.
        let s = if r.kind == srishti_domain::ResourceKind::Water {
            1.0
        } else {
            season
        };
        r.quantity = (r.quantity + r.regen_per_day * per_tick * s).min(r.capacity);
        if r.depleted && r.quantity >= r.capacity * 0.25 {
            r.depleted = false;
            log.record(
                clock.tick,
                EventKind::ResourceReplenished {
                    entity: id.0,
                    resource: r.kind,
                },
            );
        }
    }
}

/// Take `amount` from a resource node, recording depletion. Returns the amount taken.
pub fn harvest(r: &mut ResourceNode, id: Id, amount: f32, tick: u64, log: &mut EventLog) -> f32 {
    let taken = amount.min(r.quantity.floor()).max(0.0);
    r.quantity -= taken;
    if r.quantity < 1.0 && !r.depleted {
        r.depleted = true;
        log.record(
            tick,
            EventKind::ResourceDepleted {
                entity: id.0,
                resource: r.kind,
            },
        );
    }
    taken
}
