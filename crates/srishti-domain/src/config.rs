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
    /// When and how settlements choose leaders (M4b).
    pub governance: GovernanceConfig,
    /// People call out warnings and pass on what they know (M5c). Off only for comparison
    /// runs.
    pub speech: bool,
    /// People run to drive off a wolf going for someone (M5f). Off only for comparison runs.
    pub defence: bool,
    /// Crafts can be marked into records and learned from them (M5h). Off only for
    /// comparison runs.
    pub records: bool,
}

/// Thresholds for leadership (spec 14.1). Leadership is never scripted: these only say how
/// much pressure and support it takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GovernanceConfig {
    /// Residents a settlement needs before anyone proposes a leader.
    pub min_residents: u32,
    /// Coordination pressure (0..=1) at which someone proposes a leader.
    pub pressure_threshold: f32,
    /// Days between the proposal and the vote.
    pub campaign_days: u32,
    /// Days to wait after a proposal or an office ends before the next proposal.
    pub cooldown_days: u32,
    /// Length of a term.
    pub term_days: u32,
    /// Mean trust below which the leader loses support...
    pub acceptance_floor: f32,
    /// ...if it stays there this many days.
    pub acceptance_grace_days: u32,
    /// Residents who trust the leader at least this much lean towards the priority.
    pub follow_trust: f32,
}

impl Default for GovernanceConfig {
    fn default() -> Self {
        Self {
            min_residents: 8,
            pressure_threshold: 0.35,
            campaign_days: 3,
            cooldown_days: 60,
            term_days: 730,
            acceptance_floor: 0.3,
            acceptance_grace_days: 10,
            follow_trust: 0.45,
        }
    }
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
            governance: GovernanceConfig::default(),
            speech: true,
            defence: true,
            records: true,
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
    #[error(
        "governance: min_residents >= 2, pressure and trust within 0..=1, campaign 1..=30, term 30..=3650 days"
    )]
    Governance,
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
        let g = &self.governance;
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        if g.min_residents < 2
            || !unit(g.pressure_threshold)
            || !unit(g.acceptance_floor)
            || !unit(g.follow_trust)
            || !(1..=30).contains(&g.campaign_days)
            || !(30..=3650).contains(&g.term_days)
            || g.cooldown_days > 3650
            || g.acceptance_grace_days > 365
        {
            return Err(ConfigError::Governance);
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
