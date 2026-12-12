//! The simulation's side of deliberation (M3b): choosing who should think, describing them
//! to a model, and validating what comes back. No model is ever called from here.

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use srishti_domain::cognition::clean_text;
use srishti_domain::{
    AgentContext, BeliefBrief, DeliberationOutcome, DeliberationRequest, EntityId, EventKind, Goal,
    GoalKind, GoalSource, KnowledgeState, MemoryBrief, PRIORITIES, PersonBrief, Position,
    SettlementBrief, Thought, Trigger,
};

use crate::components::*;
use crate::{SimError, Simulation};

/// People older than this may deliberate.
pub const MIN_AGE_YEARS: f32 = 14.0;
const MAX_PEOPLE: usize = 8;
const MAX_MEMORIES: usize = 6;
const MAX_KNOWLEDGE: usize = 12;
const SHELTER_RANGE: f32 = 15.0;

struct Brief {
    name: String,
    age: f32,
    pos: Position,
    hungry: bool,
    knows: Vec<String>,
}

/// Goals the simulation accepts for a person, given what they know and who they have.
pub fn allowed_goals(
    mind: &Mind,
    rel: &Relations,
    social: &srishti_domain::SocialState,
    recipes: &crate::recipes::Book,
) -> Vec<GoalKind> {
    let mut out = Vec::new();
    if !rel.0.children.is_empty() || rel.0.partner.is_some() {
        out.push(GoalKind::ProvideFamily);
    }
    out.push(GoalKind::MasterCraft);
    if recipes
        .0
        .iter()
        .any(|r| r.structure.is_some() && mind.0.contains_key(&r.id))
    {
        out.push(GoalKind::BuildShelter);
    }
    if mind
        .0
        .values()
        .any(|k| k.state >= KnowledgeState::Reproduced)
    {
        out.push(GoalKind::TeachOthers);
    }
    out.push(GoalKind::BeWithPeople);
    out.push(GoalKind::Explore);
    if social
        .beliefs
        .values()
        .any(|b| b.strength >= crate::rules::HONOUR_BELIEF_MIN)
    {
        out.push(GoalKind::HonourBelief);
    }
    out
}

fn relation(rel: &srishti_domain::Relations, other: EntityId) -> Option<&'static str> {
    if rel.partner == Some(other) {
        return Some("partner");
    }
    if rel.mother == Some(other) {
        return Some("mother");
    }
    if rel.father == Some(other) {
        return Some("father");
    }
    if rel.children.contains(&other) {
        return Some("child");
    }
    let t = rel.ties.get(&other)?;
    Some(if t.quarrels >= 2 && t.affinity < 0.0 {
        "rival"
    } else if t.affinity > 0.3 {
        "friend"
    } else {
        "acquaintance"
    })
}

type PersonQuery<'a> = (
    &'a Id,
    &'a Human,
    &'a Pos,
    &'a Needs,
    &'a Vitals,
    &'a Personality,
    &'a Emotions,
    &'a Skills,
    &'a Mind,
    &'a Inventory,
    &'a Relations,
    &'a Memory,
    &'a Social,
);

impl Simulation {
    /// Up to `max` people who should deliberate now, most urgent first, each with a bounded
    /// description. Those returned are taken off the waiting list; people who deliberated
    /// within `cooldown_days` are dropped from it.
    pub fn deliberation_requests(
        &mut self,
        max: usize,
        cooldown_days: f32,
    ) -> Vec<DeliberationRequest> {
        self.deliberation_requests_within(max, cooldown_days, 0.0)
    }

