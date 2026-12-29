// SPDX-License-Identifier: Apache-2.0
//! Places that nobody else is to find out. What lies within a zone is taken out of a track before
//! it is shared, and nothing that is left says how much there was.
//!
//! A circle around a home gives the home away: many tracks that all end on the same circle have it
//! in their middle. So the middle of a zone is shifted once by a random way and stays there.

use paceborne_core::{
    geo::{Bounds, Pos},
    track::Point,
};
use paceborne_map::tile::between;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher as _, Hasher as _, RandomState};

/// Stored on this device only. It is as secret as the place itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub place: Pos,
    /// What the user chose: everything within this many metres of the place is hidden.
    pub radius: f64,
    /// The circle that is cut. It holds the chosen one whole.
    middle: Pos,
    wide: f64,
}

pub const SMALLEST: f64 = 100.0;
pub const LARGEST: f64 = 3000.0;

/// A number from 0 to 1 that nobody can foresee: the standard library seeds its hash maps from the
/// system's source of chance.
fn chance() -> f64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u8(0);
    (hasher.finish() >> 11) as f64 / (1u64 << 53) as f64
}

impl Zone {
    pub fn new(place: Pos, radius: f64) -> Zone {
        Zone::with(place, radius, chance(), chance())
    }

    fn with(place: Pos, radius: f64, turn: f64, far: f64) -> Zone {
        let radius = radius.clamp(SMALLEST, LARGEST);
        // Between a quarter and three quarters of the radius away, evenly over the ring.
        let shift = radius * (0.0625 + far * 0.5).sqrt();
        Zone { place, radius, middle: place.moved(turn * 360.0, shift), wide: radius + shift }
    }

    pub fn hides(&self, pos: Pos) -> bool {
        self.middle.distance(pos) < self.wide
    }

    /// True when the straight way between two positions leads through the zone.
    fn crossed(&self, a: Pos, b: Pos) -> bool {
        let steps = (a.distance(b) / 20.0).ceil().clamp(1.0, 2000.0) as u32;
        (0..=steps).any(|i| self.hides(between(a, b, f64::from(i) / f64::from(steps))))
    }

    pub fn bounds(&self) -> Bounds {
        let (n, e) = (self.middle.moved(0.0, self.wide), self.middle.moved(90.0, self.wide));
        let (s, w) = (self.middle.moved(180.0, self.wide), self.middle.moved(270.0, self.wide));
        Bounds { south: s.lat, west: w.lon, north: n.lat, east: e.lon }
    }
}

/// The track without what the zones hide. Points without a position are taken out next to a hidden
/// stretch as well. Time and distance start at 0 at the first point that is left and do not count
/// the hidden parts, because the missing metres would tell how far away the place is.
///
/// Totals, laps and the start time have to be made new from the result: `track::summarize` does
/// that. A track without anything to hide comes back as it is.
pub fn cut(points: &[Point], zones: &[Zone]) -> Vec<Point> {
    keep(points, zones, false)
}

/// The same with the time of the recording. Only for somebody who watches while it happens and
/// knows the hour anyway; the distance still says nothing about the hidden part.
pub fn cut_live(points: &[Point], zones: &[Zone]) -> Vec<Point> {
    keep(points, zones, true)
}

fn keep(points: &[Point], zones: &[Zone], timed: bool) -> Vec<Point> {
    let hidden = |p: Pos| zones.iter().any(|z| z.hides(p));
    // A point without a position shares the fate of the ones before and after it.
    let mut near = vec![false; points.len()];
    let mut last = false;
    for (i, p) in points.iter().enumerate() {
        last = p.pos.map_or(last, hidden);
        near[i] = last;
    }
    last = false;
    for (i, p) in points.iter().enumerate().rev() {
        last = p.pos.map_or(last, hidden);
        near[i] |= last;
    }
    if !near.contains(&true) && !points.windows(2).any(|w| jumps_through(&w[0], &w[1], zones)) {
        return points.to_vec();
    }
    let mut out: Vec<Point> = Vec::new();
    let (mut t, mut dist) = (0u32, 0.0f64);
    let mut before: Option<&Point> = None;
    for (p, gone) in points.iter().zip(near) {
        if gone {
            before = None;
            continue;
        }
        let mut moving = p.moving;
        match before {
            Some(b) if !jumps_through(b, p, zones) => {
                t += p.t.saturating_sub(b.t);
                dist += (p.dist - b.dist).max(0.0);
            }
            // The next piece follows after one second, as after a pause: nothing draws a line
            // between the two.
            _ if !out.is_empty() => (t, moving) = (t + 1000, false),
            _ => {}
        }
        out.push(Point { t: if timed { p.t } else { t }, dist, moving, ..*p });
        before = Some(p);
    }
    out
}

fn jumps_through(a: &Point, b: &Point, zones: &[Zone]) -> bool {
    match (a.pos, b.pos) {
        (Some(a), Some(b)) => a.distance(b) > 20.0 && zones.iter().any(|z| z.crossed(a, b)),
        _ => false,
    }
}

