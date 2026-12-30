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
/// Chance a stone axe or a digging stick breaks each time it is used (M5b).
pub const AXE_BREAK_CHANCE: f64 = 0.015;
pub const STICK_BREAK_CHANCE: f64 = 0.03;
/// Extra wood one gathering trip brings with an axe, and how much faster building goes.
pub const AXE_WOOD_BONUS: u32 = 2;
pub const AXE_BUILD_SPEED: f32 = 1.5;
/// With a digging stick, field work takes this share of the time and each weeding adds
/// this much growth; clay digging brings this much more.
pub const STICK_WORK: f32 = 0.6;
pub const STICK_TEND_GROWTH: f32 = 0.03;
pub const STICK_CLAY_BONUS: u32 = 2;

// Upkeep (M5b).
/// Share of a building's materials that can still be salvaged once it falls to ruin.
pub const SALVAGE_KEEP: f32 = 0.5;
/// How far people look for a ruin to take materials from instead of gathering them.
pub const SALVAGE_RANGE: f32 = 30.0;

// Property (M5b).
/// Hunger above which someone with no food and no shared store to turn to may take from
/// another household's home.
pub const THEFT_HUNGER: f32 = 0.6;
/// Household members within this distance see who took from their home.
pub const THEFT_NOTICE: f32 = 15.0;
/// What being seen stealing costs in the eyes of each witness from the household.
pub const THEFT_TRUST: f32 = 0.4;
pub const THEFT_AFFINITY: f32 = 0.3;

// Production areas (M5b).
/// Within this distance of a finished workshop or kiln, a person works there.
pub const WORKSHOP_RANGE: f32 = 3.5;
/// Work time and success bonus for a craft done at a production area of its skill.
pub const WORKSHOP_WORK: f32 = 0.6;
pub const WORKSHOP_SUCCESS_BONUS: f32 = 0.1;
/// How far away people at work in a production area can be watched and learned from.
pub const WORKSHOP_WATCH: f32 = 8.0;
/// No new workshop or kiln within this many tiles of one that stands.
pub const PRODUCTION_SPACING: f32 = 45.0;
/// How far people walk to work at a production area.
pub const WORKSHOP_WALK: f32 = 25.0;

// Pots (M5b).
/// Store room one pot adds, the most pots a store takes, and how much each cuts spoiling.
pub const POT_STORE: u32 = 10;
pub const MAX_POTS: u32 = 4;
pub const POT_SPOIL_CUT: f32 = 0.15;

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
/// How near its mother an infant nurses, and how near a carer it sleeps, in tiles.
pub const NURSING_RANGE: f32 = 3.0;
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

// Speech (M5c).
/// How far a warning call carries, in tiles.
pub const SHOUT_RANGE: f32 = 25.0;
/// How long a predator sighting or warning counts, in minutes.
pub const DANGER_TTL_MINUTES: u32 = 60;
/// How far people see berry bushes, in tiles; beyond that they go by what they know.
pub const FOOD_SIGHT: f32 = 20.0;
/// Berry bushes this close together count as one place to remember.
pub const FOOD_PATCH: f32 = 6.0;
/// How often each person takes stock of the food around them, in minutes.
pub const SIGHT_EVERY_MINUTES: u32 = 30;
/// Age from which people call out warnings and pass on news.
pub const SPEAKING_AGE: f32 = 4.0;
/// Food places and warnings a person keeps in mind.
pub const MAX_FOOD_LORE: usize = 16;
/// Food places passed on in one conversation.
pub const TELL_PER_TALK: usize = 2;
pub const MAX_DANGER_LORE: usize = 4;
/// Below this belief, news is not taken in.
pub const HEARD_MIN_CONFIDENCE: f32 = 0.25;
/// Trust lost in whoever passed on a food place that turned out empty, and gained when true.
pub const STALE_TRUST: f32 = 0.03;
pub const TRUE_TRUST: f32 = 0.01;
/// A warning about a predator within this many tiles sends people away early.
pub const WARNED_FLEE: f32 = 20.0;

