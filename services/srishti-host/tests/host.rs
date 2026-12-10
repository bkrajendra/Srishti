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
