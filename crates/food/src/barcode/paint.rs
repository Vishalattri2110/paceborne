// SPDX-License-Identifier: Apache-2.0
//! Paints barcodes for the tests.

use super::digits::{BACKWARDS, BACKWARDS_E0, PARTS};

/// Digits to paint and what a reader has to say. The third and fourth are a UPC-A and two UPC-E.
pub const CODES: [(&str, &str); 6] = [
    ("4006381333931", "4006381333931"),
    ("9781234567897", "9781234567897"),
    ("036000291452", "0036000291452"),
    ("96385074", "96385074"),
    ("e04252614", "0042100005264"),
    ("e01234565", "0012345000065"),
];

#[derive(Clone, Debug)]
pub struct Look {
    /// Pixels per module.
    pub module: f32,
    pub turn: f32,
    pub blur: usize,
    pub noise: i32,
    /// Light lost from one side to the other.
    pub shade: f32,
    /// Modules by which bars are too wide.
    pub ink: f32,
    pub dark: u8,
    pub light: u8,
}

impl Default for Look {
    fn default() -> Look {
        Look { module: 3.0, turn: 0.0, blur: 0, noise: 0, shade: 0.0, ink: 0.0, dark: 25, light: 230 }
    }
}

/// Widths in modules, a bar first.
fn parts(code: &str) -> Vec<u8> {
    let digits: Vec<usize> = code.bytes().filter(u8::is_ascii_digit).map(|b| usize::from(b - b'0')).collect();
    let digit = |d: usize, back: u8| {
        let mut p = PARTS[d];
        if back == 1 {
            p.reverse();
        }
        p
    };
    let mut out = vec![1; 3];
    if code.starts_with('e') {
        let odd = if digits[7] == 0 { BACKWARDS_E0 } else { BACKWARDS[digits[7]] };
        (0..6).for_each(|i| out.extend(digit(digits[i + 1], 1 - odd[i])));
        out.extend([1; 6]);
        return out;
    }
    let (first, rest) = match digits.len() {
        13 => (digits[0], &digits[1..]),
        _ => (0, &digits[..]),
    };
    let half = rest.len() / 2;
    (0..half).for_each(|i| out.extend(digit(rest[i], if half == 6 { BACKWARDS[first][i] } else { 0 })));
    out.extend([1; 5]);
    rest[half..].iter().for_each(|d| out.extend(digit(*d, 0)));
    out.extend([1; 3]);
    out
}

impl Look {
    /// A square picture with the code in the middle, with its width and height.
    pub fn paint(&self, code: &str) -> (Vec<u8>, usize, usize) {
        let mut bars = Vec::new();
        let mut x = 0.0f32;
        for (i, w) in parts(code).into_iter().enumerate() {
            if i % 2 == 0 {
                bars.push((x - self.ink / 2.0, x + f32::from(w) + self.ink / 2.0));
            }
            x += f32::from(w);
        }
        let (long, tall) = (x, 60.0);
        let size = ((long + 24.0) * self.module) as usize;
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let middle = size as f32 / 2.0;
        let is_dark = |px: f32, py: f32| {
            let (dx, dy) = ((px - middle) / self.module, (py - middle) / self.module);
            let (u, v) = (dx * cos + dy * sin + long / 2.0, dy * cos - dx * sin);
            if v.abs() > tall / 2.0 {
                return false;
            }
            let at = bars.partition_point(|b| b.1 <= u);
            bars.get(at).is_some_and(|b| b.0 <= u)
        };
        let sub = [0.17f32, 0.5, 0.83];
        let mut grey = vec![0.0f32; size * size];
        for (i, g) in grey.iter_mut().enumerate() {
            let (px, py) = ((i % size) as f32, (i / size) as f32);
            let ink = sub.iter().flat_map(|a| sub.iter().map(move |b| (a, b)));
            let ink = ink.filter(|(a, b)| is_dark(px + *a, py + *b)).count() as f32 / 9.0;
            *g = f32::from(self.light) * (1.0 - ink) + f32::from(self.dark) * ink;
        }
        for _ in 0..self.blur {
            grey = soften(&grey, size);
        }
        let mut dice = 1u32;
        let grey = grey.iter().enumerate().map(|(i, g)| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (dice >> 16) as i32 % (2 * self.noise + 1) - self.noise;
            (g * (1.0 - self.shade * (i % size) as f32 / size as f32) + noise as f32).clamp(0.0, 255.0) as u8
        });
        (grey.collect(), size, size)
    }
}

/// The mean of nine pixels.
fn soften(grey: &[f32], size: usize) -> Vec<f32> {
    let near = |c: usize| c.saturating_sub(1)..(c + 2).min(size);
    (0..grey.len())
        .map(|i| {
            let all = near(i / size).flat_map(|y| near(i % size).map(move |x| y * size + x));
            let (sum, n) = all.fold((0.0, 0.0), |(s, n), at| (s + grey[at], n + 1.0));
            sum / n
        })
        .collect()
}
