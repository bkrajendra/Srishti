//! Exchange between people (M5e): what has changed hands, at what rates, where trade
//! gathers, and whether some good has come to be taken only to pass on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::entity::{Position, ResourceKind};

/// The world's trade record. Persisted with each snapshot.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Economy {
    /// Exchanges ever made.
    pub exchanges: u64,
    /// Units of each good that have changed hands.
    #[serde(default)]
    pub traded: BTreeMap<ResourceKind, u64>,
    /// Food given per unit of each good, one point per good per season it was traded for food.
    #[serde(default)]
    pub ratios: Vec<RatioPoint>,
    /// Places where trade gathers.
    #[serde(default)]
    pub markets: Vec<Market>,
    /// The good people take only to pass on, once one stands out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<ResourceKind>,
    /// Units taken mainly to pass on later, by good, fading over a year or so.
    #[serde(default)]
    pub indirect: BTreeMap<ResourceKind, f32>,
    /// Where recent exchanges happened (tick, place), for finding markets.
    #[serde(default)]
    pub recent: Vec<(u64, Position)>,
    /// This season's food-for-good totals: good -> (food units, good units, exchanges).
    #[serde(default)]
    pub season: BTreeMap<ResourceKind, (u32, u32, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RatioPoint {
    /// Tick the season closed.
    pub tick: u64,
    pub good: ResourceKind,
    /// Berries' worth of food given per unit of the good (meat counts double).
    pub food_per_unit: f32,
    pub exchanges: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Market {
    pub id: u32,
    pub pos: Position,
    pub recognised_tick: u64,
    /// Exchanges within its reach when it was recognised.
    pub exchanges: u32,
}
