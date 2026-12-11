//! Prompt construction and reply parsing. The prompt carries only the bounded context the
//! simulation prepared; the reply must be one JSON object matching [`Proposal`].

use serde::Deserialize;
use srishti_domain::{AgentContext, DeliberationRequest, EntityId, GoalKind, Proposal, Trigger};

/// Bump when the prompt changes in a way that could change answers.
pub const PROMPT_VERSION: u32 = 3;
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
        GoalKind::HonourBelief => "honour_belief",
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
        GoalKind::HonourBelief => "keep the rites of what you believe and gather others to them",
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
        GoalKind::HonourBelief => "people gather for the rites",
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

/// Read a proposal from `text`. Models wrap the object in prose or a ```json fence, or
/// think aloud first (sometimes inside `<think>` tags); the first JSON object in the reply
/// that has a `goal` is taken, then checked against the context.
pub fn parse_proposal(text: &str, ctx: &AgentContext) -> Result<Proposal, String> {
    if text.len() > MAX_REPLY_BYTES {
        return Err("reply too long".into());
    }
    if text.trim().is_empty() {
        return Err("reply was empty".into());
    }
    let raw = find_raw(text)?;
    check(raw, ctx)
}

/// Text a reply's answer can hide in: the reply with any `<think>` block removed, then each
/// fenced block, then the whole reply.
fn candidates(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    if let Some(end) = text.rfind("</think>") {
        out.push(&text[end + "</think>".len()..]);
    }
    let mut rest = text;
    while let Some(open) = rest.find("```") {
        let after = &rest[open + 3..];
        let Some(close) = after.find("```") else {
            break;
        };
        let block = &after[..close];
        // Drop a language tag such as `json` on the fence line.
        let block = block.split_once('\n').map_or(block, |(first, body)| {
            if first.trim().chars().all(|c| c.is_ascii_alphanumeric()) {
                body
            } else {
                block
            }
        });
        out.push(block);
        rest = &after[close + 3..];
    }
    out.push(text);
    out
}

/// Every balanced `{...}` span in `text`, outermost first, ignoring braces inside strings.
fn objects(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'{' {
            i += 1;
            continue;
        }
        let (mut depth, mut in_str, mut escaped) = (0usize, false, false);
        let mut end = None;
        for (j, &b) in bytes.iter().enumerate().skip(i) {
            if in_str {
                match b {
                    _ if escaped => escaped = false,
                    b'\\' => escaped = true,
                    b'"' => in_str = false,
                    _ => {}
                }
                continue;
            }
            match b {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(j);
                        break;
                    }
                }
                _ => {}
            }
        }
        match end {
            Some(j) => {
                out.push(&text[i..=j]);
                i = j + 1;
            }
            None => i += 1,
        }
    }
    out
}

fn find_raw(text: &str) -> Result<Raw, String> {
    let mut first_err = None;
    for c in candidates(text) {
        for o in objects(c) {
            match serde_json::from_str::<Raw>(o) {
                Ok(raw) => return Ok(raw),
                Err(e) => {
                    first_err.get_or_insert_with(|| format!("reply was not a valid proposal: {e}"));
                }
            }
        }
    }
    Err(first_err.unwrap_or_else(|| "reply had no JSON object".into()))
}

fn check(raw: Raw, ctx: &AgentContext) -> Result<Proposal, String> {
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

/// Appended to the prompt when the first reply could not be read.
pub fn retry_prompt(user: &str, why: &str) -> String {
    format!(
        "{user}\n\nYour previous reply could not be used ({why}). Answer again with only the \
JSON object: no reasoning, no prose, no code fence. Start with {{ and end with }}."
    )
}
