// SPDX-License-Identifier: Apache-2.0
//! Where somebody has been, over all activities, as a see-through layer of tiles in one hue.
//! It is made on the device from the user's own tracks and goes nowhere.

use crate::{
    draw::Picture,
    overlay::mix,
    style::Theme,
    tile::{world, Tile},
};
use paceborne_core::geo::{simplify, Pos};
use std::sync::atomic::{AtomicU64, Ordering};

/// One track in the world square, with the box around it.
#[derive(Debug)]
struct Track {
    points: Vec<(f64, f64)>,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

#[derive(Debug, Default)]
pub struct Heat {
    tracks: Vec<Track>,
    /// How many visits get the strongest colour.
    full: f32,
    /// Another number for each one that is made.
    id: u64,
}

/// A jump this long in metres is a gap and not a way.
const JUMP: f64 = 400.0;

impl Heat {
    pub fn new<T: AsRef<[Pos]>>(tracks: impl IntoIterator<Item = T>) -> Heat {
        let mut out = Heat::default();
        let mut count = 0;
        for track in tracks {
            count += 1;
            for way in track.as_ref().chunk_by(|a, b| a.distance(*b) < JUMP).filter(|w| w.len() > 1) {
                let points: Vec<(f64, f64)> = simplify(way, 2.0).into_iter().map(|i| world(way[i])).collect();
                let mut t = Track { points, x0: 1.0, y0: 1.0, x1: 0.0, y1: 0.0 };
                for p in &t.points {
                    (t.x0, t.y0, t.x1, t.y1) = (t.x0.min(p.0), t.y0.min(p.1), t.x1.max(p.0), t.y1.max(p.1));
                }
                out.tracks.push(t);
            }
        }
        // The same in all tiles, so that they fit together.
        out.full = (count as f32 * 0.25).clamp(6.0, 60.0);
        static COUNT: AtomicU64 = AtomicU64::new(1);
        out.id = COUNT.fetch_add(1, Ordering::Relaxed);
        out
    }

