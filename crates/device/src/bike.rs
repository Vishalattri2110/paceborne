// SPDX-License-Identifier: Apache-2.0
use crate::{Bytes, Driver, Reading};

/// Cycling Speed and Cadence Measurement and Cycling Power Measurement. Both count turns and give
/// the time of the last one, so two values are needed for a speed.
pub struct Bike {
    /// Metres for one turn of the wheel.
    wheel: f32,
    wheels: Turns,
    cranks: Turns,
}

impl Default for Bike {
    fn default() -> Self {
        // 28 inches with a 25 mm tyre.
        Bike { wheel: 2.105, wheels: Turns::default(), cranks: Turns::default() }
    }
}

#[derive(Default)]
struct Turns {
    last: Option<(u32, u16)>,
    /// Values in a row without a new turn.
    same: u8,
}

impl Turns {
    /// Turns per second. `rate` is the number of clock steps in a second.
    fn push(&mut self, count: u32, time: u16, rate: f32, mask: u32) -> Option<f32> {
        let last = self.last.replace((count, time))?;
        let turns = count.wrapping_sub(last.0) & mask;
        let steps = time.wrapping_sub(last.1);
        if turns == 0 || steps == 0 {
            self.same = self.same.saturating_add(1);
            // Standing still looks like the same value again and again.
            return (self.same >= 3).then_some(0.0);
        }
        self.same = 0;
        Some(turns as f32 * rate / f32::from(steps)).filter(|t| *t < 40.0)
    }
}

impl Driver for Bike {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A5B, 0x2A63]
    }

    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        let mut out = Vec::new();
        let b = &mut Bytes(bytes);
        let _ = if characteristic == 0x2A5B { self.turns(b, &mut out) } else { self.power(b, &mut out) };
        out
    }
}

impl Bike {
    fn turns(&mut self, b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
        let flags = b.u8()?;
        if flags & 1 != 0 {
            let (count, time) = (b.u32()?, b.u16()?);
            out.extend(self.wheels.push(count, time, 1024.0, u32::MAX).map(|t| Reading::Speed(t * self.wheel)));
        }
        if flags & 2 != 0 {
            let (count, time) = (u32::from(b.u16()?), b.u16()?);
            out.extend(self.cranks.push(count, time, 1024.0, 0xffff).map(|t| Reading::Cadence(t * 60.0)));
        }
        Some(())
    }

    fn power(&mut self, b: &mut Bytes, out: &mut Vec<Reading>) -> Option<()> {
        let flags = b.u16()?;
        out.push(Reading::Watts(b.i16()?.max(0)));
        if flags & 1 != 0 {
            b.u8()?;
        }
        if flags & 4 != 0 {
            b.u16()?;
        }
        if flags & 0x10 != 0 {
            let (count, time) = (b.u32()?, b.u16()?);
            out.extend(self.wheels.push(count, time, 2048.0, u32::MAX).map(|t| Reading::Speed(t * self.wheel)));
        }
        if flags & 0x20 != 0 {
            let (count, time) = (u32::from(b.u16()?), b.u16()?);
            out.extend(self.cranks.push(count, time, 1024.0, 0xffff).map(|t| Reading::Cadence(t * 60.0)));
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_become_speed_and_cadence() {
        let mut bike = Bike::default();
        assert_eq!(bike.value(0x2A5B, &[3, 10, 0, 0, 0, 0, 4, 5, 0, 0, 4]), []);
        // One second later: four turns of the wheel, one and a half of the crank in 1.5 s.
        let got = bike.value(0x2A5B, &[3, 14, 0, 0, 0, 0, 8, 7, 0, 0, 10]);
        assert_eq!(got, [Reading::Speed(8.42), Reading::Cadence(80.0)]);
        // The counters and clocks start again at zero.
        let mut bike = Bike::default();
        bike.value(0x2A5B, &[2, 0xff, 0xff, 0, 0xfe]);
        assert_eq!(bike.value(0x2A5B, &[2, 0, 0, 0, 2]), [Reading::Cadence(60.0)]);
    }

    #[test]
    fn standing_still_is_zero() {
        let mut bike = Bike::default();
        let same = [2, 9, 0, 0, 4];
        let all: Vec<_> = (0..5).flat_map(|_| bike.value(0x2A5B, &same)).collect();
        assert_eq!(all, [Reading::Cadence(0.0), Reading::Cadence(0.0)]);
    }

    #[test]
    fn power_with_and_without_turns() {
        let mut bike = Bike::default();
        assert_eq!(bike.value(0x2A63, &[0, 0, 0xfa, 0]), [Reading::Watts(250)]);
        bike.value(0x2A63, &[0x20, 0, 0xfa, 0, 1, 0, 0, 0]);
        assert_eq!(bike.value(0x2A63, &[0x20, 0, 0x04, 1, 2, 0, 0, 3]), [Reading::Watts(260), Reading::Cadence(80.0)]);
    }
}
