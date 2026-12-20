# Video specs

## 1. Formats

| | Cinematic | Reel |
|---|---|---|
| Shape | 16:9, 1920 × 1080 (3840 × 2160 if recorded in 4K) | 9:16, 1080 × 1920 |
| For | YouTube, website, GitHub | Instagram Reels, YouTube Shorts, TikTok |
| Length | 60 to 90 s trailer, 2 to 4 min story | 15 to 30 s, 45 s at most |
| Frame rate | 30 fps, or 60 if recorded at 60 | 30 fps |
| Picture | Optional 2.39:1 bars in `#0e110d` (138 px top and bottom) | Full frame, no bars |
| First words on screen | By 4 s | By 1 s |
| Ending | Logo sting, then end card 4 s | End card 2 s |

Shorts and Reels both take up to 3 minutes, and Reels over 3 minutes are reported not to be recommended to new viewers. The lengths above are our own choice, well inside that. A Reel's cover is cropped to 3:4 on the profile grid, so keep cover text in the middle 1440 px.

## 2. Safe areas

Overlays to load as the top track: [16:9](guides/safe-area-16x9.png), [9:16](guides/safe-area-9x16.png). Yellow box: keep text inside. Red: do not use for text. Blue: 2.39:1 bars (wide) or the 3:4 cover crop (tall). Green: what a centred 9:16 cut keeps of a wide shot.

| | Left | Top | Right | Bottom |
|---|---|---|---|---|
| 16:9 | 96 px | 54 px | 96 px | 54 px |
| 9:16 | 60 px | 220 px | 120 px | 420 px |

The vertical numbers take the widest margins from several published guides for Reels, Shorts and TikTok, which disagree with each other, so one export fits all three. Platforms move their buttons; check the preview in each app before posting.

## 3. Motion

Same feel as the interface: things settle, nothing bounces.

| What | In | Hold | Out |
|---|---|---|---|
| Title card | Fade 400 ms | 2.5 to 3.5 s | Fade 400 ms |
| Chapter, lower-third | Fade and slide 14 px from the left, 320 ms | 3 to 4 s | Fade 320 ms |
| Caption | Fade 200 ms | Reading time: words ÷ 3 in seconds, at least 1.5 s | Cut or fade 200 ms |
| End card | Fade 400 ms | 4 s wide, 2 s reel | Cut |

Easing: `cubic-bezier(0.2, 0.8, 0.2, 1)`, or "ease out" in an editor. Between shots use hard cuts on the beat, or a 12-frame dissolve for time passing. No whip pans, glitches or zoom punches.

**Logo sting** ([logo-sting](logo-sting)): the leaves grow in 2.1 s, then the word settles; 3.2 s at 30 fps, silent.

| File | Use |
|---|---|
| `logo-sting-16x9.mp4`, `logo-sting-9x16.mp4` | On Night, works in every editor |
| `logo-sting-alpha.mov` | Clear background, ProRes 4444, for Resolve, Premiere and After Effects |
| `logo-sting-alpha.webm` | Clear background, VP9, for web pages |

## 4. Sound

- Final mix −14 LUFS integrated, true peak −1 dBTP, 48 kHz stereo.
- Both music tracks are already about −14 LUFS but peak at 0 dB, so run the limiter or the `loudnorm` step below.
- With a voice: music 12 to 16 dB under it. With world sound only: music 6 dB under.
- Many people watch reels muted. The story must work from the captions alone.

## 5. Export

| | 1080p | 4K |
|---|---|---|
| Container, codec | MP4, H.264 High, 4:2:0, BT.709, progressive | the same |
| Video bitrate, 24 to 30 fps | 10 Mbps or more | 35 to 45 Mbps |
| Video bitrate, 48 to 60 fps | 15 Mbps or more | 53 to 68 Mbps |
| Audio | AAC 384 kbps stereo, 48 kHz | the same |

Names: `srishti_<what>_<shape>_<version>.mp4`, such as `srishti_trailer_16x9_v01.mp4`. Keep recordings and exports out of git.

## 6. Commands

Run in the repository root. The reel command was tested on this PC with a still picture as `shot.mp4`.

A reel from one wide shot of 6 s: crop, title from 1 s to 5 s, logo sting, music at −14 LUFS:

```powershell
ffmpeg -i shot.mp4 -loop 1 -framerate 30 -t 4 -i docs/brandkit/video/cards-9x16/title-main.png -i docs/brandkit/video/logo-sting/logo-sting-9x16.mp4 -i apps/web/public/audio/music/generations_of_dust.mp3 -filter_complex "[0:v]crop=ih*9/16:ih,scale=1080:1920:flags=lanczos,setsar=1,fps=30[bg];[1:v]format=rgba,fade=in:st=0:d=0.4:alpha=1,fade=out:st=3.6:d=0.4:alpha=1,setpts=PTS+1/TB[card];[bg][card]overlay=eof_action=pass[a];[2:v]setsar=1[b];[a][b]concat=n=2:v=1,format=yuv420p[v];[3:a]loudnorm=I=-14:TP=-1:LRA=11,afade=in:d=0.5,afade=out:st=8:d=1.2[s]" -map "[v]" -map "[s]" -shortest -c:v libx264 -crf 18 -preset slow -c:a aac -b:a 384k -ar 48000 -movflags +faststart reel.mp4
```

Cinema bars on a 1080p shot:

```powershell
ffmpeg -i shot.mp4 -vf "crop=1920:804,pad=1920:1080:0:138:color=0x0e110d" -c:v libx264 -crf 16 -c:a copy wide.mp4
```

A 9:16 cut from 1080p footage keeps only 608 px of width and is enlarged 1.8 times, so it looks soft. For reels prefer a tall window (see the shot list) or 4K footage.

## Sources

Checked 20 December 2026. Safe areas and Reels length come from third-party guides and may change.

- [YouTube: recommended upload encoding settings](https://support.google.com/youtube/answer/1722171?hl=en) (cached copies differ for 1080p: 8 or 10 Mbps, and 12 or 15 at high frame rates; the higher is used here)
- [YouTube: three-minute Shorts](https://support.google.com/youtube/answer/15424877?hl=en)
- [Buffer: Instagram Reels length](https://buffer.com/resources/instagram-reels-length) and [image sizes](https://buffer.com/resources/instagram-image-size/)
- [AdaptlyPost: social media safe zones 2026](https://adaptlypost.com/blog/social-media-safe-zones-2026-complete-guide), [invideo: Reel size guide](https://invideo.io/blog/instagram-reel-size-guide/)
