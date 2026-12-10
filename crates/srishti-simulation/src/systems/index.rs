use bevy_ecs::prelude::*;

use crate::components::*;

/// Phase 4 (perception): rebuild the spatial index of living entities.
pub fn build_index(
    mut index: ResMut<Index>,
    humans: Query<(Entity, &Id, &Pos, &Human), Without<Dead>>,
    animals: Query<(Entity, &Id, &Pos, &Animal), Without<Dead>>,
    resources: Query<(Entity, &Id, &Pos, &ResourceNode)>,
) {
    let idx = &mut *index;
    idx.by_id.clear();
    idx.humans.clear();
    idx.animals.clear();
    idx.resources.clear();
    for (e, id, p, h) in &humans {
        idx.by_id.insert(id.0, e);
        idx.humans.push(Seen {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: h.sex,
        });
    }
    for (e, id, p, a) in &animals {
        idx.by_id.insert(id.0, e);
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
