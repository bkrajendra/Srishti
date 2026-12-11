//! Speech, part 1 (M5c): what people see, the warnings they call out about predators, and the
//! places they pass on when they spend time together. Lore carries its provenance (who told
//! whom, how many tellings from someone who saw it) and is believed in proportion to trust.

use bevy_ecs::prelude::*;
use srishti_domain::{ActivityKind, EntityId, Lore, Position, ResourceKind, SocialState, Topic};

use super::sorted;
use crate::components::*;
use crate::rules::{
    DANGER_TTL_MINUTES, FOOD_PATCH, FOOD_SIGHT, HEARD_MIN_CONFIDENCE, HUMAN_PERCEPTION,
    MAX_DANGER_LORE, MAX_FOOD_LORE, SHOUT_RANGE, SIGHT_EVERY_MINUTES, SPEAKING_AGE, STALE_TRUST,
    TELL_PER_TALK, TRUE_TRUST,
};

/// Trust a person has in someone else, 0.3 for strangers.
fn trust_in(rel: &srishti_domain::Relations, other: EntityId) -> f32 {
    rel.ties.get(&other).map_or(0.3, |t| t.trust)
}

/// Add or refresh a piece of lore. Lore about the same thing is replaced only by something
/// newer, or as new and better believed.
///
/// Food lore is kept by patch: a place within a few tiles of one already known is the same
/// place. `here` is where the person is, so that what they can see anyway is the first to be
/// let go when they know too much.
pub fn learn(social: &mut SocialState, new: Lore, here: Position) -> bool {
    let same = social
        .lore
        .iter()
        .position(|l| l.topic == new.topic && l.about.is_some() && l.about == new.about)
        .or_else(|| {
            (new.topic == Topic::Food).then_some(()).and_then(|_| {
                social
                    .lore
                    .iter()
                    .position(|l| l.topic == Topic::Food && l.pos.distance(new.pos) <= FOOD_PATCH)
            })
        });
    match same {
        Some(i) => {
            let old = social.lore[i];
            let newer = new.seen_tick > old.seen_tick
                || (new.seen_tick == old.seen_tick && new.confidence > old.confidence);
            let mut merged = if newer { new } else { old };
            // A warning, once heard, is not erased by seeing the danger oneself, and a warning
            // heard about something already seen still counts as a warning.
            if new.topic == Topic::Danger && merged.heard_from.is_none() {
                let warner = new.heard_from.or(old.heard_from);
                if warner.is_some() {
                    merged.heard_from = warner;
                    merged.hops = merged.hops.max(1);
                }
            }
            let changed = merged != old;
            social.lore[i] = merged;
            changed
        }
        None => {
            social.lore.push(new);
            trim(social, here);
            true
        }
    }
}

/// Keep the best-believed, freshest lore of each topic.
fn trim(social: &mut SocialState, here: Position) {
    for (topic, cap) in [
        (Topic::Food, MAX_FOOD_LORE),
        (Topic::Danger, MAX_DANGER_LORE),
    ] {
        let n = social.lore.iter().filter(|l| l.topic == topic).count();
        if n <= cap {
            continue;
        }
        let mut of: Vec<Lore> = social
            .lore
            .iter()
            .filter(|l| l.topic == topic)
            .copied()
            .collect();
        of.sort_by(|a, b| {
            let in_sight = |l: &Lore| topic == Topic::Food && l.pos.distance(here) <= FOOD_SIGHT;
            in_sight(a)
                .cmp(&in_sight(b))
                .then(b.confidence.total_cmp(&a.confidence))
                .then(b.seen_tick.cmp(&a.seen_tick))
                .then(a.about.cmp(&b.about))
        });
        of.truncate(cap);
        social.lore.retain(|l| l.topic != topic);
        social.lore.extend(of);
    }
}

/// A fresh warning this person holds about a predator, if any.
pub fn warned(social: &SocialState, tick: u64, ttl: u64) -> Option<Lore> {
    social
        .lore
        .iter()
        .filter(|l| l.topic == Topic::Danger && tick < l.seen_tick + ttl)
        .max_by(|a, b| a.seen_tick.cmp(&b.seen_tick).then(b.about.cmp(&a.about)))
        .copied()
}

