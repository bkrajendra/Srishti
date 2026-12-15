//! HTTP and WebSocket interface. Read endpoints are open; state-changing endpoints require the
//! admin bearer token when one is configured.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use srishti_domain::EntityId;
use srishti_persistence::{Repository, WorldRepository};
use srishti_protocol::{
    ApiError, ClientMessage, DurabilityState, Envelope, InterventionModeRequest,
    PopulationLimitsRequest, ServerMessage, SpeedRequest, SpendCapRequest, StepRequest,
};
use tokio::sync::broadcast::error::RecvError;

use crate::runtime::{
    Act, ActRefused, Control, MAX_SPEED, MAX_STEP, MIN_SPEED, SendError, SimHandle,
};

#[derive(Clone)]
pub struct AppState {
    pub sim: SimHandle,
    pub repo: Arc<Repository>,
    pub world_id: String,
    pub admin_token: Option<Arc<str>>,
    pub registry: Arc<srishti_cognition::Registry>,
    pub budget: crate::budget::Budget,
}

pub fn router(state: AppState, web_dir: Option<&std::path::Path>) -> Router {
    let control = Router::new()
        .route("/v1/world/pause", post(pause))
        .route("/v1/world/resume", post(resume))
        .route("/v1/world/speed", post(speed))
        .route("/v1/world/step", post(step))
        .route("/v1/world/checkpoint", post(checkpoint))
        .route("/v1/world/interventions", post(intervene))
        .route("/v1/world/intervention-mode", post(intervention_mode))
        .route("/v1/agents/{id}/model", post(assign_model))
        .route("/v1/cognition/spend-cap", post(spend_cap))
        .route("/v1/world/population-limits", post(population_limits))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_admin));
    let api = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/v1/world", get(status))
        .route("/v1/world/terrain", get(terrain))
        .route("/v1/world/entities", get(entities))
        .route("/v1/world/entities/{id}", get(entity))
        .route("/v1/world/events", get(events))
        .route("/v1/world/chronicle", get(chronicle))
        .route("/v1/world/settlements", get(settlements))
        .route("/v1/world/economy", get(economy))
        .route("/v1/world/llm-calls", get(llm_calls))
        .route("/v1/world/llm-calls/{id}", get(llm_call))
        .route("/v1/agents/{id}/llm-calls", get(agent_llm_calls))
        .route("/v1/cognition/models", get(models))
        .merge(control)
        // JSON such as terrain and entities shrinks 5-10x; the stream below stays uncompressed.
        .layer(tower_http::compression::CompressionLayer::new())
        .route("/v1/world/stream", get(stream))
        .with_state(state);
    match web_dir {
        // Static observer app; unknown paths fall back to index.html for client-side routing.
        Some(dir) => api.merge(static_files(
            tower_http::services::ServeDir::new(dir)
                .precompressed_br()
                .precompressed_gzip()
                .fallback(tower_http::services::ServeFile::new(dir.join("index.html"))),
        )),
        None => api,
    }
}

/// Serves a static directory with cache headers: Vite's hashed `/assets/` never change, so
/// browsers keep them for a year; pages revalidate every time; the rest (models, audio,
/// images) for an hour, then revalidate by ETag. `.br` / `.gz` siblings made at build time
/// are sent when the browser accepts them.
fn static_files<S>(svc: S) -> Router
where
    S: tower::Service<Request, Error = std::convert::Infallible> + Clone + Send + Sync + 'static,
    S::Response: IntoResponse,
    S::Future: Send + 'static,
{
    Router::new()
        .fallback_service(svc)
        .layer(middleware::from_fn(cache_control))
}

async fn cache_control(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let mut res = next.run(req).await;
    let status = res.status();
    if status.is_success() || status == StatusCode::NOT_MODIFIED {
        let value = if path.starts_with("/assets/") {
            "public, max-age=31536000, immutable"
        } else if path.ends_with('/') || path.ends_with(".html") || !path.contains('.') {
            "no-cache"
        } else {
            "public, max-age=3600"
        };
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static(value),
        );
    }
    res
}

