# Srishti audio plan

A brief for composing and producing Srishti's music, ambience and sound effects, and the plan for the event-driven audio system that will play them in the browser observer. It follows the spec's development stages (spec 13.1) and the milestones in [plan.md](plan.md) (M0 to M4 done, M5a to M5i and M6a to M6e planned).

Status (2026-12-10): one background bed plays now (section 2). Everything else here is a brief for assets and a roadmap (section 11).

## 1. Principles

1. **Audio belongs to the viewer, never to the world.** The host stays silent and deterministic. The browser derives every sound from what the host already sends: status (`minute_of_day`, `is_daylight`, `speed`, `paused`, population), history events (`type: "event"`) and entity frames. No sound may need a simulation change, except the small protocol additions named in section 11.
2. **Quiet by default.** Srishti is watched for hours. Music sits under everything, stingers are rare and short, foley is close-range only. When in doubt, leave it out.
3. **Earned, not scripted.** A sound marks something the world actually did. The music for "village" plays because the world has fields and a store, not because a timer said so. Labels follow facts, as in spec 13.2.
4. **The theme is Indian, not a pastiche.** Ragas, drones and folk instruments, used for mood and time of day (the raga time theory maps well onto the day cycle). Avoid devotional chants, temple bells tied to a real tradition and named deities: beliefs in Srishti are invented by its people (M5d), so the score must not hint at a real religion.
5. **Speed-aware.** At 1x one tick is one simulated minute per second. At 100x or 1,000x events arrive in floods, so stingers aggregate or drop (section 8) and beds change more slowly than the clock.

## 2. What exists now

| Piece | Where | Notes |
|---|---|---|
| Music player | `apps/web/src/audio/music.ts` | Two HTML audio decks through Web Audio gain nodes; 6 s crossfade between tracks, also used to loop a single track; fades on play, stop and volume. |
| Settings | `apps/web/src/audio/settings.ts` | `localStorage` key `srishti.sound.v1`: `{ playing, volume, muted }`. Per browser, not per world. Default: playing, 30 % (gain 0.09, about −21 dB, since the slider is squared). |
| Panel control | `apps/web/src/ui/WorldSound.tsx` | "World sound" under the clock controls: Play/Stop, mute, volume slider. Shows a hint when the browser blocks autoplay; music then starts on the first click or key press. |
| Playlist | `apps/web/public/audio/music/playlist.json` | `{ "tracks": [{ "file", "title" }] }`. Add a file to the folder and a line here; no code change. Served by Vite in development and by the host from `apps/web/dist` (`web_dir`). |
| Current bed | `mus_bed_primordial_01.mp3` | "Continuity of Life", 3:39, 48 kHz stereo MP3 at 183 kb/s, measured at **−13.7 LUFS integrated**, about 10 LU hotter than the −23 LUFS bed target below. Re-master it to −23 LUFS (and drop the embedded cover image) when convenient; the default volume can then go up. |
| Alert sounds | `apps/web/public/audio/ui/ui_alert_<kind>_01.mp3`, `apps/web/src/audio/alerts.ts` | Seven short cues for live notices (toasts and the milestone banner, 2026-12-11): dawn (bansuri over birdsong, 3.6 s), night (low flute and crickets, 3.0 s), season (santoor and chimes, 3.2 s), achievement (two santoor plucks, 1.4 s), chronicle (one sitar pluck, 1.6 s), loss (low sarangi, 3.6 s), milestone (shehnai and dhol, 3.2 s). Generated once with ElevenLabs Sound Effects v3, trimmed, faded and levelled with ffmpeg: milestone and season −20 LUFS, dawn, night, achievement and loss −22, chronicle −24; true peak under −1 dBTP; 48 kHz MP3 160 kb/s, no tags. They play through the master volume and mute with a per-browser on/off toggle, under the section 8 budget (`SoundGate`). They are placeholders for the A2 stingers in section 7; swap a file to replace one. |
| Unity client | `apps/unity/Assets/Srishti/Runtime/Audio`, `Core/Audio` | Plays the same files from this folder (copied into a build): the playlist with the same crossfade, the alert sounds with the same gate plus the section 8 speed rule, and five world ambience slots (`amb/amb_wind_hills`, `amb_river`, `amb_day_forest`, `amb_night`, `amb_settlement_crowd`, `_01` and on, OGG, MP3 or WAV) mixed from the land and hour around the camera. Until those files exist wind and water are filtered noise made in code and the rest are silent. Separate volumes for all sound, music, notices and world. See unity-plan.md, Phase 9 notes. |