/// Sight and warnings, once per tick before decisions.
#[allow(clippy::type_complexity)]
pub fn perceive(
    clock: Res<Clock>,
    config: Res<Config>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut q: Query<(
        Entity,
        &Id,
        &Pos,
        &Human,
        &Activity,
        &mut Social,
        &mut Relations,
        &mut Life,
        &Mind,
    )>,
) {
    let tick = clock.tick;
    let ttl = u64::from(clock.minutes(DANGER_TTL_MINUTES));
    let every = u64::from(clock.minutes(SIGHT_EVERY_MINUTES).max(1));
    let order = sorted(q.iter().map(|(e, id, ..)| (e, id)));
    // Who calls out, about which predator, from where.
    let mut shouts: Vec<(EntityId, Position, EntityId, Position)> = Vec::new();
    // Children picking up words from a parent nearby: (child, parent).
    let mut lessons: Vec<(Entity, Entity)> = Vec::new();
    for &e in &order {
        let Ok((_, id, pos, human, act, mut social, mut rel, mut life, mind)) = q.get_mut(e) else {
            continue;
        };
        let (id, pos) = (id.0, pos.0);
        social
            .0
            .lore
            .retain(|l| l.topic != Topic::Danger || tick < l.seen_tick + ttl);
        let awake = act.0.kind != ActivityKind::Sleep;
        let speaks = clock.age_years(human.birth_tick) >= SPEAKING_AGE;
        if awake
            && let Some(wolf) =
                index.nearest_animal(pos, HUMAN_PERCEPTION, |a| a.kind.is_predator())
        {
            // Already known to be about (seen or heard of lately)?
            let fresh = social.0.lore.iter().any(|l| {
                l.topic == Topic::Danger && l.about == Some(wolf.id) && tick < l.seen_tick + ttl / 2
            });
            learn(
                &mut social.0,
                Lore {
                    topic: Topic::Danger,
                    pos: wolf.pos,
                    about: Some(wolf.id),
                    seen_tick: tick,
                    heard_from: None,
                    hops: 0,
                    confidence: 1.0,
                },
                pos,
            );
            // Whoever can see it keeps calling where it is; a new alarm is counted once.
            if config.0.speech && speaks {
                shouts.push((id, pos, wolf.id, wolf.pos));
                if !fresh {
                    life.0.stats.warnings += 1;
                }
            }
        }
        // Looking around: food seen is remembered, food that is gone is forgotten.
        if awake && (tick + id.0).is_multiple_of(every) {
            // Words: something new to this person gets a name of their own making; a child
            // near a parent picks up words from them.
            for recipe in mind.0.keys() {
                if !social.0.lexicon.contains_key(recipe) {
                    let word = crate::language::coin(&mut rng.0);
                    social.0.lexicon.insert(recipe.clone(), word);
                }
            }
            let age = clock.age_years(human.birth_tick);
            if (1.0..12.0).contains(&age) {
                let parent = [rel.0.mother, rel.0.father]
                    .into_iter()
                    .flatten()
                    .filter_map(|p| index.human(p))
                    .find(|p| p.pos.distance(pos) <= 6.0);
                if let Some(p) = parent {
                    lessons.push((e, p.entity));
                }
            }
            let mut gone: Vec<Option<EntityId>> = Vec::new();
            social.0.lore.retain(|l| {
                if l.topic != Topic::Food || l.pos.distance(pos) > FOOD_SIGHT {
                    return true;
                }
                let there = l
                    .about
                    .and_then(|a| index.resource(a))
                    .is_some_and(|r| r.quantity >= 1.0);
                if !there {
                    gone.push(l.heard_from);
                }
                there
            });
            // Whoever passed on news that proved false is believed a little less.
            for src in gone.into_iter().flatten() {
                if let Some(t) = rel.0.ties.get_mut(&src) {
                    t.trust = (t.trust - STALE_TRUST).max(0.0);
                }
            }
            let seen: Vec<_> = index
                .resources
                .iter()
                .filter(|r| r.kind == ResourceKind::Berries && r.quantity >= 3.0)
                .filter(|r| r.pos.distance(pos) <= FOOD_SIGHT)
                .map(|r| (r.id, r.pos))
                .collect();
            for (rid, rpos) in seen {
                let told = social
                    .0
                    .lore
                    .iter()
                    .find(|l| l.topic == Topic::Food && l.about == Some(rid))
                    .and_then(|l| l.heard_from);
                if let Some(src) = told
                    && let Some(t) = rel.0.ties.get_mut(&src)
                {
                    t.trust = (t.trust + TRUE_TRUST).min(1.0);
                }
                learn(
                    &mut social.0,
                    Lore {
                        topic: Topic::Food,
                        pos: rpos,
                        about: Some(rid),
                        seen_tick: tick,
                        heard_from: None,
                        hops: 0,
                        confidence: 1.0,
                    },
                    pos,
                );
            }
        }
    }
    for (child, parent) in lessons {
        let Ok(words) = q.get(parent).map(|p| p.5.0.lexicon.clone()) else {
            continue;
        };
        if let Ok(mut c) = q.get_mut(child) {
            crate::language::hear(
                &words,
                &mut c.5.0.lexicon,
                3,
                crate::language::CHILD_SLIP,
                0.5,
                &mut rng.0,
            );
        }
    }
    // Warnings are heard by everyone in earshot, asleep or awake, and believed as far as the
    // one calling is trusted (a warning is never ignored outright).
    for (speaker, from, wolf, at) in shouts {
        for &e in &order {
            let Ok((_, id, pos, _, _, mut social, rel, _, _)) = q.get_mut(e) else {
                continue;
            };
            if id.0 == speaker || pos.0.distance(from) > SHOUT_RANGE {
                continue;
            }
            let confidence = 0.6 + 0.4 * trust_in(&rel.0, speaker);
            learn(
                &mut social.0,
                Lore {
                    topic: Topic::Danger,
                    pos: at,
                    about: Some(wolf),
                    seen_tick: tick,
                    heard_from: Some(speaker),
                    hops: 1,
                    confidence,
                },
                pos.0,
            );
        }
    }
}

