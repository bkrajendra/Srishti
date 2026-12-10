# Srishti: Emergent Civilization Simulator

**Product specification**  
**Version:** 0.3  
**Status:** Revised specification; headless-first runtime, independent world clock, browser-as-observer model and dual-database support recorded  
**Working title:** Srishti  
**Product type:** Persistent, agent-based civilization simulation with a browser-based live 3D world

---

## 1. Product vision

Srishti is a persistent artificial world that begins with a small group of primitive humans, a handful of animals and a natural environment. The inhabitants have basic survival abilities, needs, emotions, instincts and limited knowledge. They must survive, learn, cooperate, experiment and pass knowledge to future generations.

The world must not begin with a predefined civilization. It starts without houses, villages, farms, schools, temples, factories, universities, kings, governments, money or formal occupations. These things may emerge as the inhabitants discover techniques, develop skills, accumulate resources, organize socially and establish institutions.

The long-term objective is to observe a living world evolve from a primitive settlement into a complex civilization, potentially developing villages, towns, kingdoms, cities, empires, education, science, religion, industry, diplomacy and warfare.

The simulation should be interesting even when no human is directing it. The human user is primarily an observer and optional influencer, not a conventional RTS commander.

### 1.1 Core design principles

> Start with the minimum conditions required for life and survival. Everything else must be discovered, learned, built, socially accepted or institutionally established by the inhabitants.

> **The world exists independently of its viewer.** Srishti runs as a persistent, headless simulation service. The browser is an optional live 3D window into the authoritative world, never the place where the simulation runs.

> **Simulation time is its own clock.** World time advances according to Srishti's configurable clock and speed multiplier, not according to browser frame rate or wall-clock timestamps.

### 1.2 What makes Srishti different

Srishti is not an RTS in which one LLM controls an entire civilization. It is a simulation in which individual entities have their own needs, memories, skills, relationships and goals. Collective behaviour creates social structures and institutions over time.

The simulation engine is authoritative. LLMs can propose intentions and decisions, but cannot directly create resources, change world state, grant knowledge or bypass physical and social constraints.

---

## 2. Product goals

1. Simulate individual lives, including birth, childhood, adulthood, aging, reproduction and death.
2. Simulate basic human needs, instincts, emotions, personality and social relationships.
3. Allow individuals to learn through observation, teaching, experimentation and experience.
4. Allow skills, discoveries and cultural knowledge to spread between individuals and generations.
5. Make professions and social identities emerge from skills, behaviour, reputation and social demand rather than assigning fixed classes.
6. Make settlements, buildings, production chains, markets and institutions emerge when their prerequisites are met.
7. Allow governance and leadership to emerge as population and coordination complexity increase.
8. Simulate animals and ecology as part of the same world, initially using efficient non-LLM behaviour.
9. Provide an optional browser-based live 3D observer that represents the continuously running authoritative world.
10. Keep the world running independently of browser sessions and preserve its state/history across Srishti service restarts.
11. Support replay, inspection and analysis of important events and decisions.

### 2.1 Architecture decisions at a glance

The following choices are the baseline for the first implementation. They are deliberate architecture decisions, not merely options to evaluate later.

| Concern | Decision | Notes |
|---|---|---|
| Authoritative simulation | Rust + Bevy ECS | Persistent, headless-capable fixed-step simulation; independent of browser lifecycle and renderer |
| Runtime mode | Always-on Srishti host service | Continues operating with zero connected browser clients; browser disconnects never pause or reset the world |
| World clock | Custom Srishti simulation clock | Logical tick/time model with configurable speed multiplier, pause/resume and maximum-speed execution |
| Agent cognition framework | Rig for Rust | Used inside a Srishti-owned agent harness; Rig is not the world engine or complete lifecycle scheduler |
| Agent harness | Custom Srishti Agent Runtime | Owns scheduling, context assembly, memory policy, action schemas, retries, budgets and simulation validation |
| Browser application | React + TypeScript + Vite | Optional observer/control UI, dashboards, inspector and user controls |
| Browser 3D engine | Babylon.js | Renders the latest authoritative world state; owns scene, camera, picking, animation and visual interpolation only |
| Backend API | Rust + Axum + Tokio | HTTP control/query APIs and WebSocket state/event streaming |
| Database choices | PostgreSQL **or** SQLite | Both are supported production-capable persistence backends behind the same repository contract; selected at startup |
| Database access | SQLx with backend-specific adapters | Shared repository/domain interfaces with PostgreSQL and SQLite implementations and migrations |
| Semantic memory | Optional capability | Structured retrieval is the baseline; pgvector may accelerate semantic retrieval in PostgreSQL, while SQLite remains fully functional without it |
| Asset pipeline | Blender + glTF/GLB | Reusable 3D assets and animation data |
| Local messaging | Bounded Tokio channels | Keep the first deployment simple; add NATS JetStream only when durable cross-process queues are required |

**Critical boundaries:** The Rust simulation host is the sole authority for world state. Rig-powered agents can return structured action proposals, but only the simulation engine may validate and commit world changes. The browser is an optional observer and control client; it never runs the simulation and is never required for world progression. PostgreSQL and SQLite are alternative supported persistence backends, not separate product editions.

#### Architecture rationale

Srishti is **headless-first and browser-observable**, not browser-hosted. The simulation runs as a persistent background service whether or not a browser is open. Users open a web application only when they want to inspect the current world, watch agents and animals, review history or issue permitted controls. Closing or losing the browser connection has no effect on simulation progression.

The simulation and cognition layers remain in Rust. Rig supplies reusable LLM-agent building blocks; Srishti supplies the civilization-specific scheduler, memory model, agent lifecycle and world-action rules. The browser renderer is Babylon.js, with React managing application UI around a dedicated Babylon scene.

The persistence layer must support either PostgreSQL or SQLite through a common Srishti repository contract. SQLite is the recommended default for local development and a self-contained single-host installation with minimal operational overhead. PostgreSQL is recommended for heavier concurrent database workloads, multiple application processes or deployments that need a dedicated database service. The operator can select either backend, and core world functionality must work on both.

---

## 3. Non-goals for the first prototype

The first prototype will not attempt to implement every possible feature of a mature civilization. The following are explicitly deferred:

- Full-scale human physiology, genetics or realistic medical simulation.
- Detailed individual anatomy, advanced disease simulation or complex pregnancy modelling.
- Fully simulated fluid dynamics, weather physics or geological processes.
- A complete industrial-era or modern-era technology tree.
- Fully autonomous LLM reasoning for every human and animal on every simulation tick.
- Multiplayer, online competitive play or multiple human-controlled factions.
- A mandatory victory condition or a requirement that every world becomes an empire.
- A fixed historical timeline or predefined sequence of inventions.

The architecture must allow these areas to be added without replacing the core simulation model.

---

## 4. World initialization

A new world should be created from a configurable seed and a world-generation configuration.

### 4.1 Initial population

Recommended default for the first scenario:

| Entity | Initial quantity | Notes |
|---|---:|---|
| Human adults | 10 | Configurable; suggested default is 5 male and 5 female adults |
| Animals | 10–20 | A small mix of herbivores and, optionally, one or two predators |
| Settlements | 0 | No village or town exists initially |
| Buildings | 0 | No prebuilt houses or institutions |
| Institutions | 0 | No school, temple, government, market or military |
| Formal leaders | 0 | No king or appointed ruler at world creation |

Population counts, sex distribution, starting ages and species composition must be configurable. The simulation should not assume every world uses the same starting population.

### 4.2 Initial environment

The initial world should contain a bounded region large enough for exploration and resource competition. It may include:

- Grassland and fertile soil.
- Forests and trees.
- Rivers, lakes or other fresh-water sources.
- Edible plants, berries, roots and other gatherable food.
- Stone deposits.
- Clay deposits.
- Wood, branches, fibre and other primitive crafting materials.
- Animal habitats and migration areas.
- Natural obstacles such as hills, cliffs and dense vegetation.

Resources must have quantities, locations, availability rules and, where appropriate, regeneration rates. Some resources should be renewable while others should be finite or locally exhaustible.

### 4.3 Initial knowledge and abilities

Initial humans have a small set of basic physical and survival capabilities. They do not begin with advanced technology or institutional knowledge.

Initial action primitives may include:

- Move, observe, approach and avoid.
- Eat, drink, rest and sleep.
- Gather visible edible resources.
- Carry and store simple objects.
- Perform primitive hunting and defence behaviours.
- Communicate using a basic, initially limited communication model.
- Cooperate on simple tasks when there is a clear shared benefit.
- Manipulate wood, stone, clay and plant materials.
- Experiment with primitive tools and simple shelter construction.

The world may expose primitive operations such as collecting clay, shaping it, drying it, collecting branches and placing structural materials. However, successful recipes and reliable construction techniques should require experience, experimentation or knowledge transfer. The initial population must not automatically know every recipe merely because the simulation supports it.

### 4.4 World generation and randomization

- Every world must have a recorded random seed.
- The same seed and deterministic inputs should reproduce the same non-LLM simulation results as closely as practical.
- Terrain, resource distribution, animal placement and starting human traits should vary between worlds.
- The generator must avoid placing the starting population in an immediately unsurvivable location unless explicitly requested for testing.

---

## 5. Life simulation

Every living entity has a lifecycle. Human and animal lifecycles should share a common foundation but allow species-specific rules.

### 5.1 Human lifecycle

The human lifecycle should include:

1. Birth.
2. Infancy and dependency.
3. Childhood and learning.
4. Adolescence, where configured.
5. Adulthood and independent work.
6. Aging and reduced physical capability.
7. Natural death or death caused by illness, starvation, injury, violence or other simulated causes.

A lifespan is configurable by species and world rules. Death should not happen at an identical fixed age for every individual. Use a configurable lifespan distribution and mortality modifiers such as health, nutrition, injury and living conditions.

### 5.2 Birth and family

- Reproduction should be governed by age, health, compatibility and configurable biological rules.
- Birth creates a new persistent individual identity.
- Parent-child, sibling and other family relationships must be recorded.
- Children require care and have limited capabilities until they mature.
- Caregiving may be provided by parents or other trusted members of the community.
- Children learn from family, peers, teachers and the surrounding culture.

### 5.3 Death and legacy

Death is a permanent event for an individual unless a future world mode explicitly supports revival. The individual must remain present in historical records.