// Beliefs, rituals and norms (M5d).
/// Youngest age that explains hardship to itself.
pub const BELIEF_AGE: f32 = 8.0;
/// Hunger above this is a hardship even outside a drought.
pub const HARDSHIP_HUNGER: f32 = 0.75;
/// A death or attack weighs on someone for this many days.
pub const PRESSURE_DAYS: u64 = 3;
/// Daily chance, scaled by curiosity and fearfulness, that an unexplained hardship gets a belief.
pub const BELIEF_FORM_CHANCE: f64 = 0.08;
pub const BELIEF_FORMED: f32 = 0.5;
/// Daily growth under the hardship a belief explains; daily decay without it.
pub const BELIEF_GROWTH: f32 = 0.03;
pub const BELIEF_DECAY: f32 = 0.99;
pub const BELIEF_FORGET: f32 = 0.05;
pub const MAX_BELIEFS: usize = 4;
/// Belief strength passed on in a conversation, times the teller's strength, trust and
/// how well they understand each other.
pub const BELIEF_SPREAD: f32 = 0.15;
/// A belief this strong, with its hardship present, calls a rite.
pub const RITE_STRENGTH: f32 = 0.6;
pub const RITE_EVERY_DAYS: u64 = 3;
/// A belief this strong opens the goal to honour it.
pub const HONOUR_BELIEF_MIN: f32 = 0.5;
/// How long a gathering lasts, and how far it draws people and keeps others from starting.
pub const GATHERING_MINUTES: u32 = 180;
pub const GATHERING_RANGE: f32 = 30.0;
/// Time spent at a gathering, and what it does for those who come.
pub const RITUAL_MINUTES: u32 = 60;
pub const RITUAL_AFFINITY: f32 = 0.03;
pub const RITUAL_BELIEF_GAIN: f32 = 0.05;
/// Caring for the sick: who gets visited, from how far, and how much it helps.
pub const CARE_ILLNESS: f32 = 0.3;
pub const CARE_RANGE: f32 = 15.0;
pub const CARE_RELIEF: f32 = 0.1;
/// Norms: learned from sharing and from seeing theft, copied in conversation, and costly to
/// break in front of those who hold them.
pub const SHARE_NORM: f32 = 0.03;
pub const THEFT_NORM: f32 = 0.3;
pub const NORM_SPREAD: f32 = 0.1;
pub const NORM_NOTICE: f32 = 0.2;
pub const NORM_TRUST: f32 = 0.1;
/// Carrying this much food while kin nearby are this hungry is hoarding.
pub const HOARD_FOOD: u32 = 4;
pub const HUNGRY_KIN: f32 = 0.75;
/// Extra trust and liking lost in a thief, times how firmly the witness holds the norm.
pub const NORM_THEFT_TRUST: f32 = 0.3;

