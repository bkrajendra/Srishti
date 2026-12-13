# Unity world rendering client: plan

Status: plan only, nothing built yet (2026-12-13). Owner decision (2026-12-13): build a Unity 3D client in a new top-level `unity/` folder, beside the Babylon.js observer in `apps/web`. The Rust engine, host and web observer stay as they are.

## 1. Summary

| | |
|---|---|
| What | A desktop Unity client that connects to a running `srishti-host` exactly like the browser does (WebSocket stream plus HTTP), and renders the world with richer 3D: real lighting, skinned characters, post-processing, 3D sound |
| Where | `unity/` (Unity project root), tests and tools beside it |
| Unity | Unity 6.7 LTS (`6000.7.x`), Universal Render Pipeline, 3D (Universal 3D) template |
| Targets | Windows x64 first; macOS later from the same project (Mono backend) |
| Engine changes | None. One optional, non-behavioural addition later (protocol schema export, section 5.3) |
| Effort | About **29 working days** (range 23 to 34), in 11 phases (0 to 10). A watchable first version (world, people, animals, camera, basic controls) after phase 5, about **13 days** in |

The client is a second window on the same world. It never advances time, never owns state, and closing it changes nothing on the host. Everything it shows comes from protocol v2 (`crates/srishti-protocol`, mirrored for the web in `apps/web/src/net/protocol.ts`).

## 2. Key decisions and why

### 2.1 Unity version: 6.7 LTS

