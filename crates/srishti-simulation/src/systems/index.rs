use bevy_ecs::prelude::*;

use crate::components::*;

/// Phase 4 (perception): rebuild the spatial index of living entities.
pub fn build_index(
    mut index: ResMut<Index>,
    humans: Query<(Entity, &Id, &Pos, &Human), Without<Dead>>,
    animals: Query<(Entity, &Id, &Pos, &Animal, Option<&Tame>), Without<Dead>>,
    resources: Query<(Entity, &Id, &Pos, &ResourceNode)>,
    structures: Query<(Entity, &Id, &Pos, &Structure)>,
) {
    let idx = &mut *index;
    idx.by_id.clear();
    idx.humans.clear();
    idx.animals.clear();
    idx.resources.clear();
    idx.structures.clear();
    for (e, id, p, st) in &structures {
        idx.by_id.insert(id.0, e);
        idx.structures.push(SeenStructure {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: st.0.kind.clone(),
            complete: st.0.complete,
            condition: st.0.condition,
            capacity: st.0.capacity,
            store_capacity: st.0.store_capacity,
            stored: st.0.stored_food(),
            missing: if st.0.complete {
                if st.0.condition < crate::rules::REPAIR_BELOW {
                    vec![(srishti_domain::ResourceKind::Wood, 1)]
                } else {
                    Vec::new()
                }
            } else {
                st.0.needed
                    .keys()
                    .map(|k| (*k, st.0.missing(*k)))
                    .filter(|(_, n)| *n > 0)
                    .collect()
            },
            crop: st.0.crop,
            pen_capacity: st.0.pen_capacity,
            penned: 0,
        });
    }
    idx.structures.sort_unstable_by_key(|s| s.id);
    for (e, id, p, h) in &humans {
        idx.by_id.insert(id.0, e);
        idx.humans.push(Seen {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: h.sex,
        });
    }
    idx.animal_info.clear();
    for (e, id, p, a, tame) in &animals {
        idx.by_id.insert(id.0, e);
        let tame = tame.map(|t| t.0);
        idx.animal_info.insert(
            id.0,
            SeenAnimal {
                birth_tick: a.birth_tick,
                sex: a.sex,
                tame,
            },
        );
        if let Some(pen) = tame.and_then(|t| t.pen)
            && let Ok(i) = idx.structures.binary_search_by_key(&pen, |s| s.id)
        {
            idx.structures[i].penned += 1;
        }
        idx.animals.push(Seen {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: a.species,
        });
    }
    for (e, id, p, r) in &resources {
        idx.by_id.insert(id.0, e);
        idx.resources.push(SeenResource {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: r.kind,
            quantity: r.quantity,
        });
    }
    idx.humans.sort_unstable_by_key(|s| s.id);
    idx.animals.sort_unstable_by_key(|s| s.id);
    idx.resources.sort_unstable_by_key(|s| s.id);
}
