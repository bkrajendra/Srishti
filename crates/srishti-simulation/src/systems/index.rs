use bevy_ecs::prelude::*;

use crate::components::*;

/// Phase 4 (perception): rebuild the spatial index of living entities.
pub fn build_index(
    mut index: ResMut<Index>,
    recipes: Res<Recipes>,
    terrain: Res<Terrain>,
    humans: Query<(Entity, &Id, &Pos, &Human, Option<&Social>), Without<Dead>>,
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
                // A building in need of repair wants one unit of its main material; a ruin
                // is past repair.
                let material = recipes
                    .0
                    .get(&st.0.kind)
                    .and_then(|r| r.structure.as_ref())
                    .filter(|x| !x.field)
                    .and_then(|x| x.repair_material());
                match material {
                    Some(m)
                        if st.0.condition > 0.0 && st.0.condition < crate::rules::REPAIR_BELOW =>
                    {
                        vec![(m, 1)]
                    }
                    _ => Vec::new(),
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
            salvage: if st.0.complete && st.0.condition <= 0.0 && st.0.crop.is_none() {
                st.0.delivered.iter().map(|(k, n)| (*k, *n)).collect()
            } else {
                Vec::new()
            },
            household: Vec::new(),
            records: st.0.records.iter().cloned().collect(),
            pots: st
                .0
                .stock
                .get(&srishti_domain::ResourceKind::Pot)
                .copied()
                .unwrap_or(0),
        });
    }
    idx.structures.sort_unstable_by_key(|s| s.id);
    for (e, id, p, h, social) in &humans {
        idx.by_id.insert(id.0, e);
        idx.humans.push(Seen {
            id: id.0,
            entity: e,
            pos: p.0,
            kind: h.sex,
        });
        if let Some(home) = social.and_then(|s| s.0.home)
            && let Ok(i) = idx.structures.binary_search_by_key(&home, |s| s.id)
        {
            idx.structures[i].household.push(id.0);
        }
    }
    for s in &mut idx.structures {
        s.household.sort_unstable();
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
    let (w, h) = (terrain.0.width, terrain.0.height);
    let g = &mut idx.grid;
    g.humans.rebuild(w, h, idx.humans.iter().map(|x| x.pos));
    g.animals.rebuild(w, h, idx.animals.iter().map(|x| x.pos));
    g.resources
        .rebuild(w, h, idx.resources.iter().map(|x| x.pos));
    g.structures
        .rebuild(w, h, idx.structures.iter().map(|x| x.pos));
}
