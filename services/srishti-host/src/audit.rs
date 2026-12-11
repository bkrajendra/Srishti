//! Model call audit log. The cognition scheduler hands each finished (or skipped) call to a
//! bounded queue; one writer task stores them in batches and keeps each world's log within
//! `keep_calls`. Recording never blocks or slows deliberation: when the writer lags, records
//! are dropped and counted. Provider keys are scrubbed from everything kept.

use std::sync::Arc;
use std::time::Duration;

use srishti_cognition::{AuditConfig, Failure, Provider, Registry, Transcript};
use srishti_domain::{CallOutcome, DeliberationOutcome, DeliberationRequest, LlmCall};
use srishti_persistence::{Repository, WorldRepository};
use tokio::sync::mpsc;

use crate::runtime::{CognitionCell, Verdict};

const QUEUE: usize = 1024;
const BATCH: usize = 64;
/// Records written between two retention passes.
const PRUNE_EVERY: u64 = 200;

/// Where a call sits in its fallback chain, and what it cost.
#[derive(Debug, Clone, Default)]
pub struct Attempt {
    pub cost_inr: f64,
    /// The person's own model (or the default), when this call went to another one.
    pub fallback_from: Option<String>,
    /// The model tried next, when this one failed and the chain goes on.
    pub next: Option<String>,
}

#[derive(Clone)]
pub struct Audit {
    tx: Option<mpsc::Sender<LlmCall>>,
    cfg: AuditConfig,
    registry: Arc<Registry>,
    cell: CognitionCell,
}

impl Audit {
    /// Start the writer, unless the audit log is turned off.
    pub fn start(
        cfg: AuditConfig,
        registry: Arc<Registry>,
        cell: CognitionCell,
        repo: Arc<Repository>,
        world_id: String,
    ) -> (Self, Option<tokio::task::JoinHandle<()>>) {
        if !cfg.enabled {
            return (
                Self {
                    tx: None,
                    cfg,
                    registry,
                    cell,
                },
                None,
            );
        }
        let (tx, rx) = mpsc::channel(QUEUE);
        let task = tokio::spawn(write(rx, repo, world_id, cfg.keep_calls, cell.clone()));
        (
            Self {
                tx: Some(tx),
                cfg,
                registry,
                cell,
            },
            Some(task),
        )
    }

    /// Queue a record. Never waits.
    fn push(&self, call: LlmCall) {
        let Some(tx) = &self.tx else { return };
        if call.provider == Provider::Scripted.as_str() && !self.cfg.include_scripted {
            return;
        }
        if tx.try_send(call).is_err() {
            self.cell.update(|c| c.audit_dropped += 1);
        }
    }

    fn base(&self, req: &DeliberationRequest, model: &str) -> LlmCall {
        let (provider, model_name) = self
            .registry
            .describe(model)
            .map_or(("unknown", ""), |(p, m)| (p.as_str(), m));
        LlmCall {
            id: 0,
            entity: req.entity,
            name: req.context.name.clone(),
            trigger: req.trigger,
            tick: req.tick,
            applied_tick: None,
            wall_ms: crate::now_ms(),
            model: model.to_string(),
            provider: provider.into(),
            model_name: model_name.into(),
            prompt_version: srishti_cognition::prompt::PROMPT_VERSION,
            outcome: CallOutcome::Skipped,
            tokens_in: 0,
            tokens_out: 0,
            latency_ms: 0,
            goal: None,
            target: None,
            detail: String::new(),
            system_prompt: None,
            user_prompt: None,
            response: None,
            reasoning: None,
            raw_response: None,
            first_response: None,
            finish_reason: None,
            attempts: 0,
            from_reasoning: false,
            redacted: !self.cfg.record_text,
            cost_inr: 0.0,
            answered_by: None,
            fallback_from: None,
        }
    }

    /// A request that was never sent: over budget, no model, no free slot.
    pub fn skipped(&self, req: &DeliberationRequest, model: Option<&str>, why: &str) {
        let model = model.unwrap_or(req.model.as_deref().unwrap_or("none"));
        let mut call = self.base(req, model);
        call.detail = why.into();
        self.push(call);
    }

