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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

    /// Movement speed in tiles per tick.
    pub fn speed(self) -> f32 {
        match self {
            Species::Deer => 0.6,
            Species::Rabbit => 0.5,
            Species::Boar => 0.4,
            Species::Wolf => 0.7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Water,
    Berries,
    Wood,
    Stone,
    Clay,
    Fibre,
}

impl ResourceKind {
    /// Edible by herbivores (and later, by humans).
    pub fn is_forage(self) -> bool {
        matches!(self, ResourceKind::Berries | ResourceKind::Fibre)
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
}

/// Persisted representation of a single entity. Optional parts mirror optional ECS components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityRecord {
    pub id: EntityId,
    pub position: Position,
    pub body: Body,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locomotion: Option<Locomotion>,
}

/// Movement state of a mobile entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Locomotion {
    /// Tiles per tick.
    pub speed: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Position>,
    /// Ticks to remain idle before choosing a new target.
    pub idle_ticks: u32,
}
