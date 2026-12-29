// SPDX-License-Identifier: Apache-2.0
//! The pace on the flat that costs as much as the pace on a slope.

use crate::step_s;
use paceborne_core::{sport::Sport, track::Point};
use serde::{Deserialize, Serialize};

/// Joules for one kilogram and metre of running on a slope (Minetti et al. 2002). The slope is
/// height over distance; it was measured from -0.45 to 0.45.
pub fn run_cost(slope: f64) -> f64 {
    let i = slope.clamp(-0.45, 0.45);
    155.4 * i.powi(5) - 30.4 * i.powi(4) - 43.3 * i.powi(3) + 46.3 * i.powi(2) + 19.5 * i + 3.6
}

/// The same for walking.
pub fn walk_cost(slope: f64) -> f64 {
    let i = slope.clamp(-0.45, 0.45);
    280.5 * i.powi(5) - 58.7 * i.powi(4) - 76.8 * i.powi(3) + 51.9 * i.powi(2) + 19.6 * i + 2.5
}

/// How much more a metre costs than on the flat.
pub fn factor(sport: Sport, slope: f64) -> f64 {
    if sport.is_walk() {
        walk_cost(slope) / walk_cost(0.0)
    } else {
        run_cost(slope) / run_cost(0.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Adjusted {
    /// For every point: metres on the flat that would have cost the same, since the start.
    pub dist: Vec<f64>,
    /// Metres per second over all time in motion.
    pub speed: f64,
}

/// Slopes are taken over this many metres, because heights from satellites waver.
const SPAN: f64 = 60.0;

/// `None` without heights, and for sports where it makes no sense.
pub fn adjust(sport: Sport, points: &[Point]) -> Option<Adjusted> {
    let known = points.iter().filter(|p| p.alt.is_some()).count();
    if !(sport.is_run() || sport.is_walk()) || known * 2 < points.len() || points.len() < 2 {
        return None;
    }
    let slopes = slopes(points);
    let mut dist = vec![0.0; points.len()];
    let mut seconds = 0.0;
    for i in 1..points.len() {
        let way = (points[i].dist - points[i - 1].dist).max(0.0);
        dist[i] = dist[i - 1] + way * factor(sport, slopes[i]);
        seconds += step_s(&points[i - 1], &points[i]);
    }
    (seconds > 0.0).then(|| Adjusted { speed: dist[points.len() - 1] / seconds, dist })
}

/// Height over distance around every point.
pub fn slopes(points: &[Point]) -> Vec<f64> {
    let mut last = points.iter().find_map(|p| p.alt).unwrap_or(0.0);
    let heights: Vec<f64> = points
        .iter()
        .map(|p| {
            last = p.alt.unwrap_or(last);
            f64::from(last)
        })
        .collect();
    let (mut from, mut to) = (0, 0);
    let mut out = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        while from + 1 < i && points[i].dist - points[from + 1].dist >= SPAN / 2.0 {
            from += 1;
        }
        to = to.max(i);
        while to + 1 < points.len() && points[to].dist - points[i].dist < SPAN / 2.0 {
            to += 1;
        }
        let way = points[to].dist - points[from].dist;
        out.push(if way >= SPAN / 3.0 { (heights[to] - heights[from]) / way } else { 0.0 });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::steady;

    #[test]
    fn costs_match_the_paper() {
        // Table and abstract of the paper: 18.93 at +0.45 and the least near -0.2.
        assert!((run_cost(0.45) - 18.93).abs() < 1.0, "{}", run_cost(0.45));
        assert!((walk_cost(0.45) - 17.33).abs() < 1.0, "{}", walk_cost(0.45));
        let least = (-45..=45).map(|i| f64::from(i) / 100.0).min_by(|a, b| run_cost(*a).total_cmp(&run_cost(*b)));
        assert!((-0.23..=-0.15).contains(&least.unwrap()), "{least:?}");
        assert!((factor(Sport::Run, 0.1) - 1.66).abs() < 0.03);
    }

    fn hill(slope: f64) -> Vec<Point> {
        let mut points = steady(1200, 3.0, None);
        points.iter_mut().for_each(|p| p.alt = Some((p.dist * slope) as f32));
        points
    }

    #[test]
    fn uphill_is_worth_more() {
        assert!((adjust(Sport::Run, &hill(0.0)).unwrap().speed - 3.0).abs() < 1e-6);
        let up = adjust(Sport::Run, &hill(0.05)).unwrap();
        assert!((up.speed - 3.0 * factor(Sport::Run, 0.05)).abs() < 0.02, "{}", up.speed);
        assert!(adjust(Sport::Run, &hill(-0.05)).unwrap().speed < 3.0);
        assert!(up.dist.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(adjust(Sport::Ride, &hill(0.05)), None);
        assert_eq!(adjust(Sport::Run, &[]), None);
    }

    #[test]
    fn wavering_heights_change_little() {
        let mut points = hill(0.0);
        points.iter_mut().enumerate().for_each(|(i, p)| p.alt = Some(20.0 + (i % 3) as f32));
        let speed = adjust(Sport::Run, &points).unwrap().speed;
        assert!((speed - 3.0).abs() < 0.12, "{speed}");
    }
}