    /// A finished call, with what the simulation made of it (None if it had stopped, or if
    /// the call failed and the next model in the chain is being tried).
    pub fn finished(
        &self,
        req: &DeliberationRequest,
        outcome: &DeliberationOutcome,
        transcript: Transcript,
        verdict: Option<&Verdict>,
        attempt: Attempt,
    ) {
        let mut call = self.base(req, &outcome.model);
        call.cost_inr = attempt.cost_inr;
        call.fallback_from = attempt.fallback_from;
        call.answered_by = transcript
            .answered_by
            .clone()
            .filter(|m| *m != call.model_name);
        call.tokens_in = outcome.tokens_in;
        call.tokens_out = outcome.tokens_out;
        call.latency_ms = outcome.latency_ms;
        call.prompt_version = outcome.prompt_version;
        call.finish_reason = transcript.finish_reason.clone();
        call.attempts = transcript.attempts;
        call.from_reasoning = transcript.from_reasoning;
        if let Ok(p) = &outcome.result {
            call.goal = Some(p.goal);
            call.target = p.target;
        }
        call.outcome = match (transcript.failure, verdict) {
            (Some(Failure::Timeout), _) => CallOutcome::Timeout,
            (Some(Failure::Error), _) => CallOutcome::Error,
            (Some(Failure::Unparsable), _) => CallOutcome::Unparsable,
            (None, Some(v)) if v.adopted => CallOutcome::Accepted,
            (None, _) => CallOutcome::Rejected,
        };
        call.applied_tick = verdict.map(|v| v.tick);
        call.detail = match (&outcome.result, verdict) {
            (Err(e), _) => e.clone(),
            (Ok(_), Some(v)) => v.text.clone(),
            (Ok(_), None) => "the world stopped before the answer arrived".into(),
        };
        if let Some(next) = &attempt.next {
            call.detail = format!("{}; trying {next} next", call.detail);
        }
        call.detail = self.registry.scrub(&call.detail);
        if self.cfg.record_text {
            let max = self.cfg.max_text_bytes;
            let mut cut = false;
            let mut keep = |s: String| {
                let (s, c) = cap(self.registry.scrub(&s), max);
                cut |= c;
                s
            };
            call.system_prompt = Some(keep(transcript.system));
            call.user_prompt = Some(keep(transcript.user));
            call.response = transcript.reply.map(&mut keep);
            call.reasoning = transcript.reasoning.map(&mut keep);
            call.raw_response = transcript.raw.map(&mut keep);
            call.first_response = transcript.first_reply.map(&mut keep);
            call.redacted = cut;
        }
        self.push(call);
    }
}

/// Cut `s` to at most `max` bytes on a character boundary.
pub fn cap(mut s: String, max: usize) -> (String, bool) {
    if s.len() <= max {
        return (s, false);
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s.truncate(end);
    s.push('…');
    (s, true)
}

async fn write(
    mut rx: mpsc::Receiver<LlmCall>,
    repo: Arc<Repository>,
    world_id: String,
    keep: u64,
    cell: CognitionCell,
) {
    let mut since_prune = 0u64;
    let mut batch = Vec::with_capacity(BATCH);
    while rx.recv_many(&mut batch, BATCH).await > 0 {
        let n = batch.len() as u64;
        match repo.record_llm_calls(&world_id, &batch).await {
            Ok(()) => {
                cell.update(|c| c.audit_recorded += n);
                since_prune += n;
            }
            Err(e) => {
                tracing::warn!(error = %e, calls = n, "could not store model call audit records");
                cell.update(|c| c.audit_dropped += n);
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
        batch.clear();
        if since_prune >= PRUNE_EVERY {
            since_prune = 0;
            match repo.prune_llm_calls(&world_id, keep).await {
                Ok(0) => {}
                Ok(gone) => tracing::debug!(gone, "pruned model call audit log"),
                Err(e) => tracing::warn!(error = %e, "could not prune model call audit log"),
            }
        }
    }
    // Shutdown: keep the log within bounds.
    let _ = repo.prune_llm_calls(&world_id, keep).await;
}

#[cfg(test)]
mod tests {
    use super::cap;

    #[test]
    fn cap_respects_char_boundaries() {
        assert_eq!(cap("abc".into(), 5), ("abc".into(), false));
        let (s, cut) = cap("ééé".into(), 3);
        assert!(cut);
        assert_eq!(s, "é…");
    }
}
