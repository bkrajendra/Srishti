//! Prompt construction and reply parsing. The prompt carries only the bounded context the
//! simulation prepared; the reply must be one JSON object matching [`Proposal`].

use serde::Deserialize;
use srishti_domain::{AgentContext, DeliberationRequest, EntityId, GoalKind, Proposal, Trigger};

/// Bump when the prompt changes in a way that could change answers.
pub const PROMPT_VERSION: u32 = 2;
/// Largest reply accepted before parsing.
const MAX_REPLY_BYTES: usize = 8 * 1024;

pub fn goal_name(g: GoalKind) -> &'static str {
    match g {
        GoalKind::ProvideFamily => "provide_family",
        GoalKind::MasterCraft => "master_craft",
        GoalKind::BuildShelter => "build_shelter",
        GoalKind::TeachOthers => "teach_others",
        GoalKind::BeWithPeople => "be_with_people",
        GoalKind::Explore => "explore",
    }
}

fn goal_meaning(g: GoalKind) -> &'static str {
    match g {
        GoalKind::ProvideFamily => "gather and hunt food for your family",
        GoalKind::MasterCraft => "practise and improve at making things",
        GoalKind::BuildShelter => "build or repair shelters",
        GoalKind::TeachOthers => "teach what you know (target: whom to teach)",
        GoalKind::BeWithPeople => "spend time with others (target: whom to be with)",
        GoalKind::Explore => "roam, hunt and look for new places",
    }
}

pub fn system_prompt() -> String {
    format!(
        "You are the inner voice of one person in a small Stone Age band in a simulated world. \
You decide what they will focus on for the next week or two. You cannot act directly; \
the person's body and habits carry out the goal you choose, and the world may refuse it.\n\
Stay in character: they know only what the context says. No modern ideas.\n\
Reply with exactly one JSON object and nothing else:\n\
{{\"goal\": <one of allowed_goals>, \"target\": <id of a person from people, or null>, \
\"explanation\": <one or two sentences in the first person, at most 40 words>}}\n\
Schema version {}.",
        srishti_domain::PROPOSAL_SCHEMA_VERSION
    )
}

/// What a goal asks of everyone when a leader makes it the settlement's priority.
fn priority_meaning(g: GoalKind) -> &'static str {
    match g {
        GoalKind::ProvideFamily => "everyone gathers and hunts and fills the stores",
        GoalKind::MasterCraft => "everyone practises making tools and bricks",
        GoalKind::BuildShelter => "everyone helps build and repair homes",
        GoalKind::TeachOthers => "those who know a skill teach those who do not",
        GoalKind::BeWithPeople => "people spend time together",
        GoalKind::Explore => "people range further afield",
    }
}

fn trigger_text(t: Trigger) -> &'static str {
    match t {
        Trigger::Lead => {
            "Your people have just chosen you to lead them. Choose the one thing the whole \
settlement should focus on now (see leads in the context); target must be null."
        }
        Trigger::Bereaved => "Someone close to you has just died.",
        Trigger::Quarrel => "You have just quarrelled with someone.",
        Trigger::Discovered => "You have just made something work for the first time.",
        Trigger::Reconsider => "Your current aim has run its course; what now?",
    }
}

pub fn user_prompt(r: &DeliberationRequest) -> String {
    let goals: Vec<String> = r
        .context
        .allowed_goals
        .iter()
        .map(|g| {
            let meaning = if r.trigger == Trigger::Lead {
                priority_meaning(*g)
            } else {
                goal_meaning(*g)
            };
            format!("- {}: {}", goal_name(*g), meaning)
        })
        .collect();
    let context = serde_json::to_string(&r.context).unwrap_or_else(|_| "{}".into());
    format!(
        "{}\n\nallowed_goals:\n{}\n\ncontext (needs are 0 = fine, 1 = desperate):\n{}",
        trigger_text(r.trigger),
        goals.join("\n"),
        context
    )
}

/// Lenient wire form: models add stray fields or name a person instead of giving an id.
#[derive(Deserialize)]
struct Raw {
    goal: String,
    #[serde(default)]
    target: serde_json::Value,
    #[serde(default)]
    explanation: String,
}

/// Extract the first JSON object from `text` and check it against the context.
pub fn parse_proposal(text: &str, ctx: &AgentContext) -> Result<Proposal, String> {
    if text.len() > MAX_REPLY_BYTES {
        return Err("reply too long".into());
    }
    let start = text.find('{').ok_or("reply had no JSON object")?;
    let end = text.rfind('}').ok_or("reply had no JSON object")?;
    if end < start {
        return Err("reply had no JSON object".into());
    }
    let raw: Raw = serde_json::from_str(&text[start..=end])
        .map_err(|e| format!("reply was not a valid proposal: {e}"))?;
    let wanted = raw
        .goal
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '-'], "_");
    let goal = ctx
        .allowed_goals
        .iter()
        .copied()
        .find(|g| goal_name(*g) == wanted)
        .ok_or_else(|| format!("goal '{}' is not allowed", raw.goal.trim()))?;
    let target = match &raw.target {
        serde_json::Value::Null => None,
        serde_json::Value::Number(n) => {
            Some(EntityId(n.as_u64().ok_or("target was not a person id")?))
        }
        serde_json::Value::String(s) if s.trim().is_empty() => None,
        serde_json::Value::String(s) => {
            let s = s.trim();
            let by_id = s.parse::<u64>().ok().map(EntityId);
            Some(
                ctx.people
                    .iter()
                    .find(|p| Some(p.id) == by_id || p.name.eq_ignore_ascii_case(s))
                    .map(|p| p.id)
                    .ok_or_else(|| format!("target '{s}' is not someone they know"))?,
            )
        }
        _ => return Err("target was not a person id".into()),
    };
    if let Some(t) = target
        && !ctx.people.iter().any(|p| p.id == t)
    {
        return Err(format!("target {} is not someone they know", t.0));
    }
    let explanation = srishti_domain::cognition::clean_text(&raw.explanation);
    if explanation.is_empty() {
        return Err("reply had no explanation".into());
    }
    Ok(Proposal {
        goal,
        target,
        explanation,
    })
}
