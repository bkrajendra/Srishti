# Srishti

Seed-to-civilization simulator: a persistent, headless world where primitive inhabitants survive, learn and (eventually) build institutions that nobody scripted. The browser is only an observer.

- Product spec: [docs/spec.md](docs/spec.md)
- Implementation plan and milestone status: [docs/plan.md](docs/plan.md)
- Simulation model, clock and durability semantics: [docs/simulation-model.md](docs/simulation-model.md)

## Status

Milestone **M0a (simulation foundation, backend)** is in place: seeded world generation, a fixed-step `bevy_ecs` simulation with its own clock, SQLite and PostgreSQL persistence behind one contract, and the always-on `srishti-host` with HTTP and WebSocket observer APIs. Needs, learning, lifecycle, the browser client and LLM cognition come in later milestones.

## Layout

| Path | Purpose |
|---|---|
| `crates/srishti-domain` | Backend-neutral domain types, versioned snapshot schema |
| `crates/srishti-simulation` | Authoritative ECS world, world generation, fixed-step systems |
| `crates/srishti-persistence` | Repository contract, SQLite and PostgreSQL adapters, migrations |
| `crates/srishti-protocol` | Versioned HTTP/WebSocket DTOs |
| `services/srishti-host` | Long-running host: scheduler thread, checkpoints, lease, Axum API, CLI |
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
| `GET /v1/world` | Clock, speed, census, durability |
| `GET /v1/world/terrain`, `/entities`, `/entities/{id}` | Current authoritative state |
| `GET /v1/world/events?after=&limit=` | Persisted history |
| `POST /v1/world/pause`, `resume`, `speed`, `step`, `checkpoint` | Clock controls |
| `GET /v1/world/stream` | WebSocket: snapshot, then frames, status and events. Send `{"type":"resync"}` for a fresh snapshot |

## Tests

```sh
cargo test --workspace                                   # SQLite always
SRISHTI_TEST_POSTGRES_URL=postgres://srishti:srishti@localhost:5432/srishti_test \
SRISHTI_REQUIRE_POSTGRES=1 cargo test --workspace        # plus PostgreSQL contract
```

CI runs fmt, clippy (`-D warnings`) and the full suite against both backends.
