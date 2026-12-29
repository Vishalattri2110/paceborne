// SPDX-License-Identifier: Apache-2.0
use crate::{Bytes, Driver, Reading};

/// Heart Rate Measurement: chest straps, arm bands, and watches that broadcast.
pub struct Heart;

impl Driver for Heart {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A37]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        read(&mut Bytes(bytes)).unwrap_or_default()
    }
}

fn read(b: &mut Bytes) -> Option<Vec<Reading>> {
    let flags = b.u8()?;
    let bpm = if flags & 1 == 0 { u16::from(b.u8()?) } else { b.u16()? };
    // Bits 1 and 2: contact is measured, and there is some.
    if flags & 0b110 == 0b100 {
        return Some(vec![Reading::NoContact]);
    }
    let mut out = Vec::new();
    if (25..=240).contains(&bpm) {
        out.push(Reading::Heart(bpm as u8));
    }
    if flags & 0b1000 != 0 {
        b.u16()?;
    }
    if flags & 0b1_0000 != 0 {
        while let Some(beat) = b.u16() {
            let ms = f32::from(beat) * 1000.0 / 1024.0;
            if (250.0..2400.0).contains(&ms) {
                out.push(Reading::Beat(ms));
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_straps_send() {
        let read = |b: &[u8]| Heart.value(0x2A37, b);
        // A wrist device: only the rate, contact not measured.
        assert_eq!(read(&[0x00, 72]), [Reading::Heart(72)]);
        // A chest strap: contact, and two beats.
        assert_eq!(
            read(&[0x16, 142, 0xb0, 0x01, 0xad, 0x01]),
            [Reading::Heart(142), Reading::Beat(421.875), Reading::Beat(418.945_3)]
        );
        // Sixteen bits with energy in between.
        assert_eq!(read(&[0x19, 150, 0, 9, 0, 0x90, 0x01]), [Reading::Heart(150), Reading::Beat(390.625)]);
        assert_eq!(read(&[0x04, 0]), [Reading::NoContact]);
        assert_eq!(read(&[0x00, 0]), []);
    }
}
