// SPDX-License-Identifier: Apache-2.0
//! Every effect a mission can ask for, made from noise and tones. The names are listed in
//! `paceborne_story::library::SFX`.

use crate::synth::{fade, level, pluck, render, room, samples, sine, Filter, Noise, Stereo};
use std::f32::consts::TAU;

pub struct Effect {
    pub sound: Stereo,
    /// The next line may begin after this many seconds, over the rest of the effect.
    pub then: f32,
}

fn effect(sound: Stereo, peak: f32, then: f32) -> Option<Effect> {
    Some(Effect { sound: level(sound, peak), then })
}

pub fn make(name: &str) -> Option<Effect> {
    match name {
        "radio-on" => effect(radio(true), 0.3, 0.42),
        "radio-off" => effect(radio(false), 0.3, 0.4),
        "static" => effect(static_noise(), 0.22, 0.85),
        "door" => effect(room(door(), 0.5, 0.5), 0.6, 1.0),
        "gate" => effect(room(gate(), 0.6, 0.9), 0.7, 1.3),
        "footsteps" => effect(room(footsteps(), 0.2, 0.3), 0.5, 1.6),
        "bell" => effect(bell(), 0.55, 1.8),
        "foghorn" => effect(room(foghorn(), 0.9, 1.8), 0.6, 2.4),
        "waves" => effect(waves(), 0.4, 2.0),
        "gulls" => effect(room(gulls(), 0.5, 0.9), 0.4, 1.5),
        "wind" => effect(wind(), 0.4, 1.8),
        "rain" => effect(rain(), 0.3, 1.5),
        "thunder" => effect(thunder(), 0.8, 2.0),
        "engine" => effect(engine(), 0.45, 1.6),
        "crash" => effect(room(crash(), 0.6, 0.8), 0.8, 1.2),
        "flare" => effect(room(flare(), 0.6, 1.4), 0.6, 1.6),
        "drift-far" => effect(room(drift(false), 1.2, 2.2), 0.35, 2.5),
        "drift-near" => effect(room(drift(true), 0.7, 0.9), 0.65, 1.8),
        "cheer" => effect(room(cheer(), 0.5, 0.8), 0.45, 1.5),
        "heartbeat" => effect(heartbeat(), 0.7, 1.7),
        _ => None,
    }
}

fn radio(on: bool) -> Stereo {
    let mut noise = Noise::new(11);
    let mut band = Filter::default().band(1900.0, 0.8);
    render(0.5, |t| {
        let click = pluck(t - 0.01, 0.0005, 0.006) * sine(1400.0, t) + pluck(t - 0.03, 0.0005, 0.004) * 0.6;
        let hiss = band.run(noise.next()) * fade(t - 0.03, 0.34, 0.01, if on { 0.3 } else { 0.12 }) * 0.8;
        // Two notes: up when it opens, down when it closes.
        let (a, b) = if on { (620.0, 930.0) } else { (930.0, 620.0) };
        let tone = sine(a, t) * fade(t - 0.1, 0.1, 0.01, 0.03) + sine(b, t) * fade(t - 0.21, 0.13, 0.01, 0.06);
        let x = click + hiss + tone * 0.45;
        (x, x)
    })
}

fn static_noise() -> Stereo {
    let mut noise = Noise::new(5);
    let mut slow = Noise::new(8);
    let mut band = Filter::default().band(2200.0, 0.5);
    let (mut gate, mut hold) = (1.0, 0);
    render(0.9, |t| {
        if hold == 0 {
            hold = samples(slow.between(0.01, 0.07));
            gate = slow.between(0.2, 1.0);
        }
        hold -= 1;
        let crackle = if slow.next() > 0.9992 { 3.0 } else { 0.0 };
        let click = pluck(t - 0.35, 0.001, 0.012) * 2.0 * sine(900.0, t);
        let x = (band.run(noise.next()) * gate + crackle * noise.next() * 0.2 + click) * fade(t, 0.9, 0.03, 0.15);
        (x, x)
    })
}