// Exchange (M5e). Values are in berries' worth of food.
/// Food someone wants on hand; beyond it, food is worth a quarter as much to them.
pub const TRADE_FOOD_WANT: u32 = 4;
pub const SURPLUS_FOOD_VALUE: f32 = 0.25;
/// A first tool or pot, and any spare.
pub const TOOL_VALUE: f32 = 3.0;
pub const POT_VALUE: f32 = 1.5;
pub const SPARE_VALUE: f32 = 0.3;
/// A material a known recipe uses, up to this many; otherwise.
pub const MATERIAL_WANT: u32 = 3;
pub const MATERIAL_VALUE: f32 = 0.6;
pub const IDLE_MATERIAL_VALUE: f32 = 0.1;
/// Worth of a fully saleable good, whatever its use.
pub const SALE_VALUE: f32 = 1.0;
/// Units of one good offered in one swap, and the least each side must gain.
pub const MAX_TRADE_UNITS: u32 = 4;
pub const MIN_TRADE_GAIN: f32 = 0.3;
/// Below this trust nobody deals.
pub const TRADE_TRUST: f32 = 0.2;
/// Saleability learned per exchange seen, and kept per day.
pub const SALEABILITY_STEP: f32 = 0.05;
pub const SALEABILITY_KEEP: f32 = 0.98;
/// Taken-to-pass-on counts kept per day; money once one good has this many and this share.
pub const INDIRECT_KEEP: f32 = 0.995;
pub const MONEY_MIN: f32 = 30.0;
pub const MONEY_SHARE: f32 = 0.5;
/// A market: this many exchanges within this many tiles over the last this-many days, and
/// none already within twice the radius.
pub const MARKET_EXCHANGES: u32 = 40;
pub const MARKET_RADIUS: f32 = 8.0;
pub const MARKET_DAYS: u64 = 60;
pub const RATIO_POINTS: usize = 400;
/// Days in a season, for closing trade rates.
pub const DAYS_PER_SEASON: u64 = 91;
/// Most recent exchange places kept for finding markets.
pub const MARKET_MEMORY: usize = 2000;
/// Hunger at which someone with goods to spare goes to trade for food, and how strongly.
pub const TRADE_HUNGER: f32 = 0.35;
pub const TRADE_PULL: f32 = 0.7;
/// Liking at which a spare tool is given rather than traded.
pub const GIFT_AFFINITY: f32 = 0.3;

// Factions, fission and relations between settlements (M5f).
/// Trust assumed towards someone never met.
pub const STRANGER_TRUST: f32 = 0.3;
/// Two people are in one faction when each trusts the other this much (directly or through
/// others); a faction has at least this many adults.
pub const FACTION_TRUST: f32 = 0.5;
pub const FACTION_MIN: usize = 3;
/// The smaller of the two largest factions leaves when mean trust across them is below
/// SPLIT_RIFT and the place has more people than beds, or below BITTER_RIFT at any time.
pub const SPLIT_RIFT: f32 = 0.35;
pub const BITTER_RIFT: f32 = 0.2;
pub const SPLIT_COOLDOWN_DAYS: u64 = 365;
/// Where they go: by water, with this many berry bushes within 20 tiles, this far from
/// the old place and from every other settlement.
pub const SPLIT_MIN_DISTANCE: f32 = 30.0;
pub const SPLIT_MAX_DISTANCE: f32 = 80.0;
pub const SPLIT_MIN_BUSHES: usize = 3;
/// Close enough to the new place to stop heading there; pull towards it on the way.
pub const ARRIVED: f32 = 8.0;
/// On the way, and once there until they have a home, they sleep and build only within this
/// many tiles of the new place.
pub const NEW_PLACE_RADIUS: f32 = 20.0;
pub const MOVING_PULL: f32 = 0.6;
/// Stances between settlements, from residents' mean trust in each other's people.
pub const HOSTILE_TRUST: f32 = 0.2;
pub const WARY_TRUST: f32 = 0.3;
pub const FRIENDLY_TRUST: f32 = 0.5;
pub const ALLY_TRUST: f32 = 0.6;
/// Allies also have this many dealings, a pairing counting as this many trades.
pub const ALLY_DEALINGS: u32 = 20;
pub const ALLY_MARRIAGE_WEIGHT: u32 = 5;
/// Trust must clear a stance threshold by this much before the stance changes.
pub const STANCE_MARGIN: f32 = 0.05;
/// Share of the gap to today's trust that a settlement's view of another closes each day.
pub const RELATION_SMOOTHING: f32 = 0.1;
/// Grievances between places (owner decision 2026-12-12): what one place holds against
/// another when that place's people steal from, fight or kill its people, or raid it, and
/// while two places compete for food in lean times. Capped at GRIEVANCE_MAX; each day it
/// keeps GRIEVANCE_KEEP of itself (about half fades in seven months).
pub const GRIEVE_THEFT: f32 = 0.06;
pub const GRIEVE_FIGHT: f32 = 0.03;
pub const GRIEVE_KILLING: f32 = 0.25;
pub const GRIEVE_RAID: f32 = 0.15;
pub const GRIEVANCE_MAX: f32 = 1.0;
pub const GRIEVANCE_KEEP: f32 = 0.997;
/// A place whose stores hold less than LEAN_FOOD per resident resents each other place whose
/// centre is within COMPETE_RANGE tiles, by up to GRIEVE_COMPETE a day (more the closer).
pub const LEAN_FOOD: f32 = 2.0;
pub const COMPETE_RANGE: f32 = 45.0;
pub const GRIEVE_COMPETE: f32 = 0.004;
/// War weariness: a place that lost WEARY_SHARE of its adults (at least WEARY_MIN people) to
/// another's people within a year sends no raids there. Peace halves both sides' grievance.
pub const WEARY_SHARE: f32 = 0.15;
pub const WEARY_MIN: usize = 2;
pub const PEACE_FORGIVES: f32 = 0.5;

