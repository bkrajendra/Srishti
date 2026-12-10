use serde::{Deserialize, Serialize};

/// Calendar view of the logical world clock. Derived, never stored as authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTime {
    pub tick: u64,
    pub day: u64,
    /// Minute of the day assuming the configured ticks span 24 hours.
    pub minute_of_day: u32,
    pub is_daylight: bool,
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
    }
}