fn door() -> Stereo {
    let mut noise = Noise::new(3);
    let mut low = Filter::default().low(260.0, 1.2);
    let mut creak = Filter::default().band(720.0, 9.0);
    let mut phase = 0.0f32;
    render(1.5, |t| {
        // The hinge sticks and slips, faster and then slower.
        phase += (38.0 + 30.0 * (t * 4.1).sin()) / crate::synth::RATE;
        let slip = if phase.fract() < 0.03 { 1.0 } else { 0.0 };
        let hinge = creak.run(slip * noise.next()) * fade(t - 0.05, 0.75, 0.1, 0.2) * 2.2;
        let slam =
            low.run(noise.next()) * pluck(t - 0.95, 0.002, 0.09) * 3.0 + sine(72.0, t) * pluck(t - 0.95, 0.003, 0.1);
        let latch = pluck(t - 1.04, 0.0005, 0.01) * sine(2100.0, t) * 0.5;
        (hinge * 0.9 + slam + latch, hinge * 0.6 + slam + latch)
    })
}

fn metal(t: f32, base: f32, decay: f32) -> f32 {
    [(1.0, 1.0), (2.32, 0.7), (3.87, 0.5), (5.11, 0.35), (6.79, 0.25)]
        .iter()
        .map(|(ratio, gain)| sine(base * ratio, t) * gain * pluck(t, 0.001, decay / ratio.sqrt()))
        .sum()
}

fn gate() -> Stereo {
    let mut noise = Noise::new(23);
    let mut scrape = Filter::default().band(1250.0, 3.0);
    render(1.6, |t| {
        let drag = scrape.run(noise.next()) * (0.5 + 0.5 * sine(17.0, t)) * fade(t, 0.8, 0.1, 0.1) * 0.8;
        let clang = metal(t - 0.8, 176.0, 0.45) + metal(t - 0.86, 233.0, 0.3) * 0.5;
        let thud = sine(58.0, t) * pluck(t - 0.8, 0.002, 0.12) * 1.4;
        (drag * 0.7 + clang + thud, drag + clang * 0.9 + thud)
    })
}

fn step_sound(t: f32, noise: f32, filter: &mut Filter) -> f32 {
    filter.run(noise) * (pluck(t, 0.003, 0.03) + 0.6 * pluck(t - 0.07, 0.006, 0.04)) * 3.0
        + sine(85.0, t) * pluck(t, 0.002, 0.03)
}

fn footsteps() -> Stereo {
    let mut noise = Noise::new(31);
    let mut grit = Filter::default().band(1500.0, 0.7);
    render(2.2, |t| {
        let n = (t / 0.36).floor();
        let x = step_sound(t - n * 0.36, noise.next(), &mut grit) * (0.6 + 0.4 * (n * 1.7).sin().abs());
        let side = if n as i32 % 2 == 0 { 0.65 } else { 0.35 };
        (x * (1.0 - side) * 2.0, x * side * 2.0)
    })
}

/// Partials of a cast bell: hum, prime, tierce, quint, nominal and above.
fn bell() -> Stereo {
    let strike = |t: f32, side: f32| -> f32 {
        [
            (0.5, 0.6, 4.0),
            (1.0, 0.9, 2.8),
            (1.19, 0.7, 2.2),
            (1.5, 0.35, 1.6),
            (2.0, 0.8, 1.4),
            (2.66, 0.3, 0.8),
            (4.1, 0.2, 0.4),
        ]
        .iter()
        .map(|(ratio, gain, decay)| {
            let hz = 294.0 * ratio * (1.0 + side * 0.0012);
            sine(hz, t) * gain * pluck(t, 0.002, *decay)
        })
        .sum()
    };
    render(5.0, |t| {
        let at = |side| (0..3).map(|n| strike(t - n as f32 * 0.95, side)).sum::<f32>() * fade(t, 5.0, 0.001, 1.2);
        (at(-1.0), at(1.0))
    })
}

fn foghorn() -> Stereo {
    let mut low = Filter::default().low(420.0, 1.1);
    let mut breath = Noise::new(9);
    render(3.2, |t| {
        let push = fade(t, 2.6, 0.25, 0.5);
        let hz = 87.3 * (1.0 - 0.02 * (-t * 5.0).exp()) * if t > 2.1 { 1.0 - (t - 2.1) * 0.09 } else { 1.0 };
        let saw = |hz: f32| 2.0 * (hz * t).fract() - 1.0;
        let x = low.run(saw(hz) + 0.7 * saw(hz * 1.005) + 0.5 * saw(hz * 1.5) + breath.next() * 0.15) * push;
        (x, x * 0.92)
    })
}

