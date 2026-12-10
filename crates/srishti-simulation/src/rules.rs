//! Tunable rule constants. Rates are per simulated day and converted per tick with
//! [`crate::components::Clock::per_tick`]. Kept in one place so balancing is reviewable.

use srishti_domain::{ResourceKind, Species};

pub const REACH: f32 = 1.5;
pub const HUMAN_PERCEPTION: f32 = 14.0;

// Human needs.
pub const THIRST_PER_DAY: f32 = 1.2;
pub const HUNGER_PER_DAY: f32 = 0.6;
pub const FATIGUE_PER_DAY: f32 = 1.4;
pub const SLEEP_RECOVERY_PER_DAY: f32 = 3.0;
pub const SOCIAL_PER_DAY: f32 = 0.4;

// Health.
pub const DEHYDRATION_DAMAGE_PER_DAY: f32 = 0.6;
pub const STARVATION_DAMAGE_PER_DAY: f32 = 0.25;
pub const ILLNESS_DAMAGE_PER_DAY: f32 = 0.12;
pub const HEALING_PER_DAY: f32 = 0.08;
pub const ILLNESS_DAILY_CHANCE: f64 = 0.004;

// Shelter.
pub const SHELTER_SLEEP_BONUS: f32 = 1.5;
pub const SHELTER_ILLNESS_FACTOR: f64 = 0.5;
/// Buildings weather to nothing in this many days without repair.
pub const STRUCTURE_LIFETIME_DAYS: f32 = 730.0;
/// Below this condition a building wants repair (one wood restores 0.3).
pub const REPAIR_BELOW: f32 = 0.7;
/// Below this condition a building no longer shelters.
pub const SHELTER_MIN_CONDITION: f32 = 0.3;
/// Chance a stone tool breaks each time it is used.
pub const TOOL_BREAK_CHANCE: f64 = 0.03;

// Carrying (weight units).
pub const ADULT_CAPACITY: u32 = 16;
pub const CHILD_CAPACITY: u32 = 5;
/// Most food units a person keeps on hand.
pub const FOOD_STOCK: u32 = 8;
/// Food units a person keeps when filling a shared store.
pub const STORE_KEEP: u32 = 2;
/// Food units taken from a shared store at once.
pub const FETCH_UNITS: u32 = 4;
/// How far people go to a shared store.
pub const STORE_RANGE: f32 = 25.0;
/// Share of stored berries and meat that spoils each day.
pub const STORE_SPOIL_BERRIES: f32 = 0.03;
pub const STORE_SPOIL_MEAT: f32 = 0.08;

// Lifecycle (years).
pub const ADULT_AGE: f32 = 16.0;
pub const FERTILE_FEMALE: (f32, f32) = (16.0, 45.0);
pub const FERTILE_MALE: (f32, f32) = (16.0, 65.0);
pub const BIRTH_SPACING_DAYS: f32 = 730.0;
pub const GENE_MUTATION: f32 = 0.05;

/// How much hunger one unit of food removes.
pub fn food_value(kind: ResourceKind) -> f32 {
    match kind {
        ResourceKind::Meat => 0.5,
        ResourceKind::Berries => 0.25,
        _ => 0.0,
    }
}

pub struct SpeciesRules {
    pub lifespan_years: f32,
    pub maturity_years: f32,
    pub birth_interval_days: f32,
    pub litter: u32,
    /// Meat yielded to a successful hunter.
    pub meat: u32,
    /// Chance a single hunting attempt by a human succeeds before skill modifiers.
    pub hunt_difficulty: f32,
    pub sleeps_at_night: bool,
    pub hunger_per_day: f32,
}

