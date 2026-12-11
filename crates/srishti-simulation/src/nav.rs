//! Navigation on the tile grid. Terrain is static, so walkable tiles are labelled into
//! connected regions once; reachability is then a lookup and A* only runs for real routes.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use srishti_domain::{Position, TerrainGrid};

/// Region label per tile; 0 means not walkable.
#[derive(Debug, Clone)]
pub struct Regions {
    w: i64,
    h: i64,
    label: Vec<u32>,
    /// Tiles in each region, indexed by label (0 unused).
    sizes: Vec<u32>,
}

const DIRS: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

impl Regions {
    pub fn build(t: &TerrainGrid) -> Self {
        let (w, h) = (i64::from(t.width), i64::from(t.height));
        let mut label = vec![0u32; (w * h) as usize];
        let mut next = 0;
        let mut stack = Vec::new();
        for start in 0..(w * h) {
            if label[start as usize] != 0 || !t.tiles[start as usize].walkable() {
                continue;
            }
            next += 1;
            label[start as usize] = next;
            stack.push(start);
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w);
                for (dx, dy) in &DIRS[..4] {
                    if let Some(j) = t.index(x + dx, y + dy)
                        && label[j] == 0
                        && t.tiles[j].walkable()
                    {
                        label[j] = next;
                        stack.push(j as i64);
                    }
                }
            }
        }
        let mut sizes = vec![0u32; next as usize + 1];
        for l in &label {
            sizes[*l as usize] += 1;
        }
        sizes[0] = 0;
        Self { w, h, label, sizes }
    }

    /// Walkable tiles in a region.
    pub fn size(&self, region: u32) -> u32 {
        self.sizes.get(region as usize).copied().unwrap_or(0)
    }

    /// All walkable tiles.
    pub fn land(&self) -> u32 {
        self.sizes.iter().sum()
    }

    /// The largest region's label, if there is land at all.
    pub fn largest(&self) -> Option<u32> {
        (1..self.sizes.len())
            .max_by_key(|i| (self.sizes[*i], std::cmp::Reverse(*i)))
            .map(|i| i as u32)
    }

    /// Walkable tiles on the map edge that belong to `region`, in a fixed order.
    pub fn edge_tiles(&self, region: u32) -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        for x in 0..self.w {
            for y in [0, self.h - 1] {
                if self.at_tile(x, y) == region {
                    out.push((x, y));
                }
            }
        }
        for y in 1..self.h - 1 {
            for x in [0, self.w - 1] {
                if self.at_tile(x, y) == region {
                    out.push((x, y));
                }
            }
        }
        out
    }

    fn at_tile(&self, x: i64, y: i64) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            0
        } else {
            self.label[(y * self.w + x) as usize]
        }
    }

    pub fn at(&self, p: Position) -> u32 {
        self.at_tile(p.x.floor() as i64, p.y.floor() as i64)
    }

    /// Whether `goal` (walkable, or an unwalkable tile such as water with a walkable
    /// neighbour) can be reached from `from` on foot.
    pub fn reachable(&self, from: Position, goal: Position) -> bool {
        let r = self.at(from);
        if r == 0 {
            return false;
        }
        let (gx, gy) = (goal.x.floor() as i64, goal.y.floor() as i64);
        self.at_tile(gx, gy) == r
            || DIRS
                .iter()
                .any(|(dx, dy)| self.at_tile(gx + dx, gy + dy) == r)
    }
}

/// Extra effort of climbing, in tiles of flat walking per metre gained. One tile is 10 m, so a
/// 1-in-10 grade takes about 2.5 times as long as flat ground. Descending costs nothing extra.
pub const CLIMB_TILES_PER_M: f32 = 0.15;

/// A smoothed path segment may not rise more than this above both of its ends.
const SMOOTH_RISE_M: f32 = 4.0;

