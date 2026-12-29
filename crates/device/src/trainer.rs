// SPDX-License-Identifier: Apache-2.0
use crate::{Driver, Reading};
use serde::{Deserialize, Serialize};

/// The control point of the Fitness Machine Service.
pub const CONTROL: u16 = 0x2AD9;

const ASK: u8 = 0x00;
const POWER: u8 = 0x05;
const ROAD: u8 = 0x11;
const ANSWER: u8 = 0x80;

/// Rolling and air resistance of a road bike, in the units of the service: 0.004 and 0.51 kg/m.
const ROLLING: u8 = 40;
const AIR: u8 = 51;

/// What a trainer is told to do.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Load {
    /// The same watts at every cadence.
    Watts(u16),
    /// Like a road that climbs by so many per cent.
    Slope(f32),
}

impl Load {
    /// A machine is never asked for more than this.
    pub fn within(self) -> Load {
        match self {
            Load::Watts(w) => Load::Watts(w.clamp(30, 600)),
            Load::Slope(s) if s.is_finite() => Load::Slope(s.clamp(-10.0, 20.0)),
            Load::Slope(_) => Load::Slope(0.0),
        }
    }

    /// The step up or down that a button makes.
    pub fn step(self, up: bool) -> Load {
        let sign = if up { 1 } else { -1 };
        match self {
            Load::Watts(w) => Load::Watts((i32::from(w) + sign * 10).clamp(0, 2000) as u16),
            Load::Slope(s) => Load::Slope(s + sign as f32 * 0.5),
        }
        .within()
    }

    /// What is written to `CONTROL`.
    pub fn bytes(self) -> Vec<u8> {
        match self.within() {
            Load::Watts(w) => [&[POWER][..], &(w as i16).to_le_bytes()].concat(),
            Load::Slope(s) => {
                let slope = (s * 100.0).round() as i16;
                // No wind.
                [&[ROAD, 0, 0][..], &slope.to_le_bytes(), &[ROLLING, AIR]].concat()
            }
        }
    }
}

/// Asks for the right to steer the machine. It answers on the same characteristic.
pub const REQUEST: &[u8] = &[ASK];

/// Smart trainers and other machines that can be steered.
pub struct Trainer;

impl Driver for Trainer {
    fn characteristics(&self) -> &'static [u16] {
        &[CONTROL]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        match bytes {
            [ANSWER, ASK, result, ..] => vec![Reading::Steered(*result == 1)],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_are_those_of_the_service() {
        assert_eq!(Load::Watts(200).bytes(), [0x05, 0xC8, 0x00]);
        assert_eq!(Load::Slope(2.5).bytes(), [0x11, 0, 0, 0xFA, 0x00, 40, 51]);
        assert_eq!(Load::Slope(-1.0).bytes(), [0x11, 0, 0, 0x9C, 0xFF, 40, 51]);
    }

    #[test]
    fn a_machine_is_never_asked_for_too_much() {
        assert_eq!(Load::Watts(9000).within(), Load::Watts(600));
        assert_eq!(Load::Watts(30).step(false), Load::Watts(30));
        assert_eq!(Load::Slope(20.0).step(true), Load::Slope(20.0));
        assert_eq!(Load::Slope(f32::NAN).within(), Load::Slope(0.0));
        assert_eq!(Load::Slope(1.0).step(false), Load::Slope(0.5));
    }

    #[test]
    fn only_the_answer_to_the_request_counts() {
        let value = |bytes: &[u8]| Trainer.value(CONTROL, bytes);
        assert_eq!(value(&[0x80, 0x00, 0x01]), [Reading::Steered(true)]);
        assert_eq!(value(&[0x80, 0x00, 0x05]), [Reading::Steered(false)]);
        assert!(value(&[0x80, 0x05, 0x01]).is_empty() && value(&[0x80]).is_empty());
    }
}
