use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Terrain {
    Grass,
    Forest,
    Water,
    Rock,
    Clay,
    Hill,
    /// High, steep peaks. Impassable on foot; ranges split the land and funnel travel through passes.
    Mountain,
}

impl Terrain {
    pub fn walkable(self) -> bool {
        !matches!(self, Terrain::Water | Terrain::Mountain)
    }

    pub fn code(self) -> u8 {
        match self {
            Terrain::Grass => 0,
            Terrain::Forest => 1,
            Terrain::Water => 2,
            Terrain::Rock => 3,
            Terrain::Clay => 4,
            Terrain::Hill => 5,
            Terrain::Mountain => 6,
        }
    }
}

/// Row-major tile grid. `elevation` is in metres per tile; it shapes the rendered surface and
/// slows movement uphill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainGrid {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<Terrain>,
    pub elevation: Vec<f32>,
}

impl TerrainGrid {
    pub fn index(&self, x: i64, y: i64) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return None;
        }
        Some(y as usize * self.width as usize + x as usize)
    }

    pub fn get(&self, x: i64, y: i64) -> Option<Terrain> {
        self.index(x, y).map(|i| self.tiles[i])
    }

    /// Elevation in metres at a continuous position, blended between tile centres so slopes
    /// are smooth rather than stepped.
    pub fn elevation_at(&self, x: f32, y: f32) -> f32 {
        let fx = (x - 0.5).clamp(0.0, self.width.saturating_sub(1) as f32);
        let fy = (y - 0.5).clamp(0.0, self.height.saturating_sub(1) as f32);
        let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let e = |x: i64, y: i64| {
            let xi = x.min(self.width as i64 - 1);
            let yi = y.min(self.height as i64 - 1);
            self.index(xi, yi)
                .and_then(|i| self.elevation.get(i).copied())
                .unwrap_or(0.0)
        };
        let top = e(x0, y0) + (e(x0 + 1, y0) - e(x0, y0)) * tx;
        let bottom = e(x0, y0 + 1) + (e(x0 + 1, y0 + 1) - e(x0, y0 + 1)) * tx;
        top + (bottom - top) * ty
    }

    pub fn walkable(&self, x: f32, y: f32) -> bool {
        self.get(x.floor() as i64, y.floor() as i64)
            .is_some_and(Terrain::walkable)
    }
}
