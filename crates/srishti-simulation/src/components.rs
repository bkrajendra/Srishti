//! ECS components and resources. Components wrap domain types so the domain crate stays
//! free of ECS dependencies and snapshots map one-to-one onto components.

use std::collections::{BTreeSet, HashMap};

use bevy_ecs::prelude::*;
use rand_chacha::ChaCha8Rng;
use srishti_domain as d;
use srishti_domain::{
    DeathCause, EntityId, EventKind, HistoryEvent, Locomotion, Position, ResourceKind, Sex,
    Species, TerrainGrid, WorldConfig,
};

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub EntityId);

#[derive(Component, Debug, Clone, Copy)]
pub struct Pos(pub Position);

#[derive(Component, Debug, Clone)]
pub struct Human {
    pub name: String,
    pub sex: Sex,
    pub birth_tick: i64,
}

#[derive(Component, Debug, Clone)]
pub struct Animal {
    pub species: Species,
    pub sex: Sex,
    pub birth_tick: i64,
}

#[derive(Component, Debug, Clone)]
pub struct ResourceNode {
    pub kind: ResourceKind,
    pub quantity: f32,
    pub capacity: f32,
    pub regen_per_day: f32,
    pub depleted: bool,
}

#[derive(Component, Debug, Clone)]
pub struct Loco(pub Locomotion);

#[derive(Component, Debug, Clone, Copy)]
pub struct Genome(pub d::Genome);

#[derive(Component, Debug, Clone, Copy)]
pub struct Personality(pub d::Personality);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Needs(pub d::Needs);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Vitals(pub d::Vitals);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Emotions(pub d::Emotions);

#[derive(Component, Debug, Clone, Default)]
pub struct Inventory(pub d::Inventory);

#[derive(Component, Debug, Clone, Default)]
pub struct Relations(pub d::Relations);

#[derive(Component, Debug, Clone, Default)]
pub struct Activity(pub d::Activity);

#[derive(Component, Debug, Clone)]
pub struct Life(pub d::Life);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Skills(pub d::Skills);

/// What a person knows about each recipe, by recipe id.
#[derive(Component, Debug, Clone, Default)]
pub struct Mind(pub std::collections::BTreeMap<String, d::Knowledge>);

#[derive(Component, Debug, Clone)]
pub struct Structure(pub d::StructureState);

/// Personal memories, most salient kept (see `systems::social`).
#[derive(Component, Debug, Clone, Default)]
pub struct Memory(pub Vec<d::MemoryItem>);

/// Reputation, roles, goal and role evidence.
#[derive(Component, Debug, Clone, Default)]
pub struct Social(pub d::SocialState);

/// Mother of an animal, for herd following. Humans keep parents in [`Relations`].
#[derive(Component, Debug, Clone, Copy)]
pub struct Mother(pub EntityId);

/// An animal people have fed (M5a).
#[derive(Component, Debug, Clone, Copy)]
pub struct Tame(pub d::Tameness);

/// Marks an entity that died this tick; removed by the death-resolution system.
#[derive(Component, Debug, Clone, Copy)]
pub struct Dead(pub DeathCause);

/// Authoritative logical clock. Advanced only by the schedule.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Clock {
    pub tick: u64,
    pub ticks_per_day: u32,
}

impl Clock {
    pub fn per_tick(&self, per_day: f32) -> f32 {
        per_day / self.ticks_per_day as f32
    }

    pub fn ticks(&self, days: f32) -> u64 {
        (days * self.ticks_per_day as f32).round().max(1.0) as u64
    }

    pub fn minutes_per_tick(&self) -> f32 {
        1440.0 / self.ticks_per_day as f32
    }

    /// Duration of `minutes` of simulated time in ticks, at least one.
    pub fn minutes(&self, minutes: u32) -> u32 {
        ((u64::from(minutes) * u64::from(self.ticks_per_day)) / 1440).max(1) as u32
    }

    pub fn age_days(&self, birth_tick: i64) -> u32 {
        ((self.tick as i64 - birth_tick).max(0) / i64::from(self.ticks_per_day)) as u32
    }