On death, the simulation should handle:

- Removal from active needs and decision scheduling.
- Transfer or loss of carried inventory according to world rules.
- Family and social consequences, including grief and changes in trust or responsibilities.
- Succession of responsibilities where relevant.
- Potential loss of knowledge if the individual was its only holder.
- A historical record containing identity, age, cause of death, relationships and notable contributions.

### 5.4 Health and needs

Initial needs should include:

- Hunger.
- Thirst.
- Rest and sleep.
- Physical safety.
- Shelter and protection from environmental exposure.
- Social contact and belonging.
- Reproductive and caregiving needs, when relevant to lifecycle state.

Needs should change over simulation time and influence behaviour. They must not be treated as simple UI values; they affect survival, mood, priorities and performance.

---

## 6. Personality and emotions

Every human should have a distinct, persistent personality profile. Personality values influence behaviour but do not determine it absolutely.

### 6.1 Initial emotional dimensions

The first implementation should support at least:

- Fear.
- Curiosity.
- Happiness or joy.
- Sadness.
- Anger.
- Affection or attachment.
- Trust or distrust.

Additional dimensions such as courage, empathy, jealousy, ambition, patience and aggression may be introduced later.

### 6.2 Emotional model

- Emotions are dynamic state values, not permanent labels.
- Events, needs, memories and social interactions affect emotional state.
- Emotional state influences action selection, risk tolerance, learning and relationships.
- Emotional intensity should decay or change over time according to configurable rules.
- Personality determines typical response tendencies. For example, a naturally cautious individual may experience stronger fear responses, while a curious individual may be more likely to investigate unfamiliar objects.

### 6.3 Personality generation

Personality traits should be generated at birth or initialized for the starting population using the world seed. Traits may be influenced by genetics or family resemblance in a simplified model, while upbringing and life experience gradually shape behaviour.

---

## 7. Agent model and cognition

An agent is a living entity with state, perception, memory, goals and the ability to act. Not every agent decision requires an LLM call.

### 7.1 Agent state

A human agent should have the following logical state groups:

| State group | Example fields |
|---|---|
| Identity | Agent ID, name, species, sex, parents, birth date, generation |
| Lifecycle | Age, life stage, health, lifespan parameters, alive/deceased status |
| Needs | Hunger, thirst, energy, safety, shelter, social need |
| Emotions | Fear, joy, sadness, anger, curiosity, attachment, trust |
| Personality | Curiosity, courage, empathy, aggression, patience, sociability |
| Skills | Gathering, hunting, crafting, construction, observation, communication |
| Knowledge | Known concepts, recipes, techniques, discoveries and confidence levels |
| Inventory | Carried resources, tools, food and personal objects |
| Memory | Experiences, events, lessons, important people and unresolved intentions |
| Social | Family, friends, enemies, trust, reputation, obligations and affiliations |
| Goals | Current needs, short-term tasks, long-term aspirations and commitments |
| Status | Current action, location, employment or social role labels |

The data model should be versioned. New state dimensions must be addable without invalidating old world saves.

### 7.2 Cognition tiers

Use a hierarchical cognition architecture:

**Tier 0: Instinct and reflex**  
Fast deterministic rules for immediate survival, such as avoiding a predator, responding to danger, seeking water or stopping an unsafe action.

**Tier 1: Routine behaviour**  
Utility-based or rule-based selection for common activities such as gathering, eating, resting, carrying resources and returning to a shelter.

**Tier 2: Deliberative reasoning**  
Selective LLM reasoning for unfamiliar situations, planning, experimentation, negotiation, teaching, conflict resolution and complex social decisions.

**Tier 3: Institutional and strategic reasoning**  
More sophisticated reasoning for community proposals, governance, diplomacy, long-term planning, research priorities and leadership decisions. This tier should be invoked only when such institutions exist.

### 7.3 Agent harness: Srishti Agent Runtime + Rig

Use **Rig** (Rust) as the LLM-agent framework, embedded in a Srishti-owned agent harness. Rig provides composable provider clients and models, agent/tool-calling loops, per-run configuration, hooks, structured output, memory and RAG building blocks, workflows, multi-agent composition, and facilities for tracing or testing model interactions. These capabilities make it a suitable cognition framework for a Rust-native simulation.

Rig must not be treated as the complete Srishti agent architecture. Srishti must own the parts that are specific to a persistent simulated individual and to the authoritative world:

- **Agent scheduler:** decides which agents need deliberative cognition and when; applies priority, cooldown, deadline, concurrency and token/cost budgets.
- **Context builder:** assembles a bounded view of the agent's current needs, perception, skills, knowledge, memories, relationships, goals and available actions.
- **Memory manager:** chooses what to remember, summarize, forget or retrieve. Store durable memories and their provenance in Srishti's data model rather than relying only on an LLM conversation transcript.
- **Decision policy:** selects the appropriate cognition tier and Rig agent configuration for the task.
- **Tool/action boundary:** exposes typed tools for observation, recall, communication, learning, experimentation and action proposals. Tools must not mutate authoritative simulation state directly.
- **Action validator:** validates proposed actions against current world state, knowledge, skills, inventory, permissions, distance, time, energy and other preconditions.
- **Outcome processor:** records accepted/rejected actions and their consequences, then updates skill evidence, memory and event history.
- **Lifecycle and identity:** preserves one persistent agent identity as the individual learns skills and changes occupations or social roles. Role changes must not create replacement LLM agents.
- **Operational controls:** retries, timeouts, cancellation, idempotency, schema versions, model selection, fallback behaviours and per-world resource limits.

The initial implementation should run the simulation host and agent runtime in the same Rust application process, using bounded asynchronous channels between them. Keep the module boundary explicit so cognition workers can be split into separate processes later without changing the simulation domain model.

Rig's agent memory/conversation facilities may be used for short reasoning sessions. Canonical personal memory, learned knowledge, social facts and historical evidence remain owned by Srishti and persisted through the selected database backend (PostgreSQL or SQLite). Use pgvector only as an optional PostgreSQL enhancement when semantic retrieval provides measurable value; structured retrieval by entity, event, tags, time and relevance must work on both backends.

Suggested Rig integration areas to evaluate during implementation:

- Provider and model clients for hosted and local models.
- Agents and `AgentRunner` for tool-calling deliberation.
- Typed tools and structured output for action proposals.
- Hooks for auditing, guardrails, cancellation and run limits.
- Workflows for deterministic multi-step reasoning tasks.
- Multi-agent coordination only for explicit social tasks, not as the default way to simulate every villager.
- Recording, replay and testing facilities for reproducible cognition tests.

Rig APIs evolve. Pin a compatible crate version in the Cargo workspace and validate the exact APIs against that version rather than copying examples from an unpinned `latest` documentation page.

### 7.4 LLM invocation policy

- The simulation must never call an LLM on every render frame or every low-level simulation tick.
- LLM requests are event-triggered, scheduled or initiated when deterministic behaviour cannot adequately resolve a decision.
- LLM work must run asynchronously and must never block the authoritative simulation loop.
- Requests should contain a compact, relevant perception and memory summary rather than the entire world state.
- The model returns a structured proposal using a versioned action schema.
- The simulation validates the proposal against current state, capability, resources, rules and physical constraints.
- Invalid or impossible proposals are rejected or converted into a safe fallback action.
- Every LLM request and result used by the simulation should be traceable for debugging and replay.
- Model/provider, model version, prompt version, token usage, latency and result status should be recorded where practical.

### 7.5 Agent goals

Agents may have goals at different time horizons:

- Immediate: eat, drink, avoid danger, rest.
- Short-term: gather wood, find water, repair shelter, help a child.
- Medium-term: master a skill, build a shelter, establish a food store.
- Long-term: become a skilled craftsperson, teach others, gain social influence, protect family or improve community conditions.

Goals can conflict. The agent's needs, personality, memory, relationships and social context influence how conflicts are resolved.

---

## 8. Learning, skills and knowledge

Learning is a core mechanic, not a cosmetic progression bar.

### 8.1 Skill acquisition

An agent can improve a skill through:

- Practice and repetition.
- Trial and error.
- Observation of another agent.
- Direct instruction or demonstration.
- Collaboration.
- Reading or other knowledge sources if those are discovered later.

Skills should have proficiency levels or continuous proficiency values. Higher proficiency should improve reliability, speed, resource efficiency or quality, but should not make failure impossible.

### 8.2 Knowledge lifecycle

A knowledge item or technique may progress through states such as:

1. Unknown.
2. Observed or hypothesized.
3. Discovered through an experiment or experience.
4. Reproduced successfully.
5. Mastered by one or more individuals.
6. Shared with other individuals.
7. Commonly practiced by a community.
8. Documented or institutionalized, where suitable institutions exist.

These states should be evidence-based. A person should not become a master merely because an LLM says so; the simulation should track successful practice and outcomes.

### 8.3 Example: discovering brick-making

1. An agent notices clay near a water source.
2. The agent collects and manipulates clay.
3. The agent experiments with shaping and drying it.
4. Failed attempts may crack, collapse or remain unsuitable.
5. The agent discovers a repeatable process for producing a usable brick.
6. The knowledge item is recorded with its inputs, steps, conditions and success rate.
7. The agent may teach another person.
8. Other agents practice the technique and develop their own proficiency.
9. The community may eventually develop specialized brick production.

The exact recipe and material requirements are simulation data. The LLM may propose an experiment, but the engine determines the physical result.

### 8.4 Knowledge transmission and loss

- Knowledge can spread through teaching, observation, collaboration and imitation.
- Teaching should require a suitable level of knowledge and a communication opportunity.
- Learners may misunderstand or fail to reproduce a technique.
- Knowledge may be lost if no living individual retains it and it has not been recorded or institutionalized.
- Cultural knowledge may pass across generations through family, community practices and education.
- The simulation should support multiple competing techniques for the same problem.

---

## 9. Emergent roles and professions

Roles must not be assigned as fixed agent classes at birth or world creation.

A role is a social description derived from an individual's skills, behaviour, contribution, reputation, relationships and the needs of the community.

Examples include:

