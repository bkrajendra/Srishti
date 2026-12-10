//! One persistence contract, executed against every backend.
//!
//! SQLite always runs. PostgreSQL runs when `SRISHTI_TEST_POSTGRES_URL` is set; set
//! `SRISHTI_REQUIRE_POSTGRES=1` (as CI does) to fail instead of skipping when it is missing.

use srishti_domain::{RuntimeState, WorldConfig};
use srishti_persistence::*;
use srishti_simulation::Simulation;

fn small_config(seed: u64) -> WorldConfig {
    WorldConfig {
        seed,
        width: 48,
        height: 48,
        ticks_per_day: 288,
        ..Default::default()
    }
}

fn new_world() -> (Simulation, WorldRecord, Checkpoint) {
    let id = format!("w-{}", uuid::Uuid::new_v4());
    let config = small_config(11);
    let mut sim = Simulation::create(&id, config.clone()).unwrap();
    let runtime = RuntimeState::default();
    let record = WorldRecord {
        id: id.clone(),
        name: config.name.clone(),
        seed: config.seed,
        sim_version: srishti_domain::SIM_VERSION.into(),
        config,
        created_at_ms: 1,
        updated_at_ms: 1,
        runtime,
        lease_owner: None,
        lease_expires_ms: None,
    };
    let cp = checkpoint(&mut sim, runtime);
    (sim, record, cp)
}

fn checkpoint(sim: &mut Simulation, mut runtime: RuntimeState) -> Checkpoint {
    runtime.tick = sim.tick();
    Checkpoint {
        snapshot: sim.snapshot().unwrap(),
        events: sim.drain_events(),
        runtime,
        wall_ms: 1000,
    }
}

async fn contract<R: WorldRepository>(repo: &R) {
    create_and_read(repo).await;
    checkpoint_restore_continues(repo).await;
    leases(repo).await;
    events_and_retention(repo).await;
    huge_seed_round_trips(repo).await;
}

async fn create_and_read<R: WorldRepository>(repo: &R) {
    repo.ping().await.unwrap();
    let (_, record, cp) = new_world();
    repo.create_world(&record, &cp).await.unwrap();
    assert!(matches!(
        repo.create_world(&record, &cp).await,
        Err(PersistError::WorldExists(_))
    ));
    let got = repo.get_world(&record.id).await.unwrap().unwrap();
    assert_eq!(got, record);
    assert!(
        repo.list_worlds()
            .await
            .unwrap()
            .iter()
            .any(|w| w.id == record.id)
    );
    assert!(repo.get_world("missing").await.unwrap().is_none());
    assert_eq!(
        repo.latest_snapshot(&record.id).await.unwrap().unwrap(),
        cp.snapshot
    );
    let events = repo.events(&record.id, None, 10).await.unwrap();
    assert_eq!(
        events, cp.events,
        "world_created event stored with the initial checkpoint"
    );
}

async fn checkpoint_restore_continues<R: WorldRepository>(repo: &R) {
    let (mut sim, record, cp) = new_world();
    repo.create_world(&record, &cp).await.unwrap();
    repo.acquire_lease(&record.id, "host-a", 0, 60_000)
        .await
        .unwrap();
    sim.step(500);
    let runtime = RuntimeState {
        tick: 0,
        paused: false,
        speed: 10.0,
        max_speed: false,
    };
    let cp = checkpoint(&mut sim, runtime);
    repo.save_checkpoint(&record.id, "host-a", &cp, 3)
        .await
        .unwrap();
    // Simulate a restart: restore from the database and continue.
    let stored = repo.latest_snapshot(&record.id).await.unwrap().unwrap();
    assert_eq!(stored, cp.snapshot, "snapshot must round-trip exactly");
    let mut restored = Simulation::restore(stored).unwrap();
    sim.step(700);
    restored.step(700);
    assert_eq!(sim.snapshot().unwrap(), restored.snapshot().unwrap());
    let w = repo.get_world(&record.id).await.unwrap().unwrap();
    assert_eq!(
        w.runtime,
        RuntimeState {
            tick: 500,
            ..runtime
        }
    );
}

async fn leases<R: WorldRepository>(repo: &R) {
    let (mut sim, record, cp) = new_world();
    repo.create_world(&record, &cp).await.unwrap();
    repo.acquire_lease(&record.id, "a", 1_000, 10_000)
        .await
        .unwrap();
    repo.acquire_lease(&record.id, "a", 2_000, 10_000)
        .await
        .unwrap(); // re-entrant
    match repo.acquire_lease(&record.id, "b", 5_000, 10_000).await {
        Err(PersistError::LeaseHeld { owner, .. }) => assert_eq!(owner, "a"),
        other => panic!("expected LeaseHeld, got {other:?}"),
    }
    // Checkpoints from a non-owner are refused.
    sim.step(10);
    let cp = checkpoint(&mut sim, RuntimeState::default());
    assert!(matches!(
        repo.save_checkpoint(&record.id, "b", &cp, 2).await,
        Err(PersistError::LeaseLost(_))
    ));
    // After expiry another host can take over; the old owner then loses its lease.
    repo.acquire_lease(&record.id, "b", 20_000, 10_000)
        .await
        .unwrap();
    assert!(matches!(
        repo.renew_lease(&record.id, "a", 21_000, 10_000).await,
        Err(PersistError::LeaseLost(_))
    ));
    assert!(matches!(
        repo.save_checkpoint(&record.id, "a", &cp, 2).await,
        Err(PersistError::LeaseLost(_))
    ));
    repo.renew_lease(&record.id, "b", 21_000, 10_000)
        .await
        .unwrap();
    repo.release_lease(&record.id, "b").await.unwrap();
    repo.acquire_lease(&record.id, "c", 21_500, 10_000)
        .await
        .unwrap();
    assert!(matches!(
        repo.acquire_lease("missing", "c", 0, 1).await,
        Err(PersistError::WorldNotFound(_))
    ));
}