fn waves() -> Stereo {
    let (mut a, mut b) = (Noise::new(41), Noise::new(42));
    let mut f = [Filter::default(); 2];
    render(7.0, |t| {
        let swell = (0.5 - 0.5 * (TAU * (t - 0.4) / 3.4).cos()).powf(1.6);
        for (i, f) in f.iter_mut().enumerate() {
            *f = f.low(350.0 + 2600.0 * swell + 150.0 * i as f32, 0.6);
        }
        let edge = fade(t, 7.0, 0.6, 1.5);
        (f[0].run(a.next()) * (0.15 + swell) * edge, f[1].run(b.next()) * (0.15 + swell) * edge)
    })
}

fn gulls() -> Stereo {
    let calls = [(0.0, 1.0, 0.3), (0.42, 0.93, 0.35), (0.8, 0.88, 0.4), (1.5, 1.2, 0.7), (1.8, 1.12, 0.75)];
    let mut phase = 0.0f32;
    render(2.6, |t| {
        let (mut l, mut r) = (0.0, 0.0);
        for (start, pitch, side) in calls {
            let x = (t - start) / 0.32;
            if !(0.0..1.0).contains(&x) {
                continue;
            }
            // Up at once, then a long way down, with a rough edge.
            let hz = pitch * (1150.0 + 750.0 * (x * 9.0).min(1.0) - 650.0 * x) * (1.0 + 0.03 * sine(38.0, t));
            phase = (phase + hz / crate::synth::RATE).fract();
            let v = (TAU * phase).sin() + 0.5 * (2.0 * TAU * phase).sin() + 0.3 * (3.0 * TAU * phase).sin();
            let v = v * fade(x, 1.0, 0.06, 0.4);
            l += v * (1.0 - side);
            r += v * side;
        }
        (l, r)
    })
}

fn wind() -> Stereo {
    let (mut a, mut b) = (Noise::new(51), Noise::new(52));
    let mut f = [Filter::default(); 4];
    render(7.0, |t| {
        let gust = 0.5 + 0.3 * (t * 1.1).sin() + 0.2 * (t * 2.7 + 1.0).sin();
        for (i, f) in f.iter_mut().enumerate() {
            let hz = if i < 2 { 260.0 + 300.0 * gust } else { 640.0 + 420.0 * gust };
            *f = f.band(hz * (1.0 + 0.06 * (i % 2) as f32), if i < 2 { 1.5 } else { 7.0 });
        }
        let edge = fade(t, 7.0, 0.7, 2.0) * (0.25 + gust);
        let (x, y) = (a.next(), b.next());
        ((f[0].run(x) + f[2].run(x) * 0.7) * edge, (f[1].run(y) + f[3].run(y) * 0.7) * edge)
    })
}

fn rain() -> Stereo {
    let (mut a, mut b) = (Noise::new(61), Noise::new(62));
    let mut f = [Filter::default().high(1800.0, 0.6), Filter::default().high(2100.0, 0.6)];
    let (mut drop_l, mut drop_r) = (0.0, 0.0);
    render(6.0, |t| {
        if a.next() > 0.9985 {
            drop_l = 1.6;
        }
        if b.next() > 0.9985 {
            drop_r = 1.6;
        }
        (drop_l, drop_r) = (drop_l * 0.985, drop_r * 0.985);
        let edge = fade(t, 6.0, 0.8, 1.5);
        (f[0].run(a.next()) * (0.4 + drop_l) * edge, f[1].run(b.next()) * (0.4 + drop_r) * edge)
    })
}

fn thunder() -> Stereo {
    let (mut a, mut b) = (Noise::new(71), Noise::new(72));
    let mut f = [Filter::default(); 2];
    render(5.0, |t| {
        let roll = pluck(t - 0.1, 0.02, 0.5)
            + 0.7 * pluck(t - 0.55, 0.05, 0.6)
            + 0.6 * pluck(t - 1.3, 0.2, 0.8)
            + 0.4 * pluck(t - 2.2, 0.3, 0.9);
        let hz = 90.0 + 1500.0 * (-t * 3.0).exp();
        f = f.map(|f| f.low(hz, 0.7));
        let edge = fade(t, 5.0, 0.001, 1.5) * roll;
        (f[0].run(a.next()) * edge, f[1].run(b.next()) * edge)
    })
}