/// Puts the API and observer under `base_path` (e.g. `/live`) and, when given, a static
/// landing page at `/`. With an empty `base_path` the app is returned unchanged.
pub fn mount(app: Router, base_path: &str, site_dir: Option<&std::path::Path>) -> Router {
    use tower::ServiceExt as _;
    if base_path.is_empty() {
        return app;
    }
    let base: Arc<str> = base_path.into();
    let site = site_dir.map(|d| {
        static_files(
            tower_http::services::ServeDir::new(d)
                .precompressed_br()
                .precompressed_gzip(),
        )
    });
    let svc = tower::service_fn(move |mut req: axum::extract::Request| {
        let (base, app, site) = (base.clone(), app.clone(), site.clone());
        async move {
            let path = req.uri().path();
            // The observer resolves its API, stream and assets relative to the page, so
            // `/live` must become `/live/` before the page loads.
            if path == &*base {
                return Ok::<_, std::convert::Infallible>(
                    axum::response::Redirect::permanent(&format!("{base}/")).into_response(),
                );
            }
            if let Some(rest) = path.strip_prefix(&*base).filter(|r| r.starts_with('/')) {
                let uri = match req.uri().query() {
                    Some(q) => format!("{rest}?{q}"),
                    None => rest.to_owned(),
                };
                if let Ok(uri) = uri.parse() {
                    *req.uri_mut() = uri;
                    return app.oneshot(req).await;
                }
                return Ok(StatusCode::BAD_REQUEST.into_response());
            }
            match site {
                Some(site) => Ok(site.oneshot(req).await.into_response()),
                None => Ok(StatusCode::NOT_FOUND.into_response()),
            }
        }
    });
    Router::new().fallback_service(svc)
}

struct ApiFailure(StatusCode, String);

impl IntoResponse for ApiFailure {
    fn into_response(self) -> Response {
        (self.0, Json(ApiError { error: self.1 })).into_response()
    }
}

impl From<SendError> for ApiFailure {
    fn from(e: SendError) -> Self {
        ApiFailure(StatusCode::SERVICE_UNAVAILABLE, e.to_string())
    }
}

type ApiResult<T> = Result<T, ApiFailure>;

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn require_admin(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if let Some(token) = &state.admin_token {
        let presented = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("");
        if !constant_time_eq(presented.as_bytes(), token.as_bytes()) {
            return ApiFailure(StatusCode::UNAUTHORIZED, "admin token required".into())
                .into_response();
        }
    }
    next.run(req).await
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}

