// SPDX-License-Identifier: Apache-2.0
//! Short pieces that lie under the voices. Each is a list of chords and a melody, played by a soft
//! pad, a plucked string and a low drum, all made by code.

use crate::synth::{fade, level, pluck, render, room, samples, sine, Noise, Stereo, RATE};

struct Piece {
    /// Seconds for each chord.
    bar: f32,
    chords: &'static [&'static [i8]],
    /// (bar, part of the bar, note)
    melody: &'static [(u8, f32, i8)],
    pad: f32,
    drum: f32,
    peak: f32,
}

// Notes are half steps from A3.
const PIECES: [(&str, Piece); 6] = [
    (
        "theme",
        Piece {
            bar: 3.0,
            chords: &[
                &[-12, 0, 3, 7],
                &[-16, -4, 0, 3],
                &[-9, -2, 3, 7],
                &[-14, -2, 2, 5],
                &[-12, 0, 3, 7],
                &[-12, 0, 3, 7],
            ],
            melody: &[
                (0, 0.0, 12),
                (0, 0.5, 15),
                (0, 0.75, 14),
                (1, 0.0, 12),
                (1, 0.5, 7),
                (2, 0.0, 10),
                (2, 0.5, 15),
                (2, 0.75, 17),
                (3, 0.0, 14),
                (3, 0.5, 10),
                (4, 0.0, 12),
            ],
            pad: 0.8,
            drum: 0.0,
            peak: 0.30,
        },
    ),
    (
        "calm",
        Piece {
            bar: 3.6,
            chords: &[&[-9, -2, 3, 7], &[-12, 0, 3, 7], &[-16, -4, 0, 8], &[-14, -2, 2, 5], &[-9, -2, 3, 7]],
            melody: &[
                (0, 0.25, 15),
                (1, 0.0, 12),
                (1, 0.5, 14),
                (2, 0.25, 12),
                (3, 0.0, 10),
                (3, 0.5, 9),
                (4, 0.0, 10),
            ],
            pad: 1.0,
            drum: 0.0,
            peak: 0.24,
        },
    ),
    (
        "tension",
        Piece {
            bar: 2.4,
            chords: &[
                &[-24, -12, -5],
                &[-24, -11, -5],
                &[-24, -12, -4],
                &[-24, -13, -5],
                &[-24, -12, -5],
                &[-24, -11, -4],
            ],
            melody: &[(1, 0.5, 1), (3, 0.5, 3), (5, 0.5, 1)],
            pad: 1.0,
            drum: 0.5,
            peak: 0.30,
        },
    ),
    (
        "chase",
        Piece {
            bar: 1.6,
            chords: &[
                &[-24, -12, -5, 3],
                &[-24, -12, -5, 3],
                &[-28, -16, -4, 3],
                &[-26, -14, -2, 2],
                &[-24, -12, -5, 3],
                &[-24, -12, -5, 3],
                &[-21, -9, -2, 7],
                &[-26, -14, -2, 5],
                &[-24, -12, -5, 3],
            ],
            melody: &[
                (0, 0.0, 3),
                (1, 0.0, 7),
                (2, 0.0, 8),
                (3, 0.0, 5),
                (4, 0.0, 3),
                (5, 0.0, 12),
                (6, 0.0, 10),
                (7, 0.0, 5),
            ],
            pad: 0.6,
            drum: 1.0,
            peak: 0.34,
        },
    ),
    (
        "hope",
        Piece {
            bar: 2.8,
            chords: &[
                &[-9, -2, 3, 7],
                &[-14, -2, 2, 5],
                &[-12, 0, 3, 7],
                &[-16, -4, 3, 8],
                &[-9, -2, 3, 7],
                &[-9, 3, 7, 10],
            ],
            melody: &[
                (0, 0.0, 7),
                (0, 0.5, 10),
                (0, 0.75, 15),
                (1, 0.0, 14),
                (1, 0.5, 10),
                (2, 0.0, 12),
                (2, 0.5, 15),
                (2, 0.75, 19),
                (3, 0.0, 20),
                (3, 0.5, 15),
                (4, 0.0, 19),
                (4, 0.5, 22),
                (5, 0.0, 22),
            ],
            pad: 0.9,
            drum: 0.0,
            peak: 0.32,
        },
    ),
    (
        "loss",
        Piece {
            bar: 4.0,
            chords: &[&[-12, 0, 3, 7], &[-17, -5, 0, 5], &[-19, -7, 0, 3], &[-17, -5, -1, 2], &[-12, 0, 3, 7]],
            melody: &[(0, 0.25, 12), (1, 0.0, 8), (1, 0.5, 7), (2, 0.25, 3), (3, 0.0, 2), (4, 0.0, 0)],
            pad: 1.0,
            drum: 0.0,
            peak: 0.24,
        },
    ),
];

