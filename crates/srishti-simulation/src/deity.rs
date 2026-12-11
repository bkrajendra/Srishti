//! Deity mode (M5i): dreams, visions and omens. Acts are messages, never miracles: nothing in
//! the world changes except what a person who believes the message then does, and a believed
//! goal is checked exactly as a deliberation's would be.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{
    ActivityKind, Belief, Cause, EntityId, EventKind, Goal, GoalSource, Proposal, Revelation,
    SocialState, Trigger,
};

use crate::components::*;
use crate::rules::{
    BELIEF_FORMED, MAX_BELIEFS, OMEN_STRENGTHEN, REVEAL_HARDSHIP, REVEAL_STRENGTHEN,
};
use crate::{SimError, Simulation};

/// Chance that someone takes a message to heart. Those who already hold beliefs are readier;
/// the curious and the patient, who test things against what they have seen, are not; a
/// message about a hardship they are living through rings truer.
pub fn credulity(p: &srishti_domain::Personality, social: &SocialState, hardship: bool) -> f32 {
    let faith = social
        .beliefs
        .values()
        .map(|b| b.strength)
        .fold(0.0, f32::max);
    let doubt = (p.curiosity + p.patience) / 2.0;
    let lived = if hardship { REVEAL_HARDSHIP } else { 0.0 };
    (0.2 + 0.6 * faith - 0.4 * doubt + lived).clamp(0.0, 0.95)
}

/// Take a belief about `cause` to heart: strengthen the one already held, or form one with a
/// new name. Returns the name and whether it is new.
fn take_belief(
    social: &mut SocialState,
    cause: Cause,
    by: f32,
    tick: u64,
    rng: &mut rand_chacha::ChaCha8Rng,
) -> Option<(String, bool)> {
    if let Some(name) = crate::systems::belief::held(social, cause).map(str::to_string) {
        if let Some(b) = social.beliefs.get_mut(&name) {
            b.strength = (b.strength + by).min(1.0);
        }
        return Some((name, false));
    }
    if social.beliefs.len() >= MAX_BELIEFS {
        return None;
    }
    let mut name = crate::language::coin(rng);
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    social.beliefs.insert(
        name.clone(),
        Belief {
            cause,
            strength: BELIEF_FORMED,
            since_tick: tick,
        },
    );
    Some((name, true))
}

impl Simulation {
    /// A dream or vision to one person (deity mode).
    pub(crate) fn reveal(
        &mut self,
        entity: EntityId,
        revelation: &Revelation,
    ) -> Result<(), SimError> {
        let tick = self.tick();
        let drought = tick < self.world.resource::<Weather>().0.drought_until_tick;
        let mut q = self.world.query_filtered::<(
            &Id,
            &Human,
            &Personality,
            &Social,
            &Activity,
            &Vitals,
        ), Without<Dead>>();
        let (name, p, social, asleep, ill) = q
            .iter(&self.world)
            .find(|(id, ..)| id.0 == entity)
            .map(|(_, h, p, s, a, v)| {
                (
                    h.name.clone(),
                    p.0,
                    s.0.clone(),
                    a.0.kind == ActivityKind::Sleep,
                    v.0.illness > 0.0,
                )
            })
            .ok_or_else(|| {
                SimError::InvalidIntervention(format!("{} is not a living person", entity.0))
            })?;
        let hardship = match revelation {
            Revelation::Belief { cause } => {
                crate::systems::belief::held(&social, *cause).is_some()
                    || match cause {
                        Cause::Drought => drought,
                        Cause::Sickness => ill,
                        _ => false,
                    }
            }
            Revelation::Goal { .. } => false,
        };
        let chance = credulity(&p, &social, hardship);
        let believed = self
            .world
            .resource_mut::<SimRng>()
            .0
            .random_bool(f64::from(chance));
        let how = if asleep { "a dream" } else { "a vision" };
        let why = if !believed {
            format!("put {how} down to nothing")
        } else {
            match revelation {
                Revelation::Goal { goal, target } => {
                    let proposal = Proposal {
                        goal: *goal,
                        target: *target,
                        explanation: format!("I saw it in {how}"),
                    };
                    match self.judge(entity, Trigger::Reconsider, &Ok(proposal)) {
                        Ok(()) => {
                            let why = format!(
                                "took {how} to heart: {}",
                                crate::enum_name(goal).replace('_', " ")
                            );
                            self.set_revealed_goal(entity, *goal, *target, &why);
                            why
                        }
                        Err(e) => format!("believed {how}, but {e}"),
                    }
                }
                Revelation::Belief { cause } => {
                    let mut rng = self.world.resource::<SimRng>().0.clone();
                    let mut got = None;
                    let mut q = self
                        .world
                        .query_filtered::<(&Id, &mut Social), Without<Dead>>();
                    for (id, mut s) in q.iter_mut(&mut self.world) {
                        if id.0 == entity {
                            got = take_belief(&mut s.0, *cause, REVEAL_STRENGTHEN, tick, &mut rng);
                        }
                    }
                    self.world.resource_mut::<SimRng>().0 = rng;
                    match got {
                        Some((name, true)) => {
                            self.world.resource_mut::<EventLog>().record(
                                tick,
                                EventKind::BeliefFormed {
                                    entity,
                                    name: name.clone(),
                                    cause: *cause,
                                },
                            );
                            format!("took {how} to heart and came to believe in {name}")
                        }
                        Some((name, false)) => {
                            format!("took {how} to heart: their faith in {name} grew")
                        }
                        None => format!("believed {how}, but had no room for another belief"),
                    }
                }
            }
        };
        self.world.resource_mut::<EventLog>().record(
            tick,
            EventKind::Revealed {
                entity,
                name,
                vision: !asleep,
                revelation: revelation.clone(),
                believed,
                why,
            },
        );
        Ok(())
    }