/// Ready when the world is loaded, the database answers and persistence has not failed.
async fn ready(State(s): State<AppState>) -> impl IntoResponse {
    let status = s.sim.status.borrow().clone();
    let db_ok = s.repo.ping().await.is_ok();
    let persist_ok = status.durability.state != DurabilityState::Failed;
    let ok = db_ok && persist_ok;
    let body = Json(json!({
        "ready": ok,
        "world": { "id": status.world_id, "paused": status.paused, "tick": status.tick },
        "database": { "backend": s.repo.backend().as_str(), "reachable": db_ok },
        "durability": status.durability,
        "cognition": { "default_model": s.registry.default_model() },
    }));
    (
        if ok {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        body,
    )
}

async fn metrics(State(s): State<AppState>) -> impl IntoResponse {
    let st = s.sim.status.borrow().clone();
    let backend = s.repo.backend().as_str();
    let mut out = String::new();
    let mut gauge = |name: &str, help: &str, value: String| {
        out.push_str(&format!(
            "# HELP {name} {help}\n# TYPE {name} gauge\n{name} {value}\n"
        ));
    };
    gauge(
        "srishti_world_tick",
        "Current logical tick",
        st.tick.to_string(),
    );
    gauge(
        "srishti_ticks_per_second",
        "Measured logical ticks per real second",
        st.measured_ticks_per_second.to_string(),
    );
    gauge(
        "srishti_speed_multiplier",
        "Configured speed multiplier",
        st.speed.to_string(),
    );
    gauge(
        "srishti_max_speed",
        "1 when running at maximum speed",
        u8::from(st.max_speed).to_string(),
    );
    gauge(
        "srishti_paused",
        "1 when the world clock is paused",
        u8::from(st.paused).to_string(),
    );
    gauge(
        "srishti_scheduler_dropped_ticks",
        "Ticks dropped because the host fell behind",
        st.dropped_ticks.to_string(),
    );
    gauge(
        "srishti_observers",
        "Connected WebSocket observers",
        st.observers.to_string(),
    );
    gauge("srishti_humans", "Living humans", st.humans.to_string());
    gauge(
        "srishti_settlements",
        "Settlements people live in",
        st.population.settlements.len().to_string(),
    );
    if let Some(c) = &st.cognition {
        gauge(
            "srishti_llm_audit_recorded_total",
            "Model calls written to the audit log",
            c.audit_recorded.to_string(),
        );
        gauge(
            "srishti_llm_audit_dropped_total",
            "Model call audit records dropped because the writer lagged or failed",
            c.audit_dropped.to_string(),
        );
    }
    gauge(
        "srishti_leaders",
        "Settlements with a recognised leader",
        st.population
            .settlements
            .iter()
            .filter(|s| s.leader.is_some())
            .count()
            .to_string(),
    );
    gauge(
        "srishti_stored_food",
        "Food units in shared stores",
        st.population.stored_food.to_string(),
    );
    if let Some(c) = &st.cognition {
        gauge(
            "srishti_cognition_in_flight",
            "Deliberation calls in flight",
            c.in_flight.to_string(),
        );
        gauge(
            "srishti_cognition_waiting",
            "People waiting to deliberate",
            c.waiting.to_string(),
        );
        gauge(
            "srishti_cognition_accepted_total",
            "Deliberations adopted as goals",
            c.accepted.to_string(),
        );
        gauge(
            "srishti_cognition_rejected_total",
            "Proposals the simulation refused",
            c.rejected.to_string(),
        );
        gauge(
            "srishti_cognition_failed_total",
            "Calls that timed out, errored or returned no valid proposal",
            c.failed.to_string(),
        );
        gauge(
            "srishti_cognition_skipped_total",
            "Requests dropped for budget or no available model",
            c.skipped.to_string(),
        );
        gauge(
            "srishti_cognition_tokens_total",
            "Model tokens spent since the host started",
            c.tokens_total.to_string(),
        );
        gauge(
            "srishti_llm_spend_month_inr",
            "Spend on priced models this calendar month (UTC), in rupees",
            c.spent_month_inr.to_string(),
        );
        gauge(
            "srishti_llm_monthly_cap_inr",
            "Monthly spend cap in rupees (0 = no cap)",
            c.monthly_cap_inr.to_string(),
        );
        gauge(
            "srishti_llm_models_resting",
            "Models skipped for now after rate limits, credit errors or repeated failures",
            c.models
                .iter()
                .filter(|m| m.resting_secs > 0)
                .count()
                .to_string(),
        );
    }
    gauge(
        "srishti_durability_degraded",
        "1 when checkpoints are failing or stopped",
        u8::from(matches!(
            st.durability.state,
            DurabilityState::Degraded | DurabilityState::Failed
        ))
        .to_string(),
    );
    out.push_str("# HELP srishti_checkpoint_duration_ms Duration of the last checkpoint\n# TYPE srishti_checkpoint_duration_ms gauge\n");
    out.push_str(&format!(
        "srishti_checkpoint_duration_ms{{backend=\"{backend}\"}} {}\n",
        st.durability.last_checkpoint_duration_ms.unwrap_or(0)
    ));
    out.push_str(
        "# HELP srishti_animals Living animals by species\n# TYPE srishti_animals gauge\n",
    );
    for (species, n) in &st.animals {
        out.push_str(&format!("srishti_animals{{species=\"{species}\"}} {n}\n"));
    }
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], out)
}

async fn status(State(s): State<AppState>) -> impl IntoResponse {
    let mut st = (**s.sim.status.borrow()).clone();
    st.observers = s.sim.observers.load(Ordering::Relaxed);
    Json(st)
}

