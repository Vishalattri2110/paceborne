// SPDX-License-Identifier: Apache-2.0
use crate::{Bytes, Driver, Reading};

/// Fitness Machine Service: treadmills, indoor bikes and rowers.
pub struct Machine;

impl Driver for Machine {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2ACD, 0x2AD2, 0x2AD1]
    }

    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        let mut out = Vec::new();
        let b = &mut Bytes(bytes);
        let _ = match characteristic {
            0x2ACD => treadmill(b, &mut out),
            0x2AD2 => bike(b, &mut out),
            _ => rower(b, &mut out),
        };
        out
    }
}

/// Hundredths of a kilometre per hour.
fn speed(raw: u16) -> Reading {
    Reading::Speed(f32::from(raw) / 360.0)
}

fn heart(b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
    let bpm = b.u8()?;
    if (25..=240).contains(&bpm) {
        out.push(Reading::Heart(bpm));
    }
    Some(())
}

fn treadmill(b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
    let flags = b.u16()?;
    // The first bit says that the speed comes in another value.
    if flags & 1 == 0 {
        out.push(speed(b.u16()?));
    }
    if flags & 1 << 1 != 0 {
        b.u16()?;
    }
    if flags & 1 << 2 != 0 {
        out.push(Reading::Distance(f64::from(b.u24()?)));
    }
    if flags & 1 << 3 != 0 {
        let incline = b.i16()?;
        b.i16()?;
        if incline != i16::MAX {
            out.push(Reading::Incline(f32::from(incline) / 10.0));
        }
    }
    if flags & 1 << 4 != 0 {
        b.u32()?;
    }
    if flags & 1 << 5 != 0 {
        b.u8()?;
    }
    if flags & 1 << 6 != 0 {
        b.u8()?;
    }
    if flags & 1 << 7 != 0 {
        b.u32()?;
        b.u8()?;
    }
    if flags & 1 << 8 != 0 {
        heart(b, out)?;
    }
    Some(())
}

fn bike(b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
    let flags = b.u16()?;
    if flags & 1 == 0 {
        out.push(speed(b.u16()?));
    }
    if flags & 1 << 1 != 0 {
        b.u16()?;
    }
    if flags & 1 << 2 != 0 {
        out.push(Reading::Cadence(f32::from(b.u16()?) / 2.0));
    }
    if flags & 1 << 3 != 0 {
        b.u16()?;
    }
    if flags & 1 << 4 != 0 {
        out.push(Reading::Distance(f64::from(b.u24()?)));
    }
    if flags & 1 << 5 != 0 {
        b.i16()?;
    }
    if flags & 1 << 6 != 0 {
        out.push(Reading::Watts(b.i16()?.max(0)));
    }
    if flags & 1 << 7 != 0 {
        b.i16()?;
    }
    if flags & 1 << 8 != 0 {
        b.u32()?;
        b.u8()?;
    }
    if flags & 1 << 9 != 0 {
        heart(b, out)?;
    }
    Some(())
}

fn rower(b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
    let flags = b.u16()?;
    if flags & 1 == 0 {
        out.push(Reading::Cadence(f32::from(b.u8()?) / 2.0));
        b.u16()?;
    }
    if flags & 1 << 1 != 0 {
        b.u8()?;
    }
    if flags & 1 << 2 != 0 {
        out.push(Reading::Distance(f64::from(b.u24()?)));
    }
    if flags & 1 << 3 != 0 {
        // Seconds for 500 m.
        let pace = b.u16()?;
        if pace > 0 && pace < u16::MAX {
            out.push(Reading::Speed(500.0 / f32::from(pace)));
        }
    }
    if flags & 1 << 4 != 0 {
        b.u16()?;
    }
    if flags & 1 << 5 != 0 {
        out.push(Reading::Watts(b.i16()?.max(0)));
    }
    if flags & 1 << 6 != 0 {
        b.i16()?;
    }
    if flags & 1 << 7 != 0 {
        b.i16()?;
    }
    if flags & 1 << 8 != 0 {
        b.u32()?;
        b.u8()?;
    }
    if flags & 1 << 9 != 0 {
        heart(b, out)?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_treadmill_with_incline_and_heart_rate() {
        // 10.8 km/h, 1500 m, 1.5 %, 141 beats.
        let bytes = [0x0c, 0x01, 0x38, 0x04, 0xdc, 0x05, 0x00, 15, 0, 0, 0, 141];
        assert_eq!(
            Machine.value(0x2ACD, &bytes),
            [Reading::Speed(3.0), Reading::Distance(1500.0), Reading::Incline(1.5), Reading::Heart(141)]
        );
    }

    #[test]
    fn a_trainer_and_a_rower() {
        let bytes = [0x44, 0x00, 0x10, 0x0e, 180, 0, 0xd2, 0];
        assert_eq!(Machine.value(0x2AD2, &bytes), [Reading::Speed(10.0), Reading::Cadence(90.0), Reading::Watts(210)]);
        let bytes = [0x2c, 0x00, 48, 7, 0, 0xe8, 0x03, 0x00, 125, 0, 180, 0];
        assert_eq!(
            Machine.value(0x2AD1, &bytes),
            [Reading::Cadence(24.0), Reading::Distance(1000.0), Reading::Speed(4.0), Reading::Watts(180)]
        );
    }
}
