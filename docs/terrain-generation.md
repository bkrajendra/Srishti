# Terrain generation: how it works and rules for realistic landscapes

Status: option B implemented 2026-12-16 (sim 0.25.0), reworked 2026-12-17 (sim 0.26.0, [section 6](#6-sim-0260-river-cut-ranges)), see [section 5](#5-implementation-sim-0250). Applies to new worlds only: a world's terrain is stored in its snapshot (`crates/srishti-domain/src/snapshot.rs`), so existing worlds keep theirs.

## 1. How a world's land was made up to sim 0.24

### 1.1 Simulation (Rust, `crates/srishti-simulation/src/worldgen.rs`, `generate_terrain`, replaced in 0.25.0)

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
| R1 | **Relief scales with map size.** Highest summit above the lowest valley ≈ 0.18 × map width in metres (0.25 until sim 0.26), capped at 320 m (96-tile map: about 173 m; 178 tiles and up: 320 m). | max − min elevation within ±10 % of target |
| R2 | **Mountains are wide.** A summit's base (land above the surrounding hills) is at least 4 × its height above them. | no tile rises more than R3's limit over its neighbour |
| R3 | **Slope limits by material** (talus angle; rise per 10 m tile): soil and grass 30° (5.8 m), hills 35° (7.0 m), rock 45° (10 m), cliffs up to 70° only in bands at most 2 tiles long. | per-tile slope histogram; share of cliff tiles under 3 % of mountain area |
| R4 | **Ranges, not spikes.** Ridged multifractal with domain warping at 30 to 80 tile wavelengths: connected crests with saddles and spurs; summit heights follow a falling distribution (few high, many low). | at most 1 summit above 90 % relief per 4,000 tiles (5,000 until sim 0.26); the highest stands inland with cut flanks |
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

Decision (2026-12-16): **B**, built. The shape problems start in generation; patching only the drawing leaves the simulation, the browser and the water network unrealistic. It touches only world generation, existing worlds keep their land, and the soak tests already in CI guard behaviour.

## 5. Implementation (sim 0.25.0)

Code: `crates/srishti-simulation/src/landform.rs` (`generate`), called from `worldgen::generate_terrain`. Deterministic per seed; erosion draws from its own seeded stream.

### 5.1 Pipeline

1. **Base relief** (`base_relief`). Domain-warped rolling ground (40-tile cells); *massifs*, a smooth envelope whose cells are `0.3 × relief` tiles wide (72 tiles on a 96-tile map) so a mountain's base comes out several times its height; a ridged multifractal (Musgrave, 40-tile cells, 4 octaves) laid over the massifs at a fifth of their height for crests, spurs and saddles; land rising to the east and west edges, one side higher than the other per seed; a gentle north-to-south tilt; a meandering valley axis that lowers the land within 30 % of the map width and a shallow trough on it. Box-blurred twice (radius 2) to round crests. Raised to the power 1.15, then 1.45, so lowlands stay broad and one summit stands clear of the rest.
2. **Settle** (`settle`, `thermal_erosion`). Scaled to the relief target (R1), then up to 60 sliding passes move material downhill wherever a tile stands above its talus limit, and a two-way chamfer sweep cuts back anything still too steep. Talus rises with height from 30° (5.8 m per tile) on the lowlands to 39° (8.2 m) above 60 % of the relief, under rock's 45°. Repeated until the relief holds within 4 %.
3. **Hydraulic erosion** (`hydraulic_erosion`). Two droplets per tile, 40 steps each: they pick up sediment while they speed downhill and drop it where they slow, cutting gullies and leaving fans. At most 0.5 m is cut per step and never below where the water goes next, so no pits; the deepest gully on seed 1 is 38 m.
4. **Floodplains** (`carve_floodplains`). Where at least twice the river threshold drains through, the land within `1.6 × log2(flow / threshold)` tiles (up to 7) is lowered to a plain rising 0.3 m per tile from the channel. Small streams keep V-shaped valleys. Then settle again (step 2).
5. **Water** (`hydrology`). Priority flood (Barnes 2014) to the south, east and west edges gives each depression its spill level. Basins at least 2 m deep and 4 tiles wide, off the map edge, become lakes with a level surface (up to 5 % of the map); shallower ones silt up into flats. D8 flow and accumulation on the filled surface; tiles draining at least `tiles / 25` (150 to 350) upstream tiles are river, so only main streams become water: water can't be crossed on foot and every channel splits the land. Channels draining 6 × that take in their lower bank; each lake's outflow runs down to the next water; a channel that steps diagonally takes in its lower corner tile, so no one slips between two water corners. The trunk river starts at the lowest north-edge tile whose water reaches the south edge and follows the flow to it. If none does, it cuts a gorge south over the lowest saddles, never climbing.
6. **Kinds** (`classify`). Water; Mountain above 80 % of the relief or on rare slopes over 45° above 40 % of it; Rock above the tree line (75 %), on slopes over 35°, or high and dry; Hill on slopes over 30° or above 35 % of the relief (forest on damp, gentle low hills); Forest on damp land; Grass otherwise; Clay on a third of damp banks.

Snow and sparse conifers (R8) are drawn by the renderers from height and slope; no new tile kinds were added, so the protocol and clients are unchanged.

### 5.2 Rule tests

`cargo test -p srishti-simulation landform` runs each rule on 18 worlds (seeds 42, 7, 11, 3, 99, 2026 at 64, 96 and 160 tiles). `cargo test -p srishti-simulation --release landform::tests::report -- --ignored --nocapture` prints every rule per world; `TERRAIN_SEEDS=40` sweeps seeds 0 to 39 (120 worlds; on 2026-12-16 two missed one rule each: seed 33 at 96 tiles has water near 68 % of its land, seed 17 at 160 tiles has valley sides as steep by its big river as by its mountain streams).

| Rule | Test | Check |
|---|---|---|
| R1 | `r1_relief_scales_with_map_size` | relief within ±10 % of `min(0.18 × width m, 320)` |
| R2 | `r2_mountains_are_broad` | from the highest summit to its foot (lowlands + 10 % of its height), mean distance ≥ 1.25 × height and minimum ≥ 1 × height. Bases measure 2.5 to 4 × the height: the 4 × of the rule holds on open sides, the main valley and the map edge cut the others short |
| R3 | `r3_slopes_stay_under_talus_limits` | under 3 % of land over its kind's limit (soil 30°, hill 35°, rock 45°), under 3 % steeper than 45°, Mountain median ≤ 40.5° |
| R4 | `r4_few_high_summits` | distinct summits above 90 % of the relief with prominence ≥ 10 % of it: at most 1 per 4,000 tiles (maps of 96 tiles and more) |
| R4 | `r4_summits_inland_with_cut_flanks` | the highest summit at least 5 % of the map width from every edge; on rings 3 tiles out to a fifth of the map around it, height varies by at least 0.15 × its drop (median), where a plain cone gives about 0 |
| R5 | `r5_erosion_is_deterministic_and_bounded` | same seed, same land; erosion changes the land but moves no tile more than a quarter of the relief |
| R6 | `r6_water_flows_downhill_and_lakes_are_level` | every water tile reaches the map edge without climbing; one body of water touches two opposite edges; lakes level and never above their banks |
| R7 | `r7_valleys_widen_downstream` | land within 3 tiles of big rivers is gentler on average than beside streams high in the mountains |
| R8 | `r8_bands_by_height_and_slope` | no forest above the tree line, only Mountain above 80 %, grass and forest under 30° except on banks |
| R9 | `r9_land_stays_livable` | walkable land ≥ 55 % of the map; water within 25 tiles of ≥ 70 % of it (the proposal said 90 %; with only main streams as water, 73 % to 97 % measured, against 38 % to 86 % before); at most 15 % of it in pockets smaller than a tenth of the map. Camps joined to each other: `worldgen` band tests |

### 5.3 Before and after

Same seeds (42, 7, 11, 3, 99) at 96 and 304 tiles; slope is the steepest step to a 4-neighbour.

| | Before (0.24) | After (0.25.0) |
|---|---|---|
| Mountain tiles, median slope | 70° to 75° | 27° to 39° |
| Hill and Rock tiles, median slope | 50° to 58° | 32° to 36° |
| Land steeper than 45° | 16 % to 34 % | 0 % |
| Largest step between neighbouring land tiles | 51 to 82 m | 8 to 11 m (18 m once, beside a gorge) |
| Relief, 96 / 304 tiles | 316 / 316 m | 231 to 245 / 314 to 326 m |
| Water | 1 % to 3 % | 3 % to 7.5 % (rivers, tributaries, lakes) |
| Impassable mountain | 1.2 % to 5.2 % | 0.7 % to 5 % |
| Water within 25 tiles of walkable land | 38 % to 86 % | 73 % to 97 % |
| Walkable land in pockets under a tenth of the map | 0 % to 1 % | 0 % to 10 % |

Generation takes about 0.1 s for a 96-tile map, 3.2 s for 537 tiles (release build); about 0.7 s for 96 tiles in a debug build.

### 5.5 Test changes that came with the new land

Three scenario tests in `crates/srishti-simulation/src/tests.rs` placed a field, a boar, buildings or people on the first walkable spot in one direction, which on the new land could be across a river; they now pick spots reachable on foot (`on_foot`). The raid test takes the first of seeds 3, 7, 11, 42 whose place has a store. The school test gives its teacher no empathy so the lesson chance stays under its 90 % cap with or without a school (with the new seeds' settlements it hit the cap both ways), and counts only seeds that settle within 400 days.

### 5.4 Renderers (0.25.0)

The Unity client's ridge detail in `HeightField.cs` (up to 18 m of creases on steep rock) was tuned for the old spikes and should drop to texture-scale relief on the new land. The browser observer draws the heights as they are.

## 6. Sim 0.26.0: river-cut ranges

The Unity render of 0.25.0 (seeds 42 and 7, `docs/unity-screens/phase4-landform-*.png`) showed three faults, which Rajendra asked to fix on 2026-12-17: the main peak was a plain cone with straight sides; streams ran side by side in straight parallel lines; the highest mountains stood on the map edge.

Causes: the relief (0.25 × width) was too high for the width the ranges had, so thermal settling cut every flank to the talus plane and nothing else survived; the massif term grew towards the east and west edges; on flat valley floors D8 flow runs straight down the valley, so a side stream two or three tiles from the river never meets it.

Changes (`crates/srishti-simulation/src/landform.rs`):

1. **Dissection** (`dissect`, new). The base relief becomes the uplift of a stream-power landscape run (Braun and Willett 2013, implicit): 120 steps, each lifting the land by its uplift, letting each tile cut down towards the tile its water goes to at `0.08 × sqrt(upstream tiles)`, soil creep (0.1 of the 4-neighbour mean) and a talus clamp with 3 m of leeway. Water picks a lower neighbour with odds by slope (stochastic D8) for the first 100 steps, so no grid direction is favoured, then the steepest one, so the last cuts match where the rivers will run. Uplift is the base relief to the power 1.3 plus fine noise. All four edges hold their starting height, so no range piles up against one. Result: branching valleys reaching into the ranges, with ridges and spurs between.
2. **Inland ranges.** The massif and edge terms fade out over the outer 32 % of the map; the north edge's uplift is capped at 0.3 for its outer fifth.
3. **Relief 0.18 × width** (R1): flanks stay under the talus slope on average, so gullies and spurs survive settling. The summit power curve is gone; the dissection gives the summit hierarchy.
4. **Side streams join the river** (`join_side_streams`). A stream within 4 tiles of a bigger river that is not its own course downstream is lifted to just above the river's bank (0.8 m per tile plus 0.3 m, at most 3 m), so it crosses to the river.
5. **Water leaves over any edge**, north included. The trunk river enters across the north edge from the central 70 % of the row; the gorge fallback, used when no stream reaches the north row, keeps off the other edges. On seed 42 that gorge runs one tile in from the west edge. Sim 0.26.1 pushed it inland with a cost near the side edges; the river then split the main valley floor, and 30-year soaks on seeds 42 and 11 stalled near 30 people with 20 starvation deaths each (60 and 71 people on 0.26.0; the same at 48 and 72 ticks a day), so 0.26.2 went back to the 0.26.0 land.
6. **River threshold** `tiles / 40` (150 to 350): more streams on small maps, for R9's water access.

Measured on seeds 42, 7, 11, 3, 99 at 96 and 304 tiles: the highest summit 15 % to 30 % of the width from the nearest edge (0.25.0: on the edge in 9 of 10 test maps); height around it varies 0.2 to 0.35 × its drop (0.25.0: 0 on most); land steeper than 45° 0 % to 0.8 % (walls of the few gorges, up to 31 m between neighbours there); water within 25 tiles of 70 % to 98 % of walkable land. 40-seed sweep (120 worlds): three misses, R4b on seed 6 at 96 tiles (ring spread 0.13) and R2 on seeds 25 at 64 and 20 at 160 (foot of the summit reached slightly too far out). Generation: 0.3 s at 96 tiles, 9.8 s at 537 (release).

Other fixes in the same change: founders start on their camp's side of any river (`worldgen`); belief upkeep stays daily but gatherings are called at a daytime slot per person (`Clock::daytime_for`), so no rite is called while everyone sleeps. Tests: the pen fixture wants open ground; the ore test uses seed 3 (on seed 42 the one person spends the 40 days on shelter); the raid fixture's second place must be reachable on foot; the words and wolf-warning tests average over 30 and 150 seeds (their effects hold, 55 against 35 lessons and 10 against 21 bites, but were inside chance on 10 and 60); the words test asks for a 20 % gap, since on 0.26.1's land it measured 49 against 38 (104 against 74 over 60 seeds); the bad-blood test waits up to 120 days for the first fight and the neglected hut stands 45 tiles off, so its one neighbour doesn't wander over and mend it; the crowding test allows two people who reach the same bank spot in one tick two more ticks to part.