async fn terrain(State(s): State<AppState>) -> ApiResult<Response> {
    match s.sim.snapshot_message().await? {
        ServerMessage::Snapshot { terrain, .. } => Ok(Json(terrain).into_response()),
        _ => Err(ApiFailure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "unexpected reply".into(),
        )),
    }
}

async fn entities(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(s.sim.entities().await?))
}

async fn chronicle(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(s.sim.chronicle().await?))
}

async fn settlements(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(s.sim.settlements().await?))
}

async fn economy(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(s.sim.economy().await?))
}

async fn entity(State(s): State<AppState>, Path(id): Path<u64>) -> ApiResult<impl IntoResponse> {
    match s.sim.entity(EntityId(id)).await? {
        Some(e) => Ok(Json(e)),
        None => Err(ApiFailure(
            StatusCode::NOT_FOUND,
            format!("entity {id} not found"),
        )),
    }
}

#[derive(Deserialize)]
struct EventsQuery {
    after: Option<u64>,
    limit: Option<u32>,
}

async fn events(
    State(s): State<AppState>,
    Query(q): Query<EventsQuery>,
) -> ApiResult<impl IntoResponse> {
    let limit = q.limit.unwrap_or(100).clamp(1, 1000);
    s.repo
        .events(&s.world_id, q.after, limit)
        .await
        .map(Json)
        .map_err(|e| ApiFailure(StatusCode::SERVICE_UNAVAILABLE, e.to_string()))
}

#[derive(Deserialize)]
struct CallsQuery {
    entity: Option<u64>,
    outcome: Option<srishti_domain::CallOutcome>,
    before: Option<u64>,
    limit: Option<u32>,
}

/// A page of the model call audit log, newest first, without prompt text.
#[derive(serde::Serialize)]
struct CallsPage {
    calls: Vec<srishti_domain::LlmCall>,
    /// Pass as `before` for the next (older) page; absent on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_before: Option<u64>,
}

