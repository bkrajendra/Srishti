"""Build site/img landing shots from Unity screenshots, some as 45-degree
splits with the Babylon.js observer on the left and Unity on the right.

usage: python3 docs/landing/make-shots.py <unity-shots-dir> <babylon-dir> <out-dir>
Babylon sources are the previous site/img webp files (kept in docs/landing/babylon).
"""
import shutil
import sys
import tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

UNITY, BABYLON, DEST = (Path(a) for a in sys.argv[1:4])
# Build the whole set in a staging folder so a failed run leaves DEST untouched.
OUT = Path(tempfile.mkdtemp(prefix="landing-shots-"))
ACCENT = (247, 207, 74)


def unity(name):
    # Drop the bottom strip with Unity's "Development Build" watermark, keep 16:9.
    path = next(p for p in (UNITY / f"{name}.jpg", UNITY / f"{name}.png") if p.exists())
    im = Image.open(path).convert("RGB")
    w, h = im.size
    dx, dy = round(w / 60), round(h / 30)
    return im.crop((dx, 0, w - dx, h - dy))


def cover(im, w, h):
    s = max(w / im.width, h / im.height)
    im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)
    x, y = (im.width - w) // 2, (im.height - h) // 2
    return im.crop((x, y, x + w, y + h))


def split(left, right, w, h, at=0.5):
    """Left image above-left of a '/' line at 45 degrees through (at*w, h/2)."""
    a, b = cover(left, w, h), cover(right, w, h)
    c = at * w + h / 2  # line: x + y = c
    ss = 4  # supersampled mask for a clean edge
    m = Image.new("L", (w * ss, h * ss), 0)
    ImageDraw.Draw(m).polygon([(0, 0), (c * ss, 0), ((c - h) * ss, h * ss), (0, h * ss)], fill=255)
    m = m.resize((w, h), Image.LANCZOS)
    out = Image.composite(a, b, m)
    glow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(glow).line([(c, 0), (c - h, h)], fill=150, width=14)
    glow = glow.filter(ImageFilter.GaussianBlur(8))
    out = Image.composite(Image.new("RGB", (w, h), ACCENT), out, glow)
    line = Image.new("L", (w * ss, h * ss), 0)
    ImageDraw.Draw(line).line([(c * ss, 0), ((c - h) * ss, h * ss)], fill=255, width=3 * ss)
    out = Image.composite(Image.new("RGB", (w, h), ACCENT), out, line.resize((w, h), Image.LANCZOS))
    return out


def save(im, name, q=80):
    im.save(OUT / f"{name}.webp", "WEBP", quality=q, method=6)


W, H = 1600, 1000  # .shot img renders at 16:10
# Hero background slideshow: scenery only, crossfaded by CSS. hero.webp = first frame (fallback).
HERO = ("phase4-fix-lake", "phase4-fix-edge-above", "phase4e-valley")
for i, name in enumerate(HERO, 1):
    save(cover(unity(name), 1920, 1080), f"hero-{i}", 76)
save(cover(unity(HERO[0]), 1920, 1080), "hero", 76)
save(split(Image.open(BABYLON / "land.webp"), unity("phase5-from-above"), W, H), "land")
save(cover(unity("mpfb-three-quarter"), W, H), "founders")
save(cover(unity("actions-knap"), W, H), "firsts")
save(split(Image.open(BABYLON / "settlement.webp"), unity("phase5-village"), W, H), "settlement")
save(cover(unity("phase8-settlement"), W, H), "leaders")
save(cover(unity("phase8-person-mind"), W, H), "mind")
save(cover(unity("phase8-store"), W, H), "store")
save(cover(unity("phase5-test-palisade"), W, H), "palisade")
save(cover(unity("phase5-kiln"), W, H), "kiln")
og = split(Image.open(BABYLON / "land.webp"), unity("phase5-from-above"), 1200, 630)
og.save(OUT / "og.jpg", "JPEG", quality=85, optimize=True)

DEST.mkdir(parents=True, exist_ok=True)
for f in OUT.iterdir():
    shutil.move(str(f), DEST / f.name)
OUT.rmdir()
