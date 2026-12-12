# Simulation model (M1)

How the authoritative world advances, what is deterministic, and what survives a restart.

## Time

- One logical tick = one simulated minute by default (`ticks_per_day = 1440`, per world, fixed at creation).
- The calendar (day, minute of day, daylight 06:00 to 18:00) is derived from the tick. Wall-clock time never feeds a rule.
- A year is 365 days, split into four seasons of about 91 days. Day 0 of every world is the first day of spring. `year` and `season` are in the world status.
- Speed 1x = `runtime.base_ticks_per_second` ticks per real second (default 1, so one simulated day takes 24 real minutes).
- The scheduler accumulates `elapsed_real_seconds x base_rate x multiplier` and runs whole ticks. The timestep itself never changes.
- At most 20,000 ticks run per wake. If the host falls further behind, the backlog is dropped and counted in `dropped_ticks` (metric `srishti_scheduler_dropped_ticks`) rather than spiralling.
- Maximum-speed mode runs batches of 64 ticks within 20 ms slices, checking commands between slices. Measured on a dev container (release build, 96 x 96 world, about 800 entities): about 200,000 ticks per second.
- While the host process is down, simulated time does not pass. There is no catch-up.

## System order per tick

Single-threaded `bevy_ecs` schedule, chained in this order (spec section 16.4). Commands (births, deaths) apply between systems.

| # | System | Phase | Notes |
|---|---|---|---|
| 1 | `environment::advance_clock` | clock | `tick += 1` |
| 2 | `environment::regenerate_resources` | environment | Renewable nodes regrow; drought 20 %, bounty 300 % |
| 3 | `index::build_index` | perception | Sorted spatial index of living entities, built from the state at the start of the tick so everyone sees the same world, and a restored world sees exactly what an uninterrupted one would (moved here in M5b; it used to run after biology, which left the first tick after a restore with an empty index) |
| 4 | `needs::update_humans`, `update_animals`, `illness`, then daily social, weather, fields, animals, stocktake and governance | biology | Needs rise per simulated day, health damage and healing, infants nurse near their mother, emotions drift, meat spoils, old age |
| 4 (cont.) | `faction::daily` | factions, fission, relations (M5f) | At the daily stocktake, after governance: factions per settlement, stances between settlements, a faction at odds leaving to found a new place, raids by hungry places on hostile neighbours, and war and peace (part 2) |
| 4 (cont.) | `law::daily` | rules, hearings, schools, federations (M5g) | At the stocktake, after factions: the office declares rules its people hold, hears breaches, a teacher with regular pupils becomes a school, allies form federations |
| 4a | `belief::daily` | beliefs, gatherings, norms (M5d) | Closes gatherings that have run their time; once a day per person (staggered), beliefs form, grow or fade, mournings and rites are called, and hoarding beside hungry kin is noticed |
| 4a' | `exchange::daily` | trade (M5e) | Once a day: saleability fades, a season's food-for-good rates close, a spot where trade keeps happening is recognised as a market, and a good taken mostly to pass on is recognised as money |
| 4b | `speech::perceive` | sight, warnings and words (M5c) | Each person notes berry patches in sight (every 30 min, staggered), forgets ones seen bare, coins words for new things, children pick up words from a parent nearby, and anyone calls out a wolf in sight to everyone within 25 tiles |
| 5 | `human_ai::decide`, `animal_ai::decide` | decisions | Humans: utility scores from needs and personality plus small noise, with hysteresis; survival outranks leisure. Animals: ordered instincts |
| 6 | `movement::move_entities` | movement | Speed in tiles per simulated minute, sub-steps of 0.5 tile, never into water. When the straight line is blocked, A* (`nav.rs`) plans waypoints; unreachable goals end the activity. Chasers track moving targets |
| 7 | `act::humans`, `act::animals`, `crowd::separate` | work | Drink, forage, eat, hunt, feed, socialise (and teach), court, gather, craft, build, graze, wolf attacks. Separation runs last so no tick ends with people stacked |
| 8 | `life::human_births`, `grow`, `animal_births`, `ecology::migrate` | life cycle | Births when due, coming of age at 16, animal breeding by season and density, newcomers at the map edge |
| 9 | `death::resolve` | death | Legacy `died` event, stats, grief for ties and family, despawn, `knowledge_lost` when the last person able to make something dies |

Agents reconsider only when an activity ends, after 4 simulated hours, or when danger appears. Tunable constants live in `crates/srishti-simulation/src/rules.rs`.

## Agents

- **Genome** (10 genes, 0 to 1): strength, endurance, longevity, fertility, curiosity, courage, empathy, aggression, patience, sociability. Founders are 0.5 plus noise; a child is the parents' per-gene mean plus a small mutation, fixed at conception.
- **Personality** starts from the genome and drifts with experience (successful hunts raise courage, fights raise aggression).
- **Needs** (0 satisfied, 1 critical): hunger, thirst, fatigue, loneliness, danger. At 1, thirst and hunger damage health; illness damages health in proportion to severity.
- **Life**: lifespan from the longevity gene (30 to 95 years); stages infant under 3, child under 12, adolescent under 16, adult under 55, then elder. Women are fertile 16 to 45, men 16 to 65; births at least two years apart; gestation 270 days by default.
- **Relations**: mother, father, partner, children and directed ties (affinity, trust). Socialising builds ties; partners form through courtship once affinity passes 0.5.
- **Inventory**: weight-limited (adult 16, child 5). Materials leave 4 units of room for food unless food is already carried.
- **Skills and knowledge** (M2): skills toolmaking, brickmaking and building (0 to 1) grow with practice. Knowledge per recipe is hypothesised, taught, discovered (first success), reproduced (3 successes) or mastered (10 and skill 0.7), with the conditions the person believes matter.
- **Animals**: deer, rabbit and boar graze fibre, drink, sleep at night and flee wolves and people unless desperate; young follow their mother. Wolves hunt herbivores and attack lone people only when starving, and people fight back.

## Making things (M2)

Recipes live in `crates/srishti-simulation/data/recipes.json`. The engine decides outcomes; agents only choose what to try.