    /// [`Self::deliberation_requests`] under a population-aware ceiling (M6a): at most
    /// `ceiling_factor` x the square root of the living population per simulated day, so
    /// demand grows more slowly than the population. Past the ceiling only the more urgent
    /// triggers (leading, grief, a discovery, a quarrel) are taken; routine reconsiderations
    /// are dropped and the person's routine goal stands. 0 means no ceiling.
    pub fn deliberation_requests_within(
        &mut self,
        max: usize,
        cooldown_days: f32,
        ceiling_factor: f32,
    ) -> Vec<DeliberationRequest> {
        if self.world.resource::<Ponder>().0.is_empty() || max == 0 {
            return Vec::new();
        }
        let clock = *self.world.resource::<Clock>();
        let ceiling = (ceiling_factor > 0.0).then(|| {
            let living = self.world.resource::<Index>().humans.len().max(1) as f32;
            (ceiling_factor * living.sqrt()).ceil() as usize
        });
        let today = clock.tick / u64::from(clock.ticks_per_day.max(1));
        let mut taken_today = {
            let mut limit = self.world.resource_mut::<ThinkLimit>();
            if limit.day != today {
                limit.day = today;
                limit.taken = 0;
            }
            limit.ceiling = ceiling.unwrap_or(0);
            limit.taken
        };
        let mut held_back = 0u64;
        let tick = clock.tick;
        let cooldown = clock.ticks(cooldown_days);
        let shelters: Vec<Position> = self
            .world
            .query::<(&Pos, &Structure)>()
            .iter(&self.world)
            .filter(|(_, s)| s.0.complete && s.0.condition >= crate::rules::SHELTER_MIN_CONDITION)
            .map(|(p, _)| p.0)
            .collect();
        let mut q = self
            .world
            .query_filtered::<PersonQuery<'_>, Without<Dead>>();
        let briefs: HashMap<EntityId, Brief> = q
            .iter(&self.world)
            .map(|(id, h, pos, needs, _, _, _, _, mind, ..)| {
                let mut knows: Vec<String> = mind
                    .0
                    .iter()
                    .filter(|(_, k)| k.proven())
                    .map(|(r, _)| r.clone())
                    .collect();
                knows.sort();
                (
                    id.0,
                    Brief {
                        name: h.name.clone(),
                        age: clock.age_years(h.birth_tick),
                        pos: pos.0,
                        hungry: needs.0.hunger > 0.5,
                        knows,
                    },
                )
            })
            .collect();

        let mut waiting: Vec<(EntityId, srishti_domain::Trigger, u64)> = self
            .world
            .resource::<Ponder>()
            .0
            .iter()
            .map(|(id, (t, at))| (*id, *t, *at))
            .collect();
        waiting.sort_by_key(|w| (w.1, w.2, w.0));
        let mut taken = Vec::new();
        let mut dropped = Vec::new();
        for (id, trigger, _) in waiting {
            if taken.len() >= max {
                break;
            }
            let Some(b) = briefs.get(&id) else {
                dropped.push(id);
                continue;
            };
            if b.age < MIN_AGE_YEARS {
                dropped.push(id);
                continue;
            }
            if ceiling.is_some_and(|c| taken_today >= c) && trigger >= Trigger::Reconsider {
                held_back += 1;
                dropped.push(id);
                continue;
            }
            taken_today += 1;
            taken.push((id, trigger));
        }

        let leading = if taken.iter().any(|t| t.1 == Trigger::Lead) {
            self.leader_briefs()
        } else {
            HashMap::new()
        };
        let recipes = &self.world.resource::<Recipes>().0;
        let mut out = Vec::new();
        let rows: HashMap<EntityId, _> = q.iter(&self.world).map(|r| (r.0.0, r)).collect();
        for (id, trigger) in taken {
            let (_, h, pos, needs, vitals, pers, emo, skills, mind, inv, rel, mem, social) =
                rows[&id];
            let leads = if trigger == Trigger::Lead {
                match leading.get(&id) {
                    Some(b) => Some(b.clone()),
                    None => {
                        dropped.push(id);
                        continue;
                    }
                }
            } else {
                None
            };
            // A leader's first decision is not held back by an earlier thought.
            if leads.is_none()
                && social
                    .0
                    .thought
                    .as_ref()
                    .is_some_and(|t| tick < t.tick + cooldown)
            {
                dropped.push(id);
                continue;
            }
            let me = &briefs[&id];
            let r = &rel.0;
            let mut people: Vec<(u8, f32, PersonBrief)> = Vec::new();
            let mut candidates: Vec<EntityId> = r.ties.keys().copied().collect();
            candidates.extend(r.partner);
            candidates.extend(r.mother);
            candidates.extend(r.father);
            candidates.extend(r.children.iter().copied());
            candidates.sort();
            candidates.dedup();
            for other in candidates {
                let (Some(o), Some(kind)) = (briefs.get(&other), relation(r, other)) else {
                    continue;
                };
                if other == id {
                    continue;
                }
                let tie = r.ties.get(&other);
                let family = matches!(kind, "partner" | "mother" | "father" | "child");
                let affinity = tie.map_or(0.0, |t| t.affinity);
                people.push((
                    u8::from(!family),
                    -affinity,
                    PersonBrief {
                        id: other,
                        name: o.name.clone(),
                        relation: kind.into(),
                        age_years: o.age as u32,
                        distance: o.pos.distance(pos.0).round() as u32,
                        trust: round2(tie.map_or(0.5, |t| t.trust)),
                        affinity: round2(affinity),
                        hungry: o.hungry,
                        could_learn: me
                            .knows
                            .iter()
                            .filter(|k| !o.knows.contains(k))
                            .take(3)
                            .cloned()
                            .collect(),
                    },
                ));
            }
            people.sort_by(|a, b| {
                a.0.cmp(&b.0)
                    .then(a.1.total_cmp(&b.1))
                    .then(a.2.id.cmp(&b.2.id))
            });
            let people: Vec<PersonBrief> =
                people.into_iter().take(MAX_PEOPLE).map(|p| p.2).collect();

            let mut memories: Vec<_> = mem.0.iter().collect();
            memories.sort_by(|a, b| b.salience.total_cmp(&a.salience).then(b.tick.cmp(&a.tick)));
            let memories = memories
                .into_iter()
                .take(MAX_MEMORIES)
                .map(|m| MemoryBrief {
                    days_ago: (tick.saturating_sub(m.tick) / u64::from(clock.ticks_per_day)) as u32,
                    kind: m.kind,
                    about: m.about.map(|a| {
                        briefs
                            .get(&a)
                            .map_or_else(|| "someone now gone".into(), |b| b.name.clone())
                    }),
                    detail: m.detail.clone(),
                })
                .collect();
            let mut knowledge: Vec<(String, KnowledgeState)> =
                mind.0.iter().map(|(k, v)| (k.clone(), v.state)).collect();
            knowledge.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            knowledge.truncate(MAX_KNOWLEDGE);
            let n = needs.0;
            out.push(DeliberationRequest {
                entity: id,
                tick,
                trigger,
                model: social.0.model.clone(),
                context: AgentContext {
                    name: h.name.clone(),
                    age_years: me.age as u32,
                    sex: h.sex,
                    day: tick / u64::from(clock.ticks_per_day),
                    is_daylight: clock.is_daylight(),
                    hunger: round2(n.hunger),
                    thirst: round2(n.thirst),
                    fatigue: round2(n.fatigue),
                    loneliness: round2(n.social),
                    health: round2(vitals.0.health),
                    personality: pers.0,
                    emotions: emo.0,
                    skills: skills.0,
                    knowledge,
                    food_carried: inv
                        .0
                        .items
                        .iter()
                        .filter(|(k, _)| k.is_food())
                        .map(|(_, n)| *n)
                        .sum(),
                    roles: social.0.roles.clone(),
                    reputation: round2(social.0.reputation),
                    goal: social.0.goal.clone(),
                    memories,
                    people,
                    children: r.children.len() as u32,
                    shelter_nearby: shelters.iter().any(|s| s.distance(pos.0) <= SHELTER_RANGE),
                    allowed_goals: if leads.is_some() {
                        PRIORITIES.to_vec()
                    } else {
                        allowed_goals(mind, rel, &social.0, recipes)
                    },
                    leads,
                    beliefs: {
                        let mut b: Vec<BeliefBrief> = social
                            .0
                            .beliefs
                            .iter()
                            .map(|(name, b)| BeliefBrief {
                                name: name.clone(),
                                cause: b.cause,
                                strength: round2(b.strength),
                            })
                            .collect();
                        b.sort_by(|x, y| {
                            y.strength.total_cmp(&x.strength).then(x.name.cmp(&y.name))
                        });
                        b.truncate(3);
                        b
                    },
                },
            });
        }
        {
            let mut limit = self.world.resource_mut::<ThinkLimit>();
            limit.taken += out.len();
            limit.held_back += held_back;
        }
        let mut ponder = self.world.resource_mut::<Ponder>();
        for r in &out {
            ponder.0.remove(&r.entity);
        }
        for id in dropped {
            ponder.0.remove(&id);
        }
        out
    }

