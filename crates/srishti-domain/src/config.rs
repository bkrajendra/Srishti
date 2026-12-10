use serde::{Deserialize, Serialize};

/// World-generation and rule parameters. Stored with the world and immutable after creation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldConfig {
    pub name: String,
    pub seed: u64,
    /// Grid width in tiles.
    pub width: u32,
    /// Grid height in tiles.
    pub height: u32,
    /// Edge length of one tile in metres. Presentation and movement scale only.
    pub tile_size_m: f32,
    /// Logical ticks per simulated day. Default: one tick per simulated minute.
    pub ticks_per_day: u32,
    pub humans: u32,
    /// Fraction of starting humans that are female, 0.0..=1.0.
    pub female_ratio: f32,
    pub animals_min: u32,
    pub animals_max: u32,
    /// Maximum number of predators among the starting animals.
    pub predators_max: u32,
    /// Safety ceiling: births are blocked at this many living humans.
    pub max_humans: u32,
    /// Safety ceiling for animals, including migrations.
    pub max_animals: u32,
    pub gestation_days: u32,
    /// Which observer interventions are allowed. Only ever raised, never lowered.
    pub intervention_mode: crate::agent::InterventionMode,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            name: "Valley".into(),
            seed: 42,
            width: 96,
            height: 96,
            tile_size_m: 10.0,
            ticks_per_day: 1440,
            humans: 10,
            female_ratio: 0.5,
            animals_min: 10,
            animals_max: 20,
            predators_max: 2,
            max_humans: 200,
            max_animals: 80,
            gestation_days: 270,
            intervention_mode: crate::agent::InterventionMode::Observer,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    #[error("world must be between 16x16 and 1024x1024 tiles")]
    Size,
    #[error("ticks_per_day must be between 24 and 86400")]
    TicksPerDay,
    #[error("female_ratio must be within 0..=1")]
    FemaleRatio,
    #[error("animals_min must not exceed animals_max")]
    AnimalRange,
    #[error(
        "population limits exceed 5000 entities, or starting counts exceed the configured maximums"
    )]
    Population,
    #[error("gestation_days must be between 30 and 400")]
    Gestation,
    #[error("tile_size_m must be positive")]
    TileSize,
}

impl WorldConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        let size_ok = |v: u32| (16..=1024).contains(&v);
        if !size_ok(self.width) || !size_ok(self.height) {
            return Err(ConfigError::Size);
        }
        if !(24..=86_400).contains(&self.ticks_per_day) {
            return Err(ConfigError::TicksPerDay);
        }
        if !(0.0..=1.0).contains(&self.female_ratio) {
            return Err(ConfigError::FemaleRatio);
        }
        if self.animals_min > self.animals_max {
            return Err(ConfigError::AnimalRange);
        }
        if self.humans > self.max_humans || self.animals_max > self.max_animals {
            return Err(ConfigError::Population);
        }
        if !(30..=400).contains(&self.gestation_days) {
            return Err(ConfigError::Gestation);
        }
        if self.max_humans + self.max_animals > 5000 {
            return Err(ConfigError::Population);
        }
        if self.tile_size_m.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Err(ConfigError::TileSize);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        assert_eq!(WorldConfig::default().validate(), Ok(()));
    }

    #[test]
    fn rejects_bad_ranges() {
        let c = WorldConfig {
            animals_min: 5,
            animals_max: 1,
            ..Default::default()
        };
        assert_eq!(c.validate(), Err(ConfigError::AnimalRange));
        let c = WorldConfig {
            width: 4,
            ..Default::default()
        };
        assert_eq!(c.validate(), Err(ConfigError::Size));
    }
}
