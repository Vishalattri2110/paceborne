// SPDX-License-Identifier: Apache-2.0
//! Straight lines through a picture, and the widths of the bars and spaces that each one crosses.

use super::Picture;

/// Lines per direction.
const LINES: usize = 31;
/// Grey steps between a bar and a space at least.
const LEAST_SWING: f32 = 10.0;

/// The widths on one line. The first one is a space; bars and spaces take turns.
pub type Widths = Vec<f32>;

/// The widths on lines in one direction, those near the middle of the picture first.
pub fn through<'a>(p: &'a Picture<'a>, angle: f64) -> impl Iterator<Item = Widths> + 'a {
    let (sin, cos) = (angle.sin() as f32, angle.cos() as f32);
    let (w, h) = (p.width as f32, p.height as f32);
    let across = w * sin.abs() + h * cos.abs();
    (0..LINES).filter_map(move |i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let off = side * i.div_ceil(2) as f32 * across / (LINES + 1) as f32;
        widths(&samples(p, (w / 2.0 - sin * off, h / 2.0 + cos * off), (cos, sin)))
    })
}

/// The grey values along a line, one per pixel, each the mean of three side by side against noise.
fn samples(p: &Picture, middle: (f32, f32), way: (f32, f32)) -> Vec<f32> {
    let (w, h) = (p.width as f32, p.height as f32);
    let half = w.hypot(h) as i32 / 2;
    let mut out = Vec::new();
    for t in -half..=half {
        let (x, y) = (middle.0 + way.0 * t as f32, middle.1 + way.1 * t as f32);
        let one = |side: f32| at(p, x - way.1 * side, y + way.0 * side);
        if let (Some(a), Some(b), Some(c)) = (one(-1.0), one(0.0), one(1.0)) {
            out.push((a + b + c) / 3.0);
        }
    }
    out
}

/// The grey value between four pixels.
fn at(p: &Picture, x: f32, y: f32) -> Option<f32> {
    if x < 0.0 || y < 0.0 || x >= (p.width - 1) as f32 || y >= (p.height - 1) as f32 {
        return None;
    }
    let (left, top, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
    let g = |dx: usize, dy: usize| f32::from(p.grey[(top + dy) * p.stride + left + dx]);
    let row = |dy| g(0, dy) * (1.0 - fx) + g(1, dy) * fx;
    Some(row(0) * (1.0 - fy) + row(1) * fy)
}

/// Finds the turning points of the grey values and puts an edge half way up between two of them. This
/// follows a shadow across the code and stays right when the picture is a little blurred.
fn widths(line: &[f32]) -> Option<Widths> {
    let (low, high) = line.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    let swing = ((high - low) * 0.12).max(LEAST_SWING);
    if line.len() < 60 || high - low < swing * 2.0 {
        return None;
    }
    let turns = turns(line, swing);
    let mut out: Widths = Vec::with_capacity(turns.len());
    let mut last = 0.0;
    for (n, pair) in turns.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let falls = line[to] < line[from];
        // Begin with an edge from light to dark.
        if n == 0 && !falls {
            last = edge(line, from, to);
            continue;
        }
        let here = edge(line, from, to);
        out.push(here - last);
        last = here;
    }
    out.push(line.len() as f32 - last);
    Some(out)
}

/// The places of the highest and lowest values in turn, each `swing` away from the one before.
fn turns(line: &[f32], swing: f32) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut top, mut bottom, mut up) = (0, 0, None);
    for (i, v) in line.iter().enumerate() {
        if *v > line[top] {
            top = i;
        }
        if *v < line[bottom] {
            bottom = i;
        }
        if up != Some(false) && line[top] - v > swing {
            out.push(top);
            (up, bottom) = (Some(false), i);
        } else if up != Some(true) && v - line[bottom] > swing {
            out.push(bottom);
            (up, top) = (Some(true), i);
        }
    }
    out.push(if up == Some(true) { top } else { bottom });
    out
}

fn edge(line: &[f32], from: usize, to: usize) -> f32 {
    let half = (line[from] + line[to]) / 2.0;
    let falls = line[to] < line[from];
    let passed = |v: f32| if falls { v <= half } else { v >= half };
    let i = (from + 1..=to).find(|i| passed(line[*i])).unwrap_or(to);
    let (a, b) = (line[i - 1], line[i]);
    (i - 1) as f32 + if a == b { 0.5 } else { (half - a) / (b - a) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_bars_between_pixels() {
        // A bar from 40.25 to 45.75 and one from 60 to 62 on a slope of light.
        let light = |x: usize| 120.0 + x as f32;
        let ink = |x: usize| {
            let part = |a: f32, b: f32| ((x as f32 + 1.0).min(b) - (x as f32).max(a)).clamp(0.0, 1.0);
            part(40.25, 45.75) + part(60.0, 62.0)
        };
        let line: Vec<f32> = (0..100).map(|x| light(x) * (1.0 - 0.8 * ink(x))).collect();
        let w = widths(&line).unwrap();
        assert_eq!(w.len(), 5);
        assert!((w[1] - 5.5).abs() < 0.3 && (w[2] - 14.25).abs() < 0.2 && (w[3] - 2.0).abs() < 0.2, "{w:?}");
        assert!(widths(&[100.0; 200]).is_none());
    }
}
