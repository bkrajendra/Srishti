//! Recipes are data (`data/recipes.json`), versioned with `SIM_VERSION`. The engine decides
//! outcomes; agents only choose what to try.

use std::collections::BTreeMap;

use serde::Deserialize;
use srishti_domain::{Condition, ResourceKind, Skill};

#[derive(Debug, Clone, Deserialize)]
pub struct StructureSpec {
    pub materials: BTreeMap<ResourceKind, u32>,
    pub work_hours: f32,
    /// People it shelters.
    #[serde(default)]
    pub capacity: u32,
    /// Units of food it can hold for everyone.
    #[serde(default)]
    pub store: u32,
    /// A planted field: once finished it grows a crop instead of sheltering anyone.
    #[serde(default)]
    pub field: bool,
    /// A pen: how many tame animals it keeps.
    #[serde(default)]
    pub pen: u32,
    /// A production area: crafts of this skill done beside it go faster, succeed more
    /// often and are watched from further away (M5b).
    #[serde(default)]
    pub workshop: Option<Skill>,
    /// A home's own food store, for the household that sleeps there (M5b).
    #[serde(default)]
    pub pantry: u32,
    /// A palisade: wolves do not go for anyone within this many tiles of it (M5f).
    #[serde(default)]
    pub guard: f32,
    /// A records building (M5h): crafts can be marked into it and learned from it.
    #[serde(default)]
    pub records: bool,
}

impl StructureSpec {
    /// What a repair takes: the building's main material (the largest amount; on a tie,
    /// the first in resource order). One unit restores some condition.
    pub fn repair_material(&self) -> Option<ResourceKind> {
        let mut best: Option<(ResourceKind, u32)> = None;
        for (k, n) in &self.materials {
            if best.is_none_or(|(_, m)| *n > m) {
                best = Some((*k, *n));
            }
        }
        best.map(|(k, _)| k)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub skill: Skill,
    /// For crafts, what is consumed. For structures, holding these makes a person wonder
    /// whether they could build one.
    pub inputs: BTreeMap<ResourceKind, u32>,
    #[serde(default)]
    pub output: BTreeMap<ResourceKind, u32>,
    #[serde(default)]
    pub work_minutes: u32,
    pub base_success: f32,
    /// Hidden from agents until they succeed or are taught.
    #[serde(default)]
    pub conditions: Vec<Condition>,
    /// Recipes a person must have proven before this one occurs to them.
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub structure: Option<StructureSpec>,
    /// A special observation that sparks the idea, instead of holding the inputs
    /// (`regrowth`: foraging a bush that is growing back).
    #[serde(default)]
    pub idea: Option<String>,
    /// Scales how readily holding the inputs makes someone wonder about it: below 1 for
    /// ideas that should take years to occur to anyone (M5b chains).
    #[serde(default = "one")]
    pub wonder: f32,
}

fn one() -> f32 {
    1.0
}

impl Recipe {
    /// Chance that one attempt works: zero when a condition is unmet, otherwise base plus skill.
    pub fn success_chance(&self, skill: f32, conditions_met: bool) -> f32 {
        if conditions_met {
            (self.base_success + 0.5 * skill).min(0.95)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct Book(pub Vec<Recipe>);

impl Book {
    pub fn load() -> Self {
        let recipes: Vec<Recipe> = serde_json::from_str(include_str!("../data/recipes.json"))
            .expect("recipes.json is valid");
        Self(recipes)
    }

    pub fn get(&self, id: &str) -> Option<&Recipe> {
        self.0.iter().find(|r| r.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_load_and_reference_each_other() {
        let b = Book::load();
        assert!(b.0.len() >= 4);
        for r in &b.0 {
            for req in &r.requires {
                assert!(b.get(req).is_some(), "{} requires unknown {req}", r.id);
            }
            assert!(
                r.structure.is_some() || !r.output.is_empty(),
                "{} makes nothing",
                r.id
            );
        }
        let brick = b.get("brick").unwrap();
        assert_eq!(brick.success_chance(1.0, false), 0.0);
        assert!(brick.success_chance(0.0, true) > 0.0);
    }
}
