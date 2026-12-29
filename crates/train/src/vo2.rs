// SPDX-License-Identifier: Apache-2.0
//! An estimate of the maximal oxygen uptake from outdoor runs with heart rate, and how it compares.

use crate::{athlete::Athlete, grade, median, step_s};
use chrono::NaiveDate;
use paceborne_core::{sport::Sport, track::Point};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    /// Millilitres of oxygen per kilogram and minute.
    pub value: f64,
    /// Minutes of the run that were steady enough to use.
    pub minutes: f64,
}

const PIECE_S: f64 = 120.0;

/// Pieces of two minutes after the first five. For each, the ACSM running equation gives the
/// oxygen for the pace, corrected for slopes, and the share of the heart-rate reserve stands for
/// the share of the oxygen reserve (Swain and Leutholtz 1997). The value in the middle counts.
pub fn estimate(athlete: &Athlete, sport: Sport, points: &[Point]) -> Option<Estimate> {
    if !matches!(sport, Sport::Run | Sport::TrackRun) || !points.iter().any(|p| p.pos.is_some()) {
        return None;
    }
    athlete.reserve(100.0)?;
    let flat = grade::adjust(sport, points).map(|a| a.dist);
    let dist = |i: usize| flat.as_ref().map_or(points[i].dist, |f| f[i]);
    let mut found = Vec::new();
    let (mut run, mut from) = (0.0, 0);
    let (mut seconds, mut beats, mut low, mut high) = (0.0, 0.0, f64::MAX, 0.0f64);
    for i in 1..points.len() {
        let dt = step_s(&points[i - 1], &points[i]);
        run += dt;
        let heart = points[i].heart.map(f64::from);
        // Later on the heart beats faster at the same pace, so only the first 45 minutes count.
        let (Some(heart), true, true) = (heart, dt > 0.0, (300.0..2700.0).contains(&run)) else {
            (seconds, beats, low, high, from) = (0.0, 0.0, f64::MAX, 0.0, i);
            continue;
        };
        seconds += dt;
        beats += heart * dt;
        (low, high) = (low.min(heart), high.max(heart));
        if seconds >= PIECE_S {
            let speed = (dist(i) - dist(from)) / seconds * 60.0;
            let share = athlete.reserve(beats / seconds)?;
            if high - low <= 12.0 && speed >= 120.0 && (0.5..=0.95).contains(&share) {
                found.push(0.2 * speed / share + 3.5);
            }
            (seconds, beats, low, high, from) = (0.0, 0.0, f64::MAX, 0.0, i);
        }
    }
    let minutes = found.len() as f64 * PIECE_S / 60.0;
    let value = median(found)?;
    (minutes >= 8.0 && (15.0..=95.0).contains(&value)).then_some(Estimate { value, minutes })
}

/// The value in the middle of the runs of the last six weeks. One run alone is too uncertain.
pub fn current(runs: &[(NaiveDate, Estimate)], today: NaiveDate) -> Option<f64> {
    let recent = runs.iter().filter(|(d, _)| (0..=42).contains(&(today - *d).num_days()));
    let values: Vec<f64> = recent.map(|(_, e)| e.value).collect();
    if values.len() < 2 {
        return None;
    }
    median(values)
}

const PERCENTS: [f64; 7] = [5.0, 10.0, 25.0, 50.0, 75.0, 90.0, 95.0];

/// Measured on treadmills in the United States, by tens of years from 20 to 79: table 3 of
/// Kaminsky, Arena and Myers 2015 (FRIEND registry).
const MEN: [[f64; 7]; 6] = [
    [29.0, 32.1, 40.1, 48.0, 55.2, 61.8, 66.3],
    [27.2, 30.2, 35.9, 42.4, 49.2, 56.5, 59.8],
    [24.2, 26.8, 31.9, 37.8, 45.0, 52.1, 55.6],
    [20.9, 22.8, 27.1, 32.6, 39.7, 45.6, 50.7],
    [17.4, 19.8, 23.7, 28.2, 34.5, 40.3, 43.0],
    [16.3, 17.1, 20.4, 24.4, 30.4, 36.6, 39.7],
];

const WOMEN: [[f64; 7]; 6] = [
    [21.7, 23.9, 30.5, 37.6, 44.7, 51.3, 56.0],
    [19.0, 20.9, 25.3, 30.2, 36.1, 41.4, 45.8],
    [17.0, 18.8, 22.1, 26.7, 32.4, 38.4, 41.7],
    [16.0, 17.3, 19.9, 23.4, 27.6, 32.0, 35.9],
    [13.4, 14.6, 17.2, 20.0, 23.8, 27.0, 29.4],
    [13.1, 13.6, 15.6, 18.3, 20.8, 23.1, 24.1],
];

