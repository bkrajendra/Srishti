use serde::{Deserialize, Serialize};

/// Stable, world-unique entity identifier. Never reused, survives save/restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub u64);

impl std::fmt::Display for EntityId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Continuous position in tile units. (0,0) is the north-west corner of tile (0,0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl Position {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Position) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    pub fn tile(self) -> (i64, i64) {
        (self.x.floor() as i64, self.y.floor() as i64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Female,
    Male,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    Deer,
    Rabbit,
    Boar,
    Wolf,
}

impl Species {
    pub fn is_predator(self) -> bool {
        matches!(self, Species::Wolf)
    }

    pub fn is_herbivore(self) -> bool {
        matches!(self, Species::Deer | Species::Rabbit | Species::Boar)
    }

    /// Movement speed in tiles per simulated minute.
    pub fn speed(self) -> f32 {
        match self {
            Species::Deer => 1.2,
            Species::Rabbit => 1.0,
            Species::Boar => 0.8,
            Species::Wolf => 1.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Water,
    Berries,
    Wood,
    Stone,
    Clay,
    Fibre,
    /// From hunting. Spoils over a few days.
    Meat,
    /// Crafted: sun-dried clay brick.
    Brick,
    /// Crafted: knapped stone tool. Improves gathering and hunting.
    StoneTool,
    /// Crafted: twisted fibre cord, for binding tools.
    Cord,
    /// Crafted: stone head bound to a haft with cord. Fells wood and speeds building.
    StoneAxe,
    /// Crafted: fire-hardened stick. Speeds field work and digging clay.
    DiggingStick,
    /// Crafted at a kiln: a fired clay pot. Kept in a store, it holds more and slows spoiling.
    Pot,
    /// Green-streaked rock from a few hillside deposits (M5h). Smelted in a kiln.
    Ore,
    /// Smelted copper (M5h).
    Copper,
    /// Copper head on a haft: fells wood and speeds building like a stone axe, and lasts longer.
    CopperAxe,
    /// A solid wooden wheel (M5h).
    Wheel,
    /// A two-wheeled cart: pulled along, it lets one person haul much more.
    Cart,
    /// A notched stick for counting (M5h). Needed to keep records.
    TallyStick,
}

impl ResourceKind {
    /// Edible by herbivores (and later, by humans).
    pub fn is_forage(self) -> bool {
        matches!(self, ResourceKind::Berries | ResourceKind::Fibre)
    }

    /// Edible by humans.
    pub fn is_food(self) -> bool {
        matches!(self, ResourceKind::Berries | ResourceKind::Meat)
    }

    /// A tool that wears out with use.
    pub fn is_tool(self) -> bool {
        matches!(
            self,
            ResourceKind::StoneTool
                | ResourceKind::StoneAxe
                | ResourceKind::DiggingStick
                | ResourceKind::CopperAxe
                | ResourceKind::Cart
                | ResourceKind::TallyStick
        )
    }
}

/// The species- or kind-specific part of an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    Human {
        name: String,
        sex: Sex,
        /// Logical tick of birth. Negative for founders born before the world began.
        birth_tick: i64,
    },
    Animal {
        species: Species,
        sex: Sex,
        birth_tick: i64,
    },
    Resource {
        kind: ResourceKind,
        quantity: f32,
        capacity: f32,
        /// Units regained per simulated day. Zero for finite deposits.
        regen_per_day: f32,
        depleted: bool,
    },
    /// A building site or finished building. Boxed: with its stock and ledgers it is much
    /// larger than the other bodies.
    Structure(Box<crate::agent::StructureState>),
}

/// Persisted representation of a single entity. Optional parts mirror optional ECS components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityRecord {
    pub id: EntityId,
    pub position: Position,
    pub body: Body,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locomotion: Option<Locomotion>,
    /// Present for humans (schema v2+).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human: Option<Box<crate::agent::HumanState>>,
    /// Present for animals (schema v2+).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animal: Option<Box<crate::agent::AnimalState>>,
}

/// Movement state of a mobile entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Locomotion {
    /// Tiles per simulated minute.
    pub speed: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Position>,
    /// Ticks to remain idle before choosing a new target.
    pub idle_ticks: u32,
    /// Planned waypoints towards `target`, nearest first. Empty means walk straight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Position>,
}
