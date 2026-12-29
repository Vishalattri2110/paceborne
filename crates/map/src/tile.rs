// SPDX-License-Identifier: Apache-2.0
//! Web Mercator squares. Zoom 0 is the whole world in one tile, and each step halves the side.

use paceborne_core::geo::{Bounds, Pos, EARTH};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, f64::consts::PI};

/// The world is a square up to here.
pub const MAX_LAT: f64 = 85.051_128_779_806_6;
/// The deepest zoom that is ever asked for.
pub const MAX_ZOOM: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// The place in the world square: 0 to 1 from west to east and from north to south.
pub fn world(pos: Pos) -> (f64, f64) {
    let lat = pos.lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    ((pos.lon + 180.0) / 360.0, (1.0 - lat.tan().asinh() / PI) / 2.0)
}

pub fn place((x, y): (f64, f64)) -> Pos {
    Pos { lat: (PI * (1.0 - 2.0 * y)).sinh().atan().to_degrees(), lon: x * 360.0 - 180.0 }
}

/// Metres on the ground along one side of the world square at this latitude.
pub fn world_meters(lat: f64) -> f64 {
    2.0 * PI * EARTH * lat.clamp(-MAX_LAT, MAX_LAT).to_radians().cos()
}

impl Tile {
    pub fn new(z: u8, x: u32, y: u32) -> Option<Tile> {
        (z <= MAX_ZOOM && x < 1 << z && y < 1 << z).then_some(Tile { z, x, y })
    }

    pub fn at(pos: Pos, z: u8) -> Tile {
        let (x, y) = world(pos);
        let side = f64::from(1u32 << z);
        let whole = |v: f64| ((v * side).floor().max(0.0) as u32).min((1 << z) - 1);
        Tile { z, x: whole(x.rem_euclid(1.0)), y: whole(y) }
    }

    /// The tile that holds this one at a lower zoom, or itself.
    pub fn up_to(self, z: u8) -> Tile {
        let up = self.z.saturating_sub(z);
        Tile { z: self.z - up, x: self.x >> up, y: self.y >> up }
    }

    pub fn children(self) -> [Tile; 4] {
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| Tile { z: self.z + 1, x: self.x * 2 + x, y: self.y * 2 + y })
    }

    /// The neighbour, going round the world from east to west. Nothing lies beyond the poles.
    pub fn next(self, dx: i32, dy: i32) -> Option<Tile> {
        let side = 1i64 << self.z;
        let y = i64::from(self.y) + i64::from(dy);
        (0..side).contains(&y).then(|| Tile {
            z: self.z,
            x: (i64::from(self.x) + i64::from(dx)).rem_euclid(side) as u32,
            y: y as u32,
        })
    }

    /// The upper left corner and the side in the world square.
    pub fn square(self) -> (f64, f64, f64) {
        let side = 1.0 / f64::from(1u32 << self.z);
        (f64::from(self.x) * side, f64::from(self.y) * side, side)
    }

    pub fn bounds(self) -> Bounds {
        let (x, y, side) = self.square();
        let (a, b) = (place((x, y + side)), place((x + side, y)));
        Bounds { south: a.lat, west: a.lon, north: b.lat, east: b.lon }
    }

    /// A position from the parts of the tile's side, 0 to 1 from its upper left corner.
    pub fn pos(self, x: f64, y: f64) -> Pos {
        let (left, top, side) = self.square();
        place((left + x * side, top + y * side))
    }

    /// Metres along one side, in its middle.
    pub fn meters(self) -> f64 {
        world_meters(self.pos(0.5, 0.5).lat) / f64::from(1u32 << self.z)
    }
}

/// The first tile, the last row and the number of columns of an area.
fn span(area: Bounds, z: u8) -> (Tile, u32, u32) {
    let from = Tile::at(Pos::new(area.north, area.west), z);
    let to = Tile::at(Pos::new(area.south, area.east), z);
    let side = 1u32 << z;
    // The end of the world in the east is its beginning in the west.
    let last = if area.east >= 180.0 { side - 1 } else { to.x };
    let wide = if area.west > area.east { side - from.x + last } else { last.saturating_sub(from.x) };
    (from, to.y, wide.min(side - 1) + 1)
}

/// All tiles that touch the area. An area over the date line has its west above its east.
pub fn cover(area: Bounds, z: u8) -> Vec<Tile> {
    let (from, last, wide) = span(area, z);
    (from.y..=last).flat_map(|y| (0..wide).map(move |i| Tile { z, x: (from.x + i) % (1 << z), y })).collect()
}

