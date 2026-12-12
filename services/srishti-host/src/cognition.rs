//! Deliberation scheduler (M3b). Asks the simulation who wants to think, calls models with
//! bounded concurrency, a timeout, a per-day token budget and a monthly ₹ cap, falls back
//! through other models when one fails, and hands outcomes back.
//!
//! The simulation never waits on a model: it keeps running on routine goals, and any answer
//! that arrives late is validated against the world as it is then. When a provider is down,
//! slow or over budget, people simply carry on with their routine goals (tier 0/1).

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use srishti_cognition::{Backend, CognitionConfig, Failure, FailureKind, Health, Registry};
use srishti_domain::DeliberationRequest;
use srishti_protocol::ModelHealthStatus;
use tokio::sync::{Semaphore, oneshot};

use crate::audit::{Attempt, Audit};
use crate::budget::Budget;
use crate::runtime::{CognitionCell, SendError, SimHandle};

type SharedHealth = Arc<Mutex<Health>>;

fn lock(h: &SharedHealth) -> MutexGuard<'_, Health> {
    h.lock().unwrap_or_else(|p| p.into_inner())
}

pub async fn run(
    sim: SimHandle,
    registry: Arc<Registry>,
    cfg: CognitionConfig,
    cell: CognitionCell,
    audit: Audit,
    budget: Budget,
    mut stop: oneshot::Receiver<()>,
) {
    cell.update(|c| {
        c.enabled = cfg.enabled;
        c.default_model = registry.default_model().to_string();
        c.tokens_per_day = cfg.tokens_per_day;
        c.fallback = registry.fallback().to_vec();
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
    let health: SharedHealth = Arc::new(Mutex::new(Health::new(
        Duration::from_secs(cfg.rate_limit_cooldown_secs),
        Duration::from_secs(cfg.credit_cooldown_secs),
    )));
    let mut day = sim.status.borrow().day;
    loop {
        tokio::select! {
            _ = interval.tick() => {}
            _ = &mut stop => break,
        }
        let report = lock(&health).report(Instant::now());
        cell.update(|c| {
            c.models = report
                .into_iter()
                .map(|m| ModelHealthStatus {
                    id: m.id,
                    strikes: m.strikes,
                    resting_secs: m.resting_secs,
                    last_failure: m.last_failure,
                })
                .collect();
        });
        budget.publish();
        let today = sim.status.borrow().day;
        if today != day {
            day = today;
            cell.update(|c| c.tokens_today = 0);
        }
        let free = permits.available_permits();
        if free == 0 {
            continue;
        }
        let requests = match sim
            .deliberation_requests(free, cfg.cooldown_days, cfg.ceiling_factor)
            .await
        {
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
            let over_cap = budget.exhausted();
            let now = Instant::now();
            let chain = {
                let h = lock(&health);
                registry.chain(req.model.as_deref(), |s| {
                    h.available(&s.id, now) && !(over_cap && s.is_paid())
                })
            };
            let intended = registry
                .resolve(req.model.as_deref())
                .map(|(id, _)| id.to_string());
            let Some((first, _)) = chain.first() else {
                let why = if intended.is_none() {
                    "no model available for this person"
                } else if over_cap {
                    "the monthly spend cap is reached and no free model is available"
                } else {
                    "every model for this person is resting after failures"
                };
                cell.update(|c| c.skipped += 1);
                audit.skipped(&req, None, why);
                continue;
            };
            let Ok(permit) = permits.clone().try_acquire_owned() else {
                cell.update(|c| c.skipped += 1);
                audit.skipped(&req, Some(first), "no free slot for another call");
                continue;
            };
            cell.update(|c| c.in_flight += 1);
            let job = Job {
                sim: sim.clone(),
                registry: registry.clone(),
                cell: cell.clone(),
                audit: audit.clone(),
                budget: budget.clone(),
                health: health.clone(),
                timeout,
            };
            tokio::spawn(async move {
                job.run(req, intended, chain).await;
                drop(permit);
            });
        }
    }
    tracing::info!("cognition scheduler stopped");
}

/// One deliberation: try each model in the chain until one gives a usable answer. Every
/// attempt is audited and counted against the monthly spend; only the last one goes to the
/// simulation.
struct Job {
    sim: SimHandle,
    registry: Arc<Registry>,
    cell: CognitionCell,
    audit: Audit,
    budget: Budget,
    health: SharedHealth,
    timeout: Duration,
}

impl Job {
    /// `intended` is the person's own model, or the default: a call to any other model is
    /// recorded as a fallback from it.
    async fn run(
        self,
        req: DeliberationRequest,
        intended: Option<String>,
        chain: Vec<(String, Arc<dyn Backend>)>,
    ) {
        let mut tokens = 0u64;
        let mut failed = true;
        let mut adopted = Err(());
        for (i, (model_id, backend)) in chain.iter().enumerate() {
            let (outcome, transcript) = srishti_cognition::think_traced(
                backend.as_ref(),
                model_id,
                &req,
                self.timeout,
                tokio::time::sleep(self.timeout),
            )
            .await;
            tokens += u64::from(outcome.tokens_in) + u64::from(outcome.tokens_out);
            let cost_inr = self
                .registry
                .spec(model_id)
                .map_or(0.0, |s| s.cost_inr(outcome.tokens_in, outcome.tokens_out));
            self.budget.add(cost_inr);
            let kind = match transcript.failure {
                None => None,
                Some(Failure::Timeout) => Some(FailureKind::Timeout),
                Some(Failure::Unparsable) => Some(FailureKind::Unusable),
                Some(Failure::Error) => Some(FailureKind::of_error(
                    outcome.result.as_ref().err().map_or("", String::as_str),
                )),
            };
            {
                let mut h = lock(&self.health);
                match (kind, &outcome.result) {
                    (None, _) => h.succeeded(model_id),
                    (Some(k), Err(why)) => h.failed(model_id, k, why, Instant::now()),
                    (Some(k), Ok(_)) => h.failed(model_id, k, "failed", Instant::now()),
                }
            }
            let fallback_from = intended.clone().filter(|f| f != model_id);
            let next = chain.get(i + 1).map(|(id, _)| id.clone());
            if kind.is_some() && next.is_some() {
                tracing::debug!(model = %model_id, next = ?next, "model failed; trying the next one");
                self.audit.finished(
                    &req,
                    &outcome,
                    transcript,
                    None,
                    Attempt {
                        cost_inr,
                        fallback_from,
                        next,
                    },
                );
                continue;
            }
            failed = outcome.result.is_err();
            let verdict = self.sim.deliberate(outcome.clone()).await;
            self.audit.finished(
                &req,
                &outcome,
                transcript,
                verdict.as_ref().ok(),
                Attempt {
                    cost_inr,
                    fallback_from,
                    next: None,
                },
            );
            adopted = verdict.map(|v| v.adopted).map_err(|_| ());
            break;
        }
        self.cell.update(|c| {
            c.in_flight = c.in_flight.saturating_sub(1);
            c.tokens_today += tokens;
            c.tokens_total += tokens;
            match adopted {
                _ if failed => c.failed += 1,
                Ok(true) => c.accepted += 1,
                Ok(false) => c.rejected += 1,
                Err(()) => c.skipped += 1,
            }
        });
    }
}
