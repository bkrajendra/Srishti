# Srishti Animated Character System

**Specification and implementation plan**  
**Target repository:** `bkrajendra/Srishti`  
**Recommended repository location:** `docs/animated-character-spec.md`  
**Status:** Proposed  
**Scope:** Browser-side 3D character presentation, animation, and visual interactions  
**Not in scope:** the Unity client in `apps/unity`, whose characters aim for realism over time (see [unity-plan.md](unity-plan.md))  
**Baseline reviewed:** `main` branch, 11 December 2026

---

## 1. Purpose

Replace the current capsule representation of human inhabitants with animated, recognisable humanoid characters. Characters must be able to walk, run, stand, sit, sleep, eat, drink, gather, craft, build, talk, listen, gesture, and interact with other inhabitants and the environment.

The first implementation should establish a reusable character pipeline, not a collection of one-off animations. A human should have a stable identity and appearance across snapshots and reconnects, use animation states derived from the authoritative simulation, and remain compatible with Srishti's growing population.

The target visual style is **stylised low-poly / hand-crafted prehistoric**, with readable silhouettes, restrained detail, natural proportions, and a consistent visual language across humans, animals, terrain, resources, and buildings. Avoid photorealism: the characters need to read clearly from the observer's normal elevated camera distance and remain affordable to render.

This document is both a product specification and a phased development plan. A coding agent should use it as the implementation contract, but must first inspect the current repository and reconcile this document with the code before making changes.

## 2. Design principles

1. **The simulation remains authoritative.** Rust ECS decides what each inhabitant is doing, where they are, and whom they are interacting with. Babylon.js only visualises that state.
2. **No browser-driven simulation.** Animation frames, animation completion, camera movement, and browser frame rate must never advance simulation time or change agent decisions.
3. **Stable identity.** An entity ID must always resolve to the same character identity and visual variation during a world run, including after reconnects and snapshot replacement.
4. **Animation follows behaviour.** The renderer derives animation state from the activity and movement information supplied by the host. It must not invent gameplay outcomes.
5. **Graceful degradation.** Full skeletal characters are used when they provide visual value. Medium- and far-distance inhabitants use less expensive representations.
6. **Asset-driven.** Character geometry, skeletons, materials, and animation clips are imported from glTF/GLB assets. Babylon.js primitives remain suitable as temporary fallbacks, not as the final human model.
7. **Composable interactions.** Social and work interactions are driven by the current actor's activity, target, proximity, and world events. They must not require a separate scripted NPC system.
8. **Protocol changes stay compact.** Add only the visual state required by the observer. Do not send full human state or LLM prompts on every frame.
9. **No external model calls for animation.** Character animation is deterministic presentation logic. It must not call an LLM or affect cognition budgets.
10. **Keep existing observer behaviour.** Picking, selection, follow-camera, position interpolation, day/night lighting, terrain, animals, resources, structures, pause, speed, and reconnect behaviour must continue to work.

## 3. Current repository baseline

The implementation below is based on the repository files inspected on 11 December 2026. Re-check these files before development because they may change.

### 3.1 Current renderer

`apps/web/src/world3d/scene.ts`

- `WorldScene` owns the Babylon.js `Engine`, `Scene`, camera, lighting, terrain, and rendering loop.
- `createGroups()` builds a human capsule and uses thin instances for humans, animals, resources, and structures.
- Humans are currently grouped under the `human` thin-instance group. The capsule is positioned with its base on the ground.
- `movers` stores mobile entity position interpolation state. `animate()` interpolates their positions and applies thin-instance matrices each render frame.
- `setSelected()`, `focus()`, `setFollow()`, `positionOf()`, and the pointer-picking code are existing observer behaviours that must be preserved.
- `populate()` rebuilds the entity maps from a snapshot. `applyFrame()` updates mobile positions.
- The existing `FrameClock` makes position interpolation independent of the browser frame rate and uses host clock information for expected tick spacing.

### 3.2 Current stream and controller

`apps/web/src/world3d/controller.ts`

- `WorldController` routes snapshot, frame, status, event, and error messages.
- The controller holds the most recent snapshot and frame so a scene can attach after the stream has started.
- Frames currently carry positions, not the full activity state.
- The controller requests a resync when the set of mobile entities changes, because births and deaths are not represented as incremental spawn/despawn records.
- The event route already handles world events and requests a snapshot for structure changes.

### 3.3 Domain and protocol

`crates/srishti-domain/src/agent.rs`

- `ActivityKind` currently includes: `idle`, `wander`, `drink`, `forage`, `eat`, `sleep`, `flee`, `socialise`, `hunt`, `feed`, `court`, `follow`, `graze`, `gather`, `craft`, `build`, `store`, and `fetch`.
- `Activity` includes `kind`, optional `target`, `since_tick`, `timer`, `reason`, and optional `recipe`.
- Human state includes needs, vitals, emotions, personality, relations, activity, life, knowledge, memory, and social state.

`crates/srishti-domain/src/entity.rs`

- Human body data includes name, sex, and `birth_tick`.
- `EntityRecord` snapshots include optional `human` state and optional `locomotion`.
- Locomotion includes speed, optional target, idle ticks, and path information.

`crates/srishti-protocol/src/lib.rs` and `apps/web/src/net/protocol.ts`

- `MoverDto` currently carries entity ID and position, with optional target coordinates.
- `ServerMessage::Snapshot` contains full entity records, including each human's activity.
- `ServerMessage::Frame` contains compact mover positions and optional resource quantities.
- The TypeScript protocol file mirrors the Rust protocol and must be kept in sync.

`apps/web/package.json`

- The observer currently uses Babylon.js `@babylonjs/core` 9.39.0.
- Add a matching version of `@babylonjs/loaders` when importing GLB assets. Keep Babylon package versions aligned.

### 3.4 Important gaps the implementation must address

1. Human capsules are thin instances and cannot each own an independently animated skeleton.
2. Frame updates do not include current activity or interaction target, so the browser cannot reliably switch animations when a human changes activity after the initial snapshot.
3. A human character manager does not currently exist.
4. There is no human GLB asset, rig, animation library, or asset validation process in the web app.
5. Current picking resolves a picked thin-instance index to an entity ID. Picking must also work for a multi-mesh rigged character.
6. The current protocol's `ActivityKind` is richer than the current rendering data. The observer needs a small, explicit presentation-state contract.
7. Sitting is not a current simulation activity. It may be used as a visual idle variation initially, but must not be represented as an authoritative simulation behaviour until the simulation defines it.

## 4. Goals and non-goals

### 4.1 Goals

- Import and render a rigged humanoid GLB in Babylon.js.
- Support multiple independent character instances with independently controlled skeletons and animation groups.
- Map current human activities and locomotion to suitable animations.
- Support a broad animation catalogue covering locomotion, posture, survival, crafting, construction, social behaviour, family life, leadership, reactions, and lifecycle events.
- Make two-person interactions spatially readable: actors face one another, keep sensible spacing, and use talk/listen/gesture animations.
- Preserve each character's visual identity when the scene is rebuilt or reconnected.
- Maintain the existing simulation/observer separation.
- Use LOD and animation budgets to support larger populations.
- Provide fallback behaviour when an asset or animation is missing.
- Include tests for mapping, lifecycle, interaction targets, pause/speed behaviour, picking, and performance.