    /// Validate a finished deliberation and apply it at the current tick. Every outcome is
    /// recorded as a `Deliberated` event. Returns whether a new goal was adopted.
    pub fn deliberate(&mut self, outcome: DeliberationOutcome) -> bool {
        self.deliberate_verdict(outcome).0
    }

    /// [`Simulation::deliberate`], also returning the recorded text: the explanation when
    /// adopted, otherwise why not.
    pub fn deliberate_verdict(&mut self, outcome: DeliberationOutcome) -> (bool, String) {
        let tick = self.tick();
        let DeliberationOutcome {
            entity,
            trigger,
            model,
            prompt_version,
            tokens_in,
            tokens_out,
            latency_ms,
            result,
        } = outcome;
        let verdict = self.judge(entity, trigger, &result);
        let (goal, target) = match &result {
            Ok(p) => (Some(p.goal), p.target),
            Err(_) => (None, None),
        };
        let (accepted, text) = match (&verdict, &result) {
            (Ok(()), Ok(p)) => (true, clean_text(&p.explanation)),
            (Err(why), _) => (false, clean_text(why)),
            (Ok(()), Err(why)) => (false, clean_text(why)),
        };
        let mut alive = false;
        let mut q = self
            .world
            .query_filtered::<(&Id, &mut Social), (With<Human>, Without<Dead>)>();
        for (id, mut social) in q.iter_mut(&mut self.world) {
            if id.0 != entity {
                continue;
            }
            alive = true;
            let s = &mut social.0;
            s.thought = Some(Thought {
                tick,
                trigger,
                model: model.clone(),
                goal,
                target,
                accepted,
                text: text.clone(),
            });
            if accepted
                && trigger != Trigger::Lead
                && let Some(kind) = goal
            {
                s.goal = Some(Goal {
                    kind,
                    since_tick: tick,
                    source: GoalSource::Deliberated,
                    why: text.clone(),
                    target,
                });
            }
        }
        let mut chosen = None;
        if accepted
            && alive
            && trigger == Trigger::Lead
            && let Some(priority) = goal
        {
            let mut settlements = self.world.resource_mut::<Settlements>();
            if let Some(s) = settlements
                .0
                .iter_mut()
                .find(|s| s.active() && s.office.as_ref().is_some_and(|o| o.leader == entity))
                && let Some(o) = s.office.as_mut()
            {
                o.priority = Some(priority);
                o.priority_tick = Some(tick);
                chosen = Some((s.id, s.name.clone(), priority));
            }
        }
        let mut log = self.world.resource_mut::<crate::components::EventLog>();
        log.record(
            tick,
            EventKind::Deliberated {
                entity,
                trigger,
                model,
                prompt_version,
                goal,
                target,
                accepted: accepted && alive,
                text: if alive {
                    text.clone()
                } else {
                    "died before deciding".into()
                },
                tokens_in,
                tokens_out,
                latency_ms,
            },
        );
        if let Some((settlement, name, priority)) = chosen {
            log.record(
                tick,
                EventKind::PriorityChosen {
                    settlement,
                    name,
                    leader: entity,
                    priority,
                    text: text.clone(),
                },
            );
        }
        if accepted
            && alive
            && trigger != Trigger::Lead
            && let Some(goal) = goal
        {
            log.record(
                tick,
                EventKind::GoalAdopted {
                    entity,
                    goal,
                    source: GoalSource::Deliberated,
                },
            );
        }
        let text = if alive {
            text
        } else {
            "died before deciding".into()
        };
        (accepted && alive, text)
    }

