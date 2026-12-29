// SPDX-License-Identifier: Apache-2.0
//! Small parts that the effects and the music are built from.

use std::f32::consts::TAU;

pub const RATE: f32 = crate::RATE as f32;

pub fn samples(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(seed.wrapping_mul(2_654_435_761) | 1)
    }

    /// -1 to 1
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (self.next() * 0.5 + 0.5) * (to - from)
    }
}

/// A second-order filter after the Audio EQ Cookbook by Robert Bristow-Johnson.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Filter {
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    pub fn low(mut self, hz: f32, q: f32) -> Filter {
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let alpha = s / (2.0 * q);
        self.set([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]);
        self
    }

    pub fn high(mut self, hz: f32, q: f32) -> Filter {
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let alpha = s / (2.0 * q);
        self.set([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]);
        self
    }

    pub fn band(mut self, hz: f32, q: f32) -> Filter {
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let alpha = s / (2.0 * q);
        self.set([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * c, 1.0 - alpha]);
        self
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Rises for `attack` seconds, then falls so that a third is left after each `decay`.
pub fn pluck(t: f32, attack: f32, decay: f32) -> f32 {
    if t < 0.0 {
        0.0
    } else {
        (t / attack.max(1e-4)).min(1.0) * (-(t - attack).max(0.0) / decay).exp()
    }
}

/// 1 inside, with soft edges.
pub fn fade(t: f32, length: f32, edge_in: f32, edge_out: f32) -> f32 {
    let x = (t / edge_in.max(1e-4)).min((length - t) / edge_out.max(1e-4)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn sine(hz: f32, t: f32) -> f32 {
    (TAU * (hz * t).fract()).sin()
}

/// Left and right in turn.
pub type Stereo = Vec<f32>;

pub fn render(seconds: f32, mut f: impl FnMut(f32) -> (f32, f32)) -> Stereo {
    let mut out = Vec::with_capacity(samples(seconds) * 2);
    for i in 0..samples(seconds) {
        let (l, r) = f(i as f32 / RATE);
        out.extend([l, r]);
    }
    out
}

/// Scales the loudest sample to `peak`.
pub fn level(mut sound: Stereo, peak: f32) -> Stereo {
    let max = sound.iter().fold(0.0f32, |m, x| m.max(x.abs())).max(1e-6);
    sound.iter_mut().for_each(|x| *x *= peak / max);
    sound
}

/// A few decaying echoes on both sides, for size.
pub fn room(mut sound: Stereo, amount: f32, seconds: f32) -> Stereo {
    let dry = sound.len();
    sound.resize(dry + samples(seconds) * 2, 0.0);
    // Comb filters of unequal lengths, crossing the sides.
    let mut wet = vec![0.0; sound.len()];
    for (ms, side) in [(29.7, 0), (37.1, 1), (41.1, 0), (43.7, 1), (53.3, 0), (59.9, 1)] {
        let d = samples(ms / 1000.0);
        let back = 0.001f32.powf(ms / 1000.0 / seconds);
        let mut line = vec![0.0f32; d];
        let mut dull = 0.0;
        for (i, frame) in sound.chunks(2).enumerate() {
            let out = line[i % d];
            dull += (out - dull) * 0.45;
            line[i % d] = (frame[0] + frame[1]) * 0.5 + dull * back;
            wet[i * 2 + side] += out;
            wet[i * 2 + 1 - side] += out * 0.35;
        }
    }
    sound.iter_mut().zip(wet).for_each(|(s, w)| *s += w * amount * 0.25);
    sound
}
