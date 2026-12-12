//! State of living agents. Values are 0..=1 unless noted. For needs, 0 is satisfied and 1 is
//! critical. Every group is plain data so it can be snapshotted, inspected and versioned.

use std::collections::{BTreeMap, BTreeSet};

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
            ResourceKind::Brick => 2,
            ResourceKind::StoneTool | ResourceKind::Cord | ResourceKind::DiggingStick => 1,
            ResourceKind::StoneAxe | ResourceKind::Pot => 2,
            ResourceKind::Ore => 3,
            ResourceKind::Copper | ResourceKind::CopperAxe | ResourceKind::Wheel => 2,
            ResourceKind::Cart => 6,
            ResourceKind::TallyStick => 1,
        }
    }

    /// Weight carried. One of each tool hangs at the belt and does not take up room; spares
    /// do.
    pub fn load(&self) -> u32 {
        self.items
            .iter()
            .map(|(k, n)| {
                let packed = if k.is_tool() { n.saturating_sub(1) } else { *n };
                Self::weight(*k) * packed
            })
            .sum()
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
    // Zero counters are left out of snapshots (M6a): ties are the bulk of a large world.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub interactions: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub last_tick: u64,
    /// Times the other person helped the owner (fed, taught, worked or hunted alongside).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub help_received: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub help_given: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub quarrels: u32,
}

fn is_zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl Tie {
    pub fn new(tick: u64) -> Self {
        Self {
            affinity: 0.0,
            trust: 0.3,
            interactions: 0,
            last_tick: tick,
            help_received: 0,
            help_given: 0,
            quarrels: 0,
        }
    }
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
    /// Collect a material (wood, stone, clay, fibre).
    Gather,
    /// Work a recipe at the current spot.
    Craft,
    /// Deliver materials to, or work on, a building site.
    Build,
    /// Put surplus food into a shared store.
    Store,
    /// Take food from a shared store.
    Fetch,
    /// Weed and water a planted field.
    Tend,
    /// Pick a ripe field.
    Harvest,
    /// Feed a young animal by hand, so it gets used to people.
    Tame,
    /// Take materials from a ruin (M5b).
    Salvage,
    /// Attending a mourning or rite (M5d).
    Ritual,
    /// Sitting with someone who is ill (M5d).
    Care,
    /// Running at a wolf that is going for someone, to drive it off (M5f).
    Defend,
    /// Trying two materials together to see what comes of it (M5h).
    Experiment,
    /// Marking a craft into a settlement's records (M5h).
    Record,
    /// Learning a craft from a settlement's records (M5h).
    Study,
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
    /// Recipe being worked, for crafting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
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
    /// Warnings called out about a predator (M5c).
    #[serde(default)]
    pub warnings: u32,
    /// Places passed on to someone else (M5c).
    #[serde(default)]
    pub told: u32,
    /// Exchanges made, and food received in them (M5e).
    #[serde(default)]
    pub trades: u32,
    #[serde(default)]
    pub food_by_trade: u32,
    /// Fights they were in, and wolves they helped drive off (M5f).
    #[serde(default)]
    pub fights: u32,
    #[serde(default)]
    pub defended: u32,
    /// Deliberate experiments with materials, ideas found by them, crafts written into
    /// records and learned from them (M5h).
    #[serde(default)]
    pub experiments: u32,
    #[serde(default)]
    pub insights: u32,
    #[serde(default)]
    pub recorded: u32,
    #[serde(default)]
    pub studied: u32,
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
    #[serde(default)]
    pub skills: Skills,
    /// What this person knows about each recipe, by recipe id.
    #[serde(default)]
    pub knowledge: BTreeMap<String, Knowledge>,
    pub genome: Genome,
    pub personality: Personality,
    pub needs: Needs,
    pub vitals: Vitals,
    pub emotions: Emotions,
    pub inventory: Inventory,
    pub relations: Relations,
    pub activity: Activity,
    pub life: Life,
    #[serde(default)]
    pub memory: Vec<crate::social::MemoryItem>,
    #[serde(default)]
    pub social: crate::social::SocialState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalState {
    pub needs: Needs,
    pub vitals: Vitals,
    pub activity: Activity,
    pub life: Life,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mother: Option<EntityId>,
    /// How used to people this animal is, once someone has fed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tame: Option<Tameness>,
}

/// A herbivore that people have fed (M5a). Fed often enough it stops fearing people, follows
/// whoever feeds it, and can be kept in a pen.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Tameness {
    /// 0..=1. Above 0.3 it no longer flees people; at 1 it is tame.
    pub level: f32,
    /// Who last fed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper: Option<EntityId>,
    /// The pen it lives in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pen: Option<EntityId>,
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
    /// Killed by another person (M5f).
    Violence,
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
    /// Deity mode (M5i): a dream, if they are asleep, or a vision sent to one person. They
    /// may believe it or dismiss it; nothing happens to the world but what they then do.
    Message {
        entity: EntityId,
        revelation: Revelation,
    },
    /// Deity mode (M5i): a sign in the sky while a drought or a time of plenty is under way.
    /// Everyone awake sees it; each reads it, or not, in their own way.
    Omen,
}