/// While two people spend time together, `speaker` passes on up to [`TELL_PER_TALK`] food
/// places `listener` cannot see and does not know of yet: the farther and better believed,
/// the more worth telling. The listener takes in what they believe enough. Returns how many
/// were taken in.
pub fn tell(
    speaker_id: EntityId,
    speaker: &SocialState,
    listener: &mut SocialState,
    listener_rel: &srishti_domain::Relations,
    here: Position,
) -> u32 {
    let worth = |l: &Lore| l.confidence * (l.pos.distance(here) / FOOD_SIGHT).min(3.0);
    let mut news: Vec<Lore> = speaker
        .lore
        .iter()
        .filter(|l| l.topic == Topic::Food && l.pos.distance(here) > FOOD_SIGHT)
        .filter(|l| {
            !listener.lore.iter().any(|m| {
                m.topic == Topic::Food
                    && m.pos.distance(l.pos) <= FOOD_PATCH
                    && m.seen_tick >= l.seen_tick
            })
        })
        .copied()
        .collect();
    news.sort_by(|a, b| {
        worth(b)
            .total_cmp(&worth(a))
            .then(b.seen_tick.cmp(&a.seen_tick))
            .then(a.about.cmp(&b.about))
    });
    let belief = 0.5 + 0.5 * trust_in(listener_rel, speaker_id);
    let mut taken = 0;
    for l in news.into_iter().take(TELL_PER_TALK) {
        let confidence = l.confidence * belief;
        if confidence < HEARD_MIN_CONFIDENCE {
            continue;
        }
        let heard = Lore {
            heard_from: Some(speaker_id),
            hops: l.hops.saturating_add(1),
            confidence,
            ..l
        };
        if learn(listener, heard, here) {
            taken += 1;
        }
    }
    taken
}