    pub fn age_years(&self, birth_tick: i64) -> f32 {
        (self.tick as i64 - birth_tick) as f32 / (self.ticks_per_day as f32 * 365.0)
    }

    /// True once per simulated day for each entity, spread across the day by id.
    pub fn daily_for(&self, id: EntityId) -> bool {
        (self.tick + id.0).is_multiple_of(u64::from(self.ticks_per_day))
    }

    /// Like [`Self::daily_for`], but the slot falls in the daytime half of the day (from a
    /// quarter of the way through), so what someone decides then happens while others are up.
    pub fn daytime_for(&self, id: EntityId) -> bool {
        let tpd = u64::from(self.ticks_per_day);
        let half = (tpd / 2).max(1);
        self.tick % tpd == tpd / 4 + id.0 % half
    }

    pub fn is_daylight(&self) -> bool {
        d::WorldTime::from_tick(self.tick, self.ticks_per_day).is_daylight
    }

    pub fn season(&self) -> d::Season {
        d::Season::of_day(self.tick / u64::from(self.ticks_per_day))
    }
}

#[derive(Resource)]
pub struct SimRng(pub ChaCha8Rng);

#[derive(Resource)]
pub struct Terrain(pub TerrainGrid);

#[derive(Resource, Clone)]
pub struct Config(pub WorldConfig);

#[derive(Resource, Debug, Clone)]
pub struct WorldIdentity(pub String);

#[derive(Resource, Debug, Default)]
pub struct IdAllocator {
    pub next: u64,
}

impl IdAllocator {
    pub fn alloc(&mut self) -> EntityId {
        let id = EntityId(self.next);
        self.next += 1;
        id
    }
}

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Weather(pub d::Weather);

#[derive(Resource, Debug, Default, Clone)]
pub struct Stats(pub d::WorldStats);

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Influenced(pub bool);

/// Recipe book loaded from data.
#[derive(Resource)]
pub struct Recipes(pub crate::recipes::Book);

/// Walkable regions of the static terrain.
#[derive(Resource)]
pub struct Nav(pub crate::nav::Regions);

/// Recipes anyone in this world has ever succeeded with.
#[derive(Resource, Debug, Default, Clone)]
pub struct Discoveries(pub BTreeSet<String>);

/// Community memory: salient shared events, and the cursor of events already digested.
#[derive(Resource, Debug, Default, Clone)]
pub struct Chronicle {
    pub entries: Vec<HistoryEvent>,
    /// Next event sequence number to digest.
    pub cursor: u64,
    /// People who held a role at some point; their deaths are remembered by everyone.
    pub notable: BTreeSet<EntityId>,
}

/// People waiting to deliberate, with the most urgent reason and when it arose. Transient:
/// not saved, because a missed deliberation only means the routine goal stands.
#[derive(Resource, Debug, Default, Clone)]
pub struct Ponder(pub std::collections::BTreeMap<EntityId, (d::Trigger, u64)>);

impl Ponder {
    pub const CAPACITY: usize = 256;

    pub fn want(&mut self, id: EntityId, trigger: d::Trigger, tick: u64) {
        let room = self.0.len() < Self::CAPACITY || trigger < d::Trigger::Reconsider;
        match self.0.get_mut(&id) {
            Some(e) if trigger < e.0 => *e = (trigger, tick),
            Some(_) => {}
            None if room => {
                self.0.insert(id, (trigger, tick));
            }
            None => {}
        }
    }
}

/// Deliberations handed out on the current simulated day, for the population-aware ceiling
/// (M6a). Transient: a restart only resets the day's count.
#[derive(Resource, Debug, Default, Clone)]
pub struct ThinkLimit {
    pub day: u64,
    pub taken: usize,
    /// The ceiling at the last request (0 = none).
    pub ceiling: usize,
    /// Routine requests held back by the ceiling since the world was loaded.
    pub held_back: u64,
}

