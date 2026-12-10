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
}

impl Terrain {
    pub fn walkable(self) -> bool {
        !matches!(self, Terrain::Water)
    }

    pub fn code(self) -> u8 {
        match self {
            Terrain::Grass => 0,
            Terrain::Forest => 1,
            Terrain::Water => 2,
            Terrain::Rock => 3,
            Terrain::Clay => 4,
            Terrain::Hill => 5,
        }
    }
}

/// Row-major tile grid. `elevation` is in metres and used for rendering and later for movement cost.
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

    pub fn walkable(&self, x: f32, y: f32) -> bool {
        self.get(x.floor() as i64, y.floor() as i64)
            .is_some_and(Terrain::walkable)
    }
}