## 3. Delivery specification

### 3.1 Formats

| Use | Master | Delivered to the repo | Channels |
|---|---|---|---|
| Music beds | 48 kHz, 24-bit WAV | MP3 192 kb/s CBR (plays everywhere). OGG Vorbis q5 optional as a second copy | Stereo |
| Ambience beds | 48 kHz, 24-bit WAV | MP3 160 kb/s or OGG q4 | Stereo |
| Stingers | 48 kHz, 24-bit WAV | MP3 192 kb/s or OGG q5 | Stereo |
| Foley and animal one-shots | 48 kHz, 24-bit WAV | OGG q4 or MP3 128 kb/s | **Mono** (positioned in 3D) |
| UI | 48 kHz, 24-bit WAV | MP3 128 kb/s | Mono |

Keep masters outside the repo (or in Git LFS if you want them versioned). Strip cover art and ID3 pictures from delivered files. Target sizes: a 3 minute bed under 5 MB, a stinger under 150 KB, a one-shot under 30 KB.

### 3.2 Loudness (EBU R128 / ITU-R BS.1770 metering)

| Category | Target | True peak | Notes |
|---|---|---|---|
| Music beds | −23 LUFS integrated | −1 dBTP | Gentle dynamics; avoid sudden swells louder than −16 LUFS short-term. |
| Ambience beds | −28 LUFS integrated | −3 dBTP | They sit under music. |
| Stingers | −20 LUFS short-term (peak 3 s window) | −1 dBTP | Short and clear; the engine ducks music under them. |
| Foley one-shots | −24 LUFS short-term | −3 dBTP | Normalise per set so variants match. |
| Animal calls | −22 LUFS short-term | −2 dBTP | Wolf howl may go to −19 (rare). |
| UI | −26 LUFS short-term | −6 dBTP | Should never startle. |

Check with `ffmpeg -i file -af ebur128=peak=true -f null -` or any R128 meter.

### 3.3 Loops

- Cut loops on bar lines and zero crossings, with no fade on the loop points; the file must play back to back without a click. Export a loop with a matching pre-roll so the first bar sounds the same as later ones.
- Beds: 2 to 4 minutes, built from sections that can repeat for hours without an obvious "hook". Ambience: 60 to 120 s.
- Beds that crossfade (most of them) need a soft ending that can overlap the next bed for 6 s. Leave the last 6 s without a strong cadence.
- Layered beds (section 5) share tempo and key within an era so layers can enter on any bar.

### 3.4 Naming and folders

`<category>_<group>_<detail>_<nn>.<ext>`, lower case, `a-z`, `0-9` and `_` only; `nn` is the variant number.

| Category | Folder | Example |
|---|---|---|
| `mus_bed` music bed | `public/audio/music/` | `mus_bed_settlement_02.mp3` |
| `mus_layer` stackable layer | `public/audio/music/` | `mus_layer_village_tabla_01.mp3` |
| `amb` ambience | `public/audio/amb/` | `amb_forest_night_01.ogg` |
| `wx` weather | `public/audio/amb/` | `wx_drought_wind_01.ogg` |
| `stg` stinger | `public/audio/stg/` | `stg_discovery_first_01.mp3` |
| `sfx` foley and action | `public/audio/sfx/` | `sfx_build_wood_03.ogg` |
| `ani` animal | `public/audio/sfx/` | `ani_wolf_howl_02.ogg` |
| `ui` interface | `public/audio/ui/` | `ui_click_01.mp3` |

Every folder gets a `bank.json` listing files, category, loudness, loop flag and any tags (era, time, season). The engine reads banks, so new sounds need no code.

## 4. Mix buses, ducking and voices

```mermaid
flowchart LR
  MUS[Music bus] --> M[Master]
  AMB[Ambience and weather bus] --> M
  STG[Stinger bus] --> M
  SFX[Foley and animal bus] --> M
  UI[UI bus] --> M
  STG -. duck -6 dB .-> MUS
  STG -. duck -3 dB .-> AMB
```

