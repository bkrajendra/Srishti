# Srishti

Seed-to-civilization simulator: a persistent, headless world where primitive inhabitants survive, learn and (eventually) build institutions that nobody scripted. The browser is only an observer.

- Product spec: [docs/spec.md](docs/spec.md)
- Implementation plan and milestone status: [docs/plan.md](docs/plan.md)
- Simulation model, clock and durability semantics: [docs/simulation-model.md](docs/simulation-model.md)

## Status

Milestones **M0a**, **M0b**, **M1**, **M2** and **M3a** are done (see [docs/plan.md](docs/plan.md) for details and known gaps):

- **M0a, simulation foundation.** Seeded world generation, a fixed-step `bevy_ecs` simulation with its own clock, SQLite and PostgreSQL persistence behind one contract, and the always-on `srishti-host`.
- **M0b, browser observer.** A Babylon.js view that attaches to the running world. It only watches and sends commands.
- **M1, survival and lifecycle.** Needs, health, emotions and personality drive a utility AI. People forage, hunt, drink, sleep, socialise, pair up, have children with inherited genes, age and die. Animals graze, breed and hunt. An optional nature mode lets the observer cause a drought, a bounty or new herds; using it marks the world as influenced.
- **M2, crafting, learning and construction.** People get ideas from materials or from watching others, then experiment with data-driven recipes that have hidden conditions: stone tools, sun-dried bricks, lean-tos and brick huts. Skills improve with practice, know-how spreads by watching and teaching, and it is lost when the last person who has it dies. Groups gather materials and put up shelters. Movement uses A* pathfinding.

- **M3a, social life.** Directed ties with trust, help and quarrels; reputation; personal memories and a world chronicle; medium-term goals; shared hunts, food and tool sharing; and role labels (gatherer, hunter, craftsperson, builder, teacher, researcher) earned from behaviour and recognition by others, never assigned.

In progress: M3b, LLM-driven deliberation through a Srishti agent runtime built on Rig.

## Layout

| Path | Purpose |
|---|---|
| `crates/srishti-domain` | Backend-neutral domain types, versioned snapshot schema |
| `crates/srishti-simulation` | Authoritative ECS world, world generation, fixed-step systems, pathfinding (`nav.rs`) |
| `crates/srishti-simulation/data/recipes.json` | Recipe book: inputs, outputs, skills, hidden conditions, building material bills |
| `crates/srishti-persistence` | Repository contract, SQLite and PostgreSQL adapters, migrations |
| `crates/srishti-protocol` | Versioned HTTP/WebSocket DTOs |
| `services/srishti-host` | Long-running host: scheduler thread, checkpoints, lease, Axum API, CLI |
| `apps/web` | Browser observer: React + Vite + Babylon.js (WebGL 2), Tailwind, Zustand, TanStack Query |
| `infra/compose` | PostgreSQL (and optional containerised host) for local use |

## Quick start (SQLite, no services needed)

Requires Rust 1.97 (pinned in `rust-toolchain.toml`).

```sh
cargo run -p srishti-host -- init --seed 42      # creates ./data/srishti.db and one world
cargo run -p srishti-host -- run                 # runs until Ctrl+C, then saves
```

In another terminal:

```sh
curl localhost:8080/v1/world                                         # clock, census, durability
curl -XPOST localhost:8080/v1/world/speed -d '{"multiplier":100}' -H 'content-type: application/json'
curl -XPOST localhost:8080/v1/world/speed -d '{"max":true}' -H 'content-type: application/json'
curl -XPOST localhost:8080/v1/world/pause
curl -XPOST localhost:8080/v1/world/step  -d '{"ticks":60}' -H 'content-type: application/json'
curl -XPOST localhost:8080/v1/world/resume
curl 'localhost:8080/v1/world/events?after=0&limit=50'
```

Headless batch run, for example 30 simulated days at maximum speed:

```sh
cargo run --release -p srishti-host -- advance --ticks 43200
```

## Browser observer

The browser only watches and sends commands; closing it never pauses or resets the world. Requires Node 22 and pnpm 10.

```sh
pnpm install
pnpm --filter @srishti/web dev          # http://localhost:5173, proxies to the host on :8080
```