// Fights, raids, war and defence (M5f part 2).
/// A quarrel turns to blows with this chance times how far tension exceeds FIGHT_TENSION;
/// twice as likely between people who no longer trust each other (below GRUDGE_TRUST).
pub const FIGHT_CHANCE: f32 = 0.3;
pub const FIGHT_TENSION: f32 = 0.5;
pub const GRUDGE_TRUST: f32 = 0.1;
/// A blow lands with this chance and hurts this much, scaled by the striker's strength;
/// rarely it is a grave one.
pub const BLOW_CHANCE: f64 = 0.5;
pub const BLOW_HURT: f32 = 0.2;
pub const GRAVE_BLOW_CHANCE: f64 = 0.04;
pub const GRAVE_BLOW_HURT: f32 = 0.7;
/// What a fight does to how the two feel about each other.
pub const FIGHT_AFFINITY: f32 = 0.25;
pub const FIGHT_TRUST: f32 = 0.2;
/// Someone of the household who catches a thief confronts them when aggression plus half
/// their anger reaches this.
pub const CONFRONT: f32 = 0.6;
/// Those within this range of a killing see it; they trust the killer this much less.
pub const WITNESS_RANGE: f32 = 12.0;
pub const KILLING_TRUST: f32 = 0.5;
pub const KILLING_AFFINITY: f32 = 0.4;
/// An adult this close to someone a wolf is going for may run to drive it off; a wolf with a
/// person other than its prey this close gives up the attack.
pub const DEFEND_SIGHT: f32 = 15.0;
/// Why a wolf rests after a failed pounce; it does not try again until the rest is over.
pub const WOLF_RESTS: &str = "the prey escaped";
pub const DEFEND_REACH: f32 = 3.0;
/// Someone running at a wolf makes it give up from this far.
pub const CHARGE_REACH: f32 = 6.0;
/// Chance per defender that a wolf driven off is wounded.
pub const DEFEND_WOUND: f64 = 0.3;
pub const DEFEND_WOUND_HURT: f32 = 0.35;
/// Raids: a place whose stores hold less than RAID_SCARCITY food per resident sends up to
/// RAID_PARTY of its boldest adults (aggression at least RAID_AGGRESSION) against a hostile
/// neighbour with at least RAID_MIN_LOOT in a store, at most once per RAID_COOLDOWN_DAYS.
pub const RAID_SCARCITY: f32 = 1.0;
pub const RAID_PARTY: usize = 4;
pub const RAID_AGGRESSION: f32 = 0.45;
pub const RAID_MIN_LOOT: u32 = 6;
pub const RAID_COOLDOWN_DAYS: u64 = 10;
pub const RAID_DAYS: u64 = 2;
pub const RAID_PULL: f32 = 0.95;
/// Adults of the raided place this close to the store stand against the raiders.
pub const RAID_GUARD: f32 = 12.0;
/// A raid costs the raided this much trust in the raiders' place.
pub const RAID_TRUST: f32 = 0.08;
/// This many raids between two places in a year is war; a year without one is peace.
pub const WAR_RAIDS: usize = 3;
pub const WAR_QUIET_DAYS: u64 = 365;
/// Ideas for a palisade come to a settled person who sees a wolf attack.
pub const PALISADE_IDEA_CHANCE: f64 = 0.3;
/// A settlement of at least this many builds a palisade when wolves come within
/// PALISADE_WOLF_RANGE, unless one stands within PALISADE_SPACING of its middle.
pub const PALISADE_BAND: usize = 6;
pub const PALISADE_WOLF_RANGE: f32 = 40.0;
pub const PALISADE_SPACING: f32 = 30.0;