fn engine() -> Stereo {
    let mut noise = Noise::new(81);
    let mut low = Filter::default().low(700.0, 0.8);
    let mut phase = 0.0f32;
    render(4.0, |t| {
        phase += (24.0 + 9.0 * (t * 0.8).min(1.0)) / crate::synth::RATE;
        let beat = (-(phase.fract()) * 7.0).exp() * (1.0 + 0.25 * sine(0.5, phase));
        let x = low.run(beat * (sine(66.0, t) + noise.next() * 0.7)) * fade(t, 4.0, 0.4, 1.0);
        (x, x * 0.85)
    })
}

fn crash() -> Stereo {
    let mut noise = Noise::new(91);
    let mut rnd = Noise::new(92);
    let bits: Vec<(f32, f32, f32)> =
        (0..22).map(|_| (rnd.between(0.0, 0.7), rnd.between(700.0, 4200.0), rnd.between(0.2, 0.8))).collect();
    let mut body = Filter::default().low(900.0, 0.7);
    render(1.6, |t| {
        let boom = body.run(noise.next()) * pluck(t, 0.002, 0.16) * 3.0;
        let (mut l, mut r) = (boom, boom);
        for (at, hz, side) in &bits {
            let x = sine(*hz, t) * pluck(t - at, 0.0008, 0.05) * 0.35;
            l += x * (1.0 - side);
            r += x * side;
        }
        (l, r)
    })
}

fn flare() -> Stereo {
    let mut noise = Noise::new(101);
    let mut hiss = Filter::default();
    let mut boom = Filter::default().low(300.0, 0.8);
    render(3.4, |t| {
        hiss = hiss.band(900.0 + 2300.0 * (t / 1.1).min(1.0), 1.3);
        let rise = hiss.run(noise.next()) * fade(t, 1.3, 0.03, 0.4) * 1.2;
        let pop = boom.run(noise.next()) * pluck(t - 1.35, 0.002, 0.2) * 4.0;
        let burn = hiss.run(noise.next()) * fade(t - 1.45, 1.9, 0.1, 1.5) * 0.25;
        let pan = (t / 1.3).min(1.0) * 0.4;
        let x = rise + pop + burn;
        (x * (0.7 - pan * 0.5), x * (0.5 + pan))
    })
}

/// A voice without words: a rough tone and breath through two resonances of the mouth.
struct Throat {
    noise: Noise,
    mouth: [Filter; 2],
    phase: f32,
}

impl Throat {
    fn new(seed: u32) -> Throat {
        Throat { noise: Noise::new(seed), mouth: [Filter::default(); 2], phase: 0.0 }
    }

    fn sound(&mut self, hz: f32, open: f32, breath: f32) -> f32 {
        self.phase = (self.phase + hz * (1.0 + self.noise.next() * 0.35) / crate::synth::RATE).fract();
        let tone = (1.0 - 2.0 * self.phase) * (1.0 - breath) + self.noise.next() * breath * 1.4;
        self.mouth[0] = self.mouth[0].band(330.0 + 420.0 * open, 5.0);
        self.mouth[1] = self.mouth[1].band(900.0 + 500.0 * open, 6.0);
        self.mouth[0].run(tone) + self.mouth[1].run(tone) * 0.6
    }
}

/// Many of them far away, slow as a tide, or a few close by and awake.
fn drift(near: bool) -> Stereo {
    let count = if near { 4 } else { 9 };
    let length = if near { 2.6 } else { 5.5 };
    let mut rnd = Noise::new(if near { 7 } else { 77 });
    let mut all: Vec<(Throat, f32, f32, f32, f32)> = (0..count)
        .map(|i| {
            let hz = if near { rnd.between(95.0, 190.0) } else { rnd.between(80.0, 230.0) };
            let start = if near { i as f32 * 0.3 } else { rnd.between(0.0, 2.2) };
            (Throat::new(200 + i), hz, start, rnd.between(0.1, 0.9), rnd.between(0.7, 1.3))
        })
        .collect();
    render(length, |t| {
        let (mut l, mut r) = (0.0, 0.0);
        for (throat, hz, start, side, speed) in &mut all {
            let (long, x) = if near { (1.3, (t - *start) * *speed) } else { (3.0, (t - *start) * *speed) };
            if !(0.0..long).contains(&x) {
                continue;
            }
            let rise = (x / long * std::f32::consts::PI).sin();
            let pitch = *hz * if near { 1.0 + 0.55 * rise } else { 1.0 + 0.12 * rise };
            let v = throat.sound(pitch, rise, if near { 0.35 } else { 0.6 }) * fade(x, long, long * 0.25, long * 0.45);
            l += v * (1.0 - *side);
            r += v * *side;
        }
        (l, r)
    })
}

