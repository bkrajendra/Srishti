# Srishti brand guide

Everything needed to make videos, reels and posts that look and sound like Srishti. Start here, then open:

- [video/specs.md](video/specs.md): formats, safe areas, motion, sound, export settings and tested ffmpeg commands
- [video/shot-list.md](video/shot-list.md): what to record, how, and ready scripts for a cinematic trailer and six reels

![Logo variants](previews/logos.jpg)

## 1. What Srishti is

**Srishti (सृष्टि) means creation.** It is a persistent world that starts with ten founders, a river valley and nothing else. Settlements, leaders, beliefs, trade, war and words emerge from what its people do. You do not play it; you watch it happen.

| Use | Words |
|---|---|
| Main line | A world that grows its **own** civilisation. |
| Eyebrow | Seed to civilisation |
| Hook | Ten founders. One valley. No script. |
| What you do | You do not play it. You watch it happen. |
| Call to action | Watch the world live: `srishti.rajendrakhope.com/live` |
| One sentence | Srishti is a living world where ten founders work out tools, homes, leaders and language for themselves, and anyone can watch it live. |

### What we can say (checked 20 December 2026)

| Claim | Basis |
|---|---|
| Ten founders, zero scripted events | The live world began with 10 people; nothing in the code schedules a discovery or an election |
| 1,000 people in one world | Benchmarked at about 6.5 ms a tick (README, M6a). The live world is far smaller: 15 people on day 418, so do not show it under this claim |
| Up to 1000x playback | Speed control in both viewers |
| Discoveries, elections, beliefs, trade, raids, schools | Built and tested (README, milestones M0 to M5) |
| Runs around the clock, watch in a browser | `/live` (web viewer) and `/live2` (Unity in the browser) |

### What we must not say

- **"AI people" or "powered by ChatGPT/Claude".** A language model is optional and off in the live world, whose people use the built-in offline mind. Say "people who decide for themselves". If a recording does use a model, say which.
- **Cities, money, writing as a given.** Those may or may not emerge. Say "if it emerges", or show a world where it did.
- **"Game".** Say world, simulation or living world.
- **"Open source", until a licence is added.** The code is public on GitHub, but the repository has no licence file. "Source on GitHub" is correct today, and is what the end card says.
- **Staged scenes as live events.** Some pictures in `docs/unity-screens` are test scenes (the `mpfb-*`, `actions-craft-*` and `phase5-test-*` ones, for example). They are fine as backgrounds, not as "this happened".

### Voice

Calm, plain and a little awed, like a nature documentary. Short sentences, present tense, British spelling ("civilisation"). Name people and days: "Day 1. Kaviva works out how to make a stone tool." No hype words, no exclamation marks, no emoji on screen. Let the world supply the drama.

## 2. Logo

The mark is **seven leaves around a drop**, green at the foot to yellow at the top. It is the mark that grows on the Unity client's loading screen, drawn from the same numbers ([assets/logo/build.py](../../assets/logo/build.py)). The wordmark is new in this kit: our own drawn letters, with the drop as the dot of each i. No font is used in it.

| File (`logo/svg`, `logo/png`) | Use |
|---|---|
| `lockup-horizontal-on-dark`, `-on-light` | Default: banners, video corners, descriptions |
| `lockup-stacked-on-dark`, `-on-light` | End cards, square and vertical layouts |
| `mark-color` | Over dark pictures, in lower-thirds |
| `mark-color-disc` | Profile picture, app icon, watermark on bright footage |
| `mark-white`, `mark-black`, `*-white`, `*-black` | One colour only: print, stamps, busy footage |
| `wordmark-*` | When the mark is already on screen |
| `drop` | Tiny sizes: favicon, bullet, list marker |

**Clear space:** at least the height of the drop on every side. **Smallest size:** mark 48 px, horizontal lockup 160 px wide, drop 16 px; in 1080p video keep the mark at 72 px or more.

**Do not** recolour leaves, rotate the mark (the yellow leaf points up), add outlines or shadows, stretch it, or put the colour version on yellow or mid-green. Use a one-colour version there.

## 3. Colour

![Palette](palette/palette.png)

Source: [palette/palette.json](palette/palette.json). Also as [CSS](palette/palette.css) and as a [GIMP, Krita and Inkscape palette](palette/palette.gpl).

- **Night carries the frame, Sun carries one thing.** One yellow item per screen: a key word, the button or the drop.
- Text is Ink or Ink soft on dark. On Sun, text is Accent ink, never white.
- Ember is for the live dot, loss and war. It is not a text colour.

## 4. Type

