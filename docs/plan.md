# Srishti implementation plan

Status: living document. Current: M0a done; next M0b (browser observer). Source of truth for requirements is [spec.md](spec.md) (v0.3). This file records how we build it, in what order, and the choices the spec left open.

## 1. Approach

- Follow the spec's stack as decided (section 2.1, 18.1). No substitutions.
- Build vertically in milestones that each end in a runnable, tested system. Every milestone keeps the world headless-first and the Rust host authoritative.
- Start with few crates and split only when a boundary is stable (spec section 28 allows this).
- Determinism first: single-threaded ECS schedule, seeded ChaCha RNG stored in the snapshot, stable entity IDs. Parallel systems come later, only after profiling, and only where they do not break replay tests.

## 2. Decisions on open points

| Topic (spec ref) | Decision for now | Why / reversible? |
|---|---|---|
| Crate layout (28) | `srishti-domain`, `srishti-simulation`, `srishti-persistence` (trait + SQLite + PostgreSQL modules), `srishti-protocol`, `services/srishti-host` | Small and cohesive. Adapters split into their own crates when they grow. Cheap to change. |
| World geometry (30.1) | 2D tile grid (default 64 x 64, 1 tile = 10 m) with per-tile elevation, rendered as 3D terrain later | Simple spatial queries and pathfinding; a heightmap can be derived from it. |
| Tick length (16) | 1 tick = 1 simulated minute, 1440 ticks per day, configurable per world | Matches spec suggestion. |
| Baseline clock mapping (30.3) | Normal speed (1x) = 1 tick per real second, so 1 sim day = 24 real minutes. Configurable `base_ticks_per_second` | Watchable at 1x; 100x gives a day in about 15 s. |
| Speed control | Multiplier in [0.01, 1000] plus `max` mode and `step N` | Spec 16.1. |
| Scheduler | Accumulator: elapsed real time x multiplier x base rate gives whole ticks; capped per wake to avoid spiral of death, backlog exposed as a metric | Spec 16.2. |
| ECS threading | Simulation runs on its own OS thread; `bevy_ecs` schedule uses the single-threaded executor | Reproducibility; Tokio stays free for API and I/O. |
| Durability model (21.4) | Checkpoint = full snapshot + pending history events in one DB transaction. Every 300 ticks (at most once per real second) or every 30 s real time when anything changed, plus on graceful shutdown. RPO = `checkpoint_every_secs` | Simplest correct design at 10 to 1000 entities. Incremental state-change log added only if snapshot cost becomes a problem. |
| Persistence failure policy (16.3) | Report `durability=degraded`, keep retrying; pause the world after `max_degraded_secs` (default 120) so unsaved progress is bounded | Explicit and visible, never silently claims durability. |
| World ownership (19.2) | DB lease row per world (`lease_owner`, `lease_expires_at`), renewed by heartbeat, released on shutdown. A second host refuses to run the world | Prevents duplicate runtimes after failed restarts. |
| Backend safety (25.6) | `run` never creates a database. Only `init` creates one. Backend kind is stored in a `meta` table and checked on open | Switching config cannot silently open or overwrite another DB. |
| JSON storage (18.6) | SQLite: JSON as TEXT. PostgreSQL: JSONB. Same logical payload | Spec 18.6. |
| Control API auth (19.2, 24.4) | Bearer token from `SRISHTI_ADMIN_TOKEN` for state-changing endpoints. If unset, the host binds only to loopback and logs a warning | Minimal, safe default for a single-host prototype. |
| Live protocol (22.4) | JSON over WebSocket, versioned envelope `{v, kind, world_id, seq, ...}`; snapshot on connect then throttled frames (default 4 Hz) | Binary later only after profiling. |
| LLM / Rig (7.3) | Deferred to milestone M3. Not a Phase 0 dependency | Spec roadmap places it in Phase 3. |
| Cross-backend export/import (30.14) | Not in first release. Snapshots are portable JSON so an export command is cheap later | Low priority. |
| Web client tooling | pnpm, Vite, React 19, Babylon.js, Tailwind + shadcn/ui, Zustand, TanStack Query | Spec 18.1. |

