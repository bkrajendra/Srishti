//! Srishti host: composes the simulation thread, persistence and the observer API into one
//! long-running service that never depends on a browser being connected.

pub mod api;
pub mod audit;
pub mod budget;
pub mod cognition;
pub mod config;
pub mod persist;
pub mod runtime;
pub mod view;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use srishti_domain::{RuntimeState, WorldConfig};
use srishti_persistence::{Checkpoint, OpenMode, Repository, WorldRecord, WorldRepository};
use srishti_simulation::Simulation;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::config::HostConfig;
use crate::runtime::{CognitionCell, DurabilityCell, SimHandle};

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn owner_id() -> String {
    let short = uuid::Uuid::new_v4().simple().to_string();
    format!("host-{}-{}", std::process::id(), &short[..8])
}

/// Create the database if needed (SQLite file and schema) and a new world in it.
pub async fn init_world(
    cfg: &HostConfig,
    world: WorldConfig,
    id: Option<String>,
) -> anyhow::Result<WorldRecord> {
    world.validate()?;
    if let Some(path) = cfg.database.url.strip_prefix("sqlite://") {
        let path = path.split('?').next().unwrap_or(path);
        if let Some(parent) = std::path::Path::new(path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
    }
    let repo = Repository::open(&cfg.database, OpenMode::Initialise).await?;
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let mut sim = Simulation::create(&id, world.clone())?;
    let runtime = RuntimeState::default();
    let now = now_ms();
    let record = WorldRecord {
        id: id.clone(),
        name: world.name.clone(),
        seed: world.seed,
        sim_version: srishti_domain::SIM_VERSION.into(),
        config: world,
        created_at_ms: now,
        updated_at_ms: now,
        runtime,
        lease_owner: None,
        lease_expires_ms: None,
    };
    let cp = Checkpoint {
        snapshot: sim.snapshot()?,
        events: sim.drain_events(),
        runtime,
        wall_ms: now,
    };
    repo.create_world(&record, &cp).await?;
    repo.close().await;
    Ok(record)
}

async fn select_world(repo: &Repository, requested: Option<&str>) -> anyhow::Result<WorldRecord> {
    match requested {
        Some(id) => repo
            .get_world(id)
            .await?
            .ok_or_else(|| anyhow!("world '{id}' not found")),
        None => {
            let mut worlds = repo.list_worlds().await?;
            match worlds.len() {
                0 => bail!("no worlds in this database; create one with `srishti-host init`"),
                1 => Ok(worlds.remove(0)),
                n => bail!("{n} worlds found; choose one with --world"),
            }
        }
    }
}

/// Open the database without creating anything, take the world lease and restore the world.
async fn load(
    cfg: &HostConfig,
    requested: Option<&str>,
) -> anyhow::Result<(Arc<Repository>, WorldRecord, Simulation, String)> {
    let repo = Arc::new(Repository::open(&cfg.database, OpenMode::Existing).await?);
    let world = select_world(&repo, requested).await?;
    let owner = owner_id();
    let ttl_ms = (cfg.runtime.lease_ttl_secs * 1000) as i64;
    repo.acquire_lease(&world.id, &owner, now_ms(), ttl_ms)
        .await?;
    let snapshot = repo
        .latest_snapshot(&world.id)
        .await?
        .ok_or_else(|| anyhow!("world '{}' has no snapshot", world.id))?;
    if snapshot.tick != world.runtime.tick {
        tracing::warn!(
            snapshot = snapshot.tick,
            world = world.runtime.tick,
            "snapshot and world tick differ; using snapshot"
        );
    }
    let sim = Simulation::restore(snapshot).context("restoring world snapshot")?;
    Ok((repo, world, sim, owner))
}

/// A running host. Dropping it without [`RunningHost::stop`] loses progress since the last checkpoint.
pub struct RunningHost {
    pub addr: SocketAddr,
    pub sim: SimHandle,
    pub world_id: String,
    repo: Arc<Repository>,
    owner: String,
    checkpoints: mpsc::Sender<Checkpoint>,
    writer: JoinHandle<()>,
    heartbeat: JoinHandle<()>,
    server: JoinHandle<()>,
    server_stop: oneshot::Sender<()>,
    cognition: JoinHandle<()>,
    cognition_stop: oneshot::Sender<()>,
    audit_writer: Option<JoinHandle<()>>,
    budget: budget::Budget,
    budget_writer: JoinHandle<()>,
    sim_thread: std::thread::JoinHandle<()>,
}

pub async fn start(cfg: &HostConfig, requested_world: Option<&str>) -> anyhow::Result<RunningHost> {
    cfg.validate_serving()?;
    let (repo, world, sim, owner) = load(cfg, requested_world).await?;
    let backend = repo.backend();
    tracing::info!(world = %world.id, name = %world.name, tick = sim.tick(), backend = backend.as_str(), owner = %owner, "world restored");

    let durability = DurabilityCell::new(backend.as_str());
    let cognition_cell = CognitionCell::default();
    let (cp_tx, cp_rx) = mpsc::channel(2);
    let (sim_handle, sim_thread) = runtime::spawn(runtime::SpawnArgs {
        sim,
        runtime: world.runtime,
        config: cfg.runtime.clone(),
        durability: durability.clone(),
        cognition: cognition_cell.clone(),
        checkpoints: cp_tx.clone(),
    });
    let registry = Arc::new(srishti_cognition::Registry::new(&cfg.cognition));
    let (cognition_stop, cognition_stop_rx) = oneshot::channel();
    let (audit, audit_writer) = audit::Audit::start(
        cfg.cognition.audit.clone(),
        registry.clone(),
        cognition_cell.clone(),
        repo.clone(),
        world.id.clone(),
    );
    let (budget, budget_writer) = budget::Budget::start(
        repo.clone(),
        world.id.clone(),
        cfg.cognition.monthly_cap_inr,
        cognition_cell.clone(),
    )
    .await?;
    let cognition = tokio::spawn(cognition::run(
        sim_handle.clone(),
        registry.clone(),
        cfg.cognition.clone(),
        cognition_cell,
        audit,
        budget.clone(),
        cognition_stop_rx,
    ));

    let writer = persist::Writer {
        repo: repo.clone(),
        world_id: world.id.clone(),
        owner: owner.clone(),
        keep_snapshots: cfg.runtime.keep_snapshots,
        max_degraded: Duration::from_secs(cfg.runtime.max_degraded_secs),
        durability: durability.clone(),
    };
    let writer = tokio::spawn(writer.run(cp_rx, sim_handle.clone()));
    let heartbeat = tokio::spawn(persist::lease_heartbeat(
        repo.clone(),
        world.id.clone(),
        owner.clone(),
        Duration::from_secs(cfg.runtime.lease_ttl_secs),
        sim_handle.clone(),
        durability,
    ));

    let state = api::AppState {
        sim: sim_handle.clone(),
        repo: repo.clone(),
        world_id: world.id.clone(),
        admin_token: cfg.server.admin_token.as_deref().map(Arc::from),
        registry,
        budget: budget.clone(),
    };
    if state.admin_token.is_none() {
        tracing::warn!(
            "SRISHTI_ADMIN_TOKEN not set; control endpoints are open to local clients only"
        );
    }
    let listener = tokio::net::TcpListener::bind(cfg.server.bind)
        .await
        .with_context(|| format!("binding {}", cfg.server.bind))?;
    let addr = listener.local_addr()?;
    let (server_stop, stop_rx) = oneshot::channel::<()>();
    let web_dir = cfg.server.web_dir.as_deref().filter(|d| {
        let ok = d.join("index.html").is_file();
        if !ok {
            tracing::warn!(dir = %d.display(), "web_dir has no index.html; browser observer not served");
        }
        ok
    });
    let site_dir = cfg.server.site_dir.as_deref().filter(|d| {
        let ok = d.join("index.html").is_file();
        if !ok {
            tracing::warn!(dir = %d.display(), "site_dir has no index.html; landing page not served");
        }
        ok
    });
    if site_dir.is_some() && cfg.server.base_path.is_empty() {
        tracing::warn!("site_dir is only served when base_path is set; ignoring it");
    }
    let base_path = cfg.server.base_path.clone();
    let app = api::mount(api::router(state, web_dir), &base_path, site_dir);
    let server = tokio::spawn(async move {
        let result = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = stop_rx.await;
            })
            .await;
        if let Err(e) = result {
            tracing::error!(error = %e, "http server failed");
        }
    });
    if web_dir.is_some() {
        tracing::info!(%addr, "observer API listening; open http://{addr}{base_path}/ in a browser");
    } else {
        tracing::info!(%addr, "observer API listening");
    }

    Ok(RunningHost {
        addr,
        sim: sim_handle,
        world_id: world.id,
        repo,
        owner,
        checkpoints: cp_tx,
        writer,
        heartbeat,
        server,
        server_stop,
        cognition,
        cognition_stop,
        audit_writer,
        budget,
        budget_writer,
        sim_thread,
    })
}

