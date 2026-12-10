//! Planted fields (M5a). Once a day a finished field grows by season, faster with water
//! nearby and much slower when nobody tends it. A ripe field waits to be picked. A field left
//! alone for too long goes back to wild bushes. Planting itself is a building recipe
//! (`field`), so the idea, teaching and loss work like any other know-how.

use bevy_ecs::prelude::*;
use srishti_domain::{EventKind, Position, ResourceKind};

use crate::components::*;
use crate::rules::*;

pub fn grow_fields(
    clock: Res<Clock>,
    index: Res<Index>,
    mut ids: ResMut<IdAllocator>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    mut fields: Query<(Entity, &Id, &Pos, &mut Structure)>,
) {
    if !super::settlement::is_stocktake(&clock) {
        return;
    }
    let tick = clock.tick;
    let day = u64::from(clock.ticks_per_day);
    let season = clock.season();
    let mut rows: Vec<_> = fields
        .iter_mut()
        .filter(|(.., s)| s.0.crop.is_some())
        .collect();
    rows.sort_unstable_by_key(|(_, id, ..)| id.0);
    for (entity, id, pos, mut st) in rows {
        let Some(crop) = st.0.crop.as_mut() else {
            continue;
        };
        let idle_days = tick.saturating_sub(crop.tended_tick) / day;
        if idle_days >= FIELD_WILD_DAYS {
            commands.entity(entity).despawn();
            let (capacity, regen) = crate::worldgen::resource_params(ResourceKind::Berries);
            commands.spawn((
                Id(ids.alloc()),
                Pos(pos.0),
                ResourceNode {
                    kind: ResourceKind::Berries,
                    quantity: capacity * 0.5,
                    capacity,
                    regen_per_day: regen,
                    depleted: false,
                },
            ));
            log.record(
                tick,
                EventKind::FieldWentWild {
                    field: id.0,
                    x: pos.0.x,
                    y: pos.0.y,
                },
            );
            continue;
        }
        if crop.ripe > 0 {
            continue;
        }
        let watered = index
            .resources
            .iter()
            .any(|r| r.kind == ResourceKind::Water && r.pos.distance(pos.0) <= FIELD_WATER_RANGE);
        let rate = crop_growth(season)
            * if watered { 1.0 } else { FIELD_DRY_FACTOR }
            * if idle_days < FIELD_TENDED_DAYS {
                1.0
            } else {
                FIELD_WEEDY_FACTOR
            };
        crop.growth += rate / FIELD_GROW_DAYS;
        if crop.growth >= 1.0 {
            crop.growth = 1.0;
            crop.ripe = FIELD_YIELD;
        }
    }
}

/// Once a day, a fully tame animal near a pen with room is kept in it, and an animal whose pen
/// is gone goes free (still used to people).
pub fn keep_animals(
    clock: Res<Clock>,
    index: Res<Index>,
    mut animals: Query<(&Id, &Pos, &mut Tame), Without<Dead>>,
) {
    if !super::settlement::is_stocktake(&clock) {
        return;
    }
    let mut room: std::collections::BTreeMap<srishti_domain::EntityId, (Position, u32)> = index
        .structures
        .iter()
        .filter(|s| s.complete && s.pen_capacity > 0)
        .map(|s| (s.id, (s.pos, s.pen_capacity.saturating_sub(s.penned))))
        .collect();
    let mut rows: Vec<_> = animals.iter_mut().collect();
    rows.sort_unstable_by_key(|(id, ..)| id.0);
    for (_, pos, mut tame) in rows {
        match tame.0.pen {
            Some(p) if !room.contains_key(&p) => tame.0.pen = None,
            Some(_) => {}
            None if tame.0.level >= 1.0 => {
                let best = room
                    .iter()
                    .filter(|(_, (pp, free))| *free > 0 && pp.distance(pos.0) <= 30.0)
                    .min_by(|a, b| {
                        a.1.0
                            .distance(pos.0)
                            .total_cmp(&b.1.0.distance(pos.0))
                            .then(a.0.cmp(b.0))
                    })
                    .map(|(id, _)| *id);
                if let Some(p) = best {
                    tame.0.pen = Some(p);
                    if let Some(r) = room.get_mut(&p) {
                        r.1 -= 1;
                    }
                }
            }
            None => {}
        }
    }
}