pub fn species(s: Species) -> SpeciesRules {
    match s {
        Species::Deer => SpeciesRules {
            lifespan_years: 12.0,
            maturity_years: 1.5,
            birth_interval_days: 300.0,
            litter: 1,
            meat: 5,
            hunt_difficulty: 0.0,
            sleeps_at_night: true,
            hunger_per_day: 0.5,
        },
        Species::Rabbit => SpeciesRules {
            lifespan_years: 4.0,
            maturity_years: 0.5,
            birth_interval_days: 60.0,
            litter: 4,
            meat: 1,
            hunt_difficulty: 0.15,
            sleeps_at_night: true,
            hunger_per_day: 0.6,
        },
        Species::Boar => SpeciesRules {
            lifespan_years: 10.0,
            maturity_years: 1.5,
            birth_interval_days: 300.0,
            litter: 3,
            meat: 5,
            hunt_difficulty: 0.15,
            sleeps_at_night: true,
            hunger_per_day: 0.5,
        },
        Species::Wolf => SpeciesRules {
            lifespan_years: 10.0,
            maturity_years: 2.0,
            birth_interval_days: 365.0,
            litter: 2,
            meat: 3,
            hunt_difficulty: 0.25,
            sleeps_at_night: false,
            hunger_per_day: 0.015,
        },
    }
}

/// How fast plants regrow in each season, against the yearly average.
pub fn plant_growth(season: srishti_domain::Season) -> f32 {
    use srishti_domain::Season::*;
    match season {
        Spring => 1.3,
        Summer => 1.1,
        Autumn => 0.8,
        Winter => 0.25,
    }
}

/// How fast a planted crop grows in each season. Nothing grows in winter.
pub fn crop_growth(season: srishti_domain::Season) -> f32 {
    use srishti_domain::Season::*;
    match season {
        Spring => 1.2,
        Summer => 1.0,
        Autumn => 0.6,
        Winter => 0.0,
    }
}

/// Days a tended, watered field takes to ripen at a season factor of 1.
pub const FIELD_GROW_DAYS: f32 = 45.0;
/// Berries a ripe field gives.
pub const FIELD_YIELD: u32 = 36;
/// A field counts as tended for this many days after someone works it.
pub const FIELD_TENDED_DAYS: u64 = 6;
/// People come back to weed after this many days.
pub const FIELD_TEND_EVERY_DAYS: u64 = 3;
/// Untended for this long, a field goes back to wild bushes.
pub const FIELD_WILD_DAYS: u64 = 60;
/// Water within this range waters a field.
pub const FIELD_WATER_RANGE: f32 = 6.0;
/// Growth rate of a field without water nearby, and of one nobody tends.
pub const FIELD_DRY_FACTOR: f32 = 0.5;
pub const FIELD_WEEDY_FACTOR: f32 = 0.3;
/// Daily-ish chance, per forage at a bush that is growing back, that a settled person
/// connects the regrowth with seeds (scaled by 0.5 + curiosity).
pub const PLANTING_IDEA_CHANCE: f64 = 0.00001;

/// Chance per tend or harvest with a young herbivore nearby that a farmer thinks of keeping
/// animals (scaled by 0.5 + curiosity).
pub const TAMING_IDEA_CHANCE: f64 = 0.02;
/// Chance, after a kill with young of that kind close by, that the hunter thinks of raising
/// them instead (scaled by 0.5 + curiosity).
pub const ORPHAN_IDEA_CHANCE: f64 = 0.15;
/// Tameness gained per hand feeding, scaled by 0.5 + the feeder's empathy.
pub const TAMING_PER_FEED: f32 = 0.15;
/// Tameness above which an animal no longer flees people, and follows its keeper.
pub const UNAFRAID: f32 = 0.3;
pub const FOLLOWS_KEEPER: f32 = 0.6;
/// A penned animal wanders back when further than this from its pen.
pub const PEN_RANGE: f32 = 2.5;

/// Whether a species gives birth in this season. Large animals breed in spring and summer;
/// rabbits all year except winter.
pub fn breeds_in(s: Species, season: srishti_domain::Season) -> bool {
    use srishti_domain::Season::*;
    match s {
        Species::Rabbit => season != Winter,
        _ => matches!(season, Spring | Summer),
    }
}

/// Share of the world's animal ceiling each species may fill before births slow to nothing.
pub fn habitat_share(s: Species) -> f32 {
    match s {
        Species::Rabbit => 0.3,
        Species::Deer => 0.25,
        Species::Boar => 0.25,
        Species::Wolf => 0.08,
    }
}

/// Illness risk multiplier for sleeping in the open in winter.
pub const WINTER_EXPOSURE: f64 = 2.0;
