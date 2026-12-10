//! Deliberation scheduler (M3b). Asks the simulation who wants to think, calls models with
//! bounded concurrency, a timeout and a per-day token budget, and hands outcomes back.
//!
//! The simulation never waits on a model: it keeps running on routine goals, and any answer
//! that arrives late is validated against the world as it is then. When a provider is down,
//! slow or over budget, people simply carry on with their routine goals (tier 0/1).

use std::sync::Arc;
use std::time::Duration;

use srishti_cognition::{CognitionConfig, Registry};
use tokio::sync::{Semaphore, oneshot};

use crate::runtime::{CognitionCell, SendError, SimHandle};

pub async fn run(
    sim: SimHandle,
    registry: Arc<Registry>,
    cfg: CognitionConfig,
    cell: CognitionCell,
    audit: crate::audit::Audit,
    mut stop: oneshot::Receiver<()>,
) {
    cell.update(|c| {
        c.enabled = cfg.enabled;
        c.default_model = registry.default_model().to_string();
        c.tokens_per_day = cfg.tokens_per_day;
    });
    if !cfg.enabled {
        tracing::info!("cognition disabled; routine goals only");
        let _ = stop.await;
        return;
    }
    tracing::info!(
        default_model = registry.default_model(),
        max_concurrent = cfg.max_concurrent,
        "cognition scheduler started"
    );
    let permits = Arc::new(Semaphore::new(cfg.max_concurrent));
    let timeout = Duration::from_secs(cfg.timeout_secs);
    let mut interval = tokio::time::interval(Duration::from_millis(cfg.poll_ms));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut day = sim.status.borrow().day;
    loop {
        tokio::select! {
            _ = interval.tick() => {}
            _ = &mut stop => break,
        }
        let today = sim.status.borrow().day;
        if today != day {
            day = today;
            cell.update(|c| c.tokens_today = 0);
        }
        let free = permits.available_permits();
        if free == 0 {
            continue;
        }
        let requests = match sim.deliberation_requests(free, cfg.cooldown_days).await {
            Ok(r) => r,
            Err(SendError::Busy) => continue,
            Err(SendError::Stopped) => break,
        };
        for req in requests {
            let spent = cell.get().map_or(0, |c| c.tokens_today);
            if cfg.tokens_per_day > 0 && spent >= cfg.tokens_per_day {
                cell.update(|c| c.skipped += 1);
                audit.skipped(&req, None, "the day's token budget is spent");
                continue;
            }
            let Some((model_id, backend)) = registry.resolve(req.model.as_deref()) else {
                cell.update(|c| c.skipped += 1);
                audit.skipped(&req, None, "no model available for this person");
                continue;
            };
            let model_id = model_id.to_string();
            let Ok(permit) = permits.clone().try_acquire_owned() else {
                cell.update(|c| c.skipped += 1);
                audit.skipped(&req, Some(&model_id), "no free slot for another call");
                continue;
            };
            cell.update(|c| c.in_flight += 1);
            let (sim, cell, audit) = (sim.clone(), cell.clone(), audit.clone());
            tokio::spawn(async move {
                let (outcome, transcript) = srishti_cognition::think_traced(
                    backend.as_ref(),
                    &model_id,
                    &req,
                    timeout,
                    tokio::time::sleep(timeout),
                )
                .await;
                let tokens = u64::from(outcome.tokens_in) + u64::from(outcome.tokens_out);
                let failed = outcome.result.is_err();
                let verdict = sim.deliberate(outcome.clone()).await;
                audit.finished(&req, &outcome, transcript, verdict.as_ref().ok());
                let adopted = verdict.map(|v| v.adopted);
                cell.update(|c| {
                    c.in_flight = c.in_flight.saturating_sub(1);
                    c.tokens_today += tokens;
                    c.tokens_total += tokens;
                    match adopted {
                        _ if failed => c.failed += 1,
                        Ok(true) => c.accepted += 1,
                        Ok(false) => c.rejected += 1,
                        Err(_) => c.skipped += 1,
                    }
                });
                drop(permit);
            });
        }
    }
    tracing::info!("cognition scheduler stopped");
}