    /// Another number of visits for the strongest colour.
    pub fn strongest(mut self, visits: f32) -> Heat {
        self.full = visits.max(1.0);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// False when the tile is empty for sure.
    pub fn touches(&self, tile: Tile) -> bool {
        let (left, top, span) = tile.square();
        let room = span / 32.0;
        let (x0, y0, x1, y1) = (left - room, top - room, left + span + room, top + span + room);
        let near = |w: &[(f64, f64)]| {
            w[0].0.max(w[1].0) >= x0 && w[0].1.max(w[1].1) >= y0 && w[0].0.min(w[1].0) <= x1 && w[0].1.min(w[1].1) <= y1
        };
        let boxed = |t: &&Track| t.x1 >= x0 && t.y1 >= y0 && t.x0 <= x1 && t.y0 <= y1;
        self.tracks.iter().filter(boxed).any(|t| t.points.windows(2).any(near))
    }

    /// Nothing for a tile where nobody has been.
    pub fn tile(&self, tile: Tile, theme: Theme, side: u32) -> Option<Picture> {
        let side = side.clamp(64, 1024) as usize;
        let (left, top, span) = tile.square();
        // The glow of a line outside reaches in.
        let edge = 8usize;
        let wide = side + 2 * edge;
        let scale = side as f64 / span;
        let room = edge as f64 / scale;
        let mut visits = vec![0f32; wide * wide];
        // Which track was at a place last and how near, so that each counts once.
        let mut last = vec![(u32::MAX, 0f32); wide * wide];
        let mut any = false;
        for (n, t) in self.tracks.iter().enumerate() {
            if t.x1 < left - room || t.y1 < top - room || t.x0 > left + span + room || t.y0 > top + span + room {
                continue;
            }
            let at = |p: (f64, f64)| {
                (((p.0 - left) * scale) as f32 + edge as f32, ((p.1 - top) * scale) as f32 + edge as f32)
            };
            for w in t.points.windows(2) {
                let (a, b) = (at(w[0]), at(w[1]));
                let most = wide as f32 + 2.0;
                if a.0.max(b.0) < -2.0 || a.1.max(b.1) < -2.0 || a.0.min(b.0) > most || a.1.min(b.1) > most {
                    continue;
                }
                any = true;
                dab_line(a, b, |x, y, strong| {
                    if x < wide && y < wide {
                        let i = y * wide + x;
                        let before = if last[i].0 == n as u32 { last[i].1 } else { 0.0 };
                        if strong > before {
                            visits[i] += strong - before;
                            last[i] = (n as u32, strong);
                        }
                    }
                });
            }
        }
        if !any {
            return None;
        }
        // A sharp core with a soft glow.
        let glow = blur(&blur(&visits, wide, 3), wide, 3);
        let full = (1.0 + self.full).ln();
        let mut pixels = Vec::with_capacity(side * side * 4);
        for y in edge..edge + side {
            for x in edge..edge + side {
                let i = y * wide + x;
                let v = visits[i] + glow[i] * 0.8;
                if v < 0.02 {
                    pixels.extend([0; 4]);
                    continue;
                }
                let (color, alpha) = color(((1.0 + v).ln() / full).min(1.0), theme);
                let alpha = alpha * (v * 2.0).min(1.0);
                let part = |shift: u32| ((color >> shift & 255) as f32 * alpha + 0.5) as u8;
                pixels.extend([part(16), part(8), part(0), (alpha * 255.0 + 0.5) as u8]);
            }
        }
        Some(Picture { wide: side as u32, side: side as u32, pixels, opaque: false })
    }
}

/// Goes along the line in small steps and hands over the pixels around it, 0 to 1 by nearness.
fn dab_line(a: (f32, f32), b: (f32, f32), mut dab: impl FnMut(usize, usize, f32)) {
    const HALF: f32 = 1.7;
    let long = (b.0 - a.0).hypot(b.1 - a.1);
    let steps = (long / 0.8).ceil().clamp(1.0, 20_000.0) as u32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        if x < -2.0 || y < -2.0 {
            continue;
        }
        let (x0, y0) = ((x - HALF).floor().max(0.0) as usize, (y - HALF).floor().max(0.0) as usize);
        for py in y0..=(y + HALF).max(0.0) as usize {
            for px in x0..=(x + HALF).max(0.0) as usize {
                let far = (px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y);
                let strong = (HALF + 0.5 - far).clamp(0.0, 1.0);
                if strong > 0.0 {
                    dab(px, py, strong);
                }
            }
        }
    }
}

/// The mean over a square with `r` pixels on each side, in two passes.
fn blur(from: &[f32], wide: usize, r: usize) -> Vec<f32> {
    let part = 1.0 / (2 * r + 1) as f32;
    let mut half = vec![0f32; from.len()];
    for (out, row) in half.chunks_exact_mut(wide).zip(from.chunks_exact(wide)) {
        let mut sum: f32 = row[..r].iter().sum();
        for x in 0..wide {
            sum += row.get(x + r).copied().unwrap_or(0.0);
            out[x] = sum * part;
            sum -= if x >= r { row[x - r] } else { 0.0 };
        }
    }
    let mut out = vec![0f32; from.len()];
    let mut sums = vec![0f32; wide];
    for y in 0..r {
        for x in 0..wide {
            sums[x] += half[y * wide + x];
        }
    }
    for y in 0..wide {
        for x in 0..wide {
            if y + r < wide {
                sums[x] += half[(y + r) * wide + x];
            }
            out[y * wide + x] = sums[x] * part;
            if y >= r {
                sums[x] -= half[(y - r) * wide + x];
            }
        }
    }
    out
}

/// One hue: from faint to strong by how often somebody was there.
pub fn color(t: f32, theme: Theme) -> (u32, f32) {
    let stops: [(u32, f32); 4] = match theme {
        Theme::Light => [(0xf0b050, 0.42), (0xe58a1f, 0.72), (0xb85a10, 0.88), (0x6e2c05, 0.95)],
        Theme::Dark => [(0x8a5210, 0.5), (0xd98a24, 0.78), (0xffc25e, 0.92), (0xfff1cf, 1.0)],
    };
    let at = t.clamp(0.0, 1.0) * 3.0;
    let i = (at as usize).min(2);
    let part = at - i as f32;
    (mix(stops[i].0, stops[i + 1].0, f64::from(part)), stops[i].1 + (stops[i + 1].1 - stops[i].1) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Pos = Pos { lat: -48.9, lon: -12.3 };

    fn way(bearing: f64) -> Vec<Pos> {
        (0..200).map(|i| HOME.moved(bearing, f64::from(i) * 10.0)).collect()
    }

    fn alpha_at(p: &Picture, tile: Tile, pos: Pos) -> u8 {
        let (x, y, side) = tile.square();
        let w = world(pos);
        let at = |v: f64, from: f64| (((v - from) / side) * f64::from(p.side)) as usize;
        p.pixels[(at(w.1, y) * p.side as usize + at(w.0, x)) * 4 + 3]
    }

    #[test]
    fn often_is_stronger_than_once() {
        let mut tracks = vec![way(90.0); 10];
        tracks.push(way(0.0));
        let heat = Heat::new(&tracks);
        let near = |bearing: f64| {
            let p = HOME.moved(bearing, 150.0);
            let t = Tile::at(p, 15);
            alpha_at(&heat.tile(t, Theme::Light, 256).unwrap(), t, p)
        };
        assert!(near(90.0) > near(0.0) + 40 && near(0.0) > 60, "{} {}", near(90.0), near(0.0));
        assert_eq!(near(315.0), 0);
        assert!(heat.tile(Tile::at(HOME.moved(200.0, 20_000.0), 15), Theme::Dark, 256).is_none());
    }

    #[test]
    fn laps_count_once_and_gaps_are_no_way() {
        let there: Vec<Pos> = way(90.0);
        let laps: Vec<Pos> = (0..8)
            .flat_map(|i| if i % 2 == 0 { there.clone() } else { there.iter().rev().copied().collect() })
            .collect();
        let p = HOME.moved(90.0, 150.0);
        let t = Tile::at(p, 15);
        let one = alpha_at(&Heat::new([&there]).tile(t, Theme::Light, 256).unwrap(), t, p);
        let many = alpha_at(&Heat::new([&laps]).tile(t, Theme::Light, 256).unwrap(), t, p);
        assert!(one.abs_diff(many) < 8, "{one} {many}");
        assert!(Heat::new([vec![HOME, HOME.moved(90.0, 5000.0)]]).is_empty());
    }

    #[test]
    fn tiles_fit_together() {
        let heat = Heat::new([way(80.0), way(85.0)]);
        let t = Tile::at(HOME.moved(80.0, 900.0), 16);
        let (a, b) = (heat.tile(t, Theme::Dark, 128), heat.tile(t.next(1, 0).unwrap(), Theme::Dark, 128));
        let (a, b) = (a.unwrap(), b.unwrap());
        for y in 0..128 {
            let (l, r) = (a.pixels[(y * 128 + 127) * 4 + 3], b.pixels[y * 128 * 4 + 3]);
            assert!(l.abs_diff(r) < 60, "{l} {r}");
        }
    }
}