/// The same for a line, such as a route or a segment: the pieces that may be seen.
pub fn cut_line(line: &[Pos], zones: &[Zone]) -> Vec<Vec<Pos>> {
    let mut out: Vec<Vec<Pos>> = vec![vec![]];
    let mut last: Option<Pos> = None;
    for &p in line {
        let gone = zones.iter().any(|z| z.hides(p));
        if gone || last.is_some_and(|l| zones.iter().any(|z| z.crossed(l, p))) {
            out.push(vec![]);
        }
        if !gone {
            if let Some(part) = out.last_mut() {
                part.push(p);
            }
        }
        last = (!gone).then_some(p);
    }
    out.retain(|p| p.len() > 1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Pos = Pos { lat: -48.9, lon: -12.3 };

    /// From home 2 km in a direction and back, 3 m a second.
    fn run(bearing: f64) -> Vec<Point> {
        (0..1334u32)
            .map(|i| {
                let d = f64::from(i) * 3.0;
                let far = 2000.0 - (2000.0 - d).abs();
                Point { t: i * 1000, dist: d, pos: Some(HOME.moved(bearing, far)), moving: true, ..Point::default() }
            })
            .collect()
    }

    #[test]
    fn hides_all_of_the_chosen_circle() {
        for i in 0..40 {
            let z = Zone::with(HOME, 300.0, f64::from(i) / 40.0, f64::from(i % 7) / 7.0);
            for b in 0..36 {
                assert!(z.hides(HOME.moved(f64::from(b) * 10.0, 299.0)));
            }
            let shift = z.middle.distance(HOME);
            assert!((74.0..226.0).contains(&shift), "{shift}");
        }
        let (a, b) = (Zone::new(HOME, 300.0), Zone::new(HOME, 300.0));
        assert_ne!(a.middle, b.middle, "each zone has its own chance");
        assert_eq!(Zone::new(HOME, 5.0).radius, SMALLEST);
        let bounds = a.bounds();
        assert!(bounds.contains(HOME.moved(45.0, 299.0)) && bounds.contains(a.middle));
    }

    #[test]
    fn the_rest_does_not_tell_where_home_is() {
        let z = Zone::with(HOME, 300.0, 0.3, 0.5);
        let zones = [z];
        let mut far = Vec::new();
        for b in 0..12 {
            let left = cut(&run(f64::from(b) * 30.0), &zones);
            assert!(left.iter().all(|p| !z.hides(p.pos.unwrap())));
            assert_eq!((left[0].t, left[0].dist), (0, 0.0));
            assert!(left.windows(2).all(|w| w[0].t < w[1].t && w[1].dist - w[0].dist < 3.01));
            far.push(left[0].pos.unwrap().distance(HOME));
        }
        // Seen from home the ends lie at very different distances.
        let (low, high) = far.iter().fold((f64::MAX, 0.0f64), |a, f| (a.0.min(*f), a.1.max(*f)));
        assert!(low >= 299.0 && high - low > 200.0, "{low} {high}");
    }

    #[test]
    fn a_pass_in_the_middle_leaves_no_trace() {
        let z = Zone::with(HOME, 200.0, 0.1, 0.4);
        let start = HOME.moved(270.0, 1500.0);
        let mut points: Vec<Point> = (0..1000u32)
            .map(|i| Point {
                t: i * 1000,
                dist: f64::from(i) * 3.0,
                pos: Some(start.moved(90.0, f64::from(i) * 3.0)),
                moving: true,
                ..Point::default()
            })
            .collect();
        // The satellites were lost within the zone, and heart rate went on.
        for p in &mut points[480..520] {
            p.pos = None;
        }
        let left = cut(&points, &[z]);
        assert!(left.len() < 880 && left.iter().all(|p| p.pos.is_some()));
        let gap = left.windows(2).find(|w| w[0].pos.unwrap().distance(w[1].pos.unwrap()) > 50.0).unwrap();
        assert_eq!((gap[1].t - gap[0].t, gap[1].dist - gap[0].dist), (1000, 0.0));
        assert_eq!(left.iter().filter(|p| !p.moving).count(), 1);
        assert!(!gap[1].moving);
        // Two positions far apart with the zone between them.
        let ends = [points[0], points[999]];
        assert_eq!(cut(&ends, &[z])[1].dist, 0.0);
        // Nothing to hide: nothing changes.
        assert_eq!(cut(&points, &[Zone::with(HOME.moved(0.0, 9000.0), 200.0, 0.1, 0.4)]), points);
        assert!(cut(&run(0.0)[..50], &[z]).is_empty());
    }

    #[test]
    fn lines_are_cut_as_well() {
        let z = Zone::with(HOME, 200.0, 0.9, 0.4);
        let line =
            [HOME.moved(270.0, 900.0), HOME.moved(270.0, 700.0), HOME.moved(90.0, 700.0), HOME.moved(90.0, 900.0)];
        let parts = cut_line(&line, &[z]);
        assert_eq!(parts, [line[..2].to_vec(), line[2..].to_vec()]);
        assert_eq!(cut_line(&line, &[]), [line.to_vec()]);
    }
}