### 4.2 Non-goals

- No changes to the rules that decide survival, movement, relationships, crafting, birth, death, leadership, or cognition solely to make animations look better.
- No natural-language dialogue generation, speech synthesis, lip-sync, or voice chat in this milestone.
- No real-time physics-driven ragdoll simulation.
- No multiplayer character control or player avatars.
- No requirement for photorealistic humans or facial motion capture.
- No hard dependency on Mixamo. It may be used to prototype or obtain clips where licensing permits; production assets must have a documented licence.
- No requirement to animate every far-distance inhabitant with a full skeleton.
- No assumption that future farming, rituals, warfare, markets, schools, or other not-yet-implemented simulation features already exist. Reserve extension points for them, but do not fabricate their simulation state.

## 5. Target visual and asset direction

### 5.1 Character style

- Stylised low-poly humanoid with a readable head, torso, arms, hands, legs, and feet.
- Primitive-era clothing: simple cloth, hide, wraps, belts, sandals or bare feet, with no modern equipment.
- Neutral, non-caricatured body proportions.
- Clear silhouette from an elevated camera.
- Subtle visual variation in hair, clothing, skin palette, body proportions, and small accessories.
- Different visual presentation for infant, child, adolescent, adult, and elder life stages where supported by available model variants.
- Sex may select a compatible visual variant if assets exist, but must not determine behaviour, occupations, abilities, or animation access.

### 5.2 Scale, axes, and origin

The current scene uses X/Z for the ground plane and Y for height. `ground(x, y)` maps simulation coordinates to Babylon `Vector3(x, height, y)`. The existing human capsule is deliberately exaggerated for legibility on the map.

The GLB production contract should therefore be:

- Up axis: +Y.
- Character forward axis: +Z, matching the current yaw calculation `atan2(dx, dz)`.
- Root origin: between the feet on the ground plane, not at the model centre.
- Character stands at local Y = 0 without requiring an unexplained runtime vertical offset.
- One world tile is one Babylon world unit. Keep the visual height in the same approximate range as the existing capsule until a scene-wide scale pass is explicitly approved. Starting target: 0.9 to 1.2 world units from foot to head, subject to visual testing against huts, terrain, and animals.
- Apply transforms to the GLB root, not independently to mesh nodes or bones.
- Ensure the model's forward direction and the animation clips agree. Do not correct a wrong source orientation with per-frame yaw hacks.

### 5.3 Model and rig requirements

- Export as `.glb` (binary glTF 2.0).
- One humanoid skeleton shared by the compatible character model variants and all animation clips.
- Consistent bone names and hierarchy across all clips.
- Include root/hips, spine, chest, neck, head, upper/lower arms, hands, upper/lower legs, feet, and optional fingers/face bones.
- Root motion should be disabled or stripped from walk/run clips where possible. Babylon's actor root and the simulation's interpolated coordinates control world translation. This prevents double movement.
- Animation clips should be in-place unless a specific action requires local movement, and should not move the actor away from the simulation's authoritative position.
- Avoid unnecessary bones, high polygon counts, large textures, and duplicate materials.
- Provide a neutral bind/rest pose and a reliable T-pose or A-pose for retargeting.
- Provide a simple collision/picking proxy if the full mesh has too many pickable submeshes.

### 5.4 Asset ownership and licence

- Prefer original Blender-authored Srishti assets or assets with a licence suitable for the intended distribution.
- Record source, creator, licence, attribution requirement, modifications, and export date for every third-party asset.
- Do not commit an asset until its licence and redistribution rights are confirmed.
- Mixamo may be used as a prototype rigging/animation source after checking the current applicable terms. Do not assume a downloaded clip is automatically redistributable as a standalone asset.

### 5.5 Suggested asset layout

```text
apps/web/public/assets/characters/human/
  README.md                  # asset source, licence, export instructions
  manifest.json              # model versions, clip names, required clips
  human-adult.glb            # adult mesh, skeleton, and core animations
  human-child.glb            # optional child proportions, compatible rig
  human-infant.glb           # optional infant representation
  previews/
    human-adult.png
    animation-sheet.png
```

If animations are delivered as separate GLB files during production, keep them under a source/working directory and combine or package them into runtime assets. The runtime should avoid fetching dozens of small clips for the first character.

## 6. Character animation catalogue

This is the full target catalogue. It is intentionally broader than the first milestone. Implement the MVP clips first, then expand by phase. Clip names below are canonical logical names; the asset manifest can map them to the exact names exported by Blender or another tool.

### 6.1 Locomotion

| Logical clip | Use | Initial priority |
|---|---|---|
| `idle` | Neutral standing with subtle breathing | MVP |
| `idle_look_around` | Look around, shift weight, occasional head turn | MVP |
| `idle_scratch` | Scratch head/arm or small fidget | Later |
| `walk` | Normal movement | MVP |
| `walk_carry` | Walk while carrying a visible bundle | Later |
| `run` | Fast movement and flee | MVP |
| `turn_left` | Turn in place | Later |
| `turn_right` | Turn in place | Later |
| `start_walk` | Transition from standing to walking | Later |
| `stop_walk` | Transition from walking to standing | Later |
| `limp_walk` | Injured movement, if injury state is visually exposed | Later |
| `crouch_walk` | Low movement during a hunting/stalking action | Later |

The simulation controls world position. Walk/run clips animate the gait in place. Match gait speed to the actor's measured render-space movement speed and clamp the playback ratio to avoid implausible fast leg cycles.

### 6.2 Posture and rest

| Logical clip | Use | Initial priority |
|---|---|---|
| `sit_down` | Transition from standing to sitting | MVP |
| `sit_idle` | Seated idle pose with subtle movement | MVP |
| `sit_talk` | Seated conversation | Later |
| `stand_up` | Transition to standing | MVP |
| `kneel_down` | Move into a kneeling/crouching pose | MVP |
| `kneel_idle` | Work/rest in kneeling pose | MVP |
| `lie_down` | Transition to sleeping posture | MVP |
| `sleep_loop` | Lying down with subtle breathing | MVP |
| `wake_up` | Transition from lying to standing | MVP |
| `stretch` | Wake/rest variation | Later |
| `collapse` | Optional final pose for death/injury event presentation | Later |

`ActivityKind` has no `sit` or `rest` value at present. Sitting is therefore an optional visual variation while idle or socialising, not a new simulation action. Do not infer that a person has decided to sit for a gameplay reason.

### 6.3 Social and communication

| Logical clip | Use | Initial priority |
|---|---|---|
| `talk_gesture_a` | Short hand gesture while speaking | MVP |
| `talk_gesture_b` | Alternate speaking gesture | MVP |
| `listen` | Face another person, slight nods | MVP |
| `point` | Point toward a person, object, or location | Later |
| `greet` | Brief greeting gesture | Later |
| `argue` | Restrained disagreement gesture | Later |
| `comfort` | Gentle supportive gesture | Later |
| `laugh` | Brief positive social reaction | Later |
| `share_item` | Hand over food or a carried item | Later |
| `teach_explain` | Demonstrate or explain a task | MVP |
| `court_gesture` | Subtle courtship gesture | Later |
| `pair_affection` | Brief partner/family affection cue | Later |
| `mourn` | Respectful grieving or kneeling gesture | Later |
| `address_group` | Leader addresses a small group | Later |

