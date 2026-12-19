//! Public observer protocol. These types are a contract with browser clients and must not
//! expose database or ECS internals. Every message carries [`PROTOCOL_VERSION`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use srishti_domain::{
    EntityId, EntityRecord, HistoryEvent, InterventionMode, TerrainGrid, WorldStats,
};

pub const PROTOCOL_VERSION: u32 = 2;

/// Durability of world progress as reported to operators and observers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurabilityState {
    /// No checkpoint attempted yet since start.
    Pending,
    /// Last checkpoint succeeded.
    Durable,
    /// Checkpoints are failing; progress since `last_checkpoint_tick` is in memory only.
    Degraded,
    /// Persistence stopped permanently (for example, the lease was lost). World is paused.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Durability {
    pub state: DurabilityState,
    pub backend: String,
    pub last_checkpoint_tick: Option<u64>,
    pub last_checkpoint_wall_ms: Option<i64>,
    pub last_checkpoint_duration_ms: Option<u64>,
    pub last_error: Option<String>,
}

/// Current world and clock status.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldStatus {
    pub world_id: String,
    pub name: String,
    pub seed: u64,
    pub sim_version: String,
    pub tick: u64,
    pub day: u64,
    pub minute_of_day: u32,
    pub is_daylight: bool,
    #[serde(default)]
    pub year: u64,
    #[serde(default)]
    pub season: srishti_domain::Season,
    pub paused: bool,
    pub speed: f64,
    pub max_speed: bool,
    /// Logical ticks per simulated day (fixed per world).
    pub ticks_per_day: u32,
    /// Logical ticks per real second at the configured multiplier 1.0.
    pub base_ticks_per_second: f64,
    /// Measured logical ticks per real second over the last window.
    pub measured_ticks_per_second: f64,
    /// Ticks the scheduler could not run in time and dropped since start.
    pub dropped_ticks: u64,
    pub humans: u32,
    pub animals: BTreeMap<String, u32>,
    pub resources: BTreeMap<String, u32>,
    #[serde(default)]
    pub population: Population,
    /// Population ceilings, editable by the admin (M6a).
    #[serde(default)]
    pub max_humans: u32,
    #[serde(default)]
    pub max_animals: u32,
    /// Which observer interventions are allowed in this world.
    #[serde(default)]
    pub intervention_mode: InterventionMode,
    /// True once interventions were ever allowed: the world is no longer a pure experiment.
    #[serde(default)]
    pub influenced: bool,
    pub observers: u32,
    pub durability: Durability,
    /// Operator-facing explanation when the runtime paused itself.
    pub notice: Option<String>,
    /// Deliberation (tier 2 cognition) activity. Absent when no agent runtime is attached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cognition: Option<CognitionStatus>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CognitionStatus {
    pub enabled: bool,
    pub default_model: String,
    pub in_flight: u32,
    /// People waiting to think.
    pub waiting: u32,
    pub accepted: u64,
    pub rejected: u64,
    pub failed: u64,
    /// Requests dropped because the day's token budget was spent or no model could run.
    pub skipped: u64,
    /// Deliberations handed out on the current simulated day, and the population-aware
    /// ceiling on them (0 = none). Past it, routine reconsiderations are held back.
    #[serde(default)]
    pub thoughts_today: u64,
    #[serde(default)]
    pub daily_ceiling: u64,
    #[serde(default)]
    pub held_back: u64,
    /// Tokens spent on the current simulated day, and the day's budget (0 = unlimited).
    pub tokens_today: u64,
    pub tokens_per_day: u64,
    pub tokens_total: u64,
    /// Model calls written to the audit log, and those dropped because the writer lagged.
    #[serde(default)]
    pub audit_recorded: u64,
    #[serde(default)]
    pub audit_dropped: u64,
    /// Spend on priced models this calendar month (UTC, "YYYY-MM"), in ₹.
    #[serde(default)]
    pub month: String,
    #[serde(default)]
    pub spent_month_inr: f64,
    /// Monthly cap in ₹; 0 = no cap. At the cap only free models still run.
    #[serde(default)]
    pub monthly_cap_inr: f64,
    /// Where the cap comes from: "config" (file or env) or "admin" (set at runtime).
    #[serde(default)]
    pub cap_source: String,
    /// Models tried in order after a person's own model fails.
    #[serde(default)]
    pub fallback: Vec<String>,
    /// Models that failed recently; resting ones are skipped until `resting_secs` passes.
    #[serde(default)]
    pub models: Vec<ModelHealthStatus>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelHealthStatus {
    pub id: String,
    /// Failures in a row.
    pub strikes: u32,
    pub resting_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_failure: Option<String>,
}

/// Body of `POST /v1/cognition/spend-cap`: a cap in ₹ (0 = no cap), or null to go back to
/// the configured cap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpendCapRequest {
    pub monthly_cap_inr: Option<f64>,
}

