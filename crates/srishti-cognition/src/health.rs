//! Per-model health for the fallback chain. A model that is rate-limited or out of credits
//! is left alone for a while; one that keeps timing out or failing is rested briefly. A
//! success clears its record. Pure logic over an `Instant` clock, so it is easy to test.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Why a call failed, as far as choosing the next model goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// HTTP 429 or a rate-limit message.
    RateLimited,
    /// HTTP 402, no credits, or a quota or key limit.
    NoCredits,
    Timeout,
    /// Any other provider error.
    Error,
    /// The model answered, but nothing usable.
    Unusable,
}

impl FailureKind {
    /// Read a provider error message.
    pub fn of_error(message: &str) -> Self {
        let m = message.to_ascii_lowercase();
        if m.contains("429")
            || m.contains("rate limit")
            || m.contains("rate-limit")
            || m.contains("too many requests")
        {
            FailureKind::RateLimited
        } else if m.contains("402")
            || m.contains("credit")
            || m.contains("quota")
            || m.contains("insufficient")
            || m.contains("payment required")
        {
            FailureKind::NoCredits
        } else {
            FailureKind::Error
        }
    }
}

/// What observers see about a model's health.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelHealth {
    pub id: String,
    /// Failures in a row.
    pub strikes: u32,
    /// Seconds until it is tried again; 0 when it is available.
    pub resting_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_failure: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Record {
    strikes: u32,
    until: Option<Instant>,
    last: Option<String>,
}

/// Failures in a row before a timing-out or erroring model is rested.
const REST_AFTER: u32 = 3;
const REST: Duration = Duration::from_secs(120);
/// Longest rest after repeated rate limits.
const MAX_RATE_REST: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone)]
pub struct Health {
    models: BTreeMap<String, Record>,
    rate_limit: Duration,
    credits: Duration,
}

impl Health {
    pub fn new(rate_limit: Duration, credits: Duration) -> Self {
        Self {
            models: BTreeMap::new(),
            rate_limit,
            credits,
        }
    }

    /// Whether `id` may be tried now.
    pub fn available(&self, id: &str, now: Instant) -> bool {
        self.models
            .get(id)
            .and_then(|r| r.until)
            .is_none_or(|u| now >= u)
    }

    pub fn succeeded(&mut self, id: &str) {
        self.models.remove(id);
    }

    pub fn failed(&mut self, id: &str, kind: FailureKind, why: &str, now: Instant) {
        let r = self.models.entry(id.to_string()).or_default();
        r.strikes += 1;
        r.last = Some(why.chars().take(160).collect());
        let rest = match kind {
            // Back off harder each time: 1x, 2x, 4x ... up to 15 minutes.
            FailureKind::RateLimited => Some(
                (self.rate_limit * 2u32.saturating_pow(r.strikes.saturating_sub(1).min(10)))
                    .min(MAX_RATE_REST.max(self.rate_limit)),
            ),
            FailureKind::NoCredits => Some(self.credits),
            FailureKind::Timeout | FailureKind::Error if r.strikes >= REST_AFTER => Some(REST),
            _ => None,
        };
        if let Some(d) = rest {
            r.until = Some(now + d);
        }
    }

    pub fn report(&self, now: Instant) -> Vec<ModelHealth> {
        self.models
            .iter()
            .map(|(id, r)| ModelHealth {
                id: id.clone(),
                strikes: r.strikes,
                resting_secs: r
                    .until
                    .map_or(0, |u| u.saturating_duration_since(now).as_secs()),
                last_failure: r.last.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_classified() {
        assert_eq!(
            FailureKind::of_error("HTTP 429 Too Many Requests"),
            FailureKind::RateLimited
        );
        assert_eq!(
            FailureKind::of_error("Rate limit exceeded: free-models-per-day"),
            FailureKind::RateLimited
        );
        assert_eq!(
            FailureKind::of_error("402 Payment Required"),
            FailureKind::NoCredits
        );
        assert_eq!(
            FailureKind::of_error("Insufficient credits"),
            FailureKind::NoCredits
        );
        assert_eq!(
            FailureKind::of_error("connection reset"),
            FailureKind::Error
        );
    }

    #[test]
    fn rate_limits_back_off_and_success_clears() {
        let t0 = Instant::now();
        let mut h = Health::new(Duration::from_secs(60), Duration::from_secs(3600));
        h.failed("a", FailureKind::RateLimited, "429", t0);
        assert!(!h.available("a", t0 + Duration::from_secs(59)));
        assert!(h.available("a", t0 + Duration::from_secs(60)));
        h.failed("a", FailureKind::RateLimited, "429", t0);
        assert!(!h.available("a", t0 + Duration::from_secs(119)));
        h.succeeded("a");
        assert!(h.available("a", t0));
        h.failed("b", FailureKind::NoCredits, "402", t0);
        assert!(!h.available("b", t0 + Duration::from_secs(3599)));
        // Two timeouts are tolerated, the third rests the model.
        for _ in 0..2 {
            h.failed("c", FailureKind::Timeout, "slow", t0);
        }
        assert!(h.available("c", t0));
        h.failed("c", FailureKind::Timeout, "slow", t0);
        assert!(!h.available("c", t0 + Duration::from_secs(60)));
        h.failed("d", FailureKind::Unusable, "empty", t0);
        assert!(h.available("d", t0));
        assert_eq!(h.report(t0).len(), 3, "a success clears the record");
    }
}