These are non-verbal presentation clips. They do not create dialogue or imply that language exists in the simulation. A future language milestone can add speech/lip-sync as a separate capability.

### 6.4 Survival and resource gathering

| Logical clip | Use | Initial priority |
|---|---|---|
| `eat` | Eat from hand or carried food | MVP |
| `drink` | Drink water | MVP |
| `forage_pick` | Bend and pick berries/fibre | MVP |
| `pickup_ground` | Pick up an item from the ground | MVP |
| `gather_wood` | Collect wood | MVP |
| `gather_stone` | Collect stone | MVP |
| `carry_bundle` | Carry a small wood/fibre bundle | Later |
| `hunt_stalk` | Crouched stalking | Later |
| `hunt_throw` | Throw or strike, only if the simulation action supports it | Later |
| `defend` | Defensive movement/pose, only if supported by simulation | Later |
| `flee` | Fast escape; may reuse `run` | MVP |
| `feed_other` | Offer food to another individual | Later |
| `nurse_infant` | Nursing/care pose, where the simulation state makes it visible | Later |

Do not show a weapon, tool, or carried resource unless the human inventory/state confirms that item. Use a generic hand pose rather than inventing props.

### 6.5 Crafting and construction

| Logical clip | Use | Initial priority |
|---|---|---|
| `craft_kneel` | General crafting at the current location | MVP |
| `knap_stone` | Stone-tool making motion | Later |
| `shape_clay` | Clay/brick work | Later |
| `build_place_material` | Place building material | MVP |
| `build_work` | General building work | MVP |
| `lift_carry_material` | Lift and carry a building material | Later |
| `store_food` | Deposit food into shared storage | Later |
| `fetch_food` | Retrieve food from a shared store | Later |

Prefer a small set of generic clips with data-driven variation rather than one animation per recipe ID. Recipe-specific clips can be added when assets exist.

### 6.6 Life stages and family

The simulation distinguishes infant, child, adolescent, adult, and elder life stages. The visual layer should support the same categories without giving them different simulation capabilities.

| Life stage | Visual requirements |
|---|---|
| Infant | Small body proportions; crawling or held/resting poses where supported; never use adult-sized walking animation by default. |
| Child | Smaller body variant or controlled root scale; walk/run, idle, play-like idle variations, eat, sleep, simple social gestures. |
| Adolescent | Transitional proportions; adult-compatible rig and most basic animations. |
| Adult | Full standard animation catalogue. |
| Elder | Adult-compatible rig with subtle posture variation; optional slower/stooped idle and walk clips. |

Family/relationship interactions should be subtle and conditional on authoritative data: parent/child, partner, and known ties. Do not invent a parent-child interaction simply because two actors are close together. Use current activity, relationship references, and proximity together.

Initial requirement: adult character model and rig, with a practical scale/variant fallback for children. Infant-specific models and caregiving interactions may follow after the adult pipeline is stable.

### 6.7 Reactions and lifecycle events

| Event | Visual treatment | Initial priority |
|---|---|---|
| Human born | Spawn/appear cleanly; optional infant resting pose | MVP basic spawn |
| Human matured | Optional brief posture/identity transition | Later |
| Human died | Optional short, respectful collapse/fade or kneel/corpse presentation before visual removal | Later |
| Pair bonded | Brief greeting/affection gesture when both actors are visible | Later |
| Discovery | Discoverer pauses, looks at object/ground, small curiosity gesture | MVP simple reaction |
| Taught | Teacher demonstrates; learner listens, if both are visible | MVP via activity state |
| Quarrel | Face target; restrained argue gesture | Later |
| Shared item | Giver/receiver face one another; handover cue | Later |
| Structure completed | Builders may briefly look at or gesture toward the result | Later |
| Settlement founded | Optional small group reaction, not a synchronised cutscene | Later |
| Leader elected | Leader and nearby residents may use a restrained group gesture | Later |
| Leadership ended | No mandatory animation; optional neutral transition | Later |

Event animations are cosmetic cues only. They must never delay, undo, or replace simulation events. For an entity that is already despawned, the renderer may retain a temporary visual remnant only if it has a captured transform and a bounded cleanup timer.

### 6.8 Future simulation extensions

Reserve names/mapping extension points for future features, but do not implement these until their simulation features exist:

- Farming: `plant_seed`, `tend_field`, `harvest`, `water_crop`.
- Domestication: `feed_animal`, `lead_animal`, `care_for_animal`.
- Communication/language: more expressive talk gestures and optional lip-sync.
- Rituals: `group_gather`, `ritual_gesture`, `burial`.
- Economy: `offer_trade`, `exchange_item`, `market_stand`.
- Institutions: `teach_class`, `council_listen`, `council_address`.
- Defence/conflict: `guard`, `patrol`, `defend`, `group_response`.

Unknown future activities must fall back to `idle` or a safe generic work animation, never crash the renderer.

## 7. Activity-to-animation mapping

The renderer should use a central, typed resolver rather than scattered `if` statements in `WorldScene`.

### 7.1 Current activity mapping

| Current `ActivityKind` | Default visual state | Notes |
|---|---|---|
| `idle` | `idle` or `idle_look_around` | Pick small variation deterministically from entity ID and activity start tick. |
| `wander` | `walk` | Movement takes precedence while the actor is travelling. |
| `drink` | `drink` | Play when at water; use walk while approaching. |
| `forage` | `forage_pick` | Play when at resource; walk while approaching. |
| `eat` | `eat` | Prefer hand-to-mouth clip. |
| `sleep` | `lie_down` then `sleep_loop` | Wake/stand transition when leaving sleep. |
| `flee` | `run` | Highest locomotion priority. |
| `socialise` | `talk_gesture_*` / `listen` | Face the activity target if one is supplied. |
| `hunt` | `hunt_stalk` or `run` | Do not show unsupported weapon/action. |
| `feed` | `feed_other` | Face receiver/target if present. |
| `court` | `court_gesture` or `talk_gesture_*` | Face courtship target if present. |
| `follow` | `walk` | Face direction of travel or target. |
| `graze` | Not a human activity; animal renderer only | Do not route to human actor. |
| `gather` | `gather_wood`, `gather_stone`, or `forage_pick` | Select by confirmed inventory/resource context when available; otherwise generic `pickup_ground`. |
| `craft` | `craft_kneel` | Recipe-specific clip is optional and must have a fallback. |
| `build` | `build_work` | Use generic building motion. |
| `store` | `store_food` | If no asset exists, use `pickup_ground`/`build_work` fallback. |
| `fetch` | `fetch_food` | If no asset exists, use `pickup_ground` fallback. |

### 7.2 State-resolution priority

Use an explicit priority so two conditions do not fight for the same animation:

1. Entity removed/dead presentation state.
2. `flee` / emergency run.
3. `sleep` and posture transitions.
4. Active locomotion while travelling to an activity target.
5. Activity-specific work/action animation.
6. Social interaction animation.
7. Idle animation.

An actor may be in `socialise` while travelling to another person. It must walk until it reaches the interaction range, then play talk/listen. Likewise, a person assigned `build` must walk to the work location before playing the build animation.

### 7.3 Transition rules

