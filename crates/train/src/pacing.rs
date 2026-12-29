// SPDX-License-Identifier: Apache-2.0
//! A plan for a race: the time for every kilometre, so that the effort stays even over the hills.

use crate::grade::factor;
use paceborne_core::Sport;

/// One kilometre or mile, or the rest of it at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Part {
    pub meters: f64,
    pub seconds: f64,
    /// Since the start.
    pub at: f64,
    /// Metres higher at the end than at the beginning.
    pub rise: f64,
}

/// Metres between the places where the slope is taken.
const STEP: f64 = 25.0;
/// Nobody gets back downhill all that the slope gives: legs have to brake. Our own judgement.
const LEAST: f64 = 0.88;

/// Shares a time out over a way. `way` has metres since the start with the height, `long` is the
/// length of a part. Without heights every part is equally quick.
pub fn even(sport: Sport, way: &[(f64, Option<f64>)], seconds: f64, long: f64) -> Vec<Part> {
    let Some(end) = way.last().map(|w| w.0).filter(|m| *m >= 100.0) else { return Vec::new() };
    if long < STEP || seconds <= 0.0 {
        return Vec::new();
    }
    let known: Vec<(f64, f64)> = way.iter().filter_map(|(m, h)| Some((*m, (*h)?))).collect();
    let height = |at: f64| {
        let n = known.partition_point(|k| k.0 < at);
        match (n.checked_sub(1).and_then(|i| known.get(i)), known.get(n)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0).max(1e-6),
            (Some(a), None) | (None, Some(a)) => a.1,
            _ => 0.0,
        }
    };
    let mut parts: Vec<Part> = Vec::new();
    let mut whole = 0.0;
    let mut at = 0.0;
    while at < end - 1e-6 {
        let to_mark = long - at % long;
        let step = STEP.min(end - at).min(if to_mark < 1e-6 { long } else { to_mark });
        // Over a longer piece, because heights waver.
        let (low, high) = ((at - 2.0 * STEP).max(0.0), (at + 3.0 * STEP).min(end));
        let slope = (height(high) - height(low)) / (high - low).max(1.0);
        let cost = step * factor(sport, slope).max(LEAST);
        let n = ((at + 1e-6) / long) as usize;
        if parts.len() <= n {
            parts.push(Part::default());
        }
        let part = &mut parts[n];
        part.meters += step;
        part.seconds += cost;
        part.rise += height(at + step) - height(at);
        whole += cost;
        at += step;
    }
    let mut sum = 0.0;
    for part in &mut parts {
        part.seconds *= seconds / whole;
        sum += part.seconds;
        part.at = sum;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_race_is_even() {
        let parts = even(Sport::Run, &[(0.0, Some(5.0)), (10_500.0, Some(5.0))], 3150.0, 1000.0);
        assert_eq!(parts.len(), 11);
        assert!(parts[..10].iter().all(|p| (p.seconds - 300.0).abs() < 0.01 && (p.meters - 1000.0).abs() < 0.01));
        assert!((parts[10].meters - 500.0).abs() < 0.01 && (parts[10].at - 3150.0).abs() < 0.01);
        // Without heights it is the same.
        assert_eq!(even(Sport::Run, &[(0.0, None), (10_500.0, None)], 3150.0, 1000.0), parts);
    }

    #[test]
    fn hills_take_longer_and_give_only_some_of_it_back() {
        let way = [(0.0, Some(0.0)), (1000.0, Some(50.0)), (2000.0, Some(0.0)), (3000.0, Some(0.0))];
        let parts = even(Sport::Run, &way, 900.0, 1000.0);
        let [up, down, flat] = parts[..] else { panic!("{parts:?}") };
        assert!(up.seconds > flat.seconds * 1.2 && down.seconds < flat.seconds, "{parts:?}");
        assert!(up.seconds + down.seconds > 2.0 * flat.seconds);
        assert!((flat.at - 900.0).abs() < 0.01 && (up.rise - 50.0).abs() < 0.01 && (down.rise + 50.0).abs() < 0.01);
    }

    #[test]
    fn nonsense_gives_nothing() {
        assert!(even(Sport::Run, &[], 900.0, 1000.0).is_empty());
        assert!(even(Sport::Run, &[(0.0, None), (50.0, None)], 900.0, 1000.0).is_empty());
        assert!(even(Sport::Run, &[(0.0, None), (5000.0, None)], 0.0, 1000.0).is_empty());
        let miles = even(Sport::Walk, &[(0.0, None), (5000.0, None)], 3600.0, 1609.344);
        assert_eq!(miles.len(), 4);
    }
}