| Role | Font | Style |
|---|---|---|
| Titles | Segoe UI Bold | Tracking −3 %, line height 1.04, sentence case |
| Second line, captions | Segoe UI Regular or Semibold | Ink soft, line height 1.35 |
| Eyebrow | Segoe UI Semibold | Capitals, tracking +16 %, Sun |
| Devanagari (सृष्टि) | Nirmala UI | Only beside the meaning, never instead of the logo |

Segoe UI and Nirmala UI come with Windows and match the viewers' interface on this PC. They are not in this folder, because their licence does not allow passing the files on. On a Mac or in an editor without them use **Inter**, with Noto Sans Devanagari (both free under the Open Font Licence). At most two lines per title and eight words per line.

## 5. Interface style in pictures

Floating tinted glass, flat pills, round corners, one yellow accent:

| Part | Value |
|---|---|
| Panel with blur | `#22261e` at 52 %, blur 20 px, saturation 160 %, 1 px white line at 16 % |
| Panel without blur | `#141712` at 78 %. Cards here use this, since a still overlay cannot blur the video |
| Corners | Panels 22 to 36 px, pills fully round |
| Button | Sun, Accent ink text, no gradient, no outline |

## 6. Picture

- **Unity is the hero.** Use it for every cinematic shot. Use the web viewer's low-poly look to explain: maps, timelines, person cards, events. Cut between them on purpose ("the same world, two windows"), never mid-scene by accident.
- Best light: early morning and late afternoon. Best subjects: river bends, autumn woods, night embers, one person at work.
- Slow camera, low horizon, people small in a big land; then one close shot of hands at work.
- Grade lightly: lift warmth a little, keep greens natural, blacks near `#0e110d`. No teal-and-orange look.
- No stock footage, stock music or generated pictures of the world. What is shown should be the simulation.

## 7. Sound

- Music, from [apps/web/public/audio/music](../../apps/web/public/audio/music): **Continuity of Life** (3:39, openings and landscapes) and **Generations of Dust** (4:04, trailer and time-lapse).
- **Check the music rights first.** Both files are tagged "made with suno". Suno gives commercial rights only to songs made while on a paid plan, and upgrading later does not cover older ones ([Suno help](https://help.suno.com/en/articles/2416769)). If these were made on the free plan, do not use them in promotion; make new ones on a paid plan or use a CC0 track.
- Notice sounds, from [audio/ui](../../apps/web/public/audio/ui): use `milestone` on a first, `loss` on a death, `dawn` and `night` on time changes. One at a time.
- Ambience, from [audio/amb](../../apps/web/public/audio/amb): river, forest, night, wind, settlement. Their origin is not written down in the repository, so confirm they are yours or CC0 before publishing with them.
- [docs/audio-plan.md](../audio-plan.md) has the wider direction: Indian instruments, no devotional chants, no real deities.

## 8. Cards

Clear PNGs, ready to lay over footage, in [16:9](video/cards-16x9) and [9:16](video/cards-9x16). The footage below is only a preview.

![Wide cards](previews/cards-16x9.jpg)

![Vertical cards](previews/cards-9x16.jpg)

To change the words, edit [video/cards.json](video/cards.json) (`*word*` turns yellow, `\n` breaks the line) and run:

```powershell
python docs/brandkit/build.py cards previews
```

`python docs/brandkit/build.py` rebuilds everything. It needs Pillow, ffmpeg and Chrome or Edge.

## 9. What is in the folder

| Path | What |
|---|---|
| `logo/svg`, `logo/png` | 17 logo files in each format |
| `palette/` | Colours as JSON, CSS, GPL and a picture |
| `video/cards-16x9`, `video/cards-9x16` | Titles, nine chapters, lower-thirds, captions, end card |
| `video/logo-sting` | The mark growing, 3.2 s: MP4 in both shapes, and with a clear background (MOV, WebM) |
| `video/guides` | Safe-area overlays for the editor. Hide them before export |
| `previews/` | Pictures used in this guide, not for publishing (some show "Development Build") |
| `build.py` | Makes all of the above |
| `reel.py`, `video/reels/` | Makes a vertical reel from stills, cards, the sting and music: `python docs/brandkit/reel.py docs/brandkit/video/reels/no-script.json`, into `exports/` (not in git) |

## 10. Rights

The logo, letters, cards, animation and palette are our own work. Art inside recordings is our own or CC0, listed in [LICENSES.md](../../apps/unity/Assets/Srishti/Art/LICENSES.md). The music was made with Suno and the notice sounds with ElevenLabs, by the project owner, so their use follows the plan they were made on (section 7). Keep it that way: nothing goes into a video that is not ours or CC0.
