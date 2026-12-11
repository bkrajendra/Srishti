//! Srishti persistence contract and its SQLite and PostgreSQL adapters.
//!
//! Domain types never leak driver types. Both adapters implement [`WorldRepository`] and are
//! verified by the same contract test suite (`tests/contract.rs`).
//!
//! Integer note: `u64` ticks, seeds and sequence numbers are stored as signed 64-bit integers
//! using a bit-preserving cast, because neither backend has an unsigned 64-bit column type.

mod postgres;
mod sqlite;

use std::future::Future;

use serde::{Deserialize, Serialize};
use srishti_domain::{
    CallOutcome, EntityId, HistoryEvent, LlmCall, RuntimeState, WorldConfig, WorldSnapshot,
};

pub use postgres::PostgresRepository;
pub use sqlite::SqliteRepository;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Sqlite,
    Postgres,
}

impl Backend {
    pub fn as_str(self) -> &'static str {
        match self {
            Backend::Sqlite => "sqlite",
            Backend::Postgres => "postgres",
        }
    }
}

impl std::str::FromStr for Backend {
    type Err = PersistError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "sqlite" => Ok(Backend::Sqlite),
            "postgres" | "postgresql" => Ok(Backend::Postgres),
            other => Err(PersistError::Config(format!(
                "unknown database backend '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub backend: Backend,
    /// `sqlite://path/to/file.db` or `postgres://user@host/db`.
    pub url: String,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
}

fn default_max_connections() -> u32 {
    5
}

/// Whether opening may create a new database and schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMode {
    /// Create the database file (SQLite) and schema if missing. Used by `srishti-host init`.
    Initialise,
    /// Refuse to open anything that was not initialised as a Srishti database of this backend.
    Existing,
}

#[derive(Debug, thiserror::Error)]
pub enum PersistError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("serialisation error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("configuration error: {0}")]
    Config(String),
    #[error("database is not initialised for Srishti; run `srishti-host init` first ({0})")]
    NotInitialised(String),
    #[error(
        "database was initialised for backend '{found}', but configured backend is '{expected}'"
    )]
    BackendMismatch { expected: String, found: String },
    #[error("world '{0}' already exists")]
    WorldExists(String),
    #[error("world '{0}' not found")]
    WorldNotFound(String),
    #[error("world '{world}' is owned by another host ('{owner}') until its lease expires")]
    LeaseHeld { world: String, owner: String },
    #[error("this host no longer owns the lease for world '{0}'")]
    LeaseLost(String),
    #[error("checkpoint at tick {tick} is older than the stored world tick {stored}")]
    StaleCheckpoint { tick: u64, stored: u64 },
}

pub type Result<T> = std::result::Result<T, PersistError>;

/// Persistent identity and runtime settings of a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldRecord {
    pub id: String,
    pub name: String,
    pub seed: u64,
    pub sim_version: String,
    pub config: WorldConfig,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub runtime: RuntimeState,
    pub lease_owner: Option<String>,
    pub lease_expires_ms: Option<i64>,
}

/// A consistent unit of durable progress: a snapshot plus every event produced since the
/// previous checkpoint, written atomically.
#[derive(Debug, Clone)]
pub struct Checkpoint {
    pub snapshot: WorldSnapshot,
    pub events: Vec<HistoryEvent>,
    pub runtime: RuntimeState,
    pub wall_ms: i64,
}

/// Which audit records to list. Newest first; page with `before` (an id from the last page).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallQuery {
    pub entity: Option<EntityId>,
    pub outcome: Option<CallOutcome>,
    pub before: Option<u64>,
    pub limit: u32,
}

/// Model spend for one calendar month, and a cap set at runtime. Amounts in micro-rupees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LlmBudget {
    /// "YYYY-MM", UTC.
    pub month: String,
    pub spent_micro_inr: u64,
    /// Set from the admin API; None means the host config's cap applies.
    pub cap_micro_inr: Option<u64>,
}

/// The persistence contract every backend must satisfy.
pub trait WorldRepository: Send + Sync {
    fn backend(&self) -> Backend;

    /// Cheap connectivity check for readiness probes.
    fn ping(&self) -> impl Future<Output = Result<()>> + Send;

    /// Insert a new world with its initial checkpoint. Fails if the id exists.
    fn create_world(
        &self,
        record: &WorldRecord,
        initial: &Checkpoint,
    ) -> impl Future<Output = Result<()>> + Send;

    fn list_worlds(&self) -> impl Future<Output = Result<Vec<WorldRecord>>> + Send;

    fn get_world(&self, id: &str) -> impl Future<Output = Result<Option<WorldRecord>>> + Send;

