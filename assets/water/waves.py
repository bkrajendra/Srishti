"""Makes the wave texture the Unity water shader reads. Own work, no outside sources.

    python assets/water/waves.py

Waves.png, 1024 px, repeats without a seam:
  red and green  slope of the water east and north, 0.5 is level
  blue           foam: bubbles and the lanes between them
"""
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
OUT = Path(__file__).resolve().parents[2] / "apps/unity/Assets/Srishti/Art/Water/Waves.png"
rng = np.random.default_rng(42)

ky = np.fft.fftfreq(SIZE)[:, None] * SIZE
kx = np.fft.rfftfreq(SIZE)[None] * SIZE
k = np.maximum(np.hypot(kx, ky), 1e-6)


def slopes():
    """Wind waves: most from one side, every size from long swells down to ripples."""
    along = kx / k
    strength = np.where((k >= 3) & (k < 220), k**-2.1, 0) * (0.25 + 0.75 * along**2)
    waves = np.fft.rfft2(rng.standard_normal((SIZE, SIZE))) * strength
    east = np.fft.irfft2(waves * 1j * kx, (SIZE, SIZE))
    north = np.fft.irfft2(waves * 1j * ky, (SIZE, SIZE))
    # The image's rows run down, the texture's up.
    both = np.stack([east, -north], -1)
    return np.clip(both / (both.std() * 4), -1, 1) * 0.5 + 0.5


def bubbles(cells):
    """1 on the walls between cells, 0 in their middle."""
    points = (rng.random((cells, cells, 2)) + np.stack(np.mgrid[0:cells, 0:cells], -1)) / cells
    y, x = np.mgrid[0:SIZE, 0:SIZE] / SIZE
    cy, cx = (y * cells).astype(int), (x * cells).astype(int)
    nearest = np.full((2, SIZE, SIZE), 9.0)
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            p = points[(cy + dy) % cells, (cx + dx) % cells]
            d = np.hypot((p[..., 0] - y + 0.5) % 1 - 0.5, (p[..., 1] - x + 0.5) % 1 - 0.5) * cells
            nearest = np.sort(np.concatenate([nearest, d[None]]), 0)[:2]
    return np.clip(1 - (nearest[1] - nearest[0]) * 2.2, 0, 1)


def foam():
    patches = np.fft.irfft2(np.fft.rfft2(rng.standard_normal((SIZE, SIZE))) * np.where((k >= 2) & (k < 24), k**-1.4, 0), (SIZE, SIZE))
    patches = np.clip(patches / patches.std() * 0.22 + 0.5, 0, 1)
    return np.clip((bubbles(14) * 0.45 + bubbles(37) * 0.35 + bubbles(80) * 0.2) * (0.4 + 1.2 * patches), 0, 1)


OUT.parent.mkdir(parents=True, exist_ok=True)
Image.fromarray((np.dstack([slopes(), foam()]) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)
print(f"{OUT.name}: {OUT.stat().st_size / 1e6:.1f} MB")
