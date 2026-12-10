//! Srishti Agent Runtime (spec 14): turns a [`DeliberationRequest`] into a
//! [`DeliberationOutcome`] by asking a model, offline or through Rig.
//!
//! This crate never touches the world. It builds a bounded prompt from the context the
//! simulation prepared, calls a backend with a timeout, and parses the reply into a typed
//! proposal. The simulation validates the proposal and records the outcome.
//!
//! Provider keys are read from environment variables named in the registry, server side
//! only. They are never serialised, logged or sent to observers.

pub mod prompt;
pub mod registry;
mod rig_backend;
pub mod scripted;

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use srishti_domain::{DeliberationOutcome, DeliberationRequest};

pub use registry::{AuditConfig, CognitionConfig, ModelInfo, ModelSpec, Provider, Registry};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A model's reply text and what it cost.
#[derive(Debug, Clone, Default)]
pub struct Completion {
    pub text: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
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
#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
    pub system: String,
    pub user: String,
    /// The raw reply, when the model answered.
    pub reply: Option<String>,
    /// Why no proposal came of it, when none did.
    pub failure: Option<Failure>,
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
    let call = backend.complete(&system, &user, request);
    let reply = select_timeout(call, sleep).await;
    let latency_ms = started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    let mut transcript = Transcript {
        system,
        user,
        reply: None,
        failure: None,
    };
    let (result, tokens_in, tokens_out) = match reply {
        None => {
            transcript.failure = Some(Failure::Timeout);
            (
                Err(format!("no answer within {}s", timeout.as_secs())),
                0,
                0,
            )
        }
        Some(Err(e)) => {
            transcript.failure = Some(Failure::Error);
            (Err(format!("model error: {}", short(&e))), 0, 0)
        }
        Some(Ok(c)) => {
            let parsed = prompt::parse_proposal(&c.text, &request.context);
            if parsed.is_err() {
                transcript.failure = Some(Failure::Unparsable);
            }
            transcript.reply = Some(c.text);
            (parsed, c.tokens_in, c.tokens_out)
        }
    };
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