- Use animation blending for transitions where supported by the clips and skeleton.
- Do not restart an animation every frame. Start or change it only when the resolved animation state changes, or when an intentional one-shot variation is requested.
- One-shot clips (sit down, stand up, lie down, wake up, pickup, greet) should transition to a defined loop/idle state when complete.
- Loop clips (idle, walk, run, sleep, sit idle, listen) should loop until the authoritative state changes.
- If a one-shot is interrupted by a higher priority activity, transition safely to the higher priority animation.
- Missing animation names must use a configured fallback. Missing `idle` or `walk` must produce a clear asset validation error.
- Choose idle variations using a stable hash of `(entity_id, activity.since_tick, variation_index)` so snapshots do not cause every actor to change pose randomly.

## 8. Visual interaction system

### 8.1 Interaction goals

Characters should look like they are interacting with the same world and with each other, rather than playing isolated animations at arbitrary positions.

The renderer should support:

- Facing another inhabitant while socialising, courting, teaching, sharing, or quarrelling.
- Looking toward a resource or work site while gathering, crafting, or building.
- Approaching a person or object before starting the stationary interaction animation.
- Alternating talk/listen poses in a two-person conversation.
- Small variation in gestures so repeated social interactions do not look perfectly synchronised.
- Appropriate proximity and facing without moving the actor's authoritative world position.
- Group-aware visual reactions for notable events, where actors are already nearby.

### 8.2 Target resolution

Use the activity's `target` entity ID as the preferred interaction target. Resolve that ID through the current actor registry. If the target is missing, despawned, or not relevant to the activity, fall back to:

1. Current movement target/heading if available.
2. A suitable local world object if the domain state identifies one.
3. No target-facing override; retain movement heading or current rotation.

Do not perform an independent nearest-person search and invent a social relationship. Proximity-only reactions are allowed only for clearly ambient gestures (look around, idle variation), not for actions that imply a relationship or transfer.

### 8.3 Two-person conversations

For `socialise`, `court`, and other activities with a human target:

- Orient both visible participants toward each other when their positions are within the interaction threshold.
- Keep each actor's root position controlled by simulation coordinates. The renderer may apply a small visual yaw correction but must not reposition actors to create a conversation circle.
- Use one speaking gesture and one listening pose. Alternate periodically using simulation tick, activity start tick, and entity IDs, not random browser timing.
- If only one side is in socialise state, still face the other actor if its target reference is valid; the other actor may stay idle/listening.
- If actors are too far apart, use walk/run until they reach the target area.
- If a participant leaves, transition the remaining participant back to idle or its current activity.

The target does not need to expose dialogue text. The first version is non-verbal animation only.

### 8.4 Group interactions

For teaching, building, hunts, and settlement reactions:

- Use known activity targets and event payloads to orient participants toward the teacher, work site, prey, or completed structure.
- Avoid hard-coded synchronised choreography for large groups. Add modest deterministic phase offsets so every character does not animate identically.
- Prioritise actors near the camera and the selected actor for detailed interaction animation.
- If a participant is outside animation LOD, it may remain in the simple representation while the nearby participant plays their clip.

### 8.5 Props and held objects

Props are optional and must be driven by confirmed state:

- Attach a small resource/tool mesh to a hand bone or socket only when the inventory and activity justify it.
- Do not attach a stone tool to every craftsperson if the person does not carry one.
- Do not show a food item after it has been consumed or transferred.
- Keep prop meshes low-poly and shared across actors.
- The first milestone may omit props and still meet its acceptance criteria.

## 9. Target browser architecture

Keep the existing `WorldScene` as the scene owner, but move humanoid lifecycle and animation logic into dedicated classes/modules.

### 9.1 Proposed modules

```text
apps/web/src/world3d/
  scene.ts                       # scene lifecycle, terrain, lighting, frame orchestration
  human/
    HumanAssetLibrary.ts          # load/validate reusable GLB asset container(s)
    HumanActor.ts                 # one character root, rig, animation groups, current visual state
    HumanActorManager.ts          # entity ID -> actor, reconcile snapshots, update actors
    HumanAnimationResolver.ts     # ActivityKind + movement + life stage -> logical animation
    HumanInteractionResolver.ts   # target facing, talk/listen coordination, group cues
    HumanLodManager.ts            # select full, simplified, or impostor representation
    HumanAppearance.ts            # stable per-entity variation
    humanAnimationTypes.ts        # typed animation/visual-state contracts
    humanAnimationMap.ts          # current ActivityKind mapping and fallbacks
    humanAnimation.test.ts        # mapping and transition tests
    humanInteraction.test.ts     # targeting/facing/talk-listen tests
```

The exact split may change after code inspection, but `WorldScene` must not become a monolithic animation controller.

### 9.2 `HumanActor`

One `HumanActor` represents one human entity. It should own:

- `entityId`.
- A root `TransformNode` positioned on the ground plane.
- Imported render meshes and their skeleton references.
- A map from logical clip name to Babylon `AnimationGroup`.
- Current resolved visual state and current animation group.
- Current interaction target ID, if any.
- Current life-stage/appearance variant.
- Last authoritative activity start tick or state key to avoid repeated clip restarts.
- Animation LOD/tick-update state.
- Methods to update authoritative position/facing, update visual state, set LOD, play/transition clips, and dispose all resources.

A character should not own the Babylon scene render loop. `WorldScene` or `HumanActorManager` calls its update method.

### 9.3 `HumanAssetLibrary`

Responsibilities:

- Load the adult character GLB once.
- Keep the source `AssetContainer` or equivalent reusable asset representation.
- Validate required skeleton(s), root node, expected forward axis, and required animation clips.
- Instantiate independent character instances with independent skeleton/animation state.
- Share compatible materials/textures where possible.
- Provide fallbacks for optional clips.
- Dispose the source container only when the world scene is disposed.
- Expose an asset readiness/error state so a missing GLB falls back to the current capsule renderer instead of breaking the world.

Evaluate Babylon.js `AssetContainer.instantiateModelsToScene()` or an equivalent supported API for independent model instances. Verify that each actor has independent skeleton/animation playback while avoiding duplicate material and texture allocations.

### 9.4 `HumanActorManager`

Responsibilities:

- Maintain `Map<EntityId, HumanActor>`.
- Create actors when they appear in a snapshot.
- Update position, activity, target, and life-stage state from frames/snapshots.
- Remove actors when entities disappear.
- Receive notable event cues from the controller for optional short-lived reactions.
- Apply LOD and active animation budgets.
- Preserve actor selection/picking identity.
- Clean up skeletons, animation groups, meshes, and observers when actors are removed.

Snapshot reconciliation must be idempotent. Reapplying the same snapshot must not duplicate actors or restart all their animations.

### 9.5 `HumanAnimationResolver`

A pure function/module that maps compact visual state to a logical animation state. It should be testable without Babylon.js.

Suggested input:

```typescript
interface HumanVisualState {
  entityId: EntityId;
  activity: ActivityKind;
  activitySinceTick: number;
  activityTarget?: EntityId;
  moving: boolean;
  movementSpeed: number;
  lifeStage: LifeStage;
  paused: boolean;
  maxSpeed: boolean;
}
```

Suggested output:

```typescript
interface ResolvedHumanAnimation {
  clip: HumanAnimationName;
  loop: boolean;
  priority: number;
  targetEntityId?: EntityId;
  playbackRate: number;
}
```

Use the repository's actual types and naming conventions; the interfaces above are conceptual.

