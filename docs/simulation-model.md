# Simulation model (M0a)

How the authoritative world advances, what is deterministic, and what survives a restart.

## Time

- One logical tick = one simulated minute by default (`ticks_per_day = 1440`, per world, fixed at creation).
- The calendar (day, minute of day, daylight 06:00 to 18:00) is derived from the tick. Wall-clock time never feeds a rule.
- Speed 1x = `runtime.base_ticks_per_second` ticks per real second (default 1, so one simulated day takes 24 real minutes).
- The scheduler accumulates `elapsed_real_seconds x base_rate x multiplier` and runs whole ticks. The timestep itself never changes.
- At most 20,000 ticks run per wake. If the host falls further behind, the backlog is dropped and counted in `dropped_ticks` (metric `srishti_scheduler_dropped_ticks`) rather than spiralling.
- Maximum-speed mode runs batches of 64 ticks within 20 ms slices, checking commands between slices. Measured on a dev container (release build, 96 x 96 world, about 800 entities): about 200,000 ticks per second.
- While the host process is down, simulated time does not pass. There is no catch-up.

## System order per tick

Single-threaded `bevy_ecs` schedule, chained in this order (numbers refer to spec section 16.4):

| # | System | Spec phase | Notes |
|---|---|---|---|
| 1 | `advance_clock` | 1 | `tick += 1` |
| 2 | `regenerate_resources` | 2 | Renewable nodes regain `regen_per_day / ticks_per_day`; replenished event at 25 % capacity |
| 3 | `choose_destinations` | 5 | Placeholder for M1 utility AI. Idle movers pick a walkable target; herbivores prefer nearby forage; humans mostly stay put at night |
| 4 | `move_entities` | 7 | Straight-line step at species speed; entering water is rejected |
| 5 | `graze` | 7 | Herbivores next to forage take one unit every 30 ticks; depleted event when empty |

New systems are inserted between these without reordering existing ones, and the table is updated with them.

## Determinism

- All randomness comes from one `ChaCha8Rng` seeded from the world seed. Its state is part of every snapshot.
- Systems that consume randomness iterate entities in ascending `EntityId` order, so results do not depend on ECS storage layout.
- Guarantee: same snapshot + same tick count = identical state, on the same build and CPU architecture. Tested by `same_seed_same_trajectory`, `snapshot_restore_continues_identically` and the persistence contract (restore from the database, then continue).
- Not guaranteed: bit-identical floats across architectures, and (later) LLM outputs, which will be recorded and replayed instead of re-requested.

## Durability

- A checkpoint is a full snapshot plus all history events since the previous checkpoint plus runtime settings (paused, speed, max speed), written in one transaction.
- Checkpoints happen every `checkpoint_every_ticks` (at most once per real second) or every `checkpoint_every_secs` when anything changed, on `POST /v1/world/checkpoint`, and on graceful shutdown.
- **RPO**: after a crash, at most `checkpoint_every_secs` of real-time progress is lost (default 30 s). Graceful shutdown (SIGINT/SIGTERM) loses nothing.
- Failed checkpoints are retried with backoff; newer checkpoints are folded in so no event is dropped. Status shows `durability.state = degraded`. After `max_degraded_secs` the world pauses itself and says why in `notice`.
- Only the lease holder can write checkpoints. Losing the lease marks durability `failed`, pauses the world and makes `/ready` fail; resume is refused until restart.
- Snapshot retention: newest `keep_snapshots` per world. Events are append-only and kept.

## Entities in M0a

| Kind | Components | Notes |
|---|---|---|
| Human | `Id`, `Pos`, `Human`, `Loco` | 10 founders, ages 18 to 35, near water |
| Animal | `Id`, `Pos`, `Animal`, `Loco` | deer, rabbit, boar; up to 2 wolves far from the founders |
| Resource | `Id`, `Pos`, `ResourceNode` | water (shore), berries, fibre, wood, stone (finite), clay (slow) |

Terrain: tile grid with grass, forest, water, rock, clay and hill, plus per-tile elevation for rendering. A meandering river guarantees fresh water.