pub fn cover_count(area: Bounds, z: u8) -> u64 {
    let (from, last, wide) = span(area, z);
    u64::from(wide) * u64::from(last - from.y + 1)
}

/// The area grown by some metres on each side.
pub fn grow(area: Bounds, meters: f64) -> Bounds {
    let high = (meters / EARTH).to_degrees();
    let wide = high / area.north.abs().max(area.south.abs()).min(MAX_LAT).to_radians().cos();
    Bounds {
        south: (area.south - high).max(-MAX_LAT),
        west: (area.west - wide).max(-180.0),
        north: (area.north + high).min(MAX_LAT),
        east: (area.east + wide).min(180.0),
    }
}

/// All tiles that come nearer than `meters` to the line, or a little more.
pub fn corridor(line: &[Pos], meters: f64, z: u8) -> BTreeSet<Tile> {
    let mut out = BTreeSet::new();
    let mut add =
        |p: Pos| out.extend(cover(grow(Bounds { south: p.lat, west: p.lon, north: p.lat, east: p.lon }, meters), z));
    for pair in line.windows(2) {
        let step = (Tile::at(pair[0], z).meters() / 2.0).max(20.0);
        let parts = (pair[0].distance(pair[1]) / step).ceil().clamp(1.0, 100_000.0) as u32;
        for i in 0..parts {
            add(between(pair[0], pair[1], f64::from(i) / f64::from(parts)));
        }
    }
    if let Some(&last) = line.last() {
        add(last);
    }
    out
}

/// The place on the straight line between two near places.
pub fn between(a: Pos, b: Pos, part: f64) -> Pos {
    Pos::new(a.lat + (b.lat - a.lat) * part, a.lon + (b.lon - a.lon) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_tiles_agree() {
        assert_eq!(Tile::at(Pos::new(0.1, 0.1), 1), Tile { z: 1, x: 1, y: 0 });
        assert_eq!(Tile::at(Pos::new(90.0, 180.0), 3), Tile { z: 3, x: 0, y: 0 });
        for pos in [Pos::new(48.2, 16.4), Pos::new(-33.9, 151.2), Pos::new(64.1, -21.9)] {
            let back = place(world(pos));
            assert!(pos.distance(back) < 0.001);
            let t = Tile::at(pos, 15);
            assert!(t.bounds().contains(pos));
            assert_eq!(t.up_to(9), Tile::at(pos, 9));
            assert_eq!(t.up_to(17), t);
            assert!(t.children().contains(&Tile::at(pos, 16)));
            let wide = t.pos(0.0, 0.5).distance(t.pos(1.0, 0.5));
            assert!((wide / t.meters() - 1.0).abs() < 0.001);
        }
        assert_eq!(Tile::new(2, 4, 0), None);
    }

    #[test]
    fn neighbours_go_round_the_world() {
        let t = Tile { z: 3, x: 7, y: 0 };
        assert_eq!(t.next(1, 0), Some(Tile { z: 3, x: 0, y: 0 }));
        assert_eq!(t.next(0, -1), None);
    }

    #[test]
    fn covers_an_area() {
        let area = Bounds { south: 48.1, west: 16.2, north: 48.3, east: 16.6 };
        let tiles = cover(area, 12);
        assert_eq!(tiles.len() as u64, cover_count(area, 12));
        for p in [Pos::new(48.1, 16.2), Pos::new(48.3, 16.6), area.center()] {
            assert!(tiles.contains(&Tile::at(p, 12)));
        }
        let over = Bounds { south: -1.0, west: 179.0, north: 1.0, east: -179.0 };
        assert_eq!(cover(over, 4).len(), 4);
        assert_eq!(cover_count(over, 4), 4);
        let world = Bounds { south: -90.0, west: -180.0, north: 90.0, east: 180.0 };
        assert_eq!((cover_count(world, 3), cover(world, 2).len()), (64, 16));
    }

    #[test]
    fn a_corridor_holds_its_line() {
        let a = Pos::new(48.2, 16.3);
        let line = [a, a.moved(60.0, 9000.0), a.moved(100.0, 12_000.0)];
        let tiles = corridor(&line, 300.0, 14);
        for i in 0..=200 {
            let p = between(line[0], line[1], f64::from(i) / 200.0);
            assert!(tiles.contains(&Tile::at(p, 14)));
            assert!(tiles.contains(&Tile::at(p.moved(0.0, 280.0), 14)));
        }
        assert!(tiles.len() < cover(Bounds::of(line).unwrap(), 14).len());
        assert_eq!(corridor(&line[..1], 1.0, 14).len(), 1);
    }
}
