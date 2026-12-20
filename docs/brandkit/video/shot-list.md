# Shot list and scripts

## 1. Before recording

**Record a local world, not the live one.** Speed and pause act on the world itself and need its admin token, so a time-lapse on `/live` would change it for every viewer. The live world is also small and calm: 15 people on day 418, one settlement (Harkhed).

1. Make a world and let it grow. 30 simulated days is 43,200 ticks; run it for as long as the story needs.

```powershell
cargo run --release -p srishti-host -- init --name Valley --seed 42 --humans 10
```

```powershell
cargo run --release -p srishti-host -- advance --ticks 43200
```

```powershell
cargo run --release -p srishti-host -- run
```

2. Copy `data/srishti.db` (with the host stopped) at good moments, such as before an election. A copy is a retake. If the database holds several worlds, add `--world <id>` to `advance` and `run`.
3. Read the Chronicle (panel 5, History) for real names and days, and put them on the lower-thirds.
4. Use a Unity build with **Development Build** off. Release v0.1.0 does not carry the Windows client yet (checked 20 December 2026), so build it from the Editor or wait for the release workflow. A development build prints "Development Build" in the corner.

**Recorder.** [OBS Studio](https://obsproject.com/) (not installed on this PC yet): Window or Game Capture, 1920 × 1080, 60 fps, MKV, the graphics card's encoder (NVENC) at CQP 18. The GTX 1050 Ti is tuned for 1080p on Medium, so do not record 4K live. Turn the viewer's music off and its world sound on, and add music in the edit.

**Reels.** Make the Unity window tall before recording, so that nothing is enlarged more than needed. It is resizable, or start it with Unity's own options (not tried here yet):

```powershell
.\Srishti.exe -screen-fullscreen 0 -screen-width 540 -screen-height 960
```

Otherwise record wide and keep the subject in the green box of the [16:9 guide](guides/safe-area-16x9.png).

## 2. Controls for clean shots

| Want | Unity client | Web viewer |
|---|---|---|
| Hide the interface | **H** | **H** |
| Free camera | **F1**: mouse looks, WASD flies, E and Q up and down, wheel sets speed, Shift ×4 | Drag, wheel |
| Walk at eye height | **G** | |
| Follow the selected one | **F** | Follow button |
| Centre on the selection | **C** | Centre button |
| Whole world | **Home** | Whole-world button |
| Pause | **Space** | **Space** |
| Remove the ring over a head | **Esc** (this also ends the selection) | **Esc** |
| Panels | **1** to **7** | **1** to **7** |

- Press **H** before **F1**: H does nothing while the free camera is on.
- In the overview, keep the pointer away from the window's edges, or the camera pans.
- In the free camera, scroll down to a slow speed first; it starts at 60 m/s, far too fast for a cinematic move.
- Following always shows the health ring. Treat it as part of the look, or follow by hand in free camera.

**Speed and time.** At 1x a second is a simulated minute.

| Speed | One day lasts | Good for |
|---|---|---|
| 1x | 24 min | Every shot of people |
| 10x | 2 min 24 s | Light moving over land |
| 100x | 14 s | Day to night |
| 1000x | 1.4 s (a year in about 9 min) | Seasons, towns growing |

## 3. Shots to collect

Hold each for 10 s or more, with 2 s still at both ends. U = Unity, W = web viewer.

| # | Shot | Viewer | How | For |
|---|---|---|---|---|
| 1 | River valley at dawn, slow push in | U | Free camera, low over water, 1x | Trailer open |
| 2 | Mountain range and snow | U | Free camera, slow sideways | Land |
| 3 | Autumn woods along the river, from above | U | Free camera, autumn | Land, seasons |
| 4 | Day turns to night over a lake | U | Fixed camera, 100x | Time passing |
| 5 | Founders walking in tall grass | U | Ground (G), 1x | Founders |
| 6 | Hands at work: knapping stone | U | Free camera close, 1x | First ideas |
| 7 | Making a pot, carrying wood | U | Free camera close, 1x | Craft |
| 8 | Building a lean-to, start to end | U | Fixed camera, 10x | Settling |
| 9 | Village by the river | U | Slow orbit, 1x | Settling |
| 10 | People asleep by embers | U | Follow a sleeper: the camera looks in at the door | Night, loss |
| 11 | Deer, boar and wolves | U | Follow, or free camera | Ecology |
| 12 | Whole map, settlement outline | U or W | Home, select the settlement | Scale |
| 13 | "A first for this world" banner | W | Record at 1x just before a discovery | Proof |
| 14 | Person card: Mind and Life tabs | W or U | Click a person, 2 s per tab | Inner life |
| 15 | Chronicle scrolling | W | History panel | History |
| 16 | Election in the event feed | W | Restore a copy from before the vote | Leaders |
| 17 | Town growing over years | W | Fixed camera, 1000x | Time passing |
| 18 | The same place in both viewers | U and W | Match the frame, hard cut | Two windows |

## 4. Cinematic trailer, 75 s, 16:9

Music: *Generations of Dust*, once its rights are checked ([brand.md, section 7](../brand.md#7-sound)). Bars optional. No voice needed.

| Time | Picture | On screen |
|---|---|---|
| 0:00 | Black, river sound, then shot 1 | |
| 0:04 | Shot 1 goes on | `title-no-script` |
| 0:09 | Shot 2, shot 11 | `chapter-1-land` |
| 0:16 | Shot 5 | `chapter-2-founders` |
| 0:23 | Shot 6, sound of stone | `chapter-3-ideas` |
| 0:28 | Shot 13 | `lower-third-first` |
| 0:32 | Shot 8, shot 9 | `chapter-4-settling` |
| 0:39 | Shot 4 | |
| 0:43 | Shot 10 | `caption-skill-dies` |
| 0:49 | Shot 16, shot 14 | `chapter-5-leaders` |
| 0:55 | Shot 17, quicker cuts of 7, 11, 3 | `caption-nobody-scripted` |
| 1:03 | Shot 12, pull away | `title-watch` |
| 1:08 | Logo sting | |
| 1:11 | | `end-card` |

Show trade, war or copper (chapters 7 to 9) only if the recorded world reached them.

## 5. Six reels, 9:16

Each is one idea: a hook in the first second, one proof, the end card.

1. **No script (20 s).** Shot 1, `title-no-script` · shots 5, 6, 8 · shot 13 · end card. Post text: "Ten founders. One valley. Nobody told them what to do."
2. **The first tool (15 s).** Shot 6 close, caption "Nobody taught them this." · shot 13 · `lower-third-first` · end card.
3. **The skill is gone (20 s).** Shot 7, caption "Only one person knows how to make this." · shot 10 · `caption-skill-dies` · end card. Use a real person and craft from the chronicle.
4. **One day in 14 seconds (18 s).** Shot 4 from one fixed camera at 100x · end card.
5. **Two windows (15 s).** Shot 18, three matched cuts, caption "The same world, two windows." · end card.
6. **They held an election (25 s).** Shot 9, caption "They kept quarrelling." · shot 16, caption "So they voted." · real vote count · `chapter-5-leaders` · end card. In the live world's own vote on day 25 it was 4, 4 and 2, and the tie led to a council.

Make missing captions by adding a line to [cards.json](cards.json) with `"kind": "caption"`.

## 6. Check before posting

- [ ] Every name, day and number matches the chronicle of the world on screen
- [ ] No "Development Build", pointer, admin token or server address in view
- [ ] Text inside the safe area, readable on a phone, and the story works muted
- [ ] Guide overlay hidden, −14 LUFS, true peak under −1 dBTP
- [ ] Only our own or CC0 sound and pictures
- [ ] Link in the description: https://srishti.rajendrakhope.com/live/
