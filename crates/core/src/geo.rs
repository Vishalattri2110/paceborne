// SPDX-License-Identifier: Apache-2.0
use serde::{Deserialize, Serialize};

pub const EARTH: f64 = 6_371_008.8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pos {
    pub lat: f64,
    pub lon: f64,
}

impl Pos {
    pub fn new(lat: f64, lon: f64) -> Pos {
        Pos { lat, lon }
    }

    pub fn is_valid(self) -> bool {
        self.lat.abs() <= 90.0 && self.lon.abs() <= 180.0 && !(self.lat == 0.0 && self.lon == 0.0)
    }

    /// Metres along the surface.
    pub fn distance(self, to: Pos) -> f64 {
        let (a, b) = (self.lat.to_radians(), to.lat.to_radians());
        let (dlat, dlon) = (b - a, (to.lon - self.lon).to_radians());
        let h = (dlat / 2.0).sin().powi(2) + a.cos() * b.cos() * (dlon / 2.0).sin().powi(2);
        2.0 * EARTH * h.sqrt().min(1.0).asin()
    }

    /// Degrees clockwise from north.
    pub fn bearing(self, to: Pos) -> f64 {
        let (a, b, d) = (self.lat.to_radians(), to.lat.to_radians(), (to.lon - self.lon).to_radians());
        let y = d.sin() * b.cos();
        let x = a.cos() * b.sin() - a.sin() * b.cos() * d.cos();
        y.atan2(x).to_degrees().rem_euclid(360.0)
    }

    /// The position `meters` away in the direction `bearing`.
    pub fn moved(self, bearing: f64, meters: f64) -> Pos {
        let (lat, lon, b, d) = (self.lat.to_radians(), self.lon.to_radians(), bearing.to_radians(), meters / EARTH);
        let to = (lat.sin() * d.cos() + lat.cos() * d.sin() * b.cos()).asin();
        let east = (b.sin() * d.sin() * lat.cos()).atan2(d.cos() - lat.sin() * to.sin());
        Pos { lat: to.to_degrees(), lon: ((lon + east).to_degrees() + 540.0).rem_euclid(360.0) - 180.0 }
    }

    /// Metres east and north of `origin`. Good for a few hundred kilometres.
    pub fn flat(self, origin: Pos) -> (f64, f64) {
        let east = (self.lon - origin.lon).to_radians() * EARTH * origin.lat.to_radians().cos();
        (east, (self.lat - origin.lat).to_radians() * EARTH)
    }

    pub fn from_flat(origin: Pos, (east, north): (f64, f64)) -> Pos {
        Pos {
            lat: origin.lat + (north / EARTH).to_degrees(),
            lon: origin.lon + (east / (EARTH * origin.lat.to_radians().cos())).to_degrees(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

impl Bounds {
    pub fn of(points: impl IntoIterator<Item = Pos>) -> Option<Bounds> {
        points.into_iter().fold(None, |b: Option<Bounds>, p| {
            Some(match b {
                None => Bounds { south: p.lat, west: p.lon, north: p.lat, east: p.lon },
                Some(b) => Bounds {
                    south: b.south.min(p.lat),
                    west: b.west.min(p.lon),
                    north: b.north.max(p.lat),
                    east: b.east.max(p.lon),
                },
            })
        })
    }

    pub fn center(self) -> Pos {
        Pos { lat: (self.south + self.north) / 2.0, lon: (self.west + self.east) / 2.0 }
    }

    pub fn contains(self, p: Pos) -> bool {
        (self.south..=self.north).contains(&p.lat) && (self.west..=self.east).contains(&p.lon)
    }
}

/// Leaves out points that lie within `meters` of the line without them (Douglas and Peucker).
/// Returns the places of the points that stay.
pub fn simplify(points: &[Pos], meters: f64) -> Vec<usize> {
    if points.len() < 3 {
        return (0..points.len()).collect();
    }
    let origin = points[0];
    let flat: Vec<(f64, f64)> = points.iter().map(|p| p.flat(origin)).collect();
    let mut keep = vec![false; points.len()];
    (keep[0], keep[points.len() - 1]) = (true, true);
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((from, to)) = stack.pop() {
        let far = (from + 1..to)
            .map(|i| (i, off_line(flat[i], flat[from], flat[to])))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d > meters);
        if let Some((i, _)) = far {
            keep[i] = true;
            stack.extend([(from, i), (i, to)]);
        }
    }
    keep.iter().enumerate().filter_map(|(i, k)| k.then_some(i)).collect()
}

/// The distance of `p` from the line between `a` and `b`, all in metres.
pub fn off_line(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Height in metres for an air pressure in hPa, from the standard atmosphere (ISO 2533).
pub fn height_from_pressure(hpa: f64) -> f64 {
    44_330.77 * (1.0 - (hpa / 1013.25).powf(0.190_263))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_and_directions() {
        // One degree of latitude.
        let (a, b) = (Pos::new(50.0, 8.0), Pos::new(51.0, 8.0));
        assert!((a.distance(b) - 111_195.0).abs() < 5.0);
        assert!(a.bearing(b).abs() < 1e-9);
        for bearing in [0.0, 77.0, 180.0, 299.0] {
            let c = a.moved(bearing, 1234.0);
            assert!((a.distance(c) - 1234.0).abs() < 0.01);
            assert!((a.bearing(c) - bearing).abs() < 0.01);
            let back = Pos::from_flat(a, c.flat(a));
            assert!(back.distance(c) < 0.01);
        }
    }

    #[test]
    fn simplifies_a_straight_line_to_its_ends() {
        let start = Pos::new(52.0, 5.0);
        let mut line: Vec<Pos> = (0..100).map(|i| start.moved(90.0, f64::from(i) * 5.0)).collect();
        assert_eq!(simplify(&line, 2.0), [0, 99]);
        line[50] = line[50].moved(0.0, 30.0);
        assert!(simplify(&line, 2.0).contains(&50));
    }

    #[test]
    fn pressure_gives_height() {
        assert!(height_from_pressure(1013.25).abs() < 0.01);
        assert!((height_from_pressure(898.75) - 1000.0).abs() < 1.0);
        // Near the sea a metre is about 0.12 hPa.
        assert!((height_from_pressure(1013.13) - 1.0).abs() < 0.02);
    }
}
