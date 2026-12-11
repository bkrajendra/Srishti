use std::str::FromStr;
use std::time::Duration;

use sqlx::Row;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteRow,
    SqliteSynchronous,
};
use srishti_domain::{HistoryEvent, RuntimeState, WorldSnapshot};

use crate::*;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/sqlite");

/// SQLite adapter. One writer per database file is assumed; WAL mode lets readers proceed
/// during checkpoints. Transactions are kept short and never span simulation work.
pub struct SqliteRepository {
    pool: SqlitePool,
}

impl SqliteRepository {
    pub async fn open(url: &str, max_connections: u32, mode: OpenMode) -> Result<Self> {
        let options = SqliteConnectOptions::from_str(url)?
            // Never let a URL flag such as `mode=rwc` create a database outside `init`.
            .create_if_missing(mode == OpenMode::Initialise)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5))
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections.max(1))
            .connect_with(options)
            .await
            .map_err(|e| match (&e, mode) {
                (sqlx::Error::Database(_), OpenMode::Existing) => {
                    PersistError::NotInitialised(format!("{url}: {e}"))
                }
                _ => PersistError::Database(e),
            })?;
        let repo = Self { pool };
        repo.prepare(mode).await?;
        Ok(repo)
    }

    async fn prepare(&self, mode: OpenMode) -> Result<()> {
        let found: Option<String> =
            sqlx::query_scalar("SELECT value FROM srishti_meta WHERE key = 'backend'")
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();
        match (found.as_deref(), mode) {
            (Some("sqlite"), _) => {}
            (Some(other), _) => {
                return Err(PersistError::BackendMismatch {
                    expected: "sqlite".into(),
                    found: other.into(),
                });
            }
            (None, OpenMode::Existing) => {
                return Err(PersistError::NotInitialised("srishti_meta missing".into()));
            }
            (None, OpenMode::Initialise) => {}
        }
        MIGRATOR.run(&self.pool).await?;
        sqlx::query("INSERT INTO srishti_meta (key, value) VALUES ('backend', 'sqlite') ON CONFLICT (key) DO NOTHING")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

fn world_from_row(row: &SqliteRow) -> Result<WorldRecord> {
    let config: String = row.try_get("config")?;
    Ok(WorldRecord {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        seed: to_u64(row.try_get("seed")?),
        sim_version: row.try_get("sim_version")?,
        config: serde_json::from_str(&config)?,
        created_at_ms: row.try_get("created_at_ms")?,
        updated_at_ms: row.try_get("updated_at_ms")?,
        runtime: RuntimeState {
            tick: to_u64(row.try_get("current_tick")?),
            paused: row.try_get("paused")?,
            speed: row.try_get("speed")?,
            max_speed: row.try_get("max_speed")?,
        },
        lease_owner: row.try_get("lease_owner")?,
        lease_expires_ms: row.try_get("lease_expires_ms")?,
    })
}

async fn insert_checkpoint_rows(
    tx: &mut sqlx::SqliteConnection,
    world_id: &str,
    cp: &Checkpoint,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO snapshots (world_id, tick, schema_version, sim_version, payload, created_at_ms)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (world_id, tick) DO UPDATE SET payload = excluded.payload, created_at_ms = excluded.created_at_ms",
    )
    .bind(world_id)
    .bind(to_i64(cp.snapshot.tick))
    .bind(i64::from(cp.snapshot.schema_version))
    .bind(&cp.snapshot.sim_version)
    .bind(serde_json::to_string(&cp.snapshot)?)
    .bind(cp.wall_ms)
    .execute(&mut *tx)
    .await?;
    for e in &cp.events {
        sqlx::query(
            "INSERT INTO events (world_id, seq, tick, kind, payload, created_at_ms) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (world_id, seq) DO NOTHING",
        )
        .bind(world_id)
        .bind(to_i64(e.seq))
        .bind(to_i64(e.tick))
        .bind(e.kind.name())
        .bind(event_payload(e)?.to_string())
        .bind(cp.wall_ms)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

impl WorldRepository for SqliteRepository {
    fn backend(&self) -> Backend {
        Backend::Sqlite
    }

    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    async fn create_world(&self, r: &WorldRecord, initial: &Checkpoint) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let res = sqlx::query(
            "INSERT INTO worlds (id, name, seed, sim_version, config, created_at_ms, updated_at_ms,
                                 current_tick, paused, speed, max_speed)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO NOTHING",
        )
        .bind(&r.id)
        .bind(&r.name)
        .bind(to_i64(r.seed))
        .bind(&r.sim_version)
        .bind(serde_json::to_string(&r.config)?)
        .bind(r.created_at_ms)
        .bind(r.updated_at_ms)
        .bind(to_i64(r.runtime.tick))
        .bind(r.runtime.paused)
        .bind(r.runtime.speed)
        .bind(r.runtime.max_speed)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(PersistError::WorldExists(r.id.clone()));
        }
        insert_checkpoint_rows(&mut tx, &r.id, initial).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn list_worlds(&self) -> Result<Vec<WorldRecord>> {
        let rows = sqlx::query("SELECT * FROM worlds ORDER BY created_at_ms, id")
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(world_from_row).collect()
    }

    async fn get_world(&self, id: &str) -> Result<Option<WorldRecord>> {
        let row = sqlx::query("SELECT * FROM worlds WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(world_from_row).transpose()
    }

    async fn latest_snapshot(&self, world_id: &str) -> Result<Option<WorldSnapshot>> {
        let payload: Option<String> = sqlx::query_scalar(
            "SELECT payload FROM snapshots WHERE world_id = ? ORDER BY tick DESC LIMIT 1",
        )
        .bind(world_id)
        .fetch_optional(&self.pool)
        .await?;
        payload
            .map(|p| serde_json::from_str(&p).map_err(Into::into))
            .transpose()
    }

    async fn save_checkpoint(
        &self,
        world_id: &str,
        owner: &str,
        cp: &Checkpoint,
        keep: u32,
    ) -> Result<()> {
        let tick = to_i64(cp.runtime.tick);
        // BEGIN IMMEDIATE semantics: the first statement is a write, so the lock is taken up front.
        let mut tx = self.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE worlds SET current_tick = ?, paused = ?, speed = ?, max_speed = ?, updated_at_ms = ?
             WHERE id = ? AND lease_owner = ? AND current_tick <= ?",
        )
        .bind(tick)
        .bind(cp.runtime.paused)
        .bind(cp.runtime.speed)
        .bind(cp.runtime.max_speed)
        .bind(cp.wall_ms)
        .bind(world_id)
        .bind(owner)
        .bind(tick)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            let row = sqlx::query("SELECT lease_owner, current_tick FROM worlds WHERE id = ?")
                .bind(world_id)
                .fetch_optional(&mut *tx)
                .await?;
            return Err(match row {
                None => PersistError::WorldNotFound(world_id.into()),
                Some(row)
                    if row.try_get::<Option<String>, _>("lease_owner")?.as_deref()
                        != Some(owner) =>
                {
                    PersistError::LeaseLost(world_id.into())
                }
                Some(row) => PersistError::StaleCheckpoint {
                    tick: cp.runtime.tick,
                    stored: to_u64(row.try_get("current_tick")?),
                },
            });
        }
        insert_checkpoint_rows(&mut tx, world_id, cp).await?;
        sqlx::query(
            "DELETE FROM snapshots WHERE world_id = ? AND tick < (
                 SELECT tick FROM snapshots WHERE world_id = ? ORDER BY tick DESC LIMIT 1 OFFSET ?)",
        )
        .bind(world_id)
        .bind(world_id)
        .bind(i64::from(keep.max(1) - 1))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn events(
        &self,
        world_id: &str,
        after: Option<u64>,
        limit: u32,
    ) -> Result<Vec<HistoryEvent>> {
        let rows = sqlx::query(
            "SELECT seq, tick, payload FROM events WHERE world_id = ? AND seq > ? ORDER BY seq LIMIT ?",
        )
        .bind(world_id)
        .bind(after.map(to_i64).unwrap_or(-1))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let payload: String = r.try_get("payload")?;
                event_from_parts(
                    r.try_get("seq")?,
                    r.try_get("tick")?,
                    serde_json::from_str(&payload)?,
                )
            })
            .collect()
    }

    async fn acquire_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<()> {
        let res = sqlx::query(
            "UPDATE worlds SET lease_owner = ?, lease_expires_ms = ?
             WHERE id = ? AND (lease_owner IS NULL OR lease_owner = ? OR lease_expires_ms < ?)",
        )
        .bind(owner)
        .bind(now_ms + ttl_ms)
        .bind(world_id)
        .bind(owner)
        .bind(now_ms)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 1 {
            return Ok(());
        }
        match self.get_world(world_id).await? {
            None => Err(PersistError::WorldNotFound(world_id.into())),
            Some(w) => Err(PersistError::LeaseHeld {
                world: world_id.into(),
                owner: w.lease_owner.unwrap_or_default(),
            }),
        }
    }

    async fn renew_lease(
        &self,
        world_id: &str,
        owner: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<()> {
        let res =
            sqlx::query("UPDATE worlds SET lease_expires_ms = ? WHERE id = ? AND lease_owner = ?")
                .bind(now_ms + ttl_ms)
                .bind(world_id)
                .bind(owner)
                .execute(&self.pool)
                .await?;
        if res.rows_affected() == 1 {
            Ok(())
        } else {
            Err(PersistError::LeaseLost(world_id.into()))
        }
    }

    async fn release_lease(&self, world_id: &str, owner: &str) -> Result<()> {
        sqlx::query("UPDATE worlds SET lease_owner = NULL, lease_expires_ms = NULL WHERE id = ? AND lease_owner = ?")
            .bind(world_id)
            .bind(owner)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn record_llm_calls(&self, world_id: &str, calls: &[LlmCall]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for c in calls {
            let (meta, body) = call_parts(c)?;
            sqlx::query(
                "INSERT INTO llm_calls (world_id, entity, tick, wall_ms, model, outcome, meta, body) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(world_id)
            .bind(to_i64(c.entity.0))
            .bind(to_i64(c.tick))
            .bind(c.wall_ms)
            .bind(&c.model)
            .bind(outcome_name(c.outcome))
            .bind(serde_json::to_string(&meta)?)
            .bind(body)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn llm_calls(&self, world_id: &str, q: &CallQuery) -> Result<Vec<LlmCall>> {
        let rows = sqlx::query(
            "SELECT id, meta FROM llm_calls WHERE world_id = ? AND id < ? AND (? IS NULL OR entity = ?) AND (? IS NULL OR outcome = ?) ORDER BY id DESC LIMIT ?",
        )
        .bind(world_id)
        .bind(q.before.map_or(i64::MAX, to_i64))
        .bind(q.entity.map(|e| to_i64(e.0)))
        .bind(q.entity.map(|e| to_i64(e.0)))
        .bind(q.outcome.map(outcome_name))
        .bind(q.outcome.map(outcome_name))
        .bind(i64::from(q.limit.clamp(1, MAX_CALL_PAGE)))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let meta: String = r.try_get("meta")?;
                call_from_parts(r.try_get("id")?, serde_json::from_str(&meta)?, None)
            })
            .collect()
    }

    async fn llm_call(&self, world_id: &str, id: u64) -> Result<Option<LlmCall>> {
        let row = sqlx::query("SELECT id, meta, body FROM llm_calls WHERE world_id = ? AND id = ?")
            .bind(world_id)
            .bind(to_i64(id))
            .fetch_optional(&self.pool)
            .await?;
        row.map(|r| {
            let meta: String = r.try_get("meta")?;
            let body: Option<String> = r.try_get("body")?;
            call_from_parts(
                r.try_get("id")?,
                serde_json::from_str(&meta)?,
                body.as_deref(),
            )
        })
        .transpose()
    }

    async fn prune_llm_calls(&self, world_id: &str, keep: u64) -> Result<u64> {
        let done = sqlx::query(
            "DELETE FROM llm_calls WHERE world_id = ? AND id <= (SELECT id FROM llm_calls WHERE world_id = ? ORDER BY id DESC LIMIT 1 OFFSET ?)",
        )
        .bind(world_id)
        .bind(world_id)
        .bind(to_i64(keep))
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    async fn llm_budget(&self, world_id: &str) -> Result<Option<LlmBudget>> {
        let row = sqlx::query(
            "SELECT month, spent_micro_inr, cap_micro_inr FROM llm_budget WHERE world_id = ?",
        )
        .bind(world_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| {
            let spent: i64 = r.try_get("spent_micro_inr")?;
            let cap: Option<i64> = r.try_get("cap_micro_inr")?;
            Ok(LlmBudget {
                month: r.try_get("month")?,
                spent_micro_inr: spent.max(0) as u64,
                cap_micro_inr: cap.map(|c| c.max(0) as u64),
            })
        })
        .transpose()
    }

    async fn save_llm_budget(&self, world_id: &str, b: &LlmBudget) -> Result<()> {
        sqlx::query(
            "INSERT INTO llm_budget (world_id, month, spent_micro_inr, cap_micro_inr) VALUES (?, ?, ?, ?) \
             ON CONFLICT (world_id) DO UPDATE SET month = excluded.month, spent_micro_inr = excluded.spent_micro_inr, cap_micro_inr = excluded.cap_micro_inr",
        )
        .bind(world_id)
        .bind(&b.month)
        .bind(to_i64(b.spent_micro_inr))
        .bind(b.cap_micro_inr.map(to_i64))
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
