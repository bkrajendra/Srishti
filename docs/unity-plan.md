# Unity world client: requirements and plan

Version 4, 2026-12-15. Status: phase 0 done 2026-12-15 (68b0786); phase 1 done 2026-12-15 (d7a8825, 72 tests, CI job `unity-core`); phase 2 done 2026-12-15 (ea4fc71, b53fc24; 93 tests); phase 3 done 2026-12-15 (68d8132; 123 tests); phase 4 part 1, ground, done 2026-12-16 (b2ac1d4; 127 tests); part 2, water, next.

Phase 2 notes: Medium tier, 304 × 304 world, land and water only: 8 to 9 ms a frame at 1080p on the GTX 1050 Ti. Terrain uses ordinary (not instanced) drawing because instanced terrain drew nothing or no sunlight in the Windows player; revisit in phase 10. A 304 world takes 6 to 8 s to appear with one stutter of about 0.4 s. Ponds the simulation puts on steep slopes look like pits; improve in phase 4. New worlds default to 96 × 96 tiles. Screenshots in `docs/unity-screens/`.

Phase 3 notes: 304 world, 490 movers, Medium, 1080p on the GTX 1050 Ti: 9.4 ms a frame on the map view, 12 ms following (worst frame 55 ms). The view filter cut movers sent from 490 to 116 up close. A click costs 20 to 30 ms on that world. Selecting buildings and settlements is untested (the test worlds had none yet).

Phase 4 part 1 notes: eight CC0 Poly Haven ground sets (listed in `Art/LICENSES.md`, originals kept outside the repo on the Windows PC), packed into two textures (45 MB in Git LFS). 304 world at 1080p on the GTX 1050 Ti: 5.7 to 10.5 ms a frame on Medium, 6.0 to 11.0 ms on High, 99 % of frames under 16 ms; 568 MB of VRAM in use on Medium. The first load can freeze one frame for up to 1 s (shader warm-up). Ground beyond the map edge is still flat grey (part 5).

Phase 1 notes: recorded fixtures cover 31 of 63 event kinds (the rest are checked by name against the Rust sources). The host re-sends a building only when it starts, finishes, falls to ruin or is harvested, so wear, stock and crop growth in between need an HTTP fetch, or a host change, when fields and buildings are drawn.

## 1. Goal

Srishti gets a second observer: a desktop Unity client in `apps/unity` that renders the same live world as the browser observer, aiming for a **photorealistic world**. It connects to a running `srishti-host` exactly as the browser does and adds nothing to the simulation.

The direction is set in three steps:

1. **World first.** Land, mountains, water, trees, grass, stones and rock, lit and shaded towards photorealism. This is the focus of this plan.
2. **Life on it.** The existing human and animal models, exported from their Blender projects as FBX, animated from the simulation's activities.
3. **Realistic beings, later and gradually.** High-quality humans and animals close to real ones, replacing the current models step by step without code changes.

### 1.1 Fixed constraints

- The Rust simulation engine, host and protocol are not changed for this client.
- The Babylon.js observer in `apps/web` stays and keeps working; the two clients live side by side.
- The client never advances time, never owns state, and closing it changes nothing on the host.
- Every visual is derived from protocol v2 data (`crates/srishti-protocol`) plus deterministic, seed-based detail that cannot contradict it (section 2.7).

### 1.2 Summary

| | |
|---|---|
| Location | `apps/unity` (Unity project root) |
| Engine | Unity 6.7 LTS (`6000.7.x`), Universal Render Pipeline, Universal 3D template |
| Target | Windows x64 desktop; macOS later from the same project |
| Asset formats | FBX (models, rigs, animation) exported from Blender; PNG/TGA/EXR textures; no GLB, no `.blend` inside the project |
| Effort | About **43.5 working days** (range 36 to 52) for phases 0 to 12 |
| Milestones | Live photoreal-direction landscape you can fly over: day **20**. World with people and animals, basic controls: day **27**. Full UI, audio, performance, CI: day **43.5** |

## 2. Technical decisions

