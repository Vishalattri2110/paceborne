// SPDX-License-Identifier: Apache-2.0
//! Thirty days for one simple move. It starts from what somebody can do today, grows by a little, and
//! has a rest day after every three.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Move {
    PushUp,
    SitUp,
    Squat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Easy,
    Middle,
    Hard,
}

impl Move {
    pub const ALL: [Move; 3] = [Move::PushUp, Move::SitUp, Move::Squat];

    pub fn name(self) -> &'static str {
        match self {
            Move::PushUp => "Push-ups",
            Move::SitUp => "Sit-ups",
            Move::Squat => "Squats",
        }
    }

    /// The move of the workout library.
    pub fn key(self) -> &'static str {
        match self {
            Move::PushUp => "push-up",
            Move::SitUp => "sit-up",
            Move::Squat => "squat",
        }
    }

    /// The level that fits to as many in a row as somebody can do well.
    pub fn level(self, most: u32) -> Level {
        let (middle, hard) = match self {
            Move::PushUp => (8, 20),
            Move::SitUp => (12, 30),
            Move::Squat => (15, 40),
        };
        match most {
            n if n >= hard => Level::Hard,
            n if n >= middle => Level::Middle,
            _ => Level::Easy,
        }
    }
}

impl Level {
    /// Growth in 30 days.
    fn growth(self) -> f64 {
        match self {
            Level::Easy => 2.0,
            Level::Middle => 1.8,
            Level::Hard => 1.5,
        }
    }

    fn sets(self) -> u32 {
        match self {
            Level::Easy => 3,
            Level::Middle => 4,
            Level::Hard => 5,
        }
    }
}

pub const DAYS: u32 = 30;
pub const CARE: &str =
    "Stop when something hurts. Soreness for a day or two is normal; sharp pain is not, and pain that \
stays belongs to a doctor. Push-ups on the knees or against a wall count too.";

/// The repeats of each set on a day from 1 to 30. Empty on a rest day.
pub fn day(level: Level, most: u32, day: u32) -> Vec<u32> {
    if day == 0 || day > DAYS || day.is_multiple_of(4) {
        return Vec::new();
    }
    // Sets begin at six tenths of the best, so that each one can be finished.
    let base = f64::from(most.clamp(1, 200)) * 0.6;
    let now = base * (1.0 + (level.growth() - 1.0) * f64::from(day - 1) / f64::from(DAYS - 1));
    let sets = level.sets() + u32::from(day > 20);
    // The second one is the biggest, the last one the smallest.
    let share = |i: u32| if i == 1 { 1.1 } else { 1.0 - 0.06 * f64::from(i) };
    (0..sets).map(|i| ((now * share(i)).round() as u32).max(1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_slowly_with_rest() {
        for (most, level) in [(1, Level::Easy), (10, Level::Middle), (40, Level::Hard)] {
            let sums: Vec<u32> = (1..=DAYS).map(|d| day(level, most, d).iter().sum()).collect();
            assert_eq!(sums.iter().filter(|s| **s == 0).count(), 7);
            let work: Vec<u32> = sums.into_iter().filter(|s| *s > 0).collect();
            assert!(
                work.windows(2).all(|w| w[0] <= w[1] && f64::from(w[1]) <= f64::from(w[0]) * 1.5 + 2.0),
                "{work:?}"
            );
        }
        assert_eq!(day(Level::Middle, 10, 1), [6, 7, 5, 5]);
        assert!(day(Level::Easy, 5, 4).is_empty() && day(Level::Easy, 5, 31).is_empty());
        assert_eq!((Move::PushUp.level(5), Move::Squat.level(40)), (Level::Easy, Level::Hard));
    }
}
