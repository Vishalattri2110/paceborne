// SPDX-License-Identifier: Apache-2.0
//! Heart rates at rest beyond limits that somebody set. It looks at values that have arrived, often
//! long after they were measured, so it is no alarm and says nothing about the reason.

use crate::{stats::median, stress::quiet, Reading, Sleep};
use serde::Serialize;

const MIN: i64 = 60_000;
/// Shorter ones are mostly a wrong reading or a flight of stairs.
const LEAST: i64 = 10 * MIN;
const READINGS: usize = 3;
/// Trackers send a value every minute to every ten minutes.
const GAP: i64 = 11 * MIN;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Beyond {
    pub high: bool,
    pub from_ms: i64,
    pub to_ms: i64,
    /// The middle value of that time.
    pub bpm: f64,
}

impl Beyond {
    pub fn minutes(&self) -> i64 {
        (self.to_ms - self.from_ms) / MIN
    }
}

/// The times awake and at rest with a heart rate above `high` or below `low`, the oldest first.
/// `readings` are heart rates and steps, `busy` are the exercises.
pub fn beyond(
    readings: &[Reading],
    sleeps: &[Sleep],
    busy: &[(i64, i64)],
    low: Option<f64>,
    high: Option<f64>,
) -> Vec<Beyond> {
    let side = |v: f64| match (low, high) {
        (_, Some(h)) if v > h => Some(true),
        (Some(l), _) if v < l => Some(false),
        _ => None,
    };
    let mut out = Vec::new();
    let mut run: Vec<(i64, f64)> = Vec::new();
    let mut end = |run: &mut Vec<(i64, f64)>| {
        if let (Some(a), Some(b), Some(bpm)) = (run.first(), run.last(), median(&values(run))) {
            if run.len() >= READINGS && b.0 - a.0 >= LEAST {
                out.extend(side(bpm).map(|high| Beyond { high, from_ms: a.0, to_ms: b.0, bpm }));
            }
        }
        run.clear();
    };
    for (ms, v) in quiet(readings, sleeps, busy) {
        let goes_on = run.last().is_some_and(|l| ms - l.0 <= GAP && side(l.1) == side(v));
        if !goes_on {
            end(&mut run);
        }
        if side(v).is_some() {
            run.push((ms, v));
        }
    }
    end(&mut run);
    out
}

fn values(run: &[(i64, f64)]) -> Vec<f64> {
    run.iter().map(|r| r.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    fn reading(kind: Kind, minute: i64, value: f64) -> Reading {
        Reading {
            kind,
            start_ms: minute * MIN,
            end_ms: (minute + 1) * MIN,
            value,
            value2: None,
            source: "test".into(),
            origin: "band".into(),
            device: String::new(),
            record: format!("{}{minute}", kind.key()),
        }
    }

    #[test]
    fn only_long_ones_at_rest_count() {
        let mut all: Vec<Reading> = (0..600)
            .step_by(5)
            .map(|m| {
                let v = match m {
                    100..=120 | 300..=330 => 124.0,
                    200 => 150.0,
                    400..=425 => 41.0,
                    _ => 70.0,
                };
                reading(Kind::Heart, m, v)
            })
            .collect();
        // A walk explains the second one.
        all.extend((290..330).map(|m| reading(Kind::Steps, m, 90.0)));
        let found = beyond(&all, &[], &[], Some(45.0), Some(110.0));
        let short: Vec<_> = found.iter().map(|b| (b.high, b.from_ms / MIN, b.minutes(), b.bpm)).collect();
        assert_eq!(short, [(true, 100, 20, 124.0), (false, 400, 25, 41.0)]);
        assert!(beyond(&all, &[], &[(90 * MIN, 130 * MIN)], None, Some(110.0)).is_empty());
        assert!(beyond(&all, &[], &[], None, None).is_empty());
    }

    #[test]
    fn a_hole_in_the_values_is_no_long_time() {
        let all = [0, 5, 60, 65].map(|m| reading(Kind::Heart, m, 130.0));
        assert!(beyond(&all, &[], &[], None, Some(110.0)).is_empty());
    }
}
