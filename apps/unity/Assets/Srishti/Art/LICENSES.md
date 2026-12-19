# Third-party art licences

Own work or CC0 only; anything else needs owner approval per asset.

| Asset | Source URL | Licence | Fetched | Files |
|---|---|---|---|---|
| Leafy Grass, by Charlotte Baglioni | https://polyhaven.com/a/leafy_grass | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Forest Leaves 02, by Rob Tuytel | https://polyhaven.com/a/forest_leaves_02 | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Rock Face 03, by Dario Barresi, Rico Cilliers | https://polyhaven.com/a/rock_face_03 | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Rock Ground 02, by Rob Tuytel | https://polyhaven.com/a/rock_ground_02 | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Red Laterite Soil Stones, by Amal Kumar | https://polyhaven.com/a/red_laterite_soil_stones | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Coast Sand 01, by Rob Tuytel | https://polyhaven.com/a/coast_sand_01 | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Ganges River Pebbles, by Amal Kumar | https://polyhaven.com/a/ganges_river_pebbles | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| Snow 02, by Rob Tuytel | https://polyhaven.com/a/snow_02 | CC0 | 2026-12-16 | `Terrain/GroundColour.jpg`, `Terrain/GroundSurface.jpg` |
| MakeHuman base mesh, targets and game_engine rig, as shipped in MPFB 2.0.18 | https://extensions.blender.org/add-ons/mpfb/ | CC0 (the add-on's code is GPL and is not included) | 2026-12-19 | `Models/Figures/HumanMale.fbx`, `Models/Figures/HumanFemale.fbx` |
| MakeHuman system assets: bodies male1591, female1605; hair short01, ponytail01 | https://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip | CC0 | 2026-12-19 | `Models/Figures/HumanMale.fbx`, `Models/Figures/HumanFemale.fbx` |

## Ground textures

The eight scans above are packed into two images by `assets/ground/pack.py`. The downloads themselves are
not in the repository. To fetch them again, take the 2K JPG of these maps of each scan:

- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/leafy_grass/`: `leafy_grass_diff_2k.jpg`, `leafy_grass_nor_gl_2k.jpg`, `leafy_grass_arm_2k.jpg`, `leafy_grass_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/forest_leaves_02/`: `forest_leaves_02_diffuse_2k.jpg`, `forest_leaves_02_nor_gl_2k.jpg`, `forest_leaves_02_arm_2k.jpg`, `forest_leaves_02_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/rock_face_03/`: `rock_face_03_diff_2k.jpg`, `rock_face_03_nor_gl_2k.jpg`, `rock_face_03_arm_2k.jpg`, `rock_face_03_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/rock_ground_02/`: `rock_ground_02_diff_2k.jpg`, `rock_ground_02_nor_gl_2k.jpg`, `rock_ground_02_arm_2k.jpg`, `rock_ground_02_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/red_laterite_soil_stones/`: `red_laterite_soil_stones_diff_2k.jpg`, `red_laterite_soil_stones_nor_gl_2k.jpg`, `red_laterite_soil_stones_arm_2k.jpg`, `red_laterite_soil_stones_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/coast_sand_01/`: `coast_sand_01_diff_2k.jpg`, `coast_sand_01_nor_gl_2k.jpg`, `coast_sand_01_arm_2k.jpg`, `coast_sand_01_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/ganges_river_pebbles/`: `ganges_river_pebbles_diff_2k.jpg`, `ganges_river_pebbles_nor_gl_2k.jpg`, `ganges_river_pebbles_arm_2k.jpg`, `ganges_river_pebbles_disp_2k.jpg`
- `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/snow_02/`: `snow_02_diff_2k.jpg`, `snow_02_nor_gl_2k.jpg`, `snow_02_arm_2k.jpg`, `snow_02_disp_2k.jpg`

## Our own textures

`Water/Waves.png` is made by `assets/water/waves.py`.

## Our own plants

Everything in `Vegetation/` and `Models/Vegetation/` (trees, bushes, ferns, their leaves, bark and far
pictures) is made from nothing by `assets/blender/vegetation/build.py`. No outside files are used.

## Our own rocks

`Models/Rocks/Rocks.fbx` is made from nothing by `assets/blender/rocks/build.py`. The rocks wear the
ground's cliff texture listed above.

## Our own buildings and resources

Huts, fields, fences, kilns, ruins, stumps, piles and berries are drawn by code when the program starts
(`Core/Props/PropShapes.cs`). No outside files are used.

## Our own sounds

The music beds (`apps/web/public/audio/music`) and the seven notice sounds (`apps/web/public/audio/ui`)
are the project owner's own, made for Srishti (the notice sounds with ElevenLabs Sound Effects, see
`docs/audio-plan.md`). The client reads them from the web observer's folder and a build copies them; no
other copy is kept. The stand-in wind and running water are made by code (`Core/Audio/NoiseLoop.cs`).
No outside sounds are used.

## Our own logo

The Srishti mark, seven leaves around the drop of the web icon, is our own drawing. The client draws it
from numbers (`Core/Hud/Logo.cs`), and `assets/logo/build.py` makes the program icon `Logo/Icon.png` from
the same ones. No outside images or fonts are used.

## People

`Models/Figures/HumanMale.fbx` and `HumanFemale.fbx` are made by `assets/blender/human-mpfb`: `build.py` makes the
bodies from the CC0 MakeHuman files above and the presets beside it, and `export_fbx.py` joins and exports them.
The pack's files are not in the repository; MPFB reads them from its own data folder, into which the zip is
unpacked (sha256 `b542127a8e25547c7c29c19f2d1d2adb9a664c80396ecd694095dbc8028a0107`). Nothing of the pack's CC-BY
sister packs is used. The brows, the clothes and the colours are our own, and the movements are those of the
project owner's own human, from their Blender file, with those of `actions.py` in the same folder, which is our own
(lifting, carrying, chopping, digging, gathering, building, making tools, sleeping and resting).

`Models/Props/Props.fbx`, the sixteen things that people carry and work with (logs, stone, ore, clay, pot, bundle,
hammerstone, core, stone tool, stone and copper axe, digging stick, pole, berries, fibre, cord), is our own work,
made from nothing by `assets/blender/human-mpfb/props.py`. No outside model or texture is used.

## Our own animals

The animals beside them are made from nothing by `assets/blender/animals/build.py`.
