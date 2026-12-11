//! Srishti Agent Runtime (spec 14): turns a [`DeliberationRequest`] into a
//! [`DeliberationOutcome`] by asking a model, offline or through Rig.
//!
//! This crate never touches the world. It builds a bounded prompt from the context the
//! simulation prepared, calls a backend with a timeout, and parses the reply into a typed
//! proposal. The simulation validates the proposal and records the outcome.
//!
//! Provider keys are read from environment variables named in the registry, server side
//! only. They are never serialised, logged or sent to observers.

pub mod health;
pub mod prompt;
pub mod registry;
mod rig_backend;
pub mod scripted;

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use srishti_domain::{DeliberationOutcome, DeliberationRequest};

pub use health::{FailureKind, Health, ModelHealth};
pub use registry::{
    AuditConfig, CognitionConfig, ModelInfo, ModelSpec, Provider, Registry, openrouter_id,
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A model's reply and what it cost.
#[derive(Debug, Clone, Default)]
pub struct Completion {
    /// The answer text: every text part of the reply, joined. Empty when the model gave none.
    pub text: String,
    /// Reasoning the provider returned beside the answer. Never parsed unless `text` is empty.
    pub reasoning: String,
    /// Why the reply ended, in the provider's words: "stop", "length", "content_filter", ...
    pub finish_reason: Option<String>,
    /// The provider's response document as JSON, for the audit when the reply was unusable.
    pub raw: Option<String>,
    pub tokens_in: u32,
    pub tokens_out: u32,
    /// The model that actually answered, as the provider reports it (OpenRouter may route
    /// to a fallback).
    pub model: Option<String>,
}

impl Completion {
    fn cut_by_length(&self) -> bool {
        self.finish_reason.as_deref() == Some("length")
    }
}

/// One way of thinking: a remote model through Rig, or the offline scripted mind.
pub trait Backend: Send + Sync {
    fn complete<'a>(
        &'a self,
        system: &'a str,
        user: &'a str,
        request: &'a DeliberationRequest,
    ) -> BoxFuture<'a, Result<Completion, String>>;
}

/// What was sent and received in one call, for the audit log.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Transcript {
    pub system: String,
    /// The prompt of the last attempt (a retry carries a stricter instruction at the end).
    pub user: String,
    /// The answer text of the last attempt, exactly as received (possibly empty).
    pub reply: Option<String>,
    /// Reasoning the provider returned with the last attempt, if any.
    pub reasoning: Option<String>,
    pub finish_reason: Option<String>,
    /// The provider's response document, kept only when the reply could not be used.
    pub raw: Option<String>,
    /// Requests sent: 1, or 2 when the first reply was unreadable and was retried.
    pub attempts: u8,
    /// The first attempt's answer text, when there was a retry.
    pub first_reply: Option<String>,
    /// True when the proposal was read from the reasoning because the answer text was empty.
    pub from_reasoning: bool,
    /// Tokens over all attempts.
    pub tokens_in: u32,
    pub tokens_out: u32,
    /// Why no proposal came of it, when none did.
    pub failure: Option<Failure>,
    /// The model that answered, as the provider reported it.
    pub answered_by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Timeout,
    Error,
    Unparsable,
}

/// Ask `backend` to deliberate for one person. Never panics and never exceeds `timeout`;
/// every failure becomes an outcome the simulation can record.
pub async fn think(
    backend: &dyn Backend,
    model_id: &str,
    request: &DeliberationRequest,
    timeout: Duration,
    sleep: impl Future<Output = ()>,
) -> DeliberationOutcome {
    think_traced(backend, model_id, request, timeout, sleep)
        .await
        .0
}