/// What a dream or vision tells someone (M5i). Messages, never miracles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Revelation {
    /// Urges them to a goal. Believed, it must still be a goal open to them, checked as a
    /// deliberation's would be.
    Goal {
        goal: crate::social::GoalKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<EntityId>,
    },
    /// Explains a hardship: the seed of a belief, or strength for one already held.
    Belief { cause: crate::social::Cause },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionMode {
    /// Pure experiment: no interventions.
    #[default]
    Observer,
    /// Environmental acts only.
    Nature,
    /// Environmental acts, and messages to people: dreams, visions and omens (M5i).
    Deity,
}

/// Proficiency from practice, 0..=1. Never set directly by cognition.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Skills {
    pub toolmaking: f32,
    pub brickmaking: f32,
    pub building: f32,
    #[serde(default)]
    pub farming: f32,
    #[serde(default)]
    pub metalwork: f32,
}

impl Skills {
    pub fn get(&self, skill: Skill) -> f32 {
        match skill {
            Skill::Toolmaking => self.toolmaking,
            Skill::Brickmaking => self.brickmaking,
            Skill::Building => self.building,
            Skill::Farming => self.farming,
            Skill::Metalwork => self.metalwork,
        }
    }

    pub fn get_mut(&mut self, skill: Skill) -> &mut f32 {
        match skill {
            Skill::Toolmaking => &mut self.toolmaking,
            Skill::Brickmaking => &mut self.brickmaking,
            Skill::Building => &mut self.building,
            Skill::Farming => &mut self.farming,
            Skill::Metalwork => &mut self.metalwork,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Toolmaking,
    Brickmaking,
    Building,
    Farming,
    /// Smelting and working copper (M5h).
    Metalwork,
}

/// Circumstances a recipe needs to succeed. Hidden until the person has succeeded or been taught.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// Water within a few tiles, to wet the material.
    NearWater,
    /// Done in daylight (for example sun drying).
    Daylight,
    /// Holding a stone tool (or an axe).
    Tool,
    /// Beside a finished kiln, for firing.
    AtKiln,
}

/// Evidence-based knowledge states (spec 8.2), in increasing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeState {
    /// Has the materials in hand, or saw someone do it, and wonders if it works.
    Hypothesised,
    /// Was taught the method but has not succeeded yet.
    Taught,
    /// Succeeded at least once.
    Discovered,
    /// Succeeded three times.
    Reproduced,
    /// Ten successes and proficiency of at least 0.7.
    Mastered,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Knowledge {
    pub state: KnowledgeState,
    pub attempts: u32,
    pub successes: u32,
    /// Conditions this person believes matter. May be incomplete after poor teaching.
    #[serde(default)]
    pub conditions: Vec<Condition>,
    pub since_tick: u64,
    /// Who taught it, if anyone; credited when the learner first succeeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taught_by: Option<EntityId>,
}

impl Knowledge {
    pub fn new(state: KnowledgeState, tick: u64) -> Self {
        Self {
            state,
            attempts: 0,
            successes: 0,
            conditions: Vec::new(),
            since_tick: tick,
            taught_by: None,
        }
    }

