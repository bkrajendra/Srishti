//! Deliberation (tier 2 cognition, spec 7.5 and 14): what the simulation hands to a
//! language model, what it may propose back, and the record of each attempt.
//!
//! The model never acts directly. It proposes a goal; the simulation validates it against
//! the world and either adopts it or records why not. Every attempt is a history event, so
//! a replay never has to call a model again.

use serde::{Deserialize, Serialize};

use crate::entity::EntityId;
use crate::social::GoalKind;

/// Version of [`Proposal`]. Bump when its shape or meaning changes.
pub const PROPOSAL_SCHEMA_VERSION: u32 = 1;
/// Longest explanation kept, in characters.
pub const MAX_EXPLANATION_CHARS: usize = 280;

/// Why a person stops to think. Ordered by urgency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// They were just chosen to lead their settlement and must name its priority.
    Lead,
    /// Someone close died.
    Bereaved,
    /// They made something work for the first time.
    Discovered,
    /// They fell out with someone.
    Quarrel,
    /// Their current goal has run its course.
    Reconsider,
}

/// Someone the person knows, as they see them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonBrief {
    pub id: EntityId,
    pub name: String,
    /// partner, mother, father, child, friend, rival or acquaintance.
    pub relation: String,
    pub age_years: u32,
    /// Tiles away, rounded.
    pub distance: u32,
    pub trust: f32,
    pub affinity: f32,
    pub hungry: bool,
    /// Recipes the person knows that this one does not.
    #[serde(default)]
    pub could_learn: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryBrief {
    pub days_ago: u32,
    pub kind: crate::social::MemoryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Bounded, model-neutral view of one person at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentContext {
    pub name: String,
    pub age_years: u32,
    pub sex: crate::entity::Sex,
    pub day: u64,
    pub is_daylight: bool,
    /// 0 = satisfied, 1 = desperate.
    pub hunger: f32,
    pub thirst: f32,
    pub fatigue: f32,
    pub loneliness: f32,
    pub health: f32,
    pub personality: crate::agent::Personality,
    pub emotions: crate::agent::Emotions,
    pub skills: crate::agent::Skills,
    /// Recipe and how well it is known.
    pub knowledge: Vec<(String, crate::agent::KnowledgeState)>,
    pub food_carried: u32,
    pub roles: Vec<crate::social::Role>,
    pub reputation: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<crate::social::Goal>,
    pub memories: Vec<MemoryBrief>,
    pub people: Vec<PersonBrief>,
    pub children: u32,
    pub shelter_nearby: bool,
    /// Goals the simulation will accept now. For a leader choosing a priority, the
    /// priorities open to the settlement.
    pub allowed_goals: Vec<GoalKind>,
    /// The settlement they lead, when they are choosing its priority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads: Option<SettlementBrief>,
}

/// The settlement a leader is thinking for, as its residents' circumstances show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettlementBrief {
    pub name: String,
    pub residents: u32,
    /// Places to sleep under its roofs.
    pub beds: u32,
    pub stored_food: u32,
    /// Quarrels among residents over the last 30 days.
    pub quarrels: u32,
    /// Buildings started nearby and not yet finished.
    pub unfinished: u32,
    /// Residents who could learn a recipe someone else there knows.
    pub could_learn: u32,
}

/// Priorities a leader may set for a settlement: each maps to work that helps everyone.
pub const PRIORITIES: [GoalKind; 4] = [
    GoalKind::ProvideFamily,
    GoalKind::BuildShelter,
    GoalKind::TeachOthers,
    GoalKind::MasterCraft,
];

/// A person the simulation wants a model to think for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliberationRequest {
    pub entity: EntityId,
    pub tick: u64,
    pub trigger: Trigger,
    /// Assigned model id, or None for the world default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub context: AgentContext,
}

/// What a model may propose. Validated by the simulation before anything changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub goal: GoalKind,
    /// A person the goal is about (whom to teach, comfort or provide for).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    /// In the person's own words, why.
    pub explanation: String,
}

/// The finished attempt, returned to the simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliberationOutcome {
    pub entity: EntityId,
    pub trigger: Trigger,
    /// Registry id of the model that answered.
    pub model: String,
    pub prompt_version: u32,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub latency_ms: u32,
    /// The proposal, or why none could be obtained (timeout, provider error, bad JSON).
    pub result: Result<Proposal, String>,
}

/// The last thing a person deliberated, kept for inspection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thought {
    pub tick: u64,
    pub trigger: Trigger,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<GoalKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    pub accepted: bool,
    /// The explanation, or why it was rejected or failed.
    pub text: String,
}

/// Trim, strip control characters and cap the length of model text before it is stored.
pub fn clean_text(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match s.char_indices().nth(MAX_EXPLANATION_CHARS) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_bounds_and_strips() {
        assert_eq!(clean_text("  a\n\tb\u{7}c  "), "a b c");
        let long = "x".repeat(400);
        let c = clean_text(&long);
        assert_eq!(c.chars().count(), MAX_EXPLANATION_CHARS + 1);
    }

    #[test]
    fn proposal_rejects_unknown_fields() {
        let ok: Proposal =
            serde_json::from_str(r#"{"goal":"teach_others","target":7,"explanation":"x"}"#)
                .unwrap();
        assert_eq!(ok.goal, GoalKind::TeachOthers);
        assert!(
            serde_json::from_str::<Proposal>(r#"{"goal":"explore","explanation":"x","act":1}"#)
                .is_err()
        );
    }
}
