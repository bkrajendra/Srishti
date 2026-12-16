# Terrain generation: how it works and rules for realistic landscapes

Status: proposal, 2026-12-16. Applies to new worlds only: a world's terrain is stored in its snapshot (`crates/srishti-domain/src/snapshot.rs`), so existing worlds keep theirs.

## 1. How a world's land is made today

### 1.1 Simulation (Rust, `crates/srishti-simulation/src/worldgen.rs`, `generate_terrain`)

The world is a grid of 10 m tiles (default 96 × 96, so 960 m across). Each tile gets one elevation and one terrain kind.

1. **River first.** A random walk from the north edge to the south edge, two tiles wide, moving at most one tile sideways per row. It ignores the land's slope.
2. **Raw height per tile**, mixed from three value-noise fields:
   - *rolling*: fractal noise with cells of 24, 10 and 4 tiles;
   - *edge*: rises towards the east and west map edges;
   - *range*: ridged noise (`1 - |2n - 1|`, cells 22 and 9 tiles) **cubed**, only where a broad mask (36-tile cells) allows mountains.
   - Formula: `(0.45 rolling + 0.25 edge + 0.9 range) × (0.3 + 0.7 valley)`, where *valley* lowers land within 16 tiles of the river.
3. **Normalise every seed to the full relief**, then raise to the power 1.35 so lowlands are broad and peaks sharp; map to 4 to 320 m (`MAX_ELEVATION_M`).
4. **Terrain kind** by thresholds: hollows below 0.3 become ponds; above 0.6 mountain; above 0.42 and dry rock; above 0.3 hill; damp land forest; else grass. Clay on damp banks.

### 1.2 Unity client (`apps/unity/Assets/Srishti/Core/Landscape/HeightField.cs`)

Smooth interpolation between tile centres, plus seeded detail: up to 1.5 m on walkable ground, and on steep rock up to about 18 m of ridges, gullies and ledges, so cliffs don't look like smooth walls.

## 2. Why peaks look like spikes

| Cause | Effect |
|---|---|
| Relief is always stretched to 320 m, whatever the map size | On a 960 m map a 300 m peak needs a base of about 1 km to look like a real mountain; it gets one to three tiles |
| Ridged noise with 90 to 220 m wavelengths, cubed, then the power curve | Crests a tile or two wide, slopes of 60° to 80° over hundreds of metres |
| No erosion or slope limit | Nothing rounds summits, cuts valleys or builds scree and fans at mountain feet |
| River laid down before the land and not downhill | Valleys don't drain; ponds sit on slopes |
| Unity ridge detail (`1 - 2|n|` creases) on already steep tiles | Sharpens crests further |

Measured baseline (seeds 42, 7, 11, 3, 99 at 96 and 304 tiles, 2026-12-16): Mountain tiles median slope 62° to 71° (steepest 10 % above 74° to 79°, maximum 78° to 83°); Hill and Rock tiles median 47° to 56°; 15 % to 31 % of all land steeper than 45°; largest step between neighbouring tiles 51 to 82 m; 70 to 138 separate peaks above 190 m on a 304 world, with only 29 to 38 tiles near each top within 50 m of its height.

Real mountains: average flank slopes of 25° to 40°, cliffs only in short bands, summits rounded or connected by ridges with saddles and spurs, dendritic valleys, scree slopes at about 35°, and a few high summits among many lower ones.

## 3. Rules for realistic generation

Each rule is measurable, so a test can check every seed.

| # | Rule | Check |
|---|---|---|
| R1 | **Relief scales with map size.** Highest summit above the lowest valley ≈ 0.25 × map width in metres, capped at 320 m (96-tile map: about 240 m; 304-tile: 320 m). | max − min elevation within ±10 % of target |
| R2 | **Mountains are wide.** A summit's base (land above the surrounding hills) is at least 4 × its height above them. | no tile rises more than R3's limit over its neighbour |
| R3 | **Slope limits by material** (talus angle; rise per 10 m tile): soil and grass 30° (5.8 m), hills 35° (7.0 m), rock 45° (10 m), cliffs up to 70° only in bands at most 2 tiles long. | per-tile slope histogram; share of cliff tiles under 3 % of mountain area |
| R4 | **Ranges, not spikes.** Ridged multifractal with domain warping at 30 to 80 tile wavelengths: connected crests with saddles and spurs; summit heights follow a falling distribution (few high, many low). | at most 1 summit above 90 % relief per 5,000 tiles |
| R5 | **Erosion.** Thermal erosion (material slides until R3 holds) then hydraulic erosion (water droplets carve valleys and drop sediment): rounded summits, gullies, scree and fans at mountain feet, flat floodplains. | deterministic per seed; elevation change bounded |
| R6 | **Water flows downhill.** Fill depressions, compute flow direction and accumulation; rivers start where accumulation passes a threshold and widen downstream; lakes only in filled basins, with a level surface; every world still has a river crossing the map. | every river tile drains to a lower tile, a lake or the map edge; no water tile on a slope over 2° |
| R7 | **Valley shape.** V-shaped in the mountains, wide floodplains downstream. | cross-section width grows with accumulation |
| R8 | **Bands by height and slope**: forest and grass below the tree line (about 75 % of relief), sparse conifers above, bare rock and snow near the top; rock exposed wherever slope exceeds 35°; clay and sand on banks. | kind thresholds from elevation, slope and moisture |
| R9 | **Livability kept.** Walkable land at least 55 % of the map, fresh water within 25 tiles of 90 % of walkable tiles, founding camps reachable from each other. | same checks as today's worldgen tests plus these |

## 4. Options

| | A. Unity only | B. New world generator in Rust (recommended) |
|---|---|---|
| What | Smooth and broaden mountain tiles in the drawn heightmap (people can't enter them), relax slopes to R3 visually, soften Unity's ridge creases | Implement R1 to R9 in `generate_terrain`, deterministic; Unity's detail layer then only adds texture-scale relief |
| Fixes | Look of summits in Unity only | Root cause, for Unity and the browser, plus drainage and lakes |
| Limits | Simulation heights and kinds stay spiky; ponds on slopes remain; web unchanged | Changes the engine (worldgen only, new worlds only); soak tests must confirm survival and settlement behaviour |
| Effort | 1 to 1.5 days | 4 to 5 days including tests and 30-year soaks |
| Sim version | unchanged | minor bump (new worlds differ per seed) |

Recommendation: **B**. The shape problems start in generation; patching only the drawing leaves the simulation, the browser and the water network unrealistic. It touches only world generation, existing worlds keep their land, and the soak tests already in CI guard behaviour.
