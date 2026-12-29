// SPDX-License-Identifier: Apache-2.0
//! Cleans satellite positions: wrong ones are left out, the rest is smoothed by a Kalman filter
//! with a constant-speed model in each direction.

use crate::geo::Pos;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub pos: Pos,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<f32>,
    /// Metres; two of three positions are this near the truth.
    pub accuracy: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
struct Axis {
    x: f64,
    v: f64,
    // The covariance of position and speed.
    p: [f64; 3],
}

impl Axis {
    fn new(x: f64, noise: f64) -> Axis {
        Axis { x, v: 0.0, p: [noise, 0.0, 4.0] }
    }

    fn predict(&mut self, dt: f64, push: f64) {
        self.x += self.v * dt;
        let [a, b, c] = self.p;
        let q = push * push;
        self.p =
            [a + 2.0 * dt * b + dt * dt * c + q * dt.powi(4) / 4.0, b + dt * c + q * dt.powi(3) / 2.0, c + q * dt * dt];
    }

    fn correct(&mut self, x: f64, noise: f64) {
        let [a, b, c] = self.p;
        let s = a + noise;
        let (kx, kv) = (a / s, b / s);
        let miss = x - self.x;
        self.x += kx * miss;
        self.v += kv * miss;
        self.p = [(1.0 - kx) * a, (1.0 - kx) * b, c - kv * b];
    }
}

#[derive(Clone, Debug)]
pub struct Filter {
    top_speed: f64,
    origin: Option<Pos>,
    axes: Option<[Axis; 2]>,
    last_ms: i64,
    refused: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Good { pos: Pos, speed: f64 },
    Refused,
}

/// Positions worse than this say little about a run.
const WORST: f32 = 40.0;
/// The first position has to be better, or the whole start is off.
const WORST_FIRST: f32 = 25.0;

impl Filter {
    pub fn new(top_speed: f32) -> Filter {
        Filter { top_speed: f64::from(top_speed), origin: None, axes: None, last_ms: 0, refused: 0 }
    }

    pub fn reset(&mut self) {
        self.axes = None;
        self.refused = 0;
    }

    pub fn push(&mut self, ms: i64, fix: &Fix) -> Verdict {
        let limit = if self.axes.is_some() { WORST } else { WORST_FIRST };
        if !fix.pos.is_valid() || !fix.accuracy.is_finite() || fix.accuracy > limit {
            return Verdict::Refused;
        }
        let origin = *self.origin.get_or_insert(fix.pos);
        let (x, y) = fix.pos.flat(origin);
        let noise = f64::from(fix.accuracy.max(3.0)).powi(2);
        let Some(axes) = &mut self.axes else {
            self.axes = Some([Axis::new(x, noise), Axis::new(y, noise)]);
            self.last_ms = ms;
            return Verdict::Good { pos: fix.pos, speed: 0.0 };
        };
        let dt = (ms - self.last_ms) as f64 / 1000.0;
        if dt <= 0.0 {
            return Verdict::Refused;
        }
        if dt > 20.0 {
            // After a tunnel the old direction means nothing.
            self.axes = Some([Axis::new(x, noise), Axis::new(y, noise)]);
            self.last_ms = ms;
            self.refused = 0;
            return Verdict::Good { pos: fix.pos, speed: f64::from(fix.speed.unwrap_or(0.0)) };
        }
        let jump = (x - axes[0].x).hypot(y - axes[1].x);
        if jump > self.top_speed * dt * 1.3 + f64::from(fix.accuracy) * 2.0 + 5.0 {
            self.refused += 1;
            // Several in a row mean that the filter is wrong and not the satellites.
            if self.refused >= 5 {
                self.reset();
            }
            return Verdict::Refused;
        }
        self.refused = 0;
        self.last_ms = ms;
        for (axis, value) in axes.iter_mut().zip([x, y]) {
            axis.predict(dt, 0.8);
            axis.correct(value, noise * 0.4);
        }
        let own = axes[0].v.hypot(axes[1].v);
        // The satellites measure speed on its own and well; the filter lags behind it.
        let speed = fix.speed.map_or(own, |s| f64::from(s) * 0.7 + own * 0.3);
        Verdict::Good { pos: Pos::from_flat(origin, (axes[0].x, axes[1].x)), speed: speed.min(self.top_speed) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(i: u64) -> f64 {
        let mut x = i.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678;
        x ^= x >> 31;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 29;
        (x % 2000) as f64 / 1000.0 - 1.0
    }

    #[test]
    fn a_noisy_line_stays_a_line() {
        let start = Pos::new(48.0, 11.0);
        let mut filter = Filter::new(9.0);
        let mut worst: f64 = 0.0;
        for i in 0..300u64 {
            let truth = start.moved(90.0, i as f64 * 3.0);
            let seen = truth.moved(0.0, noise(i) * 8.0).moved(90.0, noise(i + 999) * 8.0);
            let fix = Fix { pos: seen, alt: None, accuracy: 8.0, speed: Some(3.0) };
            let Verdict::Good { pos, speed } = filter.push(i as i64 * 1000, &fix) else { panic!("refused {i}") };
            if i > 20 {
                worst = worst.max(pos.distance(truth));
                assert!((speed - 3.0).abs() < 1.0, "{speed}");
            }
        }
        assert!(worst < 8.0, "{worst}");
    }

    #[test]
    fn refuses_jumps_and_poor_positions() {
        let start = Pos::new(48.0, 11.0);
        let mut filter = Filter::new(9.0);
        let fix = |pos, accuracy| Fix { pos, alt: None, accuracy, speed: None };
        assert_eq!(filter.push(0, &fix(start, 30.0)), Verdict::Refused);
        assert!(matches!(filter.push(1000, &fix(start, 5.0)), Verdict::Good { .. }));
        assert_eq!(filter.push(2000, &fix(start.moved(10.0, 400.0), 5.0)), Verdict::Refused);
        assert_eq!(filter.push(2000, &fix(Pos::default(), 5.0)), Verdict::Refused);
        assert!(matches!(filter.push(3000, &fix(start.moved(10.0, 6.0), 5.0)), Verdict::Good { .. }));
        // The runner took a train: after a few refusals the new place is accepted.
        let far = start.moved(10.0, 5000.0);
        let taken = (4..14).filter(|s| filter.push(s * 1000, &fix(far, 5.0)) != Verdict::Refused).count();
        assert!(taken >= 4, "{taken}");
    }
}