| Emergent role | Possible conditions |
|---|---|
| Gatherer | Repeatedly gathers food or useful natural resources |
| Hunter | Develops hunting skills and regularly hunts animals |
| Farmer | Discovers or learns cultivation and contributes to food production |
| Builder | Demonstrates construction skills and builds or repairs structures |
| Craftsperson | Develops reliable production skills for tools or goods |
| Teacher | Effectively transfers knowledge to other individuals |
| Healer | Develops useful medical knowledge and earns community trust |
| Researcher or scientist | Repeatedly performs experiments and develops new knowledge |
| Guru or philosopher | Develops ideas or practices that influence other individuals |
| Priest | Becomes a recognized custodian or practitioner of an established belief system |
| Soldier | Develops combat skills and participates in organized defence |
| Commander or general | Demonstrates leadership in organized military activity |
| Trader | Regularly negotiates and exchanges goods between individuals or settlements |
| Leader or king | Gains accepted authority through an emergent governance process |

Role labels are descriptive and may be multiple, temporary or change over time. A person may be both a healer and a teacher. A former soldier may become a farmer after injury or retirement.

The engine must distinguish between:

- **Capability:** What an individual can do.
- **Knowledge:** What an individual knows.
- **Behaviour:** What an individual regularly does.
- **Social recognition:** How other individuals identify or trust that individual.
- **Institutional position:** A formally recognized responsibility, if an institution exists.

A person should not automatically become a teacher merely by possessing high knowledge. Teaching behaviour and learner outcomes should contribute to teacher recognition.

---

## 10. Construction, resources and production

### 10.1 Resources

The initial prototype should include at least:

- Water.
- Edible plants or berries.
- Wood and branches.
- Stone.
- Clay.
- Fibre or plant material.
- Basic animal-derived resources where applicable.

Resources should have quantities, quality, location, collection effort and regeneration or depletion rules.

### 10.2 Crafting and construction

Agents should be able to collect, carry, process and combine resources. Construction must require real inputs, appropriate knowledge, available labour and time.

Initial construction outcomes may include:

- Temporary fire or gathering camp, if fire mechanics are included.
- Basic lean-to or shelter.
- Simple storage area.
- Primitive tools.
- Clay objects and basic bricks.
- Simple houses built from available materials.

Later construction may include:

- Durable houses and larger dwellings.
- Workshops and production buildings.
- Farms, irrigation and storage buildings.
- Roads, bridges and transport infrastructure.
- Meeting halls, temples, schools and universities.
- Barracks, defensive structures and administrative buildings.
- Factories and advanced industrial facilities.

Buildings must be world objects with material costs, construction progress, condition, maintenance requirements, capacity and usage rules.

### 10.3 Production chains

Production should evolve from direct gathering to specialized multi-step production. For example:

`clay collection -> clay preparation -> brick production -> construction`

Or:

`seed discovery -> planting -> crop care -> harvesting -> storage -> food preparation`

A production recipe should only become available to an agent or community when the relevant process has been discovered or learned. A building should not magically produce goods without inputs, workers, knowledge and time.

### 10.4 Inventory and storage

- Agents have limited carrying capacity.
- Buildings and storage locations have capacity.
- Items can be transferred, consumed, damaged, spoiled or lost according to rules.
- Ownership and communal storage should be emergent or configurable, not assumed universally.

---

## 11. Animals and ecology

Animals are living simulation entities, not decorative objects.

Initial animal behaviour should be implemented using efficient instinct-driven AI rather than LLM calls.

Animal state may include:

- Species, age, health and lifespan.
- Hunger, thirst and energy.
- Fear and threat response.
- Location, habitat and territory.
- Herd or pack relationships where relevant.
- Reproduction and offspring.
- Food sources and predators.

Initial behaviours may include grazing, foraging, drinking, fleeing, hunting, resting, mating and caring for offspring, according to species.

The world should support basic food-chain interactions. Human hunting and animal predation must affect population and resource availability. Overhunting, habitat loss or environmental changes should be able to reduce animal populations.

Advanced ecology, migration, domestication and animal-human relationships can be added in later phases.

---

## 12. Social relationships and culture

Relationships should develop from repeated interactions and shared experiences.

The first version should track:

- Family and kinship.
- Friendship and attachment.
- Trust and distrust.
- Cooperation and reciprocity.
- Conflict and hostility.
- Reputation and social influence.
- Teaching and learning relationships.

Social state should be asymmetric where appropriate. Agent A may trust Agent B more than Agent B trusts Agent A.

Culture should emerge from shared behaviours, stories, beliefs, rituals, norms, language and knowledge transmission. Do not create a religion or culture automatically as a population milestone. The simulation may provide mechanisms for shared beliefs and rituals, but inhabitants must establish and maintain them.

Language can begin as a limited communication system. A more complex language system may emerge through repeated interaction and shared symbols in a later phase. A fully realistic natural-language evolution system is not required for the initial prototype.

---

## 13. Settlement and civilization emergence

Civilization stages are descriptive indicators of the world's current development. They are not rigid levels that automatically unlock buildings or roles.

### 13.1 Illustrative stages

| Stage | Typical characteristics |
|---|---|
| Primitive existence | Small population, gathering, hunting, simple tools and temporary shelter |
| Settlement | More stable food supply, permanent shelter, storage and basic construction |
| Village | Agriculture, animal domestication, specialization, shared infrastructure and exchange |
| Organized community | Teaching, craft specialization, common practices, dispute resolution and collective decisions |
| Kingdom or polity | Formal governance, leadership, organized defence, laws and territorial administration |
| City or advanced society | Dense settlements, advanced production, research, education, trade and administration |
| Empire or civilization network | Multiple settlements, institutions, diplomacy, large-scale infrastructure and complex specialization |

A world may skip, combine or develop these characteristics in a different order. There is no mandatory historical path.

### 13.2 Milestone conditions

A milestone should be based on measurable world facts, such as:

- Stable food availability.
- Population and demographic stability.
- Permanent structures and shared infrastructure.
- Diversity and reliability of production.
- Number of specialized skills and practitioners.
- Knowledge transmission between generations.
- Coordination and governance mechanisms.
- Trade or exchange networks.
- Institutional continuity.

Milestones are labels for observation and analytics. They must not grant capabilities that agents have not discovered.

### 13.3 Emergent settlements

A settlement should emerge when individuals repeatedly occupy an area, construct durable structures, store resources and coordinate activities. The simulation can identify a settlement from these facts and give it a generated name, but it should not spawn a village building or population out of nothing.

Settlements may grow, move, split, merge, decline or be abandoned.

---

## 14. Governance and leadership

There must be no king, government or formal political hierarchy when the world starts.

As population and social complexity increase, direct coordination may become difficult. Resource disputes, shared infrastructure, defence, collective decisions and settlement management can create pressure for governance.

### 14.1 First leadership emergence

The first governance implementation should support this general sequence:

1. Individuals initially coordinate through direct interaction and informal influence.
2. Population, settlement size or coordination load crosses configurable thresholds.
3. Agents experience recurring coordination problems or identify a need for collective leadership.
4. A governance proposal or leadership discussion emerges.
5. Eligible individuals may become candidates based on reputation, trust, competence, influence and community support.
6. The community conducts a selection or election process using its current social norms.
7. The selected individual receives a recognized leadership responsibility.
8. The title **king** may emerge if the community establishes a monarchy or equivalent institution.

The first prototype may use an election to select the first recognized leader once configurable population and coordination conditions are met. However, the simulation should preserve the distinction between an elected community leader and a hereditary or absolute monarch. Governance forms should be extensible.

### 14.2 Governance evolution

Future governance systems may include:

- Elder or community councils.
- Elected leadership.
- Monarchy and succession.
- Laws and customary rules.
- Dispute resolution and justice.
- Taxation, common stores and public works.
- Local governance across multiple settlements.
- Alliances, diplomacy and federations.

A leader's authority must depend on acceptance, institutions, resources and the community's political structure. The king should not have arbitrary powers simply because an agent has a king label.

---

## 15. Economy and exchange

An economy should emerge from resource production, scarcity, specialization and exchange.

The first prototype may use direct exchange or barter. Currency is a later invention, not an initial system feature.

Economic mechanics may include:

- Personal and shared inventories.
- Production and consumption.
- Resource scarcity and surplus.
- Specialization and labour allocation.
- Barter and negotiated exchange.
- Storage and spoilage.
- Ownership and property norms.
- Markets and prices, if the civilization develops them.
- Public goods and shared construction.

Production and exchange must be constrained by actual quantities and time. No agent or institution can create goods without production inputs.

---

## 16. World clock and simulation loop

Srishti owns a custom logical world clock. The clock is authoritative and advances only when the Srishti runtime processes simulation time. It must not derive world progression from browser frame rate, browser uptime or wall-clock timestamps.

The simulation uses fixed logical steps. A starting design may define one simulation tick as one simulated minute, with the exact tick duration configurable at the world/simulation-version level. A real-time scheduler converts elapsed host time and the configured speed multiplier into a number of logical simulation ticks to execute. This keeps simulation rules stable while allowing the world to run slower or faster relative to real time.

### 16.1 Clock controls and operating modes

The runtime must support:

- **Paused:** no logical simulation ticks are processed; the world state remains unchanged.
- **Normal speed:** process ticks at the configured baseline rate. The baseline mapping between real time and simulation time must be configurable and documented, rather than assumed to be one-to-one.
- **Slow motion:** a fractional multiplier, such as 0.1× or 0.5×, for close observation.
- **Accelerated:** configurable multipliers, for example 2×, 10×, 50× or 100×, subject to host capacity.
- **Maximum speed:** remove real-time pacing and process logical ticks as quickly as the host can safely execute them.
- **Headless:** run any of the above modes without a browser or renderer connected.
- **Single-step/debug:** advance a specified number of logical ticks for testing and inspection.

The speed multiplier is a runtime setting, not a property of the browser. It must be changeable through the backend API and persisted as part of the world's runtime configuration where appropriate.

### 16.2 Fixed-step execution and clock semantics

