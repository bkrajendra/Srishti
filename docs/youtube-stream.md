# Streaming the drone tour to YouTube

The Unity client flies the tour by itself and [OBS Studio](https://obsproject.com) sends its window to YouTube. Srishti has no streaming code of its own and never sees your stream key: OBS already handles encoding, reconnecting and RTMPS.

```mermaid
flowchart LR
    H[Srishti host] -- world stream --> U[Unity client, drone tour]
    U -- window and sound --> O[OBS Studio, NVENC]
    O -- RTMPS --> Y[YouTube Live]
```

## Before the first stream

1. **YouTube channel:** verify it and check that live streaming is allowed ([requirements](https://support.google.com/youtube/answer/2474026?hl=en-GB)).
2. **NVIDIA driver:** OBS 32.2 needs driver 570 or newer for the NVENC hardware encoder ([release notes](https://obsproject.com/blog/obs-studio-32-2-release-notes)). With an older driver, update it, or OBS falls back to encoding on the processor.
3. **Laptop:** plug it in and leave the lid open. The client keeps Windows awake during the tour.

## Start the tour

Double-click `tour.cmd` beside `Srishti.exe`. It opens a borderless 1920 × 1080 window at 30 frames a second and starts the tour as soon as the world has loaded.

| Option | Does |
|---|---|
| `-srishti-tour` | Start the tour without a key press |
| `-srishti-fps 30` | Draw 30 frames a second, so the GPU has room for OBS. The program itself runs on at 60 |
| `-srishti-host address` | Film another host, for example `127.0.0.1:8080` |

Inside the client: `T` or `Esc` stops the tour, `H` hides captions and notices for a clean picture. Settings, "Notices shown at once: Off" removes only the notices. Set the volume of music, notices and world sound in Settings before starting.

## OBS settings

| Where | Setting | Value |
|---|---|---|
| Sources | Game Capture, mode "Capture specific window" | `Srishti.exe`; "Capture Cursor" off |
| Settings, Video | Base and output resolution | 1920 × 1080 |
| | FPS | 30 |
| Settings, Output (Advanced) | Encoder | NVIDIA NVENC H.264 |
| | Rate control, bitrate | CBR, 10,000 Kbps |
| | Keyframe interval | 2 s |
| | Audio bitrate | 128 Kbps |
| Settings, Stream | Service | YouTube - RTMPS |
| Settings, Advanced | Automatically Reconnect | On |

YouTube asks for 5 to 14 Mbps for 1080p at 30 frames a second in H.264 ([bitrates](https://support.google.com/youtube/answer/2853702?hl=en)). Forests and water in motion compress badly, so stay near the upper half if your upload allows it. Keep upload speed at least 1.5 times the bitrate; on a slower line use 6,000 Kbps.

Test first with the stream set to **Unlisted** for an hour. In OBS, View, Stats must show almost no "Frames missed due to rendering lag" and no "Skipped frames due to encoding lag". Watch the recording for pauses of about half a second as well: in the Unity Editor on a GTX 1050 Ti they came when another program saved pictures of the tour. If you see them, try `-srishti-fps 60` in `tour.cmd`, with OBS still at 30.

## Running for days

- **Recordings:** YouTube archives a stream only if it is shorter than 12 hours ([archive rules](https://support.google.com/youtube/answer/6247592?hl=en)). To keep replays, stop and start the stream every 11 hours or so. For a 24/7 channel without replays, let it run.
- **Heat:** on a GTX 1050 Ti laptop the GPU was at 62 to 80 °C at 30 frames a second and reached 94 °C at 60, before OBS adds its share. Keep the vents free, and use 60 for short streams only.
- **Data:** 10 Mbps is about 4.5 GB an hour, or 108 GB a day. Check your broadband plan's fair-use limit.
- **Host restarts:** the client reconnects by itself and the tour goes on. A new world starts a new tour.
- **Do not minimise** the Srishti window; the capture would stop. It may be covered by other windows.
- **After a restart of the PC:** put shortcuts to `tour.cmd` and to `obs64.exe --startstreaming` ([parameters](https://obsproject.com/kb/launch-parameters)) in the Startup folder.
- **World speed:** at 1x or slower the tour follows people and animals. Above 2x they move too fast to film, and it shows places instead.
- **Settings:** the admin token is never on screen during the tour, but open Settings only while OBS is not live.
