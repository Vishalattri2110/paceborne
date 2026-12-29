// SPDX-License-Identifier: Apache-2.0
//! The readings of some hours as a line that can be drawn.

use crate::Reading;
use std::collections::BTreeMap;

/// Holes of up to this many places are drawn through; a longer one stays a hole.
const BRIDGE: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// The mean of each part of the time.
    pub values: Vec<Option<f64>>,
    pub lowest: Option<(i64, f64)>,
    pub highest: Option<(i64, f64)>,
    pub origin: String,
}

impl Line {
    /// Cuts the time into `parts`. Only the source with the most readings counts, because two devices rarely
    /// agree and a line that jumps between them says nothing.
    pub fn new(readings: &[Reading], from_ms: i64, to_ms: i64, parts: usize) -> Line {
        let within = |r: &&Reading| r.start_ms >= from_ms && r.start_ms < to_ms && r.value.is_finite();
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for r in readings.iter().filter(within) {
            *count.entry(&r.origin).or_default() += 1;
        }
        let Some(origin) = count.into_iter().max_by_key(|c| c.1).map(|c| c.0) else { return Line::default() };
        if parts == 0 || to_ms <= from_ms {
            return Line::default();
        }
        let mut sums = vec![(0.0, 0.0); parts];
        let mut lowest: Option<(i64, f64)> = None;
        let mut highest: Option<(i64, f64)> = None;
        for r in readings.iter().filter(within).filter(|r| r.origin == origin) {
            let i = ((r.start_ms - from_ms) as f64 / (to_ms - from_ms) as f64 * parts as f64) as usize;
            let s = &mut sums[i.min(parts - 1)];
            *s = (s.0 + r.value, s.1 + 1.0);
            if lowest.is_none_or(|l| r.value < l.1) {
                lowest = Some((r.start_ms, r.value));
            }
            if highest.is_none_or(|h| r.value > h.1) {
                highest = Some((r.start_ms, r.value));
            }
        }
        let mut values: Vec<Option<f64>> = sums.iter().map(|s| (s.1 > 0.0).then_some(s.0 / s.1)).collect();
        let known: Vec<usize> = (0..parts).filter(|i| values[*i].is_some()).collect();
        for w in known.windows(2) {
            let (a, b) = (w[0], w[1]);
            if let (Some(x), Some(y)) = (values[a], values[b]) {
                if b - a <= BRIDGE + 1 {
                    for (i, v) in values.iter_mut().enumerate().take(b).skip(a + 1) {
                        *v = Some(x + (y - x) * (i - a) as f64 / (b - a) as f64);
                    }
                }
            }
        }
        Line { values, lowest, highest, origin: origin.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    fn reading(minute: i64, value: f64, origin: &str) -> Reading {
        Reading {
            kind: Kind::Heart,
            start_ms: minute * 60_000,
            end_ms: minute * 60_000,
            value,
            value2: None,
            source: "file".into(),
            origin: origin.into(),
            device: String::new(),
            record: format!("{origin}{minute}"),
        }
    }

    #[test]
    fn short_holes_are_closed_and_long_ones_stay() {
        let mut all = vec![reading(0, 50.0, "a"), reading(20, 60.0, "a"), reading(80, 70.0, "a")];
        all.push(reading(40, 190.0, "b"));
        let line = Line::new(&all, 0, 100 * 60_000, 10);
        assert_eq!(line.values[..3], [Some(50.0), Some(55.0), Some(60.0)]);
        assert_eq!(line.values[3..8], [None; 5]);
        assert_eq!((line.lowest, line.highest), (Some((0, 50.0)), Some((80 * 60_000, 70.0))));
        assert_eq!(line.origin, "a");
    }

    #[test]
    fn nothing_gives_an_empty_line() {
        assert_eq!(Line::new(&[], 0, 1000, 10), Line::default());
        assert_eq!(Line::new(&[reading(5, 60.0, "a")], 0, 0, 10), Line::default());
    }
}
