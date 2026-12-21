"""Makes a vertical reel from stills, brand cards, the logo sting and music, as one reel file describes.

    python docs/brandkit/reel.py docs/brandkit/video/reels/no-script.json

Each shot is a still that drifts slowly (a crop that moves and zooms, measured in parts of the picture), with
any cards from video/cards-9x16 faded in over it. Then come the logo sting and the end card. Output goes to
docs/brandkit/exports/, which git ignores. Needs Pillow and ffmpeg.
"""
import json
import os
import subprocess
import sys
from functools import lru_cache
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
W, H, FPS = 1080, 1920, 30
STING = HERE / "video/logo-sting/logo-sting-9x16.mp4"


def smooth(t):
    return t * t * (3 - 2 * t)


def box(still, start, end, t):
    """The part of the still in view at t (0 to 1): a 9:16 window whose middle and height move from start to end.
    x and y are where the middle is, as parts of the width and height; zoom 1 is the full height of the still."""
    s = smooth(t)
    pick = lambda k, d: start.get(k, d) + (end.get(k, start.get(k, d)) - start.get(k, d)) * s
    h = still.height / pick("zoom", 1)
    w = h * W / H
    x = min(max(pick("x", .5) * still.width, w / 2), still.width - w / 2)
    y = min(max(pick("y", .5) * still.height, h / 2), still.height - h / 2)
    return x - w / 2, y - h / 2, w, h


@lru_cache(maxsize=8)
def picture(path):
    """Each worker reads a still or a card once, not once a frame."""
    return Image.open(path).convert("RGBA" if path.suffix == ".png" else "RGB")


def frame(job):
    shot, t = job
    still = picture(ROOT / shot["still"])
    x, y, w, h = box(still, shot.get("from", {}), shot.get("to", {}), t / shot["seconds"])
    # A box in fractions of a pixel, so a slow move does not judder.
    image = still.resize((W, H), Image.BICUBIC, box=(x, y, x + w, y + h)).convert("RGBA")
    for card in shot.get("cards", []):
        start, length, fade = card.get("at", 0), card.get("for", shot["seconds"]), card.get("fade", .4)
        shown = min(max((t - start) / fade, 0), max((start + length - t) / fade, 0), 1) if t >= start else 0
        if shown <= 0:
            continue
        art = picture(HERE / "video/cards-9x16" / f"{card['card']}.png").copy()
        art.putalpha(art.getchannel("A").point(lambda a: round(a * smooth(shown))))
        # Chapters and lower-thirds slide in 14 px from the left, as the interface does.
        layer = Image.new("RGBA", (W, H))
        layer.alpha_composite(art, (round(-14 * (1 - smooth(shown))) if card.get("slide") else 0, 0))
        image.alpha_composite(layer)
    return image.convert("RGB").tobytes()


def main(path):
    reel = json.loads(Path(path).read_text("utf-8"))
    out = HERE / "exports" / f"{Path(path).stem}.mp4"
    out.parent.mkdir(exist_ok=True)
    jobs, body = [], 0.0
    for shot in reel["shots"]:
        jobs += [(shot, n / FPS) for n in range(round(shot["seconds"] * FPS))]
        body += shot["seconds"]
    end = reel.get("end_seconds", 2)
    total = body + 3.2 + end
    music = reel["music"]
    sounds = reel.get("sounds", [])
    inputs = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-framerate", FPS, "-i", "-", "-i", STING,
              "-loop", 1, "-framerate", FPS, "-t", end, "-i", HERE / "video/cards-9x16/end-card.png",
              "-ss", music.get("from", 0), "-t", total, "-i", ROOT / music["file"]]
    for sound in sounds:
        inputs += ["-i", ROOT / sound["file"]]
    mix = f"[3:a]volume={music.get('gain_db', 0)}dB,afade=in:d=1,afade=out:st={total - 2.5:.2f}:d=2.5[m]"
    names = "[m]"
    for i, sound in enumerate(sounds):
        delay = round(sound["at"] * 1000)
        mix += f";[{4 + i}:a]volume={sound.get('gain_db', 0)}dB,adelay={delay}|{delay}[s{i}]"
        names += f"[s{i}]"
    mix += f";{names}amix=inputs={1 + len(sounds)}:normalize=0,loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000[a]"
    video = (f"[0:v]setsar=1[b];[1:v]fps={FPS},setsar=1[s];[2:v]scale={W}:{H},format=rgb24,setsar=1[e];"
             f"[b][s][e]concat=n=3:v=1:a=0,scale=out_color_matrix=bt709,format=yuv420p[v]")
    encoder = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", *map(str, [*inputs, "-filter_complex", f"{video};{mix}", "-map", "[v]", "-map", "[a]", "-t", total,
           "-c:v", "libx264", "-preset", "slow", "-crf", 17, "-profile:v", "high", "-color_primaries", "bt709",
           "-color_trc", "bt709", "-colorspace", "bt709", "-c:a", "aac", "-b:a", "384k", "-movflags", "+faststart", out])], stdin=subprocess.PIPE)
    # Frames are drawn in parallel and handed to ffmpeg in order; nothing is written to disk.
    with ProcessPoolExecutor(min(6, os.cpu_count() or 1)) as pool:
        for data in pool.map(frame, jobs, chunksize=10):
            encoder.stdin.write(data)
    encoder.stdin.close()
    if encoder.wait():
        sys.exit("ffmpeg failed")
    print(f"{out.relative_to(ROOT).as_posix()}  {total:.1f} s  {out.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else sys.exit(__doc__))