/// Every settlement ever recognised, in founding order.
#[derive(Resource, Debug, Default, Clone)]
pub struct Settlements(pub Vec<d::Settlement>);

/// Where wolves went for people this tick; settled people nearby may think of a palisade
/// (M5f). Transient: not saved.
#[derive(Resource, Debug, Default, Clone)]
pub struct WolfAttacks(pub Vec<d::Position>);

/// The world's trade record (M5e).
#[derive(Resource, Debug, Default, Clone)]
pub struct Trade(pub d::Economy);

/// Names of every human who ever lived, so new names never repeat.
#[derive(Resource, Debug, Default, Clone)]
pub struct Names(pub BTreeSet<String>);

/// Significant events produced during ticks, waiting to be drained by the host.
#[derive(Resource, Debug, Default)]
pub struct EventLog {
    pub next_seq: u64,
    pub pending: Vec<HistoryEvent>,
}

impl EventLog {
    pub fn record(&mut self, tick: u64, kind: EventKind) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.pending.push(HistoryEvent { seq, tick, kind });
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Seen<K> {
    pub id: EntityId,
    pub entity: Entity,
    pub pos: Position,
    pub kind: K,
}

#[derive(Debug, Clone, Copy)]
pub struct SeenResource {
    pub id: EntityId,
    pub entity: Entity,
    pub pos: Position,
    pub kind: ResourceKind,
    pub quantity: f32,
}

/// Per-tick spatial index of living entities, sorted by id. Rebuilt before decisions so
/// every agent perceives the same world state regardless of iteration order.
#[derive(Resource, Debug, Default)]
pub struct Index {
    pub by_id: HashMap<EntityId, Entity>,
    pub humans: Vec<Seen<Sex>>,
    pub animals: Vec<Seen<Species>>,
    /// Age, sex and tameness of each animal in `animals`.
    pub animal_info: HashMap<EntityId, SeenAnimal>,
    pub resources: Vec<SeenResource>,
    pub structures: Vec<SeenStructure>,
    /// Buckets over the lists above, shared by every proximity query (M6a).
    pub grid: Grids,
}

/// Uniform grid buckets of list positions, one grid per entity list.
#[derive(Debug, Default)]
pub struct Grids {
    pub humans: Grid,
    pub animals: Grid,
    pub resources: Grid,
    pub structures: Grid,
}

/// A uniform grid over the map holding indices into one of the index's sorted lists.
/// Queries return candidates in list order, so a nearest search over them breaks ties
/// exactly as a full scan would.
#[derive(Debug, Default)]
pub struct Grid {
    cols: i32,
    rows: i32,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    /// Cell side in tiles.
    pub const CELL: f32 = 8.0;

    pub fn rebuild(&mut self, width: u32, height: u32, positions: impl Iterator<Item = Position>) {
        self.cols = (width as f32 / Self::CELL).ceil().max(1.0) as i32;
        self.rows = (height as f32 / Self::CELL).ceil().max(1.0) as i32;
        let n = (self.cols * self.rows) as usize;
        self.cells.truncate(n);
        for c in &mut self.cells {
            c.clear();
        }
        self.cells.resize_with(n, Vec::new);
        for (i, p) in positions.enumerate() {
            let k = self.cell_of(p);
            self.cells[k].push(i as u32);
        }
    }

    fn clamp_cell(&self, x: f32, y: f32) -> (i32, i32) {
        (
            ((x / Self::CELL).floor() as i32).clamp(0, self.cols - 1),
            ((y / Self::CELL).floor() as i32).clamp(0, self.rows - 1),
        )
    }

    fn cell_of(&self, p: Position) -> usize {
        let (cx, cy) = self.clamp_cell(p.x, p.y);
        (cy * self.cols + cx) as usize
    }