async fn list_calls(s: &AppState, q: CallsQuery) -> ApiResult<Json<CallsPage>> {
    let limit = q
        .limit
        .unwrap_or(50)
        .clamp(1, srishti_persistence::MAX_CALL_PAGE);
    let query = srishti_persistence::CallQuery {
        entity: q.entity.map(srishti_domain::EntityId),
        outcome: q.outcome,
        before: q.before,
        limit,
    };
    let calls = s
        .repo
        .llm_calls(&s.world_id, &query)
        .await
        .map_err(|e| ApiFailure(StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
    let next_before = (calls.len() as u32 == limit)
        .then(|| calls.last().map(|c| c.id))
        .flatten();
    Ok(Json(CallsPage { calls, next_before }))
}

async fn llm_calls(
    State(s): State<AppState>,
    Query(q): Query<CallsQuery>,
) -> ApiResult<impl IntoResponse> {
    list_calls(&s, q).await
}

async fn agent_llm_calls(
    State(s): State<AppState>,
    Path(id): Path<u64>,
    Query(mut q): Query<CallsQuery>,
) -> ApiResult<impl IntoResponse> {
    q.entity = Some(id);
    list_calls(&s, q).await
}

async fn llm_call(State(s): State<AppState>, Path(id): Path<u64>) -> ApiResult<impl IntoResponse> {
    match s.repo.llm_call(&s.world_id, id).await {
        Ok(Some(c)) => Ok(Json(c)),
        Ok(None) => Err(ApiFailure(
            StatusCode::NOT_FOUND,
            format!("model call {id} not found"),
        )),
        Err(e) => Err(ApiFailure(StatusCode::SERVICE_UNAVAILABLE, e.to_string())),
    }
}

async fn pause(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(s.sim.control(Control::Pause, None).await?))
}

async fn resume(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    let durability = s.sim.status.borrow().durability.clone();
    if durability.state == DurabilityState::Failed {
        return Err(ApiFailure(
            StatusCode::CONFLICT,
            format!(
                "persistence has failed; restart the host ({})",
                durability.last_error.unwrap_or_default()
            ),
        ));
    }
    Ok(Json(s.sim.control(Control::Resume, None).await?))
}

async fn speed(
    State(s): State<AppState>,
    Json(req): Json<SpeedRequest>,
) -> ApiResult<impl IntoResponse> {
    let multiplier = match (req.max, req.multiplier) {
        (true, m) => m.unwrap_or(1.0),
        (false, Some(m)) if (MIN_SPEED..=MAX_SPEED).contains(&m) => m,
        (false, _) => {
            return Err(ApiFailure(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("multiplier must be within {MIN_SPEED}..={MAX_SPEED}, or set max=true"),
            ));
        }
    };
    let multiplier = multiplier.clamp(MIN_SPEED, MAX_SPEED);
    Ok(Json(
        s.sim
            .control(
                Control::Speed {
                    multiplier,
                    max: req.max,
                },
                None,
            )
            .await?,
    ))
}

async fn step(
    State(s): State<AppState>,
    Json(req): Json<StepRequest>,
) -> ApiResult<impl IntoResponse> {
    if req.ticks == 0 || req.ticks > MAX_STEP {
        return Err(ApiFailure(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("ticks must be within 1..={MAX_STEP}"),
        ));
    }
    if !s.sim.status.borrow().paused {
        return Err(ApiFailure(
            StatusCode::CONFLICT,
            "pause the world before stepping".into(),
        ));
    }
    Ok(Json(s.sim.control(Control::Step(req.ticks), None).await?))
}

async fn checkpoint(State(s): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok((
        StatusCode::ACCEPTED,
        Json(s.sim.control(Control::Checkpoint, None).await?),
    ))
}

async fn intervene(
    State(s): State<AppState>,
    Json(req): Json<srishti_domain::Intervention>,
) -> ApiResult<impl IntoResponse> {
    run_act(&s, Act::Intervene(req)).await
}

async fn intervention_mode(
    State(s): State<AppState>,
    Json(req): Json<InterventionModeRequest>,
) -> ApiResult<impl IntoResponse> {
    run_act(&s, Act::Mode(req.mode)).await
}

async fn population_limits(
    State(s): State<AppState>,
    Json(req): Json<PopulationLimitsRequest>,
) -> ApiResult<impl IntoResponse> {
    run_act(&s, Act::Limits(req.max_humans, req.max_animals)).await
}

async fn models(State(s): State<AppState>) -> impl IntoResponse {
    let status = s.sim.status.borrow().cognition.clone();
    Json(json!({
        "enabled": status.as_ref().is_some_and(|c| c.enabled),
        "default_model": s.registry.default_model(),
        "fallback": s.registry.fallback(),
        "models": s.registry.models(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssignModel {
    /// Registry id, or null for the world default.
    model: Option<String>,
}

async fn assign_model(
    State(s): State<AppState>,
    Path(id): Path<u64>,
    Json(req): Json<AssignModel>,
) -> ApiResult<impl IntoResponse> {
    if let Some(m) = &req.model
        && !s.registry.contains(m)
    {
        return Err(ApiFailure(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("unknown model '{m}'"),
        ));
    }
    match s.sim.assign_model(EntityId(id), req.model).await? {
        Ok(()) => Ok(Json(json!({ "ok": true }))),
        Err(ActRefused::NotAllowed(m)) => Err(ApiFailure(StatusCode::CONFLICT, m)),
        Err(ActRefused::Invalid(m)) => Err(ApiFailure(StatusCode::NOT_FOUND, m)),
    }
}

/// Set the monthly ₹ cap at runtime (0 = no cap), or null to use the configured one.
async fn spend_cap(
    State(s): State<AppState>,
    Json(req): Json<SpendCapRequest>,
) -> ApiResult<impl IntoResponse> {
    if let Some(cap) = req.monthly_cap_inr
        && !(cap.is_finite() && (0.0..=10_000_000.0).contains(&cap))
    {
        return Err(ApiFailure(
            StatusCode::UNPROCESSABLE_ENTITY,
            "monthly_cap_inr must be between 0 and 10000000, or null".into(),
        ));
    }
    s.budget.set_cap(req.monthly_cap_inr).await.map_err(|e| {
        ApiFailure(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("saving the cap: {e}"),
        )
    })?;
    tracing::info!(cap = ?req.monthly_cap_inr, "monthly LLM spend cap changed");
    Ok(Json(json!({ "ok": true })))
}

async fn run_act(s: &AppState, act: Act) -> ApiResult<impl IntoResponse + use<>> {
    match s.sim.act(act).await? {
        Ok(()) => Ok(Json(json!({ "ok": true }))),
        Err(ActRefused::NotAllowed(m)) => Err(ApiFailure(StatusCode::CONFLICT, m)),
        Err(ActRefused::Invalid(m)) => Err(ApiFailure(StatusCode::UNPROCESSABLE_ENTITY, m)),
    }
}

async fn stream(State(s): State<AppState>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.max_message_size(64 * 1024)
        .on_upgrade(move |socket| observe(s, socket))
}

/// Decrements the observer count however the connection ends.
struct ObserverGuard(Arc<std::sync::atomic::AtomicU32>);

impl Drop for ObserverGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// One observer connection. It only reads world state; nothing here can pause, reset or slow
/// the simulation, and a slow client just skips frames.
async fn observe(s: AppState, mut socket: WebSocket) {
    s.sim.observers.fetch_add(1, Ordering::Relaxed);
    let _guard = ObserverGuard(s.sim.observers.clone());
    let mut seq = 0u64;
    let mut statuses = s.sim.status.clone();
    let mut view = crate::view::ObserverView::new();
    let mut events = s.sim.events.subscribe();

    macro_rules! send {
        ($msg:expr) => {{
            seq += 1;
            let text = match serde_json::to_string(&Envelope::new(s.world_id.clone(), seq, $msg)) {
                Ok(t) => t,
                Err(_) => return,
            };
            match tokio::time::timeout(
                Duration::from_secs(5),
                socket.send(Message::Text(text.into())),
            )
            .await
            {
                Ok(Ok(())) => {}
                _ => return,
            }
        }};
    }

    loop {
        // Subscribe before the snapshot so no frame between the two is missed; frames
        // older than the snapshot only repeat what it already holds.
        let mut frames = s.sim.frames.subscribe();
        let mut since = 0u64;
        match s.sim.snapshot_message().await {
            Ok(snapshot) => {
                if let ServerMessage::Snapshot { status, .. } = &snapshot {
                    since = status.tick;
                }
                send!(snapshot)
            }
            Err(e) => send!(ServerMessage::Error {
                message: e.to_string()
            }),
        }
        view.reset();
        statuses.mark_unchanged();
        loop {
            tokio::select! {
                frame = frames.recv() => match frame {
                    Ok(frame) => {
                        if let ServerMessage::Frame { tick, .. } = &*frame
                            && *tick < since
                        {
                            continue;
                        }
                        send!(view.filter(&frame));
                    }
                    Err(RecvError::Lagged(_)) => break,
                    Err(RecvError::Closed) => return,
                },
                changed = statuses.changed() => {
                    if changed.is_err() { return; }
                    let mut st = (**statuses.borrow_and_update()).clone();
                    st.observers = s.sim.observers.load(Ordering::Relaxed);
                    send!(ServerMessage::Status { status: Box::new(st) });
                }
                ev = events.recv() => match ev {
                    Ok(event) => send!(ServerMessage::Event { event }),
                    Err(RecvError::Lagged(_)) => break,
                    Err(RecvError::Closed) => return,
                },
                incoming = socket.recv() => match incoming {
                    Some(Ok(Message::Text(t))) => match serde_json::from_str::<ClientMessage>(&t) {
                        Ok(ClientMessage::Resync) => break,
                        Ok(ClientMessage::Ping) => {}
                        Ok(ClientMessage::View { x0, y0, x1, y1 }) => view.set_view(x0, y0, x1, y1),
                        Err(e) => send!(ServerMessage::Error { message: format!("bad message: {e}") }),
                    },
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                    Some(Ok(_)) => {}
                },
            }
        }
    }
}