- **Ideas.** Holding all inputs of an unknown recipe may make a person wonder about it (chance 0.1 + 0.3 x curiosity, after gathering or a rest). Watching a success within 4 tiles gives the idea with each condition revealed at 50 %.
- **Attempts.** Success chance is base + 0.5 x skill (max 0.95) and zero if a hidden condition (`near_water`, `daylight`, `tool`) is unmet. Inputs are used up either way. The first success reveals the real conditions, after which the person deliberately meets them (walks to water, waits for daylight).
- **Teaching.** While socialising, someone who has reproduced a recipe may teach it (0.25 x (0.5 + teacher empathy) x (0.5 + learner curiosity)). One time in four the learner misses a condition.
- **Building.** A person who knows a building recipe founds a site near the band when nearby shelter holds fewer people than are around. Anyone nearby brings missing materials (gathering or making bricks as needed), then works on it once the bill is complete. Progress per tick depends on building skill; a poor session can undo 5 %. Everyone who helped gets credit when it is finished.
- **Shelter.** Sleeping within 2.5 tiles of a finished building recovers fatigue 1.5 times faster; living within 15 tiles halves the daily illness chance. People go to a shelter within 15 tiles to sleep.
- **Scores** for making things are multiplied by the leisure factor, so they never beat pressing hunger or thirst.

## Social life (M3a)

- **Ties** are directed: affinity, trust, interactions, help received and given, quarrels. Sharing food or a tool, working on the same building and hunting together raise trust; a quarrel (more likely between aggressive or angry people) lowers it. Ties not renewed for 60 days cool, and slight acquaintances are forgotten after a year.
- **Reputation** (daily) is the trust others place in a person, weighted by how well they know them. It makes others more willing to learn from them.
- **Memory**: up to 24 items per person, formed from history events (births, losses, partnership, discoveries, teaching, buildings, quarrels, hunts, help). Salience fades about 1 % a day (grief slower); the weakest is forgotten first.
- **Chronicle**: the world's shared memory of firsts (discoveries, first building of each kind, first person in each role), lost knowledge, interventions and the deaths of people who held a role. At most 100 entries; the world's creation is always kept.
- **Goals**: each person from 14 holds one aim (provide for family, master a craft, build shelter, teach, be with people, explore) chosen from personality and situation every 5 days (deliberated goals last 10). The goal adds 0.12 to matching activities, scaled by the leisure factor.
- **Collaboration**: adults join a trusted companion's hunt (each extra hunter adds 15 % to the chance, meat is shared), share food with hungry family and friends, and give spare tools.
- **Roles** (gatherer, hunter, craftsperson, builder, teacher, researcher) are derived daily from behaviour counters with a 60-day half-life and from recognition by people who benefited or watched. See `systems/social.rs` for the thresholds. Roles are labels only; they never change what a person is allowed to do.

## Crowding, homes and settlements (M4a)

- **Personal space.** After movement and work, people and animals closer than 0.6 tiles are nudged apart (at most 0.25 tiles a tick, never into water; pushed against water, they slide along the shore). Each person sleeps at their own spot 0.9 to 1.5 tiles from their shelter. People not sleeping at or working on a building step out of its doorway (0.8 tiles).
- **Homes.** At 2 AM each simulated day, someone asleep within 2.5 tiles of a finished shelter takes it as home; three nights under another roof moves them, ten nights away gives it up. Sleepers head home when it is within 40 tiles.
- **Settlements.** Finished shelters and stores within 16 tiles of each other form a place. Recognised with 2 or more shelters and 5 or more residents, kept while 2 shelters and 2 residents remain, abandoned after 30 days short of that; places that grow together merge. Each gets a generated name, and founding and abandonment go into history and the chronicle.
- **Storage pits** hold 40 food for everyone. Surplus goes in (each keeps 2 units), people forage a little extra while a store is under half full, and the hungry take up to 4 units. Stored berries spoil 3 % a day and meat 8 %.

## Seasons and ecology (M5a)

- **Seasons** scale plant regrowth (spring 1.3x, summer 1.1x, autumn 0.8x, winter 0.25x; water is not affected) and double the illness risk of sleeping without shelter in winter. Deer, boar and wolves breed in spring and summer; rabbits in every season but winter.
- **Habitat capacity.** Each connected land region holds a share of `max_animals` in proportion to its area: rabbits 30 %, deer 25 %, boar 25 %, wolves 8 %, at least 2 each. Wolves are also capped at a tenth of the herbivores in their region. Births slow as a species nears its cap (chance `room / 10` a day, where room is the free fraction).
- **Herds and packs.** Deer, boar and wolves drift towards the nearest of their kind within 30 tiles when more than 6 tiles apart. Wolves hunt only when hunger passes 70 %, and a kill feeds pack-mates within 8 tiles. Herbivores browse wood when there is no fibre (winter).
- **Migration.** When a species falls below its floor (2 wolves, 4 of the others), newcomers arrive at the map edge with a daily chance of 1 in 45: wolves in pairs, only into a region with 20 or more herbivores; others in groups of 2 to 4. Each arrival is an `animals_arrived` event in history and the chronicle. This is natural and does not mark the world as influenced, unlike the Nature-mode `spawn_animals` act.

## Farming and herding (M5a)

Both are building recipes in `recipes.json` with their own idea triggers (`idea` on the recipe), so ideas, teaching, watching and loss work as for any other know-how. Constants are in `rules.rs`.

- **The idea of planting** (`field`, needs a proven storage pit): someone with a home who picks berries from a bush that is growing back (under half full or exhausted) connects it with the seeds that fell there, at a chance of 0.001 % per such forage, scaled by 0.5 + curiosity. Watching someone tend or pick a field also gives the idea. Holding berries alone does not.
- **Fields** need 6 berries as seed and 2 wood, and 5 hours of work. A band plants one field, and one more for every 8 people nearby, beside water near home when there is some. With only the idea, planting is the experiment; finishing a field proves it.
- **Growth**, once a day: by season (spring 1.2, summer 1.0, autumn 0.6, nothing in winter) over 45 days, halved without water within 6 tiles, and cut to 0.3x when nobody has tended it for 6 days. A ripe field holds 36 berries until picked; picked clean, it is sown again. Fields do not weather.
- **Work**: anyone with room picks a ripe field; people who know about planting weed and water a field every 3 days. Both build the farming skill and the farmer role. A field untended for 60 days goes back to a wild berry bush (`field_went_wild`).
- **The idea of keeping animals** (`pen`, needs a proven field): a farmer at work with young deer or boar within 15 tiles (2 % per tend or harvest, scaled by 0.5 + curiosity), or a hunter who kills an animal with its young close by (15 %).
- **Taming**: someone who knows about pens and carries 2 or more berries hand-feeds a young deer or boar nobody else keeps. Each feeding adds 0.15 x (0.5 + empathy) to its tameness. Above 0.3 it stops fleeing people; above 0.6 it follows its feeder; at 1 it is tame (`tamed`). Tame animals are not hunted as game.
- **Pens** (8 wood, 4 fibre, 6 hours; hold 6) are built when a tame animal near home has nowhere to go: one per band to begin with, and one more for every 10 people about. Once a day a fully tame animal within 30 tiles of a pen with room moves in. Penned animals graze and drink as usual and return to within 2.5 tiles of the pen; they breed in season while the pen has room, with no more young than it has free places, and their young are born tame and kept. They are left out of the wild land's carrying capacity.
- **Slaughter**: a hungry adult without food kills an adult they can reach from a pen holding 3 or more (males first, then the oldest), almost always successfully (`slaughtered`). It scores below drinking, so the thirsty drink first.
- A hunt or taming whose animal cannot be reached (across water) is given up at once.

