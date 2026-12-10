//! State of living agents. Values are 0..=1 unless noted. For needs, 0 is satisfied and 1 is
//! critical. Every group is plain data so it can be snapshotted, inspected and versioned.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::entity::{EntityId, ResourceKind};

/// Simplified heritable traits. A child gets the parents' mean plus a small mutation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub strength: f32,
    pub endurance: f32,
    pub longevity: f32,
    pub fertility: f32,
    pub curiosity: f32,
    pub courage: f32,
    pub empathy: f32,
    pub aggression: f32,
    pub patience: f32,
    pub sociability: f32,
}

impl Genome {
    pub const LEN: usize = 10;

    pub fn to_array(self) -> [f32; Self::LEN] {
        [
            self.strength,
            self.endurance,
            self.longevity,
            self.fertility,
            self.curiosity,
            self.courage,
            self.empathy,
            self.aggression,
            self.patience,
            self.sociability,
        ]
    }

    pub fn from_array(a: [f32; Self::LEN]) -> Self {
        let c = |v: f32| v.clamp(0.0, 1.0);
        Self {
            strength: c(a[0]),
            endurance: c(a[1]),
            longevity: c(a[2]),
            fertility: c(a[3]),
            curiosity: c(a[4]),
            courage: c(a[5]),
            empathy: c(a[6]),
            aggression: c(a[7]),
            patience: c(a[8]),
            sociability: c(a[9]),
        }
    }
}

/// Behavioural tendencies. Start from the genome and drift with experience.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Personality {
    pub curiosity: f32,
    pub courage: f32,
    pub empathy: f32,
    pub aggression: f32,
    pub patience: f32,
    pub sociability: f32,
}

impl From<&Genome> for Personality {
    fn from(g: &Genome) -> Self {
        Self {
            curiosity: g.curiosity,
            courage: g.courage,
            empathy: g.empathy,
            aggression: g.aggression,
            patience: g.patience,
            sociability: g.sociability,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Needs {
    pub hunger: f32,
    pub thirst: f32,
    pub fatigue: f32,
    /// Loneliness; rises without company.
    pub social: f32,
    /// Perceived danger from nearby threats.
    pub safety: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vitals {
    pub health: f32,
    /// Severity of current illness, 0 when well.
    pub illness: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 1.0,
            illness: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Emotions {
    pub fear: f32,
    pub joy: f32,
    pub sadness: f32,
    pub anger: f32,
    pub curiosity: f32,
    pub affection: f32,
    pub trust: f32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Inventory {
    pub items: BTreeMap<ResourceKind, u32>,
}

impl Inventory {
    /// Carry weight per unit.
    pub fn weight(kind: ResourceKind) -> u32 {
        match kind {
            ResourceKind::Berries | ResourceKind::Fibre => 1,
            ResourceKind::Meat | ResourceKind::Clay => 2,
            ResourceKind::Wood | ResourceKind::Stone => 3,
            ResourceKind::Water => 1,
        }
    }

    pub fn load(&self) -> u32 {
        self.items.iter().map(|(k, n)| Self::weight(*k) * n).sum()
    }

    pub fn count(&self, kind: ResourceKind) -> u32 {
        self.items.get(&kind).copied().unwrap_or(0)
    }

    /// Add up to `n` units within `capacity`; returns how many were added.
    pub fn add(&mut self, kind: ResourceKind, n: u32, capacity: u32) -> u32 {
        let room = capacity.saturating_sub(self.load()) / Self::weight(kind);
        let added = n.min(room);
        if added > 0 {
            *self.items.entry(kind).or_default() += added;
        }
        added
    }

    pub fn take(&mut self, kind: ResourceKind, n: u32) -> u32 {
        let have = self.count(kind);
        let taken = n.min(have);
        if taken == have {
            self.items.remove(&kind);
        } else {
            self.items.insert(kind, have - taken);
        }
        taken
    }

    pub fn food(&self) -> Option<ResourceKind> {
        [ResourceKind::Meat, ResourceKind::Berries]
            .into_iter()
            .find(|k| self.count(*k) > 0)
    }
}

/// Directed relationship from the owner to another individual.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    /// -1 (hostile) ..= 1 (devoted).
    pub affinity: f32,
    pub trust: f32,
    pub interactions: u32,
    pub last_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Relations {
    pub mother: Option<EntityId>,
    pub father: Option<EntityId>,
    pub partner: Option<EntityId>,
    pub children: Vec<EntityId>,
    pub ties: BTreeMap<EntityId, Tie>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    #[default]
    Idle,
    Wander,
    Drink,
    Forage,
    Eat,
    Sleep,
    Flee,
    Socialise,
    Hunt,
    Feed,
    Court,
    Follow,
    Graze,
}

/// What the agent is doing now and why. `reason` is a short, human-readable explanation.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Activity {
    pub kind: ActivityKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    pub since_tick: u64,
    /// Ticks of work remaining once at the target.
    pub timer: u32,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pregnancy {
    pub father: EntityId,
    pub due_tick: u64,
    /// Fixed at conception so the birth does not depend on the father still being alive.
    pub child_genome: Genome,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LifeStats {
    pub meals: u32,
    pub gathered: u32,
    pub hunts: u32,
    pub kills: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Life {
    /// Age in days at which this individual dies of old age.
    pub lifespan_days: u32,
    pub generation: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pregnancy: Option<Pregnancy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_birth_tick: Option<u64>,
    #[serde(default)]
    pub stats: LifeStats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HumanState {
    pub genome: Genome,
    pub personality: Personality,
    pub needs: Needs,
    pub vitals: Vitals,
    pub emotions: Emotions,
    pub inventory: Inventory,
    pub relations: Relations,
    pub activity: Activity,
    pub life: Life,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalState {
    pub needs: Needs,
    pub vitals: Vitals,
    pub activity: Activity,
    pub life: Life,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mother: Option<EntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeathCause {
    OldAge,
    Starvation,
    Dehydration,
    Illness,
    Predation,
    Hunted,
    Injury,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifeStage {
    Infant,
    Child,
    Adolescent,
    Adult,
    Elder,
}

impl LifeStage {
    pub fn human(age_years: f32) -> Self {
        match age_years {
            a if a < 3.0 => LifeStage::Infant,
            a if a < 12.0 => LifeStage::Child,
            a if a < 16.0 => LifeStage::Adolescent,
            a if a < 55.0 => LifeStage::Adult,
            _ => LifeStage::Elder,
        }
    }

    pub fn is_independent(self) -> bool {
        matches!(
            self,
            LifeStage::Adolescent | LifeStage::Adult | LifeStage::Elder
        )
    }
}

/// Observer acts permitted in `nature` mode and above. Always recorded in history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Intervention {
    /// Renewable resources regrow at 20 % for the given number of days.
    Drought { days: u32 },
    /// Renewable resources regrow at 300 % for the given number of days.
    Bounty { days: u32 },
    /// A new resource node appears on a walkable tile (or shoreline for water).
    SpawnResource { kind: ResourceKind, x: f32, y: f32 },
    /// A small herd migrates into the valley near the given point.
    SpawnAnimals {
        species: crate::Species,
        count: u32,
        x: f32,
        y: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionMode {
    /// Pure experiment: no interventions.
    #[default]
    Observer,
    /// Environmental acts only.
    Nature,
    /// Reserved: influence on agents (dreams, visions). Not implemented yet.
    Deity,
}
