//! Background persistence: checkpoint writer and world lease heartbeat.

use std::sync::Arc;
use std::time::{Duration, Instant};

use srishti_persistence::{Checkpoint, PersistError, Repository, WorldRepository};
use srishti_protocol::DurabilityState;
use tokio::sync::mpsc;

use crate::runtime::{Control, DurabilityCell, SimHandle};

pub struct Writer {
    pub repo: Arc<Repository>,
    pub world_id: String,
    pub owner: String,
    pub keep_snapshots: u32,
    pub max_degraded: Duration,
    pub durability: DurabilityCell,
}

impl Writer {
    /// Persist checkpoints in order. On failure, keep retrying, folding newer checkpoints into
    /// the failed one so no event is lost; pause the world if failures last too long.
    pub async fn run(self, mut rx: mpsc::Receiver<Checkpoint>, sim: SimHandle) {
        let mut degraded_since: Option<Instant> = None;
        let mut paused_for_durability = false;
        while let Some(mut cp) = rx.recv().await {
            let mut backoff = Duration::from_millis(500);
            loop {
                let started = Instant::now();
                match self
                    .repo
                    .save_checkpoint(&self.world_id, &self.owner, &cp, self.keep_snapshots)
                    .await
                {
                    Ok(()) => {
                        let took = started.elapsed();
                        tracing::debug!(
                            tick = cp.runtime.tick,
                            events = cp.events.len(),
                            ms = took.as_millis() as u64,
                            "checkpoint saved"
                        );
                        self.durability.update(|d| {
                            d.state = DurabilityState::Durable;
                            d.last_checkpoint_tick = Some(cp.runtime.tick);
                            d.last_checkpoint_wall_ms = Some(cp.wall_ms);
                            d.last_checkpoint_duration_ms = Some(took.as_millis() as u64);
                            d.last_error = None;
                        });
                        if degraded_since.take().is_some() {
                            tracing::info!("persistence recovered");
                        }
                        if paused_for_durability {
                            tracing::warn!(
                                "world remains paused after a durability incident; resume it explicitly"
                            );
                            paused_for_durability = false;
                        }
                        break;
                    }
                    Err(e @ (PersistError::LeaseLost(_) | PersistError::WorldNotFound(_))) => {
                        tracing::error!(error = %e, "checkpointing stopped permanently; pausing world");
                        self.durability.update(|d| {
                            d.state = DurabilityState::Failed;
                            d.last_error = Some(e.to_string());
                        });
                        let _ = sim
                            .control(Control::Pause, Some(format!("paused: {e}")))
                            .await;
                        return;
                    }
                    Err(e) => {
                        let since = *degraded_since.get_or_insert_with(Instant::now);
                        tracing::warn!(error = %e, tick = cp.runtime.tick, "checkpoint failed; retrying");
                        self.durability.update(|d| {
                            d.state = DurabilityState::Degraded;
                            d.last_error = Some(e.to_string());
                        });
                        if !paused_for_durability && since.elapsed() >= self.max_degraded {
                            paused_for_durability = true;
                            let msg = format!(
                                "paused: persistence failing for {}s ({e})",
                                since.elapsed().as_secs()
                            );
                            tracing::error!("{msg}");
                            let _ = sim.control(Control::Pause, Some(msg)).await;
                        }
                        tokio::time::sleep(backoff).await;
                        backoff = (backoff * 2).min(Duration::from_secs(10));
                        while let Ok(mut newer) = rx.try_recv() {
                            let mut events = std::mem::take(&mut cp.events);
                            events.append(&mut newer.events);
                            newer.events = events;
                            cp = newer;
                        }
                    }
                }
            }
        }
    }
}

/// Renew the world lease periodically. Losing it pauses the world: another host owns it.
pub async fn lease_heartbeat(
    repo: Arc<Repository>,
    world_id: String,
    owner: String,
    ttl: Duration,
    sim: SimHandle,
    durability: DurabilityCell,
) {
    let mut interval = tokio::time::interval(ttl / 3);
    interval.tick().await;
    loop {
        interval.tick().await;
        match repo
            .renew_lease(&world_id, &owner, crate::now_ms(), ttl.as_millis() as i64)
            .await
        {
            Ok(()) => {}
            Err(e @ PersistError::LeaseLost(_)) => {
                tracing::error!(error = %e, "world lease lost; pausing");
                durability.update(|d| {
                    d.state = DurabilityState::Failed;
                    d.last_error = Some(e.to_string());
                });
                let _ = sim
                    .control(Control::Pause, Some(format!("paused: {e}")))
                    .await;
                return;
            }
            Err(e) => tracing::warn!(error = %e, "lease renewal failed; will retry"),
        }
    }
}