## 3. Milestones

Work is committed directly to `main`. "Done" means the exit test passes in CI.

### M0a: Simulation foundation, backend (done, 2026-12-10)

- Cargo workspace, pinned versions, `rust-toolchain`, CI (fmt, clippy, tests on SQLite and PostgreSQL service container).
- Domain types: IDs, world config, versioned snapshot schema, history events.
- World generation from seed: terrain grid (grass, forest, water, stone, clay, hill), resource nodes (water, berries, wood, stone, clay, fibre), 10 humans, 10 to 20 animals placed on safe walkable tiles near water.
- `bevy_ecs` world with fixed, documented system order (spec 16.4 subset): clock, environment regeneration, movement, grazing, event recording.
- Custom world clock: pause, resume, speed multiplier, max speed, single step, day/night derived from ticks.
- Snapshot and restore of the full ECS world including RNG state. Determinism test: run A for N+M ticks equals run B for N ticks, snapshot, restore, M ticks.
- Persistence contract (trait) with SQLite and PostgreSQL adapters via SQLx, separate migration sets, shared contract test suite run against both.
- `srishti-host` binary: `init`, `run`, `status`, `advance` (headless) commands. Axum API: health, readiness, world status, control (pause, resume, speed, step, snapshot), entity listing, events, WebSocket stream. Graceful shutdown with final checkpoint. Lease handling. Durability status.
- Docker Compose for PostgreSQL; sample config.

Exit: headless world runs many simulated days without corruption, with no browser; clock controls work; save/restore contract tests pass on both backends.

Delivered as described. CI is green on GitHub (fmt, clippy, tests on SQLite and PostgreSQL). Not yet verified: the `Dockerfile` build (Docker Hub rate-limited in the dev container).

### M0b: Browser observer bootstrap

- `apps/web`: React + TS + Vite, Babylon.js scene in a managed component, WebGL 2.
- Terrain, resources, humans and animals as instanced meshes; interpolation between frames.
- Clock controls, connection status separate from world status, reconnect with fresh snapshot.
- Entity picking and a basic inspector panel.

Exit: browser attaches to a running world, disconnect/reconnect leaves the world unaffected (spec 25.5).

### M1: Survival and lifecycle (spec Phase 1)

Needs (hunger, thirst, energy, safety), health, basic emotions and personality; utility-based action selection (tier 0/1); gather, drink, rest, sleep, simple hunting; animal instincts and predation; birth, childhood, aging, death with legacy records; family relations; inventory and carrying limits.

### M2: Crafting, learning and construction (Phase 2)

Skills with evidence, data-driven recipes with hidden success conditions, experimentation, observation and teaching, clay to brick chain, shelters with construction progress and material consumption.

### M3: Social behaviour, roles and cognition (Phase 3)

Trust, friendship, reputation; evidence-based role labels; memory model; Srishti Agent Runtime with Rig (pinned), typed action proposals validated by the host, budgets, recorded LLM results for replay, deterministic fallback when the provider is down.

### M4 onwards

Settlement detection and governance (Phase 4), civilization systems (Phase 5), scale and visualization (Phase 6), as in the spec roadmap. Re-plan at the end of M3 with profiling data.

## 4. Testing strategy

- Unit tests per system with tiny hand-built worlds.
- Determinism and snapshot round-trip tests in `srishti-simulation`.
- One persistence contract suite, generic over the repository trait, executed against SQLite (always) and PostgreSQL (when `SRISHTI_TEST_POSTGRES_URL` is set; always in CI).
- Host integration tests: start host in-process on SQLite, drive the HTTP API, restart, verify restored tick and entities.
- Long-run soak test (ignored by default): 30 simulated days at max speed, invariants checked each day.

## 5. Risks to watch early

- `bevy_ecs` and SQLx releases move fast; versions are pinned in `Cargo.toml` and upgrades get their own PR.
- Full-snapshot checkpoints grow with entity count. Measure snapshot size and duration from M0a and switch to incremental records when they exceed about 50 ms or 5 MB.
- Floating point determinism across CPU architectures is not guaranteed. Replay is guaranteed on the same build and platform only; this is documented.