    /// Indices of everything in cells touching the square of half-side `r` around `from`,
    /// ascending; `None` when that covers most of the map and a plain scan is cheaper.
    pub fn around(&self, from: Position, r: f32) -> Option<Vec<usize>> {
        if self.cells.is_empty() || !r.is_finite() {
            return None;
        }
        let (x0, y0) = self.clamp_cell(from.x - r, from.y - r);
        let (x1, y1) = self.clamp_cell(from.x + r, from.y + r);
        let span = (x1 - x0 + 1) * (y1 - y0 + 1);
        if span * 2 > self.cols * self.rows {
            return None;
        }
        let mut out = Vec::new();
        for cy in y0..=y1 {
            let row = cy * self.cols;
            for cx in x0..=x1 {
                out.extend(self.cells[(row + cx) as usize].iter().map(|i| *i as usize));
            }
        }
        out.sort_unstable();
        Some(out)
    }
}

impl Grid {
    /// The closest item within `max` that passes `pred`, ties to the lowest index: the same
    /// answer as [`nearest`] over the whole list. Cells are visited in rings outwards and
    /// the search stops once no unvisited cell can hold anything closer; `pred` is only
    /// asked about items that would improve on the best so far.
    pub fn nearest<'a, T>(
        &self,
        items: &'a [T],
        pos: impl Fn(&T) -> Position,
        from: Position,
        max: f32,
        pred: impl Fn(&T) -> bool,
    ) -> Option<&'a T> {
        let mut best: Option<(f32, usize)> = None;
        let consider = |i: usize, best: &mut Option<(f32, usize)>| {
            let Some(t) = items.get(i) else { return };
            let d = pos(t).distance(from);
            let better = d <= max && best.is_none_or(|(bd, bi)| d < bd || (d == bd && i < bi));
            if better && pred(t) {
                *best = Some((d, i));
            }
        };
        if self.cells.is_empty() || !max.is_finite() {
            for i in 0..items.len() {
                consider(i, &mut best);
            }
            return best.map(|(_, i)| &items[i]);
        }
        let (cx, cy) = self.clamp_cell(from.x, from.y);
        let reach = ((max / Self::CELL)
            .ceil()
            .min((self.cols + self.rows) as f32) as i32)
            + 1;
        for k in 0..=reach {
            // Anything in ring k is at least this far away.
            let floor = (k - 1).max(0) as f32 * Self::CELL;
            if floor > max || best.is_some_and(|(bd, _)| bd < floor) {
                break;
            }
            let (x0, x1, y0, y1) = (cx - k, cx + k, cy - k, cy + k);
            if x0 < 0 && y0 < 0 && x1 >= self.cols && y1 >= self.rows {
                break;
            }
            for y in y0.max(0)..=y1.min(self.rows - 1) {
                let edge = y == y0 || y == y1;
                let mut x = x0.max(0);
                while x <= x1.min(self.cols - 1) {
                    for &i in &self.cells[(y * self.cols + x) as usize] {
                        consider(i as usize, &mut best);
                    }
                    // Inside rows only touch the ring's left and right cells.
                    x = if edge || x != x0 {
                        x + 1
                    } else {
                        x1.max(x + 1)
                    };
                }
            }
        }
        best.map(|(_, i)| &items[i])
    }
}

