//! End-to-end host tests on SQLite: headless running, clock controls, auth, restart recovery,
//! lease exclusivity. PostgreSQL behaviour is covered by the persistence contract suite.

use std::time::Duration;

use srishti_domain::WorldConfig;
use srishti_host::config::HostConfig;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn config(dir: &tempfile::TempDir, token: Option<&str>) -> HostConfig {
    let mut cfg = HostConfig::default();
    cfg.database.url = format!("sqlite://{}/data/srishti.db", dir.path().display());
    cfg.server.bind = "127.0.0.1:0".parse().unwrap();
    cfg.server.admin_token = token.map(String::from);
    cfg.runtime.base_ticks_per_second = 200.0;
    cfg.runtime.publish_hz = 20.0;
    cfg.runtime.checkpoint_every_secs = 1;
    cfg.runtime.lease_ttl_secs = 5;
    cfg
}

fn world() -> WorldConfig {
    WorldConfig {
        width: 48,
        height: 48,
        ticks_per_day: 288,
        ..Default::default()
    }
}

/// Minimal HTTP/1.1 client so the tests need no extra dependencies.
async fn http(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    body: Option<&str>,
    token: Option<&str>,
) -> (u16, serde_json::Value) {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let body = body.unwrap_or("");
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw);
    let status: u16 = text[9..12].parse().unwrap();
    let (_, payload) = text.split_once("\r\n\r\n").unwrap();
    (
        status,
        serde_json::from_str(payload).unwrap_or(serde_json::Value::Null),
    )
}

