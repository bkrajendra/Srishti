# Srishti implementation plan

Status: living document. Current: M0a, M0b and M1 done; next M2 (crafting, learning and construction). Source of truth for requirements is [spec.md](spec.md) (v0.3). This file records how we build it, in what order, and the choices the spec left open.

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
| Database backends (30.14) | SQLite is the default for development and single-host runs. PostgreSQL stays supported and is tested in CI on every push (decided 2026-12-10). Export/import between backends is deferred; snapshots are portable JSON | Retrofitting PostgreSQL later costs more than keeping it. |
| Web client tooling | pnpm, Vite, React 19, Babylon.js, Tailwind + shadcn/ui, Zustand, TanStack Query | Spec 18.1. |

## 2a. Owner decisions on spec section 30 (2026-12-10)

| # | Topic | Decision | Implementation notes |
|---|---|---|---|
| 1 | World geometry | Tile/grid terrain | Done in M0a; heightmap rendering derived from per-tile elevation |
| 2 | Population scale | Benchmark at 10, 50, 100 and 500 entities; configurable max population from the admin UI | Max is a safety ceiling: it blocks births and caps how many agents get LLM time; it never spawns entities. Benchmarks record CPU per tick and LLM calls, tokens and cost per simulated day |
| 3 | Baseline clock mapping | 1x = 1 tick (1 simulated minute) per real second | Configurable `base_ticks_per_second` |
| 4 | Catch-up after downtime | None by default | Current behaviour |
| 5 | Language evolution | Basic communication model first; evolution decided later | If language evolves it is engine-tracked (shared, learnable, drifting vocabulary), never free LLM English. Phase 5 |
| 6 | Inheritance | Family resemblance, cultural inheritance and simplified genetics | 8 to 12 numeric genes (for example strength, longevity, fertility, temperament baselines). Child = parent mean + small seeded mutation. Genes set starting tendencies; experience shapes the rest. No allele modelling. M1 |
| 7 | Religion and philosophy | Mechanisms only; agents adopt beliefs if they feel the need | Primitives: belief, ritual, shared practice, adoption tracking. Pressure from fear, death, unexplained events. Prompts never name real-world religions; belief names generated in-world. Phase 5 |
| 8 | Governance | First elected leader, then other systems may emerge | As spec section 14 |
| 9 | Human intervention | World mode chosen at creation: Observer (none), Nature (environmental acts only: drought, flood, new deposit, migrating herd), Deity (later: dreams or visions agents may or may not believe) | Interventions use the validated command path and are logged as history events. Moving a world to a more permissive mode marks it permanently as influenced. Observer and Nature first |
| 10 | Browser GPU baseline | WebGL 2 only for MVP; WebGPU later behind feature detection | Target integrated GPUs (Apple M1, Intel Iris Xe class) at 1080p, 60 fps, about 1,000 visible entities. Low-poly stylised assets, thin instances, one shared material per kind. Test on Chrome and Safari on macOS |
| 11 | Rig integration | Rig handles provider clients, tool calling and structured output | Srishti owns scheduling, context and memory, budgets and retries, action validation and recording for replay. Rig version pinned |
| 12 | LLM models | Owner can assign a model per agent from the UI | Server-side model registry holds providers and keys (never sent to the browser); UI selects from it. Default model for new agents; local Ollama models supported. Per-world token/cost budget plus per-model limits. Model used is recorded in history because it is an experimental variable |
| 13 | Cognition workers | In-process with bounded Tokio channels | As built; NATS only if profiling demands |
| 14 | Database backends | SQLite default; PostgreSQL kept and tested in CI | See table above |

### 2b. Owner decisions on the Phase 5 and 6 questions (2026-12-10)

| # | Question | Decision | What it means for the plan |
|---|---|---|---|
| 1 | Language beyond typed messages | Yes | M5c part 2 (engine-tracked evolving vocabulary) is in scope |
| 2 | Can people hurt or kill each other | Yes | M5f includes fights, raids and killing, so war is possible; every injury and death is a history event with a cause |
| 3 | Monarchy and enforced authority | Let the world decide | Default chosen for M5g: no form is scripted. Hereditary rule and the king title appear only if a community keeps choosing a leader's kin; an office can compel (enforced contributions, exile, punishment) only once a norm or rule for it has been adopted by the community, and enforcement still needs people willing to carry it out. Acceptance keeps capping power |
| 4 | Money | May emerge | M5e allows commodity money to emerge; currency is never seeded |
| 5 | Deity acts | Decided by Claude, to fit the present world | Default for M5i: dreams and visions to one person, and omens (a sign tied to a natural event the observer triggers in nature mode, such as drought or bounty). No direct physical miracles: the world's physics stay the simulation's. Every act is recorded and marks the world influenced |
| 6 | Scale target and LLM budget | Not decided; a spend cap is needed | New item **LLM spend cap** (below): a monthly cap in ₹ settable by env var and the admin UI. Scale target stays open until M6a benchmarks |
| 7 | Read access beyond localhost | Spectator or view-only access needs no token | Reads (status, entities, events, chronicle, audit log, stream) stay open; every write keeps requiring the admin token, as now. M6e adds an explicit spectator mode flag and checks no write path is reachable without the token |
| - | Custom Blender assets or licensed packs | Custom Blender assets, made when needed (owner, 2026-12-11). The owner is building a rigged human model separately | M6b imports the owner's glTF exports; primitives stay until then |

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

Delivered as described. CI is green on GitHub (fmt, clippy, tests on SQLite and PostgreSQL). The `Dockerfile` builds and runs on Docker 29 (macOS): image about 70 MB, `/ready` 200, clean save on `docker stop`.

### M0b: Browser observer bootstrap (done, 2026-12-10)

- `apps/web`: React + TS + Vite, Babylon.js scene in a managed component, WebGL 2.
- Terrain, resources, humans and animals as instanced meshes; interpolation between frames.
- Clock controls, connection status separate from world status, reconnect with fresh snapshot.
- Entity picking and a basic inspector panel.

Exit: browser attaches to a running world, disconnect/reconnect leaves the world unaffected (spec 25.5).

Delivered: Babylon.js 9 scene with deep imports (about 1.5 MB JS, 450 KB gzip), flat-shaded tile terrain from the height field, one thin-instance draw call per entity kind, interpolation between absolute frames, day/night from the logical clock, picking, selection ring, follow camera, inspector (TanStack Query), roster, event feed, clock controls with token prompt. Host serves the build via `web_dir`. End-to-end Playwright test in CI checks rendering matches host counts, inspector, pause/step/resume, and that closing or reloading the viewer neither stops nor resets the world.

Fixes after delivery (2026-12-10): interpolation restarted every slide from the snapshot position, so movers dashed and snapped back; slides now start where the mover is drawn and span the tick interval (b6218a5). Map picking missed almost everything because thin-instance group bounding boxes were never refreshed; they are now refreshed before each pick, and the end-to-end test clicks a person on the map and checks drawn motion at 1x.

Deviations: shadcn/ui is not added yet; the few controls are plain Tailwind. It comes in when the UI needs dialogs, tables and forms (M3 model assignment). Humans and animals are primitive shapes until Blender glTF assets exist; no movement animation clips yet, only interpolated motion and facing.

### M1: Survival and lifecycle (spec Phase 1)

Simplified genetics (decision 6), world intervention modes Observer and Nature (decision 9). Needs (hunger, thirst, energy, safety), health, basic emotions and personality; utility-based action selection (tier 0/1); gather, drink, rest, sleep, simple hunting; animal instincts and predation; birth, childhood, aging, death with legacy records; family relations; inventory and carrying limits.

**Status: done (2026-12-10).** See [simulation-model.md](simulation-model.md). Results: in 10-year runs on five seeds every band survived and grew (10 founders to 23 to 28 people); the 30-year soak in CI ends with 38 people across three generations. Deviations and follow-ups:

- Movement is straight-line with axis sliding and a line-of-sight check when choosing targets. Agents cut off by water search instead. Real pathfinding (A* on the tile grid) is an M2 task.
- Herbivores graze fibre only, so berries are human food. Predator and prey numbers swing a lot, and some seeds lose all wolves or all of one species. Ecology tuning is open.
- Births and deaths make the browser request a fresh snapshot (at most every 2 s). Incremental spawn and despawn messages are a later optimisation.
- Snapshot schema is 2; schema 1 worlds are upgraded on load with seeded inner state.

### M2: Crafting, learning and construction (Phase 2)

Skills with evidence, data-driven recipes with hidden success conditions, experimentation, observation and teaching, clay to brick chain, shelters with construction progress and material consumption.

Design (M2):

- **Navigation.** Walkable tiles are labelled into connected regions once per world (terrain is static). A* (8-way, no corner cutting, node budget) plans paths to static goals; the path is stored as waypoints in `Locomotion` so it survives snapshots. Chasing a moving target stays straight-line with sliding.
- **Recipes are data** (`crates/srishti-simulation/data/recipes.json`, versioned with `SIM_VERSION`): inputs, output, work time, skill, base success and hidden conditions (`near_water`, `daylight`, `tool`). Construction recipes add a structure and its material bill.
- **Knowledge per agent and recipe** follows spec 8.2: `hypothesised` (holds the materials, or saw it done), `discovered` (first success), `reproduced` (3 successes), `mastered` (10 successes and proficiency 0.7). Conditions are hidden: an agent who has never succeeded experiments wherever they are, so discovery happens when circumstances happen to fit. A success reveals the conditions to that agent, who then deliberately meets them.
- **Skills** (toolmaking, brickmaking, building) are 0..1 and move only with practice: success raises them more than failure. Success chance = base + 0.5 x skill, capped at 0.95, and zero when a condition is unmet.
- **Transmission.** Watching a success within 4 tiles may give `hypothesised` with some conditions. Socialising with someone who has reproduced a recipe may teach it (teacher empathy, learner curiosity); a learner can misunderstand and learn only part of the conditions. When the last living holder dies, the knowledge is lost (history event).
- **Buildings** are world entities: kind, material bill and delivered materials, work progress, condition, capacity. Anyone who knows the recipe can found a site near their band, deliver materials and add work. Sleeping in or next to a finished shelter recovers fatigue faster and halves illness risk. Condition decays slowly; maintenance is later.
- **First chain:** stone tool (stone + wood) improves gathering and hunting; brick (2 clay, needs water close by and daylight to dry); lean-to (wood + fibre); brick hut (bricks + wood, needs brick knowledge and the lean-to).

**Status: done (2026-12-10).** Exit condition met and tested (`crafts_are_discovered_and_shelter_is_built`): within 200 days on seed 42 someone discovers the stone tool, a technique is reproduced, know-how reaches at least three people and a building is finished from gathered materials. In practice stone tools, bricks and lean-tos appear within the first year; brick huts follow as the band grows. Results: 10-year runs on seeds 42, 11, 5 and 7 had no deaths and grew to 23 to 30 people; the 30-year soak ends with 50 people, 3 deaths and teaching events. Deviations and follow-ups:

- Ideas come from holding a recipe's inputs (a curiosity roll after gathering or resting) or from watching a success. Curious people pick up a missing raw material out of curiosity. Most people learn crafts by their own experiments after watching, so teaching events are fewer than observation; tune when roles arrive in M3.
- Stone tools only add one unit per gather; hunting bonus is not in yet.
- Bands found new buildings when shelter within 35 tiles is short of the people around. Bands drift, so they leave buildings behind and build more than strictly needed (seed 11: 9 huts for 30 people). Ownership, maintenance, decay and reuse are later work.
- Building sites are static, so the browser refreshes its snapshot on start and finish; site progress shown in 3D updates then and in the inspector live.
- Snapshot schema is 3 (`discoveries`, structures, skills, knowledge). Older schemas load with empty knowledge.
- Adult carrying capacity went from 12 to 16 so people can hold food and materials together.

### M3: Social behaviour, roles and cognition (Phase 3)

Trust, friendship, reputation; evidence-based role labels; memory model; Srishti Agent Runtime with Rig (pinned), typed action proposals validated by the host, budgets, recorded LLM results for replay, deterministic fallback when the provider is down. Model registry and per-agent model assignment from the UI (decision 12). Population benchmarks at 10, 50, 100 and 500 (decision 2).

Design (M3). Split in two pushes: M3a is deterministic simulation, M3b is the agent runtime.

M3a, social life and roles (inside the simulation, deterministic):

- **Relationships.** Ties keep affinity and trust, plus counts of help given and received, fights and teaching. Help (shared food, teaching, joint work on a building, a shared hunt) raises the receiver's trust in the helper; a fight lowers both affinity and trust. Ties stay asymmetric. Ties that are not renewed fade slowly.
- **Reputation.** Recomputed daily: the mean trust others who know a person place in them, weighted by how well they know them. Reputation raises the chance others accept teaching from them and agree to help.
- **Personal memory.** A bounded list (24) per person of salient experiences with tick, kind, who it was about and salience: births and deaths in the family, partnership, discoveries, being taught, fights, finished buildings, injuries. Salience fades daily; the weakest memory is forgotten when the list is full. Strong memories colour emotions (grief lingers) and feed the context for LLM decisions in M3b.
- **Community memory.** A world chronicle of the most salient shared events (first discoveries, first buildings, deaths of respected people, new roles), bounded and snapshotted.
- **Goals.** Each adult holds one medium-term goal chosen daily from personality and situation: provide for family, master a skill, build shelter, teach others, be among people. The goal adds a bonus to matching activities, so people specialise instead of all doing everything.
- **Collaboration.** People join a hunt led by a trusted companion nearby (success rises per extra hunter and the meat is shared); adults share food with hungry friends and family; building sites already pool work.
- **Roles.** Derived daily from evidence, never assigned: behaviour counters with a 60-day half-life (gathering, hunting, crafting, building work, teaching that led to the learner succeeding, experiments and discoveries) and recognition by others (distinct people who benefited: were fed, taught, sheltered or hunted with). A label (gatherer, hunter, craftsperson, builder, teacher, researcher) needs both behaviour above a threshold relative to the band and recognition by at least two others. Labels are many-to-one, can change, and are recorded as `role_recognised` and `role_lost` history events.

**M3a status: done (2026-12-10).** Test `social_life_and_roles_emerge` checks memories, reputation, goals, roles backed by evidence and the chronicle. In 10-year runs on seeds 7, 42 and 11 nobody died; craftspeople and builders were recognised and changed over time, and the 30-year soak ended with 59 people and 7 recognised gatherers. Notes:

- To keep demand for skills going, stone tools wear out (3 % per use), buildings weather over two years and need a piece of wood to repair (they stop sheltering below 30 % condition), and people carry at most 8 food units. Someone set on mastering a craft keeps a spare tool and gives it to a companion who has none.
- A role needs behaviour above a floor and above 1.2 times the band mean, being in the most active third, and recognition by at least two people. It is lost when the person drops out of the top half or nobody has recognised it for 120 days. With abundant berries nobody needs to hunt, so hunters are rare; that is left to the world, not forced.
- Teacher roles need a learner to succeed after being taught, so they appear slowly as children grow up.
- `GET /v1/world/chronicle` serves community memory; snapshot schema is 4.

M3b, Srishti Agent Runtime with Rig (`crates/srishti-cognition`, Rig pinned):

- **Scheduler** in the host picks agents for deliberation when something unfamiliar or social happens (loss of a close person, a new idea, idle adults with no pressing need, conflict), with per-agent cooldown, a concurrency cap, the admin max population as a ceiling, and a per-world token budget per simulated day.
- **Context builder** sends a bounded JSON view: needs, personality, skills, knowledge, top memories, relationships, goal, nearby people and resources, and the list of allowed intents.
- **Typed proposal** (versioned schema): intent (work towards a goal, teach someone, help someone, explore, start a building, share food, rest), optional target, a short explanation. Tools never touch world state.
- **Validation** happens in the simulation at the tick the proposal is applied. A valid proposal becomes the person's goal and intention for some hours; an invalid or stale one is rejected. Both are recorded as `deliberated` events with model, prompt version, tokens and latency, so a run can be replayed from history without calling the model.
- **Model registry** in the host config (provider, model, key from an environment variable that never leaves the server). A default model for new agents; the owner can assign a model per agent from the UI. Providers: Anthropic, OpenAI-compatible and Ollama through Rig, plus an offline `scripted` provider used by tests and when no model is configured.
- **Fallback.** When the provider is down, out of budget or slow, people keep running on tier 0 and 1 behaviour.

**M3b status: done (2026-12-10).** `crates/srishti-cognition` (Rig `=0.47.2`, `rig_core::driver::Model` erased to `DynModel<Completion>`) holds the registry, prompt (version 1), reply parser, the Rig backend and the offline `scripted` mind. The host's cognition task polls the simulation for people waiting to think, calls models with a semaphore, timeout and daily token budget, and hands outcomes back over the command channel. Tests cover parsing, the registry, the scripted mind on every trigger, a Rig round trip and a timeout against a local OpenAI-compatible server, simulation-side validation and snapshot round trip, and the host end to end (status counters, history, model assignment with auth and validation). Notes and deviations:

- Proposals are a goal (the six M3a goal kinds) plus an optional person target and an explanation, not a separate intent list. Teaching, comforting and helping happen through the goal and its target: a target draws the person to that companion when they seek company, which is where teaching happens. Starting a building, sharing food and resting stay with tier 1, which already handles them well.
- Triggers come from history (a close death, a first success, a quarrel) and from a goal running its course. The waiting list is transient (not in snapshots) and capped at 256; the most urgent reason wins, and routine stock-taking is dropped first when full.
- Every attempt is a `deliberated` event (model, prompt version, trigger, goal, target, accepted, explanation or reason, tokens, latency). A replay tool that re-applies these instead of calling models is not built yet; the record is complete enough for it.
- The model registry exposes no keys or URLs (`GET /v1/cognition/models`). `POST /v1/agents/{id}/model` (admin) assigns a model and records `model_assigned`. An assigned model that is unavailable falls back to the default.
- Not done: a population ceiling on deliberation (the budget and concurrency cap bound cost instead), and live tests against hosted providers (no keys in CI). Rig requires Rust 1.97.1, so the toolchain moved from 1.97.0.

### M4: Settlements and governance (Phase 4)

Agreed for M4 (owner, 2026-12-10): **crowding.** Today people and animals can share a spot and only water blocks them. M4 adds soft separation in the simulation: movers within a small radius of each other are nudged apart each tick (bounded push, grid-aware, never into water), so the host stays authoritative and the viewer needs no physics. People also step aside at building doorways and narrow passages so a crowd queues instead of overlapping. No rigid-body physics (Rapier stays optional per spec section on physics). Acceptance: no two humans rest on the same point for long in the soak, tick cost stays within budget at the admin max population, and paths still reach their targets.

Design. Two pushes, like M3.

M4a, crowding, homes, settlements and shared storage (deterministic, inside the simulation):

- **Soft separation** (`systems/crowd.rs`, after movement): movers closer than 0.6 tiles are pushed apart along the line between them (a deterministic direction when they coincide), at most 0.25 tiles a tick, never into water. Anyone not sleeping at or working on a building steps out of its 0.8-tile doorway.
- **Homes.** At 2 AM each day, a person asleep within 2.5 tiles of a finished shelter takes it as home. Sleeping under another roof three nights running moves them; ten nights away gives the home up. People head home to sleep when it is within 40 tiles.
- **Settlements** (`systems/settlement.rs`). Finished shelters and stores closer than 16 tiles form a group. A group with at least 2 shelters and 5 residents is recognised and named; it stays recognised while it keeps 2 shelters and 2 residents, and is abandoned after 30 days short of that. Two settlements that grow together merge, the older keeping its name. Settlements are records (schema 5), not entities, and never grant anything.
- **Storage pit**, a discovered structure recipe (idea from carrying 6 berries, needs the lean-to proven; 4 stone, 2 wood, 2 fibre; holds 40 food). It is founded where at least two roofs stand and no store is near. People with surplus food put all but 2 units in it, forage a little extra while it is under half full, and take up to 4 units when hungry and empty-handed. Berries spoil 3 % and meat 8 % a day in store.

M4b, leadership (spec 14.1):