- Simulation systems operate on a fixed logical timestep. Do not scale or change the timestep itself when the speed multiplier changes; change how quickly the scheduler supplies logical ticks.
- The scheduler may accumulate elapsed host time multiplied by the configured speed factor and process the corresponding number of fixed ticks.
- Maximum-speed mode bypasses real-time pacing but still executes systems in the same documented logical order.
- Wall-clock time may be recorded for operational diagnostics and event audit metadata, but it must not determine agent age, hunger, construction progress, seasons or any other simulated outcome.
- World date/time, birthdays, lifespans, seasons, deadlines and durations are derived from the logical world clock.
- LLM cognition runs asynchronously and does not block the simulation loop. If a result returns after the world has changed, the simulation validates it against the current state; stale proposals may be rejected, re-contextualized or handled through deterministic fallback behaviour.
- At high multipliers, the renderer may skip intermediate visual states and display the latest state. Significant events must remain available through the event history even when they are not individually animated.

### 16.3 Runtime pause, shutdown and recovery

- The Srishti host runs as a long-lived background service or managed container, independently of browser connections.
- Browser connect, disconnect, refresh or crash events must not start, stop, pause, reset or otherwise alter the simulation.
- An intentional pause is a world control operation issued to the backend, not a side effect of closing the viewer.
- On graceful shutdown, the runtime should stop accepting new world commands, finish or cancel in-flight cognition safely, persist a consistent snapshot and flush pending durable records.
- After a process or host restart, the runtime restores the latest compatible snapshot and applies the durable state-change records/results required to recover a consistent state within the configured RPO.
- By default, simulated time does not advance while the Srishti process is stopped. A future configurable catch-up policy may be added, but must never be inferred implicitly from wall-clock downtime.
- If persistence is temporarily unavailable, the runtime must follow an explicit durability policy: stop before losing committed state, or continue only within a configured bounded in-memory window and report degraded durability. It must not silently claim that unsaved progress is durable.

### 16.4 Simulation phases

A logical simulation tick may execute systems in a defined order:

1. Advance the logical world clock.
2. Update environment and resource regeneration/depletion.
3. Update needs, health, lifecycle and emotion values.
4. Update perception and local spatial queries.
5. Run instinct and routine behaviour systems.
6. Select actions and resolve conflicts for shared resources.
7. Execute movement, work, crafting, construction and social actions.
8. Resolve interactions, births, deaths and other world events.
9. Update skills, knowledge, relationships and role recognition.
10. Record important events and schedule any required cognition tasks.
11. Publish internal state changes to the observer/event pipeline at a configurable rate; persistence and browser publication are independent of the logical tick loop.

System ordering must be documented and testable. Parallel execution may be introduced where it does not compromise correctness or reproducibility.

---

## 17. Simulation architecture

The simulation core is the authoritative source of truth. It must run without a graphical client so that worlds can be tested, benchmarked, advanced and replayed in headless mode.

### 17.1 Core architectural rules

- Separate simulation state from presentation state.
- Run the authoritative simulation as a persistent background service; do not host or execute simulation rules in the browser.
- Treat the browser as an optional observer/control client that can attach to and detach from a running world without affecting it.
- Make the custom world clock and speed multiplier independent of wall-clock time and renderer frame rate.
- Use an Entity Component System (ECS) for living entities, resources, buildings and other world objects.
- Use fixed-step simulation and seeded random number generation.
- Represent actions as validated intents or commands.
- Validate every state-changing command in the simulation engine.
- Keep LLM reasoning outside the critical simulation loop.
- Store important events and periodic world snapshots.
- Support headless execution and deterministic scenario tests.
- Keep data definitions and recipes configurable where practical.

### 17.2 Recommended domain boundaries

- **World:** terrain, regions, weather, resources, time and spatial indexing.
- **Life:** species, lifecycle, health, reproduction, birth and death.
- **Agent:** identity, needs, emotions, personality, goals and action selection.
- **Knowledge:** skills, experimentation, discoveries and transmission.
- **Social:** relationships, families, reputation, culture and communication.
- **Construction:** materials, recipes, buildings, work progress and maintenance.
- **Economy:** inventory, production, consumption, exchange and markets.
- **Civilization:** settlement detection, milestones, institutions and governance.
- **Cognition:** prompts, context assembly, LLM task scheduling and result validation.
- **History:** event records, snapshots, replay and historical queries.
- **Runtime operations:** process lifecycle, recovery, clock controls, health checks and durability state.
- **Persistence adapters:** backend-neutral repositories with PostgreSQL and SQLite implementations.

### 17.3 Headless-first runtime and observer boundary

The Srishti runtime must be capable of creating, loading, advancing, pausing, saving and recovering a world without any graphical client. This is the default operating model, not a special test mode. The process should start under a service manager or container orchestrator and continue while no browser is connected.

The browser is a read-mostly observer and optional control surface. It subscribes to an already-running world, receives a current snapshot and subsequent deltas/events, and sends permitted commands such as changing the speed multiplier or pausing the world. It must never own authoritative state, run agent cognition, perform world updates or be required to keep agents alive.

The runtime should expose health and readiness endpoints that distinguish at least: process availability, world loaded/running/paused state, simulation clock state, persistence health and cognition provider availability. An unavailable LLM provider or disconnected browser must not make the world unavailable for routine deterministic simulation.

---

## 18. Recommended technology stack

Srishti is a headless-first civilization simulation with an optional browser-based 3D observer. The stack keeps the always-on authoritative world simulation, LLM cognition and browser rendering as separate responsibilities while using Rust for the backend domain model.

### 18.1 Primary stack decisions

| Layer | Selected technology | Responsibility |
|---|---|---|
| Primary backend language | Rust | Simulation, agent runtime, APIs and domain logic |
| ECS / simulation framework | Bevy ECS 0.20.x | Entity/component storage and scheduled simulation systems; use without Bevy's renderer |
| Simulation host | Rust application using Bevy ECS | Owns the world clock, fixed-step loop, authoritative state and command validation |
| Agent cognition framework | Rig for Rust | Provider/model integration, agent runs, tool calling, hooks, structured output and workflow building blocks |
| Custom agent harness | Srishti Agent Runtime | Cognition scheduling, context assembly, persistent memory policy, budgets, retries, decision policies and action validation boundary |
| Backend async runtime | Tokio | Async tasks, bounded channels, timers, I/O and WebSocket handling |
| Backend API | Axum | HTTP control/query APIs and WebSocket endpoints |
| Browser UI framework | React + TypeScript | Application shell, menus, dashboards, inspectors, settings and history views |
| Frontend build tooling | Vite | Fast development/build pipeline for the browser application |
| Browser 3D engine | Babylon.js | 3D scene, cameras, terrain rendering, meshes, lighting, animation, picking and visual interpolation |
| UI components and styling | shadcn/ui + Tailwind CSS | Accessible application interface, panels and controls |
| Frontend state | Zustand + TanStack Query | Local UI state and server-state/query lifecycle; neither owns authoritative simulation state |
| Live protocol | WebSocket over Axum | Initial snapshots, compact state deltas, event notifications and user controls |
| Physics | Rapier3D, selectively | Optional deterministic or server-side collision/physical interactions where grid and rule-based logic are insufficient |
| Navigation | Rust-side grid, region graph or nav-graph initially | Authoritative path and movement decisions; Babylon navigation features are for visualization or client-side presentation only |
| Persistence choices | PostgreSQL or SQLite | Both are first-class supported backends selected through configuration; identical core world functionality and repository contract |
| Database access | SQLx + Srishti repository adapters | PostgreSQL and SQLite drivers, backend-specific migrations and shared domain-level repository interfaces |
| Vector retrieval | Optional, backend-aware | Structured retrieval works on both; pgvector may accelerate semantic retrieval in PostgreSQL, while SQLite uses structured retrieval unless a separate portable vector service is added |
| Local asynchronous work | Bounded Tokio channels | Cognition requests and service events in the first single-host implementation |
| Distributed messaging | NATS JetStream, optional later | Durable work queues and service decoupling when cognition workers move to separate processes or hosts |
| 3D asset creation | Blender, exported as glTF/GLB | Characters, animals, buildings, props, vegetation and animation assets |
| Asset compression | glTF-compatible compression evaluated as needed | Reduce browser download and memory cost; choose based on actual asset pipeline tests |
| Observability | tracing + OpenTelemetry, Prometheus and Grafana | Simulation timings, ECS workload, cognition latency/cost, API health and world-level metrics |
| Local development | Cargo workspace + pnpm + Docker Compose | Reproducible backend, frontend and database development |
| Future deployment | Containerized services; Kubernetes only when operational scale requires it | Separate world instances and cognition workers where justified |

### 18.2 Why Babylon.js + React for the browser 3D client

Babylon.js is the selected browser 3D engine. It provides a scene graph, cameras, materials, meshes, animation, picking, instancing, level-of-detail, frustum/occlusion optimizations, physics integrations and WebGL/WebGPU rendering paths. These are useful foundations for an explorable world containing terrain, vegetation, structures, humans and animals.

React is responsible for the application interface, not for rendering every simulated entity. The application should mount a dedicated Babylon.js engine and scene inside a React component and manage that engine's lifecycle explicitly. Babylon.js should own the 3D entity representation, render loop, scene graph, animation and visual interpolation. Do not create one React component per villager, animal, tree or resource.

Use WebGL 2 as the baseline browser rendering path. Evaluate WebGPU as an optional accelerated path with capability detection and a tested fallback. Do not require WebGPU for the MVP. Use shared meshes/materials, hardware instances or thin instances, level-of-detail, frustum culling, region streaming and distance-based animation updates from the beginning.

The browser receives authoritative snapshots and deltas from the Rust host. It interpolates between updates for smooth movement but does not determine whether an action succeeds, whether a resource exists, or whether an agent can perform a task.

### 18.3 Why Rust + Bevy ECS for the simulation

The world contains many heterogeneous entities—humans, animals, resources, items, buildings and institutions—with overlapping state and behaviour. Bevy ECS provides component composition, query-driven systems, scheduling and safe parallel execution. The standalone `bevy_ecs` crate can be used without adopting Bevy's renderer, which keeps the authoritative simulation independent of the browser.

Use an explicit fixed-step schedule with documented ordering for needs, perception, decision selection, movement, work, resource resolution, lifecycle, social updates and event production. The simulation must support headless operation, seeded scenarios, test fixtures, accelerated time and replay-oriented event recording.

### 18.4 Why Rig + a custom Srishti Agent Runtime

Rig is the selected Rust LLM framework because it fits the backend language and offers reusable abstractions for providers, models, agents, tool calling, hooks, structured output, workflows and multi-agent tasks. It should be used for deliberative cognition, not for every behavioural update.