async fn tick(addr: std::net::SocketAddr) -> u64 {
    http(addr, "GET", "/v1/world", None, None).await.1["tick"]
        .as_u64()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runs_headless_controls_and_recovers_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, None);
    let record = srishti_host::init_world(&cfg, world(), Some("valley".into()))
        .await
        .unwrap();
    assert_eq!(record.id, "valley");

    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;

    // No observer is connected, and the world still advances.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let t1 = tick(addr).await;
    assert!(t1 > 20, "world did not advance headlessly: {t1}");

    let (code, _) = http(
        addr,
        "POST",
        "/v1/world/step",
        Some(r#"{"ticks":10}"#),
        None,
    )
    .await;
    assert_eq!(code, 409, "stepping requires a paused world");

    let (code, rt) = http(addr, "POST", "/v1/world/pause", None, None).await;
    assert_eq!(code, 200);
    let paused_at = rt["tick"].as_u64().unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(tick(addr).await, paused_at, "paused clock must not move");

    let (code, rt) = http(
        addr,
        "POST",
        "/v1/world/step",
        Some(r#"{"ticks":100}"#),
        None,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(rt["tick"].as_u64().unwrap(), paused_at + 100);

    let (code, _) = http(
        addr,
        "POST",
        "/v1/world/speed",
        Some(r#"{"multiplier":5000}"#),
        None,
    )
    .await;
    assert_eq!(code, 422);
    let (code, rt) = http(
        addr,
        "POST",
        "/v1/world/speed",
        Some(r#"{"multiplier":0.5}"#),
        None,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(rt["speed"], 0.5);

    // Another host cannot take over a world that is owned and alive.
    let second = srishti_host::start(&cfg, None).await;
    assert!(second.is_err(), "second host must be refused");
    assert!(format!("{:#}", second.err().unwrap()).contains("owned by another host"));

    let (code, body) = http(addr, "GET", "/ready", None, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["database"]["backend"], "sqlite");
    let (code, events) = http(addr, "GET", "/v1/world/events", None, None).await;
    assert_eq!(code, 200);
    assert_eq!(events[0]["kind"], "world_created");
    let (code, _) = http(addr, "GET", "/v1/world/entities/999999", None, None).await;
    assert_eq!(code, 404);

    let saved = host.stop().await.unwrap();
    assert_eq!(saved, paused_at + 100);

    // Restart: same tick, still paused, same speed. Simulated time did not pass while down.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let (_, st) = http(host.addr, "GET", "/v1/world", None, None).await;
    assert_eq!(st["tick"].as_u64().unwrap(), saved);
    assert_eq!(st["paused"], true);
    assert_eq!(st["speed"], 0.5);
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn control_endpoints_require_token_when_configured() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, Some("s3cret"));
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    assert_eq!(
        http(host.addr, "POST", "/v1/world/pause", None, None)
            .await
            .0,
        401
    );
    assert_eq!(
        http(host.addr, "POST", "/v1/world/pause", None, Some("wrong"))
            .await
            .0,
        401
    );
    assert_eq!(
        http(host.addr, "POST", "/v1/world/pause", None, Some("s3cret"))
            .await
            .0,
        200
    );
    // Reads stay open to observers.
    assert_eq!(http(host.addr, "GET", "/v1/world", None, None).await.0, 200);
    let (status, eco) = http(host.addr, "GET", "/v1/world/economy", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(eco["exchanges"], 0);
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn run_never_creates_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, None);
    let err = srishti_host::start(&cfg, None)
        .await
        .err()
        .expect("must fail");
    assert!(format!("{err:#}").contains("not initialised"), "{err:#}");
    assert!(!dir.path().join("data/srishti.db").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advance_headlessly_and_persist() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, None);
    srishti_host::init_world(&cfg, world(), Some("w".into()))
        .await
        .unwrap();
    let tick = srishti_host::advance(&cfg, Some("w"), 288 * 10)
        .await
        .unwrap();
    assert_eq!(tick, 2880);
    let worlds = srishti_host::list_worlds(&cfg).await.unwrap();
    assert_eq!(worlds[0].runtime.tick, 2880);
    assert!(
        worlds[0].lease_owner.is_none(),
        "lease released after advance"
    );
}

#[test]
fn non_loopback_bind_requires_token() {
    let mut cfg = HostConfig::default();
    cfg.server.bind = "0.0.0.0:8080".parse().unwrap();
    // Offline commands (init, advance, worlds) do not serve anything and need no token.
    assert!(cfg.validate().is_ok());
    assert!(cfg.validate_serving().is_err());
    cfg.server.admin_token = Some("t".into());
    assert!(cfg.validate_serving().is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn interventions_are_gated_recorded_and_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, Some("s3cret"));
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    let tok = Some("s3cret");
    let bounty = r#"{"act":"bounty","days":5}"#;

    assert_eq!(
        http(addr, "POST", "/v1/world/interventions", Some(bounty), None)
            .await
            .0,
        401
    );
    assert_eq!(
        http(addr, "POST", "/v1/world/interventions", Some(bounty), tok)
            .await
            .0,
        409,
        "observer mode refuses"
    );
    // Clients check a token with a step of no ticks: 401 or 422, and the world is left alone.
    let nothing = Some(r#"{"ticks":0}"#);
    for (token, code) in [(None, 401), (Some("wrong"), 401), (tok, 422)] {
        assert_eq!(
            http(addr, "POST", "/v1/world/step", nothing, token).await.0,
            code
        );
    }
    let (code, _) = http(
        addr,
        "POST",
        "/v1/world/intervention-mode",
        Some(r#"{"mode":"nature"}"#),
        tok,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(
        http(
            addr,
            "POST",
            "/v1/world/intervention-mode",
            Some(r#"{"mode":"observer"}"#),
            tok
        )
        .await
        .0,
        409
    );
    assert_eq!(
        http(addr, "POST", "/v1/world/interventions", Some(bounty), tok)
            .await
            .0,
        200
    );
    let bad = r#"{"act":"drought","days":0}"#;
    assert_eq!(
        http(addr, "POST", "/v1/world/interventions", Some(bad), tok)
            .await
            .0,
        422
    );

    // Status is republished a few times a second.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let status = http(addr, "GET", "/v1/world", None, None).await.1;
    assert_eq!(status["intervention_mode"], "nature");
    assert_eq!(status["influenced"], true);
    assert!(status["population"]["stages"]["adult"].as_u64().unwrap() > 0);

    // The acts reach history once checkpointed.
    let mut kinds = Vec::new();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let events = http(
            addr,
            "GET",
            "/v1/world/events?after=0&limit=500",
            None,
            None,
        )
        .await
        .1;
        kinds = events
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap().to_string())
            .collect();
        if kinds.iter().any(|k| k == "intervened") {
            break;
        }
    }
    assert!(
        kinds.contains(&"intervention_mode_changed".to_string()),
        "{kinds:?}"
    );
    assert!(kinds.contains(&"intervened".to_string()), "{kinds:?}");
    host.stop().await.unwrap();

    // The mode survives a restart.
    let host = srishti_host::start(&cfg, None).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let status = http(host.addr, "GET", "/v1/world", None, None).await.1;
    assert_eq!(status["intervention_mode"], "nature");
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn people_deliberate_with_the_offline_mind_and_models_can_be_assigned() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(&dir, Some("s3cret"));
    cfg.cognition.poll_ms = 50;
    cfg.cognition.cooldown_days = 0.5;
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    let tok = Some("s3cret");

    let (code, models) = http(addr, "GET", "/v1/cognition/models", None, None).await;
    assert_eq!(code, 200);
    assert_eq!(models["default_model"], "scripted");
    assert_eq!(models["models"][0]["id"], "scripted");
    assert_eq!(models["models"][0]["available"], true);
    assert!(!models.to_string().contains("api_key"));

    http(
        addr,
        "POST",
        "/v1/world/speed",
        Some(r#"{"max":true}"#),
        tok,
    )
    .await;
    let mut accepted = 0;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let st = http(addr, "GET", "/v1/world", None, None).await.1;
        accepted = st["cognition"]["accepted"].as_u64().unwrap_or(0);
        if accepted >= 3 {
            break;
        }
    }
    assert!(accepted >= 3, "accepted deliberations: {accepted}");
    http(addr, "POST", "/v1/world/pause", None, tok).await;

    let entities = http(addr, "GET", "/v1/world/entities", None, None).await.1;
    let thinker = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|e| !e["human"]["social"]["thought"].is_null())
        .expect("someone has a recorded thought");
    let thought = &thinker["human"]["social"]["thought"];
    assert_eq!(thought["model"], "scripted");
    assert!(!thought["text"].as_str().unwrap().is_empty());
    let id = thinker["id"].as_u64().unwrap();

    let path = format!("/v1/agents/{id}/model");
    let assign = r#"{"model":"scripted"}"#;
    assert_eq!(http(addr, "POST", &path, Some(assign), None).await.0, 401);
    assert_eq!(
        http(addr, "POST", &path, Some(r#"{"model":"gpt-9"}"#), tok)
            .await
            .0,
        422
    );
    assert_eq!(
        http(addr, "POST", "/v1/agents/99999999/model", Some(assign), tok)
            .await
            .0,
        404
    );
    assert_eq!(http(addr, "POST", &path, Some(assign), tok).await.0, 200);
    let e = http(addr, "GET", &format!("/v1/world/entities/{id}"), None, None)
        .await
        .1;
    assert_eq!(e["human"]["social"]["model"], "scripted");
    assert_eq!(
        http(addr, "POST", &path, Some(r#"{"model":null}"#), tok)
            .await
            .0,
        200
    );

    // Deliberations and the assignment reach history.
    let mut kinds = std::collections::BTreeSet::new();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut after = 0;
        loop {
            let page = http(
                addr,
                "GET",
                &format!("/v1/world/events?after={after}&limit=1000"),
                None,
                None,
            )
            .await
            .1;
            let page = page.as_array().cloned().unwrap_or_default();
            if page.is_empty() {
                break;
            }
            after = page.last().unwrap()["seq"].as_u64().unwrap();
            kinds.extend(
                page.iter()
                    .map(|e| e["kind"].as_str().unwrap_or("").to_string()),
            );
        }
        if kinds.contains("deliberated") && kinds.contains("model_assigned") {
            break;
        }
    }
    assert!(kinds.contains("deliberated"), "{kinds:?}");
    assert!(kinds.contains("model_assigned"), "{kinds:?}");

    // Every call is in the audit log: listed without text, readable in full one at a time.
    let mut page = serde_json::Value::Null;
    for _ in 0..40 {
        page = http(addr, "GET", "/v1/world/llm-calls?limit=200", None, None)
            .await
            .1;
        if page["calls"].as_array().is_some_and(|c| c.len() >= 3) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let calls = page["calls"].as_array().cloned().unwrap_or_default();
    assert!(calls.len() >= 3, "{page}");
    assert!(calls.iter().all(|c| c["user_prompt"].is_null()));
    let first = &calls[0];
    assert_eq!(first["provider"], "scripted");
    assert_eq!(first["model_name"], "rules");
    assert!(first["wall_ms"].as_i64().unwrap() > 1_600_000_000_000);
    let one = http(
        addr,
        "GET",
        &format!("/v1/world/llm-calls/{}", first["id"]),
        None,
        None,
    )
    .await
    .1;
    assert!(
        one["user_prompt"]
            .as_str()
            .unwrap()
            .contains("allowed_goals")
    );
    assert!(one["system_prompt"].as_str().unwrap().contains("JSON"));
    assert!(one["response"].as_str().unwrap().contains("goal"));
    assert_eq!(
        http(addr, "GET", "/v1/world/llm-calls/99999999", None, None)
            .await
            .0,
        404
    );
    let who = first["entity"].as_u64().unwrap();
    let mine = http(
        addr,
        "GET",
        &format!("/v1/agents/{who}/llm-calls?limit=1"),
        None,
        None,
    )
    .await
    .1;
    let mine_calls = mine["calls"].as_array().unwrap();
    assert_eq!(mine_calls.len(), 1);
    assert!(mine_calls.iter().all(|c| c["entity"] == who));
    assert!(
        mine["next_before"].is_u64() || calls.iter().filter(|c| c["entity"] == who).count() == 1
    );
    let accepted_only = http(
        addr,
        "GET",
        "/v1/world/llm-calls?outcome=accepted",
        None,
        None,
    )
    .await
    .1;
    assert!(
        accepted_only["calls"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["outcome"] == "accepted")
    );
    let st = http(addr, "GET", "/v1/world", None, None).await.1;
    assert!(st["cognition"]["audit_recorded"].as_u64().unwrap() >= 3);
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audit_log_can_keep_metadata_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(&dir, None);
    cfg.cognition.poll_ms = 50;
    cfg.cognition.cooldown_days = 0.5;
    cfg.cognition.audit.record_text = false;
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    http(
        addr,
        "POST",
        "/v1/world/speed",
        Some(r#"{"max":true}"#),
        None,
    )
    .await;
    let mut calls = Vec::new();
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        calls = http(addr, "GET", "/v1/world/llm-calls", None, None).await.1["calls"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !calls.is_empty() {
            break;
        }
    }
    assert!(!calls.is_empty());
    let one = http(
        addr,
        "GET",
        &format!("/v1/world/llm-calls/{}", calls[0]["id"]),
        None,
        None,
    )
    .await
    .1;
    assert!(one["user_prompt"].is_null() && one["response"].is_null());
    assert_eq!(one["redacted"], true);
    assert!(one["tokens_in"].is_u64() && one["outcome"].is_string());
    host.stop().await.unwrap();
}

/// An OpenAI-compatible server: model "bad" is always rate-limited, any other model answers
/// with a valid proposal.
async fn fake_models() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let body_at = loop {
                    let n = sock.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&buf);
                    if let Some(h) = text.find("\r\n\r\n") {
                        let len = text[..h]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if buf.len() >= h + 4 + len {
                            break h + 4;
                        }
                    }
                };
                let req: serde_json::Value =
                    serde_json::from_slice(&buf[body_at..]).unwrap_or_default();
                let (status, body) = if req["model"] == "bad" {
                    (
                        "429 Too Many Requests",
                        serde_json::json!({"error": {"message": "Rate limit exceeded: free-models-per-min", "code": 429}}),
                    )
                } else {
                    let reply = r#"{"goal":"explore","explanation":"I want to see what lies past the river."}"#;
                    (
                        "200 OK",
                        serde_json::json!({
                            "id": "gen-1", "object": "chat.completion", "created": 1,
                            "model": "good-actual",
                            "choices": [{"index": 0, "message": {"role": "assistant", "content": reply}, "finish_reason": "stop"}],
                            "usage": {"prompt_tokens": 120, "completion_tokens": 30, "total_tokens": 150}
                        }),
                    )
                };
                let body = body.to_string();
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });
    format!("http://{addr}/v1")
}

fn fake_model(id: &str, base: &str, inr_per_million: f64) -> srishti_cognition::ModelSpec {
    let mut m = srishti_cognition::ModelSpec::openrouter(id).with_id(id);
    m.provider = srishti_cognition::Provider::Openai;
    // Any variable that is always set works as a key for the fake server.
    m.api_key_env = Some("PATH".into());
    m.base_url = Some(base.into());
    m.inr_per_million_input = inr_per_million;
    m.inr_per_million_output = inr_per_million;
    m
}

async fn wait_for(
    addr: std::net::SocketAddr,
    what: &str,
    ok: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    for _ in 0..150 {
        let st = http(addr, "GET", "/v1/world", None, None).await.1;
        if ok(&st["cognition"]) {
            return st["cognition"].clone();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failing_models_fall_back_and_the_monthly_cap_stops_priced_calls() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_models().await;
    let mut cfg = config(&dir, Some("s3cret"));
    let tok = Some("s3cret");
    cfg.cognition.poll_ms = 50;
    cfg.cognition.cooldown_days = 0.5;
    cfg.cognition.models = vec![
        fake_model("bad", &base, 0.0),
        fake_model("good", &base, 1000.0),
    ];
    cfg.cognition.default_model = "bad".into();
    cfg.cognition.fallback = vec!["good".into()];
    cfg.validate().unwrap();
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    http(
        addr,
        "POST",
        "/v1/world/speed",
        Some(r#"{"max":true}"#),
        tok,
    )
    .await;

    // The default model is rate-limited; "good" answers instead, and "bad" is rested.
    let c = wait_for(addr, "answers from the fallback", |c| {
        c["accepted"].as_u64().unwrap_or(0) + c["rejected"].as_u64().unwrap_or(0) >= 2
    })
    .await;
    assert_eq!(c["fallback"], serde_json::json!(["good"]));
    assert_eq!(c["cap_source"], "config");
    assert!(c["spent_month_inr"].as_f64().unwrap() > 0.0, "{c}");
    let bad = c["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "bad")
        .expect("bad is in the health report");
    assert!(bad["resting_secs"].as_u64().unwrap() > 0, "{bad}");

    let calls = http(addr, "GET", "/v1/world/llm-calls?limit=200", None, None)
        .await
        .1["calls"]
        .as_array()
        .cloned()
        .unwrap();
    let failed = calls
        .iter()
        .find(|c| c["model"] == "bad")
        .expect("the failed attempt is audited");
    assert_eq!(failed["outcome"], "error");
    assert!(
        failed["detail"]
            .as_str()
            .unwrap()
            .contains("trying good next"),
        "{failed}"
    );
    let answered = calls
        .iter()
        .find(|c| c["model"] == "good")
        .expect("the fallback call is audited");
    assert_eq!(answered["fallback_from"], "bad");
    assert_eq!(answered["answered_by"], "good-actual");
    assert!(answered["cost_inr"].as_f64().unwrap() > 0.0);

    // The cap is admin-only; once reached, priced models are skipped.
    let cap = Some(r#"{"monthly_cap_inr":0.0001}"#);
    assert_eq!(
        http(addr, "POST", "/v1/cognition/spend-cap", cap, None)
            .await
            .0,
        401
    );
    assert_eq!(
        http(
            addr,
            "POST",
            "/v1/cognition/spend-cap",
            Some(r#"{"monthly_cap_inr":-1}"#),
            tok
        )
        .await
        .0,
        422
    );
    assert_eq!(
        http(addr, "POST", "/v1/cognition/spend-cap", cap, tok)
            .await
            .0,
        200
    );
    let before = wait_for(addr, "the admin cap", |c| c["cap_source"] == "admin").await;
    assert_eq!(before["monthly_cap_inr"], 0.0001);
    wait_for(addr, "skips at the cap", |c| {
        c["skipped"].as_u64().unwrap_or(0) > before["skipped"].as_u64().unwrap_or(0)
    })
    .await;
    let calls = http(
        addr,
        "GET",
        "/v1/world/llm-calls?outcome=skipped&limit=50",
        None,
        None,
    )
    .await
    .1["calls"]
        .as_array()
        .cloned()
        .unwrap();
    assert!(
        calls.iter().any(|c| c["detail"]
            .as_str()
            .unwrap_or("")
            .contains("monthly spend cap")),
        "{calls:?}"
    );
    http(addr, "POST", "/v1/world/pause", None, tok).await;
    let spent = http(addr, "GET", "/v1/world", None, None).await.1["cognition"]["spent_month_inr"]
        .as_f64()
        .unwrap();
    host.stop().await.unwrap();

    // Spend and the admin cap survive a restart; null goes back to the configured cap.
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    let c = wait_for(addr, "restored budget", |c| c["cap_source"] == "admin").await;
    assert!(
        c["spent_month_inr"].as_f64().unwrap() >= spent,
        "{c} vs {spent}"
    );
    assert_eq!(
        http(
            addr,
            "POST",
            "/v1/cognition/spend-cap",
            Some(r#"{"monthly_cap_inr":null}"#),
            tok
        )
        .await
        .0,
        200
    );
    let c = wait_for(addr, "config cap", |c| c["cap_source"] == "config").await;
    assert_eq!(c["monthly_cap_inr"], 0.0);
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn population_limits_are_admin_only_validated_recorded_and_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&dir, Some("s3cret"));
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;
    let tok = Some("s3cret");
    let path = "/v1/world/population-limits";
    let body = r#"{"max_humans":500}"#;

    assert_eq!(http(addr, "POST", path, Some(body), None).await.0, 401);
    // Over 5,000 together, or below the founding count, is refused.
    for bad in [
        r#"{"max_humans":4990}"#,
        r#"{"max_humans":3}"#,
        r#"{"max_people":3}"#,
    ] {
        let code = http(addr, "POST", path, Some(bad), tok).await.0;
        assert!(code == 422 || code == 400, "{bad} gave {code}");
    }
    assert_eq!(http(addr, "POST", path, Some(body), tok).await.0, 200);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let status = http(addr, "GET", "/v1/world", None, None).await.1;
    assert_eq!(status["max_humans"], 500);
    assert_eq!(status["max_animals"], 80);
    assert_eq!(
        status["influenced"], false,
        "a limit is not an intervention"
    );

    let mut kinds = Vec::new();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let events = http(
            addr,
            "GET",
            "/v1/world/events?after=0&limit=500",
            None,
            None,
        )
        .await
        .1;
        kinds = events
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap().to_string())
            .collect();
        if kinds.iter().any(|k| k == "population_limit_changed") {
            break;
        }
    }
    assert!(
        kinds.contains(&"population_limit_changed".to_string()),
        "{kinds:?}"
    );
    host.stop().await.unwrap();

    let host = srishti_host::start(&cfg, None).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let status = http(host.addr, "GET", "/v1/world", None, None).await.1;
    assert_eq!(status["max_humans"], 500);
    host.stop().await.unwrap();
}

/// Raw status line and body, for non-JSON responses.
async fn http_raw(addr: std::net::SocketAddr, path: &str) -> (u16, String) {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw).into_owned();
    (text[9..12].parse().unwrap(), text)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn serves_observer_under_base_path_and_landing_page_at_root() {
    let dir = tempfile::tempdir().unwrap();
    let web = dir.path().join("web");
    let site = dir.path().join("site");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(web.join("index.html"), "observer-page").unwrap();
    std::fs::write(site.join("index.html"), "landing-page").unwrap();
    let mut cfg = config(&dir, None);
    cfg.server.web_dir = Some(web);
    cfg.server.site_dir = Some(site);
    cfg.server.base_path = "/live".into();
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();
    let addr = host.addr;

    let (code, body) = http_raw(addr, "/").await;
    assert_eq!(code, 200);
    assert!(body.ends_with("landing-page"));
    let (code, body) = http_raw(addr, "/live").await;
    assert_eq!(code, 308);
    assert!(body.to_ascii_lowercase().contains("location: /live/"));
    let (code, body) = http_raw(addr, "/live/").await;
    assert_eq!(code, 200);
    assert!(body.ends_with("observer-page"));
    let (code, st) = http(addr, "GET", "/live/v1/world", None, None).await;
    assert_eq!(code, 200);
    assert!(st["tick"].is_u64());
    assert_eq!(http(addr, "GET", "/live/health", None, None).await.0, 200);
    // The API is only under the prefix; the root belongs to the landing page.
    assert_eq!(http(addr, "GET", "/v1/world", None, None).await.0, 404);
    host.stop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn static_files_are_precompressed_and_cached() {
    let dir = tempfile::tempdir().unwrap();
    let web = dir.path().join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "observer-page").unwrap();
    std::fs::write(web.join("assets/app-abc123.js"), "plain-js").unwrap();
    std::fs::write(web.join("assets/app-abc123.js.br"), "brotli-js").unwrap();
    let mut cfg = config(&dir, None);
    cfg.server.web_dir = Some(web);
    srishti_host::init_world(&cfg, world(), None).await.unwrap();
    let host = srishti_host::start(&cfg, None).await.unwrap();

    let get = |path: &'static str, enc: &'static str| async move {
        let mut s = tokio::net::TcpStream::connect(host.addr).await.unwrap();
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: t\r\nAccept-Encoding: {enc}\r\nConnection: close\r\n\r\n"
        );
        s.write_all(req.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).await.unwrap();
        String::from_utf8_lossy(&raw).to_ascii_lowercase()
    };
    let br = get("/assets/app-abc123.js", "br, gzip").await;
    assert!(br.contains("content-encoding: br"), "{br}");
    assert!(br.contains("cache-control: public, max-age=31536000, immutable"));
    assert!(br.ends_with("brotli-js"));
    let plain = get("/assets/app-abc123.js", "identity").await;
    assert!(plain.ends_with("plain-js"));
    let page = get("/", "br").await;
    assert!(page.contains("cache-control: no-cache"), "{page}");
    let json = get("/v1/world/terrain", "gzip").await;
    assert!(json.contains("content-encoding: gzip"), "{json}");
    host.stop().await.unwrap();
}