impl RunningHost {
    /// Graceful shutdown: stop accepting requests, take a final consistent snapshot, flush it,
    /// release the lease. Returns the tick that was persisted.
    pub async fn stop(self) -> anyhow::Result<u64> {
        let _ = self.server_stop.send(());
        // Open WebSocket observers would hold graceful shutdown forever; cap the wait.
        let mut server = self.server;
        if tokio::time::timeout(Duration::from_secs(2), &mut server)
            .await
            .is_err()
        {
            server.abort();
        }
        // Stop asking models; answers still in flight are dropped with the simulation.
        let _ = self.cognition_stop.send(());
        let mut cognition = self.cognition;
        if tokio::time::timeout(Duration::from_secs(2), &mut cognition)
            .await
            .is_err()
        {
            cognition.abort();
        }
        // Flush audit records already queued; calls still in flight are not waited for.
        if let Some(mut w) = self.audit_writer
            && tokio::time::timeout(Duration::from_secs(2), &mut w)
                .await
                .is_err()
        {
            w.abort();
        }
        self.budget_writer.abort();
        if let Err(e) = self.budget.flush().await {
            tracing::warn!(error = %e, "could not save this month's LLM spend");
        }
        let final_cp = self
            .sim
            .shutdown()
            .await
            .map_err(|e| anyhow!("final checkpoint: {e}"))?;
        let tick = final_cp.runtime.tick;
        self.heartbeat.abort();
        let queued = self.checkpoints.send(final_cp).await;
        drop(self.checkpoints);
        let flushed = tokio::time::timeout(Duration::from_secs(30), self.writer).await;
        let _ = tokio::task::spawn_blocking(move || self.sim_thread.join()).await;
        let result = match (queued, flushed) {
            (Ok(()), Ok(Ok(()))) => Ok(tick),
            _ => Err(anyhow!(
                "final checkpoint at tick {tick} may not be durable"
            )),
        };
        if let Err(e) = self.repo.release_lease(&self.world_id, &self.owner).await {
            tracing::warn!(error = %e, "could not release world lease; it will expire");
        }
        self.repo.close().await;
        if result.is_ok() {
            tracing::info!(tick, "world saved; host stopped");
        }
        result
    }
}