- 6.7 LTS shipped on 9 Dec 2026 with two years of fixes ([Unity blog](https://unity.com/blog/unity-6.7-lts-is-now-available)). It is the last Unity 6 release; Unity 7 (early 2027) moves to CoreCLR and drops domain reloads.
- Stay on 6.7 LTS for this project. To make a later move to 7 cheap: turn **Enter Play Mode Options** on with domain reload off from day one (no static state that relies on reloads), and run Project Auditor's CoreCLR checks once before any upgrade.
- The Built-in pipeline is removed in 6.7, so URP or HDRP is the real choice anyway.

**Your machine:** "Unity 2D" means the 2D template (URP with the 2D Renderer) was used, not a separate product. Phase 0 checks which Editor is installed (`unity editors list`). Needed:
- Editor `6000.7.x` LTS (install through Hub or `unity install`; skip 6000.5.0 to 6000.5.2, which can't run the Pipeline package the Unity plugin uses).
- Template: **Universal 3D** (`unity projects create ... --template 3d`), not 2D.
- Modules: **Windows Build Support (Mono)** comes with the Windows Editor. Add **Mac Build Support (Mono)** only when a macOS build is wanted. IL2CPP needs Visual Studio's C++ workload; not needed at first.

### 2.2 Render pipeline: URP

URP over HDRP: the look is stylised (flat-coloured tiles, vertex-coloured low-poly figures), the target includes laptops (Iris Xe / M1 class, same as M6b), and URP has the instancing, LOD, decals, post-processing and Shader Graph we need. HDRP would cost frame time and build size for realism the assets don't have.

Project settings: Linear colour space, Forward+ renderer, SRP Batcher on, GPU Resident Drawer on (instanced drawing of the many identical meshes: trees, rocks, buildings), Asset Serialization **Force Text**, Visible Meta Files.

### 2.3 Networking: built-in .NET, JSON, protocol v2

- **WebSocket:** `System.Net.WebSockets.ClientWebSocket` on a background task, messages pushed into a `ConcurrentQueue`, drained on the main thread each frame with a time budget. No third-party socket library is needed for desktop. (A WebGL build would need one; it is out of scope because the browser observer already covers the web.)
- **HTTP:** `UnityWebRequest` (or `HttpClient`) for entity details, chronicle, LLM calls, models, and admin POSTs with `Authorization: Bearer <token>`.
- **JSON:** Newtonsoft (`com.unity.nuget.newtonsoft-json`, a Unity package). `JsonUtility` can't read tagged unions (`type`, `kind`, `act`), which the protocol uses everywhere. Custom converters map `ServerMessage.type`, `Body.type` and `EventKind.kind`.
- **Big messages:** a 500-person snapshot is about 3.6 MB. Parse it off the main thread, then apply on the main thread in slices so the first frame doesn't stall.
- **Behaviour copied from `apps/web/src/net/stream.ts`:** reconnect with capped exponential backoff and jitter (0.5 s doubling to 10 s), ping every 20 s, reject envelopes whose `v` isn't 2 with a clear banner, resync on a `seq` gap, always start from the snapshot the host sends first, send `{"type":"view",...}` about once a second when the camera moves.
- **Host address:** default `ws://127.0.0.1:8080/v1/world/stream`, editable in Settings. Watching needs no token. A host bound to a non-loopback address requires `SRISHTI_ADMIN_TOKEN` for commands; reading stays open, so only expose a host on a LAN you trust.

### 2.4 Assets: glTFast at edit time, same GLB files as the web

- Import the existing GLBs (`apps/web/public/models/{human,deer,boar,wolf,rabbit}.glb`) with **glTFast** (`com.unity.cloud.gltfast`, 6.22.0, Unity 6.0+) as editor assets, with Mecanim (Generic) animation import. One export from Blender feeds both clients, and the web's fixes (single vertex-coloured material, deform-only skeleton) carry over.
- A sync script (`unity/tools/sync-models.ps1` and `.sh`) copies them into `unity/Assets/Srishti/Art/Models/`, and a CI step fails if the copies differ from `apps/web/public/models`. The files are small (4.7 MB in all), so copying is simpler than symlinks, which Unity on Windows handles badly.
- **Fallback:** if glTFast's Mecanim clips misbehave with the human's 45 clips (the web viewer had to fold a root mirror into its matrices and flip winding), export FBX from Blender with a second text block beside `srishti_export_single`. Decide in phase 4 after one import test; budget 1 extra day if FBX is needed.
- Check vertex colours in Linear space: the web viewer applied a gamma step; Unity may need the opposite.

### 2.5 Animation: Animator for near figures, VAT crowd for scale

- **Phase 4:** a generated Animator Controller (editor script builds states from the clip names), driven by a C# port of `chooseClip` from `apps/web/src/world3d/humans.ts` and `animals.ts` (same rules: walk cadence matched to ground speed, run when fleeing or hunting, limp when hurt, activity clips from the frame's `a`).
- **Phase 8:** at 500 people plus about 1,000 animals, skinned meshes for everyone won't hold 60 fps on laptop GPUs. Bake the same looping clips into vertex animation textures **in the editor** (the web bakes at load time in `vat.ts`), and draw far figures as GPU instances with a VAT Shader Graph. Near figures (and the selected one) stay skinned. Switch by distance with hysteresis.

### 2.6 UI: UI Toolkit, glass style

UI Toolkit (UXML + USS) over uGUI because the panels are data-heavy: long virtualised lists (`ListView` for 500 people), tabs, forms and runtime data binding, styled with CSS-like rules that map closely to the web shell (`apps/web/src/ui/shell`). uGUI would mean hand-building lists and layout groups.

Glass look (owner's style: Apple glass, flat floating pills, yellow accent):
- USS tokens for radius, tint, border, accent yellow, text contrast; panels float over the world, never docked.
- **Backdrop blur is the one risky part.** UI Toolkit has no `backdrop-filter`. Plan: a URP renderer feature renders a downscaled, blurred copy of the camera image into a RenderTexture, and panels sample it at their screen rectangle through a UI Shader Graph material. Fallback (no extra cost): a darker translucent tint without blur, which is what the web shows under `prefers-reduced-transparency`.
- Keep the web's behaviour: one flyout at a time, inspector card on the right, minimap bottom right, playback bar bottom left, auto-fade after 4 s idle, H hides all, Space pauses, Esc closes, 1 to 7 open panels.

### 2.7 Camera

Cinemachine 3 (Unity package). An orbit-pan-zoom camera over a ground target (RTS style: WASD/edge pan, right-drag rotate, scroll zoom with height-based limits), a follow mode that tracks the selected figure smoothly, "centre on selection", "whole world" and minimap click to jump. Picking by raycast against terrain chunks, then nearest entity within a screen radius (no colliders on 1,500 movers).

### 2.8 World coordinates

Same as the web: 1 Unity unit = 1 tile = 10 m, tile (x, y) maps to (x, height, y), height = elevation × 0.05, water tiles sunk 0.25. Port `HeightField` from `apps/web/src/world3d/terrain.ts` exactly (same triangle split), so figures stand on the drawn surface. Figures keep the web's 5× exaggeration (`HUMAN_SCALE` 0.52 units per metre) at first; revisit once the camera can come close.

## 3. Project layout

```
unity/
  Assets/Srishti/
    Core/            pure C# (asmdef, noEngineReferences): protocol DTOs, JSON converters,
                     world state store, frame clock, clip choice, height field
    Runtime/         MonoBehaviours: stream client, terrain, figures, camera, audio, picking
    UI/              UXML, USS, UI controllers
    Art/Models/      synced GLBs (+ VAT bakes later)
    Art/Materials/   URP materials, Shader Graphs (terrain, water, VAT, glass)
    Audio/           synced music and alert sounds
    Scenes/World.unity
    Editor/          importers, Animator builder, VAT baker, build script
  Packages/manifest.json
  ProjectSettings/
  Core.Tests/        dotnet test project that compiles Assets/Srishti/Core/**/*.cs
  tools/             sync-models, sync-audio, record-fixtures
  .gitignore
  README.md
```

Keeping protocol, state and logic in `Core` (no `UnityEngine` references) means most of the client's logic is tested with plain `dotnet test`, in the cloud container and in CI, **without a Unity licence**.

## 4. Phases

Effort is working days for one developer with Claude, including tests. "Win" marks steps that need Rajendra's Windows machine (Editor, GPU, licence); the rest can be written and unit-tested from a cloud session.

### Phase 0: Setup (1 day, Win)
- Install Editor 6000.7 LTS, Universal 3D template; check the Unity CLI and plugin (`unity --version`, `unity status`), add the Pipeline package so Claude can drive the Editor through a Remote Control session.
- Create `unity/` with `unity projects create`, set Linear, Force Text, Visible Meta Files, Enter Play Mode Options (no domain reload).
- Add `unity/.gitignore` (Library, Temp, Obj, Logs, UserSettings, Build, Builds, MemoryCaptures, `*.csproj`, `*.sln`, `.vs`), `.gitattributes` entries (UnityYAMLMerge for `*.unity`, `*.prefab`, `*.asset`, `*.mat`, `*.controller`; `*.meta text eol=lf`), commit with every `.meta`.
- Packages: glTFast, Newtonsoft JSON, Cinemachine, Input System, Test Framework.
- **Done when:** the empty URP scene opens clean (zero console errors) on Windows and the project is on `main`.

### Phase 1: Core protocol and world state (3 days)
- C# DTOs for protocol v2: `Envelope`, `ServerMessage` (snapshot, frame, status, event, error), `EntityRecord`, `Body` variants, `MoverDto`, `TerrainGrid`, `WorldStatus` with `SettlementSummary`, `ClientMessage`. Events: typed for the ones the UI shows, an `UnknownEvent` for any other `kind`, so a newer host never breaks the client.
- `WorldStore`: entities by id, apply snapshot, frames (`movers`, `resources`, `spawned`, `despawned`, `full`), status, events (ring buffer); change notifications for the renderer and UI.
- `WorldStream` with the behaviour in 2.3; `HostApi` for HTTP reads and admin POSTs.
- `tools/record-fixtures`: a small Node script (like `apps/web/e2e/stream-bytes.cjs`) that records real envelopes from a host into JSON fixtures.
- **Done when:** `dotnet test unity/Core.Tests` parses recorded snapshot, frame, status and every event fixture, applies a frame sequence and gets the same entity set as a fresh snapshot.

### Phase 2: Terrain, structures, resources, sky (2.5 days, Win for look)
- Terrain mesh in 64 × 64 tile chunks (one mesh each, vertex colours, flat per tile like `tileColour`, snow line), so chunks cull and the 304 × 304 world stays at about 25 draw calls. Water as a separate surface with a simple URP water Shader Graph.
- Placeholder prefabs per resource kind and per structure recipe (`lean_to`, brick hut, store, field with crop growth, pen, kiln, workshop, palisade, records house, ruins), placed and updated from `spawned` and `resources`. Real Blender models replace them later without code changes (prefab per kind).
- Settlement rings hugging the ground (`HeightField.ring`), name labels.
- Sun and sky from `minute_of_day` and `is_daylight`, season tint from `season`.
- **Done when:** a default world renders with correct heights and colours, buildings appear and finish live, day turns to night.

### Phase 3: Camera, picking and selection (1.5 days)
- Cinemachine rig (2.7), view rectangle sent to the host about once a second, picking, selection ring with health arc (green, amber under 60 %, red under 30 %), follow.
- **Done when:** you can fly anywhere, click a person, and follow them while frames for distant areas drop off.

### Phase 4: People and animals (4 days, Win)
- glTFast import test of `human.glb` and one animal; FBX fallback decision (2.4).
- Prefabs and generated Animator Controllers; C# ports of `chooseClip` (humans and animals) and `FrameClock` with `MAX_SLIDE_TILES`, unit-tested against the same cases as `humans.test.ts`, `animals.test.ts`, `interp.test.ts`.
- Per-figure size (age, strength), skin and cloth tint and coat brightness through `MaterialPropertyBlock`, as the web does.
- Object pools for figures; despawn plays nothing yet (no die clip exists).
- **Done when:** 100 people and their animals walk, run, graze, sleep and work with the right clips and no foot sliding at 1x to 10x.

### Phase 5: First usable version (1 day)
- Minimal HUD: connection state, year, season, day, time, speed; play, pause and speed buttons (admin POSTs); a plain inspector for the selected entity.
- Windows build with `unity build` and a launcher note in `unity/README.md`.
- **Milestone: watchable Unity client, about 13 days in.**

### Phase 6: Glass UI shell, full parity (6 days, Win for look; +1.5 if blur goes in)
- USS theme and tokens; top bar with the ⋯ details; left rail and its seven flyouts (World overview, People, Settlements, Animals and land, History, Minds and spend, Settings); inspector card with person tabs (Overview, Mind, Life, Skills) fetched over HTTP like the web; settlement card tabs; playback bar; minimap (top-down render of the terrain plus settlement and selection markers, drag to move); toasts and celebration banners with the web's rate limits; auto-fade; keyboard shortcuts; model assignment and spend cap forms.
- Admin token kept in `PlayerPrefs` (plain text in the user's registry, same trust level as the browser's local storage; say so in Settings).
- Backdrop blur (2.6) last, behind a toggle.
- **Done when:** every panel in the README's "Browser observer" section has a Unity equivalent and the e2e-style smoke test (phase 9) opens each one.

### Phase 7: Audio (1.5 days)
- Audio Mixer with Music, Alerts and World groups; music beds from `playlist.json` with crossfades; alert sounds with the audio plan's budget (one at a time, cooldown per kind, at most 4 per 30 s, milestones always play); volume and mute in Settings.
- Positional world sound (fire, rain, crowd murmur near settlements) only as sounds exist; Rajendra composes from `docs/audio-plan.md`.
- Sync script copies `apps/web/public/audio` into `unity/Assets/Srishti/Audio`, like the models.

### Phase 8: Scale and performance (5 days, Win)
- Target: 1080p at 60 fps with a 500-person world (about 1,500 movers) on Rajendra's GPU, and a recorded number for an Iris Xe / M1 class machine if one is available.
- VAT bake in the editor and instanced crowd drawing for far figures (2.5); LOD groups for buildings and props (Unity 6 Mesh LOD for imported meshes); chunk culling; only figures in or near view are animated; snapshot parsing off the main thread; per-frame allocation budget (zero GC in steady state).
- Measure with the Profiler and a 30-second capture at 1x and 10x; record results in this file.
- **Done when:** the numbers are recorded and the target holds, or the gap and its cause are written down.

### Phase 9: Tests, CI and release (3 days)
- **CI without a licence (every push):** a `unity-core` job in `ci.yml` runs `dotnet test unity/Core.Tests`, checks the C# `PROTOCOL_VERSION` matches `crates/srishti-protocol`, and checks the synced models and audio match `apps/web/public`.
- **Unity tests:** EditMode tests for importers and the Animator builder, one PlayMode smoke test that starts a host, connects, waits for the snapshot and a frame, selects a person and opens each panel.
- **Builds and release:** the Unity build reads its version from `[workspace.package] version` in the root `Cargo.toml` (the same number that drives `release.yml`) and adds `srishti-unity-windows-x86_64.zip` to the release. How it is built depends on the licence choice (section 6).

### Phase 10: Docs and handover (0.5 day)
- `unity/README.md` (open, run, build, sync assets, troubleshoot), README "Unity client" section and layout row, plan.md status line, memory notes.

### Effort table

| Phase | Days | Needs Windows |
|---|---|---|
| 0 Setup | 1 | Yes |
| 1 Core protocol and state | 3 | No |
| 2 Terrain, structures, sky | 2.5 | For look |
| 3 Camera and picking | 1.5 | For feel |
| 4 People and animals | 4 | Yes |
| 5 First usable version | 1 | Yes (build) |
| 6 Glass UI shell | 6 (+1.5 blur) | For look |
| 7 Audio | 1.5 | For listening |
| 8 Scale and performance | 5 | Yes (GPU) |
| 9 Tests, CI, release | 3 | Partly |
| 10 Docs | 0.5 | No |
| **Total** | **29 (30.5 with blur)** | |

Ranges: best case about 23 days (glTFast clips work first time, no blur, perf target met by culling and LOD before VAT); worst about 34 (FBX fallback, blur, VAT plus extra perf work, CI licence trouble). Calendar time depends mostly on how often the Windows machine is free for Editor and GPU checks, since about half the phases need it.

## 5. Protocol compatibility

### 5.1 Rules for the client
- Accept only `v == 2`; on anything else stop applying messages and show "host speaks protocol vN, this client understands v2".
- Ignore unknown JSON fields; map unknown `kind`, `type`, `act` values to "unknown" instead of failing.
- Never assume a frame contains every mover unless `full` is true.

### 5.2 Keeping three copies in step (Rust, TypeScript, C#)
- CI check that the C# version constant equals `PROTOCOL_VERSION` in `crates/srishti-protocol/src/lib.rs` (cheap and catches the most common miss).
- Recorded fixtures from a real host (phase 1) are the contract tests; re-record them in CI from a freshly built host so a Rust change that breaks C# parsing fails the build.

### 5.3 Later, optional
Generate a JSON Schema from the Rust types (`schemars` derive in `srishti-protocol`) and generate C# and TypeScript types from it. This touches only the protocol crate's derives, not the engine, and is worth it once the C# copy is complete and drift becomes a real cost. Binary encoding stays out until payload profiling asks for it (M6b note: 213 KB/s for 500 people is fine as JSON).

## 6. CI licence: a choice to make

Unity Editor runs in CI need an activated licence. Options:

| Option | Cost | Notes |
|---|---|---|
| **A. Core tests only in cloud CI, Unity builds on your Windows machine** (recommended to start) | ₹0 | `dotnet test` covers protocol, state, interpolation and clip logic. Builds via `unity build` locally, zip uploaded to the release with a small script. Releases depend on you running it |
| B. Self-hosted GitHub runner on your Windows machine | ₹0 | Fully automatic release builds using your activated Editor; the machine must be on during releases. Runner security: this repo is private, keep it that way while a self-hosted runner is attached |
| C. GameCI on GitHub-hosted runners with a Personal licence | ₹0 cash | Needs secrets `UNITY_LICENSE` (contents of `C:\ProgramData\Unity\Unity_lic.ulf`), `UNITY_EMAIL`, `UNITY_PASSWORD` ([GameCI activation](https://game.ci/docs/github/activation/)). Your Unity password sits in repo secrets; Personal activation in CI has broken before when Unity changed licensing; GameCI images can lag a new LTS. Windows IL2CPP needs a Windows runner; Mono builds work from Linux |
| D. Unity Pro seat for CI | about $2,310 a year (about ₹2 lakh), [pricing](https://unity.com/en/products/pricing-updates) | Serial-based activation, most reliable. Only required above $200K revenue or funding |

Unity Personal is free under $200K revenue or funding and is listed for games and entertainment, which fits Srishti today. Recommendation: **A now, B once releases include the Unity client regularly.** C only if fully cloud builds matter more than keeping your Unity password out of GitHub.

## 7. Git setup

- Commit `Assets/`, `Packages/`, `ProjectSettings/` and every `.meta` file; a missing `.meta` breaks references silently. Never commit `Library/`.
- Force Text serialization plus UnityYAMLMerge so scenes and prefabs diff and merge.
- **No Git LFS at first.** Binary assets are small (models 4.7 MB, audio 11 MB, already in plain git for the web). This repo uses SHA-256 object format: `git-lfs` 3.4.1 tracked and committed files in a SHA-256 repo in a local test, but pushing LFS objects to GitHub from a SHA-256 repo is untested, and the CI's manual checkout would need `git lfs pull`. Add LFS only when large binaries (textures, baked VAT, `.blend` files over a few MB) start churning, after a one-file push test.
- Work goes to `main` directly, as for the rest of the repo.

## 8. Risks

| Risk | Mitigation |
|---|---|
| glTFast Mecanim import of the 45-clip human misbehaves | One import test at the start of phase 4; FBX fallback (+1 day) |
| Backdrop blur in UI Toolkit costs too much time or GPU | Behind a toggle, done last; tinted panels without blur are the fallback |
| 1,500 animated figures miss 60 fps | VAT instancing for far figures, animation only in view, measured in phase 8 |
| Protocol drift between Rust, TS and C# | Version check and fixture contract tests in CI (5.2) |
| 3.6 MB snapshot stalls the first frames | Background parse, sliced apply |
| Unity 7 (CoreCLR) upgrade pressure in 2027 | Stay on 6.7 LTS; no domain-reload reliance from day one |
| CI licence breaks | Option A keeps CI independent of Unity licensing |

## 9. Needed from Rajendra before phase 0

1. Output of `unity editors list` (or Hub's Installs page) on the Windows machine, to know whether 6000.7 LTS must be installed.
2. The path of the Srishti clone on Windows, so a Remote Control session can open `unity/` there.
3. Confirm Windows x64 as the first target (macOS later).
4. CI licence choice (section 6); A is assumed until you say otherwise.

## 10. Sources

- Unity 6.7 LTS announcement: https://unity.com/blog/unity-6.7-lts-is-now-available
- glTFast package (latest 6.22.0, Unity 6.0+): https://packages.unity.com/com.unity.cloud.gltfast
- GameCI activation: https://game.ci/docs/github/activation/
- Unity plans and pricing: https://unity.com/en/products/pricing-updates
- Unity agent skills used for this plan: `using-unity`, `new-unity-project`, `unity-cli`, `ui`
