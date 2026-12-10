use serde::{Deserialize, Serialize};

/// Days in a simulated year. Ages use the same year.
pub const DAYS_PER_YEAR: u64 = 365;

/// Quarter of the year. Day 0 of every world is the first day of spring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn of_day(day: u64) -> Self {
        match (day % DAYS_PER_YEAR) * 4 / DAYS_PER_YEAR {
            0 => Season::Spring,
            1 => Season::Summer,
            2 => Season::Autumn,
            _ => Season::Winter,
        }
    }
}

/// Calendar view of the logical world clock. Derived, never stored as authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTime {
    pub tick: u64,
    pub day: u64,
    /// Minute of the day assuming the configured ticks span 24 hours.
    pub minute_of_day: u32,
    pub is_daylight: bool,
    /// Years since the world began, from 0.
    #[serde(default)]
    pub year: u64,
    #[serde(default)]
    pub day_of_year: u32,
    #[serde(default)]
    pub season: Season,
}

impl WorldTime {
    pub fn from_tick(tick: u64, ticks_per_day: u32) -> Self {
        let tpd = u64::from(ticks_per_day.max(1));
        let day = tick / tpd;
        let in_day = tick % tpd;
        let minute_of_day = (in_day * 1440 / tpd) as u32;
        // Daylight between 06:00 and 18:00.
        let is_daylight = (360..1080).contains(&minute_of_day);
        Self {
            tick,
            day,
            minute_of_day,
            is_daylight,
            year: day / DAYS_PER_YEAR,
            day_of_year: (day % DAYS_PER_YEAR) as u32,
            season: Season::of_day(day),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_math() {
        let t = WorldTime::from_tick(1440 + 720, 1440);
        assert_eq!(t.day, 1);
        assert_eq!(t.minute_of_day, 720);
        assert!(t.is_daylight);
        let t = WorldTime::from_tick(48 * 3 + 2, 48);
        assert_eq!(t.day, 3);
        assert_eq!(t.minute_of_day, 60);
        assert!(!t.is_daylight);
        assert_eq!(Season::of_day(0), Season::Spring);
        assert_eq!(Season::of_day(91), Season::Spring);
        assert_eq!(Season::of_day(92), Season::Summer);
        assert_eq!(Season::of_day(300), Season::Winter);
        assert_eq!(Season::of_day(365), Season::Spring);
        let t = WorldTime::from_tick(48 * 400, 48);
        assert_eq!((t.year, t.day_of_year, t.season), (1, 35, Season::Spring));
    }
}