Rig does not replace the Srishti-specific harness. Srishti must own agent scheduling, lifecycle, context assembly, long-term memory policy, knowledge state, action schemas, validation, retries, resource budgets and outcome processing. The harness invokes Rig only when the cognition policy decides that an LLM is useful. Deterministic and utility-based behaviours continue to run when the model is unavailable.

Prefer Rig's provider adapters initially. A separate model gateway or provider proxy may be introduced later if central model access control, provider normalization or organization-wide routing becomes a requirement. Do not add a separate Python/FastAPI cognition service to the initial architecture.

### 18.5 Why Axum + Tokio

Axum provides the Rust HTTP and WebSocket boundary, while Tokio runs asynchronous I/O and background work. This keeps the initial backend cohesive: the simulation host, agent harness and API share Rust domain types, while bounded channels separate time-sensitive simulation work from slower cognition requests.

WebSocket traffic should contain versioned snapshots and incremental deltas. The API must support world creation/loading, pause/resume, speed changes, inspection queries and observer controls. Do not stream every internal component or every simulation tick to every connected browser; publish filtered updates at a configurable rate.

### 18.6 Why PostgreSQL or SQLite, with SQLx adapters

PostgreSQL and SQLite are both supported database choices. The user/operator selects the backend through Srishti configuration; the application must not require PostgreSQL for core functionality and must not treat SQLite as a test-only or reduced-feature mode.

**SQLite profile:**
- Intended for local, self-contained, single-host deployments and early standalone installations.
- Uses a file-backed database, transactions and WAL mode where supported and appropriate.
- Keeps operational setup simple and avoids requiring a separate database server.
- The initial architecture should assume one active Srishti simulation host is the primary writer for a given world/database.
- Account for SQLite's single-writer characteristics: batch writes, keep transactions short, avoid holding write locks during LLM calls or simulation work, and monitor busy/locked errors.

**PostgreSQL profile:**
- Intended for deployments with heavier concurrent database access, multiple application processes, multiple worlds sharing a database service, or independent cognition workers.
- Supports stronger concurrent read/write workloads and operational separation of the database from the simulation host.
- May use PostgreSQL-specific capabilities such as JSONB and pgvector behind optional adapters, but core domain behaviour must not depend on them.

**Common persistence contract:**
- Implement a Srishti-owned repository/persistence interface and provide separate PostgreSQL and SQLite adapters using SQLx.
- Select the adapter at startup from configuration, such as `database.backend=sqlite|postgres` and a corresponding connection URL/path.
- The standard host build should include both SQLx SQLite and PostgreSQL drivers so the operator can choose the backend at runtime without rebuilding. If feature-gated binaries are introduced later, document them as separate deployment artifacts rather than silently dropping backend support.
- Keep domain types independent of driver-specific types. Use portable IDs, timestamps/tick values, transaction boundaries and serialization formats.
- Maintain backend-specific migration sets where SQL dialects differ, while keeping the logical schema and migration versions aligned.
- Use JSON serialization in a portable form. PostgreSQL may store suitable payloads as JSONB; SQLite may store the same logical payload as validated JSON text.
- Do not expose database-specific models through public API or WebSocket contracts.
- Run the same repository contract and integration test suite against both backends in CI. A world created with one backend should have an explicit export/import path if cross-backend migration is supported; do not assume raw database files or SQL dumps are interchangeable.

Do not persist every render frame or low-level movement update. Keep active simulation state in memory and persist consistent snapshots plus meaningful events. Use explicit schema versions, migrations and recovery tests for long-lived worlds.

Start with structured memory retrieval using agent ID, time, event type, tags, people, location and relevance. This must work on both backends. pgvector is an optional PostgreSQL enhancement for semantic recall, not a requirement for core memory, learning or civilization behaviour. Embeddings are indexes over canonical memory records, not the source of truth.

### 18.7 Why local channels first and NATS later

The first implementation should use bounded Tokio channels for cognition work and internal asynchronous events. The Rust host remains a long-lived background process whether or not a browser is connected. Add NATS JetStream only when there is a concrete requirement for independent cognition workers, durable cross-process delivery, retry policies or multi-host deployment. Neither Tokio channels nor NATS should be used to publish every movement update; the observer update stream remains a separate WebSocket concern.

### 18.8 Physics, navigation and asset pipeline

Keep authoritative movement and navigation in the Rust simulation. Start with a grid, region graph or navigation graph appropriate to the initial terrain representation. Add Rapier3D only for interactions that genuinely require collision or physical simulation; do not run full rigid-body physics for every routine movement or every distant animal.

Create or source 3D assets in Blender and export them as glTF/GLB. The browser asset pipeline should support shared materials, animation clips, LOD variants and instancing. Asset identifiers in world state should be logical presentation references, never simulation rules.

---

## 19. Runtime topology and lifecycle

The Srishti simulation is a long-running background service. Its lifecycle is managed independently of the browser application. The first deployment may keep the simulation host, agent runtime and API in one Rust process, but the process must be able to run continuously with no connected visualization client.

### 19.1 Headless-first topology

```text
+-------------------------------------------------------------------+
|                    Optional browser observer                      |
|                                                                   |
|  React + TypeScript + Vite                                        |
|  - dashboards / inspector / history / controls                    |
|  - Babylon.js scene and 3D representation                           |
|  - camera, picking, animation and visual interpolation             |
+-------------------------------+-----------------------------------+
                                |
                   HTTP + WebSocket (optional)
                                |
+-------------------------------v-----------------------------------+
|                 Always-on Srishti Rust host                        |
|                 managed service / container                        |
|                                                                   |
|  Axum API + Tokio                                                  |
|                                                                   |
|  +---------------------------+    +-----------------------------+  |
|  | Bevy ECS simulation host  |<-->| Srishti Agent Runtime       |  |
|  | - custom world clock      |    | - scheduler/context builder|  |
|  | - fixed logical ticks     |    | - memory and decision policy| |
|  | - authoritative state     |    | - Rig agents and tools      |  |
|  | - life/world/economy      |    | - returns action proposals |  |
|  | - validates all actions  |    | - async; never blocks ticks | |
|  +---------------------------+    +-----------------------------+  |
|              |                             |                      |
|              +------ bounded Tokio channels +                      |
|              |                                                    |
|       observer snapshot / event publisher                         |
+-------------------------------+-----------------------------------+
                                |
                     Srishti persistence adapter
                         SQLx repository layer
                                |
             +------------------+-------------------+
             |                                      |
+------------v-------------+          +-------------v------------+
| SQLite                   |          | PostgreSQL                |
| - file-backed profile    |          | - server-backed profile   |
| - WAL where appropriate  |          | - concurrent workloads    |
+--------------------------+          +---------------------------+

Optional later: NATS JetStream for durable, cross-process cognition work.
Optional later: independent cognition workers or multiple world hosts.
```

### 19.2 Runtime lifecycle rules

- Starting Srishti starts or restores the world runtime; it must not require a browser session.
- The browser may connect after the world has already been running and must receive the current world snapshot before applying subsequent deltas.
- Closing, refreshing, losing network connectivity or crashing the browser must not affect simulation state or clock progression.
- Multiple browser observers may connect to the same world without creating duplicate simulation instances.
- Only one active simulation host may own and advance a given world at a time. Use an explicit world ownership lock or lease to prevent accidental duplicate runtimes after deployment failures or manual restarts.
- Only an authenticated backend control command may pause, resume, change speed or stop a world. A viewer disconnect is never such a command.
- The runtime must expose process health, world status, clock status, persistence health and cognition provider status separately.
- The service manager/container platform should restart a failed host process according to deployment policy. On restart, recover from the latest valid snapshot and subsequent durable records.
- Provide a headless administration interface, such as commands in the Srishti host CLI and/or authenticated administrative API, to create/load worlds, inspect status, pause/resume, change speed, trigger snapshots and perform backup/restore operations without opening the browser.
- By default, simulated time is paused during host downtime. Optional catch-up behaviour is a separate future policy and must be explicitly configured.

### 19.3 Authority and data flow

The Bevy ECS simulation host is the sole authority permitted to commit world changes. The Srishti Agent Runtime creates context and invokes Rig for selected deliberative tasks; it returns typed proposals, not direct mutations. Axum exposes versioned HTTP and WebSocket interfaces. Babylon.js renders the current world state and sends permitted observer/control commands. The persistence adapter writes to the configured PostgreSQL or SQLite database.

The initial deployment should be able to run a single world locally with one background backend process and either SQLite or PostgreSQL. It must continue making progress with zero browser clients. Opening a browser attaches to the already-running world; it does not create a separate simulation copy.

---

## 20. Live browser-based 3D application requirements

The browser application is an optional observer and control client for a simulation that is already running on the Srishti backend. It must run in a modern desktop browser and present a live 3D representation of the authoritative world. It does not start, host, advance or own the simulation. The world must continue when no browser is connected.

### 20.1 Browser application structure

- Use React + TypeScript + Vite for the application shell and development/build pipeline.
- Use Babylon.js directly for the 3D engine and scene. Integrate it through a managed React component or hook that creates and disposes the Babylon engine, scene, observers and input handlers correctly.
- Use shadcn/ui and Tailwind CSS for panels, menus, controls and dashboards.
- Use Zustand for local UI state such as selected entity, open panels, camera mode and display preferences.
- Use TanStack Query for HTTP-backed server data such as agent detail, event history and world configuration.
- Do not put every 3D entity into React state or create one React component per simulated entity.
- Keep Babylon scene state and high-frequency transforms inside Babylon.js; keep application interface state in React.
- The browser bundle must contain presentation and control logic only. It must not contain a second copy of authoritative simulation rules, agent cognition or world-time advancement logic.

### 20.2 Camera and navigation

- Top-down or isometric camera as the initial default.
- Rotate, pan and zoom with mouse and supported touch/trackpad gestures.
- Select an individual, animal, building or resource through Babylon picking.
- Follow a selected agent or camera target.
- Jump to a settlement, region or important historical event.
- Toggle map, resource, population, territory and settlement overlays.
- Support a minimap or overview map when the world size warrants it.

### 20.3 Agent inspection panel

Selecting an individual should show:

