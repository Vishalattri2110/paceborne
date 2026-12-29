// SPDX-License-Identifier: Apache-2.0
use crate::{Bytes, Driver, Reading};

/// Running Speed and Cadence Measurement: foot pods and some watches.
pub struct Run;

impl Driver for Run {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A53]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        read(&mut Bytes(bytes)).unwrap_or_default()
    }
}

fn read(b: &mut Bytes) -> Option<Vec<Reading>> {
    b.u8()?;
    let speed = f32::from(b.u16()?) / 256.0;
    let cadence = f32::from(b.u8()?);
    let mut out = Vec::new();
    if speed < 12.0 {
        out.push(Reading::Speed(speed));
    }
    if cadence < 255.0 {
        // The service counts one foot when it is a pod on one shoe; under 110 that is what it was.
        out.push(Reading::Cadence(if speed > 1.8 && cadence < 110.0 { cadence * 2.0 } else { cadence }));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_speed_and_steps() {
        assert_eq!(Run.value(0x2A53, &[0x00, 0x00, 0x03, 170]), [Reading::Speed(3.0), Reading::Cadence(170.0)]);
        assert_eq!(Run.value(0x2A53, &[0x00, 0x00, 0x03, 85]), [Reading::Speed(3.0), Reading::Cadence(170.0)]);
        assert_eq!(Run.value(0x2A53, &[0x00, 0x40, 0x01, 54]), [Reading::Speed(1.25), Reading::Cadence(54.0)]);
    }
}
