<div align="center">

<h1>Srishti</h1>

<p>
  <a href="https://github.com/bkrajendra/Srishti/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/bkrajendra/Srishti/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/bkrajendra/Srishti/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/bkrajendra/Srishti?label=release&color=f7cf4a"></a>
  <a href="https://bkrajendra.github.io/Srishti/"><img alt="Website" src="https://img.shields.io/badge/website-srishti-f7cf4a"></a>
  <a href="rust-toolchain.toml"><img alt="Rust toolchain" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fbkrajendra%2FSrishti%2Fmain%2Frust-toolchain.toml&query=%24.toolchain.channel&label=rust&logo=rust&color=orange"></a>
  <a href="apps/web/package.json"><img alt="React" src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fbkrajendra%2FSrishti%2Fmain%2Fapps%2Fweb%2Fpackage.json&query=%24.dependencies.react&label=react&logo=react&color=61dafb"></a>
  <a href="apps/web/package.json"><img alt="Babylon.js" src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fbkrajendra%2FSrishti%2Fmain%2Fapps%2Fweb%2Fpackage.json&query=%24.dependencies%5B%27%40babylonjs%2Fcore%27%5D&label=babylon.js&color=bb464b"></a>
  <a href="https://github.com/bkrajendra/Srishti/commits/main"><img alt="Last commit" src="https://img.shields.io/github/last-commit/bkrajendra/Srishti/main"></a>
</p>

<img src="docs/world.gif" alt="A Srishti world seen in the browser observer" width="100%">

</div>

Seed-to-civilization simulator: a persistent, headless world where primitive inhabitants survive, learn and (eventually) build institutions that nobody scripted. The browser is only an observer.