### 2.1 Unity 6.7 LTS

The current LTS (released 9 Dec 2026, two years of fixes, [Unity blog](https://unity.com/blog/unity-6.7-lts-is-now-available)) and the last Unity 6 release. Unity 7 (expected early 2027) moves to CoreCLR and drops domain reloads, so the project runs with **Enter Play Mode Options, domain reload off** from day one and avoids Mono-specific code. The project stays on 6.7 LTS until Unity 7 is proven.

Editor setup on the Windows PC: Editor `6000.7.x`, **Universal 3D** template, Windows Build Support (Mono, included). Mac Build Support (Mono) only when a macOS build is wanted. IL2CPP (Visual Studio C++ workload) is not needed at first.

### 2.2 Render pipeline: URP, high-end PC tier

**URP**, configured for photorealism on PC. Reasons:

- Unity's render pipeline strategy for 2026 puts all new work into URP; HDRP gets maintenance only, with no new features ([80.lv summary of Unity's strategy](https://80.lv/articles/unity-unveils-2026-render-pipelines-strategy)). The planned URP lighting work is what a photoreal world needs: physical light units, auto exposure, a physical sky with a dynamic sky manager, real-time global illumination and screen-space reflections.
- Srishti is a long-lived project heading to Unity 7. HDRP would give a stronger look today (built-in water system, volumetric clouds) but on a pipeline with no new development, and moving later means redoing every material, light and effect.
- URP also scales down, which matters because the development PC has a 4 GB entry-level GPU.

What URP lacks today and how the plan covers it: water (custom Shader Graph in phase 4), volumetric clouds and fog (skybox clouds and height fog first, a custom volumetric pass later), physically based sky (procedural sky now, Unity's physical sky when it ships in URP).

Project settings: Linear colour space, Forward+ renderer, HDR, SRP Batcher and GPU Resident Drawer on, soft shadows with 4 cascades, SSAO, Asset Serialization Force Text, Visible Meta Files. Two quality tiers: **Medium**, the performance reference, measured on the development PC (GTX 1050 Ti, 4 GB VRAM): 1080p at 60 fps with a tight texture budget (2K terrain layers, 1K props, compressed, mipmapped); **High**, the visual target for 6 GB+ GPUs (RTX 3060 class): 4K hero textures, more shadow distance and vegetation density, checked when such a GPU is available.

### 2.3 Scale: real metres

1 Unity unit = 1 metre. A simulation tile is 10 m, so tile (x, y) maps to world (10x, height, 10y) and a 304 × 304 tile world is 3.04 km square. Terrain heights use the simulation's elevation in metres with a configurable vertical scale (default 1.0). Humans and animals are true size. Readability at map zoom comes from selection rings, labels and optional markers, not from enlarging figures.

### 2.4 Networking: built-in .NET, JSON, protocol v2

- **WebSocket:** `System.Net.WebSockets.ClientWebSocket` on a background task; messages go into a `ConcurrentQueue` that the main thread drains each frame within a time budget.
- **HTTP:** `UnityWebRequest` for entity details, chronicle, LLM calls and models, and for admin POSTs with `Authorization: Bearer <token>`.
- **JSON:** Newtonsoft (`com.unity.nuget.newtonsoft-json`) with converters for the protocol's tagged unions (`type`, `kind`, `act`).
- **Large messages:** a 500-person snapshot is about 3.6 MB; parse it off the main thread and apply it in slices.
- **Stream behaviour** (same as `apps/web/src/net/stream.ts`): reconnect with capped exponential backoff and jitter (0.5 s doubling to 10 s), ping every 20 s, accept only `v == 2`, resync on a `seq` gap, start from the snapshot the host sends first, send `{"type":"view",...}` about once a second when the camera moves.
- **Host address:** default `ws://127.0.0.1:8080/v1/world/stream`, editable in Settings. Watching needs no token; commands need the admin token when the host has one.

### 2.5 Assets and formats

| Asset | Source of truth | Format in Unity |
|---|---|---|
| Human | `srishti-human.blend` on Rajendra's Windows PC | FBX (mesh, 54-bone rig, clips), exported by a Blender export script beside `srishti_export_single` |
| Animals (deer, boar, wolf, rabbit) | `assets/blender/animals/build.py` and `.blend` in the repo | FBX, written by the same script (add an FBX output) |
| Rocks, stones, trees, plants, buildings | Blender projects in `assets/blender/` (own work), or CC0 libraries (Poly Haven, ambientCG) | FBX, PBR textures (PNG/TGA, EXR for HDRIs) |
| Terrain materials | CC0 PBR sets (Poly Haven, ambientCG) or own scans and bakes | Terrain Layers (albedo, normal, mask) |

Rules: Unity imports FBX natively, with Humanoid rigs available for future mocap and retargeting. `.blend` files stay out of `apps/unity` (importing them needs Blender on every machine and in CI). Every third-party asset is recorded in `apps/unity/Assets/Srishti/Art/LICENSES.md` (name, source URL, licence, date fetched, files).

**Licence policy.** No paid or store assets. Only:
- **Own work**: made for Srishti in Blender or by hand, or generated by scripts in this repository.
- **CC0 / public domain** assets, each checked on its own source page before it is added (a library being CC0 overall is not enough).
- **Unity's own packages** from the Unity registry (URP, Shader Graph, Terrain Tools, Cinemachine and so on), which come with the Editor.

Anything with attribution, share-alike, non-commercial or "free for personal use" terms (CC BY, CC BY-SA, CC BY-NC, Asset Store free licences, Fab or Sketchfab standard licences) is not used without the owner's explicit approval for that asset. Water, sky, clouds and wind are custom shaders and scripts, not third-party packages. A CI check fails if a file under `Art/` from outside the repository is missing from `LICENSES.md`.

### 2.6 Terrain and world artefacts

- **Terrain:** Unity Terrain, split into tiles (for example 8 × 8 terrains of 380 m) for culling and streaming. The heightmap is built from the simulation's tile elevations with smooth interpolation, plus deterministic detail noise seeded by the world seed for ridges, gullies and erosion-like breakup.
- **Ground materials:** splat maps from tile terrain kinds (grass, forest floor, rock, clay, hill, mountain), blended across tile edges, with slope and height rules on top: rock on steep slopes, scree at mountain feet, snow above the snow line, wet sand and mud along water.
- **Water:** rivers and lakes from water tiles, shaped by the same heightmap. A URP Shader Graph water with depth colour, normal-map waves, shoreline foam, refraction and reflection probes or SSR.
- **Vegetation:** forest tiles get trees (two or three species first, with LODs and wind), grassland gets grass and small plants (Terrain details or GPU-instanced meshes), density from tile kind and season.
- **Stones and rock:** scattered stones on rocky and hill tiles, rock outcrops and cliffs on mountains, all with LODs.
- **Sky and light:** sun and moon from `minute_of_day`, procedural sky, exposure and tonemapping, height fog, season tints (spring green, autumn colour, winter snow cover) from `season`.

### 2.7 Simulation data versus visual detail

- Where the simulation has an entity, the client shows that entity: a `wood` resource is a stand of trees that thins as it is depleted, `stone`, `clay` and `ore` are visible deposits, `berries` are bushes with fruit, and buildings come from `spawned` records.
- Everything else (scattered trees, grass, pebbles, terrain detail) is decoration, placed deterministically from the world seed and tile coordinates, so every viewer of a world sees the same landscape.
- Decoration never contradicts the simulation: water tiles stay water, decoration keeps clear of entity positions, and nothing that looks solid blocks a route people walk. Figures stand on the terrain via `Terrain.SampleHeight`.

### 2.8 Characters and animation

- **Now:** the existing human and animal models, as FBX, driven by an Animator Controller generated from their clip names. A C# port of `chooseClip` (`apps/web/src/world3d/humans.ts`, `animals.ts`) picks clips from the frame's activity (`a`) and ground speed, and a port of `FrameClock` (`interp.ts`) slides figures between frames.
- **Scale:** near figures are skinned; far figures switch to vertex-animation-texture (VAT) instances baked in the editor, with distance hysteresis. Only figures in or near view animate.
- **Later:** realistic humans and animals replace the prefabs one at a time (section 6). The code addresses figures by prefab per kind, so a new model needs no code change.

### 2.9 UI: UI Toolkit, glass style

UI Toolkit (UXML and USS) for its virtualised `ListView` (500-person lists), tabs, forms, runtime data binding and CSS-like styling that maps onto the web shell (`apps/web/src/ui/shell`). Style: Apple-glass floating panels, flat pills, yellow accent, light text on a dark tint. Backdrop blur uses a blurred, downscaled camera copy from a URP renderer feature sampled by a UI shader; it ships behind a toggle, with plain tinted panels as the fallback. Behaviour matches the web: one flyout at a time, inspector card right, minimap bottom right, playback bar bottom left, auto-fade after 4 s idle, keys H, Space, Esc and 1 to 7.

### 2.10 Camera

Cinemachine 3. Two modes: **overview** (orbit, pan, zoom from treetop height up to the whole world, terrain-aware so it never clips into hills) and **ground** (low, close camera for looking at the landscape and following a person). Follow, centre on selection, whole world and minimap jump. Picking by raycast on terrain, then the nearest entity within a screen radius.

## 3. Project layout

```
apps/unity/
  Assets/Srishti/
    Core/            pure C# (asmdef, noEngineReferences): protocol DTOs, JSON converters,
                     world state store, frame clock, clip choice, terrain sampling, scatter rules
    Runtime/         stream client, terrain builder, scatter, water, figures, camera, audio, picking
    UI/              UXML, USS, controllers
    Art/             Models (FBX), Materials, Shaders (Shader Graph), Terrain layers, LICENSES.md
    Audio/
    Scenes/World.unity
    Editor/          FBX import presets, Animator builder, VAT baker, build script
  Packages/manifest.json
  ProjectSettings/
  Core.Tests/        dotnet test project compiling Assets/Srishti/Core/**/*.cs
  tools/             record-fixtures, sync-audio
  .gitignore
  README.md
```

`Core` has no `UnityEngine` references, so protocol, state, interpolation, clip choice and scatter rules are tested with plain `dotnet test`, in cloud sessions and CI, without a Unity licence. `apps/unity` has no `package.json`, so the pnpm workspace (`apps/*`) ignores it.

## 4. Phases

Days are working days for one developer with Claude, tests included. **Win** marks work that needs the Windows PC (Editor, GPU, Blender project, licence). Time spent sculpting or modelling assets by hand is the owner's and not counted; the days below include finding CC0 assets, checking their licences and making procedural ones.

### Phase 0: Project setup (1 day, Win)
- Install Editor 6000.7 LTS; create `apps/unity` from the Universal 3D template with the Unity CLI; add the Pipeline package so Claude can drive the Editor through a Remote Control session.
- Settings from 2.1 and 2.2; packages: Newtonsoft JSON, Cinemachine, Input System, Test Framework, Shader Graph, Terrain Tools.
- Git: `apps/unity/.gitignore` (Library, Temp, Obj, Logs, UserSettings, Build, Builds, MemoryCaptures, `*.csproj`, `*.sln`, `.vs`), `.gitattributes` (UnityYAMLMerge for `*.unity`, `*.prefab`, `*.asset`, `*.mat`, `*.controller`, `*.terrainlayer`; `*.meta text eol=lf`), every `.meta` committed.
- Git LFS trial (section 7).
- **Done when:** the empty scene opens with zero console errors and the project is on `main`.

### Phase 1: Core protocol and world state (3 days)
- Protocol v2 DTOs and converters; typed events for those the UI shows, an `UnknownEvent` for the rest.
- `WorldStore` (snapshot, frames with `movers`, `resources`, `spawned`, `despawned`, `full`; status; event ring buffer) with change notifications; `WorldStream` and `HostApi` per 2.4.
- `tools/record-fixtures`: a Node script that records real envelopes from a host into JSON fixtures.
- **Done when:** `dotnet test apps/unity/Core.Tests` parses every recorded message type and a replayed frame sequence matches a fresh snapshot.

### Phase 2: World foundation (3 days, Win for look)
- Terrain tiles and heightmap from the grid (2.6) at real scale; base splat maps from tile kinds; water surfaces placed from water tiles (flat material for now); sun and sky from the world clock; the client follows the live world.
- **Done when:** a default world appears at true scale, shorelines and hills match the browser observer's map, and day turns to night in step with the host.

### Phase 3: Camera and picking (1.5 days)
- Overview and ground cameras (2.10), view rectangle sent to the host, picking, selection ring with health arc, follow.

### Phase 4: Photoreal world artefacts, first pass (11.5 days, Win)
- **Ground** (2 days): PBR terrain layers, slope, height and shore rules, snow line, macro variation so large areas don't tile visibly.
- **Water** (3 days): custom Shader Graph water per 2.6: depth colour, layered normal-map waves, shoreline foam, refraction, reflections, gentle flow along rivers.
- **Vegetation** (3.5 days): two or three tree species made in Blender (geometry nodes or Sapling, with CC0 bark and leaf textures) with LODs, a custom wind shader, grass and ground plants, seeded scatter by tile kind, season colour.
- **Stones and mountains** (1.5 days): stone scatter, rock outcrops and cliffs with LODs, mountain rock and snow materials.
- **Light and atmosphere** (1.5 days): exposure, tonemapping, height fog, SSAO, shadow cascades, reflection probes, High and Medium tiers.
- **Done when:** flying low over the world at noon, dusk and night reads as a natural landscape with no visible tiling, popping or floating objects, and the Medium tier holds 60 fps at 1080p on the development PC within 3.5 GB of VRAM. **Milestone: landscape, day 20.**

### Phase 5: Resources and structures in the world (2 days)
- Resource entities per 2.7 (tree stands that thin, berry bushes, stone, clay and ore deposits), updated from frame `resources`; structure prefabs per recipe (lean-to, brick hut, store, field with crop growth, pen, kiln, workshop, palisade, records house, ruins) as simple, well-lit placeholders until real models exist; settlement rings and names.

### Phase 6: People and animals (4 days, Win)
- FBX export scripts: a Blender text block for the human project on Windows, an FBX output in `assets/blender/animals/build.py`.
- Import presets, prefabs, generated Animator Controllers, the C# `chooseClip` and `FrameClock` ports, unit-tested against the same cases as `humans.test.ts`, `animals.test.ts` and `interp.test.ts`; per-figure size, skin, cloth and coat variation via `MaterialPropertyBlock`; figure pools.
- **Done when:** 100 people and their animals move and act with the right clips and no foot sliding from 1x to 10x.

### Phase 7: First usable client (1 day)
- Minimal HUD (connection, year, season, day, time, speed), play, pause and speed controls, a plain inspector, Windows build. **Milestone: world with life, day 27.**

### Phase 8: Glass UI shell (6 days, +1.5 for backdrop blur)
- Top bar, left rail with seven flyouts (World overview, People, Settlements, Animals and land, History, Minds and spend, Settings), person inspector tabs (Overview, Mind, Life, Skills), settlement card, playback bar, minimap, toasts and banners with the web's rate limits, auto-fade, shortcuts, model assignment, spend cap and population forms. Admin token kept in `PlayerPrefs` (plain text in the user profile, stated in Settings).

### Phase 9: Audio (2 days)
- Mixer groups (Music, Alerts, World); music beds from `playlist.json` with crossfades; alert sounds within the audio plan's budget; positional world sound by landscape (wind on hills, water by rivers and lakes, birds in forests by day, insects at night, crowd near settlements) as sounds become available from `docs/audio-plan.md`.

### Phase 10: Scale and performance (5 days, Win)
- Targets: Medium tier 1080p at 60 fps on the development PC (GTX 1050 Ti, i5-8300H) with a 500-person world (about 1,500 movers) and full scenery, under 3.5 GB of VRAM; High tier recorded on a 6 GB+ GPU when one is available.
- Terrain and scatter streaming by distance, vegetation and rock LODs and impostors for far trees, VAT crowd for far figures, animation only in view, off-thread snapshot parsing, zero steady-state GC allocation. Results recorded in this file.

### Phase 11: Tests, CI and release (3 days)
- CI on every push, no licence: `dotnet test apps/unity/Core.Tests`; C# `PROTOCOL_VERSION` equals `crates/srishti-protocol`; fixtures re-recorded from a freshly built host so a Rust change that breaks C# parsing fails the build.
- Unity tests: EditMode (import presets, Animator builder, scatter determinism), one PlayMode smoke test (start host, connect, snapshot and frame arrive, select a person, open each panel).
- Release: the build takes its version from `[workspace.package] version` in the root `Cargo.toml` and is added to the GitHub release as `srishti-unity-windows-x86_64.zip`, built as chosen in section 8.

### Phase 12: Docs (0.5 day)
- `apps/unity/README.md` (open, run, build, export assets, troubleshoot), README section, plan status.

### Effort

| Phase | Days | Windows PC |
|---|---|---|
| 0 Project setup | 1 | Yes |
| 1 Core protocol and state | 3 | No |
| 2 World foundation | 3 | For look |
| 3 Camera and picking | 1.5 | For feel |
| 4 Photoreal world artefacts | 11.5 | Yes |
| 5 Resources and structures | 2 | For look |
| 6 People and animals | 4 | Yes |
| 7 First usable client | 1 | Yes |
| 8 Glass UI shell | 6 (+1.5 blur) | For look |
| 9 Audio | 2 | For listening |
| 10 Scale and performance | 5 | Yes |
| 11 Tests, CI, release | 3 | Partly |
| 12 Docs | 0.5 | No |
| **Total** | **43.5 (45 with blur)** | |

Range 36 to 52 days. The low end assumes good CC0 rock and ground scans are found quickly; the high end covers more hand-made vegetation and rock work and extra performance passes. Calendar time depends on how often the Windows PC is available, since most phases need it for looking and measuring.

## 5. Protocol compatibility

- Accept only `v == 2`; otherwise stop and show "host speaks protocol vN, this client understands v2".
- Ignore unknown fields; map unknown `kind`, `type` and `act` values to "unknown".
- Treat a frame as complete only when `full` is true.
- Keep Rust, TypeScript and C# in step with the CI version check and fixture tests (phase 11). Generating C# and TypeScript from a JSON Schema of the Rust types (`schemars` derives in `srishti-protocol` only) is the next step if drift becomes a cost. Payloads stay JSON (213 KB/s for 500 people at 10x).

## 6. Roadmap beyond this plan

Estimated when each starts; listed so the architecture leaves room for them.

- **Realistic humans:** high-detail body and head, skin, hair and eye shaders, clothing by era, Humanoid rig, mocap-based animation, children, adults and elders as separate bodies, facial expression from emotions.
- **Realistic animals:** the same for each species, plus fur and herd behaviour detail.
- **Buildings by era:** real models for every structure recipe, weathering from `condition`, ruins.
- **Weather and seasons:** rain, drought haze and dust, snow cover and melt, volumetric clouds and fog.
- **Physical sky and real-time GI** as URP ships them, and Unity 7 once it is proven.

## 7. Version control and large files

- Commit `Assets/`, `Packages/`, `ProjectSettings/` and every `.meta`; never `Library/`. Force Text serialization and UnityYAMLMerge so scenes and prefabs diff and merge. Work goes to `main`.
- Photoreal textures and scanned meshes make **Git LFS necessary** (`*.fbx`, `*.png`, `*.tga`, `*.exr`, `*.psd`, `*.wav`). The repository uses the SHA-256 object format: `git-lfs` 3.4.1 commits LFS files in a SHA-256 repository locally, and on 2026-12-15 a push to GitHub plus a fresh SHA-256 clone and `git lfs pull` (the CI checkout steps) returned the file intact. LFS rules for binary art under `apps/unity` are in the root `.gitattributes`. CI jobs that need the real files add a `git lfs pull` step after checkout. Cloud Claude sessions can't reach `lfs.github.com`, so binary art is committed from the Windows PC.
- Check the GitHub account's LFS storage and bandwidth quota before adding large texture sets.

## 8. CI licence

| Option | Cost | Notes |
|---|---|---|
| **A. Core tests in cloud CI, Unity builds on the Windows PC** (chosen to start) | ₹0 | `dotnet test` covers protocol, state, interpolation, clip and scatter logic; releases need the PC to run a build script |
| B. Self-hosted GitHub runner on the Windows PC | ₹0 | Automatic release builds with the already activated Editor; the PC must be on; keep the repository private while the runner is attached |
| C. GameCI on GitHub-hosted runners, Personal licence | ₹0 cash | Secrets `UNITY_LICENSE` (contents of `C:\ProgramData\Unity\Unity_lic.ulf`), `UNITY_EMAIL`, `UNITY_PASSWORD` ([GameCI activation](https://game.ci/docs/github/activation/)); the Unity password sits in repository secrets |
| D. Unity Pro seat | about $2,310 a year (about ₹2 lakh) ([pricing](https://unity.com/en/products/pricing-updates)) | Serial activation; required only above $200K revenue or funding |

Plan: A now, B once releases carry the Unity client regularly.

## 9. Risks

| Risk | Mitigation |
|---|---|
| URP water and atmosphere fall short of the photoreal goal | Custom Shader Graph and render passes, improved over time; physical sky when URP ships it |
| Few CC0 assets of the needed quality (trees especially) | Make them in Blender with geometry nodes; CC0 textures only for surfaces |
| A third-party asset turns out to carry other terms | Per-asset licence check and `LICENSES.md`; CI check; replace on doubt |
| Photoreal scenery and 1,500 figures miss 60 fps on the 4 GB development GPU | Medium tier is the measured target; texture and VRAM budget from phase 0; streaming, LODs and impostors, VAT crowd, measured in phase 10 |
| Seeded decoration contradicts the simulation | Rules in 2.7, determinism tests in `Core.Tests` |
| Git LFS with the SHA-256 repository | Trial in phase 0; separate asset repository as fallback |
| Protocol drift between Rust, TypeScript and C# | Version check and fixture contract tests in CI |
| Unity 7 (CoreCLR) upgrade | Stay on 6.7 LTS; no reliance on domain reload |

## 10. Machine and inputs for phase 0

- Windows PC: Srishti clone at `D:\projects\Srishti`; Unity Editor, Unity MCP and the Unity plugin installed. Claude works on it through a Remote Control session in that folder.
- Installed: Unity 6000.7.0f1 LTS (Windows Mono and Web modules; Universal 3D template ready), Unity Personal signed in and active, Unity Hub 4.0.3 (Microsoft Store build), Blender 5.3, Git LFS 3.8.0, Visual Studio 2022 with C++ tools.
- Machine: Intel i5-8300H (4 cores, 8 threads), 24 GB RAM, NVIDIA GTX 1050 Ti 4 GB plus Intel UHD 630, Windows 11 Pro; 57 GB free on D:, where the project and its `Library` live.
- Before phase 0: update the NVIDIA driver (installed 457.49 is years old); install the standalone Unity CLI (`winget install Unity.CLI`), because the Hub's Store build hides its CLI from the terminal; set up Unity MCP with `unity mcp configure` once the project exists.
- Not needed yet: Windows IL2CPP and Mac Build Support modules.
- A 6 GB+ GPU for checking the High tier, when one is available.

## 11. Sources

- Unity 6.7 LTS: https://unity.com/blog/unity-6.7-lts-is-now-available
- Unity render pipeline strategy for 2026 (summary): https://80.lv/articles/unity-unveils-2026-render-pipelines-strategy
- GameCI activation: https://game.ci/docs/github/activation/
- Unity plans and pricing: https://unity.com/en/products/pricing-updates