/// A* from `from` to the tile of `goal` (or a walkable neighbour if the goal tile is not
/// walkable). Returns waypoints at tile centres, smoothed, ending with `goal` itself when it is
/// walkable. `None` when unreachable within `budget` expanded nodes.
pub fn find_path(
    t: &TerrainGrid,
    regions: &Regions,
    from: Position,
    goal: Position,
    budget: usize,
) -> Option<Vec<Position>> {
    if !regions.reachable(from, goal) {
        return None;
    }
    let w = i64::from(t.width);
    let start = (from.x.floor() as i64, from.y.floor() as i64);
    let (gx, gy) = (goal.x.floor() as i64, goal.y.floor() as i64);
    let goal_walkable = t.get(gx, gy).is_some_and(|k| k.walkable());
    let is_goal = |x: i64, y: i64| {
        if goal_walkable {
            (x, y) == (gx, gy)
        } else {
            (x - gx).abs() <= 1 && (y - gy).abs() <= 1
        }
    };
    let idx = |x: i64, y: i64| (y * w + x) as usize;
    let walk = |x: i64, y: i64| t.get(x, y).is_some_and(|k| k.walkable());
    let hscore = |x: i64, y: i64| {
        let (dx, dy) = ((x - gx).abs() as f32, (y - gy).abs() as f32);
        dx.max(dy) + 0.414 * dx.min(dy)
    };

    let n = (t.width * t.height) as usize;
    let mut g = vec![f32::INFINITY; n];
    let mut came = vec![u32::MAX; n];
    let mut open = BinaryHeap::new();
    g[idx(start.0, start.1)] = 0.0;
    // Scores are scaled to integers so the heap order is total and deterministic.
    open.push(Reverse((
        (hscore(start.0, start.1) * 1000.0) as u64,
        idx(start.0, start.1) as u32,
    )));
    let mut expanded = 0;
    let mut end = None;
    while let Some(Reverse((_, i))) = open.pop() {
        let (x, y) = (i as i64 % w, i as i64 / w);
        if is_goal(x, y) {
            end = Some(i);
            break;
        }
        expanded += 1;
        if expanded > budget {
            return None;
        }
        for (dx, dy) in DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !walk(nx, ny) || (dx != 0 && dy != 0 && (!walk(x + dx, y) || !walk(x, y + dy))) {
                continue;
            }
            let j = idx(nx, ny);
            let climb = (t.elevation[j] - t.elevation[i as usize]).max(0.0);
            let cost = g[i as usize]
                + if dx != 0 && dy != 0 { 1.414 } else { 1.0 }
                + climb * CLIMB_TILES_PER_M;
            if cost < g[j] {
                g[j] = cost;
                came[j] = i;
                open.push(Reverse((
                    ((cost + hscore(nx, ny)) * 1000.0) as u64,
                    j as u32,
                )));
            }
        }
    }
    let mut i = end?;
    let mut tiles = Vec::new();
    while i as usize != idx(start.0, start.1) {
        tiles.push(Position::new(
            (i as i64 % w) as f32 + 0.5,
            (i as i64 / w) as f32 + 0.5,
        ));
        i = came[i as usize];
    }
    tiles.reverse();
    if goal_walkable {
        tiles.pop();
        tiles.push(goal);
    }
    Some(smooth(t, from, tiles))
}

/// Drop waypoints that can be skipped in a straight, walkable line that does not climb over a
/// ridge the route went around.
fn smooth(t: &TerrainGrid, from: Position, pts: Vec<Position>) -> Vec<Position> {
    let mut out = Vec::new();
    let mut anchor = from;
    let mut k = 0;
    while k < pts.len() {
        let mut far = k;
        while far + 1 < pts.len()
            && walkable_line(t, anchor, pts[far + 1])
            && !crosses_rise(t, anchor, pts[far + 1])
        {
            far += 1;
        }
        out.push(pts[far]);
        anchor = pts[far];
        k = far + 1;
    }
    out
}

fn crosses_rise(t: &TerrainGrid, a: Position, b: Position) -> bool {
    let limit = t.elevation_at(a.x, a.y).max(t.elevation_at(b.x, b.y)) + SMOOTH_RISE_M;
    let steps = (a.distance(b) / 0.5).ceil().max(1.0) as u32;
    (1..steps).any(|i| {
        let f = i as f32 / steps as f32;
        t.elevation_at(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f) > limit
    })
}