## Production chains and production areas (M5b)

New recipes in `recipes.json`. A `wonder` factor on a recipe scales how readily holding its inputs gives someone the idea, so these take a while to occur to anyone even when the materials are to hand. Constants are in `rules.rs`.

- **Cord** (3 fibre, 30 min; needs a proven lean-to). **Stone axe** (a stone tool, a cord and a wood, 60 min; needs proven stone tool and cord): three steps, each its own discovery. An axe brings 2 more wood per trip and makes building work 1.5x faster; it breaks on 1.5 % of uses (about 67 uses).
- **Digging stick** (2 wood, while holding a stone tool or axe, 30 min; needs proven field and stone tool): field work takes 60 % of the time, weeding adds 3 % growth, digging clay brings 2 more; it breaks on 3 % of uses. The stone tool still breaks on 3 % of uses.
- **Workshop** (6 wood, 2 stone, 2 fibre, 5 hours; needs proven stone tool and lean-to) and **kiln** (6 stone, 6 clay, 2 wood, 6 hours; needs proven brick) are production areas: one is built where at least 2 roofs stand and 4 people live, and none within 45 tiles of another of its kind (around the band's centre or the builder). A craft of the area's skill (toolmaking at a workshop, brickmaking at a kiln) done within 3.5 tiles takes 60 % of the time, succeeds 10 points more often and can be watched from 8 tiles instead of 4. People walk up to 25 tiles to work there, as long as the place meets what they believe the craft needs (bricks still need water near).
- **Fired pot** (2 clay, 1 wood, 60 min; needs a proven kiln; only at a kiln, a hidden condition `at_kiln`): whoever first thinks of it goes to a kiln because the idea came from knowing one. A potter makes pots for a store near home that has fewer than 4 and carries them there. Each pot adds 10 units of room and cuts spoiling by 15 %.
- Two chains of three steps (stone tool, cord, axe; brick, kiln, pot) are found without seeding in 30-year soaks: brick, kiln, pot on all five seeds, stone tool, cord, axe on four (see the plan for the table).

**Carrying and building sites (M5b).** One of each tool hangs at the belt and does not count against carrying room (spares do). Someone fetching a material for a craft or building leaves behind raw materials (wood, stone, clay, fibre) that this purpose does not use, heaviest first, until the new load fits. People help the nearest site they can actually do something for, so a site waiting on something nobody can get no longer stops the band from building anything else. Nobody founds a building (shelter, store, workshop, kiln) unless every material can be had in the needed amount near the band's centre: carried, in a reachable ruin, on reachable land within 60 tiles, or made from inputs that can.

## Upkeep (M5b)

- Finished buildings (not fields) lose 1/730 of their condition a day. Below 0.7 a building wants one unit of its main material (the largest amount in its recipe: wood for a lean-to, workshop or pen, bricks for a brick hut, stone for a storage pit or kiln); each unit restores 0.3. People nearby help as with any building site, making bricks first if that is what it needs. Below 0.3 it no longer shelters.
- At 0 a building falls to ruin (`structure_ruined`): what was stored in it is spoilt, half of its materials (rounded down) are left, and it no longer counts as a shelter or a store, so a band in need builds afresh.
- Someone who needs a material for a craft or a building takes it from a ruin within 30 tiles before going to the land (`salvage`, 20 minutes, up to 4 units of each kind that fits, what the purpose needs first). The last unit taken clears the ruin (`ruin_cleared`).

## Speech, part 1 (M5c)

People now go by what they see and what they are told, instead of knowing every bush in the valley. Constants are in `rules.rs`; the code is `systems/speech.rs`.

- **Lore.** Each person holds up to 16 food places and 4 predator sightings (`social.lore`), each with where it is, what it is about, when it was last seen to be so, who told them (`heard_from`, absent if seen first-hand), how many tellings it is from someone who saw it (`hops`) and how much they believe it (`confidence`). Bushes within 6 tiles of a known one count as the same place. When there is too much to keep in mind, places in sight go first (they can be seen again), then the least believed and oldest.
- **Sight.** Berry bushes are seen within 20 tiles. Every 30 minutes (staggered by person) a person notes the patches in sight with 3 or more berries, and forgets known places in sight that turn out bare. Foraging goes to a bush in sight, else to the nearest believable known place (distance divided by confidence, within 60 tiles), else, when hungry with no food, off to look (`looking for food`). Water, materials and game are still found as before.
- **Warnings.** Anyone aged 4 or more who sees a wolf within 14 tiles calls out its position to everyone within 25 tiles, every tick it stays in sight; a fresh alarm (not already known within 30 minutes) is counted in `life.stats.warnings`. A heard warning lasts an hour and is believed at 0.6 plus 0.4 x trust in the caller. Seeing the wolf oneself does not erase a warning. Someone warned of a wolf within 20 tiles stops what they are doing and goes to the nearest person within 20 tiles (a wolf only attacks someone with nobody within 4), or, alone, 14 tiles away from it. Once the wolf is close, a warned person runs to the nearest person within 10 tiles rather than straight away. Without speech people only react when a wolf is within about 4 tiles, as before.
- **Telling.** When two people spend time together without quarrelling, each passes on up to 2 food places the other cannot see and does not already know as fresh: the farther and better believed first. The listener believes it at the teller's confidence x (0.5 + 0.5 x trust in the teller) and keeps it if that is 0.25 or more, one hop further from the source. `life.stats.told` counts places taken in.
- **Stale news.** A heard place found bare costs the teller 0.03 of the listener's trust; one found true gains 0.01.
- `WorldConfig.speech` (default on) turns warnings and telling off for comparison runs.

Tests: `a_warning_call_spares_people_from_a_hungry_wolf` (six people alone on a ring 18 tiles round a starving wolf; over 46 seeds, 53 bites in the first three hours with speech against 82 without; over a whole day there is no difference, because the wolf keeps coming back once nobody can see it), `news_of_a_far_berry_bush_spreads_through_the_band_in_hops` (a bush only one person knows of reaches at least three others within eight days, at least two tellings deep, each traced to someone who knew it), `news_of_a_bush_found_bare_is_dropped_and_its_teller_trusted_less`.

## Words (M5c part 2)

Each person has a lexicon (`social.lexicon`): a word for each concept they have a name for. The code is `language.rs`; the language is engine data, never LLM text.

- **Concepts**: 17 everyday ones every band starts with (berries, wood, stone, clay, fibre, water, meat, the four animals, mother, father, child, partner, fire, home) and every recipe a person knows.
- **Words** are two or three consonant-vowel syllables, sometimes closed by a consonant. The founders share one founding lexicon, drawn from its own random stream so the rest of world generation is unchanged.
- **Coining**: someone who knows of a recipe and has no word for it makes one up (checked every 30 minutes with their look around).
- **Learning**: a child aged 1 to 12 near a parent (within 6 tiles) hears 3 of the parent's words every 30 minutes. A missing word is taken up, misheard 6 % of the time (one sound changed, dropped or added); a different word for the same thing is replaced half the time.
- **Talk**: when two people spend time together, each hears 2 of the other's words. Adults mishear 1 % of the time and take up a different word with chance 0.15 x (0.5 + trust in the speaker).
- **Understanding** between two people is the share of concepts both name where the words match (a word one sound off counts half; with nothing to compare, 0.5). Teaching chance is multiplied by 0.3 + 0.7 x understanding.

Tests: `isolated_bands_drift_apart_over_generations` (two bands of 8 with one founding language, each teaching its children and talking only among itself: after 40 generations about 0.9 of words are shared within a band and under 0.65 between bands), `strangers_with_other_words_teach_each_other_less` (a skilled founder and a novice over ten days on ten seeds: 16 lessons when they share words, 6 when the novice has words of their own), `words_slip_by_one_sound`.

## Beliefs, rituals and norms (M5d)

Code in `systems/belief.rs`, with talk in `act::socialise`, gatherings and care in `human_ai` and `act`. Constants in `rules.rs`. All of it is engine data; names are coined words, never real religions.

- **Hardship** (checked once a day per person aged 8 or more): *drought* (a Nature-mode drought while hungry or thirsty above 0.4, or hunger above 0.75 at any time), *sickness* (they or close kin are ill), *death* (a bereavement in the last 3 days), *predator* (hurt in the last 3 days).
- **Forming**: a hardship nobody has explained to them gets a belief with daily chance 0.08 x (curiosity + (1 - courage)) / 2. Its name is a newly coined word; it starts at strength 0.5. A person holds at most one belief per cause, and at most 4.
- **Strength**: +0.03 a day while its hardship lasts, x0.99 a day without it, forgotten below 0.05. This is the only "contradiction" modelled: a belief whose hardship stops fades.
- **Spreading**: in conversation each tells the other their strongest belief, worth 0.15 x strength x trust x understanding (shared words). It strengthens the same belief, or is adopted if the listener has no explanation of that hardship; a rival explanation blocks it. Attending a rite adopts or strengthens its belief by 0.15.
- **Gatherings** live on the host (`social.hosting`) for 3 hours and only one runs within 30 tiles. A *mourning* is called by someone bereaved in the last 3 days who has not yet mourned that person. A *rite* is called by a believer at 0.6 or more while its hardship is present, at most every 3 days; once someone nearby is recognised as a keeper of rites, others leave rites to them.
- **Going**: anyone aged 4 or more within 30 tiles may go. A mourning draws kin and friends of the dead or the host (score 0.6, or 0.3 + 0.3 x affinity to the host); a rite draws its believers (0.3 + 0.4 x strength) and friends of the host. Attending takes an hour in a ring around the host; at the end joy rises, sadness falls, everyone else there within 6 tiles gains 0.03 affinity and 0.01 trust both ways, and the host gains ritual-leader evidence. The host's belief gains 0.05 when the gathering closes. `RitualHeld` records who came; everyone there remembers it (`gathered`).
- **Care**: adults go to the most ill person within 15 tiles whose illness is above 0.3 (score (0.15 + 0.35 x empathy + 0.2 for kin) x illness). An hour beside them takes 0.1 off the illness and gives healer evidence (`Cared` event).
- **Norms** (`social.norms`, 0 to 1): *share with kin* grows 0.03 each time someone is fed; *leave others' stores* grows 0.3 when someone sees their home robbed. In conversation each norm moves a tenth of the way up to the speaker's. A thief seen by someone holding the store norm at 0.2 or more loses an extra 0.3 x strength of that person's trust and liking, and `NormBroken` is recorded. Once a day, anyone carrying 4 or more food while a child, partner or parent within 10 tiles has hunger above 0.75 loses 0.1 x strength of trust and liking with everyone within 10 tiles who holds the sharing norm.
- **Roles**: healer (floor 3) and keeper of rites (`ritual_leader`, floor 4) are recognised from this evidence like the M3 roles.
- **Deliberation**: the context lists up to 3 beliefs with strength. A belief at 0.5 or more opens the goal `honour_belief`, which favours going to and calling rites. The scripted mind picks it for a strong believer (0.7 or more) who is caring or fearful.

Tests: `a_belief_about_sickness_spreads_through_a_sick_band`, `rites_bring_those_who_come_closer`, `recurring_droughts_give_rise_to_a_shared_belief`, `a_thief_loses_more_with_those_who_hold_the_norm`, and the theft test now checks the owner learns the norm.

## Factions, fission and relations between settlements (M5f part 1)

Code in `systems/faction.rs`; constants in `rules.rs`. Runs once a day at the stocktake, after governance.

- **Factions**: a settlement's adults are linked when each trusts the other at 0.5 or more; connected groups of 3 or more are factions (`settlement.factions`, largest first), each with a head (the member the others trust most) and cohesion (mean trust between members). They are visible in `GET /v1/world/settlements` and as sizes in world status.
- **Leaving**: if the two largest factions trust each other on average below 0.35 and the place has more people than beds, or below 0.2 at any time, the smaller faction leaves with its children under 16. They give up their homes and head for a spot by water with at least 3 berry bushes within 20 tiles, 30 to 80 tiles away and at least 30 tiles from every settlement, that can be walked to (`social.bound_for`; a pull of 0.6 on the way). There they build as any band does, and the stocktake recognises a new settlement once they live in its homes. `FactionLeft` records who, where and why. At most once a year per settlement.
- **Relations** (`settlement.relations`): for every pair of lived-in settlements, residents' mean trust in the other's residents they know (the last value stands while nobody over there is known), exchanges between their residents ever (counted in `act`), and the most pairings across them seen at once. Opinion moves slowly: the stored trust closes a tenth of the gap to the day's value each day. Stance: hostile below 0.2, wary below 0.3, friendly from 0.5, allied from 0.6 with 20 dealings (a pairing counts as 5); otherwise neutral. A stance changes only when trust clears the threshold by 0.05; changes are `StanceChanged` events.
- **Trust lapses**: quarrels, theft and broken norms already lower trust; the office lapses when residents' mean trust in the leader stays below the floor (M4b). M5f adds a test that this path ends an office.

Tests: `a_faction_at_odds_with_the_rest_leaves_to_start_a_new_place` (the smaller of two groups set at odds leaves within three days with its children, the record keeps the remaining faction, and after a month most of those who left are at the new place), `a_leader_whose_people_stop_trusting_them_loses_office`.

## Conflict and defence (M5f part 2)

Code in `act.rs` (`settle_fights`, the raid fetch, `Defend`, the wolf's give-up), `faction.rs` (`raids`), `human_ai.rs`, `animal_ai.rs` and `craft_ai.rs` (`palisade`); constants in `rules.rs`. Nothing here is scripted beyond the thresholds.

- **Fights**: a quarrel turns to blows with chance 0.3 × (tension − 0.5) (tension is mean aggression × (1 + both angers)), twice that when either trusts the other below 0.1 (cause `grudge`, otherwise `quarrel`). Someone of a household who catches a thief confronts them when aggression plus half their anger reaches 0.6 (`theft`). People of a raided place within 12 tiles of the store stand against each raider who takes from it (`raid`). Children never fight. Each side strikes once: a blow lands half the time and hurts 0.2 × (0.5 + strength), and 4 % of blows are grave (0.7). At most one of the two can die of one exchange (`DeathCause::Violence`). Both lose 0.25 affinity and 0.2 trust in each other and grow angrier; each remembers the fight. A killing is seen by everyone within 12 tiles, who, with the dead person's family, lose 0.5 trust and 0.4 affinity in the killer and remember it. `Fought` records who, why, who was hurt, who died and who saw.
- **Driving off a wolf**: when a wolf is going for someone, every adult within 15 tiles of them stops what they are doing and weighs running at it (score 0.5 + 0.8 × courage, +0.4 for family), against fleeing. A wolf gives up its attack when anyone other than its prey is within 3 tiles of it or of the prey, or someone running at it is within 6; each such defender wounds it with chance 0.3 (0.35 health), and it runs 12 tiles away (`DroveOff`). After a missed pounce a wolf now rests for its two hours however hungry it is (before, a starving wolf pounced again on the next tick, which made the "one pounce per chase" rule a dead letter). `WorldConfig.defence` turns this off for comparison runs.
- **Palisade**: a recipe (wood 20, fibre 6, 12 work hours, needs a proven lean-to) whose idea comes to a settled person within sight of a wolf attack (chance 0.3, scaled by curiosity). A settlement of 6 or more with wolves within 40 tiles and no palisade within 30 tiles of its middle builds one. Wolves do not pick, or go on with, prey within 12 tiles of a finished palisade, and people inside one do not run from wolves.
- **Raids**: once a day, a settlement whose stores and pantries hold less than 1 food per resident, with a hostile neighbour (or one it is at war with) whose fullest store holds 6 or more and that it has not raided in 10 days, sends its boldest adults (aggression 0.45 or more, up to 4, at least 2) to take from that store within two days (`social.raid`, `Raided`). A raider carries off all they can; the raided place's trust in the raiders' place drops by 0.08, and the food taken is counted (`relation.loot`).
- **War and peace**: three or more raids between two places, either way, within a year is war (`relation.at_war`, `WarBegan`); a year with none is peace (`PeaceMade`). At war, raids no longer wait for a hostile stance.
- **Grievances between places** (owner decision 2026-12-12; `relation.grievance`, `faction::note_wrongs` and `grievances_daily`): before this, a place's view of another came only from its people's trust in the ones they knew, so with marriages and trade across places no two ever turned hostile. Now a place also holds wrongs against another: a theft from one of its homes by someone living there (+0.06), any fight between their people (+0.03 each way), a killing of one of its people (+0.25 more) and a raid on it (+0.15). A place whose stores hold less than 2 food per resident also resents every place whose middle is within 45 tiles, by up to 0.004 a day (more the closer), since they forage the same land. Grievance is capped at 1 and keeps 0.997 of itself each day (about half fades in seven months). The stance is judged on trust minus grievance, so a place can turn wary or hostile towards a neighbour whose people it still likes one by one. War weariness: each place counts its people killed by another place's people over the last year (`relation.losses`); once that reaches 15 % of its adults (at least 2), it sends no more raids there. When a war ends, each side's grievance halves.
- **Moving away, fixed**: people heading to a new place no longer sleep in, or count as living in, the old one, build around the new spot, and stop heading there once they have a home within 20 tiles of it.

Tests: `people_run_to_drive_off_a_wolf_going_for_one_of_them` (a starving wolf among six adults ten tiles apart, 40 seeds: 5 bites with defence against 16 without, 118 drive-offs), `a_wolf_does_not_go_for_anyone_behind_a_palisade` (0 bites inside against 9 in the same layout without the wall), `bad_blood_comes_to_blows_and_leaves_both_trusting_less`, `a_hungry_place_raids_a_hostile_neighbour_whose_people_stand_against_it` (the raiders are the bold ones of the hungry place, carry food off, and are met by the store's people).

## Exchange (M5e)

Code in `economy.rs` (values and the best swap, pure), `act::trade`, `systems/exchange.rs`; constants in `rules.rs`. Goods are only ever moved, never made: the swap takes exactly what was agreed from each side and adds it to the other, after checking both can carry it.

- **When**: after a conversation that went well, two people who are not close kin (partner, parent, child) and trust each other at 0.2 or more look for a swap. Kin share instead. A spare stone tool is now a gift only for kin and friends (affinity 0.3 or more); anyone else is offered a trade.
- **Worth** (in berries' worth of food, per unit, given what they already hold): food 1 (meat 2) until they hold 4 food, then a quarter of that; a first tool 3, a first pot 1.5, spares 0.3; a material a recipe they know uses 0.6 up to 3 held, otherwise 0.1. A good's worth is at least its saleability (0 to 1) x 1.
- **The swap**: every pair of goods and 1 to 4 units of each; both must gain at least 0.3; the swap with the largest gain for the two together is made. Each exchange is an `Exchanged` event with both goods and quantities.
- **Going to trade**: someone hungrier than 0.35 who carries no food but has goods to spare goes to the nearest adult non-relative with food (score 0.7 x hunger).
- **Saleability**: each exchange raises both people's saleability of both goods by 0.05; it fades by 2 % a day. A good taken where its use is worth less than half of what it was taken for counts as taken to pass on. Those counts fade by 0.5 % a day; once one good has 30 and half of all of them, it is money (`MoneyEmerged`, once).
- **Rates**: for each good traded for food, the food given per unit is totalled over each 91-day season into `economy.ratios`.
- **Markets**: when 40 exchanges in the last 60 days happened within 8 tiles of one spot, and no market is within 16 tiles, a market is recognised (`MarketRecognised`).
- **Stores**: each store keeps a ledger of food each person put in (`given`) and took out (`taken`).
- **API**: `GET /v1/world/economy`; world status carries exchanges, markets and money.

Tests: `a_hungry_toolmaker_trades_a_spare_tool_for_food_and_nothing_is_lost` (inventories before and after the exchange tick match the event exactly), `trade_that_gathers_in_one_place_makes_a_market_and_a_good_passed_on_becomes_money`, the three `economy::tests`, and a JSON round trip of a store ledger.

## Property (M5b)

- **Personal items**: what someone carries is theirs, as before.
- **Household stock**: a lean-to has a home store for 6 food and a brick hut for 12. Its household is whoever sleeps there. Members with a partner or children put spare food by at home before a shared store, and a hungry member eats from home first.
- **Shared stores**: storage pits, for everyone, as before (now told apart from home stores: they shelter nobody).
- **Taking from another home**: someone with hunger over 0.6, no food carried, nothing at home and no shared store with food in reach may take from another household's home store within 25 tiles. Empathy and a gentle temper hold them back (score hunger x 1.1 minus 0.5 empathy minus 0.3 x (1 - aggression)), so it only wins when there is nothing else to eat. Household members within 15 tiles see who did it (`stole`, with `noticed_by`): each loses 0.4 trust and 0.3 affinity towards the thief, gets angry, remembers it (`robbed`, salience 0.7) and is put down to reconsider as after a quarrel. Taking unseen leaves no trace in anyone's mind.

## Leadership (M4b)

Thresholds live in the world config under `governance`; defaults in brackets.

- **Coordination pressure.** Once a day, after the stocktake, each settlement scores 0 to 1 from its size against twice `min_residents` (25 %), quarrels among residents over 30 days (25 %), food stored against three days for everyone (25 %), people beyond the beds under its roofs (15 %) and unfinished buildings nearby (10 %). The score is smoothed over 10 days.
- **Proposal.** With `min_residents` (8) or more living there, pressure at or over `pressure_threshold` (0.35), no leader, no vote pending and `cooldown_days` (60) since the last proposal or end of office, the most respected adult (reputation plus a little skill) proposes choosing a leader. The vote follows `campaign_days` (3) later.
- **Election.** The three most respected adults stand. Every adult resident votes for the candidate they rate highest: 45 % trust, 25 % affinity, 20 % reputation, 10 % competence; a candidate rates themself fairly high but not certainly. Plurality wins; a tie goes to the more respected, then the lower id. Each count is in the `leader_elected` event.
- **Office.** A record on the settlement, not a power. Acceptance is the adults' mean trust in the leader, recomputed daily. The office ends when acceptance stays under `acceptance_floor` (0.3) for more than `acceptance_grace_days` (10), the leader dies, lives elsewhere for 10 days, the place is abandoned, or the term (`term_days`, 730) ends; a finished term goes straight to a new proposal and vote, and the incumbent may win again.
- **Priority.** A new leader deliberates (trigger `lead`, ahead of every other reason, not held back by the cooldown). Their model sees the settlement's residents, beds, stored food, quarrels, unfinished buildings and how many could still learn a skill, and picks one of `provide_family` (fill the stores), `build_shelter`, `teach_others` or `master_craft`. The simulation checks they still lead and the choice is a priority, then records `priority_chosen`. Residents whose trust in the leader is at least `follow_trust` (0.45), and the leader, get a small bonus (two thirds of a personal goal's) towards matching work, including storing food for `provide_family`. Without deliberation there is no priority; the office still stands.

## Forms of government and succession (M5g part 1)

Code in `systems/governance.rs` (`choose_form`, `heir`); recorded on the settlement (`form`, `past_leaders`, `kin_streak`) and the office (`council`, `heir`, `hereditary`). No form is scripted; each follows from how a vote or a death went.

- **Chief**: one candidate carries the vote, as in M4b.
- **Council**: with 4 or more voters, when the winner has under half the votes and another candidate has a quarter or more, everyone with a quarter or more shares the office. The winner convenes it; acceptance is still trust in the winner. Council members who die or move away drop out.
- **Heir**: every day the leader names who would follow them: kin living there (parents, partner, children) first, else the adult resident they trust most; in a family office, the eldest adult kin. When a leader dies and the heir lives there, the heir takes over at once for the rest of the term (`Succeeded`); otherwise the office ends and the usual proposal and vote follow.
- **Family office**: an election won by kin of the leader before adds to a streak; the second in a row makes the office hereditary and lifelong (`GovernanceChanged` to `hereditary`): no term end, and the eldest adult kin succeeds. This is where a chief becomes a king or queen. Authority is still only acceptance: if people stop trusting the ruler, the office lapses as any other and the streak resets.
- **Recorded**: `GovernanceChanged` whenever an election brings a different form; every holder of the office is kept in order in `past_leaders`. Visible in `GET /v1/world/settlements` and the roster.

Tests: `split_votes_make_a_council_and_kin_chosen_twice_make_a_family_office`, `when_a_leader_dies_the_heir_they_named_takes_over` (a family office survives its holder's death).

## Law, schools and federations (M5g part 2)

Code in `systems/law.rs`; cases are recorded where breaches happen (`act` for theft, `belief` for hoarding); constants in `rules.rs`.

- **Rules**: a settlement's office declares a norm one of its rules when its adult residents hold it at 0.25 or more on average (`RuleDeclared`, `settlement.rules`).
- **Cases**: a theft someone of the household saw is a case for the settlement the robbed home is in; hoarding beside hungry kin that someone noticed is a case for the hoarder's own settlement. With nobody in office, cases are forgotten after 30 days.
- **Hearings**: at the stocktake the leader hears every waiting case (not their own). Breaking a norm that is not yet a rule there is a warning. Breaking a rule is a conviction: a third conviction there is exile (they lose their home and can never again make one under that settlement's roofs); before that, a thief gives back what they took, as far as the food they carry goes, to the home they took it from; any other breach is a warning. `HearingHeld` records the accused, the judge, the norm, the verdict and what was returned. Compulsion therefore needs both a rule the people hold and an office they keep trusting.
- **Schools**: lessons given by residents are kept for 90 days. A resident who has taught 3 different pupils in 6 lessons in that time is recognised as a school (`SchoolFounded`); a school's teacher teaches half as well again. When the teacher dies or has lived elsewhere for 30 days, the adult resident who knows most carries the school on (`SchoolPassed`; every teacher is kept in `masters`); with nobody, it closes. This is the institution that outlives its founder.
- **Federations**: settlements that are all allies of one another, both ways, form a federation recorded on each member as the lowest member id (`FederationFormed` when a group forms or grows).
- **Not yet**: public works organised from the commons (a leader calling a shared granary, palisade or well) are left for later; the existing leader priorities and palisade rule cover part of it.

Tests: `an_office_declares_a_rule_its_people_hold_and_hears_breaches_of_it` (a first theft is paid back, a third conviction exiles, and the exile does not move back in), `regular_lessons_make_a_school_that_outlives_its_teacher`, `a_school_teaches_more_than_the_same_teacher_without_one` (12 lessons against 8 over 60 days on four seeds), `settlements_that_are_all_allies_form_a_federation`.

## Research and later techniques (M5h)

Code in `systems/craft_ai.rs` (`research`, `later_tools`, `records`), `systems/craft.rs` (pairs, `insight`, carrying) and `systems/act.rs` (`Experiment`, `Record`, `Study`); new recipes in `data/recipes.json`; constants in `rules.rs`.

- **Deliberate experiments**: someone with curiosity of at least 0.45 who has made something before may, on one day in three, take two materials they have not yet tried together (raw materials, ore, bricks, cord, copper, wheels; never food, water or tools), at a workshop or kiln if one is within reach, and work them for an hour. Raw materials are used up. The pair goes into their notes (`social.notes`, `a+b` keys) so they do not try it again. If a craft they have not thought of, whose prerequisites they have proven, uses both materials, they now have the idea (`Insight`); if it needs a kiln and they were at one, they already know that. Ideas from observations (`idea` recipes) and buildings are not found this way.
- **Ore and copper**: worldgen puts finite ore deposits (60 units) on hill and rock tiles at the foot of mountains, from a separate random stream after everything else, so older seeds lay out the same; if none lies within 60 tiles of the founders, one goes on the nearest bare rock or hill past 15 tiles. Smelting (`copper`, skill `metalwork`: 2 ore and 2 wood at a kiln) has no `wonder`, so only an experiment, watching or teaching brings it. A `copper_axe` (copper, cord, wood; needs a tool) works as a stone axe and breaks three times less often; people keep one to hand once they can make it. Old saved worlds have no ore.
- **Wheel and cart**: a `wheel` (2 wood and cord, needs a stone axe proven and a tool in hand) and a `cart` (2 wheels, wood, cord). An adult with a cart carries 16 more and takes home twice the load from each gathering trip; the cart wears slowly with use. A child cannot pull one.
- **Counting and records**: someone putting food into a store already holding 20 or more may think of keeping count (`tally`, an `idea` recipe needing the stone tool proven). A `records` house (clay, bricks, wood; needs tally and brick) is built once per place like a workshop. Anyone holding a tally stick who has a craft reproduced marks it in (`Recorded`); anyone near whose prerequisites are met learns a craft from it as if taught, with every condition intact (`Studied`). Learning a craft nobody living can do is marked `recovered`: records outlive their writers.
- Gathering for a craft keeps everything the craft needs further down the chain (fibre for the cord a cart needs), instead of dropping it to make room.
- Experiments are done within 25 tiles of where the person lives and never on the way to a new place. Someone up to 60 tiles from home now walks back to sleep there (it was 40); with experiments added, people who had moved to a new place were drifting back to sleep under the old place's roofs.

Tests: `trying_ore_with_wood_at_a_kiln_leads_to_smelted_copper`, `trying_cord_with_wood_leads_to_the_wheel_and_then_the_cart`, `a_cart_lets_an_adult_haul_more`, `records_bring_back_a_craft_nobody_living_knows` (with the method written down, seeds 3, 7, 42 and 99 all learn a craft nobody knows within 10 days; without, none do. Seed 11 was left out: its lone person did not get round to reading within 10 days, and later found the craft on their own).

## Deliberation (M3b)

- **Who thinks.** A person of 14 or more is put on a waiting list when chosen to lead (M4b), when someone close dies, when they succeed at a recipe for the first time, after a quarrel, or when their goal runs its course. The most urgent reason is kept (leading, death, discovery, quarrel, then stock-taking). Nobody deliberates twice within the cooldown (3 simulated days by default).
- **What a model sees.** A bounded JSON view built by the simulation: needs, health, personality, emotions, skills, up to 12 recipes and how well they are known, food carried, roles, reputation, current goal, 6 strongest memories, up to 8 people they know (relation, distance, trust, affinity, hunger, what they could learn from this person), whether a shelter is near, and the goals open to them.
- **What it may say.** One JSON object: a goal from the allowed list, an optional target (someone from the list) and a short explanation. Replies are parsed leniently (code fences, stray fields, a name instead of an id) and checked again by the simulation at the tick they arrive: the person must still be alive and old enough, the goal must still be open, the target must be alive and known to them. An accepted proposal becomes a deliberated goal (kept 10 days, against 5 for routine ones).
- **Who answers.** The host's model registry: the built-in `scripted` mind (rules, offline, the default) or Anthropic, OpenAI-compatible, OpenRouter and Ollama models through Rig. Keys come from environment variables named in the config and never leave the server. Each person can be given their own model.
- **Limits.** A concurrency cap, a per-call timeout and a token budget per simulated day. Anything that fails, times out or is refused leaves the routine goal in place; the world never waits for a model.
- **Population-aware ceiling (M6a).** At most `ceiling_factor` (default 10) x the square root of the living population deliberate per simulated day: 32 for 10 people, 224 for 500, 317 for 1,000, so demand grows more slowly than the population. Past the ceiling only the urgent reasons (leading, grief, a discovery, a quarrel) are taken; routine stock-taking is dropped and the routine goal stands. The day's count, the ceiling and how many were held back are in `/v1/world` under `cognition`.
- **Record.** Every attempt becomes a `deliberated` event, and the person's latest thought is kept in their social state for the inspector.

## Scale (M6a)

- **Founding bands.** A world started with more than 25 people splits them into bands of at most 25 (as evenly as the count allows), each at its own camp by water in land joined to the first, spread as far apart as the map allows. Founders know only their own band. Worlds of 25 or fewer are generated exactly as before.
- **Shared grid index.** The per-tick index buckets people, animals, resources and buildings into 8-tile cells. Every nearest-thing and who-is-near query goes through it; a nearest search visits cells in rings outwards and stops once nothing closer can remain. Results are identical to a full scan, ties included (a unit test checks 3,000 random queries).
- **Ties.** Each person keeps ties with at most 150 others (`MAX_TIES`). Past that, once a day, the weakest go first: least feeling either way, then fewest dealings, then longest unseen. Family ties are never dropped. Zero counters are left out of snapshots.
- **Long routes and far water.** A route search gives up after 6,000 tiles; if the goal is known to be reachable a second search of up to 120,000 runs before the walk is abandoned. A person thirstier than 0.5 with no water in sight (60 tiles) heads for the nearest reachable water up to 250 tiles away. Both came from 100-founder soaks, where people who settled far from water stood still until they died of thirst.
- **Population limits.** `max_humans` and `max_animals` can be changed at runtime by the admin (`POST /v1/world/population-limits`). The result must still be a valid configuration. Births stop at the limit; lowering it removes nobody. The change is a `population_limit_changed` event and does not mark the world influenced.

## Interventions

`intervention_mode` is `observer` (default), `nature` or `deity`. It can only be raised. Raising it sets `influenced = true` for good. In nature mode the observer can cause a drought or bounty, add a resource node, or bring a small herd. Deity mode adds messages (below). Every act is a history event.

### Deity mode (M5i)

Code in `deity.rs`; constants in `rules.rs`. Acts are messages, never miracles: nothing in the world changes but what a person who believes a message then does.

- **Dream or vision** (`message`, to one living person; a dream if they are asleep, a vision if awake). It carries a revelation: a **goal** (with an optional person it is about) or a **belief** explaining a hardship (drought, sickness, death, predators).
- **Believed or dismissed**: the chance is 0.2 + 0.6 × the strongest belief they already hold − 0.4 × the mean of their curiosity and patience (those who test things against what they have seen), plus 0.2 when it speaks to a hardship they are living through or already explain, kept within 0 to 0.95. A curious, patient person with no beliefs never takes one to heart.
- **A believed goal** is checked exactly as a deliberation's proposal (`judge`: old enough, the goal open to them, a target who is alive and known to them). If it passes it becomes their goal with source `revealed` (`GoalAdopted`); if not, they believed it but nothing comes of it.
- **A believed belief** strengthens the one they hold about that hardship (+0.3), or forms a new one with a newly coined name (`BeliefFormed`), which then spreads in talk and at rites like any other (M5d).
- **Omen** (`omen`): only while a drought or bounty is under way. Everyone awake sees it and reads it with the same chance. In a drought those who take it to heart find or strengthen a belief about the failing land; in plenty, those who already believe something hold to it more firmly and are gladdened. `OmenSeen` records how many saw it and how many it moved.
- `Revealed` records every message: who, dream or vision, what it said, whether it was believed, and what came of it.

Tests: `dreams_and_omens_need_deity_mode_and_are_recorded`, `a_sceptic_dismisses_a_dream_that_a_believer_acts_on`, `a_believed_dream_is_still_checked_like_a_deliberation`, `an_omen_in_a_drought_gives_the_willing_a_belief`.

## Determinism

- All randomness comes from one `ChaCha8Rng` seeded from the world seed. Its state is part of every snapshot.
- Systems that consume randomness iterate entities in ascending `EntityId` order, so results do not depend on ECS storage layout.
- Guarantee: same snapshot + same tick count = identical state, on the same build and CPU architecture. Tested by `same_seed_same_trajectory`, `snapshot_restore_continues_identically` and the persistence contract (restore from the database, then continue).
- Not guaranteed: bit-identical floats across architectures, and model outputs. A world with deliberation enabled is not reproducible from its seed alone, because answers arrive at wall-clock-dependent ticks; every answer is recorded as a `deliberated` event so a run can be audited (and later replayed) without calling a model again. Disable cognition (`SRISHTI_COGNITION_ENABLED=false`) for seed-reproducible runs.

## Durability

- A checkpoint is a full snapshot plus all history events since the previous checkpoint plus runtime settings (paused, speed, max speed), written in one transaction.
- Checkpoints happen every `checkpoint_every_ticks` (at most once per real second) or every `checkpoint_every_secs` when anything changed, on `POST /v1/world/checkpoint`, and on graceful shutdown.
- **RPO**: after a crash, at most `checkpoint_every_secs` of real-time progress is lost (default 30 s). Graceful shutdown (SIGINT/SIGTERM) loses nothing.
- Failed checkpoints are retried with backoff; newer checkpoints are folded in so no event is dropped. Status shows `durability.state = degraded`. After `max_degraded_secs` the world pauses itself and says why in `notice`.
- Only the lease holder can write checkpoints. Losing the lease marks durability `failed`, pauses the world and makes `/ready` fail; resume is refused until restart.
- Snapshot retention: newest `keep_snapshots` per world. Events are append-only and kept.

## Entities

| Kind | Components | Notes |
|---|---|---|
| Human | `Id`, `Pos`, `Human`, `Loco`, `Genome`, `Personality`, `Needs`, `Vitals`, `Emotions`, `Inventory`, `Relations`, `Activity`, `Life` | 10 founders, ages 18 to 35, near water, who already know each other a little |
| Animal | `Id`, `Pos`, `Animal`, `Loco`, `Needs`, `Vitals`, `Activity`, `Life`, optional `Mother` | deer, rabbit, boar; one wolf per 12 starting animals (max 2) |
| Resource | `Id`, `Pos`, `ResourceNode` | water (shore), berries, fibre, wood, stone (finite), clay (slow) |

Terrain: tile grid with grass, forest, water, rock, clay, hill and mountain, plus per-tile elevation in metres (about 4 to 320 m; one tile is 10 m across). A meandering river runs north to south along the floor of a broad valley; rolling ground rises towards the east and west edges, and ridged mountain ranges appear where a coarse mask allows, so some regions stay open plains. Small lakes fill hollows away from the river.

- Mountain tiles (the highest ground) are impassable, like water. Ranges split the land and funnel travel through passes; founders always start in a region holding at least a fifth of the walkable land.
- Climbing slows walkers: every metre gained costs 0.15 tiles of flat walking (`CLIMB_TILES_PER_M` in `nav.rs`), and descending is free. A* uses the same cost, so routes prefer valleys and passes, and path smoothing never shortcuts over a ridge the route went around.
- Worlds store their terrain in the snapshot, so worlds made before this change keep their old, flat terrain; only new worlds get the relief. `cargo run -p srishti-simulation --example terrain -- <seed>` prints a map and its terrain mix.
