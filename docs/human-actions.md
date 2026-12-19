# What people do, and how it looks

Every action of a person in the Unity client is one clip and the things that go with it. The host says what someone does (`a`), what they have in hand or carry (`h`) and which tool they use or make (`t`); `HumanClips.Choose` in `Srishti.Core` picks from that. A host that sends no `h` and `t` gets the same actions without things in the hands (builders always have their pole and stone).

## The actions with things

| Action | Clip | Right hand | Left hand | Head | Shown when |
| --- | --- | --- | --- | --- | --- |
| Fell and hew | `chop` | stone or copper axe, both hands on it | | | at a tree, ruin or field with `t` an axe; every second builder who owns one |
| Lift and set down | `pick_up` | logs, stone, ore, clay, pot or bundle, both hands on it | | | gathering wood without an axe, stone, clay, ore or water; at a store with a load |
| Carry wood | `carry_wood`, `carry_wood_idle` | logs on the right shoulder | | | moving, or idle, with `h` = wood |
| Carry on the head | `carry_head`, `carry_head_idle` | | | stone, ore, clay or pot, both hands steady it | moving, or idle, with `h` = stone, ore, copper, clay, brick, pot or water |
| Carry before the body | `walk_carry` | hide bundle on both arms | | | moving with `h` = berries, fibre, meat or anything else |
| Strike stone | `knap` | hammerstone | core, or the axe that is made | | making a stone tool or an axe |
| Work by hand | `craft` | stone tool for a digging stick | what is made: cord, pot, clay or stick | | making anything else; experimenting, keeping records |
| Dig | `dig` | digging stick, both hands on it | | | foraging, harvesting or tending with a digging stick |
| Pick | `gather` | | berries or fibre | | foraging or gathering those by hand |
| Build | `build` | hammerstone | pole that stands on the ground | | building |
| Hunt | `hunt_ready`, `run` | stone tool | | | hunting, if they own one |
| Go to work | `walk` | axe, stone tool or digging stick | | | moving with `t` and nothing carried |

Those who limp or run carry no load. The other clips (`idle`, `talk`, `eat`, `sleeping` and so on) have no things. `craft`, `knap` and `seated_idle` kneel, because no short skirt covers the legs of someone who sits with the knees drawn up.

## How it is made

`assets/blender/human-mpfb`:

- `props.py` models the things into `Props.fbx`. Tools have their grip at the origin, the haft along Z and the edge to the front. Loads stand on the origin and are all about 26 cm wide, so that the same hands fit them.
- `actions.py` poses the actions by rule: the path of the tool or load comes first, then the hands are put on it and arms, back and legs follow. A man and a woman get their own clip from the same rule.
- `cloth.py` lets skirt and loincloth fall in every clip, onto the legs and the ground, and gives the result to eight bones around the waist.
- `export_fbx.py` puts it together. The bones `hold_r`, `hold_l` and `hold_head` move with each clip to where the thing is; the client only hangs a mesh on them. They rest as the things stand in their own file, so nothing needs turning, except that an axe or stick that is being made lies across the lap (`ClipChoice.Across`).

## To add one

1. A new thing: a function in `props.py`, its name in the list there and in `Prop` (`Core/Figures/Clips.cs`).
2. A new movement: a function in `actions.py` that returns a `Pose`, its name in `ACTIONS` (and in `BASES` if it begins with another clip), and in `HumanClips.All`. `... export_fbx.py -- <source.blend> <out> Male <pictures> <clip>` shows only that clip, with hands that miss and wrists that bend too far in its output.
3. When to show it: a line in `HumanClips.Choose`, a test in `FigureTests`, a row above.
4. Export both bodies, copy the FBX files to `Assets/Srishti/Art/Models/Figures` and run **Srishti > Build figures**.