- Product spec: [docs/spec.md](docs/spec.md)
- Implementation plan and milestone status: [docs/plan.md](docs/plan.md)
- Simulation model, clock and durability semantics: [docs/simulation-model.md](docs/simulation-model.md)
- Music, ambience and sound effects brief and the audio roadmap: [docs/audio-plan.md](docs/audio-plan.md)
- Brand guide and video kit (logos, palette, title cards, reel specs, shot list): [docs/brandkit/brand.md](docs/brandkit/brand.md)
- How the land is generated, the rules it follows and their tests: [docs/terrain-generation.md](docs/terrain-generation.md)
- Landing page: [srishti.rajendrakhope.com](https://srishti.rajendrakhope.com/) (source in [site/](site/); also on [GitHub Pages](https://bkrajendra.github.io/Srishti/))
- Live world in the browser: [srishti.rajendrakhope.com/live](https://srishti.rajendrakhope.com/live/) (deployment in [k8s/](k8s/))

## Install a release

Prebuilt downloads need nothing else installed: no Rust, Node or database. Each archive holds the `srishti-host` program, the browser observer in `web/` (served automatically), a launcher, `srishti.example.toml` and a short `README.txt`.

| Platform | Download | Notes |
|---|---|---|
| Windows 10/11, x86_64 | [srishti-windows-x86_64.zip](https://github.com/bkrajendra/Srishti/releases/latest/download/srishti-windows-x86_64.zip) | |
| macOS 11+, Apple silicon and Intel (universal) | [srishti-macos-universal.tar.gz](https://github.com/bkrajendra/Srishti/releases/latest/download/srishti-macos-universal.tar.gz) | not notarised, see below |
| Linux x86_64 | [srishti-linux-x86_64.tar.gz](https://github.com/bkrajendra/Srishti/releases/latest/download/srishti-linux-x86_64.tar.gz) | glibc 2.35+ (Ubuntu 22.04, Debian 12 or newer) |
| Unity desktop client, Windows 10/11 x86_64 | [srishti-unity-windows-x86_64.zip](https://github.com/bkrajendra/Srishti/releases/latest/download/srishti-unity-windows-x86_64.zip) | a 3D viewer only: `Srishti.exe` opens the public world at `https://srishti.rajendrakhope.com/live`; for your own host, set `127.0.0.1:8080` in Settings |

Checksums are in `SHA256SUMS.txt` on the [release page](https://github.com/bkrajendra/Srishti/releases/latest).

**Windows.** Unzip, open the `srishti-v<version>-windows-x86_64` folder and double-click `start.cmd`. If SmartScreen says "Windows protected your PC", choose **More info**, then **Run anyway** (the binary is not code-signed yet). From PowerShell:

```powershell
Expand-Archive srishti-windows-x86_64.zip -DestinationPath .
cd srishti-v*-windows-x86_64
.\start.cmd
```

**macOS.** The build is ad-hoc signed but not notarised, so Gatekeeper blocks it with "cannot be opened because the developer cannot be verified". Clear the quarantine flag once, in Terminal:

```sh
tar xzf ~/Downloads/srishti-macos-universal.tar.gz
cd srishti-v*-macos-universal
xattr -dr com.apple.quarantine .
./start.sh
```

(Or right-click `srishti-host` in Finder, choose **Open**, then **Open** again; after that it runs from Terminal too.)

**Linux.**

```sh
tar xzf srishti-linux-x86_64.tar.gz
cd srishti-v*-linux-x86_64
./start.sh
```

The launcher creates a world on its first run (`./data/srishti.db` inside the folder), runs it and serves the observer; on Windows it also opens the browser. Open **http://127.0.0.1:8080/** once the log says `observer API listening`. Ctrl+C saves and stops; the next start continues the same world. A world keeps running only while the host does (there is no catch-up for time it was stopped).

Manual commands, run inside the unpacked folder (`srishti-host.exe` on Windows):

```sh
./srishti-host --version
./srishti-host init --name Valley --seed 42 --humans 10   # create a world (prints its id)
./srishti-host worlds                                     # list worlds: id, name, seed, tick, paused, speed, owner
./srishti-host run                                        # run the only world; serves the observer at :8080
./srishti-host run --world <id>                           # pick one when there are several
./srishti-host advance --ticks 43200                      # fast-forward 30 simulated days headlessly, then exit
```

To change the port, database, speed or language models, copy `srishti.example.toml` to `srishti.toml` in the same folder (the host reads `./srishti.toml` from the working directory) and see [Configuration](#configuration). `SRISHTI_BIND=0.0.0.0:8080` exposes it on the network, which requires `SRISHTI_ADMIN_TOKEN`. Logs go to stderr, so the output of `init` and `worlds` can be piped. To upgrade, unpack the new release and move the old `data/` folder (and `srishti.toml`) into it; check the release notes for snapshot schema changes.

### How releases are made

`.github/workflows/release.yml` runs on every push to `main` that touches code (not `site/`, `docs/` or Markdown), and on demand from the Actions tab. It reads `version` from `[workspace.package]` in the root `Cargo.toml`, builds the web observer once, then builds the host for Linux x86_64 (on Ubuntu 22.04 for older glibc), Windows x86_64 (MSVC) and macOS (aarch64 and x86_64 merged with `lipo` into one universal binary, ad-hoc signed), and packages each with `web/`, the launcher and the example config.

- If tag `v<version>` does not exist, it creates the tag on the pushed commit and a GitHub Release with the three archives and `SHA256SUMS.txt`.
- If it already exists, it re-uploads the archives to that release, replacing the old ones (`--clobber`). The tag itself stays on the commit that first had that version.

`.github/workflows/unity-release.yml` builds the Unity client for Windows x64 with [GameCI unity-builder](https://github.com/game-ci/unity-builder) (v6.0.1 pinned by commit, game-ci CLI v0.1.83, Linux runner, editor image `unityci/editor:ubuntu-6000.7.0f1-windows-mono-4`) on pushes to `main` that touch `apps/unity` (not `web/`, `Core.Tests/` or `tools/`), the shared sounds in `apps/web/public/audio`, `packaging/unity` or `Cargo.toml`, and on demand. It pulls the Git LFS art (cached between runs to save LFS bandwidth), caches `Library`, stamps the Cargo version into the player, zips it with `packaging/unity/README.txt` as `srishti-unity-windows-x86_64.zip`, waits for release `v<version>` to exist and uploads it there (`--clobber`), adding its line to `SHA256SUMS.txt`. Both workflows keep each other's checksum lines. It needs two repository secrets, `UNITY_EMAIL` and `UNITY_PASSWORD`: a Unity ID login (not a Google, Apple or Facebook sign-in) with two-factor authentication off. GameCI's `personal` licensing method requests a Personal seat with them for each build and returns it afterwards; no `.ulf` file is needed (Unity 6 Hub no longer writes one for Personal seats, and Unity removed manual activation for them). Without the secrets the build is skipped with a warning.

So to cut a new release, bump `version` under `[workspace.package]` (all crates inherit it) and push to `main`. Asset names carry no version, so `releases/latest/download/<asset>` links (used by the landing page) always point at the newest release.

The landing page in `site/` is deployed by `.github/workflows/pages.yml` on pushes that touch `site/`. One-time setup: **Settings > Pages > Build and deployment > Source: GitHub Actions**.

## Status

Milestones **M0a** to **M6a** and the protocol part of **M6b** are done (see [docs/plan.md](docs/plan.md) for details and known gaps):

- **M0a, simulation foundation.** Seeded world generation, a fixed-step `bevy_ecs` simulation with its own clock, SQLite and PostgreSQL persistence behind one contract, and the always-on `srishti-host`.
- **M0b, browser observer.** A Babylon.js view that attaches to the running world. It only watches and sends commands.
- **M1, survival and lifecycle.** Needs, health, emotions and personality drive a utility AI. People forage, hunt, drink, sleep, socialise, pair up, have children with inherited genes, age and die. Animals graze, breed and hunt. An optional nature mode lets the observer cause a drought, a bounty or new herds; using it marks the world as influenced.
- **M2, crafting, learning and construction.** People get ideas from materials or from watching others, then experiment with data-driven recipes that have hidden conditions: stone tools, sun-dried bricks, lean-tos and brick huts. Skills improve with practice, know-how spreads by watching and teaching, and it is lost when the last person who has it dies. Groups gather materials and put up shelters. Movement uses A* pathfinding.

- **M3a, social life.** Directed ties with trust, help and quarrels; reputation; personal memories and a world chronicle; medium-term goals; shared hunts, food and tool sharing; and role labels (gatherer, hunter, craftsperson, builder, teacher, researcher) earned from behaviour and recognition by others, never assigned.

- **M3b, deliberation.** After a loss, a discovery, a quarrel or when their aim runs its course, a person stops to think. A model (the built-in offline `scripted` mind, or Anthropic, OpenAI-compatible, OpenRouter or Ollama models through Rig) proposes a goal and the person it concerns, in the person's own words; the simulation validates it before anything changes. Concurrency, timeouts and a daily token budget bound cost, failures fall back to routine behaviour, and every attempt is recorded in history. Each person can be given their own model from the inspector.

- **M4a, crowding and settlements.** People and animals keep a little personal space and step out of doorways instead of standing on one another. People take the shelter they sleep under as home; where homes cluster, a named settlement is recognised (and can merge or be abandoned). A discovered storage pit lets a settlement keep food in common.

- **M4b, leadership.** Each settlement weighs how much its people need coordinating (size, quarrels, food stored, beds, unfinished buildings). Under enough pressure a respected resident proposes choosing a leader; a few days later every adult resident votes from trust, affinity and reputation, and every count is recorded. The leader holds an office, not a power: it lapses if trust falls, they die or move away, and terms last two years. A new leader deliberates once to set the settlement's priority (fill the stores, build homes, teach, or practise crafts), and residents who trust them lean towards that work. Its thresholds are part of the world config (`governance`; defaults in [docs/simulation-model.md](docs/simulation-model.md)), fixed when the world is created.

- **M5a part 1, seasons and ecology.** A 365-day year with four seasons that change plant regrowth, breeding and winter illness. Each land region supports a share of animals by its area, births slow as it fills, herds and wolf packs keep together, and when a species dies out, newcomers wander in at the map edge. The top bar shows the year and season.

- **M5a part 2, farming and herding.** Settled people who pick bushes that are growing back may get the idea of planting. Fields grow by season, faster by water, and need weeding; ripe ones are picked into the store, and neglected ones go wild. Farmers who see young animals around their fields, or hunters who leave orphans behind, may think of keeping them: they hand-feed young deer and boar until tame, build pens, and the penned herd breeds and is slaughtered for meat. The observer shows fields growing and ripening, pens, tameness and the farming skill.

- **LLM spend cap and model fallback.** A monthly ₹ cap on priced models (from config, `SRISHTI_LLM_MONTHLY_CAP_INR`, or the observer's **Model spend** panel), kept per world across restarts. At the cap only free models still run. When a model times out, errors, is rate-limited, runs out of credits or gives an unusable reply, the next model in the fallback list answers instead, and the failing model rests for a while. Every attempt is audited with its cost and which model actually answered.

- **M5b, production chains, upkeep and property.** New crafts build on each other: cord from fibre, a stone axe from a stone tool, cord and wood (faster wood and building), a digging stick for fields and clay, and fired pots made only at a kiln, which enlarge a store and slow spoiling. Ideas for them come slowly, over years. A workshop and a kiln are production areas: crafts there are quicker, succeed more often and are watched from further away. Tools wear out. Buildings need repair with their own material (bricks for a brick hut); neglected ones fall to ruin and are salvaged for materials. Homes have their own food store for the household; a desperate person may take from someone else's home, and those who see it remember and trust them less. Nobody starts a building whose materials cannot be reached, and one workshop or kiln serves a 45-tile area.

- **M5c part 1, speech.** People go by what they see and are told. They remember food places (who told them, how many tellings from the source, how much they believe it), call out wolves to everyone in earshot so others draw together or move off, and pass on far food places in conversation. News that proves false costs the teller trust. The inspector shows what each person knows of and any warning they heard.

- **M5c part 2, words.** Every person names things with words of their own language. Founders share one; new crafts get new words; children learn from their parents and sometimes mishear; adults pick up each other's words. Groups that rarely talk drift apart over generations, and people who share fewer words teach each other less.

- **M5d, beliefs, rituals and norms.** People explain hardship they keep living through (dry times, sickness, deaths, wolves) with beliefs named in their own words; beliefs grow while the hardship lasts, fade when it ends, and spread in talk and at rites. The bereaved call mournings, strong believers call rites, and those who come grow closer. Norms (share food with kin, leave other homes' stores alone) grow from what people live through and cost a breaker trust with those who hold them. Healers and keepers of rites are recognised from what they do. The inspector shows beliefs, norms and any gathering someone has called.

- **M5e, exchange.** People who are not close kin swap goods when both come out ahead by their own lights (a spare tool for food, clay for berries); kin share instead. Every swap is recorded with its quantities and nothing is created. Rates of food per good are kept per season, a spot where trade keeps happening is recognised as a market, and a good people take mostly to pass on would be recognised as money (none is seeded). Stores keep a ledger of who put food in and who took it out. `GET /v1/world/economy` has the record.

- **M5f part 1, factions and relations between places.** Residents who trust each other form factions. When two factions are at odds, and the place is crowded or the rift is deep, the smaller one leaves with its children for a spot with water and food and builds anew. Settlements keep a standing with each other (hostile, wary, neutral, friendly, allied) from their people's trust, trade and marriages, and the settlement card shows it.

- **M5f part 2, conflict and defence.** Quarrels between people with bad blood, a thief caught by the household and raiders met at a store can come to blows; blows injure and sometimes kill, and those who see a killing, and the dead person's family, trust the killer far less. When a wolf goes for someone, adults nearby run at it and drive it off. A settlement troubled by wolves can build a palisade that wolves will not cross. A hungry place with a hostile neighbour sends its boldest to raid that neighbour's store; raids back and forth become a war, and a quiet year makes peace. Every fight, killing, raid and war is a history event with its cause.
- **Grievances between places.** A place holds it against another when that place's people steal from its homes, fight or kill its people, or raid it, and while near neighbours compete for food in lean times. Grievances fade over months, and a place can turn hostile to a neighbour whose people it still likes one by one. A place that has lost enough people to another stops raiding it, and peace halves grievances on both sides. The settlement card marks a relation "aggrieved".

- **M5g part 1, forms of government and succession.** A clear vote makes a chief; a split vote makes a council; every leader names an heir who takes over if they die; and a place that keeps choosing the last leader's family ends up with a ruling family for life, which still falls if people stop trusting it. Each change of form and each succession is recorded.

- **M5g part 2, law, schools and federations.** A leader declares as rules the norms the people hold; seen breaches go to a hearing that warns, makes a thief pay back, or after a third conviction sends them away for good. A teacher with regular pupils becomes a school that teaches better and carries on after the teacher dies. Settlements that are all allies form a federation.

- **M5h, research and later techniques.** Curious people run deliberate experiments, trying two materials together and keeping notes of what they have tried; that is how copper smelting is found, from ore at the foot of the mountains heated in a kiln. Wheels and carts let one person haul far more, a copper axe outlasts stone ones, and a full store gives someone the idea of a tally stick. Crafts marked into a record house can be learned from it later, even after everyone who knew them has died.

- **M5i, deity mode.** The third intervention mode sends messages, never miracles: a dream or vision to one person, urging a goal or explaining a hardship, and omens during a drought or a time of plenty. People with faith may take it to heart; the curious and patient dismiss it. A believed goal is checked exactly as a deliberation's would be, and every message is recorded with what came of it.

- **M6a, simulation scale.** 1,000 people run at about 6.5 ms a tick on one core (500 at about 3.7 ms), inside the 10 ms budget for 100x speed; the benchmark table is in [docs/plan.md](docs/plan.md#m6a-simulation-scale-spec-241-decision-2-carries-m3-and-risk-items). A large founding population starts as bands of up to 25 at separate camps, every proximity query goes through one shared grid index, each person keeps ties with at most 150 others, and deliberations are capped per simulated day at 10 x the square root of the population (grief, discoveries, quarrels and new leaders always get through). The admin can change the population limits at runtime.

- **Realistic land (sim 0.25.0).** New worlds get broad mountains shaped by erosion instead of spikes: relief grows with map size (up to 320 m), slopes settle under their material's angle (mountain flanks 27° to 39°, none over 45°, against 70° to 75° before), water cuts gullies and floodplains, rivers follow the land downhill from where water gathers, and lakes sit level in real basins. Nine rules, each tested on 18 worlds; details and before/after numbers in [docs/terrain-generation.md](docs/terrain-generation.md). Since sim 0.26.0 rivers cut a branching network of valleys into the ranges (ridges and spurs instead of cones), the highest peaks stand inland, side streams join the river instead of running beside it, and relief is 0.18 × the map width (about 173 m on the default map, 320 m from 178 tiles up).

- **M6b (protocol part), observer stream at scale.** Frames are built from light queries, carry births, deaths and building changes themselves instead of forcing a fresh snapshot, and each viewer gets only what changed in the part of the map it is looking at. A 500-person world at 10x costs about 213 KB/s for the whole map and 40 KB/s for a close view. LOD, culling and the real-GPU frame-rate check are still open.

M5f big-population soaks are done (results in [docs/plan.md](docs/plan.md)): places spread, split and merge, and with grievances between places they now turn hostile, raid each other and go to war. Next: the rest of M6b (rendering). A Unity desktop client in `apps/unity`, beside (not replacing) the browser observer and using the same protocol, is under way (phases 0 to 9: land, water, vegetation, stones, light, buildings, resources, people, animals, the glass interface of the browser observer and sound), planned in [docs/unity-plan.md](docs/unity-plan.md): a photorealistic world first (land, water, trees, rock), then the existing people and animals as FBX, with realistic humans and animals later. Art is self-made or CC0 only. The full M5 and M6 milestone list, a spec gap check and the open owner decisions are in [docs/plan.md](docs/plan.md#roadmap-after-m4-planned-2026-12-10).

## Layout

| Path | Purpose |
|---|---|
| `crates/srishti-domain` | Backend-neutral domain types, versioned snapshot schema |
| `crates/srishti-simulation` | Authoritative ECS world, world generation, fixed-step systems, pathfinding (`nav.rs`) |
| `crates/srishti-simulation/data/recipes.json` | Recipe book: inputs, outputs, skills, hidden conditions, building material bills |
| `crates/srishti-persistence` | Repository contract, SQLite and PostgreSQL adapters, migrations |
| `crates/srishti-protocol` | Versioned HTTP/WebSocket DTOs |
| `crates/srishti-cognition` | Agent runtime: model registry, prompts, reply parsing, Rig backend, offline scripted mind |
| `services/srishti-host` | Long-running host: scheduler thread, checkpoints, lease, Axum API, CLI |
| `apps/web` | Browser observer: React + Vite + Babylon.js (WebGL 2), Tailwind, Zustand, TanStack Query |
| `apps/unity` | Unity 6.7 LTS (URP) desktop client, in progress, rendering the same world towards photorealism beside the browser observer. Done: phases 0 to 9 (project setup; protocol v2 client and live world store, tested with `dotnet test apps/unity/Core.Tests`; land, rivers and lakes at true scale; cameras, picking and follow; CC0 ground, own water shader, trees, plants and rocks from our own Blender scripts, sky, haze and lighting; every building type with its site and ruin, fields that grow, woods that thin, resources that run down, settlement rings and names, all shapes from our own code; men and women in stone-age clothes and animals that walk, work and rest, each with a look of their own; the browser observer's glass interface: top bar, seven panels, person and settlement cards with tabs, minimap, notices, forms for the spend cap, population limits and models, and optional frosted glass; the music beds and notice sounds of the browser observer, and world sound from the land and the hour, with a volume and on/off for all sound, music, notices and the world in Settings; a loading screen on which the Srishti mark grows leaf by leaf). At 0.1x people move at a natural pace; faster than that they glide, as in a time lapse. Try it: start a host, open `apps/unity` in Unity 6000.7, open `Assets/Srishti/Scenes/World.unity`, press Play (connects to the public world at `https://srishti.rajendrakhope.com/live`; a local host such as `127.0.0.1:8080` or another in Settings, or `-srishti-host address` for a built player). Clock controls, the spend cap, population limits and model choice stay hidden until you sign in with the host's admin token under Settings, Admin (a host without a token shows them at once). It also runs in a browser with WebGPU (`Srishti > Build for the web`, served at `/live2/`, see [k8s/README.md](k8s/README.md)). Pausing and changing speed need the admin token if the host has one; Settings keeps it as plain, unencrypted text in your user profile. Keys: 1 to 7 panels, H hide the interface, Space play or pause, WASD, arrows, drag or screen edge to move, right-drag or Alt+drag to turn (a trackpad needs no right button), wheel or two fingers to zoom, click to select, Esc to clear, F follow, G map or ground view, C go to selection, Home whole world, F1 fly camera, T drone tour, Ctrl+Q exit (also a button at the bottom and in Settings), ? the keys card (it opens by itself the first time a world loads, and from the ? button at the bottom). The drone tour (T, the drone button, `-srishti-tour` or `tour.cmd` for the Windows player, `?tour` in the browser) flies the camera by itself in one unbroken, endless flight over villages, people, animals, rivers, woods and mountains, goes to what has just happened, and names each place; [docs/youtube-stream.md](docs/youtube-stream.md) tells how to stream it to YouTube with OBS. On a phone or tablet: drag to move, tap to select, pinch to zoom, twist to turn, slide two fingers to tilt or walk; the interface is drawn larger there, and held upright it stands in one column with the selection as a sheet above the controls. Plan: [docs/unity-plan.md](docs/unity-plan.md) |
| `apps/web/public/audio/music` | Background music beds and `playlist.json` (copied to `dist`, streamed, not bundled) |
| `apps/web/public/audio/ui` | Short alert sounds for live notices (made once with ElevenLabs, committed as MP3) |
| `infra/compose` | PostgreSQL (and optional containerised host) for local use |
| `Dockerfile` | One image: host, built observer and landing page (`ghcr.io/bkrajendra/srishti`) |
| `k8s` | Cluster deployment: landing page at `/`, live observer at `/live/` ([k8s/README.md](k8s/README.md)) |
| `docs/brandkit` | Brand kit for videos and reels; `python docs/brandkit/build.py` rebuilds it from `assets/logo/build.py`, `palette.json` and `cards.json` |
| `packaging` | Release launchers (`start.sh`, `start.cmd`) and the `README.txt` shipped in each archive |
| `site` | Static landing page with the story of a world and a GitHub link. Live view buttons open a viewer choice: high detail Unity web (`/live2/`), low-poly observer (`/live/`) or the Windows desktop client (`srishti-unity-windows-x86_64.zip` from the latest release). The choice can be remembered per device; footer "Change viewer" clears it. Uses the brand kit logo (`site/img/brand`, copied from `docs/brandkit/logo/svg`) and palette. The hero crossfades three Unity landscapes (CSS only, off with reduced motion). Shots come from the Unity client, two as 45° low-poly/Unity splits, rebuilt by `docs/landing/make-shots.py` (served by the host in the cluster, and GitHub Pages) |
| `.github/workflows` | `ci.yml` (tests, e2e), `release.yml` (binaries and GitHub Releases), `unity-release.yml` (Unity Windows client into the release), `unity-web-image.yml` (Unity web build image), `pages.yml` (landing page), `image.yml` (container image to ghcr.io) |

## First run: read this before you start

Things that trip people up the first time, in the order you meet them.

**1. Toolchain.** Rust 1.97.1 is pinned in `rust-toolchain.toml`; `rustup` installs it on the first `cargo` command. You also need Node 22 and pnpm 10 for the browser viewer.

On Windows you also need the MSVC linker: install "Visual Studio Build Tools" with the "Desktop development with C++" workload. If `rustup` fails while installing the toolchain with `os error 145` ("The directory is not empty"), a half-extracted install is in the way, usually because antivirus is scanning files as they unpack. Fix it in PowerShell:

```powershell
rustup toolchain uninstall 1.97.1
Remove-Item -Recurse -Force "$env:USERPROFILE\.rustup\tmp\*"
rustup set profile minimal
# Optional but helps a lot: exclude the Rust folders from Defender real-time scanning
Add-MpPreference -ExclusionPath "$env:USERPROFILE\.rustup", "$env:USERPROFILE\.cargo"   # admin PowerShell
rustup toolchain install 1.97.1    # rustfmt and clippy are added from rust-toolchain.toml on first cargo run
```

**2. Create the world before running it.** `init` creates the database (and the `data` folder) and one world; `run` only opens an existing one and never creates anything. Running `run` first fails with SQLite error code 14 ("unable to open database file"). Run `init` once, then `run` every time after:

```sh
cargo run --release -p srishti-host -- init --seed 42
cargo run --release -p srishti-host -- run
```

`--seed` fixes how the world is generated: the same seed gives the same valley (a river valley between eroded mountain ranges whose tops are impassable, with tributaries and lakes), the same starting people and animals. Terrain is saved with the world, so a world keeps the land it was created with (before sim 0.25.0: spiky; 0.25.0: smooth cones; 0.26.0 on: river-cut ranges); run `init` again for the newest relief. `cargo run -p srishti-simulation --example terrain -- <seed> [size]` previews a seed's map as text (`TERRAIN_DUMP=<file>` also writes the heights and tile kinds as binary). 42 is just the default used in examples and tests; pick any number for a different world. `init` adds a new world each time, so if a database holds more than one, `run` asks you to choose with `--world <id>` (`srishti-host worlds` lists them). Use `--release`: a debug build is much slower.

**3. Config file.** The host reads `--config <path>` or `SRISHTI_CONFIG` if set, otherwise `srishti.toml` in the folder you start it from, otherwise built-in defaults. Copy `srishti.example.toml` to `srishti.toml` in the repo root and start the host from there. The first log line names the file it loaded, or warns that it found none. Check `[database] url`: it must point at the database you ran `init` against (default `sqlite://./data/srishti.db`), otherwise the host looks for your world in a different, empty database.

**4. API keys come only from environment variables**, never from `srishti.toml`. Each model names its variable in `api_key_env` (OpenRouter defaults to `OPENROUTER_API_KEY`). Set it in the same terminal before starting the host, and restart the host after any key or config change:

```powershell
# Windows PowerShell, this terminal only
$env:OPENROUTER_API_KEY = "sk-or-..."
# or permanently (open a new terminal afterwards)
setx OPENROUTER_API_KEY "sk-or-..."
```

```sh
# macOS / Linux
export OPENROUTER_API_KEY=sk-or-...
```

**5. Adding a model (OpenRouter example).** Add this to `srishti.toml`:

```toml
[[cognition.models]]
id = "or-model"                        # your own label, shown in the viewer
provider = "openrouter"
model = "anthropic/claude-haiku-4.5"   # any slug from https://openrouter.ai/models
```

Start the host and look for `model available model=or-model` in the log. `model unavailable ... reason=OPENROUTER_API_KEY is not set` means the key did not reach the host. Then click a person, and pick the model under **Thinks with** in the inspector. To use it for everyone, set `default_model = "or-model"` under `[cognition]`. If the model is missing from that list entirely, the host did not read your config (see step 3). A model marked unavailable is greyed out, and people assigned to it use the default.

**6. Browser viewer.** Build it once, then let the host serve it:

```sh
pnpm install
pnpm --filter @srishti/web build
```

Set `web_dir = "./apps/web/dist"` under `[server]` in `srishti.toml` (or `SRISHTI_WEB_DIR`), start the host and open http://localhost:8080. (Release archives need none of this: when no `web_dir` is set, the host serves a `web/` folder found next to its own executable.) Rebuild after pulling changes to `apps/web`.

**7. The browser is only a window.** The world runs on the host whether or not a page is open; refreshing or closing the page never pauses or resets it. Speed and pause are saved with the world, not the page, so after a restart the world continues at the speed last set. If people race across the map, check the highlighted speed button (1x is one simulated minute per real second).

## Quick start (SQLite, no services needed)

Requires Rust 1.97.1 (pinned in `rust-toolchain.toml`).

```sh
cargo run -p srishti-host -- init --seed 42      # creates ./data/srishti.db and one world
cargo run -p srishti-host -- run                 # runs until Ctrl+C, then saves
```

A bigger world: `init --humans 100 --width 240 --height 240` starts four bands of 25 at separate camps; the population and animal limits grow with the founders (twice the founders, at least 200). Keep about 16 founders per 96 x 96 tiles: packed at 50 per 96 x 96, half of them starved in the first winter in a test run.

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

The browser only watches and sends commands; closing it never pauses or resets the world. Requires Node 22 and pnpm 10. While it loads, a loading screen (plain HTML in `apps/web/index.html`, so it shows before the script arrives; driven by `src/ui/boot.ts`) ticks off opening the observer, connecting, the land, the people and the animals, and fades once a frame with all of them is drawn. A model that fails to load is marked and drawn as a simple shape; after 25 s a "Show the world now" button appears.

```sh
pnpm install
pnpm --filter @srishti/web dev          # http://localhost:5173, proxies to the host on :8080
```

Or build it and let the host serve it on the same port:

```sh
pnpm --filter @srishti/web build
SRISHTI_WEB_DIR=apps/web/dist cargo run -p srishti-host -- run   # http://localhost:8080
```

<img src="docs/observer-ui.png" alt="The observer: world over the full window with floating glass panels" width="100%">

The world fills the window and everything else floats over it as translucent glass panels (flat, rounded, blurred behind, a yellow accent for what is on):

- **Top left:** the world's name, the connection (Live, Connecting or Offline, kept apart from the world's own state: a lost viewer is not a stopped world), how many viewers are watching live (an eye with a count of open stream connections, so each browser tab or Unity client counts once; it updates with every status message, about four times a second), year, season, day and time, and the world's speed or Paused.
- **Top right:** minds thinking out of thinking plus waiting, model spend this month when there is any, the storage backend, and **⋯** for tick, ticks per second, save state, seed, simulation version and viewer count.
- **Left rail:** one icon per panel; a click opens it as a flyout beside the rail and a second click, Esc, the close button or a tap on the world closes it. Only one is open at a time. **World overview** (population, animals, settlements and buildings, each leading to its panel, plus know-how, roles and trade), **People** (births and deaths, life stages, a name search and every living person), **Settlements**, **Animals and land** (animals by species, resources, how people died), **History** (live events and the chronicle), **Minds and spend** (deliberation counters, the **Model spend** cap and the world's LLM calls with an outcome filter) and **Settings** (World sound, panel fading, admin token, population limits and interventions).
- **Right:** the inspector card, only while something is selected. A person has tabs: **Overview** (age, health, generation, what they are doing, needs, follow with camera), **Mind** (latest deliberation and the **Thinks with** model dropdown, feelings, personality, their LLM calls with the exact prompt and reply), **Life** (family, home, what they carry and know of, beliefs, norms, reputation, roles, aim and strongest memories) and **Skills** (skills and crafts known). Animals, buildings and resources show one page. Picking a settlement shows its card with **Overview** (people, buildings, food, leader and trust, focus, rules, factions, relations), **People** (leader, council, heir, teachers), **Buildings** and **Stock**.
- **Bottom left:** play or pause, 0.1x to 1000x and Max, Step 1 h (while paused), save a checkpoint now, and music on or off. Next to it the view tools: centre on the selection, follow it, whole world, and the panel fading switch.
- **Bottom right:** a minimap of the whole terrain with settlements, the selection and the part in view; click or drag it to look elsewhere, with zoom and whole-world buttons.

Panels get out of the way. After 4 seconds without pointer movement over the world (2 to 30 s in Settings) the ambient panels fade, while an open flyout and the inspector stay; when the pointer leaves the window or the tab loses focus every panel fades. Any movement, key or click brings them back, a panel under the pointer or holding keyboard focus never fades, and Settings or the eye button turns fading off (kept per browser). Keys: Space pauses or resumes, Esc closes the flyout and then the inspector, 1 to 7 open the rail panels, H hides or shows all panels, arrows move along the rail and between tabs. Text stays light on a dark tint for contrast over bright ground, panels turn nearly opaque with `prefers-reduced-transparency` or `prefers-contrast: more` (and where the browser has no backdrop blur), and `prefers-reduced-motion` drops the slides and blur.

You can pan, rotate and zoom and click any person, animal, resource or building to inspect it (a selected person or animal gets a small ring floating above the head whose bright arc shows health: green when well, amber under 60 %, red under 30 %; a resource or building keeps a ring on the ground). A building shows its materials, progress and builders. The Interventions section can raise the world to nature mode (permanent and recorded in history) and then trigger nature acts. If the host has `SRISHTI_ADMIN_TOKEN` set, a command that needs it opens Settings to ask for it once, and it is kept in local storage.

People keep a little personal space: movers who end up on top of one another are nudged apart, and anyone loitering in a building's doorway steps aside unless they are going in. Animals still pass through people. Once at least two households sleep near each other and five people live there, the cluster becomes a named settlement, drawn as a ring on the map. Its residents can dig a storage pit, store surplus food there and fetch it when hungry (stored food slowly spoils). A settlement that stays empty for 30 days is recorded as abandoned. Settlements under enough pressure choose leaders by vote, and the event feed tells the proposal, each vote count, the leader's chosen priority and how the office ended. The Settlements panel lists active settlements and each settlement's card shows its leader, trust and focus; the inspector shows a person's home, a building's settlement and, for a leader, what they lead.

The World sound section (Settings) plays quiet background music (crossfaded beds from `apps/web/public/audio/music/playlist.json`) with play/stop, mute and a volume slider. The setting is kept per browser in local storage, never in the world. Browsers block sound until the page is clicked, so on a fresh load the panel says so and music starts on the first click or key press. To add a track, drop the file into that folder and list it in `playlist.json`; naming and loudness targets are in [docs/audio-plan.md](docs/audio-plan.md).

Live notices pop up over the world as things happen. Smaller news (a role recognised, a birth, a death, a finished building, dawn, nightfall, a new season) appears as a toast at the bottom left above the clock controls, newest at the bottom, each fading after about 7 seconds (hover to hold it, click to select and look at who it is about). World-level firsts (a settlement founded, a leader elected, a market, money, a first discovery, an alliance) get a centred celebration banner. Each kind has its own short alert sound in `apps/web/public/audio/ui/` (dawn, night, season, achievement, chronicle, loss, milestone), played through the World sound volume and mute. The World sound section adds an "Alert sounds" toggle and "Notices" (off, 3, 4 or 5 toasts at once, default 3), kept per browser. To stay calm at high speed, toasts closer than 0.6 s apart are skipped (they stay in the Events feed), dawn and nightfall are only announced when a day lasts at least 2 real minutes, and sounds follow the audio plan's budget (one at a time, a cooldown per kind, at most 4 per 30 s; milestones always play). Nothing plays until you have clicked the page, or while the tab is hidden.

The browser is only a window: the world runs on the host whether or not anyone is watching, and opening, closing or refreshing the page never pauses or resets it. Speed is a property of the world, not the page, so it stays at whatever was last set (check the highlighted speed button). At 1x the host runs one tick, one simulated minute, per real second; people walk about one tile (10 m) per simulated minute and animals 0.8 to 1.4. The host sends positions four times a second and the viewer slides each figure smoothly from where it is drawn to its new position over the time until the next tick. Figures walk in straight lines because that is how the simulation moves them: straight at their destination, with an A* route only when water blocks the direct line (the viewer follows those routes, since it draws every tick's position). At high speeds a figure that jumps more than 8 tiles between frames is placed rather than slid, so it never appears to cut across water.

People are drawn with a rigged, animated human model (`apps/web/public/models/human.glb`, built by Rajendra in Blender: about 11,600 triangles, a 54-bone skeleton, 45 in-place clips). On load the viewer bakes 23 looping clips into a vertex animation texture, so every person is a thin instance of one mesh with its own clip, phase, size and tint, and the whole population is one draw call with no per-person skinning. Each frame from the host carries every human's current activity (`a` on a mover), what they hold or carry for it (`h`, such as wood or stone) and the tool they work with (`t`, such as a stone axe), and the viewer picks the clip from it: walking (cadence matched to ground speed), running when fleeing, hunting or moving fast, limping when badly hurt, carrying for store and fetch, crouched picking for forage, harvest and tend, and gathering, eating, drinking, sleeping, crafting, building, talking or listening, comforting, alert hunting stance, fright, and slow or grieving idles for the tired and the hurt. Children are drawn as smaller adults (about 55% of adult height at birth, full height at 16), stronger people are a little larger, and skin and cloth tone vary per person. Figures are exaggerated about 5x (a person stands about 0.9 of a 10 m tile) so they stay readable. If the model cannot load, the viewer falls back to simple capsules. To update the model, run the `srishti_export_single` text block in `srishti-human.blend` (it exports one mesh with one vertex-coloured material and only the deform skeleton) and copy the result over `apps/web/public/models/human.glb`.

Animals are drawn the same way, one rigged low-poly model per species (`apps/web/public/models/{deer,boar,wolf,rabbit}.glb`, 1,900 to 2,900 triangles, 21 bones, one vertex-coloured material, five in-place clips: idle, walk, run, graze, sleep). The host sends each animal's activity in frames too, so grazing, eating and drinking animals lower their heads, sleeping ones lie down, fleeing and hunting ones run, and the walk cadence follows ground speed. Young animals are drawn smaller and coat brightness varies a little per animal; rabbits are exaggerated a further 1.5x so they stay visible. The models are generated by a script: `python assets/blender/animals/build.py <out_dir>` (inside Blender 5.3, or with `pip install bpy==5.3.1`) rebuilds `srishti-animals.blend` and the four GLBs; edit the species table at the top of the script to change proportions, colours or gaits.

## PostgreSQL

```sh
docker compose -f infra/compose/compose.yaml up -d postgres
export SRISHTI_DATABASE_BACKEND=postgres
export SRISHTI_DATABASE_URL=postgres://srishti:srishti@localhost:5432/srishti
cargo run -p srishti-host -- init && cargo run -p srishti-host -- run
```

`run` never creates a database or schema. Only `init` does, so pointing the config at the wrong backend or path fails loudly instead of starting an empty world.

## Container and Kubernetes

The root `Dockerfile` builds one distroless image with the host, the built observer and the landing page; `.github/workflows/image.yml` pushes it to `ghcr.io/bkrajendra/srishti` as `<Cargo version>`, `sha-<commit>` and `latest`. By default the image serves the observer at `/`. With `SRISHTI_BASE_PATH=/live` (or `base_path` under `[server]`) the API, stream and observer move under `/live/`, `/live` redirects to `/live/`, and the landing page in `SRISHTI_SITE_DIR` (set in the image) is served at `/`. The observer resolves every request relative to its own page, so the same build works at either path. `srishti-host init --if-empty` creates a world only when the database has none, for container init steps. Static files are sent precompressed: the image build (and release archives) run `apps/web/scripts/precompress.mjs`, which writes `.br` and `.gz` next to each file, and the host serves them when the browser accepts them (the 1.8 MB observer bundle goes out as about 370 KB). API JSON is compressed per request; the WebSocket stream is not. Vite's hashed `assets/` are cached for a year, pages revalidate on every load, and models, audio and images are cached for an hour.

Manifests for the cluster (ingress-nginx, cert-manager, hostPath volume, one replica) and the deploy, update and backup steps are in [k8s/README.md](k8s/README.md).

## Configuration

Copy [`srishti.example.toml`](srishti.example.toml) to `srishti.toml`. The host reads `--config <path>` or `SRISHTI_CONFIG` if given, otherwise `srishti.toml` in the directory it is started from, otherwise built-in defaults; the first log line says which file it loaded, or warns that it found none. Environment overrides: `SRISHTI_CONFIG`, `SRISHTI_DATABASE_BACKEND`, `SRISHTI_DATABASE_URL`, `SRISHTI_BIND`, `SRISHTI_WEB_DIR`, `SRISHTI_BASE_PATH`, `SRISHTI_SITE_DIR`, `SRISHTI_ADMIN_TOKEN`, `SRISHTI_COGNITION_ENABLED`, `SRISHTI_COGNITION_DEFAULT_MODEL`, `SRISHTI_OPENROUTER_MODELS`, `SRISHTI_COGNITION_FALLBACK`, `SRISHTI_LLM_MONTHLY_CAP_INR`, `RUST_LOG`.

**Models.** Deliberation runs out of the box with the offline `scripted` mind. To use a real model, add it under `[[cognition.models]]` (see the example file) and export the key variable it names, for example `ANTHROPIC_API_KEY`. Keys are read on the server only; `GET /v1/cognition/models` shows which models are available without revealing keys or URLs. A model whose key is missing is listed as unavailable (greyed out in the inspector, with a warning in the host log) and people assigned to it fall back to the default. If a model you added is not listed at all, the host did not read your config file. Restart the host after any config or key change. Set `SRISHTI_COGNITION_ENABLED=false` for runs that must be reproducible from the seed alone.

**Auditing model calls.** Every call is logged in the world's database: who thought and why, the model and provider, simulation tick and real time, tokens in and out, latency, the outcome (`accepted`, `rejected`, `unparsable`, `timeout`, `error`, or `skipped` when the budget, model or a free slot was missing) and the resulting goal, plus the prompt and reply text. Each call also records the provider's `finish_reason` and how many requests it took; the detail view adds any reasoning the model returned (labelled as reasoning, not the answer), the first reply when it was retried, and the raw provider response whenever the reply could not be used. An empty reply now says why, for example "the model spent its output tokens reasoning and never answered (finish_reason=length)". `[cognition.audit]` sets whether text is kept (`record_text = false` keeps metadata only), the size cap per text and how many calls each world keeps (10,000 by default, oldest deleted first). API keys are never stored, and any configured key value is scrubbed from errors and text. The `deliberated` history events remain the permanent, compact record; the audit log is the detailed, bounded one. Status shows `audit_recorded` and `audit_dropped`, and `/metrics` exports both.

OpenRouter gives one key for many providers. Add a model with `provider = "openrouter"` and an OpenRouter slug, then export `OPENROUTER_API_KEY`:

```toml
[cognition]
default_model = "or-haiku"            # or keep "scripted" and assign per person in the inspector

[[cognition.models]]
id = "or-haiku"
provider = "openrouter"
model = "anthropic/claude-haiku-4.5"  # any slug from https://openrouter.ai/models
```

On Windows PowerShell set the key for the session with `$env:OPENROUTER_API_KEY = "sk-or-..."` before `cargo run`, or persist it with `setx OPENROUTER_API_KEY "sk-or-..."` and open a new terminal.

**Reasoning models and unreadable replies.** Reasoning models (many OpenRouter `:free` models) count their thinking as output tokens. With a small cap they can spend it all thinking and return no answer text; the audit then shows `finish_reason=length` and the reasoning. Per-model settings fix this:

```toml
[[cognition.models]]
id = "or-free"
provider = "openrouter"
model = "some/reasoning-model:free"
max_output_tokens = 2048   # default 1024, max 32768; the cap, not a spend
reasoning = "low"          # off | minimal | low | medium | high | "512" (token budget); unset = model default
json_mode = true           # response_format json_object; default on for openrouter, off for other providers
```

Replies are read leniently: the first JSON object with a `goal` is taken from prose, a ```` ```json ```` fence or after a `<think>` block, and from the reasoning when the answer text is empty. An unreadable reply is retried once with a stricter instruction inside the same timeout (both attempts count toward tokens). A reply cut off by the token limit before any answer is not retried, since the same budget would fail the same way; raise `max_output_tokens` or lower `reasoning` instead. A model that rejects a `reasoning` value fails the call with the provider's error, visible in the audit.

It uses Rig's OpenRouter dialect against `https://openrouter.ai/api/v1` (override with `base_url` if needed). `provider = "openai"` with `base_url = "https://openrouter.ai/api/v1"` also works, but the dedicated provider handles OpenRouter's quirks.

**Several models and fallback.** List OpenRouter models in the environment, best first, and the world uses them in that order:

```powershell
$env:OPENROUTER_API_KEY = "sk-or-..."
$env:SRISHTI_OPENROUTER_MODELS = "meta-llama/llama-3.3-70b-instruct:free,qwen/qwen3-32b:free,deepseek/deepseek-chat-v3-0324:free"
```

Each name becomes a registry model (id `or.` plus the name with `/` and `:` turned into `.`, for example `or.qwen.qwen3-32b.free`), free unless you price it in `srishti.toml`. Unless `fallback` is set in config or `SRISHTI_COGNITION_FALLBACK`, the list becomes the fallback chain; and if the default is still `scripted` and `SRISHTI_COGNITION_DEFAULT_MODEL` is unset, the first one becomes the default. For models defined in `srishti.toml`, set `fallback = ["or-haiku", "local-llama", "scripted"]` under `[cognition]` (or `SRISHTI_COGNITION_FALLBACK="or-haiku,scripted"`). Ending the chain with `scripted` means someone always gets an answer.

Per deliberation the host tries the person's model (or the default), then the fallback list, up to `max_attempts` (3). It moves on after a timeout, a provider error, HTTP 429 or a rate-limit message, HTTP 402 or a credit or quota message, or an empty or unreadable reply. A rate-limited model rests for `rate_limit_cooldown_secs` (60 s, doubling on repeats up to 15 minutes), one out of credits for `credit_cooldown_secs` (1 hour), and one that times out or errors three times in a row for 2 minutes; a success clears it. Resting models are skipped and shown in the **Model spend** panel and in `cognition.models` on `GET /v1/world`. Every attempt is a separate audit record: the failed one says which model was tried next, the one that answered names the model it stood in for (`fallback_from`), and `answered_by` shows the model the provider reports when it differs.

OpenRouter can also fall back on its side: `fallback_models = ["other/model"]` on an OpenRouter model sends its `models` array, so OpenRouter retries within one request. It bills at the price of whichever model answered, while the cap counts the configured model's price, so keep those at or below that price, or all `:free`.

**Monthly spend cap.** Give priced models `inr_per_million_input` and `inr_per_million_output` (₹ per million tokens; unpriced models count as free) and set `monthly_cap_inr` under `[cognition]`, or `SRISHTI_LLM_MONTHLY_CAP_INR=500`. Spend is counted per world for the calendar month in UTC and kept in the database, so it survives restarts and resets when the month turns. At the cap priced models are skipped; free ones (`scripted`, Ollama, `:free` models) still run, and if none is left the call is audited as skipped with "the monthly spend cap is reached". Calls already in flight finish, so spend can pass the cap by a few calls. The observer's **Model spend** panel, or `POST /v1/cognition/spend-cap {"monthly_cap_inr": 250}` with the admin token, changes the cap at runtime; it is saved and wins over config until you send `null`. `0` means no cap. The top bar shows "₹x / ₹cap" for this month, and `/metrics` exports `srishti_llm_spend_month_inr`, `srishti_llm_monthly_cap_inr` and `srishti_llm_models_resting`.

Control endpoints (`POST /v1/world/*`, `POST /v1/agents/*`, `POST /v1/cognition/*`) require `Authorization: Bearer $SRISHTI_ADMIN_TOKEN` when a token is set. Without a token the host refuses to bind to anything but loopback.

## API summary

| Endpoint | Notes |
|---|---|
| `GET /health` | Liveness |
| `GET /ready` | World loaded, database reachable, persistence not failed |
| `GET /metrics` | Prometheus text: tick rate, speed, dropped ticks, observers, checkpoint latency by backend, deliberation counters and tokens, settlements, leaders and stored food |
| `GET /v1/world` | Clock, speed, census, population by life stage, births and deaths, buildings, know-how and who can do it, population limits, intervention mode, durability, deliberation activity and the daily deliberation ceiling, this month's spend and cap, fallback order and resting models (`cognition`) |
| `GET /v1/world/terrain`, `/entities`, `/entities/{id}` | Current authoritative state |
| `GET /v1/world/events?after=&limit=` | Persisted history |
| `GET /v1/world/chronicle` | Community memory: the world's most notable events |
| `GET /v1/world/settlements` | Every settlement, abandoned ones included: centre, radius, homes, residents, stored food, pressure, leader's office and priority, pending vote |
| `GET /v1/world/economy` | Trade record: exchange count, units traded per good, food-per-unit rates per good per season, recognised markets, and the money good if one has emerged |
| `POST /v1/world/pause`, `resume`, `speed`, `step`, `checkpoint` | Clock controls |
| `POST /v1/world/intervention-mode` `{"mode":"nature"}` | Raise the intervention mode to `nature` or `deity` (never lowered; marks the world influenced) |
| `POST /v1/world/interventions` `{"act":"drought","days":10}` | Nature acts: `drought`, `bounty`, `spawn_resource`, `spawn_animals`; 409 in observer mode. Deity acts: `{"act":"message","entity":7,"revelation":{"type":"goal","goal":"explore"}}` (or `{"type":"belief","cause":"drought"}`) and `{"act":"omen"}`; 409 below deity mode |
| `GET /v1/cognition/models` | Model registry: id, provider, model name, availability, whether priced, default and fallback order (no keys) |
| `POST /v1/world/population-limits` `{"max_humans":500,"max_animals":300}` | Change the population limits (either may be left out; together at most 5,000, not below the founding counts). Births stop at the human limit; lowering it removes nobody. Recorded in history; admin token |
| `POST /v1/cognition/spend-cap` `{"monthly_cap_inr":250}` | Set the monthly ₹ cap at runtime (`0` = no cap, `null` = back to config); admin token |
| `GET /v1/world/llm-calls?entity=&outcome=&before=&limit=` | Model call audit log, newest first, without text; page with `next_before` (limit up to 200) |
| `GET /v1/world/llm-calls/{id}` | One call with its system prompt, prompt and reply |
| `GET /v1/agents/{id}/llm-calls` | One person's calls, same paging |
| `POST /v1/agents/{id}/model` `{"model":"claude-haiku"}` | Assign a model to a living person (`null` for the world default); recorded in history |
| `GET /v1/world/stream` | WebSocket: snapshot, then frames, status and events. Frames carry only movers that changed and are in view, plus `spawned` and `despawned` entities; every 40th is a full key frame. Send `{"type":"view","x0":0,"y0":0,"x1":80,"y1":80}` to limit frames to part of the map, `{"type":"resync"}` for a fresh snapshot |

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
cargo run --release -p srishti-simulation --example perf -- 200 30               # <humans> <days> [ticks_per_day]: ms per tick
cargo run --release -p srishti-host --example bench -- 500 7                      # M6a benchmark: tick time, memory, snapshot, deliberation demand
```

Web: `pnpm --filter @srishti/web typecheck`, `test` and `build`. End to end (needs a running host serving `apps/web/dist`): `node apps/web/e2e/observer.e2e.cjs http://127.0.0.1:8080`. Stream budget (needs a host with no admin token): `node apps/web/e2e/stream-bytes.cjs http://127.0.0.1:8080 10 400000` prints bytes per second for the whole map and a small view and fails above 400 KB/s.

Unity client logic (no Unity licence needed, .NET 8 SDK): `dotnet test apps/unity/Core.Tests`. Re-record its fixtures from a fresh throwaway host with `node apps/unity/tools/record-fixtures.mjs [host binary]` (about 4 minutes).

CI runs fmt, clippy (`-D warnings`), the Rust suite against both backends, the 30-year soak, the web checks, the Unity client's .NET tests, and the end-to-end observer test in headless Chromium.
