//! The simulation thread and its clock scheduler.
//!
//! The ECS world lives on one dedicated OS thread. Everything else (API, persistence,
//! observers) talks to it through bounded channels, so a slow database or browser can never
//! stall a tick, and the thread never waits on async I/O.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use srishti_domain::{
    DeliberationOutcome, DeliberationRequest, EntityId, EntityRecord, HistoryEvent, RuntimeState,
};
use srishti_persistence::Checkpoint;
use srishti_protocol::{CognitionStatus, Durability, DurabilityState, ServerMessage, WorldStatus};
use srishti_simulation::Simulation;
use tokio::sync::{broadcast, mpsc, oneshot, watch};

use crate::config::RuntimeConfig;

pub const MIN_SPEED: f64 = 0.01;
pub const MAX_SPEED: f64 = 1000.0;
pub const MAX_STEP: u64 = 100_000;
/// Upper bound of ticks run in one scheduler wake, to keep commands responsive.
const MAX_TICKS_PER_WAKE: u64 = 20_000;
/// Wall-time budget per batch in maximum-speed mode.
const MAX_SPEED_SLICE: Duration = Duration::from_millis(20);
/// Minimum real time between tick-triggered checkpoints.
const MIN_CHECKPOINT_GAP: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub enum Control {
    Pause,
    Resume,
    Speed { multiplier: f64, max: bool },
    Step(u64),
    Checkpoint,
}

/// Observer acts that change the world itself. Recorded in history.
#[derive(Debug, Clone)]
pub enum Act {
    Intervene(srishti_domain::Intervention),
    Mode(srishti_domain::InterventionMode),
    /// New population ceilings (humans, animals); None keeps the current value.
    Limits(Option<u32>, Option<u32>),
}

/// Why an act was refused: `NotAllowed` maps to 409, `Invalid` to 422.
#[derive(Debug, Clone)]
pub enum ActRefused {
    NotAllowed(String),
    Invalid(String),
}

pub enum Command {
    Act(Act, oneshot::Sender<Result<(), ActRefused>>),
    Control(Control, Option<String>, oneshot::Sender<RuntimeState>),
    Entities(oneshot::Sender<Vec<EntityRecord>>),
    Entity(EntityId, oneshot::Sender<Option<EntityRecord>>),
    Chronicle(oneshot::Sender<Vec<srishti_domain::HistoryEvent>>),
    Settlements(oneshot::Sender<Vec<srishti_domain::Settlement>>),
    Economy(oneshot::Sender<srishti_domain::Economy>),
    Deliberations(usize, f32, f32, oneshot::Sender<Vec<DeliberationRequest>>),
    Deliberate(Box<DeliberationOutcome>, oneshot::Sender<Verdict>),
    AssignModel(
        EntityId,
        Option<String>,
        oneshot::Sender<Result<(), ActRefused>>,
    ),
    Snapshot(oneshot::Sender<ServerMessage>),
    Shutdown(oneshot::Sender<Checkpoint>),
}

/// Shared, cheaply readable view of persistence health. Written by the persistence task.
#[derive(Debug, Clone)]
pub struct DurabilityCell(pub Arc<Mutex<Durability>>);

impl DurabilityCell {
    pub fn new(backend: &str) -> Self {
        Self(Arc::new(Mutex::new(Durability {
            state: DurabilityState::Pending,
            backend: backend.into(),
            last_checkpoint_tick: None,
            last_checkpoint_wall_ms: None,
            last_checkpoint_duration_ms: None,
            last_error: None,
        })))
    }

    pub fn get(&self) -> Durability {
        self.0
            .lock()
            .map(|d| d.clone())
            .unwrap_or_else(|p| p.into_inner().clone())
    }

    pub fn update(&self, f: impl FnOnce(&mut Durability)) {
        let mut guard = self.0.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard);
    }
}

/// Shared view of deliberation activity, written by the cognition task. `None` when no
/// agent runtime is attached.
#[derive(Debug, Clone, Default)]
pub struct CognitionCell(pub Arc<Mutex<Option<CognitionStatus>>>);

impl CognitionCell {
    pub fn get(&self) -> Option<CognitionStatus> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut CognitionStatus)) {
        let mut guard = self.0.lock().unwrap_or_else(|p| p.into_inner());
        f(guard.get_or_insert_with(CognitionStatus::default));
    }
}

