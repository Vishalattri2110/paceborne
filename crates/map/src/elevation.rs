// SPDX-License-Identifier: Apache-2.0
//! The heights along a line and the climb in it. Heights from a map are an estimate: they are
//! known every 10 to 30 m, and a bridge has the height of the valley below it.

use crate::{maps::Missing, tile::between, Maps};
use paceborne_core::{geo::Pos, track::climb};
use serde::{Deserialize, Serialize};

/// A climb smaller than this in metres is taken for noise of the map.
pub const THRESHOLD: f64 = 2.0;
/// Metres between two heights.
const STEP: f64 = 15.0;
/// Heights are smoothed over about this many metres.
const SPAN: f64 = 60.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Metres from the start and metres above the sea, at even steps.
    pub heights: Vec<(f64, f64)>,
    pub up: f64,
    pub down: f64,
    pub low: f64,
    pub high: f64,
}

/// Makes a profile from single heights. Fails with the first height that is missing.
pub fn profile<E>(line: &[Pos], mut height: impl FnMut(Pos) -> Result<f64, E>) -> Result<Profile, E> {
    let mut dist = vec![0.0];
    for w in line.windows(2) {
        dist.push(dist[dist.len() - 1] + w[0].distance(w[1]));
    }
    let long = dist[dist.len() - 1];
    if line.len() < 2 || long <= 0.0 {
        return Ok(Profile::default());
    }
    // A very long line gets larger steps.
    let count = (long / STEP).ceil().clamp(1.0, 20_000.0) as usize;
    let step = long / count as f64;
    let mut raw = Vec::with_capacity(count + 1);
    let mut i = 1;
    for n in 0..=count {
        let want = step * n as f64;
        while i + 1 < line.len() && dist[i] < want {
            i += 1;
        }
        let gap = dist[i] - dist[i - 1];
        let part = if gap > 0.0 { ((want - dist[i - 1]) / gap).clamp(0.0, 1.0) } else { 0.0 };
        raw.push(height(between(line[i - 1], line[i], part))?);
    }
    Ok(from_heights(&raw, step))
}

/// A profile from heights at even steps in metres.
pub fn from_heights(raw: &[f64], step: f64) -> Profile {
    let smooth = smooth(raw, (SPAN / step / 2.0).round() as usize);
    let (up, down) = climb(smooth.iter().copied(), THRESHOLD).unwrap_or_default();
    Profile {
        up,
        down,
        low: smooth.iter().copied().fold(f64::INFINITY, f64::min),
        high: smooth.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        heights: smooth.into_iter().enumerate().map(|(i, h)| (i as f64 * step, h)).collect(),
    }
}

/// A weighted mean over `r` neighbours on each side, the nearest with the most weight. At the ends
/// fewer neighbours are used on both sides, so that the first and the last height stay.
fn smooth(raw: &[f64], r: usize) -> Vec<f64> {
    (0..raw.len())
        .map(|i| {
            let r = r.min(i).min(raw.len() - 1 - i);
            let (mut sum, mut weight) = (0.0, 0.0);
            for (k, h) in raw[i - r..=i + r].iter().enumerate() {
                let w = (r + 1 - k.abs_diff(r)) as f64;
                sum += h * w;
                weight += w;
            }
            sum / weight
        })
        .collect()
}

impl Profile {
    /// The height at some metres from the start.
    pub fn at(&self, meters: f64) -> Option<f64> {
        let last = self.heights.last()?;
        let i = self.heights.partition_point(|h| h.0 <= meters).clamp(1, self.heights.len().max(2) - 1);
        let (a, b) = (self.heights.get(i - 1)?, self.heights.get(i).unwrap_or(last));
        let part = if b.0 > a.0 { ((meters - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        Some(a.1 + (b.1 - a.1) * part)
    }

    /// The slope there, height over distance, over about 60 m.
    pub fn slope(&self, meters: f64) -> f64 {
        let end = self.heights.last().map_or(0.0, |h| h.0);
        let (a, b) = ((meters - SPAN / 2.0).max(0.0), (meters + SPAN / 2.0).min(end));
        match (self.at(a), self.at(b)) {
            (Some(x), Some(y)) if b - a > 1.0 => (y - x) / (b - a),
            _ => 0.0,
        }
    }

    /// Metres of climb that are still to come after some metres.
    pub fn climb_left(&self, meters: f64) -> f64 {
        climb(self.heights.iter().filter(|h| h.0 >= meters).map(|h| h.1), THRESHOLD).map_or(0.0, |c| c.0)
    }
}

impl Maps {
    /// The profile of a line from terrain tiles that are here or can be fetched.
    pub fn profile(&self, line: &[Pos]) -> Result<Profile, Missing> {
        profile(line, |p| self.height(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Pos = Pos { lat: -48.9, lon: -12.3 };

    fn line(meters: f64) -> Vec<Pos> {
        vec![HOME, HOME.moved(45.0, meters / 2.0), HOME.moved(45.0, meters)]
    }

    #[test]
    fn climbs_a_hill() {
        // Up 100 m and down again, with a rough map.
        let mut n = 0;
        let hill = |p: Pos| {
            n += 1;
            let d = p.distance(HOME);
            Ok::<f64, ()>(100.0 * (d / 4000.0 * std::f64::consts::PI).sin() + f64::from(n % 3) - 1.0)
        };
        let p = profile(&line(4000.0), hill).unwrap();
        assert!((p.up - 100.0).abs() < 4.0 && (p.down - 100.0).abs() < 4.0, "{} {}", p.up, p.down);
        assert!((p.high - 100.0).abs() < 1.0 && (p.at(2000.0).unwrap() - 100.0).abs() < 1.0);
        assert!((p.slope(200.0) - 0.078).abs() < 0.01, "{}", p.slope(200.0));
        assert!((p.climb_left(1000.0) - 29.0).abs() < 5.0 && p.climb_left(2500.0) < 1.0);
        assert!((p.heights.last().unwrap().0 - 4000.0).abs() < 0.5);
    }

    #[test]
    fn flat_and_empty_lines() {
        let mut n = 0;
        let rough = |_| {
            n += 1;
            Ok::<f64, ()>(50.0 + f64::from(n * 7 % 5) * 0.5)
        };
        let p = profile(&line(5000.0), rough).unwrap();
        assert_eq!((p.up, p.down), (0.0, 0.0));
        assert_eq!(profile(&[], |_| Err(())), Ok(Profile::default()));
        assert_eq!(profile(&line(100.0), |_| Err::<f64, _>("gone")), Err("gone"));
        assert_eq!(Profile::default().at(5.0), None);
        assert_eq!(Profile::default().slope(5.0), 0.0);
        let one = profile(&line(8.0), |_| Ok::<f64, ()>(3.0)).unwrap();
        assert_eq!(one.at(4.0), Some(3.0));
    }

    #[test]
    fn comes_from_terrain_tiles() {
        let (_, m) = crate::maps::tests::maps(true);
        let a = Pos::new(47.0, 8.0);
        let p = m.profile(&[a, a.moved(0.0, 5000.0)]).unwrap();
        // The made-up ground rises ten metres in each degree.
        assert!((p.high - p.low - 0.45).abs() < 0.05, "{} {}", p.low, p.high);
    }
}