### 9.6 `HumanInteractionResolver`

Responsibilities:

- Resolve and validate target entities.
- Calculate a desired yaw toward a target.
- Choose talk/listen phases for visible conversation participants.
- Provide an interaction animation cue to each actor without changing simulation data.
- Avoid target jitter by smoothing yaw changes and ignoring tiny positional deltas.
- Stop interaction behaviour when the target despawns, moves away, or the authoritative activity changes.

### 9.7 `HumanLodManager`

Use at least three representation tiers:

| Tier | Representation | Behaviour |
|---|---|---|
| Near | Full rigged humanoid | Full animation catalogue, detailed interaction, picking. |
| Medium | Simplified rigged humanoid or reduced animation set | Idle, walk, run, sleep, and broad work/social poses. |
| Far | Existing human capsule thin instances | No skeleton; preserve position, heading, selection and follow semantics. |

LOD selection should consider camera distance, projected screen size, selected/followed state, and whether the actor is part of an active interaction. The selected/followed actor should receive the highest available LOD where possible.

Use hysteresis when changing LOD so characters do not flicker between tiers near a threshold. Keep a configurable upper bound on fully animated characters. Start with a conservative default (for example, 32 fully rigged actors) and tune through profiling rather than treating this value as final.

## 10. Protocol and data flow

### 10.1 Required visual state

The initial snapshot already includes each `EntityRecord`'s human activity, activity target, activity start tick, body birth tick, sex, and locomotion state. This is sufficient to initialise a character.

Subsequent frames currently contain mover positions only. Add compact state so the browser can switch animation when an activity changes between snapshots.

Recommended additive extension to `MoverDto`:

```rust
pub struct MoverDto {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ty: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<ActivityKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_target: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_since_tick: Option<u64>,
}
```

This is a proposed shape, not a requirement to copy blindly. The coding agent must inspect the host frame builder and choose the smallest compatible contract. The important requirements are:

- Activity changes are delivered without waiting for a full snapshot.
- The observer receives the target ID for activities that need target-facing/interaction visuals.
- The activity start tick or another stable state version is available to distinguish a new occurrence of the same activity from the old one.
- Fields are optional/defaulted so older clients can ignore them and newer clients can fall back when connected to an older host.
- Do not send `reason`, full personality, inventory, memory, knowledge, cognition prompt/reply, or other data not needed for rendering.

If frames are later converted to deltas, use a dedicated actor-visual-state delta only when profiling justifies the extra protocol complexity. For the initial implementation, a few compact optional fields on existing mover records are acceptable.

### 10.2 Life stage

Life stage can be derived from `birth_tick` and the snapshot status tick/ticks-per-day. Prefer deriving it in the client from authoritative values rather than introducing repeated frame fields. The derivation must match the domain's life-stage thresholds exactly: infant under 3 years, child under 12, adolescent under 16, adult under 55, elder from 55 onward. Check the simulation's year/day convention before implementing the calculation.

### 10.3 Event cues

The controller already receives notable history events. Add a narrow callback from `WorldController` to `WorldScene`/`HumanActorManager` for events that have a useful visual reaction, such as `discovered`, `taught`, `quarrelled`, `pair_bonded`, `shared`, `born`, `died`, `structure_completed`, `settlement_founded`, and `leader_elected`.

Do not duplicate history state in the actor manager. Event cues are transient presentation inputs. They must be safe to ignore if the actor or target is not currently loaded.

### 10.4 Birth/death and snapshot reconciliation

- A newly born human can appear when the current snapshot/resync includes the new `EntityRecord`.
- A dead human disappears from authoritative snapshots. If a death animation is added, retain only a temporary presentation object with its last known transform, triggered by the `died` event, then dispose it after a short fixed visual duration.
- Do not keep a dead entity in the active actor registry or allow it to be picked as a living inhabitant.
- Ensure the existing resync throttling does not create duplicate actors.
- A later protocol milestone may add explicit spawn/despawn messages, but that is not required for the first version.

### 10.5 Protocol compatibility

Update both Rust and TypeScript protocol definitions together. Use serde defaults and optional fields for additive compatibility. Do not bump the protocol version unless the implementation introduces an incompatible message change. Add protocol serialization/deserialization tests and TypeScript fixtures for both old messages (without the new fields) and new messages.

## 11. Position, facing, and animation timing

### 11.1 Position authority

- Character root position follows the same interpolated world position used by the current mover renderer.
- Root position must be sampled from the existing `FrameClock`/position interpolation path.
- Skeletal animation must not translate the root in world space.
- The GLB root pivot is at ground level; apply terrain height from `HeightField`.
- Preserve the current maximum-slide-distance behaviour for large jumps at high simulation speed.

### 11.2 Facing

- Movement facing is derived from the interpolated movement direction, retaining current `atan2(dx, dz)` convention.
- Interaction facing may override movement yaw only when the actor has reached the interaction area and has a valid target.
- Smooth angular transitions and choose the shortest rotation path.
- Restore movement heading when the actor leaves the interaction state.
- Avoid recalculating/reassigning orientation when the target has not moved enough to matter.

### 11.3 Gait synchronisation

- Use actual rendered movement distance/time to adjust walk/run clip playback speed where practical.
- Clamp playback ratios to a safe range. At very high simulation speeds, prefer simplified movement or snap-to-position rather than an extreme gait rate.
- Do not infer that an actor is walking solely from its activity name if it has not reached its target. Use current movement/target information and frame displacement.
- Use a small threshold to avoid toggling between walk and idle due to floating-point noise.

### 11.4 Pause and accelerated simulation

- When the world is paused, root movement must stop. Default behaviour should also pause world-state skeletal clips so the scene visibly represents a frozen simulation. A future cosmetic-only setting may allow idle breathing while paused, but it must not alter simulation state.
- At normal speed, animations play at natural rates.
- At accelerated speed, scale gait playback within limits and avoid unbounded animation rates.
- At maximum-speed mode, use position snapping or low-cost visual updates and avoid trying to play full-speed skeletal cycles for every inhabitant.
- When the world resumes, blend back to the animation implied by the current authoritative state.
- Browser tab suspension/reconnect must not produce long catch-up animation or giant root-motion jumps.

## 12. Picking, selection, and inspector integration

- Every actor's root and render meshes must resolve to the owning `EntityId`.
- Clicking any visible part of a human selects the same entity as clicking the current capsule.
- Clicking a character must call the existing `onPick` callback; the UI inspector remains the source of detailed data.
- The selection ring follows the animated actor root position and remains visible for selected characters at every LOD.
- `focus()` and follow-camera must continue to work using the actor's interpolated root position.
- Picking must not accidentally resolve a GLB child mesh to a different actor or a null entity.
- Ensure transparent meshes, hair, props, and decorative meshes do not block picking unexpectedly. Use a dedicated pick proxy if necessary.

## 13. Performance and rendering budgets

The renderer must support the project's longer-term population goals. The existing plan includes a future scale milestone targeting approximately 1,000 visible entities at 1080p/60fps on an Apple M1/Iris Xe class GPU. Full skeletal animation for every human is not a safe default.

### 13.1 Initial performance policy