- Name and unique ID.
- Age, generation and lifecycle stage.
- Health and current needs.
- Current emotional state.
- Personality summary.
- Skills and proficiency.
- Known discoveries and recipes.
- Family and important relationships.
- Current task and short-term goals.
- Social reputation and emergent roles.
- Important personal history.
- Recent decision summary and the reason an action proposal was accepted or rejected, when available.

### 20.4 World information

The interface should display:

- Current simulation date and time.
- Population by age and lifecycle stage.
- Births and deaths.
- Human and animal populations.
- Available food and water.
- Resource quantities and depletion.
- Buildings and construction progress.
- Knowledge and technology discoveries.
- Settlement size and development indicators.
- Important social, economic and governance events.

### 20.5 Time and observer controls

The controls below send commands to the already-running backend. They do not run a local simulation or derive world time from the browser clock.

- Pause and resume.
- Normal speed.
- Configurable fast-forward levels.
- Step one simulation tick for debugging.
- Optional advance-to-next-day or next-event controls.
- Create/load world and save/restore controls.
- Controls must be sent to the backend; the browser must not locally advance the authoritative world clock.
- Show connection status separately from world status. A disconnected viewer must not imply that the world has stopped.
- On connection or reconnection, request a current snapshot and resume from its sequence/revision before applying subsequent deltas.
- If the viewer cannot keep up with accelerated simulation, it may skip obsolete intermediate visual frames and render the newest state; significant events remain available through history.

### 20.6 Visual style and assets

The initial visual direction should be readable, warm and grounded rather than photorealistic. Clarity is more important than expensive assets. Use stylized but recognizable people, animals, vegetation, terrain and primitive structures. Use Blender-created or licensed assets exported as glTF/GLB. The rendering pipeline must allow visual quality to improve without modifying simulation rules.

### 20.7 Rendering and performance requirements

- Use WebGL 2 as the baseline rendering path. WebGPU may be enabled after feature detection and testing, with a WebGL 2 fallback.
- Renderer frame rate must be independent of simulation tick rate.
- Interpolate between authoritative state updates for smooth movement and animation.
- Use Babylon hardware instances or thin instances for repeated vegetation, resources and similar props.
- Use level-of-detail, frustum culling, occlusion strategies and region-based asset streaming where useful.
- Update distant or off-screen animation less frequently where visual quality permits.
- Reuse meshes, skeletons and materials where possible; avoid unique material and scene-object creation for every repeated asset.
- Do not send every entity's full state at every update. Use visible-region/interest filtering and compact, versioned deltas.
- Detailed agent panels and history should be loaded on demand.
- Profile entity count, draw calls, GPU memory, asset load time, WebSocket payload size and frame time. Establish measurable browser performance budgets during the prototype.

---

## 21. Persistence, history and replay

Srishti worlds are persistent. A world must survive browser restarts, observer disconnections and Srishti service restarts. The simulation continues while the service is running even when no observer is connected. The configured database backend may be PostgreSQL or SQLite.

### 21.1 Persistence model

Store:

- World configuration and random seed.
- World clock, current simulation tick, selected speed multiplier and paused/running state.
- Agent and animal identities.
- Long-lived entity state.
- Buildings, resources and inventories.
- Knowledge and social structures.
- Important events.
- Periodic world snapshots.
- Model and prompt metadata for decisions that affected the world.

### 21.2 Database backend requirements

Both PostgreSQL and SQLite must support the complete core persistence contract:

- Create and load worlds.
- Persist and restore world configuration, seed, logical clock and runtime settings.
- Persist agent/animal identity and lifecycle state.
- Persist inventories, resources, buildings, relationships, knowledge and role evidence.
- Persist significant events and periodic snapshots.
- Recover the world after a graceful or unexpected process restart.
- Execute repository and migration contract tests.

Backend selection is made through startup configuration and must be visible in diagnostics. Example configuration:

```toml
[database]
backend = "sqlite" # or "postgres"
url = "sqlite://./data/srishti.db?mode=rwc" # PostgreSQL connection URL when backend = "postgres"
max_connections = 5
```

The configuration parser may use separate fields for SQLite path and PostgreSQL URL if that is clearer. Secrets for PostgreSQL must be supplied through secure environment or secret management, not committed configuration files.

SQLite deployments should enable WAL mode where suitable, configure a busy timeout, keep transactions short and create tested backups. PostgreSQL deployments should use connection pooling, health checks and normal database backup/restore procedures. The simulation must not hold a database transaction open while waiting for an LLM response.

The same persistence contract tests must run against both database implementations. Core simulation features must not rely on JSONB, pgvector, PostgreSQL stored procedures or other PostgreSQL-only functionality. Backend-specific optimizations must have a portable fallback or remain optional.

### 21.3 Event history

Important world events should be stored as append-only records. Examples:

- Agent born or died.
- Resource or technology discovery.
- First successful construction of a building type.
- First teaching relationship.
- Settlement formation or abandonment.
- Major conflict or alliance.
- Governance proposal or election.
- New institution established.
- Significant environmental event.

Low-level events such as every step an agent takes should not be stored permanently by default.

### 21.4 Snapshots, durability and replay

- Save periodic, internally consistent snapshots of the authoritative world state.
- Persist the domain events or state changes required to recover consequential updates made after the latest snapshot. Do not rely only on high-level history events to reconstruct mutable world state.
- Define a configurable checkpoint interval and recovery point objective (RPO). The expected maximum amount of uncheckpointed progress that can be lost after an abrupt failure must be documented for each deployment profile.
- Restore by loading the latest valid snapshot and applying the required durable state-change records after that snapshot.
- Record external LLM results that affect the world so recovery/replay does not unexpectedly invoke a model again.
- Keep browser animation and transient visual interpolation out of the authoritative persistence log.
- Distinguish deterministic replay from approximate replay when non-deterministic model outputs or parallel floating-point operations are involved.
- Test crash recovery for both PostgreSQL and SQLite, including interruption during a write/checkpoint operation.

### 21.5 Civilization history viewer

The application should eventually provide a chronological history showing:

- Founding population and descendants.
- Discoverers and inventors.
- Key techniques and knowledge transfers.
- Settlement and building milestones.
- Important relationships and conflicts.
- Emergence of teachers, healers, priests, leaders and other roles.
- Governance changes and leadership succession.
- Growth, decline, collapse and recovery.

---

## 22. Interfaces and command validation

The first version should expose small, versioned interfaces between the always-on Rust simulation host, optional browser observers and the Srishti Agent Runtime. The browser protocol is a view/control protocol; it is not a simulation execution protocol.

### 22.1 Browser client to simulation host

Commands may include:

- Attach to an already-running world or request world creation/loading through the backend administration API.
- Pause or resume the simulation.
- Change simulation speed.
- Select or inspect an entity.
- Request a detailed agent or building record.
- Request a world snapshot or visible-region update.
- Subscribe or unsubscribe from a running world without changing its lifecycle.
- Resume an observer stream from a known event sequence/revision when available.
- Request detailed agent, building, resource or event data.
- Send an optional observer intervention, if enabled.

### 22.2 Simulation host to browser client

Messages may include:

- Initial world snapshot.
- Entity spawn and removal.
- Entity position and animation state deltas.
- Resource and building changes.
- Population and world clock updates.
- Important event notifications.
- Simulation status and errors.
- Current world clock, speed multiplier, paused/running status and persistence/degraded-durability status.

### 22.3 Simulation host and Srishti Agent Runtime

A cognition task passed to the Agent Runtime should contain:

- Request ID, world ID and agent ID.
- Agent state version and simulation tick at context creation.
- Relevant needs, personality, skills and current goals.
- Bounded perception of nearby entities, resources and events.
- Relevant personal memories, knowledge and relationships.
- Available typed tools/actions and their constraints.
- Decision objective, deadline, token/cost budget and fallback policy.
- Prompt, action-schema and harness version identifiers.

The Rig-powered decision should return a typed proposal containing:

- Request ID and agent ID.
- Proposed intent or short plan using the versioned action schema.
- Required target, location or resource identifiers.
- Required knowledge/skill assumptions.
- Preconditions and expected effects where applicable.
- A concise explanation suitable for logs and inspection; do not require private chain-of-thought.
- Confidence or uncertainty only when the selected model/schema supports it.
- Optional knowledge, teaching or experiment proposal for engine validation.

The simulation host re-checks the proposal against the current world state because the world may have changed while the LLM was responding. It then accepts, modifies or rejects the proposal. A stale or invalid proposal must not mutate state. The accepted result and relevant model metadata are recorded for audit and replay.

Rig tool callbacks must not bypass this boundary. A tool may observe, retrieve memory, communicate a message or submit an action proposal, but world mutations remain commands validated and committed by the simulation host.

### 22.4 Protocol rules

- Every message must have a schema version.
- Every state-changing command must be validated by the simulation host.
- Commands should be idempotent where practical.
- Include world ID, entity ID and correlation ID in relevant messages.
- Do not expose internal database models directly as public protocol contracts.
- Start with JSON for development and debugging. Introduce a compact binary protocol only after profiling demonstrates a need.

---

## 23. Human observer and intervention model

The user should be able to observe the civilization without having to control every agent.

Possible observer functions:

- Inspect agents, animals, buildings and settlements.
- View personal and civilization history.
- Observe an agent's current goals and recent decision summary.
- Pause, resume or accelerate time.
- View discoveries and social developments as they happen.
- Optionally introduce limited interventions, such as adding a natural event or making a resource available.

Interventions must be clearly recorded in world history. A world mode may disable interventions to preserve a fully autonomous experiment.

An optional future mode may let the human play a deity-like role, but this should not be a requirement for the first prototype.

---

## 24. Non-functional requirements

### 24.1 Scalability

The initial target is a small population of approximately 10 humans and 10–20 animals. The architecture should be designed to scale toward hundreds and eventually around 1,000 or more simulated entities, subject to profiling.

This does not mean that 1,000 agents should all call an LLM continuously. Routine activity must remain primarily deterministic and inexpensive. Deliberative reasoning should be scheduled selectively.

### 24.2 Reliability

- The simulation must continue if the LLM provider is unavailable.
- Failed, delayed or malformed LLM responses must not corrupt world state.
- The simulation should use deterministic fallback policies for routine actions.
- Persistence failures must be surfaced and handled explicitly.
- A saved world must be restorable after a process restart.
- Browser disconnection, browser refresh and zero connected viewers must never interrupt or reset the simulation.
- The runtime must report whether world progress is durably persisted or temporarily running in a degraded in-memory mode.
- Both PostgreSQL and SQLite deployments must pass the same persistence contract and recovery tests.

