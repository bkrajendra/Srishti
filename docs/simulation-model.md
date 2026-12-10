# Simulation model (M1)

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

Single-threaded `bevy_ecs` schedule, chained in this order (spec section 16.4). Commands (births, deaths) apply between systems.

| # | System | Phase | Notes |
|---|---|---|---|
| 1 | `environment::advance_clock` | clock | `tick += 1` |
| 2 | `environment::regenerate_resources` | environment | Renewable nodes regrow; drought 20 %, bounty 300 % |
| 3 | `needs::update_humans`, `update_animals`, `illness` | biology | Needs rise per simulated day, health damage and healing, infants nurse near their mother, emotions drift, meat spoils, old age |
| 4 | `index::build_index` | perception | Sorted spatial index of living entities, so everyone sees the same world this tick |
| 5 | `human_ai::decide`, `animal_ai::decide` | decisions | Humans: utility scores from needs and personality plus small noise, with hysteresis; survival outranks leisure. Animals: ordered instincts |
| 6 | `movement::move_entities` | movement | Speed in tiles per simulated minute, sub-steps of 0.5 tile, axis sliding, never into water; chasers track moving targets |
| 7 | `act::humans`, `act::animals` | work | Drink, forage, eat, hunt, feed, socialise, court, graze, wolf attacks |
| 8 | `life::human_births`, `grow`, `animal_births` | life cycle | Births when due, coming of age at 16, animal breeding within caps |
| 9 | `death::resolve` | death | Legacy `died` event, stats, grief for ties and family, despawn |

Agents reconsider only when an activity ends, after 4 simulated hours, or when danger appears. Tunable constants live in `crates/srishti-simulation/src/rules.rs`.

## Agents

- **Genome** (10 genes, 0 to 1): strength, endurance, longevity, fertility, curiosity, courage, empathy, aggression, patience, sociability. Founders are 0.5 plus noise; a child is the parents' per-gene mean plus a small mutation, fixed at conception.
- **Personality** starts from the genome and drifts with experience (successful hunts raise courage, fights raise aggression).
- **Needs** (0 satisfied, 1 critical): hunger, thirst, fatigue, loneliness, danger. At 1, thirst and hunger damage health; illness damages health in proportion to severity.
- **Life**: lifespan from the longevity gene (30 to 95 years); stages infant under 3, child under 12, adolescent under 16, adult under 55, then elder. Women are fertile 16 to 45, men 16 to 65; births at least two years apart; gestation 270 days by default.
- **Relations**: mother, father, partner, children and directed ties (affinity, trust). Socialising builds ties; partners form through courtship once affinity passes 0.5.
- **Inventory**: weight-limited (adult 12, child 5).
- **Animals**: deer, rabbit and boar graze fibre, drink, sleep at night and flee wolves and people unless desperate; young follow their mother. Wolves hunt herbivores and attack lone people only when starving, and people fight back.

## Interventions

`intervention_mode` is `observer` (default), `nature` or `deity` (reserved). It can only be raised. Raising it sets `influenced = true` for good. In nature mode the observer can cause a drought or bounty, add a resource node, or bring a small herd. Every act is a history event.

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

## Entities

| Kind | Components | Notes |
|---|---|---|
| Human | `Id`, `Pos`, `Human`, `Loco`, `Genome`, `Personality`, `Needs`, `Vitals`, `Emotions`, `Inventory`, `Relations`, `Activity`, `Life` | 10 founders, ages 18 to 35, near water, who already know each other a little |
| Animal | `Id`, `Pos`, `Animal`, `Loco`, `Needs`, `Vitals`, `Activity`, `Life`, optional `Mother` | deer, rabbit, boar; one wolf per 12 starting animals (max 2) |
| Resource | `Id`, `Pos`, `ResourceNode` | water (shore), berries, fibre, wood, stone (finite), clay (slow) |

Terrain: tile grid with grass, forest, water, rock, clay and hill, plus per-tile elevation for rendering. A meandering river guarantees fresh water.