- Full rigs only for the nearest/highest-value actors, selected/followed actor, and actors in a visible interaction.
- Medium LOD for additional nearby humans.
- Existing capsule thin instances for far actors.
- Maintain an animation budget that can be tuned without changing simulation rules.
- Stop or reduce animation update work for off-screen actors.
- Use shared geometry/materials/textures where possible.
- Do not recreate GLB instances, materials, or animation groups on each frame.
- Avoid per-character allocations in the render loop.
- Avoid expensive ray picks or skeleton updates for every actor when no camera/scene interaction needs them.
- Use bounding boxes/frustum visibility and projected size when deciding LOD.
- Cleanly dispose unused actors and assets.

### 13.2 Initial target budgets (to validate, not assume)

| Metric | Initial target |
|---|---:|
| Full rigged actors | 32 default configurable cap |
| Medium rigged actors | Profile and cap separately |
| Far actors | Existing thin-instance path |
| Actor creation | No duplicate actor for same entity ID |
| Render-loop allocations | No avoidable per-actor object/map/array allocation in hot path |
| GLB load | One-time load per observer scene; no per-human network fetch |
| Picking | Correct for full rig, medium rig, and capsule LOD |
| 1080p frame time | Record baseline and new cost; no unexplained regression at current population |

Do not claim 60fps at 1,000 animated humans until measured on reference hardware. The expected result is a mix of visual LOD tiers.

### 13.3 Profiling

Record at least:

- Total human count.
- Full-rig actor count.
- Medium-rig actor count.
- Far/capsule count.
- Visible actor count.
- Active animation group count.
- Asset load duration and GLB size.
- Average and p95 frame time before/after the feature.
- CPU time spent in actor update and animation update where measurable.
- Draw calls and active skeleton count if available through Babylon instrumentation.

## 14. Appearance variation and identity

Use a stable, deterministic appearance seed derived from the world/entity identity. Do not use `Math.random()` on every snapshot or actor creation.

Potential variation dimensions:

- Skin palette from a small inclusive palette.
- Hair style/colour.
- Clothing/cloth colour and pattern.
- Body build within a narrow range.
- Optional simple accessory or tool prop when justified by inventory/activity.
- Age-stage scale/model variant.

The same entity ID must produce the same visual appearance after refresh, resync, or scene reconstruction. If appearance is derived from genome values, map them gently to visual variation only; do not imply that visual traits determine intelligence, social role, or capability. An explicit appearance seed or a stable hash of entity ID is acceptable for the initial version.

Do not persist cosmetic state in the simulation database unless there is a deliberate future requirement for user-editable or historically persistent appearance. For the current observer, stable derivation from entity ID is sufficient.

## 15. Configuration and user controls

The first milestone should work without adding a large settings surface. Provide a small set of client-side settings with sensible defaults:

- Enable animated humans (default on when asset loaded).
- Character detail/LOD mode: automatic, performance, quality.
- Maximum full-rig character count (default 32; tuneable).
- Enable interaction gestures (default on).
- Enable event reactions (default on).
- Character animation volume is not relevant here; audio is a separate subsystem.

Persist settings using the existing browser UI settings pattern if one exists. Do not add server configuration for visual preferences unless the repository's current config model requires it.

When the asset is missing, invalid, or disabled, fall back to the current thin-instance human capsule renderer.

## 16. Implementation plan

Implement in small, testable phases. Do not combine all asset, protocol, renderer, and interaction work into one large change.

### Phase 0 - Repository audit and asset contract

**Tasks**

1. Re-read `docs/spec.md`, `docs/plan.md`, and `docs/simulation-model.md`.
2. Trace the current path that creates `MoverDto` and sends `ServerMessage::Frame` from the host.
3. Confirm how movement targets, activities, activity targets, and `since_tick` are represented in ECS and snapshots.
4. Check how the current world renderer is tested and how e2e tests attach/pick entities.
5. Establish GLB asset directory, model scale, root orientation, skeleton naming, and clip naming contract.
6. Create an asset manifest and a placeholder/prototype GLB or a minimal local rigged test asset.
7. Record asset licence and source before using any downloaded character/animation pack.

**Deliverables**

- Asset production checklist.
- `manifest.json` schema and first manifest.
- A validated prototype GLB with at least `idle` and `walk`.
- Baseline performance measurements for the capsule-only renderer.

**Acceptance**

- The GLB loads in a standalone Babylon test scene.
- The model stands upright with feet on the ground and faces +Z.
- `idle` and `walk` play correctly without root motion.
- Asset licence/source is documented.

### Phase 1 - Asset loader and one animated actor

**Tasks**

1. Add `@babylonjs/loaders` at the same version as `@babylonjs/core`.
2. Implement `HumanAssetLibrary` to load and validate the GLB once.
3. Implement `HumanActor` with root transform, skeleton, animation groups, clip lookup, blending, and disposal.
4. Instantiate one human from a snapshot and display it instead of its capsule.
5. Retain the capsule as a fallback if asset loading fails.
6. Confirm actor picking resolves to the correct entity ID.

**Deliverables**

- One rigged actor in the real Srishti scene.
- Typed asset manifest/validation errors.
- Unit or integration test for asset loading and missing-asset fallback.

**Acceptance**

- At least one human renders as a rigged model.
- The character can idle and walk independently of other actors.
- Clicking the model selects the correct human.
- Scene disposal releases actor and asset resources.
- No Rust simulation behaviour changes are required.

### Phase 2 - Actor manager, snapshot reconciliation, and LOD fallback

**Tasks**

1. Implement `HumanActorManager` with entity-ID registry.
2. Reconcile actors against snapshots without duplication.
3. Remove actors missing from a new snapshot.
4. Integrate the current position interpolation into actor root transforms.
5. Keep animals/resources/structures on their existing rendering paths.
6. Implement far LOD using the current capsule thin-instance group.
7. Ensure selection/follow/camera operations work across LOD changes.

**Deliverables**

- Multi-human actor lifecycle management.
- LOD manager with a configurable full-rig cap.
- Picking/selection parity with the old capsule renderer.

**Acceptance**

- Multiple humans have independent skeletons and animation states.
- Reapplying the same snapshot does not duplicate actors or reset all animations.
- Birth/death resync creates/removes the correct actor exactly once.
- Far actors use the existing capsule group and remain selectable.
- Follow-camera tracks the same entity across LOD changes.

### Phase 3 - Protocol activity updates and core animation state machine

**Tasks**

1. Extend `MoverDto` with compact optional activity presentation fields.
2. Update the host frame builder to populate the fields from authoritative ECS state.
3. Update the TypeScript protocol mirror and test fixtures.
4. Implement `HumanAnimationResolver` as a pure mapping layer.
5. Add activity-state updates to `WorldScene.applyFrame()` / `HumanActorManager`.
6. Implement transitions and loop/one-shot rules.
7. Use movement target/position delta to distinguish travelling from working at a target.
8. Map all current `ActivityKind` values to an animation or explicit fallback.

**Minimum clips**

`idle`, `idle_look_around`, `walk`, `run`, `sit_down`, `sit_idle`, `stand_up`, `lie_down`, `sleep_loop`, `wake_up`, `eat`, `drink`, `forage_pick`, `pickup_ground`, `craft_kneel`, `build_work`, `talk_gesture_a`, `talk_gesture_b`, `listen`, `teach_explain`.

**Deliverables**

- Rust + TypeScript protocol update.
- Activity resolver and mapping tests.
- Working walk/idle/sleep/eat/drink/gather/craft/build/social animations.