### 24.3 Reproducibility

- Seed all controllable random systems.
- Record simulation version, world configuration and relevant model versions.
- Record external decisions that affect state.
- Provide deterministic tests for core rules.
- Clearly identify which behaviours are not bit-for-bit reproducible.

### 24.4 Security

- Keep LLM provider credentials on the server side.
- Never include secrets in prompts, event logs or client messages.
- Validate all client commands and LLM proposals.
- Apply resource and concurrency limits to model requests.
- Treat model output as untrusted data.

### 24.5 Observability

Measure at least:

- Simulation tick duration and missed deadlines.
- Entity counts by component or species.
- CPU and memory usage.
- Pathfinding workload and queue depth.
- Cognition task queue depth, latency, failures and retries.
- LLM token use and estimated cost.
- Persistence latency and snapshot duration, tagged by selected backend (PostgreSQL or SQLite).
- World clock rate, configured speed multiplier, logical ticks processed per second and scheduler backlog.
- Browser observer count and disconnect/reconnect/resynchronization frequency.
- WebSocket client count and update throughput.

---

## 25. MVP definition

The first milestone is not to create a complete kingdom. It is to prove that a small population can survive, learn, cooperate and form a settlement without a developer assigning fixed roles or manually directing every action.

### 25.1 MVP scenario

Create one valley containing:

- 10 human adults, with configurable sex and age distribution.
- 10–20 animals from a small set of species.
- Water, plants, wood, stone and clay.
- A day/night cycle.
- Basic resource regeneration and depletion.
- A limited world area with walkable terrain.

### 25.2 MVP human behaviours

- Move and perceive nearby entities/resources.
- Gather edible resources and drink water.
- Hunt or avoid animals according to capability and risk.
- Rest and sleep.
- Carry and store items.
- Communicate and form basic relationships.
- Cooperate on simple tasks.
- Experiment with primitive materials.
- Produce simple tools, clay objects or bricks through learned procedures.
- Construct temporary shelters and basic houses.
- Reproduce and care for children, using simplified rules.
- Age, become ill or injured in a limited model, and die.

### 25.3 MVP learning behaviours

- Improve skills through practice.
- Observe another agent's actions.
- Teach and learn a simple technique.
- Discover at least one repeatable crafting or construction process.
- Record discoveries and knowledge holders.
- Demonstrate that knowledge can spread to another individual.
- Route at least one unfamiliar or socially complex decision through the Srishti Agent Runtime using Rig, with a structured proposal validated by the simulation host.

### 25.4 MVP social behaviours

- Create family and friendship relationships.
- Track trust and reputation.
- Show distinct personality and emotional responses.
- Recognize emerging behavioural roles such as skilled hunter, builder or teacher.
- Ensure role recognition is derived from behaviour and evidence, not assigned manually.

### 25.5 MVP browser 3D client

- Render terrain, vegetation, water, resources, humans and animals in a browser using Babylon.js.
- Show basic movement and action animations.
- Support camera pan, rotate and zoom.
- Implement a React inspector/dashboard alongside the Babylon.js canvas without using React to render individual world entities.
- Connect to an already-running backend world; do not start or own simulation execution in the browser.
- Verify the 3D scene is a visualization of backend state, not an independent local simulation.
- Select and inspect an agent.
- Display population, needs, resources and simulation time.
- Pause, resume and adjust the backend-owned world clock speed multiplier.
- Disconnect and reconnect the browser while the simulation continues uninterrupted.
- Show notifications for birth, death, discovery and construction events.

### 25.6 MVP persistence

- Support both SQLite and PostgreSQL as selectable database backends.
- Run the same persistence contract tests against both backends.
- Save a world and restore it after Srishti host process restart.
- Persist agent identities, age, relationships, skills, knowledge, inventory and location.
- Persist resource state, buildings, world clock and important events.
- Preserve the random seed, simulation version, logical world clock and configured time multiplier.
- Verify that the selected database backend is reported and that switching the configured backend does not silently open or overwrite another database.

---

## 26. Acceptance criteria for the first milestone

The MVP is successful when all of the following can be demonstrated in a repeatable test world:

1. The world starts without houses, farms, schools, temples, markets, institutions or leaders.
2. Humans independently respond to hunger, thirst, fatigue and threats.
3. Humans can find and collect food and water from the environment.
4. Humans can manipulate basic materials and complete at least one simple construction task.
5. At least one agent can discover or learn a repeatable crafting or construction technique.
6. Another agent can learn that technique through observation or teaching.
7. Agents develop measurable differences in skill and social relationships.
8. A child can be born, mature according to simplified lifecycle rules and eventually become an independent agent.
9. Agents can die, and death affects family, work and knowledge continuity.
10. Animals exhibit species-appropriate basic behaviour and affect the environment.
11. The Babylon.js browser client displays live state without becoming the authority for simulation rules.
12. The browser renderer runs at a frame rate independent of the authoritative simulation tick rate.
13. The simulation can run headlessly without a browser or Babylon.js.
14. A Rig-powered cognition task returns a structured action proposal that is validated by the simulation host before execution.
15. LLM/provider interruption does not stop basic survival simulation.
16. The world can be saved, restarted and restored.
17. Important discoveries, births, deaths and constructions appear in the historical event log.
18. The Srishti host advances a world with no browser connected; opening a browser later shows the existing world rather than creating a new simulation.
19. Closing, refreshing or disconnecting the browser does not pause, reset or slow the authoritative simulation.
20. The world clock supports pause, baseline speed, fractional speed, configurable accelerated multipliers and maximum-speed headless execution independently of browser FPS.
21. The runtime restores a consistent world after a process restart, with simulated time paused during downtime by default.
22. The same MVP world can be created, advanced, saved and restored using SQLite and PostgreSQL, with the same core behaviour and persistence contract tests passing on both.

---

## 27. Development roadmap

### Phase 0: Simulation foundation

- Create a Rust Cargo workspace and domain model.
- Implement the Bevy ECS world and fixed-step schedule.
- Create the Axum/Tokio long-running background host and versioned API skeleton.
- Implement the headless runtime lifecycle, health endpoints and observer-independent startup.
- Implement the custom fixed-step world clock, configurable speed multiplier and maximum-speed mode.
- Add a SQLx persistence interface with working SQLite and PostgreSQL adapters and parallel migration/test suites.
- Create the React + TypeScript + Vite application and Babylon.js scene bootstrap.
- Implement world clock, seeded randomness and fixed-step loop.
- Implement basic terrain, resources and spatial queries.
- Implement ECS entities for humans, animals, resources and buildings.
- Add headless scenario runner and deterministic tests.

**Exit condition:** A headless world with moving entities and changing resource state runs for many simulated days without state corruption; it continues with no browser connected; clock controls work; and save/restore contract tests pass on both SQLite and PostgreSQL.

### Phase 1: Survival and lifecycle

- Implement needs, health, energy and basic emotions.
- Implement gather, drink, rest, sleep and simple hunting.
- Implement animal instincts and basic ecology.
- Implement birth, childhood, aging and death with simplified rules.
- Implement family relationships and inventory.

**Exit condition:** A small population can survive for a period, reproduce where conditions allow, and experience births and deaths.

### Phase 2: Crafting, learning and construction

- Implement skills and proficiency.
- Implement experimentation and recipe validation.
- Implement clay processing, basic tools, bricks and simple shelters.
- Implement construction work progress and material consumption.
- Implement observation, teaching and knowledge transfer.

**Exit condition:** Agents can discover, reproduce and teach at least one useful technique and construct a basic building from real resources.

### Phase 3: Social behaviour and emergent roles

- Implement trust, friendship, conflict and reputation.
- Implement goal selection and simple collaboration.
- Derive role labels from behaviour and skill evidence.
- Implement personal and community memory summaries.
- Add the Srishti Agent Runtime using Rig for unfamiliar or socially complex decisions.
- Implement typed tools, structured action proposals, hooks/observability and authoritative proposal validation.

**Exit condition:** Agents show persistent relationships, different specializations and evidence-based social recognition.

### Phase 4: Settlement and governance

- Detect emergent settlements.
- Add shared storage, production areas and expanded housing.
- Add population/coordination pressure and collective decision mechanisms.
- Implement first leadership proposal and election.
- Add governance history and recognized authority.

**Exit condition:** A settlement can form organically and, when configured conditions are met, its inhabitants can establish a recognized leadership structure.

### Phase 5: Civilization systems

- Expand agriculture, domestication and production chains.
- Add teaching institutions, beliefs, rituals and governance variants.
- Add trade, markets and resource specialization.
- Add multiple settlements, diplomacy and organized defence.
- Add advanced research and industrial capabilities.

**Exit condition:** The simulation supports several interacting settlements and persistent institutions.

### Phase 6: Scale and richer visualization

- Profile and optimize hundreds of entities.
- Add Babylon.js LOD, instancing, culling, asset streaming and world-region loading.
- Introduce NATS JetStream and independent cognition workers if needed.
- Add history timeline, replay viewer and analytics dashboard.
- Evaluate larger populations and longer world durations.

---

## 28. Suggested repository structure