/// How a value stands among people of the same sex and ten years of age.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    /// Of 100 people this many have less. From 5 to 95, the table says nothing outside of that.
    pub percent: f64,
    /// The value in the middle of the group.
    pub middle: f64,
    pub from_age: u32,
}

impl Standing {
    pub fn band(&self) -> &'static str {
        match self.percent {
            p if p >= 90.0 => "Among the highest tenth",
            p if p >= 75.0 => "Among the highest quarter",
            p if p >= 50.0 => "Above the middle",
            p if p >= 25.0 => "Below the middle",
            _ => "Among the lowest quarter",
        }
    }
}

/// `None` when age or sex is not given, or the age is outside of 20 to 79.
pub fn standing(athlete: &Athlete, value: f64) -> Option<Standing> {
    let table = match athlete.male {
        1.0 => MEN,
        0.0 => WOMEN,
        _ => return None,
    };
    let age = athlete.age.filter(|a| (20.0..80.0).contains(a))?;
    let row = table[(age / 10.0) as usize - 2];
    let i = row.partition_point(|v| *v <= value);
    let percent = match i {
        0 => PERCENTS[0],
        7 => PERCENTS[6],
        _ => {
            let part = (value - row[i - 1]) / (row[i] - row[i - 1]);
            PERCENTS[i - 1] + part * (PERCENTS[i] - PERCENTS[i - 1])
        }
    };
    Some(Standing { percent, middle: row[3], from_age: (age / 10.0) as u32 * 10 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{day, steady};
    use paceborne_core::geo::Pos;

    fn athlete() -> Athlete {
        Athlete { age: Some(40.0), male: 1.0, rest_heart: Some(50.0), max_heart: Some(180.0), ..Athlete::default() }
    }

    fn run(seconds: u32, speed: f64, heart: u8) -> Vec<Point> {
        let mut points = steady(seconds, speed, Some(heart));
        points.iter_mut().for_each(|p| p.pos = Some(Pos::new(-48.9, -12.3)));
        points
    }

    #[test]
    fn a_steady_run_gives_an_estimate() {
        // 180 m a minute cost 39.5, at 70 % of the reserve.
        let e = estimate(&athlete(), Sport::Run, &run(2400, 3.0, 141)).unwrap();
        assert!((e.value - (36.0 / 0.7 + 3.5)).abs() < 0.2, "{}", e.value);
        assert!(e.minutes >= 30.0);
    }

    #[test]
    fn says_nothing_when_it_cannot_know() {
        let a = athlete();
        assert_eq!(estimate(&a, Sport::Run, &run(600, 3.0, 141)), None, "too short");
        assert_eq!(estimate(&a, Sport::Run, &run(2400, 1.5, 141)), None, "walking");
        assert_eq!(estimate(&a, Sport::Run, &run(2400, 3.0, 90)), None, "too easy");
        assert_eq!(estimate(&a, Sport::Treadmill, &run(2400, 3.0, 141)), None);
        assert_eq!(estimate(&a, Sport::Run, &steady(2400, 3.0, Some(141))), None, "no positions");
        assert_eq!(estimate(&Athlete { rest_heart: None, ..a }, Sport::Run, &run(2400, 3.0, 141)), None);
    }

    #[test]
    fn one_run_is_not_enough() {
        let e = |v| Estimate { value: v, minutes: 20.0 };
        let runs = [(day("2026-05-01"), e(45.0)), (day("2026-05-08"), e(47.0)), (day("2026-01-01"), e(30.0))];
        assert_eq!(current(&runs, day("2026-05-10")), Some(46.0));
        assert_eq!(current(&runs[..1], day("2026-05-10")), None);
    }

    #[test]
    fn stands_among_others() {
        let a = athlete();
        let s = standing(&a, 45.0).unwrap();
        assert_eq!((s.percent, s.middle, s.from_age, s.band()), (75.0, 37.8, 40, "Among the highest quarter"));
        assert_eq!(standing(&a, 99.0).unwrap().percent, 95.0);
        assert_eq!(standing(&a, 9.0).unwrap().percent, 5.0);
        assert_eq!(standing(&Athlete { male: 0.5, ..a }, 45.0), None);
        assert_eq!(standing(&Athlete { age: Some(85.0), ..a }, 45.0), None);
        for row in MEN.iter().chain(&WOMEN) {
            assert!(row.windows(2).all(|w| w[0] < w[1]));
        }
    }
}