**Acceptance**

- Activity changes are reflected without requiring a new snapshot.
- All current human activities have a tested animation mapping/fallback.
- Animation clips do not restart every frame.
- Pause stops root movement and applies the defined paused-animation policy.
- Max-speed mode never causes extreme gait playback or render instability.
- Existing host/browser protocol tests pass.

### Phase 4 - Interactions and contextual gestures

**Tasks**

1. Implement target resolution using `Activity.target`.
2. Add smooth facing toward other humans and work targets.
3. Implement two-person socialise/court talk-listen coordination.
4. Add teacher/learner animation roles using current `taught` events and/or activity data.
5. Add contextual gather/build/craft gestures.
6. Add interaction thresholds, timeout/target-loss fallback, and deterministic phase variation.
7. Add optional simple hand-held props only when state confirms them.

**Deliverables**

- `HumanInteractionResolver`.
- Talk/listen and teach/listen interactions.
- Target-facing and approach-to-interaction behaviour.

**Acceptance**

- Two humans involved in a social interaction visibly face each other when in range.
- The interaction uses different talk/listen poses rather than identical loops.
- Characters walk while travelling and switch to action poses when they arrive.
- Missing/despawned targets do not throw errors or leave actors stuck in a gesture.
- The renderer does not move authoritative actor root positions to force interaction alignment.

### Phase 5 - Broad animation catalogue and life stages

**Tasks**

1. Expand the asset to include survival, crafting, construction, social, posture, and reaction clips.
2. Add logical clip aliases and fallback groups in the manifest.
3. Add age-stage presentation from authoritative birth tick and world clock.
4. Add child/infant variants if the chosen rig can support them cleanly.
5. Add elder visual variations.
6. Add event reactions for selected existing history events.
7. Add death presentation only as a short-lived visual object after the death event, with bounded cleanup.
8. Add animation tests for interruption and missing optional clips.

**Deliverables**

- Full current-feature animation catalogue.
- Stable human appearance variants.
- Lifecycle and event reactions.

**Acceptance**

- All currently implemented human activities have an appropriate visual treatment.
- The renderer does not show a future activity that has not been implemented in the simulation.
- Visual appearance is stable across refresh/resync.
- Dead actors are not retained as active/pickable entities.
- Event reactions never change simulation state.

### Phase 6 - LOD tuning and scale validation

**Tasks**

1. Profile full-rig and medium-rig actor costs.
2. Tune distance/screen-size thresholds and hysteresis.
3. Tune full-rig actor budget and visible interaction priority.
4. Stop or reduce animation updates for off-screen actors.
5. Verify resource sharing and disposal to avoid GPU/CPU memory growth.
6. Run population benchmarks using representative scenes.
7. Document measured results and recommended browser/hardware profile.

**Deliverables**

- LOD policy and performance report.
- Configurable animation budget.
- Performance regression test or repeatable benchmark procedure.

**Acceptance**

- No major memory growth during a long observer session with repeated snapshots/reconnects.
- Actor registry count matches the latest snapshot's human count, plus only bounded temporary event visuals.
- At target population sizes, far actors continue using thin instances.
- Frame-time impact is measured and documented.
- Existing M6b scale goals are not weakened without an explicit owner decision.

### Phase 7 - Polish, controls, and documentation

**Tasks**

1. Add minimal quality/performance settings.
2. Add a debug overlay showing actor counts by LOD and current animation for the selected human.
3. Add an animation preview/test page or developer-only test scene if useful.
4. Document how to add or replace a model and animation clip.
5. Document asset source, licence, Blender export settings, and manifest updates.
6. Update repository `README.md` and `docs/plan.md` with the delivered milestone.

**Acceptance**

- A developer can add a clip by updating the asset and manifest without changing the simulation engine.
- A developer can diagnose missing clips and actor LOD decisions.
- Users can disable animated characters or select a performance preset.
- Fallback capsules work when models fail to load.

## 17. Testing strategy

### 17.1 Pure unit tests

Test the animation resolver without Babylon.js:

- Every current `ActivityKind` maps to a clip or intentional fallback.
- `flee` resolves to run even when normal locomotion is also active.
- `sleep` resolves to lie-down/sleep loop and does not resolve to walk while stationary.
- A travelling actor walks before playing its work/social clip.
- Social activities with a valid target produce a target-facing instruction.
- Missing targets fall back safely.
- Repeated frames with the same activity start tick do not request clip restart.
- New activity start tick allows a new one-shot to play.
- Unknown optional clip name uses fallback.
- Life-stage calculation matches simulation thresholds.

### 17.2 Babylon integration tests

- Load one GLB and validate skeleton/required clips.
- Instantiate two actors; playing an animation on one does not change the other.
- Reconcile a snapshot twice; actor count is unchanged.
- Remove an entity from the snapshot; its actor resources are disposed.
- Click a rig mesh; the correct entity ID is selected.
- Change LOD; entity ID, selection, root position, and appearance remain stable.
- Missing/corrupt asset falls back to the capsule representation.
- World pause stops movement and follows the defined animation freeze policy.
- Accelerated/max-speed modes do not cause extreme playback ratios.

### 17.3 Protocol and host tests

- Rust `MoverDto` serialises the new optional fields correctly.
- Old frame JSON without new optional fields still deserialises.
- Host frame builder reports the current activity and target for humans.
- TypeScript protocol fixtures accept both old and new frames.
- A change in activity appears in the next frame without a snapshot resync.
- Existing SQLite/PostgreSQL simulation and persistence tests remain unchanged and pass.

### 17.4 End-to-end scenarios

Create or use a deterministic test world and verify:

1. Human stands idle, walks to water, drinks, then resumes movement.
2. Human walks to a resource, gathers it, and leaves.
3. Human builds a shelter and switches from walk to build animation at the site.
4. Two humans approach, face one another, and alternate talk/listen poses.
5. A person sleeps in a shelter, then wakes and walks away.
6. A teacher and learner show a teaching/listening visual interaction when the simulation records teaching.
7. A birth adds a new human actor after resync.
8. A death removes the human from the active registry and optionally displays a bounded death cue.
9. Selecting/following a human remains functional before and after LOD changes.
10. Pause, resume, 1x, accelerated, and max-speed controls remain visually coherent.
11. Disconnect/reconnect and repeated snapshots do not duplicate actors or reset every animation.

## 18. Observability and developer diagnostics

Add a developer-only diagnostic view or console summary containing:

- Human count in current snapshot.
- Actor registry size.
- Full/medium/far LOD counts.
- Number of active skeletons and animation groups.
- Selected actor ID, resolved animation, activity, and target ID.
- Current animation budget and whether an actor is downgraded by budget.
- Asset load state and missing clip warnings.
- Number of temporary event visuals awaiting cleanup.

Log asset errors once, with the asset and clip name. Avoid logging every frame or flooding the browser console when an optional clip is missing.