async fn events_and_retention<R: WorldRepository>(repo: &R) {
    let (mut sim, record, cp0) = new_world();
    repo.create_world(&record, &cp0).await.unwrap();
    repo.acquire_lease(&record.id, "h", 0, 60_000)
        .await
        .unwrap();
    let mut all_events = cp0.events.clone();
    let mut ticks = Vec::new();
    for _ in 0..4 {
        sim.step(288 * 5);
        let cp = checkpoint(&mut sim, RuntimeState::default());
        all_events.extend(cp.events.clone());
        ticks.push(cp.snapshot.tick);
        repo.save_checkpoint(&record.id, "h", &cp, 2).await.unwrap();
        // Retrying the same checkpoint is harmless.
        repo.save_checkpoint(&record.id, "h", &cp, 2).await.unwrap();
    }
    assert!(all_events.len() > 1, "expected grazing events over 20 days");
    let stored = repo.events(&record.id, None, 10_000).await.unwrap();
    assert_eq!(stored, all_events);
    let page = repo.events(&record.id, Some(0), 2).await.unwrap();
    assert_eq!(page.first().map(|e| e.seq), Some(1));
    assert!(page.len() <= 2);
    assert_eq!(
        repo.latest_snapshot(&record.id)
            .await
            .unwrap()
            .unwrap()
            .tick,
        *ticks.last().unwrap()
    );
    // Older checkpoints are rejected rather than rolling the world back.
    let mut stale = checkpoint(&mut sim, RuntimeState::default());
    stale.runtime.tick = ticks[0];
    assert!(matches!(
        repo.save_checkpoint(&record.id, "h", &stale, 2).await,
        Err(PersistError::StaleCheckpoint { .. })
    ));
}

async fn huge_seed_round_trips<R: WorldRepository>(repo: &R) {
    let (_, mut record, mut cp) = new_world();
    record.seed = u64::MAX - 3;
    record.config.seed = record.seed;
    cp.snapshot.config.seed = record.seed;
    repo.create_world(&record, &cp).await.unwrap();
    let got = repo.get_world(&record.id).await.unwrap().unwrap();
    assert_eq!(got.seed, u64::MAX - 3);
    assert_eq!(got.config.seed, u64::MAX - 3);
    assert_eq!(
        repo.latest_snapshot(&record.id)
            .await
            .unwrap()
            .unwrap()
            .config
            .seed,
        u64::MAX - 3
    );
}

fn sqlite_config(dir: &tempfile::TempDir) -> DatabaseConfig {
    DatabaseConfig {
        backend: Backend::Sqlite,
        url: format!("sqlite://{}/srishti.db", dir.path().display()),
        max_connections: 4,
    }
}

#[tokio::test]
async fn sqlite_contract() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::open(&sqlite_config(&dir), OpenMode::Initialise)
        .await
        .unwrap();
    assert_eq!(repo.backend(), Backend::Sqlite);
    contract(&repo).await;
}

#[tokio::test]
async fn sqlite_existing_mode_never_creates_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = sqlite_config(&dir);
    cfg.url.push_str("?mode=rwc");
    let err = Repository::open(&cfg, OpenMode::Existing)
        .await
        .err()
        .expect("must fail");
    assert!(matches!(err, PersistError::NotInitialised(_)), "{err:?}");
    assert!(!dir.path().join("srishti.db").exists());
    // After init, existing mode opens fine and data survives reopen.
    let repo = Repository::open(&cfg, OpenMode::Initialise).await.unwrap();
    let (_, record, cp) = new_world();
    repo.create_world(&record, &cp).await.unwrap();
    repo.close().await;
    let repo = Repository::open(&cfg, OpenMode::Existing).await.unwrap();
    assert!(repo.get_world(&record.id).await.unwrap().is_some());
}

#[tokio::test]
async fn backend_and_url_must_agree() {
    let cfg = DatabaseConfig {
        backend: Backend::Postgres,
        url: "sqlite://x.db".into(),
        max_connections: 1,
    };
    assert!(matches!(
        Repository::open(&cfg, OpenMode::Existing).await,
        Err(PersistError::Config(_))
    ));
}

fn postgres_url() -> Option<String> {
    match std::env::var("SRISHTI_TEST_POSTGRES_URL") {
        Ok(url) if !url.is_empty() => Some(url),
        _ => {
            assert!(
                std::env::var("SRISHTI_REQUIRE_POSTGRES").is_err(),
                "SRISHTI_TEST_POSTGRES_URL is required"
            );
            eprintln!("skipping PostgreSQL contract: SRISHTI_TEST_POSTGRES_URL not set");
            None
        }
    }
}

#[tokio::test]
async fn postgres_contract() {
    let Some(url) = postgres_url() else { return };
    let cfg = DatabaseConfig {
        backend: Backend::Postgres,
        url,
        max_connections: 4,
    };
    let repo = Repository::open(&cfg, OpenMode::Initialise).await.unwrap();
    assert_eq!(repo.backend(), Backend::Postgres);
    contract(&repo).await;
    // Re-opening an initialised database in existing mode works.
    Repository::open(&cfg, OpenMode::Existing).await.unwrap();
}
