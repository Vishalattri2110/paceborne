// SPDX-License-Identifier: Apache-2.0
//! When and where a photo was taken, from what the camera wrote into the file (EXIF 2.32).

use paceborne_core::geo::Pos;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taken {
    /// Milliseconds since 1970 as the clock on the wall showed them, or in UTC if `offset_min` is known.
    pub wall_ms: Option<i64>,
    pub offset_min: Option<i32>,
    pub pos: Option<Pos>,
}

impl Taken {
    /// The moment. Cameras that do not write their time zone are taken to be in that of the activity.
    pub fn at_ms(&self, offset_min: i32) -> Option<i64> {
        Some(self.wall_ms? - i64::from(self.offset_min.unwrap_or(offset_min)) * 60_000)
    }
}

const NAME: &[u8] = b"Exif\0\0";

/// Reads the first part of a JPEG or HEIC file. Whatever is damaged or missing is left out.
pub fn read(file: &[u8]) -> Taken {
    let found = |at: usize| Tiff::new(file.get(at + NAME.len()..)?);
    let starts = file.windows(NAME.len()).enumerate().filter(|(_, w)| *w == NAME).map(|(i, _)| i);
    starts.take(8).find_map(found).map(|t| t.taken()).unwrap_or_default()
}

struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}

/// Type, count and where the value or its place is written.
type Field = (u16, usize, usize);

impl<'a> Tiff<'a> {
    fn new(data: &'a [u8]) -> Option<Tiff<'a>> {
        let little = match data.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Tiff { data, little })
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.data.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.data.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    fn field(&self, list: usize, tag: u16) -> Option<Field> {
        let count = usize::from(self.u16(list)?);
        let at = (0..count).map(|i| list + 2 + i * 12).find(|at| self.u16(*at) == Some(tag))?;
        Some((self.u16(at + 2)?, self.u32(at + 4)? as usize, at + 8))
    }

    /// Another list of fields.
    fn list(&self, list: usize, tag: u16) -> Option<usize> {
        Some(self.u32(self.field(list, tag)?.2)? as usize)
    }

    fn text(&self, list: usize, tag: u16) -> Option<&'a str> {
        let (kind, count, at) = self.field(list, tag)?;
        if kind != 2 || count > 64 {
            return None;
        }
        let at = if count > 4 { self.u32(at)? as usize } else { at };
        let text = std::str::from_utf8(self.data.get(at..at.checked_add(count)?)?).ok()?;
        Some(text.trim_end_matches('\0').trim())
    }

    /// Degrees, minutes and seconds as fractions.
    fn angle(&self, list: usize, tag: u16) -> Option<f64> {
        let (5, 3, at) = self.field(list, tag)? else { return None };
        let at = self.u32(at)? as usize;
        let part = |i: usize| -> Option<f64> {
            let below = self.u32(at + i * 8 + 4)?;
            (below > 0).then_some(f64::from(self.u32(at + i * 8)?) / f64::from(below))
        };
        Some(part(0)? + part(1)? / 60.0 + part(2)? / 3600.0)
    }

    fn pos(&self, root: usize) -> Option<Pos> {
        let gps = self.list(root, 0x8825)?;
        let side = |tag, back: &str| Some(if self.text(gps, tag)?.eq_ignore_ascii_case(back) { -1.0 } else { 1.0 });
        let (lat, lon) = (self.angle(gps, 2)? * side(1, "S")?, self.angle(gps, 4)? * side(3, "W")?);
        // Some programs write zeros when they do not know the place.
        (lat.abs() <= 90.0 && lon.abs() <= 180.0 && (lat, lon) != (0.0, 0.0)).then(|| Pos::new(lat, lon))
    }

    fn taken(&self) -> Taken {
        let Some(root) = self.u32(4).map(|r| r as usize) else { return Taken::default() };
        let exif = self.list(root, 0x8769);
        let time = exif.and_then(|e| self.text(e, 0x9003)).or_else(|| self.text(root, 0x0132));
        let wall = time.and_then(|t| chrono::NaiveDateTime::parse_from_str(t, "%Y:%m:%d %H:%M:%S").ok());
        let zone = exif.and_then(|e| self.text(e, 0x9011)).and_then(offset);
        Taken { wall_ms: wall.map(|w| w.and_utc().timestamp_millis()), offset_min: zone, pos: self.pos(root) }
    }
}

/// `+02:00`
fn offset(text: &str) -> Option<i32> {
    let (side, rest) = (text.get(..1)?, text.get(1..)?);
    let (h, m) = rest.split_once(':')?;
    let minutes = h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?;
    match side {
        "+" => Some(minutes),
        "-" => Some(-minutes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one list, the list of the camera and that of the place.
    fn file(little: bool) -> Vec<u8> {
        let n16 = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
        let n32 = |v: u32| if little { v.to_le_bytes() } else { v.to_be_bytes() };
        let field = |tag: u16, kind: u16, count: u32, value: [u8; 4]| {
            [&n16(tag)[..], &n16(kind)[..], &n32(count)[..], &value[..]].concat()
        };
        let mut t = if little { b"II*\0".to_vec() } else { b"MM\0*".to_vec() };
        t.extend(n32(8));
        // At 8: 2 fields, 26 bytes and 4 of nothing.
        t.extend(n16(2));
        t.extend(field(0x8769, 4, 1, n32(38)));
        t.extend(field(0x8825, 4, 1, n32(68)));
        t.extend([0; 4]);
        // At 38: 2 fields.
        t.extend(n16(2));
        t.extend(field(0x9003, 2, 20, n32(200)));
        t.extend(field(0x9011, 2, 7, n32(220)));
        t.extend([0; 4]);
        // At 68: 4 fields.
        t.extend(n16(4));
        t.extend(field(1, 2, 2, *b"S\0\0\0"));
        t.extend(field(2, 5, 3, n32(230)));
        t.extend(field(3, 2, 2, *b"W\0\0\0"));
        t.extend(field(4, 5, 3, n32(254)));
        t.resize(200, 0);
        t.extend(b"2026:03:01 08:30:00\0");
        t.extend(b"+02:00\0");
        t.resize(230, 0);
        for (a, b) in [(48, 1), (30, 1), (3600, 100), (12, 1), (15, 1), (0, 1)] {
            t.extend(n32(a));
            t.extend(n32(b));
        }
        [&[0xff, 0xd8, 0xff, 0xe1, 0, 0][..], NAME, &t].concat()
    }

    #[test]
    fn reads_time_and_place() {
        for little in [true, false] {
            let taken = read(&file(little));
            assert_eq!(taken.offset_min, Some(120));
            // 06:30 in UTC, whatever the activity says.
            assert_eq!(taken.at_ms(0), Some(1_772_346_600_000));
            let pos = taken.pos.unwrap();
            assert!((pos.lat + 48.51).abs() < 1e-9 && (pos.lon + 12.25).abs() < 1e-9);
        }
        let wall = Taken { wall_ms: Some(7_200_000), ..Taken::default() };
        assert_eq!(wall.at_ms(60), Some(3_600_000));
    }

    #[test]
    fn damaged_files_do_no_harm() {
        let whole = file(true);
        for end in 0..whole.len() {
            read(&whole[..end]);
        }
        for i in 6..whole.len() {
            let mut bad = whole.clone();
            bad[i] = 0xff;
            read(&bad);
        }
        assert_eq!(read(b"no picture"), Taken::default());
    }
}
