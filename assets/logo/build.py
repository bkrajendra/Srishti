"""Draws the Srishti mark as the Unity client's program icon.

    python assets/logo/build.py

The numbers are those of apps/unity/Assets/Srishti/Core/Hud/Logo.cs, which draws the same mark while a
world loads. Needs Pillow. Writes apps/unity/Assets/Srishti/Art/Logo/Icon.png.
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "apps/unity/Assets/Srishti/Art/Logo/Icon.png"
SIZE, OVER = 512, 4
LEAVES, FOOT, TIP, WIDTH, SHADE = 7, 0.16, 0.98, 0.44, 0.8
GREEN, LIME, YELLOW, DARK = (0x2F, 0x7D, 0x4F), (0x9C, 0xB8, 0x3F), (0xF7, 0xCF, 0x4A), (0x14, 0x17, 0x12)
# The drop of the web icon: M32 12c6 10 14 14 14 24a14 14 0 0 1-28 0c0-10 8-14 14-24z
DROP_MIDDLE, DROP_SCALE = (32, 33), 0.0155


def curve(a, b, c, d, steps=48):
    for i in range(steps + 1):
        t = i / steps
        yield tuple((1 - t) ** 3 * p + 3 * (1 - t) ** 2 * t * q + 3 * (1 - t) * t * t * r + t ** 3 * s for p, q, r, s in zip(a, b, c, d))


def mix(a, b, t):
    return tuple(round(p + (q - p) * t) for p, q in zip(a, b))


def darker(colour):
    return tuple(round(c * SHADE) for c in colour)


def main():
    full = SIZE * OVER
    image = Image.new("RGBA", (full, full))
    pen = ImageDraw.Draw(image)
    middle, radius = full / 2, full / 2 * 0.86
    pen.ellipse((0, 0, full - 1, full - 1), fill=DARK)

    for i in range(LEAVES):
        up = (LEAVES - i) // 2
        angle = math.radians((-1 if i % 2 == 0 else 1) * up * 360 / LEAVES)
        t = i / (LEAVES - 1)
        colour = mix(GREEN, LIME, t * 2) if t < 0.5 else mix(LIME, YELLOW, t * 2 - 1)
        along = (math.sin(angle), -math.cos(angle))
        across = (-along[1], along[0])
        side, reach = radius * WIDTH / 2 / 0.75, radius * (TIP - FOOT)

        def at(u, v):
            return tuple(middle + along[k] * (radius * FOOT + v * reach) + across[k] * u * side for k in (0, 1))

        left = list(curve(at(0, 0), at(-1.1, 0.22), at(-0.9, 0.72), at(0, 1)))
        right = list(curve(at(0, 1), at(0.9, 0.72), at(1.1, 0.22), at(0, 0)))
        pen.polygon(left + right, fill=darker(colour))
        pen.polygon(left, fill=colour)
        pen.line([at(0, 0.1), at(0, 0.9)], fill=mix(colour, DARK, 0.4), width=round(radius * 0.014))

    scale = radius * DROP_SCALE
    grid = list(curve((32, 12), (38, 22), (46, 26), (46, 36)))
    grid += [(32 + 14 * math.cos(math.radians(a)), 36 + 14 * math.sin(math.radians(a))) for a in range(0, 181, 3)]
    grid += list(curve((18, 36), (18, 26), (26, 22), (32, 12)))
    drop = [(middle + (x - DROP_MIDDLE[0]) * scale, middle + (y - DROP_MIDDLE[1]) * scale) for x, y in grid]
    rim = scale * 2.5
    for x, y in drop:
        pen.ellipse((x - rim, y - rim, x + rim, y + rim), fill=DARK)
    pen.polygon(drop, fill=YELLOW)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    image.resize((SIZE, SIZE), Image.LANCZOS).save(OUT)


if __name__ == "__main__":
    main()