// Law, schools and federations (M5g part 2).
/// The office declares a norm a rule when residents hold it this firmly on average.
pub const RULE_SUPPORT: f32 = 0.25;
/// A third conviction for breaking a rule sends someone away for good.
pub const EXILE_AFTER: u32 = 3;
/// A teacher with this many different pupils in SCHOOL_DAYS is recognised as a school,
/// which makes their teaching this much more effective.
pub const SCHOOL_PUPILS: usize = 3;
pub const SCHOOL_LESSONS: usize = 6;
pub const SCHOOL_DAYS: u64 = 90;
pub const SCHOOL_BOOST: f32 = 1.5;
/// A school passes on when its teacher dies or has lived elsewhere this many days.
pub const SCHOOL_AWAY_DAYS: u16 = 30;

// Research and later techniques (M5h).
/// A copper axe breaks about three times less often than a stone one.
pub const COPPER_AXE_BREAK_CHANCE: f64 = 0.005;
/// Extra load an adult can haul with a cart, and its wear per loaded trip.
pub const CART_CAPACITY: u32 = 16;
pub const CART_BREAK_CHANCE: f64 = 0.004;
/// Minutes spent trying two materials together.
pub const EXPERIMENT_MINUTES: u32 = 60;
/// Curiosity below which nobody bothers with deliberate experiments.
pub const RESEARCH_CURIOSITY: f32 = 0.45;
/// A researcher experiments on one day in this many.
pub const RESEARCH_EVERY_DAYS: u64 = 3;
/// Experiments happen within this many tiles of where the person lives.
pub const RESEARCH_HOME: f32 = 25.0;
/// Food in a store at which someone putting more in may think of keeping count.
pub const COUNTING_STOCK: u32 = 20;
pub const COUNTING_IDEA: f64 = 0.02;
/// Minutes to mark a craft into records, and to learn one from them.
pub const RECORD_MINUTES: u32 = 60;
pub const STUDY_MINUTES: u32 = 90;
/// How far from home people walk to records, and how far apart records buildings stand.
pub const RECORDS_RANGE: f32 = 30.0;
/// Ore deposits: chance per hill or rock tile next to a mountain, and units in each.
pub const ORE_CHANCE: f64 = 0.06;
pub const ORE_UNITS: f32 = 60.0;
/// How far from home someone still walks back to sleep there rather than under the nearest
/// roof (was 40 before M5h; people who had moved to a new place drifted back to the old one).
pub const HOME_RANGE: f32 = 60.0;

// Deity mode (M5i).
/// Credulity added when a message speaks to a hardship the person is living through.
pub const REVEAL_HARDSHIP: f32 = 0.2;
/// Strength a believed message or omen adds to a belief already held.
pub const REVEAL_STRENGTHEN: f32 = 0.3;
pub const OMEN_STRENGTHEN: f32 = 0.2;

/// Most founders in one band; a larger founding population starts as several bands at
/// separate camps, each knowing only its own members (M6a).
pub const BAND_SIZE: usize = 25;

/// Most people one person keeps ties with; the weakest beyond this are forgotten each day
/// (M6a; about Dunbar's number).
pub const MAX_TIES: usize = 150;

/// Thirst past which a person heads for water beyond sight, up to this many tiles.
pub const FAR_WATER_THIRST: f32 = 0.5;
pub const FAR_WATER_RANGE: f32 = 250.0;
