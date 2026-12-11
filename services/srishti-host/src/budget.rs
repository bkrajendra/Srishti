//! Monthly spend on priced models, and the cap on it. Spend is counted per world for the
//! calendar month in UTC, kept in the database so it survives restarts, and reset when the
//! month turns. At the cap the scheduler skips priced models; free ones still run. Calls
//! already in flight when the cap is reached still finish, so spend can pass the cap by
//! what those calls cost.

use std::sync::{Arc, Mutex};

use srishti_persistence::{LlmBudget, Repository, WorldRepository};
use tokio::sync::watch;

use crate::runtime::CognitionCell;

const MICRO: f64 = 1_000_000.0;

#[derive(Clone)]
pub struct Budget {
    state: Arc<Mutex<LlmBudget>>,
    /// The cap from the file or env, in micro-rupees; 0 = no cap.
    config_cap: u64,
    saves: watch::Sender<LlmBudget>,
    repo: Arc<Repository>,
    world_id: String,
    cell: CognitionCell,
}

fn to_micro(inr: f64) -> u64 {
    if inr.is_finite() && inr > 0.0 {
        (inr * MICRO).round() as u64
    } else {
        0
    }
}

/// "YYYY-MM" for a Unix time in milliseconds, UTC.
pub fn month_of(ms: i64) -> String {
    // Days to civil date (Howard Hinnant's algorithm).
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}")
}

impl Budget {
    /// Load this world's record and start the writer that saves changes.
    pub async fn start(
        repo: Arc<Repository>,
        world_id: String,
        config_cap_inr: f64,
        cell: CognitionCell,
    ) -> anyhow::Result<(Self, tokio::task::JoinHandle<()>)> {
        let month = month_of(crate::now_ms());
        let mut state = repo.llm_budget(&world_id).await?.unwrap_or_default();
        if state.month != month {
            state.month = month;
            state.spent_micro_inr = 0;
        }
        let (saves, rx) = watch::channel(state.clone());
        let task = tokio::spawn(save_loop(rx, repo.clone(), world_id.clone()));
        let budget = Self {
            state: Arc::new(Mutex::new(state)),
            config_cap: to_micro(config_cap_inr),
            saves,
            repo,
            world_id,
            cell,
        };
        budget.publish();
        Ok((budget, task))
    }

    fn with<T>(&self, f: impl FnOnce(&mut LlmBudget) -> T) -> T {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let month = month_of(crate::now_ms());
        if s.month != month {
            s.month = month;
            s.spent_micro_inr = 0;
        }
        f(&mut s)
    }

    fn cap_of(&self, s: &LlmBudget) -> u64 {
        s.cap_micro_inr.unwrap_or(self.config_cap)
    }

    /// True when a cap is set and this month's spend has reached it.
    pub fn exhausted(&self) -> bool {
        self.with(|s| {
            let cap = self.cap_of(s);
            cap > 0 && s.spent_micro_inr >= cap
        })
    }

    /// Count a call's cost.
    pub fn add(&self, inr: f64) {
        let micro = to_micro(inr);
        if micro == 0 {
            return;
        }
        let snap = self.with(|s| {
            s.spent_micro_inr = s.spent_micro_inr.saturating_add(micro);
            s.clone()
        });
        self.saves.send_replace(snap);
        self.publish();
    }

    /// Set the cap at runtime (0 = no cap), or None to go back to the configured cap. Saved
    /// before returning.
    pub async fn set_cap(&self, inr: Option<f64>) -> anyhow::Result<()> {
        let snap = self.with(|s| {
            s.cap_micro_inr = inr.map(to_micro);
            s.clone()
        });
        self.repo.save_llm_budget(&self.world_id, &snap).await?;
        self.saves.send_replace(snap);
        self.publish();
        Ok(())
    }

    /// Save the current record now (on shutdown).
    pub async fn flush(&self) -> anyhow::Result<()> {
        let snap = self.with(|s| s.clone());
        self.repo.save_llm_budget(&self.world_id, &snap).await?;
        Ok(())
    }

    /// Copy month, spend and cap into the cognition status.
    pub fn publish(&self) {
        let (month, spent, cap, admin) = self.with(|s| {
            (
                s.month.clone(),
                s.spent_micro_inr,
                self.cap_of(s),
                s.cap_micro_inr.is_some(),
            )
        });
        self.cell.update(|c| {
            c.month = month;
            c.spent_month_inr = spent as f64 / MICRO;
            c.monthly_cap_inr = cap as f64 / MICRO;
            c.cap_source = if admin { "admin" } else { "config" }.into();
        });
    }
}

/// Save the latest record whenever it changes; a burst of calls becomes one write.
async fn save_loop(mut rx: watch::Receiver<LlmBudget>, repo: Arc<Repository>, world_id: String) {
    while rx.changed().await.is_ok() {
        let snap = rx.borrow_and_update().clone();
        if let Err(e) = repo.save_llm_budget(&world_id, &snap).await {
            tracing::warn!(error = %e, "saving LLM spend failed; will retry on the next change");
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_are_utc_calendar_months() {
        assert_eq!(month_of(0), "1970-01");
        // 2026-12-31T23:59:59Z and one second later.
        assert_eq!(month_of(1_798_761_599_000), "2026-12");
        assert_eq!(month_of(1_798_761_600_000), "2027-01");
        // 2028-02-29 (leap day).
        assert_eq!(month_of(1_835_395_200_000), "2028-02");
    }

    #[test]
    fn rupees_round_to_micro() {
        assert_eq!(to_micro(1.5), 1_500_000);
        assert_eq!(to_micro(-3.0), 0);
        assert_eq!(to_micro(f64::NAN), 0);
    }
}
