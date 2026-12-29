// SPDX-License-Identifier: Apache-2.0
//! Heights of the ground from terrain tiles: decoding, shading, contour lines and single heights.

use crate::{
    mvt::Damaged,
    tile::{world, Tile},
};
use paceborne_core::geo::Pos;
use std::{collections::HashMap, io::Cursor, sync::Arc};

/// How a picture holds heights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    /// Red, green and blue as 256, 1 and 1/256 metres above -32768.
    #[default]
    Terrarium,
    /// Tenths of a metre above -10000 in 24 bits.
    TerrainRgb,
}

/// The heights of one terrain tile in metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Heights {
    pub side: usize,
    pub meters: Vec<f32>,
}

impl Heights {
    /// Reads a PNG or a lossless WebP picture.
    pub fn read(data: &[u8], encoding: Encoding) -> Result<Heights, Damaged> {
        let (pixels, wide, high, step) = if data.starts_with(b"RIFF") { webp(data)? } else { png(data)? };
        if wide != high || !(2..=2048).contains(&wide) || pixels.len() < wide * high * step {
            return Err(Damaged);
        }
        let meters = pixels
            .chunks_exact(step)
            .take(wide * high)
            .map(|p| {
                let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                match encoding {
                    Encoding::Terrarium => r * 256.0 + g + b / 256.0 - 32768.0,
                    Encoding::TerrainRgb => (r * 65536.0 + g * 256.0 + b) / 10.0 - 10000.0,
                }
            })
            // The sea floor is not ground.
            .map(|m| if (-450.0..9000.0).contains(&m) { m } else { 0.0 })
            .collect();
        Ok(Heights { side: wide, meters })
    }

    /// A terrain tile as a terrarium PNG, for made-up places and tests.
    pub fn write(&self) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(self.meters.len() * 3);
        for m in &self.meters {
            let v = ((f64::from(*m) + 32768.0) * 256.0).round().clamp(0.0, 16_777_215.0) as u32;
            pixels.extend([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.side as u32, self.side as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        // Writing to memory does not fail.
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
        }
        out
    }
}

type Pixels = (Vec<u8>, usize, usize, usize);

fn png(data: &[u8]) -> Result<Pixels, Damaged> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| Damaged)?;
    let size = reader.output_buffer_size().filter(|s| *s <= 64 << 20).ok_or(Damaged)?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels).map_err(|_| Damaged)?;
    let step = info.color_type.samples();
    if step < 3 {
        return Err(Damaged);
    }
    Ok((pixels, info.width as usize, info.height as usize, step))
}

fn webp(data: &[u8]) -> Result<Pixels, Damaged> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(data)).map_err(|_| Damaged)?;
    let (wide, high) = decoder.dimensions();
    let size = decoder.output_buffer_size().filter(|s| *s <= 64 << 20).ok_or(Damaged)?;
    let mut pixels = vec![0; size];
    decoder.read_image(&mut pixels).map_err(|_| Damaged)?;
    Ok((pixels, wide as usize, high as usize, if decoder.has_alpha() { 4 } else { 3 }))
}

/// Cells along one side of a drawn tile.
pub const CELLS: usize = 128;
const EDGE: usize = 1;
const ROW: usize = CELLS + 1 + 2 * EDGE;

/// Smooth heights at even steps over one drawn tile, with one more step on every side.
#[derive(Clone, Debug, PartialEq)]
pub struct Relief {
    meters: Vec<f32>,
    /// Metres from one step to the next.
    step: f32,
}