- **Coordination pressure** per settlement, from residents, quarrels, unfinished or failing buildings and empty stores over the last 30 days. Thresholds live in the world config (`governance`).
- **Proposal.** When a settlement is large enough and under pressure, a respected resident proposes choosing a leader (history event, chronicle).
- **Election.** Candidates are adult residents with the highest reputation and support; every adult resident votes from trust and affinity towards each candidate, the candidate's reputation and competence. Plurality wins; ties go to reputation. Every ballot count is recorded.
- **Recognised authority.** The leader holds an office record on the settlement, not a power. Acceptance (residents' mean trust in the leader) is recomputed daily; when it falls too low, or the leader dies or leaves, the office lapses and a new election can follow. Terms last two years. The leader can set a settlement priority (a goal kind) through deliberation; residents who trust the leader get a small bonus towards it.
- **Governance history**: proposal, election, term end and lapse events, chronicle entries, and an API and observer view.

**M4a status: done (2026-12-10).** Tests `people_do_not_stand_on_one_another` (everyone placed on one spot separates within 4 ticks and stays apart for 90 days) and `a_settlement_emerges_with_homes_and_a_store`. In 10-year runs on seeds 42, 7 and 11 each band formed one stable settlement in the first year with storage pits holding 100 to 230 food, and no two people ever stood within 0.2 tiles of each other at the yearly samples. Tick cost with 200 people (the default admin maximum) is 0.55 ms (about 1,800 ticks a second) on the development container, measured with `--example perf`. Snapshot schema is 5.

**M4b status: done (2026-12-10).** `systems/governance.rs` runs after the stocktake; the office, pending vote and pressure live on the settlement record (schema 6, sim 0.7.0); thresholds are in `governance` in the world config; a new `lead` deliberation trigger lets the leader's model pick the priority (prompt version 2, and the scripted mind answers it offline). A leader living elsewhere keeps office for 10 days before it lapses, because homes shift between neighbouring settlements. Tests `votes_follow_trust_and_ties_go_to_reputation` and `a_settlement_chooses_a_leader_who_sets_a_priority` (proposal before vote, counts add up, a 60-day term ends and a new vote follows, only the leader can set a priority and only a priority goal, snapshot round trip), plus `scripted_leader_names_what_the_settlement_lacks`. In 10-year runs (seed 42) the settlement proposed a leader in its first year once 8 people lived there; four 2-year terms followed with re-elections (one leader won three times), acceptance stayed between 0.57 and 1.0 and nobody lost office for lack of trust. Seeds 7 and 11 behaved alike; one leader moved to a neighbouring settlement and the office passed by a new vote. Governance does not change population outcomes in the 30-year soak.

Not done: lapses from low trust are implemented but did not occur in the runs, because trust within a small band only grows; quarrel-driven distrust may need M5 work (factions, competing groups) to bite. Priorities other than `master_craft` were chosen in seed 7 (`provide_family`), not in seed 42, where stores stay full.

### LLM call audit (owner request, 2026-12-10)

Each model call, or a request skipped for budget, model or concurrency, becomes an `LlmCall` record: person, trigger, simulation tick asked and applied, real time, registry id, provider and provider model, prompt version, outcome (accepted, rejected, unparsable, timeout, error, skipped), tokens, latency, proposed goal and target, the explanation or reason, and the system prompt, prompt and reply. The cognition scheduler queues records (1,024 deep, never blocking; overflow is counted as dropped) for one writer task that stores them in batches in a new `llm_calls` table (migration 0002, both backends: searchable columns plus metadata JSON and a separate text column, so listings never load text). Retention keeps the newest `keep_calls` (10,000) per world, pruned every 200 records and at shutdown; each text is capped at `max_text_bytes` (16 KiB); `record_text = false` keeps metadata only. Configured key values are scrubbed from everything kept. API: `GET /v1/world/llm-calls`, `/v1/world/llm-calls/{id}`, `/v1/agents/{id}/llm-calls` (newest first, `before` cursor, outcome filter). Observer: an LLM calls section in the person inspector and a world panel, each call expandable to its prompt and reply. Tests: persistence contract on both backends (paging, filters, text round trip, retention), two host tests (full text; metadata only), registry scrubbing and the traced call in the cognition crate, and an e2e check. Not done: time-based retention and export; listing reads are open like the rest of the observer API.

### Roadmap after M4 (planned 2026-12-10)

Phases 5 and 6 of the spec, split into milestones the same way as M3 and M4. Each milestone lands in one or two pushes (a and b parts where it is large), keeps the world deterministic, adds a snapshot schema bump where state changes, and ends with tests, a soak on several seeds, docs and README. Nothing below is built yet. Items marked **owner decision** wait for Rajendra (list in the next section).

Order and dependencies:

```mermaid
flowchart LR
  M5a[M5a Ecology, seasons, farming] --> M5b[M5b Production chains, upkeep, property]
  M5a --> M5e[M5e Exchange]
  M5b --> M5e
  M5c[M5c Communication, language] --> M5d[M5d Beliefs, rituals, norms]
  M5d --> M5i[M5i Deity mode]
  M5e --> M5f[M5f Many settlements, factions, defence]
  M5d --> M5g[M5g Institutions, governance variants]
  M5f --> M5g
  M5b --> M5h[M5h Deeper research]
  M5c --> M5h
  M6a[M6a Simulation scale] --> M6b[M6b Protocol and rendering scale]
  M6a --> M6d[M6d Cognition at scale]
  M6c[M6c History, replay, analytics]
  M6e[M6e Operations and world management]
```

M6a and M6c can run alongside Phase 5 work; M6a should start before M5f, because several settlements need a few hundred people.

#### M5a: Ecology, seasons and food production (Phase 5, spec 4.2, 11, 13.1)

Scope:
- **Ecology tuning** (open since M1): predator and prey swing hard and some seeds lose a species. Add per-species carrying capacity by habitat region, density-dependent births, herds and packs that move together, and natural migration in and out at the map edge when a region is empty or overfull (distinct from the Nature-mode `spawn_animals` act, and recorded as a natural event).
- **Seasons**: a year cycle (configurable days per year) that scales plant regrowth, animal births and cold exposure. Winter makes storage and shelter matter.
- **Agriculture**, discovered, not granted: people who see berries regrow where seeds fell can form the idea of planting; a `field` structure (cleared tiles, seeded from carried berries or roots) yields after a growing time if tended and watered; neglected fields go wild.
- **Domestication**: young herbivores that are fed repeatedly near people lose fear of them; a `pen` structure keeps a small herd that breeds and gives meat (later milk, fibre). Animals remember who feeds them.

Design notes: regions come from the existing terrain grid (connected land areas from `nav`). Farming and pens are recipes in `recipes.json` with their own idea triggers, so knowledge, teaching and loss work unchanged.

Acceptance: 30-year soaks on 5 seeds with no species extinct unless the chronicle shows overhunting as the cause; animal counts stay within a band (for example 0.3x to 3x of the starting count) outside droughts; at least one seed discovers planting within 15 years and its settlement's stored food per person is steadier across seasons than a farming-free control run; tests for the field growth cycle, pen breeding and season clock.

**M5a status: done 2026-12-10** (part 1 seasons and ecology f68f875; part 2 farming and herding). Rules are in [simulation-model.md](simulation-model.md#seasons-and-ecology-m5a) and [farming and herding](simulation-model.md#farming-and-herding-m5a). Fields and pens are recipes with an `idea` trigger (regrowing bushes; young animals near fields or orphans after a kill), so teaching and loss work unchanged. New activities `tend`, `harvest`, `tame`; skill `farming`; role `farmer`; events `harvested`, `field_went_wild`, `tamed`, `slaughtered`, `animals_arrived`; crop state on structures and tameness on animals (additive serde fields, snapshot schema unchanged, sim 0.9.0). Tests: `a_tended_field_by_water_ripens_and_a_neglected_one_goes_wild`, `people_pick_a_ripe_field_nearby`, `a_pen_keeps_tame_animals_that_breed_there`, `someone_who_knows_about_pens_hand_feeds_a_young_animal`.

30-year soaks at 96 ticks a day, against a control without farming (f68f875), store per person over years 16 to 30:

| Seed | Planting found | Pen found | People at 30 | Store per person (control) | Variation, cv (control) | Starvation / thirst deaths (control) |
|---|---|---|---|---|---|---|
| 42 | year 13 | year 13 | 41 | 5.2 (3.7) | 0.42 (0.50) | 3 / 2 (6 / 1) |
| 7 | year 2 | year 2 | 48 | 3.9 (2.0) | 0.52 (0.52) | 12 / 5 (9 / 1) |
| 11 | year 16 | year 16 | 54 | 4.2 (4.1) | 0.25 (0.30) | 0 / 0 (0 / 0) |
| 3 | year 10 | year 11 | 46 | 5.0 (3.5) | 0.23 (0.32) | 0 / 0 (0 / 0) |
| 99 | year 1 | year 1 | 48 | 5.4 (2.9) | 0.41 (0.50) | 7 / 2 (8 / 1) |

All four species were alive at year 30 on every seed; a species at zero in a quarterly sample (most often wolves on seed 3, which starts without any) came back through edge migration. Tame herds stay at or under 3x their wild start except boar on seed 11 (5 to 18, from a small start). Fields: 22 to 28 per world, 30,000 to 90,000 berries picked over 30 years, a few going wild where bands moved. Slaughter: 10 to 37 animals over 30 years.

Known gaps: winter food is still short on crowded seeds (7 and 99) once people pass about 45, as in the control; thirst deaths in those famine winters are slightly up (fixed bug: people chased penned animals across water while thirsty). Herbivore numbers sit low under wolves (3 to 10 per species). Planting time varies widely by seed (year 1 to 16). Pens can outnumber herds (6 to 9 per world). Winter storage (pots, spoilage) is M5b.

**Terrain relief (2026-12-11, sim 0.10.0).** Owner asked for valleys and mountains. Worldgen now shapes a river valley, rolling hills rising to the east and west, ridged mountain ranges (impassable `mountain` tiles, snow-capped above 240 m in the viewer) and lakes in hollows; elevation spans about 4 to 320 m. Climbing costs 0.15 tiles per metre in movement and A*. Old worlds keep their saved terrain. 30-year quarterly soak, same five seeds (people at 30 / starvation / thirst deaths, before in brackets): 42: 35 / 7 / 6 (41 / 3 / 2); 7: 37 / 15 / 5 (48 / 12 / 5); 11: 41 / 10 / 10 (54 / 0 / 0); 3: 63 / 0 / 0 (46 / 0 / 0); 99: 66 / 0 / 0 (48 / 7 / 2). All bands grew and all species were alive at year 30. Harder seeds (11 especially) now lose people to thirst in famine winters; likely cause is uphill water trips from settlements on valley sides. Follow-up: weigh climb cost when choosing a water source and a settlement site.

#### M5b: Production chains, upkeep and property (spec 10.3, 10.4, 15; carries M2 follow-ups)

Scope:
- Multi-step chains: cord from fibre; stone axe and digging stick that speed gathering and field work; kiln (fired brick, pottery); pots that raise store capacity and slow spoilage. Tools wear out.
- **Production areas**: a workshop or kiln site where a craft is done faster and where others watch and learn (feeds teaching).
- **Upkeep**: buildings need repair work and materials; abandoned ones decay to ruins and can be reused for materials (M2 follow-up).
- **Property norms**: personal items, household stock (partners and dependants) and shared stores, as labels the simulation tracks. Taking from someone else's household store is possible and remembered by the owner (a source of quarrels and distrust that M4 lacks).

Depends on M5a (fields need tools; pottery helps food storage).

Acceptance: a chain of at least three steps (for example fibre to cord to fishing or hauling gear, or clay to pot to better store) is discovered in a soak without being seeded; building condition reaches steady state with repairs instead of endless new huts (count of standing shelters per person stays below a set bound); a theft test shows memory and trust change; tests for tool wear and kiln output.

**M5b status: done 2026-12-11 (sim 0.11.0).** Rules are in [simulation-model.md](simulation-model.md#production-chains-and-production-areas-m5b), [upkeep](simulation-model.md#upkeep-m5b) and [property](simulation-model.md#property-m5b). New items `cord`, `stone_axe`, `digging_stick`, `pot`; recipes `cord`, `stone_axe`, `digging_stick`, `workshop`, `kiln`, `pot` (data only, with a `wonder` factor so ideas come over years); hidden condition `at_kiln`; activity `salvage`; events `structure_ruined`, `ruin_cleared`, `stole`; memory `robbed`; `ruins` in the population census. Home stores (`pantry` in a shelter recipe) are additive structure fields, so the snapshot schema is unchanged. Tests: `tools_wear_out_at_their_own_rate`, `a_potter_fires_pots_at_the_kiln_and_takes_them_to_the_store`, `a_worn_hut_is_repaired_with_bricks`, `a_neglected_building_falls_to_ruin_and_is_salvaged`, `taking_from_another_home_is_remembered_by_those_who_see_it`.

30-year quarterly soaks at 96 ticks a day on the terrain-relief worlds (people at 30 / starvation / thirst deaths, terrain-relief run before M5b in brackets; first year each idea appeared; shelters per person is standing lean-tos and huts over people, years 10, 20, 30):

| Seed | People / starv. / thirst | Cord, axe | Kiln, pot | Shelters per person | Ruined / cleared | Thefts |
|---|---|---|---|---|---|---|
| 42 | 32 / 8 / 7 (35 / 7 / 6) | 7, 8 | 3, 4 | 0.62, 0.68, 0.75 | 0 / 0 | 0 |
| 7 | 38 / 15 / 12 (37 / 15 / 5) | 12, 12 | 11, 13 | 0.61, 0.59, 0.76 | 10 / 10 | 0 |
| 11 | 45 / 4 / 1 (41 / 10 / 10) | 20, none | 13, 15 | 0.52, 0.52, 0.44 | 7 / 7 | 1 |
| 3 | 57 / 0 / 0 (63 / 0 / 0) | 9, 11 | 11, 14 | 0.88, 0.78, 0.61 | 12 / 12 | 0 |
| 99 | 77 / 0 / 0 (66 / 0 / 0) | 10, 10 | 17, 17 | 0.72, 0.79, 0.56 | 15 / 15 | 0 |

Acceptance: brick, kiln, pot (three steps) was found unseeded on all five seeds and stone tool, cord, axe on four. Standing shelters per person stayed between 0.44 and 0.88 on every seed (bound: under 1), with repairs and ruins in balance (every ruin salvaged and cleared except where a band moved away). The theft scenario test checks the witness's memory, trust and affinity. Workshops stay at 2 to 4 per world and kilns at 0 to 4.

Deviations and fixes found on the way: the spatial index is now built at the start of a tick (before needs), so a restored world decides exactly as the original did (it had used the previous tick's index, empty after a restore). A first soak showed bands founding storage pits and kilns where no stone could be reached (across a river) and the half-built site then blocked every other building, while people with full packs could not carry stone at all; hence the material check before founding, helping the nearest site one can actually work on, tools at the belt, and leaving unneeded raw materials behind (see simulation-model.md). Kilns and workshops were overbuilt (9 and 7 on one seed) until the 45-tile spacing.

Known gaps: theft is rare (one in 150 world-years), because it needs a hungry person with no food carried, at home or in a shared store, next to a stocked home; M5f factions will need more friction than this. Thirst deaths on seed 7 are up (12 against 5); the terrain-relief follow-up (climb cost when choosing water and a settlement site) still applies. Half-built sites that nobody can finish stay as they are (3 to 4 per world); abandoning them is left for later. Stone axe and digging stick never appeared on seed 11 in 30 years.

#### M5c: Communication and language (spec 12, decision 5)

Scope, part 1 (basic communication, needed by later milestones):
- Typed messages between nearby people: warnings (predator, drought), locations (food, water, materials), requests (help build, share food) and teaching speech. Range and attention limits; messages become memories with provenance ("heard from").
- Trust weights what is believed. False or stale information is possible (the place was empty when they got there).

Part 2 (in scope, decision 2b.1): an engine-tracked vocabulary. Each group holds words for concepts (resources, animals, recipes, kin terms); words are coined, copied from people one talks to, and drift over generations. Two groups with diverging vocabularies teach and trade less well. Never free LLM text as the language itself (decision 5).

Acceptance: a warning reduces predator injuries in a controlled test; information spreads through a band in measurable hops; (part 2) two isolated bands show diverging vocabularies after N generations and lower teaching success when they meet.

**M5c part 1 status: done 2026-12-11 (sim 0.12.0).** Rules in [simulation-model.md](simulation-model.md#speech-part-1-m5c). People keep lore (food places and predator sightings, with who told them, hops from the source and belief) instead of knowing every bush: berries are seen within 20 tiles, otherwise people go by what they know or go looking. Wolves in sight are called out to everyone within 25 tiles; the warned draw together or move away. Food places beyond the listener's sight are passed on in conversation, believed by trust; news found false costs the teller trust. `WorldConfig.speech` turns it off for comparisons. Tests: `a_warning_call_spares_people_from_a_hungry_wolf` (53 bites against 82 over 46 seeds in the first three hours, after part 2 made warned people run to each other), `news_of_a_far_berry_bush_spreads_through_the_band_in_hops`, `news_of_a_bush_found_bare_is_dropped_and_its_teller_trusted_less`.

30-year soak, same five seeds (people at 30 / starvation / thirst deaths; M5b in brackets): 42: 43 / 13 / 2 (32 / 8 / 7); 7: 42 / 15 / 2 (38 / 15 / 12); 11: 41 / 5 / 4 (45 / 4 / 1); 3: 57 / 0 / 0 (57 / 0 / 0); 99: 55 / 0 / 0 (77 / 0 / 0). No injury deaths on any seed in either run. People hold about 16 food places each, 2 to 5 of them heard, up to 6 to 11 tellings from the source.

Deviations: requests (help build, share food) are not separate messages: the existing behaviour (helping the nearest site, giving food to someone hungry nearby) already covers them, and a message type adds nothing until someone can refuse (M5f). Warnings only cut bites while the wolf is in sight; over a whole day the count is the same, because a starving wolf keeps returning once nobody can see it. Warnings are counted, not written to history (they happen several times a day).

**M5c part 2 status: done 2026-12-11 (sim 0.13.0).** Rules in [simulation-model.md](simulation-model.md#words-m5c-part-2); code in `language.rs`. Every person has a word per concept (17 everyday concepts plus every recipe they know). Founders share one language; new things get coined words; children pick up words from a parent nearby and mishear 6 % of the time; adults pick up each other's words in conversation, more readily from someone trusted. Teaching chance scales with how many words two people share. Tests: `isolated_bands_drift_apart_over_generations` (after 40 generations about 0.9 shared within a band and under 0.65 between two isolated bands), `strangers_with_other_words_teach_each_other_less` (16 lessons against 6 over ten seeds), `words_slip_by_one_sound`.

30-year soak (people at 30 / starvation / thirst deaths): 42: 35 / 8 / 11; 7: 42 / 13 / 4; 11: 45 / 5 / 1; 3: 53 / 0 / 3; 99: 68 / 0 / 0. Words shared between people within 15 tiles and between people 40 or more tiles apart stay alike (about 0.9 at year 30 on every seed; 0.64 to 0.84 at year 10, while recipe words coined separately are still settling): in 30 years, about one and a half generations, with bands in touch, no dialects form. That needs isolation over many generations, which the drift test shows and which longer runs or a split world (M6) can test in the full simulation.

#### M5d: Beliefs, rituals and norms (spec 12, decision 7; healers and priests from 21.5)

Scope:
- **Beliefs** as data: a claim about a cause (for example "the river spirit sends drought") formed under pressure (fear, deaths, unexplained events such as droughts from Nature mode), held with a strength, spread by communication, and weakened when contradicted by experience. Names are generated in-world; prompts never name real religions.
- **Rituals**: repeated shared practices tied to a belief or event (burials, gatherings after a death, a harvest gathering). They cost time and lift mood and cohesion (affinity among participants).
- **Norms**: expectations that emerge from repeated behaviour and reactions (share food with kin, do not take from another household). Breaking a norm hurts reputation with those who hold it.
- **Healer and ritual leader roles** from evidence (caring for the ill, leading rituals), alongside the M3 roles.
- Deliberation gets a `belief` and `ritual` context and may propose adopting or leading one; validation keeps it to known beliefs and possible acts.

Depends on M5c part 1. Acceptance: in a soak with recurring droughts at least one belief forms and spreads to a majority of a settlement, and with Nature mode off it may never form (both are acceptable outcomes, recorded); ritual attendance raises measured cohesion; a norm test shows reputation loss on breach.

**M5d status: done 2026-12-11 (sim 0.14.0).** Rules in [simulation-model.md](simulation-model.md#beliefs-rituals-and-norms-m5d); code in `systems/belief.rs`. Beliefs explain four hardships (drought or deep hunger, sickness, death, predators), form with a chance scaled by curiosity and fearfulness, grow while the hardship lasts, fade without it, and spread in talk (by strength, trust and shared words) and at rites. Mournings and rites are gatherings that draw kin, friends and believers, lift mood and raise affinity among those there. Care for the sick eases illness. Norms (share with kin, leave others' stores) are learned from being fed and being robbed, spread in talk, and make a breach cost trust and liking. Healer and keeper-of-rites roles come from that evidence. Deliberation sees beliefs and may choose `honour_belief`. Tests: `recurring_droughts_give_rise_to_a_shared_belief` (four 20-day Nature droughts on six seeds, re-measured after M5e: drought beliefs formed on 4 seeds and none on 2, which the acceptance allows; the widest was held by 6 of 10 on two seeds and 4 or 5 of 10 on the others), `a_belief_about_sickness_spreads_through_a_sick_band`, `rites_bring_those_who_come_closer` (ten seeds: a rite drew three or more on 9; mean affinity summed 3.03 with rites against 2.83 without, re-measured after M5e), `a_thief_loses_more_with_those_who_hold_the_norm`.

30-year soak (people at 30 / starvation / thirst deaths; M5c part 2 in brackets): 42: 34 / 11 / 5 (35 / 8 / 11); 7: 38 / 10 / 4 (42 / 13 / 4); 11: 43 / 9 / 3 (45 / 5 / 1); 3: 57 / 0 / 0 (53 / 0 / 3); 99: 67 / 0 / 0 (68 / 0 / 0). Without Nature mode the first belief on every seed is about sickness, and one name ends up held by nearly everyone (30 of 34 on seed 42, 58 of 67 on seed 99); drought beliefs appear in hungry years on seeds 7 and 11 and stay with a few. Rites run at about 20 a season with 5 to 10 people at each; 4 to 8 people are known as keepers of rites. The sharing norm settles near 0.9 everywhere; the store norm reaches 0.9 where thefts happened early (seeds 42, 7) and stays near 0 where they did not.

Deviations: contradiction is modelled only as fading when the hardship stops (a rite that "fails" does not weaken a belief). A person holds one explanation per hardship, so rival beliefs block each other instead of competing. Rites move to whoever is already known for them, so the role does not churn. Deliberation can pick `honour_belief` but not name a new belief. Theft is still rare (the M5b loose end), so store-norm breaches are rare in soaks; the norm test sets the scene up directly.

#### M5e: Exchange and economy (spec 15)

Scope:
- **Barter** between people and households: offers from surplus to need, accepted by value judgement (need, trust, past dealings). Every exchange is an event with quantities; nothing is created.
- **Specialisation** measured from who produces what; a specialist trades output for food.
- **Common stores and contributions**: the settlement store from M4a becomes a commons with contribution and withdrawal records; a leader's priority may ask for contributions (the start of taxation, still voluntary).
- **Meeting places**: when exchanges cluster in one spot, a market place is recognised (like settlements in M4a).
- **Money** only as an emergent medium (decision 2b.4): a good that is repeatedly accepted to pass on later becomes commodity money; nothing is seeded.

Depends on M5a and M5b (surplus and goods worth trading). Acceptance: conservation test (total goods in equal total goods out plus consumption, every exchange); in a soak, specialists with a role label trade for most of their food; exchange counts and an exchange-ratio history are exposed in the API.

**M5e status: done 2026-12-11 (sim 0.15.0).** Rules in [simulation-model.md](simulation-model.md#exchange-m5e); code in `economy.rs`, `act::trade`, `systems/exchange.rs`. Barter between people who are not close kin, valued by each side's own needs and holdings; the swap with the most combined gain is made when both gain enough. Every exchange is an `Exchanged` event and moves exactly the agreed goods (test checks inventories against the event). Hungry people with goods to spare go to trade for food. Rates of food per good are kept per season; markets are recognised where trade clusters; money is recognised if one good comes to be taken mostly to pass on (nothing is seeded). Stores keep a ledger of food put in and taken out. `GET /v1/world/economy` and a trade line in world status.

30-year soak (people at 30 / starvation / thirst deaths; M5d in brackets): 42: 40 / 14 / 1 (34 / 11 / 5); 7: 40 / 18 / 5 (38 / 10 / 4); 11: 41 / 8 / 2 (43 / 9 / 3); 3: 57 / 0 / 0 (57 / 0 / 0); 99: 66 / 0 / 2 (67 / 0 / 0). Between 4,600 and 7,000 swaps per world over 30 years, mostly berries for fibre, wood, clay, cord and bricks at about one for one, and pots at 2 to 3 food each. Markets were recognised on seeds 7, 11 and 99 (two each). No money emerged on any seed: saleability fades faster than a band of 40 to 60 trades.

Not met: "specialists with a role label trade for most of their food". Craftspeople get about 1 % of their food by trade, the same as everyone else. In bands this small, everyone forages and most people are kin or friends, who share rather than trade; specialisation for trade needs more people and more distance between producers (M5f, M6). Common-store contributions are recorded but not yet asked for by leaders beyond the existing "fill the stores" priority. Seed 7's starvation deaths rose from 10 to 18; other seeds moved within their usual run-to-run spread.


#### M5f: Many settlements, factions, conflict and defence (spec 13.3, 14.2, Phase 5; carries M4 trust lapses)

Scope:
- **Factions**: clusters of mutual trust inside a settlement; quarrels, theft (M5b) and norm breaches (M5d) erode trust so that leaders can lose support (the M4 lapse path that never triggered).
- **Fission and new settlements**: under crowding or a split vote a faction leaves to found a new place; settlements already merge and are abandoned (M4a).
- **Relations between settlements**: aggregate trust, exchange (M5e), marriages across places, alliances.
- **Conflict and organised defence**: disputes over contested resources; defence means watch, palisades and group response to predators and raiders. People may injure and kill each other (decision 2b.2): fights grow from quarrels and theft, raids from scarcity and hostile relations between settlements, and war is a sustained run of raids between groups. Every injury and killing is an event with its cause; killing deeply affects the killer's and witnesses' trust, memories and reputation.

Depends on M5e and M6a (needs a few hundred people to be interesting). Acceptance: a 50-year soak on several seeds produces at least two concurrent settlements with recorded relations; a forced-pressure scenario shows fission with the faction structure visible in the API; a leader loses support in a scenario where trust erodes; defence test with a predator surge.

**M5f part 1 status: done 2026-12-11 (sim 0.16.0).** Rules in [simulation-model.md](simulation-model.md#factions-fission-and-relations-between-settlements-m5f-part-1); code in `systems/faction.rs`. Factions are groups of residents linked by mutual trust (visible in `GET /v1/world/settlements` and, as sizes, in world status). When the two largest factions are at odds, and the place is crowded or the rift is deep, the smaller leaves with its children for a spot with water and food at least 30 tiles from any settlement, and builds there. Settlements keep relations with each other: smoothed trust, trades, pairings across, and a stance from hostile to allied (`StanceChanged`). Tests: `a_faction_at_odds_with_the_rest_leaves_to_start_a_new_place`, `a_leader_whose_people_stop_trusting_them_loses_office`. Owner chose (2026-12-11) to build M5f now and run its big-population check after M6a.

50-year soak, five seeds (people at 50; starvation / thirst deaths over 50 years): 42: 38 (42 / 3); 7: 41 (40 / 11); 11: 43 (28 / 10); 3: 60 (43 / 14); 99: 72 (43 / 13). Every seed had two to four settlements at once at year 50 (for example seed 3: Kanghar 44 and Yamkhed 9; seed 99: Harvali 41, Vanghar 16, Nanpada 3), all with recorded relations. They are mostly one band spread over several building clusters, so relations are friendly or allied, and no faction left on its own in 50 years: trust inside bands this size stays high. The first soak showed stances flipping hundreds of times as people moved between clusters; trust is now smoothed and pairings across count at their peak, and a 20-year check on seed 42 has each pair change stance once or twice.

**M5f part 2 status: done 2026-12-11 (sim 0.17.0).** Rules in [simulation-model.md](simulation-model.md#conflict-and-defence-m5f-part-2). Fights grow from quarrels (more readily between people with bad blood), from a household catching a thief, and from people standing against raiders at their store; blows injure and can kill (`DeathCause::Violence`), and a killing costs the killer the trust of witnesses and the dead person's family. Adults run at a wolf going for someone nearby and drive it off (`DroveOff`); palisades keep wolves away from those inside. A hungry place sends its boldest adults to raid a hostile neighbour's store; three raids in a year is war and a quiet year is peace. Two fixes came with it: people leaving to found a place no longer drift back to sleep in the old one, and a wolf that misses now rests as the rules always said (it used to pounce again on the next tick). Tests: `people_run_to_drive_off_a_wolf_going_for_one_of_them` (the predator-surge defence test: 5 bites with defence against 16 without over 28 seeds, 118 drive-offs), `a_wolf_does_not_go_for_anyone_behind_a_palisade` (0 against 9), `bad_blood_comes_to_blows_and_leaves_both_trusting_less`, `a_hungry_place_raids_a_hostile_neighbour_whose_people_stand_against_it`.

50-year soak, five seeds (people at 50; fights / killings; starvation / thirst deaths over 50 years): 42: 38 (3208 / 10; 31 / 8); 7: 41 (3831 / 14; 38 / 14); 11: 42 (4551 / 16; 19 / 11); 3: 63 (4128 / 12; 31 / 14); 99: 71 (4235 / 7; 55 / 14). Every seed ended with four settlements, all friendly, allied or neutral.

Known gaps: fights are frequent (60 to 90 a year among 40 to 70 people, mostly a single blow), and killings run at about one every four years; both are worth revisiting once M6a gives bigger populations. No raid or war happened in any soak, because no two places ever became hostile: settlements here are still one kin network spread over several clusters. Wolves were never driven off in the soaks either, since a wolf rarely goes for a person when herbivores are about; the scenario tests cover both. The first palisade rule built 20 to 30 per world; with one per 30 tiles seeds 3 and 7 still have 8 and 6, which is more than needed. Seed 99's starvation deaths rose from 43 to 55. The big-population check waits for M6a (owner's choice).

**M5f big-population check: done 2026-12-12 (sim 0.23.0).** 30-year soaks with 100 founders in four bands on a 240-tile map (`SOAK_HUMANS=100 soak 30 <seed> 48 91`), seeds 42, 7 and 3:

| Seed | People at 30 (peak) | Settlements at 30 | Places founded / left empty | Stances at 30 | Raids / wars | Deaths: thirst / hunger / violence / age |
|---|---|---|---|---|---|---|
| 42 | 254 (262) | 5 | 38 / 27 | allied, friendly, 1 neutral | 0 / 0 | 102 / 36 / 44 / 12 |
| 7 | 243 (259) | 6 | 100 / 86 | allied, friendly | 0 / 0 | 80 / 59 / 47 / 10 |
| 3 | 260 (260) | 2 | 50 / 40 | allied | 0 / 0 | 117 / 25 / 20 / 7 |

What works: bands spread into several places within the first decade, small groups keep leaving to found new places (38 to 100 over 30 years), and most of these little places empty again within a few years as their people drift back to larger ones. Leaders, councils, rules, schools, markets and berry money all appear across several places at once. Populations climb to 200 to 260 and level off.

Not met: no two places ever became wary or hostile, so no raid or war happened on any seed (the same was true in the 40-year runs before the thirst fix). Settlement trust starts at stranger trust (about 0.3), above the hostile line (0.2), and only falls when individuals quarrel; with so many marriages and trades across places, relations drift up to friendly or allied. The owner chose (2026-12-12) to add grievances between places; see below.

Thirst: before the long-route fix, A* gave up after 6,000 nodes, so people far from water stood idle until they died; seed 3 fell to about 11 people. With the fix (`LONG_PATH_BUDGET`, far-water search past sight range when thirst passes 0.5), thirst deaths over 30 years went from 127 to 102 (seed 42) and 141 to 80 (seed 7), and seed 3 now grows. The remaining thirst deaths come in bursts of 10 to 25 in a single quarter during droughts, not as a steady trickle.

**Grievances between places: done 2026-12-12 (sim 0.24.0).** Rules in [simulation-model.md](simulation-model.md#conflict-and-defence-m5f-part-2). A place now holds wrongs against another (`relation.grievance`): thefts from its homes, fights and killings by the other's people, raids on it, and competition for food with near neighbours while its stores are low. Grievances fade (about half in seven months) and the stance is judged on trust minus grievance. War weariness: a place that has lost 15 % of its adults (at least 2) to another's people within a year sends no more raids there; peace halves both sides' grievance. Tests: `wrongs_by_outsiders_become_grievances_that_can_turn_friends_hostile`; the raid test now also checks the raided place's grievance and that a weary place sends nobody.

Same 30-year soaks (100 founders, seeds 42, 7, 3):

| Seed | People at 30 (peak) | Places hostile / wary (pairs, ever) | Raids | Wars / peace | Deaths: thirst / violence / hunger |
|---|---|---|---|---|---|
| 42 | 234 (239) | 5 / 12 | 422 | 3 / 0 | 80 / 90 / 8 |
| 7 | 217 (234) | 9 / 14 | 168 | 11 / 3 | 109 / 60 / 24 |
| 3 | 233 (235) | 8 / 20 | 600 | 7 / 2 | 81 / 78 / 4 |

Hostility, raids and wars now emerge on every seed, from about year 5 (first wary stances) and year 10 (first wars). A first version without war weariness ended with violence as the top killer on two seeds and seed 42 falling from 216 to 145 people in its last four years of war; weariness cut violent deaths by a third to a half and populations now hold. Not yet right: wars seldom end (0 to 3 peaces against 3 to 11 wars), because peace needs a full year with no raid from either side and a hungry, hostile place keeps raiding while its losses stay under the weariness line; violence is still 30 to 40 % of deaths. Next step, if wanted: leaders seeking peace when their place is weary or the raids cost more than they bring.

#### M5g: Institutions and governance variants (spec 14.2, 13.2; Phase 5 teaching institutions)

Scope:
- **Councils** of elders or respected people as an alternative to single leaders; which form a settlement takes depends on its history (who proposed, how votes went), not on a script.
- **Succession**: elected terms (M4b), designated heirs, and hereditary succession if a community repeatedly picks a leader's kin; the title king emerges only for a hereditary, lifelong office. How far authority goes is left to the world (decision 2b.3): compulsion needs a rule the community adopted and people willing to enforce it.
- **Customary rules and laws**: norms (M5d) that a leader or council declares; breaches go to **dispute resolution** (a hearing with a recorded outcome: compensation, exile from the settlement).
- **Public works**: a leader or council organises a shared build (granary, palisade, well) with contributions from the commons (M5e).
- **Teaching institutions**: a teacher with regular pupils at a fixed place becomes a school record; knowledge loss across generations drops.
- **Federations** of allied settlements (from M5f).
- **Institutional continuity**: an institution survives its founder's death; this is one of the 13.2 milestone facts.

Depends on M5d and M5f. Acceptance: in 50-year soaks different seeds end with different governance forms (recorded); a succession test across a leader's death; a dispute test with a recorded hearing; a school record lowers measured knowledge loss against a control.

**M5g part 1 status: done 2026-12-11 (sim 0.18.0).** Rules in [simulation-model.md](simulation-model.md#forms-of-government-and-succession-m5g-part-1). Forms follow from votes and deaths: a clear winner leads alone (chief); a split vote makes a council of the leading candidates; a leader always has a named heir (kin first), who takes over at once when the leader dies; voters choosing the last leader's kin twice in a row make the office hereditary and lifelong (a ruling family), which still lapses if people stop trusting the ruler. `GovernanceChanged` and `Succeeded` record each change; `past_leaders` keeps everyone who held the office. Tests: `split_votes_make_a_council_and_kin_chosen_twice_make_a_family_office`, `when_a_leader_dies_the_heir_they_named_takes_over` (the succession test; the office survives its holder).

50-year soak, five seeds (people at 50; form changes over 50 years; successions; starvation / thirst deaths): 42: 33 (29 chief, 3 council, 1 hereditary; 5; 37 / 12); 7: 42 (49, 4, 3; 3; 47 / 18); 11: 38 (36, 2, 2; 3; 29 / 11); 3: 59 (51, 8, 3; 1; 37 / 15); 99: 74 (31, 4, 2; 1; 57 / 11). Every seed saw chiefs, councils and at least one ruling family, but at year 50 every seed's settlements were led by chiefs (or nobody): councils and families did not last. So the acceptance "different seeds end with different governance forms" is not met yet; part 2's institutions (law, hearings, schools) give forms more to do. Starvation deaths were a little higher than in the M5f soak on all five seeds (by 2 to 10); not yet explained.

**M5g part 2 status: done 2026-12-11 (sim 0.19.0), except public works.** Rules in [simulation-model.md](simulation-model.md#law-schools-and-federations-m5g-part-2); code in `systems/law.rs`. An office declares as rules the norms its people hold; breaches that others saw become cases, heard at the stocktake: a warning, paying back what was taken, or exile after a third conviction (the exile can never again make a home there). A teacher with regular pupils becomes a school that teaches half as well again and passes to the most knowledgeable resident when the teacher dies or leaves for a month. Settlements that are all allies of one another form a federation. Tests: `an_office_declares_a_rule_its_people_hold_and_hears_breaches_of_it` (the dispute test), `regular_lessons_make_a_school_that_outlives_its_teacher`, `a_school_teaches_more_than_the_same_teacher_without_one` (12 lessons against 8 over 60 days on four seeds), `settlements_that_are_all_allies_form_a_federation`.

50-year soak, five seeds (people at 50; rules declared; hearings; schools founded / handed on; federation events; starvation / thirst deaths): 42: 35 (63; 3; 5 / 51; 40; 30 / 16); 7: 38 (16; 1; 19 / 342; 14; 44 / 16); 11: 39 (13; 6; 14 / 217; 7; 29 / 14); 3: 59 (53; 3; 10 / 256; 49; 23 / 16); 99: 75 (45; 10; 20 / 489; 23; 46 / 27). Sharing with kin becomes a rule everywhere; leaving others' stores alone on four seeds. Hearings are rare (one to ten in 50 years), because theft is rare and most hearings are warnings for breaches before a rule was declared; only seed 99 had thieves pay back, and nobody was exiled.

Known gaps: the first soak showed schools changing teacher thousands of times, because people's homes flicker between clusters of one band; a teacher now has to be dead or gone a month, but handovers are still frequent (50 to 490 in 50 years). Federations form and re-form as stances between clusters move between friendly and allied. Rules are declared again each time a settlement re-forms under a new id. The acceptance "a school record lowers measured knowledge loss against a control" is met only through the teaching test (more lessons with a school); knowledge loss itself was not measured. Public works (a leader calling a shared granary, palisade or well from the commons) are not done; the leader priorities and the palisade rule cover part of it. Every seed still ends with chiefs, as in part 1.

#### M5h: Deeper research and later techniques (Phase 5 "advanced research and industrial capabilities")

Scope: a researcher loop (deliberate experiments on unknown combinations, with notes) and an extended, data-driven recipe tree: ore deposits and copper smelting (needs kiln, M5b), the wheel and carts (haul capacity), marking and counting (tally sticks, then records that preserve knowledge beyond a teacher's death). Industrial capabilities stay out of scope until the population and production chains can sustain them; the tree is open-ended data, so they can be added later without engine changes.

Depends on M5b and M5c. Acceptance: each new technique is discoverable from world facts in a scripted scenario and reachable in at least one long soak; records measurably reduce knowledge loss.

**M5h status: done 2026-12-11 (sim 0.20.0).** Rules in [simulation-model.md](simulation-model.md#research-and-later-techniques-m5h). Curious people with a craft behind them spend one day in three trying two materials together, at home and at a workshop or kiln when one is near, and keep notes of every pair tried; a pair that two inputs of an unthought-of craft share gives the idea (`Insight`). Ore lies in finite deposits at the foot of mountains (placed from a separate random stream, so older seeds lay out the same). New recipes, all data: `copper` (ore and wood at a kiln, skill `metalwork`, reachable only by experiment, watching or teaching), `copper_axe`, `wheel`, `cart` (an adult hauls 16 more and twice the load per trip), `tally` (an `idea` recipe: counting a store of 20 or more), `records` (a record house where crafts are marked in and learned back with every condition intact; `Recorded`, `Studied`, with `recovered` when nobody living could do the craft). `WorldConfig.records` turns records off for comparison runs. Tests: `trying_ore_with_wood_at_a_kiln_leads_to_smelted_copper`, `trying_cord_with_wood_leads_to_the_wheel_and_then_the_cart`, `a_cart_lets_an_adult_haul_more`, `records_bring_back_a_craft_nobody_living_knows` (four seeds learn a craft nobody knows from the records within 10 days; without records none do).

50-year soak, five seeds (people at 50; year copper / copper axe / wheel and cart first made; insights; crafts recorded / learned from records / recovered; crafts lost; starvation / thirst deaths): 42: 42 (1.2 / 24.8 / 24.2; 8; 63 / 38 / 2; 6; 22 / 15); 7: 38 (20.2 / 20.2 / 10.5; 11; 54 / 44 / 2; 2; 40 / 14); 11: 40 (17.2 / 17.2 / 15.5; 21; 51 / 41 / 0; 2; 34 / 11); 3: 61 (20.0 / 20.0 / 12.0; 17; 86 / 52 / 0; 0; 43 / 10); 99: 80 (24.2 / 24.5 / 1.2; 11; 76 / 51 / 18; 2; 43 / 8). Every technique was reached on every seed. The same five seeds with records turned off (`SOAK_NO_RECORDS=1`, same code), records against none: crafts known by someone, averaged over years 25 to 50, 15.9 / 14.8, 18.2 / 17.9, 17.5 / 16.6, 19.0 / 8.9 and 17.9 / 16.3 (higher on every seed); people who could do some craft at year 50, 755 against 539 in all; crafts lost over 50 years, 12 against 14, or 9 against 14 not counting the record house itself (most losses are buildings nobody puts up any more, such as lean-tos once huts are known, which records keep only as something taught). So records measurably reduce knowledge loss; most of the gain is in how many crafts stay alive, not in fewer loss events. Tally sticks and the first record house come within the first year on all seeds, earlier than intended: stores fill fast once a band settles.

Fixes that came with it: gathering for a craft no longer drops what the same craft needs further down the chain (a cart-maker gathering fibre for cord kept dropping the cart's wood, and the other way round); a gathering trip for an intermediate takes the amount the chain needs; people sleep at home from up to 60 tiles (was 40), and nobody experiments on the way to a new place, since both sent people who had left back to sleep under the old place's roofs. The news-spreading test now runs over four seeds (one seed can fall short of three tellings in eight days by chance).

#### M5i: Deity mode (decision 9)

Scope: the third intervention mode. Acts are messages, not miracles: a dream or vision sent to one person, which they may believe or dismiss according to personality, beliefs and trust in their own experience, and may tell others (M5c, M5d). Every act is a history event; raising a world to deity mode marks it influenced, as nature mode does now. Acts (decision 2b.5): dreams and visions to one person, and omens tied to a nature-mode event; no physical miracles.

Depends on M5d. Acceptance: a dream changes behaviour only through belief and goals (validated like a deliberation); a sceptical person ignores it; mode gating and recording tests as for nature mode.

**M5i status: done 2026-12-11 (sim 0.21.0).** Rules in [simulation-model.md](simulation-model.md#deity-mode-m5i); code in `deity.rs`. Two new acts, allowed only in deity mode: `message` (a dream if the person is asleep, a vision if awake) carrying a goal or a belief about a hardship, and `omen` (only during a drought or bounty, read by everyone awake). Whether a person believes depends on the faith they already hold, their curiosity and patience, and whether the message speaks to a hardship they live through. A believed goal goes through the same check as a deliberation (`judge`) and is adopted with source `revealed`; a believed belief strengthens or forms one, which then spreads like any other. `Revealed` and `OmenSeen` record every act and its outcome; the viewer has a deity panel for the selected person. Tests: `dreams_and_omens_need_deity_mode_and_are_recorded` (refused in observer and nature mode, mode cannot be lowered, every act recorded), `a_sceptic_dismisses_a_dream_that_a_believer_acts_on` (0 of 6 against at least 1 of 6, the goal adopted as revealed), `a_believed_dream_is_still_checked_like_a_deliberation`, `an_omen_in_a_drought_gives_the_willing_a_belief`. No soak: deity acts only happen when an observer sends them, so long runs are unchanged.

#### M6a: Simulation scale (spec 24.1, decision 2; carries M3 and risk items)

Scope: benchmark at 10, 50, 100, 500 and 1,000 entities (CPU per tick, memory, snapshot size and time, LLM calls, tokens and cost per simulated day); a spatial grid index shared by all systems; parallel systems only where replay tests still pass; incremental snapshots when a full snapshot passes 50 ms or 5 MB (plan §5); a population-aware deliberation ceiling and priority (open since M3); max population editable from the admin UI (decision 2).

Acceptance: published benchmark table in this plan; 500 people at 1x and at least 100x on the development host within the tick budget; replay and contract tests unchanged.

**M6a status: done 2026-12-12 (sim 0.22.0).** Rules are in [simulation-model.md](simulation-model.md#scale-m6a). What changed:
- **Benchmark** `cargo run --release -p srishti-host --example bench -- <humans> [days] [seed] [ticks_per_day]`. The map grows with the population (about 50 people per 96 x 96 tiles, as in the default world) and so do the animals. Every simulated hour the offline scripted mind answers everyone waiting, with no budget or concurrency cap, so the call count is the demand a model would see. Tokens are estimated at four characters per token of the real prompt and reply. Each size runs in its own process.
- **Founding bands.** All founders used to start within 4 tiles of one camp and know each other: 1,000 founders meant a million ties, a 132 MB snapshot and 16 ms ticks before anything else. Now bands of up to 25 start at separate camps. Worlds of 25 or fewer founders are generated as before.
- **Shared grid index** for every proximity query, with ring search for nearest; the reachability check now runs only on candidates that could win. Same answers as a full scan.
- **Ties capped at 150** per person (family kept), and zero counters left out of snapshots. Without the cap, 1,000 people averaged 237 ties each by day 30.
- **Deliberation ceiling** of `ceiling_factor` (default 10) x the square root of the population per simulated day; urgent triggers always pass. Host config `[cognition] ceiling_factor`; `/v1/world` reports the day's count, the ceiling and how many were held back.
- **Population limits** editable at runtime: `POST /v1/world/population-limits` (admin token) and an observer panel. Recorded in history.

Benchmark on the cloud development container (4 vCPU; the simulation uses one), seed 42, 1,440 ticks a day, release build. "Budget" is the 10 ms a tick that 100x speed allows (1x needs 1 tick a second, so every row runs at 1x with room to spare):

| People | Map | Days | Mean tick | p99 tick | Ticks/s | 100x budget used | Memory (RSS) | Snapshot (JSON) | Snapshot take / encode | Deliberations a day (est. tokens in) |
|---|---|---|---|---|---|---|---|---|---|---|
| 10 | 96² | 7 | 0.04 ms | 0.08 ms | 25,967 | 0% | 8 MB | 0.3 MB | 0.1 / 0.7 ms | 2 (2k) |
| 50 | 96² | 7 | 0.27 ms | 0.82 ms | 3,734 | 3% | 9 MB | 0.7 MB | 0.6 / 1.6 ms | 11 (8k) |
| 100 | 136² | 7 | 0.68 ms | 1.9 ms | 1,473 | 7% | 13 MB | 1.5 MB | 1.1 / 2.9 ms | 19 (14k) |
| 500 | 304² | 7 | 3.7 ms | 17 ms | 267 | 37% | 52 MB | 11.3 MB | 10 / 22 ms | 126 (98k) |
| 1,000 | 429² | 7 | 6.5 ms | 12 ms | 153 | 65% | 97 MB | 22.6 MB | 22 / 43 ms | 261 (205k) |
| 500 | 304² | 30 | 4.6 ms | 13 ms | 220 | 46% | 65 MB | 14.2 MB | 17 / 27 ms | 86 (73k) |
| 1,000 | 429² | 30 | 9.1 ms | 20 ms | 110 | 91% | 161 MB | 36.0 MB | 50 / 70 ms | 193 (166k) |

Before this milestone (one camp for everyone, and a benchmark with about 50% more animals), at day 2: 500 people took 5.7 ms a tick with a 36 MB snapshot, and 1,000 took 16.2 ms with a 132 MB snapshot and 323 MB of memory. With the scripted mind, model cost is ₹0; with a priced model, multiply the token columns by its price (output is about 3% of input). The per-day token budget (200,000 by default) is reached at about 1,000 people.

Not done, and why:
- **Parallel systems.** Not needed for the acceptance target: 500 people use under half the 100x budget on one core. Revisit if M6b or later systems push 1,000 people past the budget; the replay tests would gate it.
- **Incremental snapshots.** The 5 MB trigger is passed at roughly 300 people, and at 1,000 people after 30 days taking a snapshot on the simulation thread reaches 50 ms (encoding runs on the writer task). Checkpoints are at most one a second, so at high speed a 1,000-person world writes about 36 MB a second. For now raise `checkpoint_every_ticks` and `checkpoint_every_secs` for large worlds; incremental snapshots stay open for M6c, where replay needs snapshot-plus-events anyway.
- **1,000 people at 100x** fits at day 7 but uses 91% of the budget by day 30, as animals (2,121) and buildings grow. 500 people is the supported target; 1,000 runs at 1x and up to about 100x.
- The worst single tick (38 ms at 500, 145 ms at 1,000) was not traced; a once-a-day pass is the likely cause. At 100x it costs one late tick a day.

#### M6b: Protocol and rendering at scale (spec 20.7, decision 10; carries M1 and M0b items)

Scope: interest-filtered, compact deltas instead of full frames; incremental spawn and despawn messages (M1 follow-up); binary encoding only if payload profiling demands it; Babylon LOD, frustum culling and region-based asset streaming; glTF assets made in Blender for Srishti (owner decision 2026-12-11: custom, made when needed; a rigged human model is in progress on the owner's side); WebGPU behind feature detection with WebGL 2 fallback, validated on Chrome and Safari on macOS.

Depends on M6a. Acceptance: 1080p at 60 fps with about 1,000 visible entities on an Apple M1 or Iris Xe class GPU; WebSocket bytes per second and frame time budgets recorded and enforced in the e2e run.

**M6b status: protocol part done 2026-12-12 (protocol version 2, sim 0.23.0); rendering part open.** What changed:
- **Frames from light queries.** The host used to build a full record of every entity (each person's ties, memories, lore and all) four times a second on the simulation thread just to read positions. Frames now come from `Simulation::movers()` and `resource_levels()`.
- **Births, deaths and buildings in the frame.** A frame carries `spawned` (new entities, and buildings that started, finished, fell to ruin or were harvested, as whole records) and `despawned` ids. The browser used to ask for a whole new snapshot on every birth, death or building event (at most every 2 s); now it updates its scene locally. Frames go over a broadcast channel in order; an observer more than 64 frames (16 s) behind gets a fresh snapshot.
- **Per-observer filtering** (`services/srishti-host/src/view.rs`): each connection is sent only the movers that changed since it last sent them, and only those within its view plus 24 tiles. The browser reports its view about once a second when the camera moves (`{"type":"view",...}`). A key frame with everything in view goes out every 40 frames and after the view moves. Resource levels are sent only when they change.
- **Slim records for observers.** Snapshots and spawned records leave out ties, memories, lore, knowledge, inventory and skills; the inspector already fetches a person in full over HTTP.
- **Check** `node apps/web/e2e/stream-bytes.cjs <host> [seconds] [max_bytes_per_s]`: bytes per second by message type for the whole map and a 40 x 40 view; fails if spawned animals do not arrive in frames, if the observer had to resync, if the small view is not cheaper, or if the budget is passed.

Measured on a 500-person world (304 x 304, 960 animals) at 10x in the cloud container: the whole map costs 213 KB/s (frames 206 KB/s, status 6 KB/s), a 40 x 40 view 34 to 40 KB/s, and connecting costs a 3.6 MB snapshot. Before, every frame listed all 1,460 movers (a key frame today is 159 KB with resources, so roughly 500 to 640 KB/s) and each birth, death or new building cost a full snapshot of about 10 MB. The browser e2e test passes on the default world; a 500-person world was too slow for the software renderer in the container, so frame time on a real GPU is still unmeasured.

Not done: binary encoding (JSON at 213 KB/s for 500 people does not need it yet); LOD, frustum culling and region-based asset streaming; WebGPU; the 60 fps check on Apple M1 or Iris Xe hardware, which needs a real GPU. Thin instances are drawn as one mesh, so culling needs the map split into chunks first.

**Unity client (owner decisions 2026-12-13 and 2026-12-14):** a Unity desktop renderer in `apps/unity`, beside the Babylon.js observer, with no engine change. Long-term goal photorealism: world artefacts first, existing characters as FBX from Blender, realistic humans and animals later. Requirements, phases and effort (about 41 days) in [unity-plan.md](unity-plan.md).

#### M6c: History, replay and analytics (spec 21.5, 21.4, 13.2, 24.5)

Scope:
- **History viewer**: a timeline of founders and descendants (family tree), discoverers, knowledge transfers, buildings, settlements, governance and succession, conflicts, growth and collapse, built from events and the chronicle.
- **Replay viewer**: load the snapshot nearest a tick and play events forward in the browser; a replay tool that re-applies recorded deliberations instead of calling models (open since M3b), with deterministic and approximate replay told apart.
- **Analytics**: population, food per person, knowledge, buildings, exchange, governance and LLM cost over time; civilisation stage indicators computed from 13.2 facts as labels only.
- **Observability gaps** from 24.5: process CPU and memory, pathfinding workload, reconnect and resync counts, estimated LLM cost by model; a Grafana dashboard JSON for the Prometheus metrics.

Acceptance: the viewer reproduces the state at a chosen tick from snapshot plus events (checked against a direct snapshot); stage labels change only from facts in tests; dashboard imports cleanly.

#### M6d: Cognition at scale (spec 7.3, decisions 12 and 13)

Scope: Rig tool-calling agents for the social tasks that warrant them (teaching plans, negotiation in M5e, council debate in M5g) with the same validation path; a memory manager that summarises old memories with provenance; a model benchmark on representative tasks (planning, teaching, negotiation, experimentation) to choose defaults; NATS JetStream and separate cognition workers only if M6a profiling shows the in-process scheduler is the bottleneck.

Acceptance: benchmark report with cost and validity rate per model; tool calls never mutate state outside validation (tests); if workers are split, the same host tests pass with workers on another process.

#### M6e: Operations and world management (spec 20.5, 21.4, 30.14; carries audit items)

Scope: create, load and switch worlds from the UI; save and restore points; advance to next day or next notable event; export and import of a world between SQLite and PostgreSQL (portable JSON snapshots plus events); crash tests that interrupt a checkpoint mid-write on both backends; long-duration runs (months of host uptime); time-based retention and export for the LLM audit log; a spectator mode for hosts exposed beyond localhost where reads stay open and every write needs the token (decision 2b.7), with a test that walks every route.

Acceptance: an e2e run that creates, switches and restores worlds; interrupted-write recovery tests on both backends; export from SQLite and import into PostgreSQL reproduces the same next 1,000 ticks.

#### LLM spend cap (decision 2b.6, scheduled right after M5a)

Scope: price per model in the registry (₹ per million input and output tokens, configured, zero for scripted and local models); spend tracked per calendar month in the host's time zone and persisted with the world so restarts keep it; a monthly cap in ₹ set by `SRISHTI_LLM_MONTHLY_CAP_INR` or `[cognition] monthly_cap_inr`, and changeable at runtime from the admin UI (token required, recorded in history); when the cap is reached calls are skipped with reason "monthly spend cap reached" (visible in the audit log) and people carry on with routine goals; status, metrics and the observer show spend this month against the cap. The existing tokens-per-day budget stays.

Acceptance: a host test with a tiny cap shows calls stop and are audited as skipped; the cap survives a restart; the UI change needs the token.

**Status: done 2026-12-11, with model fallback folded in (owner suggestion, 2026-12-11).** Prices per model (`inr_per_million_input`, `inr_per_million_output`; unpriced = free); spend per world in the new `llm_budget` table (migration 0003, both backends), counted for the calendar month in UTC rather than host time, since OpenRouter bills in UTC and it needs no time zone dependency. Cap from `[cognition] monthly_cap_inr`, `SRISHTI_LLM_MONTHLY_CAP_INR`, or at runtime from `POST /v1/cognition/spend-cap` and the observer's Model spend panel (admin token; saved, wins over config until reset to null). At the cap only priced models are skipped, so free models keep people thinking; with nothing free left the call is audited as skipped. Calls in flight can pass the cap by their own cost. Deviation: a cap change is logged by the host, not written to world history, because it is an operator setting and not part of the world's story.

Model fallback: an ordered `fallback` list (config or `SRISHTI_COGNITION_FALLBACK`), and `SRISHTI_OPENROUTER_MODELS` to register OpenRouter models by name, which become the chain (and the default, if it was still scripted). Each deliberation tries up to `max_attempts` models, moving on after a timeout, an error, a rate limit (429), no credits (402, quota) or an unusable reply. A per-model breaker rests rate-limited models (60 s doubling to 15 min), out-of-credit ones (1 h) and ones failing three times running (2 min). OpenRouter's own `models` array is available per model as `fallback_models`. Every attempt is audited with its cost, `fallback_from` and the provider-reported `answered_by`; only the final outcome reaches the simulation. Tests: `failing_models_fall_back_and_the_monthly_cap_stops_priced_calls` (host, includes restart and token checks), budget contract on SQLite and PostgreSQL, `openrouter_fallbacks_are_sent_and_the_answering_model_is_reported`, `the_fallback_chain_runs_in_order_and_skips_what_cannot_run`, health unit tests.

### Deferred items and where they land

| Item | From | Lands in |
|---|---|---|
| Predator and prey swings, species loss on some seeds | M1 | M5a |
| Incremental spawn and despawn messages | M1 | M6b |
| Building maintenance, decay and reuse; ownership | M2 | M5b |
| Primitive shapes until Blender assets | M0b | M6b |
| Deliberation population ceiling | M3b | M6a |
| Replay tool that re-applies recorded deliberations | M3b | M6c |
| Live tests against hosted providers | M3b | M6d (needs a key in CI, owner decision) |
| Leader lapses from low trust never occur; factions | M4b | M5b (theft), M5d (norms), M5f (factions) |
| Language evolution | decision 5 | M5c part 2 |
| Beliefs and rituals | decision 7 | M5d |
| Deity mode | decision 9 | M5i |
| WebGPU | decision 10 | M6b |
| Admin UI for max population | decision 2 | M6a |
| Export/import between backends | decision 14 | M6e |
| Audit log time-based retention and export | LLM audit | M6e |

### Gap check: spec sections and coverage

| Spec section | State |
|---|---|
| 4 World initialisation | Done (M0a, M1); seasons and habitat regions in M5a |
| 5 Life simulation, 6 personality and emotions | Done (M1) |
| 7 Agent model and cognition | Done for goals (M3b); tool-calling agents, memory summarisation and benchmarks in M6d |
| 8 Learning and knowledge | Done (M2, M3a); records that preserve knowledge in M5h, schools in M5g |
| 9 Emergent roles | Done for six roles (M3a); healer and ritual leader in M5d, trader in M5e |
| 10 Construction and production | Done to brick huts and storage (M2, M4a); chains, workshops, upkeep in M5b |
| 11 Animals and ecology | Done basic (M1); carrying capacity, herds, migration, domestication in M5a |
| 12 Social relationships and culture | Relationships done (M3a); communication and language M5c, beliefs, rituals, norms M5d |
| 13 Settlements and civilisation stages | Settlements done (M4a); split and move in M5f; stage indicators M6c |
| 14 Governance | First leader done (M4b); variants, laws, justice, public works, federations in M5g |
| 15 Economy | Shared storage done (M4a); barter, commons, markets, money in M5e |
| 16 Clock, 17 architecture, 19 runtime | Done (M0a); next-day and next-event controls in M6e |
| 18 Stack | As built; NATS conditional in M6d |
| 20 Browser application | Done for MVP; world management M6e, scale and assets M6b, settlement development indicators M6c |
| 21 Persistence, history, replay | Persistence done; history viewer and replay M6c; interrupted-write tests M6e |
| 22 Interfaces | Done; deltas and interest filtering M6b |
| 23 Observer and interventions | Observer, Nature and Deity (M5i) done |
| 24 Non-functional | Reliability and security done; scale M6a; observability gaps M6c |
| 30 Open decisions | All decided (2a) except the open choices below |

Not covered by any milestone, by choice: a fully realistic natural-language evolution system (spec 12 says it is not required), and industrial-era technology beyond M5h's open recipe tree.

### Decisions only the owner can make

Answered 2026-12-10, see section 2b. Still open:

1. **Assets** (M6b): decided 2026-12-11, custom Blender models made when needed.
2. **Scale target and budget amount** (M6a, M6d): 500 or 1,000 entities after benchmarks, the monthly cap value, and whether CI may hold a provider key.

**Realistic land: done 2026-12-16 (sim 0.25.0).** The owner found the mountain peaks too sharp; world generation now follows rules R1 to R9 in [terrain-generation.md](terrain-generation.md) (`crates/srishti-simulation/src/landform.rs`): relief scaled to map size, broad massifs with ridged crests, thermal and hydraulic erosion, floodplains, priority-flood lakes, rivers by flow accumulation, kinds by height band and slope. Mountain flanks went from 70° to 75° median to 27° to 39°, and no land is steeper than 45°. New worlds only. 30-year soaks (`soak 30 <seed> 48 365`, 10 founders, 96-tile map), people at year 30, new land against old: seed 42: 43 against 34; seed 7: 45 against 36; seed 11: 41 against 40; seed 3: 27 against 53; seed 99: 56 against 49 (212 people in total on each). Every seed still settles and keeps 2 to 5 settlements. Seed 3 is the outlier: its new map is half Grass and Forest (79 % before) with 18 % Rock, farming was found in year 13 instead of year 5, a famine in year 13 killed 5 and the band held at 25 to 29 people. Across seeds the new maps carry less berry land (Grass plus Forest 50 to 74 % against 68 to 80 %), because more of the upland is Rock and Hill, which grow no berries. Follow-up if wanted: some food on Hill tiles.

**River-cut ranges: done 2026-12-17 (sim 0.26.0).** The Unity render of 0.25.0 showed a cone-shaped main peak, streams in straight parallel lines and the highest peaks on the map edge; Rajendra asked for the fixes. A stream-power dissection now cuts branching valleys into the ranges, ranges stand inland, side streams join the river, relief is 0.18 × width; details in [terrain-generation.md](terrain-generation.md) section 6. 30-year soaks (`soak 30 <seed> 48 365`), people at year 30, 0.26 against 0.25: seed 42: 60 against 43; seed 7: 39 against 45; seed 11: 71 against 41; seed 3: 22 against 27; seed 99: 37 against 56 (229 in total against 212). Every seed settles, 1 to 6 settlements. Seed 3 stays the weak one (one place of 16, 10 starvation deaths over 30 years). Sim 0.26.1 moved seed 42's river off the west edge into the middle of the valley; seeds 42 and 11 then stalled near 30 people (20 starvation deaths each), so 0.26.2 restored the 0.26.0 land.

**Infants sleep: done 2026-12-30 (sim 0.26.3).** Children under three only ever followed a carer, so their fatigue stayed at 1 and they stood outside at night. They now sleep whenever their carer does, under the same roof or beside them in the open, sleep on while someone who is up stays within nursing range, and get up when that person leaves. Children of three to eleven without a home of their own go to that of their parents. Both viewers show very tired people as a slow idle; the model's `tired` clip put a hand behind the head. 20-year soaks (`soak 20 <seed> 48 365`, seeds 42, 7, 11, 3, 99): people at year 20 39, 35, 34, 19, 37 against 36, 33, 42, 17, 31 before (164 in total against 159), births 143 against 140, starvation deaths 15 against 12 (10 of them on seed 3, 6 before).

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