| Bus | Default level | Ducked by | Max voices | Priority (1 high) |
|---|---|---|---|---|
| Music | 0 dB (after the user's volume) | Stingers −6 dB, attack 150 ms, release 1.5 s | 2 beds crossfading + 2 layers | 2 |
| Ambience and weather | −4 dB | Stingers −3 dB | 3 (time of day, biome or settlement, weather) | 3 |
| Stingers | −2 dB | none | 1 (a new one queues or is dropped, section 8) | 1 |
| Foley and animals | −6 dB | Stingers −4 dB | 8 total, 2 per action kind, 1 per entity | 4 |
| UI | −8 dB | none | 2 | 1 |

The user gets one master volume and mute now. Later (A1) the panel can open per-bus sliders (Music, Ambience, Effects, UI), stored in the same `localStorage` entry. Pause in the world fades foley and stingers out and lowers ambience by 6 dB; music keeps playing.

## 5. Music beds by era

The engine picks an era from facts it can see (counts from status and the latest entity data), never from elapsed time. Thresholds are first guesses to tune. Eras only move forward unless the world truly collapses (no settlement and population under 10 for 30 days), which brings back the earlier bed.

| Era | Milestones | Trigger (all from world facts) | Mood | Tempo and mode | Instruments | Loop and layering |
|---|---|---|---|---|---|---|
| **Primordial** | M0 to M1 | Start; no finished structure | Wonder, fragility, open space | Unmetered alap, or 50 to 60 BPM; drone on Sa (C or C#); ragas Bhupali or Durga (pentatonic, open) | Tanpura drone, bansuri (low), swarmandal shimmer, soft rain stick | 3 min bed. No percussion. Current "Continuity of Life" fits here. |
| **First crafts** | M2 | First `structure_completed` or 3 or more recipes known | Curiosity, small steps | 60 to 70 BPM; Raga Bilawal or Khamaj | Add santoor, ektara, light ghatam pulse | Bed + layer `mus_layer_crafts_ghatam` that enters while anyone is crafting or building |
| **Kinship** | M3 | 3 or more pair bonds and any recognised role | Warmth, family | 70 BPM, gentle Keherwa (8) on dholak; Raga Kafi or Pilu | Sarangi lead, dholak, manjira | Bed + `mus_layer_kinship_sarangi` with more than 20 people |
| **Settlement** | M4 | Any `settlement_founded` still active | Rooted, communal | 76 to 84 BPM, Dadra (6) or Keherwa; Raga Yaman Kalyan (day) or Bhimpalasi | Sitar or rudra veena, tabla, tanpura, group hum (no words) | Bed + `mus_layer_settlement_tabla` scaled by residents (more people, more layers, up to 2) |
| **Village** | M5a, M5b | A field or pen exists, or a kiln | Abundance, seasons, work songs | 84 to 96 BPM; seasonal raga (section 6.2) | Bansuri, shehnai (light), dhol (soft), harmonium drones | Beds per season (4) + harvest layer |
| **Voices and beliefs** | M5c, M5d | First belief held by a majority, or a ritual | Mystery, gathering, awe | Slow; Raga Marwa or Puriya Dhanashri; drones on Re komal for tension | Rudra veena, conch (as texture, not ritual), frame drum, bowed sarangi harmonics | Bed + ritual layer during rituals |
| **Exchange** | M5e | A market place recognised | Bustle, cleverness | 96 to 108 BPM; Raga Desh or Khamaj | Santoor, tabla, chimta, khartal | Bed + market murmur ambience near the market |
| **Polity** | M5f, M5g | A council or hereditary office, or two settlements with recorded relations | Weight, order, tension | 70 BPM with Jhaptal (10) or Rupak (7); Raga Darbari (night) or Miyan ki Todi | Pakhawaj, sarangi section, nagara for conflict (only when M5f allows violence) | Bed + tension layer when trust between settlements is low |
| **Learning** | M5h, M6 | School record, written records or metal | Clarity, discovery, scale | 90 BPM; Raga Hamsadhwani or Shuddha Sarang | Sitar, santoor, mridangam, light strings (optional crossover) | Bed + "network" layer with more than three settlements |

Per era, compose at least two beds (day and night variants or two moods) so a long session does not repeat one file.

## 6. Time of day, seasons and weather

### 6.1 Time of day

Driven by `status.minute_of_day` and `status.is_daylight` (every world has `ticks_per_day`, 1,440 by default). The hour is `minute_of_day / 60`. Change the bed at the next crossfade point, not mid-phrase, and never more often than once per 90 real seconds (at high speed the day flies by; the music should not).

| Period | Hours | Raga cue (traditional time) | Ambience |
|---|---|---|---|
| Dawn | 04 to 07 | Lalit, Bhairav | `amb_dawn_birds`: first birds, cool wind |
| Morning | 07 to 11 | Bilawal, Todi | `amb_day_<biome>`: birds, insects, leaves |
| Afternoon | 11 to 16 | Bhimpalasi, Multani, Sarang | Same, with cicadas when hot |
| Evening | 16 to 19 | Yaman, Puriya Dhanashri | `amb_dusk`: birds settling, crickets start |
| Night | 19 to 04 | Bageshri, Darbari, Malkauns | `amb_night`: crickets, frogs near water, owl; wolf howls are animal one-shots |

Music: each era's bed can have a night variant (`mus_bed_<era>_night_nn`) in a lower register with no percussion.

### 6.2 Seasons (from M5a)

M5a adds a year cycle. Until then, skip this layer.

| Season | Raga cue | Ambience and colour |
|---|---|---|
| Spring | Basant, Bahar | More birds, bees, brighter bansuri |
| Summer | Sarang family, Deepak as a colour only | Cicadas, dry wind, sparse texture |
| Monsoon | Megh, Miyan ki Malhar | Rain beds, frogs, thunder one-shots |
| Winter | Hemant, Malkauns | Thin wind, crackling fire near shelters, fewer insects |

### 6.3 Weather

| Weather | Source now | Source later | Sound |
|---|---|---|---|
| Drought | `intervened` event with `act: "drought"`, lasts `days` | World weather field (M5a) | `wx_drought_wind`: dry wind, sparse insects; music bed filtered (low-pass to 3 kHz) and sparser layers |
| Bounty | `intervened` with `act: "bounty"` | Season and plant growth | Brighter ambience, extra birdsong layer |
| Rain, storm, cold | none yet | M5a seasons | `wx_rain_light`, `wx_rain_heavy`, `wx_thunder_nn` (one-shot, priority 3), `wx_wind_cold` |

The viewer only sees the drought or bounty start. Until the host exposes weather in status, the viewer keeps an end tick of `event tick + days * ticks_per_day`. The status should gain a `weather` field in M5a so a reconnecting viewer gets it right (section 11).

## 7. Event stingers

Short phrases (1 to 6 s) for things that happen. Each listens for a history event on the stream (`ServerMessage { type: "event" }`, field `event.kind`). Fields named below are on that event.

| Event (`event.kind`) | Condition | Name | Mood and instrument | Length | Priority | Cooldown (real s) |
|---|---|---|---|---|---|---|
| `born` | human (no `species` field; animal births are silent) | `stg_birth` | Tender rising bansuri phrase, soft bell tree | 2 to 3 s | 3 | 20 (aggregate) |
| `died` | human (no `species`); `cause` may pick a variant (`stg_death_starvation` and so on) | `stg_death` | Low sarangi descending phrase, tanpura swell | 3 to 4 s | 2 | 20 (aggregate) |
| `died` | human with `age_days` over 50 years, or a current leader (from settlements data) | `stg_death_elder` | Longer, rudra veena | 5 s | 2 | 60 |
| `matured` | any | `stg_coming_of_age` | Two-note ektara motif | 1.5 s | 4 | 30 |
| `pair_bonded` | any | `stg_bond` | Santoor arpeggio, warm | 2 s | 3 | 30 |
| `hunted` | `success: true` | `stg_hunt_success` | Dholak flourish, short | 1.5 s | 4 | 30 |
| `discovered` | `first_in_world: true` | `stg_discovery_first` | Ascending sitar meend + swarmandal; the signature sound of Srishti | 4 to 6 s | 1 | none |
| `discovered` | `first_in_world: false` | `stg_discovery` | Short santoor sparkle | 1.5 s | 4 | 20 |
| `taught` | `faithful: true` | `stg_taught` | Call and answer, two bansuri notes | 1.5 s | 4 | 30 |
| `knowledge_lost` | any | `stg_knowledge_lost` | Falling swarmandal, reverb tail | 3 s | 2 | 60 |
| `structure_started` | first of its `structure` kind | `stg_build_start` | Two pakhawaj strokes | 1 s | 4 | 30 |
| `structure_completed` | any | `stg_build_done` | Pakhawaj tihai (thrice-repeated cadence) | 2 s | 3 | 20 |
| `quarrelled` | any | `stg_quarrel` | Dissonant sarangi slide, khartal clack | 1.5 s | 4 | 30 |
| `shared` | any | none (too frequent) | Use foley instead | | | |
| `role_recognised` | any | `stg_role` | Short motif per role: gatherer (bansuri), hunter (dholak), craftsperson (santoor), builder (pakhawaj), teacher (sitar), researcher (swarmandal) | 2 s | 3 | 30 |
| `role_lost` | any | none | | | | |
| `settlement_founded` | any | `stg_settlement_founded` | Shehnai and dhol phrase, festive but brief | 5 s | 1 | none |
| `settlement_abandoned` | any | `stg_settlement_abandoned` | Wind and a lone ektara | 5 s | 2 | none |
| `leadership_proposed` | any | `stg_proposal` | Tabla tension roll | 2 s | 3 | 60 |
| `leader_elected` | any | `stg_election` | Nagara strike + shehnai rise (no royal fanfare; this is an elected first leader) | 4 s | 1 | none |
| `leadership_ended` | any (`reason` in event) | `stg_leader_lapse` | Unresolved sarangi phrase | 3 s | 2 | none |
| `priority_chosen` | any | `stg_priority` | Short sitar statement | 1.5 s | 4 | 60 |
| `intervention_mode_changed` | to nature or deity | `stg_mode_nature`, `stg_mode_deity` | Deep conch-like swell, thunder bed | 5 s | 1 | none |
| `intervened` | `drought`, `bounty`, spawn | `stg_nature_drought`, `stg_nature_bounty`, `stg_nature_spawn` | Drought: dry wind gust; bounty: rain-on-leaves sparkle | 3 s | 2 | 10 |
| `resource_depleted`, `resource_replenished`, `goal_adopted`, `deliberated`, `model_assigned` | | none | Too frequent or not audible events | | | |

Later events, named here so the composer can plan sets now (names are expected; final kinds come from each milestone):

| Milestone | Events | Stingers |
|---|---|---|
| M5a | field planted, first harvest, animal tamed, season change | `stg_first_harvest` (dhol and group hum), `stg_tamed` (soft bell), `stg_season_<name>` (raga phrase of the coming season) |
| M5b | first kiln, tool broken, theft noticed, ruin | `stg_kiln` (crackle and low drum), `stg_theft` (muted khartal) |
| M5c | warning heard, words coined (part 2) | `stg_warning` (sharp conch-like blast, very short), `stg_word` (two plucks) |
| M5d | belief formed, belief spread to majority, ritual held, norm broken | `stg_belief` (drone shift + swarmandal), `stg_ritual` (frame drum procession, loopable during the ritual), `stg_norm_broken` (sharp dissonance) |
| M5e | exchange, market recognised, money emerges | `stg_market` (santoor and khartal bustle), exchange is foley only (coin-like clack on wood or shell) |
| M5f | faction formed, settlement split, alliance, raid or fight (if allowed), defence | `stg_faction`, `stg_split` (two diverging melodies), `stg_alliance` (two melodies meeting), `stg_conflict` (nagara and dhol, 4 s), `stg_defence` (horn call) |
| M5g | council formed, succession, hearing, law declared, school founded, federation | `stg_council`, `stg_succession` (sarangi and pakhawaj), `stg_hearing` (single gong-like stroke), `stg_school` (sitar with group hum) |
| M5h | metal smelted, wheel, records | `stg_metal` (ringing strike), `stg_wheel` (rolling rhythm motif), `stg_records` (scratch and santoor) |
| M5i | dream sent, dream believed or dismissed | `stg_dream` (reversed swarmandal, airy), `stg_dream_dismissed` (motif cut short) |
| M6c | replay start, jump to event | UI sounds (section 10) |

## 8. Rate limiting and speed rules

1. **Per-kind cooldown** in real seconds (table above). Within cooldown, count instead of playing.
2. **Aggregation**: births and deaths inside a cooldown play once, with a richer variant when the count passes 3 (`stg_birth_many`).
3. **Global budget**: at most one stinger at a time, at most 4 per 30 real seconds. A new stinger with higher priority (lower number) cuts a playing one with a 200 ms fade; equal or lower priority waits up to 2 s, then is dropped.
4. **Speed**: above 10x, play only priority 1 and 2. Above 100x, only priority 1. At max speed, none, except `discovered` with `first_in_world`, `settlement_founded` and `leader_elected`.
5. **Resync and history**: events from a snapshot, resync or the history API never play. Only live `event` messages do.
6. **Focus**: when a person is followed (camera follow), their events bypass cooldowns (still under the global budget), so watching a life feels personal.

## 9. Agent and animal foley

Positional, close-range sounds for what people and animals are doing. They play only for entities inside the camera view and within about 40 m (4 tiles) of the camera target, nearest first, within the voice limits of section 4. Each sound has 3 to 5 variants picked at random with ±5 % pitch and ±2 dB variation to avoid machine-gunning.

Source: `activity.kind` (`ActivityKind`) and `activity.recipe`. **Gap**: the live frame (`MoverDto`) has only positions; activities come with snapshots and inspector fetches. Foley needs a small protocol addition (section 11, A4).

| `activity.kind` | Sound | Notes | Rate |
|---|---|---|---|
| `wander`, `follow` (moving) | `sfx_step_<surface>` (grass, sand, mud, stone, wood floor) | Surface from the terrain tile; one step per tile crossed at 1x | 1 voice per 3 movers |
| `drink` | `sfx_drink_water` | Cupped-hand splash | once per activity |
| `forage`, `gather` | `sfx_gather_<resource>` (berries rustle, roots dig, wood snap, stone clack, fibre tear, clay squelch) | From `activity.recipe` or the target resource kind | every 2 to 4 s |
| `eat` | `sfx_eat` | Soft, close | once |
| `sleep` | none (optional breathing only when followed) | | |
| `flee` | `sfx_run` + `sfx_breath_fast` | Priority up one step | |
| `socialise`, `court` | `sfx_murmur` (wordless vocal babble, two voices, no real language) | Language stays emergent; never real words | every 6 s |
| `hunt` | `sfx_hunt_stalk` (rustle), on success `sfx_spear_hit` | | |
| `feed` (parent feeding a child) | `sfx_feed_soft` | | once |
| `craft` | `sfx_craft_<recipe>`: knapping (`stone_tool`), weaving (`cord`, `basket`), pottery wheel or kneading (`pot`, `brick`), fire crackle (`fire`) | Recipe id from `recipes.json` | every 1.5 to 3 s |
| `build` | `sfx_build_<material>` (wood knock, thatch rustle, mud slap, brick set) | Material from the structure recipe | every 1 to 2 s |
| `store`, `fetch` | `sfx_store_put`, `sfx_store_take` (basket, pot lid) | | once |
| `idle` | none | | |
| Animals: `graze` | `ani_<species>_graze` (deer, boar) | | every 8 s, 1 voice |
| Animals: `flee` | `ani_<species>_flee` (hooves, rabbit thumps) | | |
| Animals: calls | `ani_deer_bark`, `ani_boar_grunt`, `ani_wolf_howl` (night, distant, 2D, not positional) | Wolves howl at most once per 2 real minutes | |

Later sets: farming (`sfx_till`, `sfx_sow`, `sfx_harvest_sickle`), herding (`ani_<species>_pen`), kiln and smelting (`sfx_kiln_fire`, `sfx_bellows`, `sfx_hammer_metal`), carts (`sfx_cart_wheel`), rituals (group clap, drum), market crowd bed (ambience scaled by traders).

## 10. UI sounds

Subtle, optional, and off when the user mutes. Mono, under 300 ms, −26 LUFS.

| Action | Name | Character |
|---|---|---|
| Button press (pause, resume, speed) | `ui_click` | Soft wooden tick |
| Pause / resume | `ui_pause`, `ui_resume` | Falling and rising two-note santoor |
| Select a person, animal or building | `ui_select` | Single soft pluck |
| Follow on / off | `ui_follow_on`, `ui_follow_off` | Short bansuri breath |
| Open inspector panel | `ui_panel` | Paper or cloth rustle |
| Error or refused command | `ui_error` | Muted low knock, no buzzer |
| Intervention sent | `ui_intervene` | Deep soft swell |
| Connection lost / restored | `ui_offline`, `ui_online` | Two-note down / up |

## 11. Implementation roadmap

Each step ships with tests (pure logic in Vitest: triggers, cooldowns, aggregation, era selection, voice stealing) and an e2e check that `window.__srishtiMusic.state()` (or its successor) reports the expected state.

| Step | When | What | Host change |
|---|---|---|---|
| **A0** | Done (this change) | Background bed with crossfade loop, play/stop, volume, mute, `localStorage`, autoplay hint, playlist manifest | none |
| **A1** | Any time (no milestone dependency) | Audio engine: one `AudioContext`, buses and ducking (section 4), bank loader (`bank.json`), voice manager with priorities, per-bus sliders in the panel | none |
| **A2** | With A1 | Event stingers from live `event` messages (section 7), cooldowns, aggregation and speed rules (section 8); time-of-day ambience and night beds from status (6.1); drought and bounty weather from `intervened` (6.3) | none |
| **A3** | After M4 assets exist | Era selection from facts (section 5) with layers scaled by population and settlements | none (uses status and entity data already sent) |
| **A4** | Before or with M5a | Positional foley (section 9) with Babylon's camera as listener (Web Audio `PannerNode`, HRTF off, inverse distance) | Add an activity code to `MoverDto` (for example `a: u8` mapped to `ActivityKind`, plus `r` recipe index when crafting), only for movers that changed activity. Small, backwards compatible |
| **A5** | M5a | Seasons (6.2) and weather beds (6.3) | Add `season` and `weather` to `WorldStatus` so a reconnecting viewer is correct |
| **A6** | M5b to M5i, each milestone | Add that milestone's stinger and foley sets as banks when its events land; each milestone's checklist gains "audio bank entries and trigger test" | Event kinds as each milestone defines them |
| **A7** | M6b | Scale: foley level of detail (only near entities, max 8 voices), stream foley banks by region, measure audio CPU in the e2e frame budget | none |
| **A8** | M6c | Replay: audio follows the replay timeline (stingers fire on replayed events, at replay speed rules); history viewer uses UI sounds only | none |
| **A9** | M6e | Per-world soundtrack override (optional): a world may pin a bed or era in its config for screenshots and demos; settings sync stays per browser | optional config field |

Design notes for the engine:

- Triggers are data: `{ "on": "event", "kind": "discovered", "where": { "first_in_world": true }, "play": "stg_discovery_first", "priority": 1, "cooldown_s": 0 }`. Keep them in `public/audio/triggers.json` so new sounds and rules need no code. Validate the file in a unit test.
- Never create an `AudioContext` before the first user gesture, and keep a single context. Decode stingers, foley and UI into buffers once (`decodeAudioData`), stream beds and ambience through media elements as the music player does now.
- Start muted when the page is embedded in an iframe, and remember the choice per browser.
- Audio must not change what the viewer sends to the host, and a missing or failed sound file must never break the page (the current player already falls back to "unavailable").

## 12. Asset checklist for composing

Minimum set for A1 to A3 (playable today against M0 to M4 worlds):

- [ ] Beds: Primordial ×2 (day, night), First crafts ×2, Kinship ×2, Settlement ×2
- [ ] Layers: crafts ghatam, kinship sarangi, settlement tabla
- [ ] Ambience: dawn, day (forest, grassland), dusk, night, river, drought wind
- [ ] Stingers: birth, death, death elder, discovery, discovery first, knowledge lost, build done, quarrel, role ×6, settlement founded, settlement abandoned, proposal, election, leader lapse, mode nature, drought, bounty
- [ ] UI: click, pause, resume, select, error
- [ ] Re-master `mus_bed_primordial_01` to −23 LUFS, cover art removed
