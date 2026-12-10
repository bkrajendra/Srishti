# Srishti

Seed-to-civilization simulator: a persistent, headless world where primitive inhabitants survive, learn and (eventually) build institutions that nobody scripted. The browser is only an observer.

- Product spec: [docs/spec.md](docs/spec.md)
- Implementation plan and milestone status: [docs/plan.md](docs/plan.md)
- Simulation model, clock and durability semantics: [docs/simulation-model.md](docs/simulation-model.md)

## Status

Milestones **M0a** (simulation foundation, backend) and **M0b** (browser observer) are in place: seeded world generation, a fixed-step `bevy_ecs` simulation with its own clock, SQLite and PostgreSQL persistence behind one contract, the always-on `srishti-host`, and a Babylon.js observer that attaches to the running world. Needs, learning, lifecycle and LLM cognition come in later milestones.

## Layout

| Path | Purpose |
|---|---|
| `crates/srishti-domain` | Backend-neutral domain types, versioned snapshot schema |
| `crates/srishti-simulation` | Authoritative ECS world, world generation, fixed-step systems |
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

You can pan, rotate and zoom, click any person, animal or resource to inspect it, pick people from the roster, follow one with the camera, and pause, step or change speed. Connection status and world status are shown separately. If the host has `SRISHTI_ADMIN_TOKEN` set, the controls ask for it once and keep it in local storage.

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

Web: `pnpm --filter @srishti/web typecheck`, `test` and `build`. End to end (needs a running host serving `apps/web/dist`): `node apps/web/e2e/observer.e2e.cjs http://127.0.0.1:8080`.

CI runs fmt, clippy (`-D warnings`), the Rust suite against both backends, the web checks, and the end-to-end observer test in headless Chromium.
