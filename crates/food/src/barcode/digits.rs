// SPDX-License-Identifier: Apache-2.0
//! From the widths of bars and spaces to digits.

use super::{expand, right};

/// The widths of the four parts of each digit in modules. The left half of a code uses them as they
/// are or read backwards, and the choice for each place carries one digit more.
pub const PARTS: [[u8; 4]; 10] = [
    [3, 2, 1, 1],
    [2, 2, 2, 1],
    [2, 1, 2, 2],
    [1, 4, 1, 1],
    [1, 1, 3, 2],
    [1, 2, 3, 1],
    [1, 1, 1, 4],
    [1, 3, 1, 2],
    [1, 2, 1, 3],
    [3, 1, 1, 2],
];
/// Which of the six left places are read backwards for each first digit of an EAN-13. A UPC-E has it
/// the other way round for its check digit.
pub const BACKWARDS: [[u8; 6]; 10] = [
    [0, 0, 0, 0, 0, 0],
    [0, 0, 1, 0, 1, 1],
    [0, 0, 1, 1, 0, 1],
    [0, 0, 1, 1, 1, 0],
    [0, 1, 0, 0, 1, 1],
    [0, 1, 1, 0, 0, 1],
    [0, 1, 1, 1, 0, 0],
    [0, 1, 0, 1, 0, 1],
    [0, 1, 0, 1, 1, 0],
    [0, 1, 1, 0, 1, 0],
];
pub const BACKWARDS_E0: [u8; 6] = [0, 0, 0, 1, 1, 1];

/// Light space beside a code, in modules. The standard asks for 7 and more.
const QUIET: f32 = 4.5;
/// How far the parts of a digit may be from the table, as a sum of squares. Two digits are 2 apart, so
/// 0.5 is half way.
const FAR: f32 = 0.6;
const FAR_ON_AVERAGE: f32 = 0.22;

pub struct Code {
    pub digits: String,
    pub short: bool,
}

struct Shape {
    /// Digits on the left and on the right of the middle.
    halves: (usize, usize),
    /// Parts in the middle and at the end that are one module each.
    middle: usize,
    end: usize,
}

const EAN_13: Shape = Shape { halves: (6, 6), middle: 5, end: 3 };
const EAN_8: Shape = Shape { halves: (4, 4), middle: 5, end: 3 };
const UPC_E: Shape = Shape { halves: (6, 0), middle: 0, end: 6 };

impl Shape {
    fn parts(&self) -> usize {
        3 + self.middle + self.end + 4 * (self.halves.0 + self.halves.1)
    }

    fn modules(&self) -> usize {
        3 + self.middle + self.end + 7 * (self.halves.0 + self.halves.1)
    }
}

/// The first code on a line. `widths` begins and ends with a space.
pub fn find(widths: &[f32]) -> Option<Code> {
    for shape in [EAN_13, EAN_8, UPC_E] {
        let n = shape.parts();
        for start in (1..).step_by(2).take_while(|s| s + n < widths.len()) {
            let code = &widths[start..start + n];
            let module = code.iter().sum::<f32>() / shape.modules() as f32;
            if module < 0.8 || widths[start - 1] < module * QUIET || widths[start + n] < module * QUIET {
                continue;
            }
            let turned: Vec<f32> = code.iter().rev().copied().collect();
            if let Some(found) = decode(&shape, code, module).or_else(|| decode(&shape, &turned, module)) {
                return Some(found);
            }
        }
    }
    None
}

fn decode(shape: &Shape, code: &[f32], module: f32) -> Option<Code> {
    let (left, right_half) = shape.halves;
    let middle = 3 + left * 4;
    let second = middle + shape.middle;
    let end = second + right_half * 4;
    // Ink that ran makes all bars wider and all spaces narrower by the same bit.
    let guards = || (0..3).chain(middle..second).chain(end..code.len());
    let mean = |odd: usize| {
        let (sum, n) = guards().filter(|i| i % 2 == odd).fold((0.0, 0.0), |(s, n), i| (s + code[i], n + 1.0));
        sum / n
    };
    let ink = (mean(0) - mean(1)) / 2.0;
    let width = |i: usize| (code[i] + if i % 2 == 0 { -ink } else { ink }) / module;
    if ink.abs() > module * 0.6 || guards().any(|i| !(0.45..=1.6).contains(&width(i))) {
        return None;
    }
    let mut far = 0.0;
    let mut digits = String::new();
    let mut backwards = [0u8; 6];
    for place in 0..left + right_half {
        let at = if place < left { 3 + place * 4 } else { second + (place - left) * 4 };
        let (digit, back, off) = digit([width(at), width(at + 1), width(at + 2), width(at + 3)]);
        far += off;
        if off > FAR || (back && place >= left) {
            return None;
        }
        if let Some(b) = backwards.get_mut(place).filter(|_| place < left) {
            *b = back.into();
        }
        digits.push(char::from(b'0' + digit));
    }
    if far > FAR_ON_AVERAGE * (left + right_half) as f32 {
        return None;
    }
    let (digits, short) = match (left, right_half) {
        (6, 6) => (format!("{}{digits}", BACKWARDS.iter().position(|b| *b == backwards)?), false),
        (4, 4) => (backwards == [0; 6]).then_some((digits, true))?,
        _ => {
            let way = |b: &[u8; 6]| (0..10).find(|n| if *n == 0 { BACKWARDS_E0 } else { BACKWARDS[*n] } == *b);
            let other = backwards.map(|b| 1 - b);
            // System 1 has the places of system 0 the other way round.
            let (system, check) = way(&other).map(|c| (0, c)).or_else(|| way(&backwards).map(|c| (1, c)))?;
            (format!("0{}", expand(&format!("{system}{digits}{check}"))?), true)
        }
    };
    right(&digits).then_some(Code { digits, short })
}

/// The digit nearest to four widths, whether it is read backwards, and how far away it is.
fn digit(parts: [f32; 4]) -> (u8, bool, f32) {
    let scale = 7.0 / parts.iter().sum::<f32>();
    let mut best = (0, false, f32::MAX);
    for (n, table) in PARTS.iter().enumerate() {
        for back in [false, true] {
            let off = (0..4).map(|i| parts[i] * scale - f32::from(table[if back { 3 - i } else { i }]));
            let off = off.map(|d| d * d).sum();
            if off < best.2 {
                best = (n as u8, back, off);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_that_of_the_standard() {
        let bits = [
            "0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111",
            "0001011",
        ];
        for (parts, bits) in PARTS.iter().zip(bits) {
            let made: String = parts.iter().zip(["0", "1", "0", "1"]).map(|(n, b)| b.repeat((*n).into())).collect();
            assert_eq!(made, bits);
        }
    }

    #[test]
    fn no_digit_backwards_is_another_forwards() {
        for (n, parts) in PARTS.iter().enumerate() {
            let p = parts.map(f32::from);
            assert_eq!(digit(p), (n as u8, false, 0.0));
            assert_eq!(digit([p[3], p[2], p[1], p[0]]), (n as u8, true, 0.0));
        }
    }
}