/// [`think`], also returning the prompts and the raw reply.
///
/// An unreadable reply is retried once with a stricter instruction, inside the same timeout,
/// unless the model ran out of output tokens before answering: asking again with the same
/// budget would fail the same way, so the failure names the fix instead.
pub async fn think_traced(
    backend: &dyn Backend,
    model_id: &str,
    request: &DeliberationRequest,
    timeout: Duration,
    sleep: impl Future<Output = ()>,
) -> (DeliberationOutcome, Transcript) {
    let system = prompt::system_prompt();
    let user = prompt::user_prompt(request);
    let started = Instant::now();
    let mut transcript = Transcript {
        system,
        user,
        ..Transcript::default()
    };
    let (result, tokens_in, tokens_out) =
        match select_timeout(attempts(backend, request, &mut transcript), sleep).await {
            Some(r) => r,
            None => {
                transcript.failure = Some(Failure::Timeout);
                let (i, o) = (transcript.tokens_in, transcript.tokens_out);
                (
                    Err(format!("no answer within {}s", timeout.as_secs())),
                    i,
                    o,
                )
            }
        };
    let latency_ms = started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    if let Err(e) = &result {
        tracing::debug!(entity = request.entity.0, model = model_id, error = %e, "deliberation failed");
    }
    let outcome = DeliberationOutcome {
        entity: request.entity,
        trigger: request.trigger,
        model: model_id.to_string(),
        prompt_version: prompt::PROMPT_VERSION,
        tokens_in,
        tokens_out,
        latency_ms,
        result,
    };
    (outcome, transcript)
}

type Attempted = (Result<srishti_domain::Proposal, String>, u32, u32);

/// One request, and a second if the first reply was unreadable. Fills `transcript` as it
/// goes so a timeout still leaves what arrived.
async fn attempts(
    backend: &dyn Backend,
    request: &DeliberationRequest,
    t: &mut Transcript,
) -> Attempted {
    let mut user = t.user.clone();
    loop {
        t.attempts += 1;
        let reply = backend.complete(&t.system, &user, request).await;
        let c = match reply {
            Ok(c) => c,
            Err(e) => {
                t.failure = Some(Failure::Error);
                return (
                    Err(format!("model error: {}", short(&e))),
                    t.tokens_in,
                    t.tokens_out,
                );
            }
        };
        t.tokens_in = t.tokens_in.saturating_add(c.tokens_in);
        t.tokens_out = t.tokens_out.saturating_add(c.tokens_out);
        if t.attempts > 1 {
            t.first_reply = t.reply.take();
        }
        t.user = user.clone();
        t.reply = Some(c.text.clone());
        t.reasoning = (!c.reasoning.trim().is_empty()).then(|| c.reasoning.clone());
        t.answered_by = c.model.clone();
        t.finish_reason = c.finish_reason.clone();
        t.raw = None;
        t.failure = None;
        let mut parsed = prompt::parse_proposal(&c.text, &request.context);
        if parsed.is_err() && c.text.trim().is_empty() && !c.reasoning.trim().is_empty() {
            // Some providers put the whole answer in the reasoning field.
            if let Ok(p) = prompt::parse_proposal(&c.reasoning, &request.context) {
                t.from_reasoning = true;
                parsed = Ok(p);
            }
        }
        let err = match parsed {
            Ok(p) => return (Ok(p), t.tokens_in, t.tokens_out),
            Err(e) => e,
        };
        t.failure = Some(Failure::Unparsable);
        t.raw = c.raw.clone();
        let empty = c.text.trim().is_empty();
        if empty && c.cut_by_length() {
            let why = if c.reasoning.trim().is_empty() {
                "the model ran out of output tokens before answering"
            } else {
                "the model spent its output tokens reasoning and never answered"
            };
            return (
                Err(format!(
                    "{why} (finish_reason=length, {} tokens out); raise max_output_tokens or set \
reasoning = \"off\" or \"low\" for this model",
                    c.tokens_out
                )),
                t.tokens_in,
                t.tokens_out,
            );
        }
        let err = match (&c.finish_reason, empty) {
            (Some(f), true) => format!("{err} (finish_reason={f})"),
            _ => err,
        };
        if t.attempts >= 2 {
            return (
                Err(format!("{err}, after a retry")),
                t.tokens_in,
                t.tokens_out,
            );
        }
        user = prompt::retry_prompt(&t.user, &err);
    }
}

/// Race `fut` against `sleep` without depending on a runtime here.
async fn select_timeout<T>(
    fut: impl Future<Output = T>,
    sleep: impl Future<Output = ()>,
) -> Option<T> {
    use std::task::Poll;
    let mut fut = std::pin::pin!(fut);
    let mut sleep = std::pin::pin!(sleep);
    std::future::poll_fn(|cx| {
        if let Poll::Ready(v) = fut.as_mut().poll(cx) {
            return Poll::Ready(Some(v));
        }
        if sleep.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}

/// Errors can echo request details; keep what is recorded short.
fn short(s: &str) -> String {
    srishti_domain::cognition::clean_text(s)
        .chars()
        .take(160)
        .collect()
}
