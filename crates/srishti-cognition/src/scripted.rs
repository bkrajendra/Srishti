//! The offline mind: a deterministic, rule-based stand-in for a language model. It reads
//! the same context a model would and answers in the same JSON, so the whole deliberation
//! path runs without network, keys or cost. Default in development and tests.

use srishti_domain::{AgentContext, DeliberationRequest, GoalKind, PersonBrief, Trigger};

use crate::{Backend, BoxFuture, Completion};

#[derive(Debug, Default, Clone, Copy)]
pub struct Scripted;

impl Backend for Scripted {
    fn complete<'a>(
        &'a self,
        _system: &'a str,
        _user: &'a str,
        request: &'a DeliberationRequest,
    ) -> BoxFuture<'a, Result<Completion, String>> {
        let text = decide(request.trigger, &request.context);
        Box::pin(async move {
            Ok(Completion {
                text,
                ..Completion::default()
            })
        })
    }
}

fn closest<'a>(ctx: &'a AgentContext, skip: &[&str]) -> Option<&'a PersonBrief> {
    ctx.people
        .iter()
        .filter(|p| !skip.contains(&p.relation.as_str()))
        .max_by(|a, b| {
            a.affinity
                .total_cmp(&b.affinity)
                .then(b.distance.cmp(&a.distance))
                .then(b.id.cmp(&a.id))
        })
}

fn answer(goal: GoalKind, target: Option<&PersonBrief>, why: String) -> String {
    serde_json::json!({
        "goal": crate::prompt::goal_name(goal),
        "target": target.map(|p| p.id.0),
        "explanation": why,
    })
    .to_string()
}

/// A leader names what the settlement lacks most: food, roofs, shared skill, or practice.
fn lead(ctx: &AgentContext) -> String {
    let can = |g| ctx.allowed_goals.contains(&g);
    let Some(s) = &ctx.leads else {
        return answer(GoalKind::ProvideFamily, None, "We must eat first.".into());
    };
    let (goal, why) = if s.stored_food < s.residents * 2 && can(GoalKind::ProvideFamily) {
        (
            GoalKind::ProvideFamily,
            format!(
                "{} has too little put by. Fill the stores before anything else.",
                s.name
            ),
        )
    } else if (s.residents > s.beds || s.unfinished > 0) && can(GoalKind::BuildShelter) {
        (
            GoalKind::BuildShelter,
            format!(
                "Too many of us sleep without a roof. {} needs more homes.",
                s.name
            ),
        )
    } else if s.could_learn * 3 >= s.residents && can(GoalKind::TeachOthers) {
        (
            GoalKind::TeachOthers,
            "Many here still lack skills others have. Those who know should teach.".into(),
        )
    } else if can(GoalKind::MasterCraft) {
        (
            GoalKind::MasterCraft,
            "We have food and roofs. Now our hands should get better at the work.".into(),
        )
    } else {
        (ctx.allowed_goals[0], "This is what we need most.".into())
    };
    answer(goal, None, why)
}

fn decide(trigger: Trigger, ctx: &AgentContext) -> String {
    if trigger == Trigger::Lead {
        return lead(ctx);
    }
    let can = |g| ctx.allowed_goals.contains(&g);
    let p = &ctx.personality;
    if trigger == Trigger::Bereaved
        && let Some(friend) = closest(ctx, &["rival"])
    {
        return answer(
            GoalKind::BeWithPeople,
            Some(friend),
            format!(
                "The loss is heavy. I want {} near me for a while.",
                friend.name
            ),
        );
    }
    // A passing spat changes nothing; a falling-out with a rival sends them to a friend.
    if trigger == Trigger::Quarrel
        && ctx.people.iter().any(|o| o.relation == "rival")
        && let Some(friend) = closest(ctx, &["rival"])
    {
        return answer(
            GoalKind::BeWithPeople,
            Some(friend),
            format!(
                "After that quarrel I would rather sit with {}.",
                friend.name
            ),
        );
    }
    let pupil = ctx
        .people
        .iter()
        .filter(|o| !o.could_learn.is_empty() && o.relation != "rival")
        .max_by(|a, b| a.affinity.total_cmp(&b.affinity).then(b.id.cmp(&a.id)));
    if trigger == Trigger::Discovered
        && can(GoalKind::TeachOthers)
        && let Some(pupil) = pupil
    {
        return answer(
            GoalKind::TeachOthers,
            Some(pupil),
            format!(
                "Now that I can make {}, {} should learn it too.",
                pupil.could_learn[0].replace('_', " "),
                pupil.name
            ),
        );
    }
    let hungry_kin = ctx
        .people
        .iter()
        .find(|o| o.hungry && matches!(o.relation.as_str(), "child" | "partner"));
    if can(GoalKind::ProvideFamily) && (ctx.hunger > 0.5 || hungry_kin.is_some()) {
        return answer(
            GoalKind::ProvideFamily,
            hungry_kin,
            "My family needs food before anything else.".into(),
        );
    }
    // A strong belief under the pressure it explains asks for its rite.
    if can(GoalKind::HonourBelief)
        && let Some(b) = ctx
            .beliefs
            .iter()
            .max_by(|a, b| a.strength.total_cmp(&b.strength))
        && b.strength >= 0.7
        && p.empathy + (1.0 - p.courage) > 1.0
    {
        return answer(
            GoalKind::HonourBelief,
            None,
            format!("{} must be honoured, or worse will come.", b.name),
        );
    }
    if can(GoalKind::BuildShelter) && !ctx.shelter_nearby {
        return answer(
            GoalKind::BuildShelter,
            None,
            "We sleep in the open. A roof would keep the sickness off.".into(),
        );
    }
    if can(GoalKind::TeachOthers)
        && p.empathy > 0.5
        && let Some(pupil) = pupil
    {
        return answer(
            GoalKind::TeachOthers,
            Some(pupil),
            format!("{} could use what I know.", pupil.name),
        );
    }
    if p.curiosity > 0.6 && p.curiosity >= p.sociability {
        return answer(
            GoalKind::Explore,
            None,
            "I want to see what lies past the hills.".into(),
        );
    }
    if ctx.loneliness > 0.4 || p.sociability > 0.6 {
        let friend = closest(ctx, &["rival"]);
        return answer(
            GoalKind::BeWithPeople,
            friend,
            "I have been alone too much; I want company.".into(),
        );
    }
    answer(
        GoalKind::MasterCraft,
        None,
        "I want my hands to get better at the work.".into(),
    )
}