```text
srishti/
├── README.md
├── spec.md
├── Cargo.toml
├── crates/
│   ├── srishti-domain/          # Shared domain types and versioned schemas
│   ├── srishti-simulation/      # Bevy ECS world, schedules and authoritative rules
│   ├── srishti-world/           # Terrain, regions, climate, resources and spatial queries
│   ├── srishti-life/            # Human/animal lifecycle, health and reproduction
│   ├── srishti-agents/          # Needs, emotions, goals, perception and deterministic behaviour
│   ├── srishti-knowledge/       # Skills, experiments, discoveries and teaching
│   ├── srishti-social/          # Relationships, families, culture and communication
│   ├── srishti-construction/    # Crafting, buildings, work and maintenance
│   ├── srishti-economy/         # Inventory, production, consumption and exchange
│   ├── srishti-civilization/    # Settlements, institutions and governance
│   ├── srishti-agent-runtime/   # Custom harness built around Rig
│   ├── srishti-memory/          # Canonical memory model and retrieval policies
│   ├── srishti-navigation/      # Authoritative pathfinding and movement planning
│   ├── srishti-history/         # Events, snapshots and replay
│   ├── srishti-protocol/        # WebSocket/API DTOs and schema versions
│   ├── srishti-persistence/     # Repository interfaces and backend selection
│   ├── srishti-persistence-sqlite/   # SQLx SQLite adapter and migrations
│   └── srishti-persistence-postgres/ # SQLx PostgreSQL adapter and migrations
├── apps/
│   └── web/                    # React + TypeScript + Vite + Babylon.js
│       ├── src/app/            # React application shell and routes
│       ├── src/ui/             # shadcn/ui panels, inspector and dashboards
│       ├── src/world3d/        # Babylon engine, scene, cameras and entity views
│       ├── src/net/            # HTTP/WebSocket client and delta handling
│       └── src/state/          # Zustand and TanStack Query integration
├── services/
│   └── srishti-host/           # Axum/Tokio host; composes simulation and runtime
├── assets/
│   ├── characters/
│   ├── animals/
│   ├── environment/
│   ├── buildings/
│   ├── materials/
│   └── audio/
├── infra/
│   ├── compose/
│   ├── database/
│   │   ├── sqlite/              # SQLite defaults, backup and maintenance scripts
│   │   └── postgres/            # PostgreSQL setup, backup and maintenance scripts
│   └── observability/
├── docs/
│   ├── architecture.md
│   ├── simulation-model.md
│   ├── agent-cognition.md
│   ├── agent-harness.md
│   ├── world-schema.md
│   ├── protocols.md
│   ├── asset-pipeline.md
│   ├── decisions/
│   └── scenarios/
└── tests/
    ├── unit/
    ├── integration/
    ├── cognition-fixtures/
    ├── scenarios/
    └── replay-fixtures/
```

This is a logical target structure, not a requirement to create every crate or service immediately. Start with a small set of cohesive crates and split modules when boundaries are stable. The initial host may compose the simulation, agent runtime and API in one executable while preserving their crate-level interfaces.

---

## 29. Key engineering risks and mitigations

| Risk | Mitigation |
|---|---|
| LLM latency stalls simulation | Run cognition asynchronously; deterministic fallback behaviours continue the world |
| LLM proposes impossible actions | Structured action schema plus authoritative validation in Rust |
| Excessive LLM cost | Use deterministic behaviour for routine decisions and invoke LLMs selectively |
| Agents repeatedly forget knowledge | Persistent skill evidence, knowledge transfer, records and institutional memory |
| World evolves too quickly or slowly | Configurable time scale, need rates and lifecycle parameters; scenario testing |
| Simulation becomes deterministic and predictable | Personality, incomplete information, multiple strategies and controlled randomness |
| Simulation becomes chaotic or incoherent | Explicit needs, resource constraints, action preconditions and social rules |
| Population growth overwhelms CPU | Spatial partitioning, tiered cognition, batched systems and profiling |
| Browser 3D view overwhelms GPU | Babylon.js hardware/thin instancing, LOD, culling, region streaming and reduced distant animation updates |
| Browser and simulation state diverge | Backend remains authoritative; browser renders versioned snapshots/deltas and never commits simulation rules |
| Simulation accidentally depends on browser lifecycle | Run the world host as an independently managed background service; test with zero browser clients and repeated observer disconnects |
| SQLite write contention or database lock errors | Keep one primary world writer, use WAL/busy timeout, batch writes and short transactions; monitor contention; recommend PostgreSQL for heavier concurrent workloads |
| PostgreSQL-only SQL leaks into core persistence | Use repository adapters and backend-specific migrations; run the same contract suite against both databases; keep PostgreSQL-only features optional |
| Restart loses world progress | Periodic consistent snapshots, durable important events, recovery tests and an explicit persistence-degraded policy |
| LLM calls overload the simulation | Srishti scheduler enforces concurrency, timeout, cooldown and per-world token/cost budgets; routine behaviour remains deterministic |
| Agent memory becomes unbounded | Memory salience, summarization, retention policies and structured retrieval; embeddings are optional indexes |
| Save format changes break old worlds | Versioned schemas and explicit migration tooling |
| LLM behaviour is hard to reproduce | Record prompts, outputs, model versions and accepted actions; replay recorded results |
| Institutions appear without prerequisites | Model institutions as stateful entities requiring knowledge, resources, social acceptance and maintenance |

---

## 30. Open design decisions

These decisions should be resolved through prototype experiments rather than prematurely fixed in the architecture:

1. **World geometry:** tile/grid-based terrain, heightmap terrain or a hybrid. Start with a grid/region abstraction that can be rendered as a 3D landscape.
2. **Population scale:** measure CPU and cognition costs at 10, 50, 100 and 500 entities before committing to a 1,000-agent target.
3. **Baseline clock mapping:** choose and document the default mapping between one real-time second and simulated world time; keep it configurable per world/runtime.
4. **Catch-up after downtime:** default to no simulated-time catch-up after host downtime. Evaluate an explicit optional catch-up policy only after world persistence and recovery are stable.
5. **Language evolution:** begin with a basic communication model and decide later whether language itself should evolve.
6. **Inheritance:** begin with simplified family resemblance and learned cultural inheritance; add genetics only if it materially improves the simulation.
7. **Religion and philosophy:** provide mechanisms for shared beliefs, rituals and influence without scripting a specific religion.
8. **Governance:** support a first elected leader, then allow different political systems to emerge or be adopted.
9. **Human intervention:** determine which optional world interventions are allowed and how they are recorded.
10. **Browser rendering profile:** Babylon.js is selected. Decide the minimum browser/GPU baseline and validate WebGL 2 fallback and WebGPU benefit through profiling.
11. **Rig integration details:** validate exact crate APIs and decide which harness features should wrap Rig versus remain independent domain code.
12. **LLM models:** benchmark local and hosted models on representative tasks such as planning, teaching, negotiation and experimentation before selecting defaults.
13. **Cognition worker deployment:** start in-process with Tokio channels; move to separate workers and NATS only when profiling or reliability requirements justify it.
14. **Cross-backend migration tooling:** decide whether worlds need direct export/import between PostgreSQL and SQLite in the first release or whether migration can initially be an explicit future capability. Both backends must independently support complete core world lifecycle and persistence.

---

## 31. Definition of success

Srishti succeeds when the runtime can create and continuously operate a world with a small group of primitive inhabitants without requiring a browser, and an observer can connect at any time to watch the inhabitants—without manually assigning professions or constructing institutions:

- Secure food and water.
- Discover and improve useful techniques.
- Build shelters and shared infrastructure.
- Form families, friendships and communities.
- Teach knowledge to others and future generations.
- Develop different skills and emergent social roles.
- Establish settlements and collective practices.
- Recognize the need for governance and select leaders.
- Create increasingly complex production, social and cultural systems.

The resulting civilization may flourish, stagnate, split, collapse or recover. The outcome must be a consequence of the simulated world and its inhabitants, not a scripted progression sequence. The world must continue to advance when all browser observers are disconnected, and its state must survive service restarts through the selected PostgreSQL or SQLite persistence backend.

---

## 32. Technology references

These references describe the selected technologies. Pin exact crate and npm package versions in the implementation manifests and re-check compatibility at implementation time.

- [Rig core concepts](https://rig.rs/docs/concepts/) – Rust abstractions for providers/models, agents and `AgentRunner`, tools, hooks, structured output, memory/RAG, workflows and multi-agent composition.
- [Rig tools](https://rig.rs/docs/concepts/tools/) – typed tools that allow model-driven calls into application code; Srishti tools must submit proposals rather than bypass simulation validation.
- [Rig hooks](https://rig.rs/docs/concepts/hooks/) – observe or steer agent runs for auditing, limits and guardrails.
- [Rig durable runs](https://rig.rs/docs/concepts/runs) – reference for pausing/resuming supported agent runs; evaluate compatibility with Srishti's own durable world/task state before relying on it.
- [Bevy ECS](https://docs.rs/bevy_ecs/latest/bevy_ecs/) – standalone Rust ECS implementation with entities, components, worlds, schedules and parallel system execution.
- [Bevy ECS quick start](https://bevy.org/learn/quick-start/getting-started/ecs/) – conceptual introduction to components, systems and queries.
- [Babylon.js specifications](https://www.babylonjs.com/specifications/) – browser rendering engine features including WebGL/WebGPU, animation, picking, hardware instances, LOD, optimization and navigation/crowd features.
- [Babylon.js WebGPU support](https://doc.babylonjs.com/setup/support/webGPU) – WebGPU path and continued WebGL support; use WebGL 2 as the initial compatibility baseline.
- [Babylon.js documentation](https://doc.babylonjs.com/) – API and implementation reference for the browser 3D client.
- [React documentation](https://react.dev/) – application UI framework; do not use React as the per-entity 3D scene graph.
- [Vite documentation](https://vite.dev/guide/) – frontend development and build tooling.
- [Axum documentation](https://docs.rs/axum/latest/axum/) – Rust HTTP framework, including WebSocket support.
- [Tokio documentation](https://tokio.rs/) – asynchronous runtime for backend I/O and cognition scheduling.
- [SQLx documentation](https://docs.rs/sqlx/latest/sqlx/) – asynchronous Rust SQL toolkit with PostgreSQL and SQLite drivers; use backend-specific adapters behind Srishti repository interfaces.
- [PostgreSQL documentation](https://www.postgresql.org/docs/) – relational persistence, concurrent access, transactions and JSONB support for the PostgreSQL profile.
- [SQLite documentation](https://www.sqlite.org/docs.html) – embedded database, transactions, WAL mode and operational guidance for the SQLite profile.
- [pgvector](https://github.com/pgvector/pgvector) – optional PostgreSQL-only vector similarity acceleration; core memory retrieval must also work without it.
- [NATS JetStream documentation](https://docs.nats.io/nats-concepts/jetstream) – optional durable messaging when independent workers are introduced.
- [Rapier3D Rust documentation](https://docs.rs/rapier3d/latest/rapier3d/) – optional physics for interactions that require it.
- [glTF specification](https://www.khronos.org/gltf/) – runtime asset delivery format for 3D models and animation.
- [Blender manual](https://docs.blender.org/manual/en/latest/) – 3D asset creation and export workflow.

---

**End of specification**