Or build it and let the host serve it on the same port:

```sh
pnpm --filter @srishti/web build
SRISHTI_WEB_DIR=apps/web/dist cargo run -p srishti-host -- run   # http://localhost:8080
```

You can pan, rotate and zoom, click any person, animal, resource or building to inspect it, pick people from the roster, follow one with the camera, and pause, step or change speed. The inspector shows a person's needs, feelings, personality, family, what they carry, reputation, roles, current aim, strongest memories, skills and what they know. A building shows its materials, progress and builders. The roster summarises the population, what the world knows, what it has built and who holds which role. The chronicle lists what the world remembers, and the event feed narrates births, deaths, discoveries, teaching and finished buildings. The Interventions panel can raise the world to nature mode (permanent and recorded in history) and then trigger nature acts. Connection status and world status are shown separately. If the host has `SRISHTI_ADMIN_TOKEN` set, the controls ask for it once and keep it in local storage.

## PostgreSQL

```sh
docker compose -f infra/compose/compose.yaml up -d postgres
export SRISHTI_DATABASE_BACKEND=postgres
export SRISHTI_DATABASE_URL=postgres://srishti:srishti@localhost:5432/srishti
cargo run -p srishti-host -- init && cargo run -p srishti-host -- run
```

`run` never creates a database or schema. Only `init` does, so pointing the config at the wrong backend or path fails loudly instead of starting an empty world.

## Configuration

See [`srishti.example.toml`](srishti.example.toml). Environment overrides: `SRISHTI_CONFIG`, `SRISHTI_DATABASE_BACKEND`, `SRISHTI_DATABASE_URL`, `SRISHTI_BIND`, `SRISHTI_ADMIN_TOKEN`, `RUST_LOG`.

Control endpoints (`POST /v1/world/*`) require `Authorization: Bearer $SRISHTI_ADMIN_TOKEN` when a token is set. Without a token the host refuses to bind to anything but loopback.

## API summary

| Endpoint | Notes |
|---|---|
| `GET /health` | Liveness |
| `GET /ready` | World loaded, database reachable, persistence not failed |
| `GET /metrics` | Prometheus text: tick rate, speed, dropped ticks, observers, checkpoint latency by backend |
| `GET /v1/world` | Clock, speed, census, population by life stage, births and deaths, buildings, know-how and who can do it, intervention mode, durability |
| `GET /v1/world/terrain`, `/entities`, `/entities/{id}` | Current authoritative state |
| `GET /v1/world/events?after=&limit=` | Persisted history |
| `GET /v1/world/chronicle` | Community memory: the world's most notable events |
| `POST /v1/world/pause`, `resume`, `speed`, `step`, `checkpoint` | Clock controls |
| `POST /v1/world/intervention-mode` `{"mode":"nature"}` | Raise the intervention mode (never lowered; marks the world influenced) |
| `POST /v1/world/interventions` `{"act":"drought","days":10}` | Nature acts: `drought`, `bounty`, `spawn_resource`, `spawn_animals`; 409 in observer mode |
| `GET /v1/world/stream` | WebSocket: snapshot, then frames, status and events. Send `{"type":"resync"}` for a fresh snapshot |

## Tests

```sh
cargo test --workspace                                   # SQLite always
SRISHTI_TEST_POSTGRES_URL=postgres://srishti:srishti@localhost:5432/srishti_test \
SRISHTI_REQUIRE_POSTGRES=1 cargo test --workspace        # plus PostgreSQL contract
```

Long runs and balance checks (release build):

```sh
cargo test --release -p srishti-simulation -- --ignored --nocapture            # 30-year soak
cargo run --release -p srishti-simulation --example soak -- 10 42 96             # <years> <seed> <ticks_per_day>
cargo run --release -p srishti-simulation --example minds -- 200                 # knowledge and time use after N days
```

Web: `pnpm --filter @srishti/web typecheck`, `test` and `build`. End to end (needs a running host serving `apps/web/dist`): `node apps/web/e2e/observer.e2e.cjs http://127.0.0.1:8080`.

CI runs fmt, clippy (`-D warnings`), the Rust suite against both backends, the 30-year soak, the web checks, and the end-to-end observer test in headless Chromium.