/// Members of `items` that may lie within `r` of `from`, in list order.
fn near<'a, T>(
    items: &'a [T],
    grid: &Grid,
    from: Position,
    r: f32,
) -> Box<dyn Iterator<Item = &'a T> + 'a> {
    match grid.around(from, r) {
        Some(ids) => Box::new(ids.into_iter().filter_map(move |i| items.get(i))),
        None => Box::new(items.iter()),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SeenAnimal {
    pub birth_tick: i64,
    pub sex: Sex,
    pub tame: Option<d::Tameness>,
}

impl SeenAnimal {
    pub fn pen(&self) -> Option<EntityId> {
        self.tame.and_then(|t| t.pen)
    }

    pub fn tameness(&self) -> f32 {
        self.tame.map_or(0.0, |t| t.level)
    }
}

#[derive(Debug, Clone)]
pub struct SeenStructure {
    pub id: EntityId,
    pub entity: Entity,
    pub pos: Position,
    pub kind: String,
    pub complete: bool,
    pub condition: f32,
    /// People it shelters.
    pub capacity: u32,
    /// Food units it can hold, and holds.
    pub store_capacity: u32,
    pub stored: u32,
    /// Materials still to deliver (or for repair), in a stable order.
    pub missing: Vec<(ResourceKind, u32)>,
    /// A planted field's crop.
    pub crop: Option<d::Crop>,
    /// Animals a pen keeps, and how many live in it.
    pub pen_capacity: u32,
    pub penned: u32,
    /// Fired pots kept in a store.
    pub pots: u32,
    /// What can still be taken from a ruin.
    pub salvage: Vec<(ResourceKind, u32)>,
    /// People who sleep here, by id (a home's household).
    pub household: Vec<EntityId>,
    /// Crafts marked into it, for a records building (M5h).
    pub records: Vec<String>,
}

impl SeenStructure {
    /// Finished and in good enough repair to keep people dry.
    pub fn shelters(&self) -> bool {
        self.capacity > 0 && self.complete && self.condition >= crate::rules::SHELTER_MIN_CONDITION
    }

    /// A finished shared store that is still standing (not a home's own store).
    pub fn stores(&self) -> bool {
        self.store_capacity > 0 && self.capacity == 0 && self.complete && !self.ruin()
    }

    /// A home with its own food store, for the household that sleeps there (M5b).
    pub fn pantry(&self) -> bool {
        self.store_capacity > 0 && self.capacity > 0 && self.complete && !self.ruin()
    }

    /// Fallen to ruin: past repair, only good for salvage (M5b). Fields never weather.
    pub fn ruin(&self) -> bool {
        self.complete && self.condition <= 0.0 && self.crop.is_none()
    }

    pub fn wants_work(&self) -> bool {
        !self.complete || !self.missing.is_empty()
    }
}

impl Index {
    pub fn nearest_animal(
        &self,
        from: Position,
        max: f32,
        pred: impl Fn(&Seen<Species>) -> bool,
    ) -> Option<Seen<Species>> {
        self.grid
            .animals
            .nearest(&self.animals, |a| a.pos, from, max, pred)
            .copied()
    }

    pub fn nearest_human(
        &self,
        from: Position,
        max: f32,
        pred: impl Fn(&Seen<Sex>) -> bool,
    ) -> Option<Seen<Sex>> {
        self.grid
            .humans
            .nearest(&self.humans, |h| h.pos, from, max, pred)
            .copied()
    }

    /// Nearest matching resource that can be reached on foot.
    pub fn nearest_reachable(
        &self,
        nav: &crate::nav::Regions,
        from: Position,
        max: f32,
        pred: impl Fn(&SeenResource) -> bool,
    ) -> Option<SeenResource> {
        self.grid
            .resources
            .nearest(
                &self.resources,
                |r| r.pos,
                from,
                max,
                |r| pred(r) && nav.reachable(from, r.pos),
            )
            .copied()
    }

    /// Nearest reachable water within 60 tiles, if any.
    pub fn nearest_water(&self, nav: &crate::nav::Regions, from: Position) -> Option<SeenResource> {
        self.nearest_reachable(nav, from, 60.0, |r| r.kind == ResourceKind::Water)
    }

    pub fn structure_near(
        &self,
        from: Position,
        max: f32,
        pred: impl Fn(&SeenStructure) -> bool,
    ) -> Option<&SeenStructure> {
        self.grid
            .structures
            .nearest(&self.structures, |s| s.pos, from, max, pred)
    }

    /// Whether a finished building gives shelter at this spot.
    pub fn sheltered(&self, at: Position) -> bool {
        self.structure_near(at, 2.5, |s| s.shelters()).is_some()
    }

    pub fn human(&self, id: EntityId) -> Option<&Seen<Sex>> {
        self.humans
            .binary_search_by_key(&id, |s| s.id)
            .ok()
            .map(|i| &self.humans[i])
    }

    pub fn animal(&self, id: EntityId) -> Option<&Seen<Species>> {
        self.animals
            .binary_search_by_key(&id, |s| s.id)
            .ok()
            .map(|i| &self.animals[i])
    }

    pub fn resource(&self, id: EntityId) -> Option<&SeenResource> {
        self.resources
            .binary_search_by_key(&id, |s| s.id)
            .ok()
            .map(|i| &self.resources[i])
    }

    /// Position of a living mobile entity as of the start of this tick.
    pub fn mobile_pos(&self, id: EntityId) -> Option<Position> {
        self.human(id)
            .map(|h| h.pos)
            .or_else(|| self.animal(id).map(|a| a.pos))
    }

    pub fn humans_within(&self, from: Position, r: f32) -> impl Iterator<Item = &Seen<Sex>> {
        near(&self.humans, &self.grid.humans, from, r).filter(move |h| h.pos.distance(from) <= r)
    }
}

/// Closest candidate within `max`; ties keep the earliest (lowest id), so results are stable.
/// The reference for [`Grid::nearest`].
#[cfg(test)]
pub fn nearest<T: Copy>(
    items: impl Iterator<Item = (Position, T)>,
    from: Position,
    max: f32,
) -> Option<T> {
    let mut best: Option<(f32, T)> = None;
    for (p, t) in items {
        let d = p.distance(from);
        if d <= max && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, t));
        }
    }
    best.map(|(_, t)| t)
}

