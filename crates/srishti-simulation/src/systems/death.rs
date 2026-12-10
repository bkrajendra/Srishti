//! Phase 10: resolve deaths. Every life leaves a legacy record in history; the living grieve
//! for those they were close to; the body is removed from the world.

use bevy_ecs::prelude::*;
use srishti_domain::{EntityId, EventKind};

use crate::components::*;

#[allow(clippy::type_complexity)]
pub fn resolve(
    clock: Res<Clock>,
    mut stats: ResMut<Stats>,
    mut log: ResMut<EventLog>,
    mut commands: Commands,
    dead: Query<(
        Entity,
        &Id,
        &Dead,
        Option<&Human>,
        Option<&Animal>,
        Option<&Relations>,
        Option<&Life>,
    )>,
    mut living: Query<(&mut Relations, &mut Emotions), (With<Human>, Without<Dead>)>,
    minds: Query<(Option<&Dead>, &Mind)>,
    mut discoveries: ResMut<Discoveries>,
) {
    let mut rows: Vec<_> = dead.iter().collect();
    if rows.is_empty() {
        return;
    }
    rows.sort_unstable_by_key(|r| *r.1);
    let mut gone: Vec<EntityId> = Vec::new();
    for (entity, id, cause, human, animal, rel, life) in rows {
        let birth = human
            .map(|h| h.birth_tick)
            .or(animal.map(|a| a.birth_tick))
            .unwrap_or(0);
        let stats_of = life.map(|l| l.0.stats).unwrap_or_default();
        let rel = rel.map(|r| r.0.clone()).unwrap_or_default();
        log.record(
            clock.tick,
            EventKind::Died {
                entity: id.0,
                name: human.map(|h| h.name.clone()),
                species: animal.map(|a| a.species),
                age_days: clock.age_days(birth),
                cause: cause.0,
                mother: rel.mother,
                father: rel.father,
                partner: rel.partner,
                children: rel.children,
                meals: stats_of.meals,
                hunts: stats_of.hunts,
                kills: stats_of.kills,
            },
        );
        if human.is_some() {
            stats.0.human_deaths += 1;
            gone.push(id.0);
        } else {
            stats.0.animal_deaths += 1;
        }
        *stats.0.deaths_by_cause.entry(cause.0).or_default() += 1;
        commands.entity(entity).despawn();
    }
    // A craft dies with the last person who could do it.
    if !gone.is_empty() {
        let lost: Vec<String> = discoveries
            .0
            .iter()
            .filter(|r| {
                !minds
                    .iter()
                    .any(|(dead, m)| dead.is_none() && m.0.get(*r).is_some_and(|k| k.proven()))
            })
            .cloned()
            .collect();
        for recipe in lost {
            discoveries.0.remove(&recipe);
            log.record(clock.tick, EventKind::KnowledgeLost { recipe });
        }
    }
    for (mut rel, mut emo) in &mut living {
        for g in &gone {
            let close = rel.0.mother == Some(*g)
                || rel.0.father == Some(*g)
                || rel.0.partner == Some(*g)
                || rel.0.children.contains(g);
            let affinity = rel.0.ties.remove(g).map_or(0.0, |t| t.affinity.max(0.0));
            let grief = affinity * 0.4 + if close { 0.5 } else { 0.0 };
            if grief > 0.0 {
                emo.0.sadness = (emo.0.sadness + grief).min(1.0);
                emo.0.joy = (emo.0.joy - grief * 0.5).max(0.0);
            }
            if rel.0.partner == Some(*g) {
                rel.0.partner = None;
            }
        }
    }
}
