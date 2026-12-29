// SPDX-License-Identifier: Apache-2.0
//! Finds outings on the same course: same start, same end, same direction, same shape.

use crate::line;
use chrono::NaiveDate;
use paceborne_core::{geo::Pos, track::Point};
use serde::{Deserialize, Serialize};

const STOPS: usize = 48;

/// A course in few numbers. It is stored with the activity, so points are not read again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub meters: f64,
    /// Places at even distances, in the direction of travel.
    pub places: Vec<Pos>,
}

/// `None` for an activity that is shorter than 400 m or lacks positions.
pub fn shape(points: &[Point]) -> Option<Shape> {
    let placed: Vec<(f64, Pos)> = points.iter().filter_map(|p| Some((p.dist, p.pos?))).collect();
    let (first, last) = (placed.first()?, placed.last()?);
    let meters = last.0 - first.0;
    if meters < 400.0 || meters < points.last()?.dist * 0.8 {
        return None;
    }
    let mut i = 0;
    let places = (0..STOPS)
        .map(|n| {
            let want = first.0 + meters * n as f64 / (STOPS - 1) as f64;
            while i + 2 < placed.len() && placed[i + 1].0 < want {
                i += 1;
            }
            let (a, b) = (placed[i], placed[(i + 1).min(placed.len() - 1)]);
            let part = if b.0 > a.0 { ((want - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
            Pos::new(a.1.lat + (b.1.lat - a.1.lat) * part, a.1.lon + (b.1.lon - a.1.lon) * part)
        })
        .collect();
    Some(Shape { meters, places })
}

/// Metres that the two courses are apart on average, or nothing when they are different ones.
pub fn apart(a: &Shape, b: &Shape) -> Option<f64> {
    if (a.meters - b.meters).abs() > a.meters.max(b.meters) * 0.06 || a.places.len() != b.places.len() {
        return None;
    }
    let near = 80.0 + a.meters.min(20_000.0) * 0.005;
    let far = |i: usize| a.places[i].distance(b.places[i]);
    let last = a.places.len().checked_sub(1)?;
    if far(0) > near || far(last) > near || far(last / 2) > near * 2.0 {
        return None;
    }
    let ways: Vec<f64> = (0..=last).map(far).collect();
    let mean = ways.iter().sum::<f64>() / ways.len() as f64;
    let wide = ways.iter().filter(|w| **w > near * 1.5).count();
    (mean <= near && wide * 10 <= ways.len()).then_some(mean)
}

/// Puts the numbers of the shapes into groups of two and more, the largest first. The first
/// outing of a group stands for it.
pub fn groups(shapes: &[Option<Shape>]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        let Some(shape) = shape else { continue };
        let fits = |g: &Vec<usize>| shapes[g[0]].as_ref().is_some_and(|s| apart(s, shape).is_some());
        match out.iter_mut().find(|g| fits(g)) {
            Some(group) => group.push(i),
            None => out.push(vec![i]),
        }
    }
    out.retain(|g| g.len() > 1);
    out.sort_by_key(|g| std::cmp::Reverse(g.len()));
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// How much the value changes in 30 days, by a straight line through all.
    pub per_month: f64,
    /// 0 to 1: how much of the ups and downs the line explains. Below about 0.2 there is no trend.
    pub fit: f64,
}

/// The trend of values over days, such as the speed on one course.
pub fn trend(values: &[(NaiveDate, f64)]) -> Option<Change> {
    let first = values.iter().map(|v| v.0).min()?;
    let points: Vec<(f64, f64)> = values.iter().map(|(d, v)| ((*d - first).num_days() as f64, *v)).collect();
    if points.len() < 3 {
        return None;
    }
    line(&points).map(|(slope, _, fit)| Change { per_month: slope * 30.0, fit })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::day;

    fn way(corners: &[(f64, f64)], speed: f64, off: f64) -> Vec<Point> {
        let home = Pos::new(-48.9, -12.3);
        let mut out: Vec<Point> = Vec::new();
        for (bearing, meters) in corners {
            let (start, from) = out.last().map_or((home.moved(20.0, off), 0.0), |p| (p.pos.unwrap(), p.dist));
            let steps = (meters / speed) as u32;
            for i in 1..=steps {
                let d = f64::from(i) * speed;
                let t = out.len() as u32 * 1000;
                out.push(Point {
                    t,
                    pos: Some(start.moved(*bearing, d)),
                    dist: from + d,
                    moving: true,
                    ..Point::default()
                });
            }
        }
        out
    }

    const LOOP: &[(f64, f64)] = &[(0.0, 1000.0), (90.0, 800.0), (180.0, 1000.0), (270.0, 800.0)];
    const BACK: &[(f64, f64)] = &[(90.0, 800.0), (0.0, 1000.0), (270.0, 800.0), (180.0, 1000.0)];

    #[test]
    fn knows_a_course_again() {
        let one = shape(&way(LOOP, 3.0, 0.0)).unwrap();
        let two = shape(&way(LOOP, 2.4, 15.0)).unwrap();
        assert!(apart(&one, &two).unwrap() < 25.0);
        assert_eq!(apart(&one, &shape(&way(BACK, 3.0, 0.0)).unwrap()), None, "the other way round");
        assert_eq!(apart(&one, &shape(&way(LOOP, 3.0, 400.0)).unwrap()), None, "other start");
        assert_eq!(apart(&one, &shape(&way(&LOOP[..3], 3.0, 0.0)).unwrap()), None, "shorter");
        assert_eq!(shape(&way(&[(0.0, 200.0)], 3.0, 0.0)), None);
        assert_eq!(shape(&[]), None);
    }

    #[test]
    fn groups_outings() {
        let shapes: Vec<_> = [LOOP, BACK, LOOP, &[(45.0, 2000.0)], LOOP, BACK]
            .iter()
            .enumerate()
            .map(|(i, c)| shape(&way(c, 3.0, i as f64 * 4.0)))
            .chain([None])
            .collect();
        assert_eq!(groups(&shapes), [vec![0, 2, 4], vec![1, 5]]);
    }

    #[test]
    fn a_trend_needs_three() {
        let values = [(day("2026-01-01"), 3.0), (day("2026-01-31"), 3.1), (day("2026-03-02"), 3.2)];
        let c = trend(&values).unwrap();
        assert!((c.per_month - 0.1).abs() < 1e-6 && c.fit > 0.99);
        assert_eq!(trend(&values[..2]), None);
    }
}