fn hz(note: i8) -> f32 {
    220.0 * 2f32.powf(f32::from(note) / 12.0)
}

pub fn make(name: &str) -> Option<Stereo> {
    let piece = &PIECES.iter().find(|p| p.0 == name)?.1;
    let length = piece.bar * piece.chords.len() as f32 + 1.5;
    let mut out = vec![0.0; samples(length) * 2];
    for (bar, chord) in piece.chords.iter().enumerate() {
        for (i, note) in chord.iter().enumerate() {
            let side = 0.3 + 0.4 * (i as f32 / chord.len().max(2) as f32);
            pad(&mut out, bar as f32 * piece.bar, piece.bar + 1.2, hz(*note), side, piece.pad * 0.16);
        }
    }
    for (n, (bar, part, note)) in piece.melody.iter().enumerate() {
        let at = (f32::from(*bar) + part) * piece.bar;
        string(&mut out, at, hz(*note), if n % 2 == 0 { 0.4 } else { 0.6 }, 0.5, n as u32);
    }
    if piece.drum > 0.0 {
        for beat in 0..(piece.chords.len() * 4) {
            let strong = if beat % 4 == 0 { 1.0 } else { 0.5 };
            drum(&mut out, beat as f32 * piece.bar / 4.0, piece.drum * strong * 0.8);
        }
    }
    let mut out = room(out, 0.7, 1.4);
    let all = out.len() as f32 / 2.0 / RATE;
    for (i, frame) in out.chunks_mut(2).enumerate() {
        let edge = fade(i as f32 / RATE, all, 0.05, 2.0);
        frame.iter_mut().for_each(|x| *x *= edge);
    }
    Some(level(out, piece.peak))
}

fn add(out: &mut Stereo, at: f32, sound: &Stereo) {
    let from = samples(at) * 2;
    for (a, b) in out.iter_mut().skip(from).zip(sound) {
        *a += b;
    }
}

fn pad(out: &mut Stereo, at: f32, length: f32, hz: f32, side: f32, gain: f32) {
    let sound = render(length, |t| {
        let push = fade(t, length, length * 0.3, length * 0.4) * gain;
        // A few soft overtones, each side a little out of tune with the other.
        let tone =
            |hz: f32| sine(hz, t) + 0.35 * sine(hz * 2.0, t) + 0.12 * sine(hz * 3.0, t) + 0.05 * sine(hz * 4.0, t);
        (tone(hz * 0.9985) * push * (1.0 - side) * 2.0, tone(hz * 1.0015) * push * side * 2.0)
    });
    add(out, at, &sound);
}

/// A plucked string after Karplus and Strong.
fn string(out: &mut Stereo, at: f32, hz: f32, side: f32, gain: f32, seed: u32) {
    let mut noise = Noise::new(900 + seed);
    let length = (RATE / hz) as usize;
    let mut line: Vec<f32> = (0..length).map(|_| noise.next()).collect();
    // A softer start than bare noise.
    for _ in 0..3 {
        for i in 0..length {
            line[i] = (line[i] + line[(i + 1) % length]) / 2.0;
        }
    }
    let mut i = 0;
    let sound = render(2.4, |t| {
        let x = line[i];
        let next = (i + 1) % length;
        line[i] = (line[i] * 0.52 + line[next] * 0.48) * 0.997;
        i = next;
        let x = x * gain * fade(t, 2.4, 0.004, 0.5);
        (x * (1.0 - side) * 2.0, x * side * 2.0)
    });
    add(out, at, &sound);
}

fn drum(out: &mut Stereo, at: f32, gain: f32) {
    let sound = render(0.4, |t| {
        let x = sine(52.0 + 40.0 * (-t * 40.0).exp(), t) * pluck(t, 0.003, 0.09) * gain;
        (x, x)
    });
    add(out, at, &sound);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_can_be_played() {
        for name in paceborne_story::library::MUSIC {
            let sound = make(name).unwrap_or_else(|| panic!("no music {name}"));
            assert!(sound.iter().all(|x| x.is_finite() && x.abs() < 0.5), "{name}");
            let seconds = sound.len() as f32 / 2.0 / RATE;
            assert!((10.0..30.0).contains(&seconds), "{name} {seconds}");
        }
        assert!(make("nothing").is_none());
    }
}