## 19. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Full skeletal animation becomes expensive at higher population | LOD tiers, full-rig cap, off-screen update reduction, profiling. |
| Imported clips use different skeletons | Standardise on one skeleton; retarget/normalise in Blender before export. |
| Root motion conflicts with simulation interpolation | Strip/disable root motion; simulation position owns the actor root. |
| Activity changes are not sent after snapshots | Extend compact mover/frame state and test it end to end. |
| Characters face the wrong direction | Define +Z forward contract and validate in a standalone scene. |
| Talk gestures play while actors are still far apart | Gate stationary interaction clips on target validity and interaction distance. |
| Actors jitter while facing moving targets | Smooth yaw, apply thresholds, and use stable target positions. |
| GLB loading fails and the world becomes unusable | Retain capsule fallback and report asset diagnostics. |
| Repeated snapshots leak meshes/skeletons | Idempotent reconciliation and explicit disposal tests. |
| Random appearance changes after reconnect | Stable entity-derived appearance seed. |
| Asset licence is unsuitable | Record provenance/licence before committing assets. |
| Visual actions imply unsupported simulation rules | Keep presentation cues tied to existing activity/events; future features remain deferred. |

## 20. Definition of done

The first complete delivery is done when:

- A rigged low-poly human GLB is loaded once and reused for multiple human entities.
- Each near-camera human has an independently controlled skeleton and animation groups.
- The human capsule remains available as the far-distance LOD and asset-load fallback.
- Every current human `ActivityKind` has an explicit animation mapping or documented fallback.
- Walking, running, idle, sleeping, eating, drinking, gathering, crafting, building, and socialising can be observed in the real Srishti world.
- Activity changes are streamed to the browser without full snapshot polling.
- Two-person talk/listen interactions work using authoritative targets and proximity.
- Picking, selection, follow-camera, snapshots, resync, pause, speed, and reconnect still work.
- Animation state is presentation-only and has no effect on simulation rules, persistence, determinism, or LLM usage.
- LOD and performance measurements are available, and full skeletons are not instantiated for every distant human by default.
- Tests and documentation are updated.

## 21. Coding-agent instructions

When implementing this document:

1. Read this file together with `README.md`, `docs/spec.md`, `docs/plan.md`, and `docs/simulation-model.md`.
2. Inspect the current `main` branch code rather than assuming the baseline descriptions in this document are still exact.
3. Trace the Rust frame-construction path before changing `MoverDto`; update Rust and TypeScript protocol mirrors in the same change.
4. Keep simulation logic and character presentation strictly separated. Do not add simulation behaviours just to trigger an animation.
5. Implement one phase at a time. Do not jump directly to the full catalogue before proving one rigged model, independent instances, picking, activity updates, and fallback.
6. Do not add a runtime dependency on Blender, Mixamo, an LLM, or an external asset service. Runtime assets must be local and versioned with the application.
7. Do not add unlicensed or provenance-unknown assets.
8. Preserve existing human capsule rendering until the full rig and fallback path are tested.
9. Run the repository's relevant checks after each phase:
   - `pnpm --filter @srishti/web typecheck`
   - `pnpm --filter @srishti/web test`
   - `pnpm --filter @srishti/web build`
   - `cargo test --workspace` when Rust protocol/host code changes
   - Existing observer e2e test with a running host serving `apps/web/dist`
10. Update `docs/plan.md` only after a phase is complete and its acceptance criteria pass. Record any deferred items and measured performance results.
11. Do not claim a phase is complete based only on compilation. Demonstrate the actual animation and interaction in the browser observer.

## 22. Repository files expected to change

The exact file list depends on implementation details, but likely touchpoints are:

| File/path | Expected change |
|---|---|
| `apps/web/package.json` | Add matching `@babylonjs/loaders` dependency. |
| `apps/web/public/assets/characters/human/` | Add GLB asset(s), manifest, and asset documentation. |
| `apps/web/src/world3d/scene.ts` | Integrate actor manager, update actor transforms, preserve selection and scene lifecycle. |
| `apps/web/src/world3d/controller.ts` | Forward world events to visual event handling; keep snapshot/frame routing. |
| `apps/web/src/world3d/human/*` | New character asset, actor, manager, resolver, interaction, LOD, and tests. |
| `crates/srishti-protocol/src/lib.rs` | Add compact optional actor visual fields to `MoverDto` if confirmed necessary. |
| Host frame builder (locate during Phase 0) | Populate current activity/target/start tick in mover frames. |
| `apps/web/src/net/protocol.ts` | Mirror the Rust protocol additions. |
| Protocol/host tests | Cover optional fields and live activity updates. |
| `docs/plan.md` | Record the new animation/rendering milestone after delivery. |
| `README.md` | Document asset pipeline and character visual requirements after delivery. |

## 23. Suggested milestone naming

Use a distinct milestone so this work does not get mixed into the existing simulation milestones:

**M6b-H: Animated humanoid observer**

This is a visual sub-milestone of the existing rendering-at-scale work. It must not change the authoritative simulation model or block headless simulation runs. The host should continue to run normally when no browser is connected and must not need to load character assets.

---

## Appendix A - Minimum GLB animation manifest example

The manifest is a logical mapping layer. Its exact schema can be finalised in Phase 0, but it should support required clips, optional clips, aliases, loop behaviour, fallback, and asset versioning.

```json
{
  "schemaVersion": 1,
  "assetId": "srishti-human-adult",
  "assetVersion": "1.0.0",
  "model": "human-adult.glb",
  "forwardAxis": "+Z",
  "upAxis": "+Y",
  "rootAtFeet": true,
  "requiredAnimations": ["idle", "walk"],
  "animations": {
    "idle": { "clip": "Idle", "loop": true },
    "idle_look_around": { "clip": "Idle_LookAround", "loop": true, "fallback": "idle" },
    "walk": { "clip": "Walk", "loop": true },
    "run": { "clip": "Run", "loop": true, "fallback": "walk" },
    "sleep_loop": { "clip": "Sleep_Loop", "loop": true, "fallback": "idle" },
    "talk_gesture_a": { "clip": "Talk_A", "loop": true, "fallback": "idle" },
    "talk_gesture_b": { "clip": "Talk_B", "loop": true, "fallback": "talk_gesture_a" },
    "listen": { "clip": "Listen", "loop": true, "fallback": "idle" },
    "craft_kneel": { "clip": "Craft_Kneel", "loop": true, "fallback": "kneel_idle" },
    "build_work": { "clip": "Build_Work", "loop": true, "fallback": "craft_kneel" }
  },
  "source": {
    "creator": "REPLACE_WITH_CREATOR",
    "sourceUrl": "REPLACE_WITH_SOURCE_URL",
    "license": "REPLACE_WITH_LICENSE",
    "attribution": "REPLACE_WITH_ATTRIBUTION"
  }
}
```

## Appendix B - Suggested development demonstration

Before declaring the first release complete, record a short browser capture showing the following sequence in one running Srishti world:

1. Several capsule humans are replaced by low-poly rigged characters near the camera; distant humans remain capsules.
2. One character walks to a resource node and performs a gathering animation.
3. Another character walks to a shelter and performs a building animation.
4. Two characters approach each other, turn toward one another, and alternate talk/listen gestures.
5. A character goes to sleep and wakes when its activity changes.
6. Select and follow one character; then zoom out until it changes to a capsule and zoom back in until it returns to the rigged model.
7. Pause and resume the simulation; the character positions remain authoritative and do not drift.
8. Trigger a snapshot resync and show that actors do not duplicate or reset unnecessarily.

This demonstration is the practical proof that the asset pipeline, protocol, animation state machine, interaction system, and LOD are integrated rather than existing as disconnected prototypes.