/// The four weights of a cubic B-spline. It smooths a little, which takes the noise out.
fn weights(t: f32) -> [f32; 4] {
    let s = 1.0 - t;
    let (t2, t3) = (t * t, t * t * t);
    [s * s * s / 6.0, (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0, (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0, t3 / 6.0]
}

impl Relief {
    /// `get` gives terrain tiles. `deepest` is the last zoom that the source has. Without the tile
    /// under the drawn one there is nothing; missing neighbours are filled from the edge.
    pub fn new(tile: Tile, deepest: u8, mut get: impl FnMut(Tile) -> Option<Arc<Heights>>) -> Option<Relief> {
        let base = Relief::source(tile, deepest);
        let middle = get(base)?;
        let side = middle.side as i64;
        // The drawn tile in pixels of the terrain tile.
        let down = tile.z - base.z;
        let part = side as f64 / f64::from(1u32 << down);
        let left = f64::from(tile.x - (base.x << down)) * part;
        let top = f64::from(tile.y - (base.y << down)) * part;
        let cell = part / CELLS as f64;

        // All pixels that are needed, from up to four tiles.
        let first = |at: f64| (at - cell - 0.5).floor() as i64 - 1;
        let (x0, y0) = (first(left), first(top));
        let count = (part + 2.0 * cell).ceil() as i64 + 5;
        let mut around: HashMap<(i32, i32), Option<Arc<Heights>>> = HashMap::new();
        let mut window = Vec::with_capacity((count * count) as usize);
        for y in y0..y0 + count {
            for x in x0..x0 + count {
                let (tx, ty) = (x.div_euclid(side) as i32, y.div_euclid(side) as i32);
                let from = if (tx, ty) == (0, 0) {
                    Some(&middle)
                } else {
                    around
                        .entry((tx, ty))
                        .or_insert_with(|| base.next(tx, ty).and_then(&mut get).filter(|h| h.side == side as usize))
                        .as_ref()
                };
                let i = match from {
                    Some(h) => pixel(h, x.rem_euclid(side), y.rem_euclid(side)),
                    None => pixel(&middle, x.clamp(0, side - 1), y.clamp(0, side - 1)),
                };
                window.push(i);
            }
        }

        let count = count as usize;
        let spots: Vec<(usize, usize, [f32; 4], [f32; 4])> = (0..ROW)
            .map(|i| {
                let at = |start: f64, first: i64| {
                    let v = start + (i as f64 - EDGE as f64) * cell - 0.5 - first as f64;
                    let whole = v.floor();
                    (whole as usize - 1, weights((v - whole) as f32))
                };
                let ((x, wx), (y, wy)) = (at(left, x0), at(top, y0));
                (x, y, wx, wy)
            })
            .collect();
        // Rows first, then columns.
        let mut rows = vec![0f32; count * ROW];
        for y in 0..count {
            for (i, (x, _, w, _)) in spots.iter().enumerate() {
                let p = &window[y * count + x..][..4];
                rows[y * ROW + i] = p[0] * w[0] + p[1] * w[1] + p[2] * w[2] + p[3] * w[3];
            }
        }
        let mut meters = Vec::with_capacity(ROW * ROW);
        for (_, y, _, w) in &spots {
            for i in 0..ROW {
                meters.push((0..4).map(|k| rows[(y + k) * ROW + i] * w[k]).sum());
            }
        }
        Some(Relief { meters, step: (tile.meters() / CELLS as f64) as f32 })
    }

    /// The terrain tile that a drawn tile needs. One zoom lower is fine enough.
    pub fn source(tile: Tile, deepest: u8) -> Tile {
        tile.up_to(tile.z.saturating_sub(1).min(deepest))
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        self.meters[(y + EDGE) * ROW + x + EDGE]
    }

    /// The lowest and the highest place.
    pub fn range(&self) -> (f32, f32) {
        self.meters.iter().fold((f32::MAX, f32::MIN), |(a, b), m| (a.min(*m), b.max(*m)))
    }

    /// For every corner of the cells: below 0 in the shadow, above 0 in the light, 0 on the flat.
    /// The light comes from the upper left, as on most maps.
    pub fn shade(&self, zoom: u8) -> Vec<f32> {
        // Far away, hills are drawn higher than they are.
        let lift = [3.2, 2.6, 2.1, 1.7, 1.4][usize::from(zoom.saturating_sub(10)).min(4)];
        let up = 45f32.to_radians();
        let (lx, ly, lz) = (-up.cos() * 0.5f32.sqrt(), -up.cos() * 0.5f32.sqrt(), up.sin());
        let mut out = Vec::with_capacity((CELLS + 1) * (CELLS + 1));
        for y in EDGE..=CELLS + EDGE {
            for x in EDGE..=CELLS + EDGE {
                let at = |dx: usize, dy: usize| self.meters[(y + dy - 1) * ROW + x + dx - 1];
                let dx =
                    (at(2, 0) + 2.0 * at(2, 1) + at(2, 2) - at(0, 0) - 2.0 * at(0, 1) - at(0, 2)) / (8.0 * self.step);
                let dy =
                    (at(0, 2) + 2.0 * at(1, 2) + at(2, 2) - at(0, 0) - 2.0 * at(1, 0) - at(2, 0)) / (8.0 * self.step);
                let (nx, ny) = (-dx * lift, -dy * lift);
                let light = (nx * lx + ny * ly + lz) / (nx * nx + ny * ny + 1.0).sqrt();
                out.push(light / lz - 1.0);
            }
        }
        out
    }

    /// For every corner of the cells how far the ground rises to the east and to the south, in
    /// metres for each metre.
    pub fn slopes(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::with_capacity((CELLS + 1) * (CELLS + 1));
        for y in EDGE..=CELLS + EDGE {
            for x in EDGE..=CELLS + EDGE {
                let at = |x: usize, y: usize| self.meters[y * ROW + x];
                let part = 2.0 * self.step;
                out.push(((at(x + 1, y) - at(x - 1, y)) / part, (at(x, y + 1) - at(x, y - 1)) / part));
            }
        }
        out
    }

    /// Lines of the same height, each with its height and its places in cells.
    pub fn contours(&self, step: f32) -> Vec<(f32, Vec<(f32, f32)>)> {
        // Every second corner is enough and gives calmer lines.
        const GRID: usize = CELLS / 2;
        let at = |x: usize, y: usize| self.at(x * 2, y * 2);
        // The two ends of the line in a cell lie on edges that the next cell has as well.
        type Edge = (usize, usize, bool);
        let mut levels: HashMap<i32, HashMap<Edge, [Option<Edge>; 2]>> = HashMap::new();
        for y in 0..GRID {
            for x in 0..GRID {
                // A little off, so that no corner lies on a line.
                let corners = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)];
                let low = corners.iter().copied().fold(f32::MAX, f32::min);
                let high = corners.iter().copied().fold(f32::MIN, f32::max);
                let (from, to) = ((low / step).floor() as i32 + 1, (high / step).floor() as i32);
                for level in from..=to.min(from + 60) {
                    let h = level as f32 * step;
                    let up = corners.map(|c| c >= h);
                    let edges: [Edge; 4] = [(x, y, false), (x + 1, y, true), (x, y + 1, false), (x, y, true)];
                    let cut: Vec<usize> = (0..4).filter(|i| up[*i] != up[(i + 1) % 4]).collect();
                    let pairs: &[(usize, usize)] = match cut.len() {
                        2 => &[(cut[0], cut[1])],
                        4 if (corners.iter().sum::<f32>() / 4.0 >= h) == up[0] => &[(0, 1), (2, 3)],
                        4 => &[(3, 0), (1, 2)],
                        _ => &[],
                    };
                    let level = levels.entry(level).or_default();
                    for &(a, b) in pairs {
                        for (one, other) in [(edges[a], edges[b]), (edges[b], edges[a])] {
                            let ends = level.entry(one).or_default();
                            *(if ends[0].is_none() { &mut ends[0] } else { &mut ends[1] }) = Some(other);
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        for (level, mut links) in levels {
            let h = level as f32 * step;
            let spot = |(x, y, down): Edge| {
                let (a, b) = (at(x, y), if down { at(x, y + 1) } else { at(x + 1, y) });
                let part = if a == b { 0.5 } else { ((h - a) / (b - a)).clamp(0.0, 1.0) };
                let (x, y) = (x as f32, y as f32);
                if down {
                    (x * 2.0, (y + part) * 2.0)
                } else {
                    ((x + part) * 2.0, y * 2.0)
                }
            };
            // Open lines from their ends, then rings.
            let mut starts: Vec<Edge> = links.iter().filter(|(_, l)| l[1].is_none()).map(|(e, _)| *e).collect();
            starts.sort_unstable();
            let mut rest: Vec<Edge> = links.keys().copied().collect();
            rest.sort_unstable();
            for start in starts.into_iter().chain(rest) {
                let mut line = Vec::new();
                let mut here = start;
                while let Some(next) = links.remove(&here) {
                    line.push(spot(here));
                    match next.into_iter().flatten().find(|n| links.contains_key(n)) {
                        Some(n) => here = n,
                        None => {
                            // A ring closes where it began.
                            if line.len() > 2 && next.contains(&Some(start)) {
                                line.push(spot(start));
                            }
                            break;
                        }
                    }
                }
                if line.len() > 1 {
                    out.push((h, line));
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

fn pixel(h: &Heights, x: i64, y: i64) -> f32 {
    h.meters[(y * h.side as i64 + x) as usize]
}

/// The height at one place, straight between the four nearest pixels.
pub fn height(pos: Pos, z: u8, get: &mut dyn FnMut(Tile) -> Option<Arc<Heights>>) -> Option<f64> {
    let base = Tile::at(pos, z);
    let middle = get(base)?;
    let side = middle.side as i64;
    let (x, y) = world(pos);
    let (left, top, span) = base.square();
    let (px, py) = ((x.rem_euclid(1.0) - left) / span * side as f64 - 0.5, (y - top) / span * side as f64 - 0.5);
    let (x0, y0) = (px.floor() as i64, py.floor() as i64);
    let mut at = |x: i64, y: i64| {
        let (tx, ty) = (x.div_euclid(side) as i32, y.div_euclid(side) as i32);
        let other = if (tx, ty) == (0, 0) { None } else { base.next(tx, ty).and_then(&mut *get) };
        f64::from(match other {
            Some(h) if h.side == side as usize => pixel(&h, x.rem_euclid(side), y.rem_euclid(side)),
            _ => pixel(&middle, x.clamp(0, side - 1), y.clamp(0, side - 1)),
        })
    };
    let (fx, fy) = (px - px.floor(), py - py.floor());
    let upper = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let lower = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    Some(upper * (1.0 - fy) + lower * fy)
}

/// A terrain tile of a made-up ground.
pub fn made_up(tile: Tile, side: usize, ground: impl Fn(Pos) -> f64) -> Heights {
    let at = |i: usize| (i as f64 + 0.5) / side as f64;
    let meters = (0..side * side).map(|i| ground(tile.pos(at(i % side), at(i / side))) as f32).collect();
    Heights { side, meters }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Pos = Pos { lat: 47.0, lon: 11.0 };

    /// A cone of 1000 m with sides of one in five.
    fn cone(pos: Pos) -> f64 {
        (1000.0 - pos.distance(HOME) / 5.0).max(0.0)
    }

    fn tiles(t: Tile) -> Option<Arc<Heights>> {
        Some(Arc::new(made_up(t, 64, cone)))
    }

    #[test]
    fn pictures_keep_heights() {
        let h = made_up(Tile::at(HOME, 12), 64, cone);
        let back = Heights::read(&h.write(), Encoding::Terrarium).unwrap();
        assert!(h.meters.iter().zip(&back.meters).all(|(a, b)| (a - b).abs() < 0.01));
        assert_eq!(Heights::read(b"RIFF", Encoding::Terrarium), Err(Damaged));
        assert_eq!(Heights::read(&h.write()[..200], Encoding::Terrarium), Err(Damaged));
    }

    #[test]
    fn single_heights_are_exact_over_tile_edges() {
        for i in 0..60 {
            let p = HOME.moved(f64::from(i) * 6.0, 300.0 + f64::from(i) * 40.0);
            let h = height(p, 12, &mut |t| tiles(t)).unwrap();
            assert!((h - cone(p)).abs() < 3.0, "{h} {}", cone(p));
        }
        assert_eq!(height(HOME, 12, &mut |_| None), None);
    }

    #[test]
    fn relief_fits_together_at_the_edges() {
        let a = Tile::at(HOME.moved(90.0, 1500.0), 14);
        let b = a.next(1, 0).unwrap();
        let (ra, rb) = (Relief::new(a, 12, tiles).unwrap(), Relief::new(b, 12, tiles).unwrap());
        for y in 0..=CELLS {
            assert!((ra.at(CELLS, y) - rb.at(0, y)).abs() < 0.05);
        }
        let shade = (ra.shade(14), rb.shade(14));
        for y in 0..=CELLS {
            assert!((shade.0[y * (CELLS + 1) + CELLS] - shade.1[y * (CELLS + 1)]).abs() < 0.01);
        }
        let middle = a.pos(0.5, 0.5);
        assert!((f64::from(ra.at(CELLS / 2, CELLS / 2)) - cone(middle)).abs() < 5.0);
        assert!(Relief::new(a, 12, |_| None).is_none());
    }

    #[test]
    fn light_comes_from_the_upper_left() {
        let north_west = Relief::new(Tile::at(HOME.moved(315.0, 2500.0), 15), 13, tiles).unwrap().shade(15);
        let south_east = Relief::new(Tile::at(HOME.moved(135.0, 2500.0), 15), 13, tiles).unwrap().shade(15);
        assert!(north_west[4000] > 0.05 && south_east[4000] < -0.05);
        let flat = Relief::new(Tile::at(HOME.moved(0.0, 9000.0), 15), 13, tiles).unwrap().shade(15);
        assert!(flat.iter().all(|s| s.abs() < 1e-4));
    }

    #[test]
    fn slopes_are_as_steep_as_the_ground() {
        // East of the top the ground falls to the east, one in five.
        let tile = Tile::at(HOME.moved(90.0, 2500.0), 15);
        let slopes = Relief::new(tile, 13, tiles).unwrap().slopes();
        assert_eq!(slopes.len(), (CELLS + 1) * (CELLS + 1));
        assert!(slopes.iter().all(|(e, s)| (e + 0.2).abs() < 0.05 && s.abs() < 0.09), "{:?}", slopes[4000]);
    }

    #[test]
    fn contours_have_their_height() {
        let tile = Tile::at(HOME, 13);
        let relief = Relief::new(tile, 12, tiles).unwrap();
        let lines = relief.contours(50.0);
        assert!(lines.len() > 5);
        for (h, line) in &lines {
            assert!(line.len() > 1);
            for (x, y) in line {
                let p = tile.pos(f64::from(*x) / CELLS as f64, f64::from(*y) / CELLS as f64);
                assert!((cone(p) - f64::from(*h)).abs() < 12.0, "{} at {h}", cone(p));
            }
        }
        // The top of the cone has rings that close.
        assert!(lines.iter().any(|(h, l)| *h >= 850.0 && l.first() == l.last()));
    }
}