    /// True once the person has succeeded with their own hands.
    pub fn proven(&self) -> bool {
        self.state >= KnowledgeState::Discovered
    }
}

/// A building site or finished building. Materials must be delivered before work counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructureState {
    /// Recipe id, for example `lean_to`.
    pub kind: String,
    pub needed: BTreeMap<ResourceKind, u32>,
    pub delivered: BTreeMap<ResourceKind, u32>,
    /// Work done, 0..=1.
    pub progress: f32,
    /// Physical condition, 0..=1. Decay and maintenance arrive later.
    pub condition: f32,
    /// People it can shelter.
    pub capacity: u32,
    pub complete: bool,
    pub founder: EntityId,
    /// Everyone who delivered or worked, in order of first contribution.
    #[serde(default)]
    pub builders: Vec<EntityId>,
    /// Shared store: what it holds and how many units fit. Zero capacity for shelters.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stock: BTreeMap<ResourceKind, u32>,
    #[serde(default)]
    pub store_capacity: u32,
    /// A planted field's crop, once the field is finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    /// Animals a pen holds; zero for everything else.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pen_capacity: u32,
    /// A store's ledger: food each person has put in and taken out (M5e). Written as
    /// `[id, units]` pairs: a structure sits inside an internally tagged enum, where JSON
    /// object keys cannot be read back as numbers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "id_pairs")]
    pub given: BTreeMap<EntityId, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "id_pairs")]
    pub taken: BTreeMap<EntityId, u32>,
    /// Crafts marked into a records building (M5h), by recipe id. Anyone who comes to read
    /// them learns the method as it was written, conditions and all.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub records: BTreeSet<String>,
}

mod id_pairs {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::entity::EntityId;

    pub fn serialize<S: Serializer>(m: &BTreeMap<EntityId, u32>, s: S) -> Result<S::Ok, S::Error> {
        m.iter().collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<EntityId, u32>, D::Error> {
        Ok(Vec::<(EntityId, u32)>::deserialize(d)?
            .into_iter()
            .collect())
    }
}

/// What grows in a planted field (M5a).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    /// 0..=1 towards ripeness.
    pub growth: f32,
    /// Berries still to pick once ripe; zero while growing.
    pub ripe: u32,
    pub planted_tick: u64,
    /// Last time someone weeded and watered it.
    pub tended_tick: u64,
    pub harvests: u32,
}

impl Crop {
    pub fn sown(tick: u64) -> Self {
        Self {
            growth: 0.0,
            ripe: 0,
            planted_tick: tick,
            tended_tick: tick,
            harvests: 0,
        }
    }
}

impl StructureState {
    /// Food units held in a store.
    pub fn stored_food(&self) -> u32 {
        self.stock
            .iter()
            .filter(|(k, _)| k.is_food())
            .map(|(_, n)| *n)
            .sum()
    }

    pub fn missing(&self, kind: ResourceKind) -> u32 {
        self.needed
            .get(&kind)
            .copied()
            .unwrap_or(0)
            .saturating_sub(self.delivered.get(&kind).copied().unwrap_or(0))
    }

    pub fn materials_complete(&self) -> bool {
        self.needed.keys().all(|k| self.missing(*k) == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_ledger_survives_json_inside_a_body() {
        let mut st = StructureState {
            kind: "store_pit".into(),
            needed: BTreeMap::new(),
            delivered: BTreeMap::new(),
            progress: 1.0,
            condition: 1.0,
            capacity: 0,
            complete: true,
            founder: EntityId(1),
            builders: vec![],
            stock: BTreeMap::new(),
            store_capacity: 10,
            crop: None,
            pen_capacity: 0,
            given: BTreeMap::new(),
            taken: BTreeMap::new(),
            records: BTreeSet::new(),
        };
        st.given.insert(EntityId(216), 4);
        st.taken.insert(EntityId(7), 2);
        let body = crate::entity::Body::Structure(Box::new(st));
        let json = serde_json::to_string(&body).unwrap();
        let back: crate::entity::Body = serde_json::from_str(&json).unwrap();
        assert_eq!(back, body);
    }
}
