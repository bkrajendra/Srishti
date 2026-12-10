//! Fixed-step systems. Order is defined in [`crate::build_schedule`] and documented in
//! `docs/simulation-model.md`. Any system that consumes randomness iterates entities in
//! ascending [`Id`] order so results do not depend on ECS storage layout.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{EventKind, Position};

use crate::components::*;
use crate::worldgen::random_walkable_near;

/// Distance in tiles at which an entity counts as next to a resource.
const REACH: f32 = 1.5;
/// Ticks between bites for a grazing herbivore.
const GRAZE_INTERVAL: u64 = 30;

/// Phase 1: advance the logical world clock.
pub fn advance_clock(mut clock: ResMut<Clock>) {
    clock.tick += 1;
}

/// Phase 2: renewable resources regenerate towards capacity.
pub fn regenerate_resources(
    clock: Res<Clock>,
    mut log: ResMut<EventLog>,
    mut q: Query<(&Id, &mut ResourceNode)>,
) {
    let per_tick = 1.0 / clock.ticks_per_day as f32;
    for (id, mut r) in &mut q {
        if r.regen_per_day <= 0.0 || r.quantity >= r.capacity {
            continue;
        }
        r.quantity = (r.quantity + r.regen_per_day * per_tick).min(r.capacity);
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

type MoverRow = (
    Entity,
    &'static Id,
    &'static Pos,
    &'static mut Loco,
    Option<&'static Animal>,
    Option<&'static Human>,
);

/// Phase 5 (routine behaviour, placeholder for Phase 1 utility AI): idle entities pick a destination.
/// Herbivores prefer nearby forage; others wander.
pub fn choose_destinations(
    clock: Res<Clock>,
    terrain: Res<Terrain>,
    mut rng: ResMut<SimRng>,
    mut movers: Query<MoverRow>,
    resources: Query<(&Pos, &ResourceNode)>,
) {
    let night = !srishti_domain::WorldTime::from_tick(clock.tick, clock.ticks_per_day).is_daylight;
    let mut order: Vec<(Id, Entity)> = movers.iter().map(|(e, id, ..)| (*id, e)).collect();
    order.sort_unstable();
    for (_, entity) in order {
        let Ok((_, _, pos, mut loco, animal, human)) = movers.get_mut(entity) else {
            continue;
        };
        if loco.0.target.is_some() {
            continue;
        }
        if loco.0.idle_ticks > 0 {
            loco.0.idle_ticks -= 1;
            continue;
        }
        // Humans mostly stay put at night (sleep is modelled properly in Phase 1).
        if human.is_some() && night && rng.0.random_bool(0.9) {
            loco.0.idle_ticks = rng.0.random_range(20..60);
            continue;
        }
        let herbivore = animal.is_some_and(|a| a.species.is_herbivore());
        let target = if herbivore && rng.0.random_bool(0.5) {
            nearest_forage(pos.0, &resources, 12.0)
                .or_else(|| random_walkable_near(&terrain.0, &mut rng.0, pos.0, 8.0))
        } else {
            random_walkable_near(
                &terrain.0,
                &mut rng.0,
                pos.0,
                if human.is_some() { 6.0 } else { 8.0 },
            )
        };
        match target {
            Some(t) => loco.0.target = Some(t),
            None => loco.0.idle_ticks = 10,
        }
    }
}

fn nearest_forage(
    from: Position,
    resources: &Query<(&Pos, &ResourceNode)>,
    max: f32,
) -> Option<Position> {
    resources
        .iter()
        .filter(|(_, r)| r.kind.is_forage() && r.quantity >= 1.0)
        .map(|(p, _)| (p.0.distance(from), p.0))
        .filter(|(d, _)| *d <= max)
        // Ties broken by coordinates so the choice is independent of iteration order.
        .min_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.x.total_cmp(&b.1.x))
                .then(a.1.y.total_cmp(&b.1.y))
        })
        .map(|(_, p)| p)
}

/// Phase 7: move towards destinations. Movement into non-walkable tiles is rejected.
pub fn move_entities(
    terrain: Res<Terrain>,
    mut rng: ResMut<SimRng>,
    mut q: Query<(Entity, &Id, &mut Pos, &mut Loco)>,
) {
    let mut order: Vec<(Id, Entity)> = q.iter().map(|(e, id, ..)| (*id, e)).collect();
    order.sort_unstable();
    for (_, entity) in order {
        let Ok((_, _, mut pos, mut loco)) = q.get_mut(entity) else {
            continue;
        };
        let Some(target) = loco.0.target else {
            continue;
        };
        let d = pos.0.distance(target);
        if d <= loco.0.speed {
            pos.0 = target;
            loco.0.target = None;
            loco.0.idle_ticks = rng.0.random_range(5..60);
            continue;
        }
        let step = loco.0.speed / d;
        let next = Position::new(
            pos.0.x + (target.x - pos.0.x) * step,
            pos.0.y + (target.y - pos.0.y) * step,
        );
        if terrain.0.walkable(next.x, next.y) {
            pos.0 = next;
        } else {
            loco.0.target = None;
            loco.0.idle_ticks = 5;
        }
    }
}

/// Phase 7: herbivores standing next to forage eat from it, depleting the resource.
pub fn graze(
    clock: Res<Clock>,
    mut log: ResMut<EventLog>,
    animals: Query<(&Id, &Pos, &Loco, &Animal)>,
    mut resources: Query<(&Id, &Pos, &mut ResourceNode)>,
) {
    let mut grazers: Vec<(Id, Position)> = animals
        .iter()
        .filter(|(id, _, loco, a)| {
            a.species.is_herbivore()
                && loco.0.target.is_none()
                && (clock.tick + id.0.0).is_multiple_of(GRAZE_INTERVAL)
        })
        .map(|(id, p, ..)| (*id, p.0))
        .collect();
    if grazers.is_empty() {
        return;
    }
    grazers.sort_unstable_by_key(|g| g.0);
    let mut forage: Vec<(Id, Position)> = resources
        .iter()
        .filter(|(_, _, r)| r.kind.is_forage())
        .map(|(id, p, _)| (*id, p.0))
        .collect();
    forage.sort_unstable_by_key(|f| f.0);
    for (_, at) in grazers {
        let Some((rid, _)) = forage.iter().find(|(_, p)| p.distance(at) <= REACH) else {
            continue;
        };
        let Some((id, _, mut r)) = resources.iter_mut().find(|(id, ..)| **id == *rid) else {
            continue;
        };
        if r.quantity < 1.0 {
            continue;
        }
        r.quantity -= 1.0;
        if r.quantity < 1.0 && !r.depleted {
            r.depleted = true;
            log.record(
                clock.tick,
                EventKind::ResourceDepleted {
                    entity: id.0,
                    resource: r.kind,
                },
            );
        }
    }
}