    pub(crate) fn judge(
        &mut self,
        entity: EntityId,
        trigger: Trigger,
        result: &Result<srishti_domain::Proposal, String>,
    ) -> Result<(), String> {
        let Ok(p) = result else { return Ok(()) };
        if p.explanation.trim().is_empty() {
            return Err("proposal had no explanation".into());
        }
        if trigger == Trigger::Lead {
            let leads = self
                .world
                .resource::<Settlements>()
                .0
                .iter()
                .any(|s| s.active() && s.office.as_ref().is_some_and(|o| o.leader == entity));
            if !leads {
                return Err("no longer leads a settlement".into());
            }
            if !PRIORITIES.contains(&p.goal) {
                return Err(format!(
                    "{} cannot be a settlement's priority",
                    crate::enum_name(&p.goal)
                ));
            }
            return Ok(());
        }
        let clock = *self.world.resource::<Clock>();
        let mut q = self
            .world
            .query_filtered::<(&Id, &Human, &Mind, &Relations, &Social), Without<Dead>>();
        let mut me = None;
        let mut target_alive = false;
        for (id, h, mind, rel, social) in q.iter(&self.world) {
            if id.0 == entity {
                me = Some((clock.age_years(h.birth_tick), mind, rel, social));
            }
            if Some(id.0) == p.target {
                target_alive = true;
            }
        }
        let Some((age, mind, rel, social)) = me else {
            return Err("no longer alive".into());
        };
        if age < MIN_AGE_YEARS {
            return Err("too young to set their own goals".into());
        }
        let recipes = &self.world.resource::<Recipes>().0;
        if !allowed_goals(mind, rel, &social.0, recipes).contains(&p.goal) {
            return Err(format!(
                "goal {} is not open to them",
                crate::enum_name(&p.goal)
            ));
        }
        if let Some(t) = p.target {
            if t == entity {
                return Err("target was themself".into());
            }
            if !target_alive {
                return Err("target is not a living person".into());
            }
            if relation(&rel.0, t).is_none() {
                return Err("target is a stranger to them".into());
            }
        }
        Ok(())
    }

