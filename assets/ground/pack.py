"""Packs the ground scans into the two images the Unity ground shader reads.

    python assets/ground/pack.py <folder with the downloaded maps>

Each image is a sheet of 4 x 2 textures of 2048 px, in the order of GroundLayer (GroundCover.cs), which
Unity imports as a texture array:
  GroundColour.jpg   colour, with a little of the scan's own shading
  GroundSurface.jpg  red and green: normal map x and y; blue: height
Where the scans come from is in apps/unity/Assets/Srishti/Art/LICENSES.md.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 2048
COLUMNS = 4
OUT = Path(__file__).resolve().parents[2] / "apps/unity/Assets/Srishti/Art/Terrain"
# In the order of GroundLayer; the colour map's name differs between scans.
LAYERS = [
    ("leafy_grass", "diff"),
    ("forest_leaves_02", "diffuse"),
    ("rock_face_03", "diff"),
    ("rock_ground_02", "diff"),
    ("red_laterite_soil_stones", "diff"),
    ("coast_sand_01", "diff"),
    ("ganges_river_pebbles", "diff"),
    ("snow_02", "diff"),
]


def load(folder, name, mode):
    image = Image.open(folder / f"{name}_2k.jpg").convert(mode)
    if image.size != (SIZE, SIZE):
        sys.exit(f"{name} is {image.size}, not {SIZE} px square")
    return np.asarray(image, dtype=np.float32) / 255


def main(folder):
    rows = -(-len(LAYERS) // COLUMNS)
    colour = np.zeros((rows * SIZE, COLUMNS * SIZE, 3), np.float32)
    surface = np.zeros_like(colour)
    for i, (name, diffuse) in enumerate(LAYERS):
        y, x = i // COLUMNS * SIZE, i % COLUMNS * SIZE
        place = np.s_[y : y + SIZE, x : x + SIZE]
        shade = load(folder, f"{name}_arm", "RGB")[..., :1]
        colour[place] = load(folder, f"{name}_{diffuse}", "RGB") * (0.5 + 0.5 * shade)
        height = load(folder, f"{name}_disp", "L")
        low, high = np.percentile(height, [1, 99])
        surface[place][..., :2] = load(folder, f"{name}_nor_gl", "RGB")[..., :2]
        surface[place][..., 2] = np.clip((height - low) / max(high - low, 1e-3), 0, 1)
    OUT.mkdir(parents=True, exist_ok=True)
    for name, sheet, quality in (("GroundColour", colour, 90), ("GroundSurface", surface, 92)):
        path = OUT / f"{name}.jpg"
        # Full colour resolution: the channels of the surface map are not colours.
        Image.fromarray((sheet * 255 + 0.5).astype(np.uint8)).save(path, quality=quality, subsampling=0)
        print(f"{path.name}: {path.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