/// Components of a human's inner state. Paired with [`Id`], [`Pos`], [`Human`] and [`Loco`].
pub fn human_bundle(s: d::HumanState) -> impl Bundle {
    (
        Skills(s.skills),
        Mind(s.knowledge),
        Memory(s.memory),
        Social(s.social),
        Genome(s.genome),
        Personality(s.personality),
        Needs(s.needs),
        Vitals(s.vitals),
        Emotions(s.emotions),
        Inventory(s.inventory),
        Relations(s.relations),
        Activity(s.activity),
        Life(s.life),
    )
}

/// Components of an animal's inner state, excluding the optional [`Mother`].
pub fn animal_bundle(s: d::AnimalState) -> impl Bundle {
    (
        Needs(s.needs),
        Vitals(s.vitals),
        Activity(s.activity),
        Life(s.life),
    )
}

#[cfg(test)]
mod grid_tests {
    use rand::{RngExt, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    use super::*;

    #[test]
    fn grid_queries_match_a_full_scan() {
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let (w, h) = (130u32, 97u32);
        // Clumps and exact duplicates, so ties and dense cells are exercised.
        let mut pts: Vec<Position> = (0..600)
            .map(|_| {
                Position::new(
                    rng.random_range(0.0..w as f32),
                    rng.random_range(0.0..h as f32),
                )
            })
            .collect();
        pts.extend(pts.clone().iter().take(50));
        let mut grid = Grid::default();
        grid.rebuild(w, h, pts.iter().copied());
        for _ in 0..3000 {
            let from = Position::new(
                rng.random_range(0.0..w as f32),
                rng.random_range(0.0..h as f32),
            );
            let max = [0.5, 3.0, 8.0, 17.5, 60.0, 400.0, f32::MAX][rng.random_range(0..7)];
            let m = rng.random_range(1..5usize);
            let pred = |i: &usize| i.is_multiple_of(m);
            let ids: Vec<usize> = (0..pts.len()).collect();
            let want = nearest(
                ids.iter().filter(|i| pred(i)).map(|i| (pts[*i], *i)),
                from,
                max,
            );
            let got = grid.nearest(&ids, |i| pts[*i], from, max, pred).copied();
            assert_eq!(got, want, "from {from:?} max {max}");
            let r = max.min(70.0);
            let mut within: Vec<usize> = near(&ids, &grid, from, r)
                .copied()
                .filter(|i| pts[*i].distance(from) <= r)
                .collect();
            let all: Vec<usize> = ids
                .iter()
                .copied()
                .filter(|i| pts[*i].distance(from) <= r)
                .collect();
            assert_eq!(within, all);
            within.dedup();
        }
    }
}