    fn set_revealed_goal(
        &mut self,
        entity: EntityId,
        kind: srishti_domain::GoalKind,
        target: Option<EntityId>,
        why: &str,
    ) {
        let tick = self.tick();
        let mut q = self
            .world
            .query_filtered::<(&Id, &mut Social), Without<Dead>>();
        for (id, mut s) in q.iter_mut(&mut self.world) {
            if id.0 == entity {
                s.0.goal = Some(Goal {
                    kind,
                    since_tick: tick,
                    source: GoalSource::Revealed,
                    why: why.to_string(),
                    target,
                });
            }
        }
        self.world.resource_mut::<EventLog>().record(
            tick,
            EventKind::GoalAdopted {
                entity,
                goal: kind,
                source: GoalSource::Revealed,
            },
        );
    }

    /// A sign in the sky (deity mode), only while a drought or a time of plenty is under way.
    /// In a drought, those who take it to heart find or strengthen a belief that explains it;
    /// in plenty, those who already believe something hold to it more firmly.
    pub(crate) fn omen(&mut self) -> Result<(), SimError> {
        let tick = self.tick();
        let w = self.world.resource::<Weather>().0;
        let (drought, bounty) = (tick < w.drought_until_tick, tick < w.bounty_until_tick);
        if !drought && !bounty {
            return Err(SimError::InvalidIntervention(
                "an omen needs a drought or a time of plenty under way".into(),
            ));
        }
        let mut rng = self.world.resource::<SimRng>().0.clone();
        let mut formed = Vec::new();
        let (mut saw, mut moved) = (0u32, 0u32);
        let mut q = self.world.query_filtered::<(
            &Id,
            &Personality,
            &Activity,
            &mut Social,
            &mut Emotions,
        ), Without<Dead>>();
        let mut people: Vec<_> = q
            .iter_mut(&mut self.world)
            .filter(|(_, _, a, ..)| a.0.kind != ActivityKind::Sleep)
            .collect();
        people.sort_by_key(|(id, ..)| id.0);
        for (id, p, _, mut s, mut emo) in people {
            saw += 1;
            let chance = credulity(&p.0, &s.0, drought);
            if !rng.random_bool(f64::from(chance)) {
                continue;
            }
            if drought {
                if let Some((name, new)) =
                    take_belief(&mut s.0, Cause::Drought, OMEN_STRENGTHEN, tick, &mut rng)
                {
                    moved += 1;
                    if new {
                        formed.push((id.0, name));
                    }
                }
            } else if !s.0.beliefs.is_empty() {
                for b in s.0.beliefs.values_mut() {
                    b.strength = (b.strength + OMEN_STRENGTHEN).min(1.0);
                }
                emo.0.joy = (emo.0.joy + 0.2).min(1.0);
                moved += 1;
            }
        }
        self.world.resource_mut::<SimRng>().0 = rng;
        let mut log = self.world.resource_mut::<EventLog>();
        for (entity, name) in formed {
            log.record(
                tick,
                EventKind::BeliefFormed {
                    entity,
                    name,
                    cause: Cause::Drought,
                },
            );
        }
        log.record(
            tick,
            EventKind::OmenSeen {
                during: if drought { "drought" } else { "bounty" }.into(),
                saw,
                moved,
            },
        );
        Ok(())
    }
}