    /// Choose which model thinks for a person (None: the world default). Recorded in history.
    pub fn assign_model(
        &mut self,
        entity: EntityId,
        model: Option<String>,
    ) -> Result<(), SimError> {
        let tick = self.tick();
        let mut q = self
            .world
            .query_filtered::<(&Id, &mut Social), (With<Human>, Without<Dead>)>();
        let found = q
            .iter_mut(&mut self.world)
            .find(|(id, _)| id.0 == entity)
            .map(|(_, mut s)| s.0.model = model.clone())
            .is_some();
        if !found {
            return Err(SimError::InvalidIntervention(format!(
                "{} is not a living person",
                entity.0
            )));
        }
        self.world
            .resource_mut::<crate::components::EventLog>()
            .record(tick, EventKind::ModelAssigned { entity, model });
        Ok(())
    }

    /// What each current leader knows of the settlement they lead.
    fn leader_briefs(&mut self) -> HashMap<EntityId, SettlementBrief> {
        use crate::systems::governance::{PersonView, brief};
        let clock = *self.world.resource::<Clock>();
        let mut q = self.world.query_filtered::<(
            &Id,
            &Human,
            &Memory,
            &Social,
            &Relations,
            &Skills,
            &Mind,
        ), Without<Dead>>();
        let views: std::collections::BTreeMap<EntityId, PersonView> = q
            .iter(&self.world)
            .map(|(id, h, mem, soc, rel, sk, mind)| {
                (id.0, PersonView::new(&clock, h, mem, soc, rel, sk, mind))
            })
            .collect();
        let mut bq = self.world.query::<(&Id, &Pos, &Structure)>();
        let sites: Vec<(EntityId, Position, &srishti_domain::StructureState)> = bq
            .iter(&self.world)
            .map(|(id, p, s)| (id.0, p.0, &s.0))
            .collect();
        self.world
            .resource::<Settlements>()
            .0
            .iter()
            .filter(|s| s.active())
            .filter_map(|s| {
                let o = s.office.as_ref()?;
                Some((o.leader, brief(s, &views, &sites)))
            })
            .collect()
    }

    /// People waiting to deliberate.
    pub fn pondering(&self) -> usize {
        self.world.resource::<Ponder>().0.len()
    }

    /// Deliberations handed out today, the day's ceiling (0 = none) and routine ones held
    /// back by it since the world was loaded.
    pub fn deliberation_load(&self) -> (usize, usize, u64) {
        let l = self.world.resource::<ThinkLimit>();
        (l.taken, l.ceiling, l.held_back)
    }
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}