/// Human population breakdown and lifetime totals.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Population {
    /// Living humans by life stage (infant, child, adolescent, adult, elder).
    pub stages: BTreeMap<String, u32>,
    pub pregnancies: u32,
    /// Highest generation alive or born; founders are generation 0.
    pub max_generation: u32,
    pub totals: WorldStats,
    /// Finished buildings by kind.
    #[serde(default)]
    pub structures: BTreeMap<String, u32>,
    /// Buildings still under construction.
    #[serde(default)]
    pub sites: u32,
    /// Buildings fallen to ruin and not yet cleared (M5b); not in `structures`.
    #[serde(default)]
    pub ruins: u32,
    /// Living people who have done each recipe at least once.
    #[serde(default)]
    pub knowledge: BTreeMap<String, u32>,
    /// Recipes discovered in this world and not lost.
    #[serde(default)]
    pub discoveries: Vec<String>,
    /// Living people recognised in each role.
    #[serde(default)]
    pub roles: BTreeMap<String, u32>,
    /// Places people live now.
    #[serde(default)]
    pub settlements: Vec<SettlementSummary>,
    /// Food held in shared stores.
    #[serde(default)]
    pub stored_food: u32,
    /// Trade so far (M5e). Full record: `GET /v1/world/economy`.
    #[serde(default)]
    pub trade: TradeSummary,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TradeSummary {
    pub exchanges: u64,
    pub markets: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<srishti_domain::ResourceKind>,
}

/// An active settlement, for status. Full records: `GET /v1/world/settlements`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettlementSummary {
    pub id: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub residents: u32,
    pub structures: u32,
    pub stored_food: u32,
    pub founded_tick: u64,
    /// Coordination pressure, 0..=1.
    #[serde(default)]
    pub pressure: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<srishti_domain::EntityId>,
    /// Residents' mean trust in the leader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceptance: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<srishti_domain::GoalKind>,
    /// Tick an announced election will be held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub election_tick: Option<u64>,
    /// Sizes of its factions, largest first (M5f).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factions: Vec<u32>,
    /// How it stands with each other settlement (M5f).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<StanceSummary>,
    /// How it is governed, who shares the office, who would follow the leader (M5g).
    #[serde(default)]
    pub form: srishti_domain::GovernanceForm,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub council: Vec<srishti_domain::EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heir: Option<srishti_domain::EntityId>,
    /// Its declared rules, its schools' teachers, those it sent away and its federation
    /// (M5g).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<srishti_domain::Norm>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schools: Vec<srishti_domain::EntityId>,
    #[serde(default)]
    pub exiled: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StanceSummary {
    pub other: u32,
    pub stance: srishti_domain::Stance,
    /// Raids sent against the other, ever, and whether the two are at war (M5f).
    #[serde(default)]
    pub raids: u32,
    #[serde(default)]
    pub at_war: bool,
}

/// Compact mobile-entity state for frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoverDto {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ty: Option<f32>,
    /// What a person or animal is doing now, so observers can pick an animation between snapshots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<srishti_domain::ActivityKind>,
    /// What a person has in hand: on the way anywhere, the bulkiest load they carry; at the
    /// work, what they gather (wood, stone, clay...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<srishti_domain::ResourceKind>,
    /// The tool a person works with for that activity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<srishti_domain::ResourceKind>,
}

/// Messages from the host to observers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Full state; sent on connect and when an observer falls too far behind.
    Snapshot {
        status: Box<WorldStatus>,
        terrain: TerrainGrid,
        entities: Vec<EntityRecord>,
    },
    /// Movers and resource levels since the last frame this observer was sent (M6b): only
    /// those that changed and are in the observer's view, except in a key frame (`full`),
    /// which lists every mover in view. Entities that appeared or changed shape since the
    /// last frame come whole in `spawned` (replace any copy held); `despawned` are gone.
    /// Frames are delivered in order; an observer that falls behind gets a fresh snapshot.
    Frame {
        tick: u64,
        movers: Vec<MoverDto>,
        #[serde(skip_serializing_if = "Option::is_none")]
        resources: Option<Vec<(EntityId, f32)>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        spawned: Vec<EntityRecord>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        despawned: Vec<EntityId>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        full: bool,
    },
    Status {
        status: Box<WorldStatus>,
    },
    Event {
        event: HistoryEvent,
    },
    Error {
        message: String,
    },
}

/// Messages from observers to the host. Clock controls go through the authenticated HTTP API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Ping,
    /// Ask for a fresh snapshot, for example after a long tab suspension.
    Resync,
    /// The part of the map the observer is looking at, in tiles (M6b). Movers outside it,
    /// beyond a margin, are left out of frames. Never sent means the whole map.
    View {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub v: u32,
    pub world_id: String,
    /// Per-connection message sequence, for gap detection.
    pub seq: u64,
    #[serde(flatten)]
    pub msg: T,
}

impl<T> Envelope<T> {
    pub fn new(world_id: impl Into<String>, seq: u64, msg: T) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            world_id: world_id.into(),
            seq,
            msg,
        }
    }
}

/// Clock control request body for `POST /v1/world/speed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedRequest {
    /// Multiplier on the baseline rate, 0.01..=1000. Ignored when `max` is true.
    #[serde(default)]
    pub multiplier: Option<f64>,
    #[serde(default)]
    pub max: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepRequest {
    pub ticks: u64,
}

/// New population ceilings; a missing field keeps its current value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationLimitsRequest {
    #[serde(default)]
    pub max_humans: Option<u32>,
    #[serde(default)]
    pub max_animals: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterventionModeRequest {
    pub mode: InterventionMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
}