fn cheer() -> Stereo {
    let mut rnd = Noise::new(55);
    let mut all: Vec<(Throat, f32, f32, f32)> = (0..11)
        .map(|i| (Throat::new(300 + i), rnd.between(150.0, 380.0), rnd.between(0.0, 0.5), rnd.between(0.1, 0.9)))
        .collect();
    let mut hands = Noise::new(56);
    let mut clap = Filter::default().band(1600.0, 0.9);
    render(2.8, |t| {
        let (mut l, mut r) = (0.0, 0.0);
        for (throat, hz, start, side) in &mut all {
            let x = t - *start;
            let v = throat.sound(*hz * (1.0 + 0.3 * pluck(x, 0.25, 0.6)), 1.0, 0.25) * fade(x, 1.9, 0.12, 0.9);
            l += v * (1.0 - *side);
            r += v * *side;
        }
        let beat = pluck((t * 5.3).fract() / 5.3, 0.001, 0.02) + pluck((t * 6.7).fract() / 6.7, 0.001, 0.02);
        let c = clap.run(hands.next()) * beat * fade(t - 0.3, 2.4, 0.3, 1.0) * 1.5;
        (l + c, r + c * 0.8)
    })
}

fn heartbeat() -> Stereo {
    render(1.8, |t| {
        let beat = |t: f32| {
            let thump = |t: f32, hz: f32| {
                (TAU * (hz * t + 1.1 * (1.0 - (-t.max(0.0) * 28.0).exp()))).sin() * pluck(t, 0.006, 0.055)
            };
            thump(t, 48.0) + 0.65 * thump(t - 0.24, 56.0)
        };
        let x = beat(t - 0.02) + beat(t - 0.9);
        (x, x)
    })
}

/// Shuffling steps and breath behind the runner, to be repeated for as long as a chase lasts.
pub fn pursuit() -> Stereo {
    const LENGTH: f32 = 4.0;
    let mut noise = Noise::new(400);
    let mut feet =
        [Filter::default().band(900.0, 0.8), Filter::default().band(1300.0, 0.8), Filter::default().band(700.0, 0.8)];
    let mut throats = [Throat::new(401), Throat::new(402)];
    // Every part repeats a whole number of times, so the loop has no seam.
    let sound = render(LENGTH, |t| {
        let (mut l, mut r) = (0.0, 0.0);
        for (i, (per_loop, side)) in [(10.0, 0.25), (8.0, 0.75), (13.0, 0.5)].iter().enumerate() {
            let gap = LENGTH / per_loop;
            let x = step_sound((t + i as f32 * 0.11).rem_euclid(gap), noise.next(), &mut feet[i]);
            l += x * (1.0 - side);
            r += x * side;
        }
        for (i, throat) in throats.iter_mut().enumerate() {
            let gap = LENGTH / [3.0, 2.0][i];
            let x = (t + i as f32 * 0.5).rem_euclid(gap);
            let v = throat.sound([128.0, 96.0][i], (x * 3.0).sin().abs(), 0.6) * fade(x, 0.85, 0.2, 0.4) * 0.9;
            l += v * [0.3, 0.7][i];
            r += v * [0.7, 0.3][i];
        }
        (l, r)
    });
    level(sound, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_can_be_made() {
        for name in paceborne_story::library::SFX {
            let e = make(name).unwrap_or_else(|| panic!("no effect {name}"));
            let peak = e.sound.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!((0.1..=0.9).contains(&peak), "{name} {peak}");
            assert!(e.sound.iter().all(|x| x.is_finite()));
            assert!(samples(e.then) * 2 <= e.sound.len(), "{name}");
            let end = e.sound[e.sound.len() - 200..].iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(end < 0.05, "{name} ends with a click: {end}");
        }
        assert!(make("nothing").is_none());
        assert_eq!(pursuit().len(), samples(4.0) * 2);
    }
}