    /// Most recent snapshot, if any.
    fn latest_snapshot(
        &self,
        world_id: &str,
    ) -> impl Future<Output = Result<Option<WorldSnapshot>>> + Send;

    /// Atomically store snapshot, events and runtime state. Requires `owner` to hold the lease.
    /// Retains at most `keep_snapshots` snapshots (at least one). Idempotent for retries.
    fn save_checkpoint(
        &self,
        world_id: &str,
        owner: &str,
        checkpoint: &Checkpoint,
        keep_snapshots: u32,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Events with `seq > after` (or from the start), ascending, at most `limit`.
    fn events(
        &self,
        world_id: &str,
        after: Option<u64>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<HistoryEvent>>> + Send;

    /// Take ownership of a world. Succeeds if unowned, already ours, or the lease expired.
    fn acquire_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Extend our lease. Fails with [`PersistError::LeaseLost`] if someone else took it.
    fn renew_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> impl Future<Output = Result<()>> + Send;

    fn release_lease(&self, world_id: &str, owner: &str)
    -> impl Future<Output = Result<()>> + Send;

    /// Append model call audit records; ids are assigned by the store.
    fn record_llm_calls(
        &self,
        world_id: &str,
        calls: &[LlmCall],
    ) -> impl Future<Output = Result<()>> + Send;

    /// Audit records without their text, newest first.
    fn llm_calls(
        &self,
        world_id: &str,
        query: &CallQuery,
    ) -> impl Future<Output = Result<Vec<LlmCall>>> + Send;

    /// One audit record with its text.
    fn llm_call(
        &self,
        world_id: &str,
        id: u64,
    ) -> impl Future<Output = Result<Option<LlmCall>>> + Send;

    /// Delete all but the newest `keep` records of a world; returns how many went.
    fn prune_llm_calls(
        &self,
        world_id: &str,
        keep: u64,
    ) -> impl Future<Output = Result<u64>> + Send;

    /// The world's model spend record, if one was ever saved.
    fn llm_budget(&self, world_id: &str) -> impl Future<Output = Result<Option<LlmBudget>>> + Send;

    /// Replace the world's model spend record.
    fn save_llm_budget(
        &self,
        world_id: &str,
        budget: &LlmBudget,
    ) -> impl Future<Output = Result<()>> + Send;
}

/// Runtime-selected repository. Enum dispatch keeps the trait free of boxing.
pub enum Repository {
    Sqlite(SqliteRepository),
    Postgres(PostgresRepository),
}

impl Repository {
    pub async fn open(config: &DatabaseConfig, mode: OpenMode) -> Result<Self> {
        let url_backend = if config.url.starts_with("sqlite:") {
            Backend::Sqlite
        } else if config.url.starts_with("postgres://") || config.url.starts_with("postgresql://") {
            Backend::Postgres
        } else {
            return Err(PersistError::Config(
                "database url must start with sqlite: or postgres://".into(),
            ));
        };
        if url_backend != config.backend {
            return Err(PersistError::Config(format!(
                "database.backend is '{}' but the url is for '{}'",
                config.backend.as_str(),
                url_backend.as_str()
            )));
        }
        Ok(match config.backend {
            Backend::Sqlite => Repository::Sqlite(
                SqliteRepository::open(&config.url, config.max_connections, mode).await?,
            ),
            Backend::Postgres => Repository::Postgres(
                PostgresRepository::open(&config.url, config.max_connections, mode).await?,
            ),
        })
    }

    pub async fn close(&self) {
        match self {
            Repository::Sqlite(r) => r.close().await,
            Repository::Postgres(r) => r.close().await,
        }
    }
}

macro_rules! dispatch {
    ($self:ident, $r:ident => $e:expr) => {
        match $self {
            Repository::Sqlite($r) => $e,
            Repository::Postgres($r) => $e,
        }
    };
}

impl WorldRepository for Repository {
    fn backend(&self) -> Backend {
        dispatch!(self, r => r.backend())
    }
    async fn ping(&self) -> Result<()> {
        dispatch!(self, r => r.ping().await)
    }
    async fn create_world(&self, record: &WorldRecord, initial: &Checkpoint) -> Result<()> {
        dispatch!(self, r => r.create_world(record, initial).await)
    }
    async fn list_worlds(&self) -> Result<Vec<WorldRecord>> {
        dispatch!(self, r => r.list_worlds().await)
    }
    async fn get_world(&self, id: &str) -> Result<Option<WorldRecord>> {
        dispatch!(self, r => r.get_world(id).await)
    }
    async fn latest_snapshot(&self, world_id: &str) -> Result<Option<WorldSnapshot>> {
        dispatch!(self, r => r.latest_snapshot(world_id).await)
    }
    async fn save_checkpoint(
        &self,
        world_id: &str,
        owner: &str,
        cp: &Checkpoint,
        keep: u32,
    ) -> Result<()> {
        dispatch!(self, r => r.save_checkpoint(world_id, owner, cp, keep).await)
    }
    async fn events(
        &self,
        world_id: &str,
        after: Option<u64>,
        limit: u32,
    ) -> Result<Vec<HistoryEvent>> {
        dispatch!(self, r => r.events(world_id, after, limit).await)
    }
    async fn acquire_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<()> {
        dispatch!(self, r => r.acquire_lease(world_id, owner, now_ms, ttl_ms).await)
    }
    async fn renew_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<()> {
        dispatch!(self, r => r.renew_lease(world_id, owner, now_ms, ttl_ms).await)
    }
    async fn release_lease(&self, world_id: &str, owner: &str) -> Result<()> {
        dispatch!(self, r => r.release_lease(world_id, owner).await)
    }
    async fn record_llm_calls(&self, world_id: &str, calls: &[LlmCall]) -> Result<()> {
        dispatch!(self, r => r.record_llm_calls(world_id, calls).await)
    }
    async fn llm_calls(&self, world_id: &str, query: &CallQuery) -> Result<Vec<LlmCall>> {
        dispatch!(self, r => r.llm_calls(world_id, query).await)
    }
    async fn llm_call(&self, world_id: &str, id: u64) -> Result<Option<LlmCall>> {
        dispatch!(self, r => r.llm_call(world_id, id).await)
    }
    async fn prune_llm_calls(&self, world_id: &str, keep: u64) -> Result<u64> {
        dispatch!(self, r => r.prune_llm_calls(world_id, keep).await)
    }
    async fn llm_budget(&self, world_id: &str) -> Result<Option<LlmBudget>> {
        dispatch!(self, r => r.llm_budget(world_id).await)
    }
    async fn save_llm_budget(&self, world_id: &str, budget: &LlmBudget) -> Result<()> {
        dispatch!(self, r => r.save_llm_budget(world_id, budget).await)
    }
}

/// Prompt and reply text, stored apart from the searchable metadata.
#[derive(Serialize, Deserialize)]
struct CallBody {
    #[serde(default)]
    system: Option<String>,
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    response: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reasoning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raw_response: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_response: Option<String>,
}

/// Split a record into metadata JSON and optional text JSON.
pub(crate) fn call_parts(c: &LlmCall) -> Result<(serde_json::Value, Option<String>)> {
    let mut meta = c.clone();
    let body = CallBody {
        system: meta.system_prompt.take(),
        user: meta.user_prompt.take(),
        response: meta.response.take(),
        reasoning: meta.reasoning.take(),
        raw_response: meta.raw_response.take(),
        first_response: meta.first_response.take(),
    };
    meta.id = 0;
    let has_text = body.system.is_some()
        || body.user.is_some()
        || body.response.is_some()
        || body.reasoning.is_some()
        || body.raw_response.is_some();
    let body = has_text.then(|| serde_json::to_string(&body)).transpose()?;
    Ok((serde_json::to_value(&meta)?, body))
}

pub(crate) fn call_from_parts(
    id: i64,
    meta: serde_json::Value,
    body: Option<&str>,
) -> Result<LlmCall> {
    let mut c: LlmCall = serde_json::from_value(meta)?;
    c.id = to_u64(id);
    if let Some(b) = body {
        let b: CallBody = serde_json::from_str(b)?;
        c.system_prompt = b.system;
        c.user_prompt = b.user;
        c.response = b.response;
        c.reasoning = b.reasoning;
        c.raw_response = b.raw_response;
        c.first_response = b.first_response;
    }
    Ok(c)
}

pub(crate) fn outcome_name(o: CallOutcome) -> String {
    serde_json::to_value(o)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Page size bounds for audit listings.
pub const MAX_CALL_PAGE: u32 = 200;

pub(crate) fn to_i64(v: u64) -> i64 {
    v as i64
}

pub(crate) fn to_u64(v: i64) -> u64 {
    v as u64
}

pub(crate) fn event_payload(e: &HistoryEvent) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(&e.kind)?)
}

pub(crate) fn event_from_parts(
    seq: i64,
    tick: i64,
    payload: serde_json::Value,
) -> Result<HistoryEvent> {
    Ok(HistoryEvent {
        seq: to_u64(seq),
        tick: to_u64(tick),
        kind: serde_json::from_value(payload)?,
    })
}