/// Headless batch mode: restore, run `ticks` as fast as possible, checkpoint, exit.
pub async fn advance(
    cfg: &HostConfig,
    requested_world: Option<&str>,
    ticks: u64,
) -> anyhow::Result<u64> {
    let (repo, world, mut sim, owner) = load(cfg, requested_world).await?;
    let started = std::time::Instant::now();
    let mut events = Vec::new();
    let mut done = 0;
    while done < ticks {
        let n = (ticks - done).min(cfg.runtime.checkpoint_every_ticks.max(1000));
        sim.step(n);
        done += n;
        events.append(&mut sim.drain_events());
        let mut runtime = world.runtime;
        runtime.tick = sim.tick();
        let cp = Checkpoint {
            snapshot: sim.snapshot()?,
            events: std::mem::take(&mut events),
            runtime,
            wall_ms: now_ms(),
        };
        repo.save_checkpoint(&world.id, &owner, &cp, cfg.runtime.keep_snapshots)
            .await?;
        repo.renew_lease(
            &world.id,
            &owner,
            now_ms(),
            (cfg.runtime.lease_ttl_secs * 1000) as i64,
        )
        .await?;
    }
    let secs = started.elapsed().as_secs_f64();
    tracing::info!(
        ticks,
        secs,
        tps = ticks as f64 / secs.max(1e-9),
        tick = sim.tick(),
        "advanced headlessly"
    );
    repo.release_lease(&world.id, &owner).await?;
    repo.close().await;
    Ok(sim.tick())
}

pub async fn list_worlds(cfg: &HostConfig) -> anyhow::Result<Vec<WorldRecord>> {
    let repo = Repository::open(&cfg.database, OpenMode::Existing).await?;
    let worlds = repo.list_worlds().await?;
    repo.close().await;
    Ok(worlds)
}