/// What the simulation made of a deliberation.
#[derive(Debug, Clone)]
pub struct Verdict {
    pub adopted: bool,
    /// The explanation when adopted, otherwise why not.
    pub text: String,
    /// Tick it was applied at.
    pub tick: u64,
}

/// Handles to talk to the running simulation.
#[derive(Clone)]
pub struct SimHandle {
    commands: SyncSender<Command>,
    pub status: watch::Receiver<Arc<WorldStatus>>,
    /// Shared frames, in order; each observer filters them for its own view.
    pub frames: broadcast::Sender<Arc<ServerMessage>>,
    pub events: broadcast::Sender<HistoryEvent>,
    pub observers: Arc<std::sync::atomic::AtomicU32>,
}

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("simulation command queue is full")]
    Busy,
    #[error("simulation has stopped")]
    Stopped,
}

impl SimHandle {
    fn send(&self, cmd: Command) -> Result<(), SendError> {
        self.commands.try_send(cmd).map_err(|e| match e {
            TrySendError::Full(_) => SendError::Busy,
            TrySendError::Disconnected(_) => SendError::Stopped,
        })
    }

    pub async fn control(
        &self,
        c: Control,
        notice: Option<String>,
    ) -> Result<RuntimeState, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Control(c, notice, tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn act(&self, act: Act) -> Result<Result<(), ActRefused>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Act(act, tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn entities(&self) -> Result<Vec<EntityRecord>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Entities(tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn entity(&self, id: EntityId) -> Result<Option<EntityRecord>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Entity(id, tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn chronicle(&self) -> Result<Vec<srishti_domain::HistoryEvent>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Chronicle(tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn settlements(&self) -> Result<Vec<srishti_domain::Settlement>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Settlements(tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn economy(&self) -> Result<srishti_domain::Economy, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Economy(tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    /// People who should deliberate now (taken off the waiting list).
    pub async fn deliberation_requests(
        &self,
        max: usize,
        cooldown_days: f32,
        ceiling_factor: f32,
    ) -> Result<Vec<DeliberationRequest>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Deliberations(
            max,
            cooldown_days,
            ceiling_factor,
            tx,
        ))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    /// Hand a finished deliberation to the simulation. True when a goal was adopted.
    pub async fn deliberate(&self, outcome: DeliberationOutcome) -> Result<Verdict, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Deliberate(Box::new(outcome), tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn assign_model(
        &self,
        id: EntityId,
        model: Option<String>,
    ) -> Result<Result<(), ActRefused>, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::AssignModel(id, model, tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    pub async fn snapshot_message(&self) -> Result<ServerMessage, SendError> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Snapshot(tx))?;
        rx.await.map_err(|_| SendError::Stopped)
    }

    /// Stop the simulation and return its final checkpoint. Blocks until the thread replies.
    pub async fn shutdown(&self) -> Result<Checkpoint, SendError> {
        let (tx, rx) = oneshot::channel();
        // Shutdown must not be dropped because the queue is momentarily full.
        let commands = self.commands.clone();
        tokio::task::spawn_blocking(move || commands.send(Command::Shutdown(tx)))
            .await
            .map_err(|_| SendError::Stopped)?
            .map_err(|_| SendError::Stopped)?;
        rx.await.map_err(|_| SendError::Stopped)
    }
}

pub struct SpawnArgs {
    pub sim: Simulation,
    pub runtime: RuntimeState,
    pub config: RuntimeConfig,
    pub durability: DurabilityCell,
    pub cognition: CognitionCell,
    pub checkpoints: mpsc::Sender<Checkpoint>,
}

pub fn spawn(args: SpawnArgs) -> (SimHandle, std::thread::JoinHandle<()>) {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::sync_channel(256);
    let (events_tx, _) = broadcast::channel(1024);
    let observers = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let mut sim_loop = SimLoop::new(args, events_tx.clone(), observers.clone());
    let (status_tx, status_rx) = watch::channel(Arc::new(sim_loop.status()));
    // 64 frames is 16 s at the default rate; an observer further behind resyncs.
    let (frame_tx, _) = broadcast::channel(64);
    sim_loop.known = sim_loop.sim.entity_ids().into_iter().collect();
    let join = std::thread::Builder::new()
        .name("srishti-sim".into())
        .spawn({
            let frame_tx = frame_tx.clone();
            move || sim_loop.run(cmd_rx, status_tx, frame_tx)
        })
        .expect("spawn simulation thread");
    (
        SimHandle {
            commands: cmd_tx,
            status: status_rx,
            frames: frame_tx,
            events: events_tx,
            observers,
        },
        join,
    )
}

struct SimLoop {
    sim: Simulation,
    runtime: RuntimeState,
    cfg: RuntimeConfig,
    durability: DurabilityCell,
    cognition: CognitionCell,
    checkpoints: mpsc::Sender<Checkpoint>,
    events_tx: broadcast::Sender<HistoryEvent>,
    observers: Arc<std::sync::atomic::AtomicU32>,
    /// Events produced but not yet handed to the persistence task.
    unsaved_events: Vec<HistoryEvent>,
    accumulator: f64,
    dropped_ticks: u64,
    last_checkpoint_tick: u64,
    last_checkpoint_at: Instant,
    checkpoint_requested: bool,
    runtime_dirty: bool,
    rate_window_start: Instant,
    rate_window_ticks: u64,
    measured_tps: f64,
    frame_count: u64,
    notice: Option<String>,
    /// Entity ids as of the last frame, and buildings whose shape changed since (M6b).
    known: std::collections::BTreeSet<EntityId>,
    reshaped: std::collections::BTreeSet<EntityId>,
}

impl SimLoop {
    fn new(
        args: SpawnArgs,
        events_tx: broadcast::Sender<HistoryEvent>,
        observers: Arc<std::sync::atomic::AtomicU32>,
    ) -> Self {
        let tick = args.sim.tick();
        let mut runtime = args.runtime;
        runtime.tick = tick;
        Self {
            sim: args.sim,
            runtime,
            cfg: args.config,
            durability: args.durability,
            cognition: args.cognition,
            checkpoints: args.checkpoints,
            events_tx,
            observers,
            unsaved_events: Vec::new(),
            accumulator: 0.0,
            dropped_ticks: 0,
            last_checkpoint_tick: tick,
            last_checkpoint_at: Instant::now(),
            checkpoint_requested: false,
            runtime_dirty: false,
            rate_window_start: Instant::now(),
            rate_window_ticks: 0,
            measured_tps: 0.0,
            frame_count: 0,
            notice: None,
            known: Default::default(),
            reshaped: Default::default(),
        }
    }

    fn run(
        mut self,
        commands: Receiver<Command>,
        status_tx: watch::Sender<Arc<WorldStatus>>,
        frame_tx: broadcast::Sender<Arc<ServerMessage>>,
    ) {
        let publish_every = Duration::from_secs_f64(1.0 / self.cfg.publish_hz);
        let mut last_wake = Instant::now();
        let mut next_publish = Instant::now();
        tracing::info!(
            tick = self.sim.tick(),
            paused = self.runtime.paused,
            speed = self.runtime.speed,
            "simulation thread started"
        );
        loop {
            let wait = self.wait_time(next_publish);
            let first = match commands.recv_timeout(wait) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    tracing::warn!(
                        "command channel closed; stopping simulation without final checkpoint"
                    );
                    return;
                }
            };
            for cmd in first
                .into_iter()
                .chain(std::iter::from_fn(|| commands.try_recv().ok()))
            {
                if let Command::Shutdown(reply) = cmd {
                    self.collect_events();
                    match self.make_checkpoint() {
                        Some(cp) => {
                            let _ = reply.send(cp);
                        }
                        None => tracing::error!("final snapshot failed; nothing to persist"),
                    }
                    tracing::info!(tick = self.sim.tick(), "simulation thread stopped");
                    return;
                }
                self.handle(cmd);
            }

            let now = Instant::now();
            let elapsed = now.duration_since(last_wake);
            last_wake = now;
            self.advance(elapsed);
            self.collect_events();
            self.update_rate();

            if Instant::now() >= next_publish {
                self.frame_count += 1;
                let with_resources = self
                    .frame_count
                    .is_multiple_of(self.cfg.publish_hz.ceil() as u64);
                let _ = frame_tx.send(Arc::new(self.frame(with_resources)));
                let _ = status_tx.send(Arc::new(self.status()));
                next_publish = Instant::now() + publish_every;
            }
            self.maybe_checkpoint();
        }
    }

    /// How long the thread may sleep waiting for commands.
    fn wait_time(&self, next_publish: Instant) -> Duration {
        let until_publish = next_publish.saturating_duration_since(Instant::now());
        if self.runtime.paused {
            return until_publish.max(Duration::from_millis(5));
        }
        if self.runtime.max_speed {
            return Duration::ZERO;
        }
        let rate = self.cfg.base_ticks_per_second * self.runtime.speed;
        let until_tick = Duration::from_secs_f64(((1.0 - self.accumulator) / rate).max(0.0));
        until_tick.min(until_publish)
    }

    fn advance(&mut self, elapsed: Duration) {
        if self.runtime.paused {
            self.accumulator = 0.0;
            return;
        }
        if self.runtime.max_speed {
            let start = Instant::now();
            let mut ran = 0;
            while ran < MAX_TICKS_PER_WAKE && start.elapsed() < MAX_SPEED_SLICE {
                self.sim.step(64);
                ran += 64;
            }
            self.rate_window_ticks += ran;
            return;
        }
        self.accumulator +=
            elapsed.as_secs_f64() * self.cfg.base_ticks_per_second * self.runtime.speed;
        let due = self.accumulator.floor() as u64;
        let run = due.min(MAX_TICKS_PER_WAKE);
        if due > run {
            // The host cannot keep up; drop the backlog instead of spiralling.
            self.dropped_ticks += due - run;
            self.accumulator = 0.0;
        } else {
            self.accumulator -= run as f64;
        }
        self.sim.step(run);
        self.rate_window_ticks += run;
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Control(c, notice, reply) => {
                tracing::info!(control = ?c, "clock control");
                match c {
                    Control::Pause => self.runtime.paused = true,
                    Control::Resume => {
                        self.runtime.paused = false;
                        self.notice = None;
                    }
                    Control::Speed { multiplier, max } => {
                        self.runtime.max_speed = max;
                        if !max {
                            self.runtime.speed = multiplier.clamp(MIN_SPEED, MAX_SPEED);
                        }
                        self.accumulator = 0.0;
                    }
                    Control::Step(n) => {
                        let n = n.min(MAX_STEP);
                        self.sim.step(n);
                        self.rate_window_ticks += n;
                    }
                    Control::Checkpoint => self.checkpoint_requested = true,
                }
                if notice.is_some() {
                    self.notice = notice;
                }
                self.runtime_dirty = true;
                self.runtime.tick = self.sim.tick();
                let _ = reply.send(self.runtime);
            }
            Command::Act(act, reply) => {
                tracing::info!(?act, "observer act");
                let result = match act {
                    Act::Intervene(i) => self.sim.intervene(i),
                    Act::Mode(m) => self.sim.set_intervention_mode(m),
                    Act::Limits(h, a) => self.sim.set_population_limits(h, a),
                };
                let result = result.map_err(|e| match e {
                    srishti_simulation::SimError::NotAllowed(m) => ActRefused::NotAllowed(m),
                    other => ActRefused::Invalid(other.to_string()),
                });
                if result.is_ok() {
                    // Make the act and its history entry durable promptly.
                    self.collect_events();
                    self.checkpoint_requested = true;
                }
                let _ = reply.send(result);
            }
            Command::Entities(reply) => {
                let _ = reply.send(self.sim.entities());
            }
            Command::Entity(id, reply) => {
                let _ = reply.send(self.sim.entity(id));
            }
            Command::Settlements(reply) => {
                let _ = reply.send(self.sim.settlements().to_vec());
            }
            Command::Economy(reply) => {
                let mut e = self.sim.economy().clone();
                // Working data for finding markets; not part of the public record.
                e.recent.clear();
                let _ = reply.send(e);
            }
            Command::Chronicle(reply) => {
                let _ = reply.send(self.sim.chronicle().to_vec());
            }
            Command::Deliberations(max, cooldown, ceiling, reply) => {
                let _ = reply.send(
                    self.sim
                        .deliberation_requests_within(max, cooldown, ceiling),
                );
            }
            Command::Deliberate(outcome, reply) => {
                let tick = self.sim.tick();
                let (adopted, text) = self.sim.deliberate_verdict(*outcome);
                self.collect_events();
                let _ = reply.send(Verdict {
                    adopted,
                    text,
                    tick,
                });
            }
            Command::AssignModel(id, model, reply) => {
                tracing::info!(entity = id.0, ?model, "model assigned");
                let result = self
                    .sim
                    .assign_model(id, model)
                    .map_err(|e| ActRefused::Invalid(e.to_string()));
                if result.is_ok() {
                    self.collect_events();
                    self.checkpoint_requested = true;
                }
                let _ = reply.send(result);
            }
            Command::Snapshot(reply) => {
                let _ = reply.send(ServerMessage::Snapshot {
                    status: Box::new(self.status()),
                    terrain: self.sim.terrain().clone(),
                    entities: self
                        .sim
                        .entities()
                        .into_iter()
                        .map(crate::view::observer_record)
                        .collect(),
                });
            }
            Command::Shutdown(_) => unreachable!("handled by the loop"),
        }
    }

    fn collect_events(&mut self) {
        for e in self.sim.drain_events() {
            use srishti_domain::EventKind as K;
            match &e.kind {
                K::StructureStarted { entity, .. }
                | K::StructureCompleted { entity, .. }
                | K::StructureRuined { entity, .. } => {
                    self.reshaped.insert(*entity);
                }
                K::Harvested { field, .. } => {
                    self.reshaped.insert(*field);
                }
                _ => {}
            }
            let _ = self.events_tx.send(e.clone());
            self.unsaved_events.push(e);
        }
    }

    fn update_rate(&mut self) {
        let window = self.rate_window_start.elapsed();
        if window >= Duration::from_secs(1) {
            self.measured_tps = self.rate_window_ticks as f64 / window.as_secs_f64();
            self.rate_window_ticks = 0;
            self.rate_window_start = Instant::now();
        }
    }

    fn make_checkpoint(&mut self) -> Option<Checkpoint> {
        self.runtime.tick = self.sim.tick();
        let snapshot = match self.sim.snapshot() {
            Ok(s) => s,
            Err(e) => {
                tracing::error!(error = %e, "snapshot failed");
                return None;
            }
        };
        Some(Checkpoint {
            snapshot,
            events: std::mem::take(&mut self.unsaved_events),
            runtime: self.runtime,
            wall_ms: crate::now_ms(),
        })
    }

    fn maybe_checkpoint(&mut self) {
        let tick = self.sim.tick();
        // At high multipliers the tick trigger fires constantly; cap the write rate.
        let ticks_due = tick.saturating_sub(self.last_checkpoint_tick)
            >= self.cfg.checkpoint_every_ticks
            && self.last_checkpoint_at.elapsed() >= MIN_CHECKPOINT_GAP;
        let time_due = self.last_checkpoint_at.elapsed()
            >= Duration::from_secs(self.cfg.checkpoint_every_secs)
            && (tick != self.last_checkpoint_tick
                || self.runtime_dirty
                || !self.unsaved_events.is_empty());
        if !(ticks_due || time_due || self.checkpoint_requested) {
            return;
        }
        let Some(cp) = self.make_checkpoint() else {
            return;
        };
        match self.checkpoints.try_send(cp) {
            Ok(()) => {
                self.last_checkpoint_tick = tick;
                self.last_checkpoint_at = Instant::now();
                self.checkpoint_requested = false;
                self.runtime_dirty = false;
            }
            Err(mpsc::error::TrySendError::Full(cp))
            | Err(mpsc::error::TrySendError::Closed(cp)) => {
                // Persistence is behind. Keep the events; retry on the next due check.
                let mut events = cp.events;
                events.append(&mut self.unsaved_events);
                self.unsaved_events = events;
                self.last_checkpoint_at = Instant::now();
                tracing::warn!(tick, "checkpoint queue full; will retry");
            }
        }
    }

    /// The shared frame: every mover, resource levels when due, and what appeared,
    /// changed shape or went since the last frame. Built from light queries, never from
    /// full entity records (M6b).
    fn frame(&mut self, with_resources: bool) -> ServerMessage {
        let movers = self
            .sim
            .movers()
            .iter()
            .map(crate::view::mover_dto)
            .collect();
        let resources = with_resources.then(|| {
            self.sim
                .resource_levels()
                .into_iter()
                .map(|(id, q)| (id, (q * 10.0).round() / 10.0))
                .collect()
        });
        let now: std::collections::BTreeSet<EntityId> = self.sim.entity_ids().into_iter().collect();
        let despawned: Vec<EntityId> = self.known.difference(&now).copied().collect();
        let mut fresh: std::collections::BTreeSet<EntityId> =
            now.difference(&self.known).copied().collect();
        fresh.extend(self.reshaped.iter().filter(|id| now.contains(id)));
        self.reshaped.clear();
        let spawned = if fresh.is_empty() {
            Vec::new()
        } else {
            self.sim
                .entities_in(&fresh)
                .into_iter()
                .map(crate::view::observer_record)
                .collect()
        };
        self.known = now;
        ServerMessage::Frame {
            tick: self.sim.tick(),
            movers,
            resources,
            spawned,
            despawned,
            full: true,
        }
    }

    fn status(&mut self) -> WorldStatus {
        let time = self.sim.time();
        let census = self.sim.census();
        let cfg = self.sim.config();
        WorldStatus {
            world_id: self.sim.world_id().to_string(),
            name: cfg.name.clone(),
            seed: cfg.seed,
            sim_version: srishti_domain::SIM_VERSION.into(),
            tick: time.tick,
            day: time.day,
            minute_of_day: time.minute_of_day,
            is_daylight: time.is_daylight,
            year: time.year,
            season: time.season,
            paused: self.runtime.paused,
            speed: self.runtime.speed,
            max_speed: self.runtime.max_speed,
            ticks_per_day: cfg.ticks_per_day,
            base_ticks_per_second: self.cfg.base_ticks_per_second,
            measured_ticks_per_second: (self.measured_tps * 10.0).round() / 10.0,
            dropped_ticks: self.dropped_ticks,
            humans: census.humans,
            animals: census.animals,
            resources: census.resources,
            max_humans: cfg.max_humans,
            max_animals: cfg.max_animals,
            population: srishti_protocol::Population {
                stages: census.stages,
                pregnancies: census.pregnancies,
                max_generation: census.max_generation,
                totals: census.stats,
                structures: census.structures,
                sites: census.sites,
                ruins: census.ruins,
                knowledge: census.knowledge,
                discoveries: census.discoveries,
                roles: census.roles,
                settlements: self
                    .sim
                    .settlements()
                    .iter()
                    .filter(|s| s.active())
                    .map(|s| srishti_protocol::SettlementSummary {
                        id: s.id,
                        name: s.name.clone(),
                        x: s.center.x,
                        y: s.center.y,
                        radius: s.radius,
                        residents: s.residents.len() as u32,
                        structures: s.structures.len() as u32,
                        stored_food: s.stored_food,
                        founded_tick: s.founded_tick,
                        pressure: s.pressure,
                        leader: s.office.as_ref().map(|o| o.leader),
                        acceptance: s.office.as_ref().map(|o| o.acceptance),
                        priority: s.office.as_ref().and_then(|o| o.priority),
                        election_tick: s.election_tick,
                        form: s.form,
                        council: s
                            .office
                            .as_ref()
                            .map(|o| o.council.clone())
                            .unwrap_or_default(),
                        heir: s.office.as_ref().and_then(|o| o.heir),
                        rules: s.rules.clone(),
                        schools: s.schools.iter().map(|x| x.teacher).collect(),
                        exiled: s.exiled.len() as u32,
                        federation: s.federation,
                        factions: s.factions.iter().map(|f| f.members.len() as u32).collect(),
                        relations: s
                            .relations
                            .iter()
                            .map(|r| srishti_protocol::StanceSummary {
                                other: r.other,
                                stance: r.stance,
                                raids: r.raids,
                                at_war: r.at_war,
                            })
                            .collect(),
                    })
                    .collect(),
                stored_food: census.stored_food,
                trade: {
                    let e = self.sim.economy();
                    srishti_protocol::TradeSummary {
                        exchanges: e.exchanges,
                        markets: e.markets.len() as u32,
                        money: e.money,
                    }
                },
            },
            intervention_mode: cfg.intervention_mode,
            influenced: self.sim.influenced(),
            observers: self.observers.load(std::sync::atomic::Ordering::Relaxed),
            durability: self.durability.get(),
            notice: self.notice.clone(),
            cognition: self.cognition.get().map(|mut c| {
                c.waiting = self.sim.pondering() as u32;
                let (today, ceiling, held) = self.sim.deliberation_load();
                c.thoughts_today = today as u64;
                c.daily_ceiling = ceiling as u64;
                c.held_back = held;
                c
            }),
        }
    }
}