pub fn walkable_line(t: &TerrainGrid, a: Position, b: Position) -> bool {
    let steps = (a.distance(b) / 0.25).ceil().max(1.0) as u32;
    (0..=steps).all(|i| {
        let f = i as f32 / steps as f32;
        t.walkable(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use srishti_domain::Terrain;

    /// 10 x 5 map with a wall of water at x = 5 that has a gap at y = 4.
    fn walled() -> TerrainGrid {
        let (w, h) = (10, 5);
        let tiles = (0..w * h)
            .map(|i| {
                if i % w == 5 && i / w != 4 {
                    Terrain::Water
                } else {
                    Terrain::Grass
                }
            })
            .collect();
        TerrainGrid {
            width: w as u32,
            height: h as u32,
            tiles,
            elevation: vec![0.0; (w * h) as usize],
        }
    }

    #[test]
    fn routes_around_water() {
        let t = walled();
        let r = Regions::build(&t);
        let path = find_path(
            &t,
            &r,
            Position::new(1.5, 0.5),
            Position::new(8.5, 0.5),
            1000,
        )
        .unwrap();
        assert!(
            path.iter().any(|p| p.y > 3.0),
            "must pass through the gap: {path:?}"
        );
        assert_eq!(*path.last().unwrap(), Position::new(8.5, 0.5));
        let mut prev = Position::new(1.5, 0.5);
        for p in &path {
            assert!(
                walkable_line(&t, prev, *p),
                "segment {prev:?} -> {p:?} crosses water"
            );
            prev = *p;
        }
    }

    #[test]
    fn prefers_a_pass_over_a_peak() {
        // Open 21 x 11 map with a mountain wall at x = 10 that has a gap at y = 10, and a
        // tall walkable hill in front of the wall's middle.
        let (w, h) = (21i64, 11i64);
        let mut t = TerrainGrid {
            width: w as u32,
            height: h as u32,
            tiles: vec![Terrain::Grass; (w * h) as usize],
            elevation: vec![0.0; (w * h) as usize],
        };
        for y in 0..h - 1 {
            t.tiles[(y * w + 10) as usize] = Terrain::Mountain;
        }
        for y in 0..h {
            for x in 0..w {
                let d = ((x - 5).abs()).max((y - 5).abs()) as f32;
                t.elevation[(y * w + x) as usize] = (60.0 - d * 15.0).max(0.0);
            }
        }
        let r = Regions::build(&t);
        assert!(r.reachable(Position::new(1.5, 5.5), Position::new(19.5, 5.5)));
        let path = find_path(
            &t,
            &r,
            Position::new(1.5, 5.5),
            Position::new(19.5, 5.5),
            5000,
        )
        .unwrap();
        assert!(
            path.iter().any(|p| p.y > 9.0),
            "goes through the pass: {path:?}"
        );
        let mut prev = Position::new(1.5, 5.5);
        for p in &path {
            assert!(
                walkable_line(&t, prev, *p),
                "{prev:?} -> {p:?} crosses the range"
            );
            prev = *p;
        }
        assert!(
            path.iter().all(|p| t.elevation_at(p.x, p.y) < 50.0),
            "skirts the hill top: {path:?}"
        );
    }

    #[test]
    fn regions_split_by_water() {
        let mut t = walled();
        t.tiles[4 * 10 + 5] = Terrain::Water;
        let r = Regions::build(&t);
        assert!(!r.reachable(Position::new(1.5, 0.5), Position::new(8.5, 0.5)));
        assert!(
            r.reachable(Position::new(1.5, 0.5), Position::new(5.5, 2.5)),
            "water edge counts as reachable"
        );
        assert!(
            find_path(
                &t,
                &r,
                Position::new(1.5, 0.5),
                Position::new(8.5, 0.5),
                1000
            )
            .is_none()
        );
    }
}
