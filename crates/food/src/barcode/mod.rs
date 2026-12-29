// SPDX-License-Identifier: Apache-2.0
//! Reads the barcode of a product from a grey picture: EAN-13, EAN-8, UPC-A and UPC-E.
//! The symbols are described in ISO/IEC 15420 and the GS1 General Specifications.

mod digits;
mod line;

#[cfg(test)]
mod paint;

/// A grey picture, 0 is black. `stride` is the length of a row in memory.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    pub grey: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}

impl<'a> Picture<'a> {
    /// Nothing when the bytes do not fill the picture.
    pub fn new(grey: &'a [u8], width: usize, height: usize, stride: usize) -> Option<Picture<'a>> {
        let need = stride.checked_mul(height)?.checked_sub(stride)?.checked_add(width)?;
        (width >= 60 && height >= 8 && stride >= width && grey.len() >= need).then_some(Picture {
            grey,
            width,
            height,
            stride,
        })
    }
}

/// The digits of the barcode in the picture, as `product` gives them. Two lines through the picture
/// have to agree, three for the short codes, because those hide mistakes less well.
pub fn read(picture: &Picture) -> Option<String> {
    let mut votes: Vec<(String, usize)> = Vec::new();
    for angle in [0.0f64, 90.0, 22.5, -22.5, 45.0, -45.0, 67.5, -67.5] {
        for widths in line::through(picture, angle.to_radians()) {
            let Some(code) = digits::find(&widths) else { continue };
            let short = code.short;
            let at = votes.iter().position(|v| v.0 == code.digits).unwrap_or_else(|| {
                votes.push((code.digits, 0));
                votes.len() - 1
            });
            votes[at].1 += 1;
            if votes[at].1 >= if short { 3 } else { 2 } {
                return Some(votes.swap_remove(at).0);
            }
        }
    }
    None
}

/// Checks typed or scanned digits and brings them to the form that food services use: 13 digits, or
/// 8 for an EAN-8. Nothing when a digit is wrong.
pub fn product(text: &str) -> Option<String> {
    let list: Vec<u8> = text.bytes().filter(|b| !matches!(b, b' ' | b'-')).collect();
    if !list.iter().all(u8::is_ascii_digit) || list.iter().all(|b| *b == b'0') {
        return None;
    }
    let mut code: String = list.iter().map(|b| char::from(*b)).collect();
    match code.len() {
        8 if right(&code) => return Some(code),
        8 => code = format!("0{}", expand(&code)?),
        12 => code.insert(0, '0'),
        13 => {}
        14 if code.starts_with('0') => code = code[1..].into(),
        _ => return None,
    }
    right(&code).then_some(code)
}

/// The check digit: from the right, every second digit counts three times.
fn right(code: &str) -> bool {
    let sum: u32 = code.bytes().rev().zip([1, 3].into_iter().cycle()).map(|(b, w)| u32::from(b - b'0') * w).sum();
    sum.is_multiple_of(10)
}

/// The 12 digits that the 8 digits of a UPC-E stand for.
fn expand(short: &str) -> Option<String> {
    if !matches!(short.as_bytes(), [b'0' | b'1', _, _, _, _, _, _, _]) {
        return None;
    }
    let (system, body, last, check) = (&short[..1], &short[1..6], &short[6..7], &short[7..]);
    let middle = match last {
        "0" | "1" | "2" => format!("{}{last}0000{}", &body[..2], &body[2..]),
        "3" => format!("{}00000{}", &body[..3], &body[3..]),
        "4" => format!("{}00000{}", &body[..4], &body[4..]),
        _ => format!("{body}0000{last}"),
    };
    Some(format!("{system}{middle}{check}"))
}

#[cfg(test)]
mod tests {
    use super::paint::{Look, CODES};
    use super::*;

    fn seen(look: &Look, code: &str) -> Option<String> {
        let (grey, w, h) = look.paint(code);
        read(&Picture::new(&grey, w, h, w)?)
    }

    #[test]
    fn checks_typed_digits() {
        assert_eq!(product("4006381333931").as_deref(), Some("4006381333931"));
        assert_eq!(product("0 36000 29145 2").as_deref(), Some("0036000291452"));
        assert_eq!(product("96385074").as_deref(), Some("96385074"));
        assert_eq!(product("04252614").as_deref(), Some("0042100005264"));
        assert_eq!(product("04006381333931").as_deref(), Some("4006381333931"));
        for wrong in ["", "4006381333932", "123", "40063813339x1", "0000000000000", "96385075"] {
            assert_eq!(product(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn reads_every_kind_in_every_direction() {
        for (code, whole) in CODES {
            for turn in [0.0, 8.0, 30.0, 45.0, 75.0, 90.0, 135.0, 180.0, 200.0, 270.0, 330.0] {
                let look = Look { turn, ..Look::default() };
                assert_eq!(seen(&look, code).as_deref(), Some(whole), "{code} turned by {turn}");
            }
        }
    }

    #[test]
    fn reads_through_blur_noise_shade_and_spread_ink() {
        let hard = [
            Look { module: 2.0, ..Look::default() },
            Look { module: 3.0, blur: 1, noise: 12, ..Look::default() },
            Look { module: 4.0, blur: 2, noise: 6, turn: 5.0, ..Look::default() },
            Look { shade: 0.7, noise: 6, turn: 12.0, ..Look::default() },
            Look { ink: 0.25, ..Look::default() },
            Look { ink: -0.25, turn: 180.0, ..Look::default() },
            Look { dark: 90, light: 150, noise: 4, ..Look::default() },
        ];
        for (code, whole) in CODES {
            for look in &hard {
                assert_eq!(seen(look, code).as_deref(), Some(whole), "{code} {look:?}");
            }
        }
    }

    #[test]
    fn sees_nothing_where_nothing_is() {
        let mut dice = 7u32;
        for case in 0..40usize {
            let grey: Vec<u8> = (0..320 * 200usize)
                .map(|i| {
                    dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    match case % 4 {
                        0 => (dice >> 24) as u8,
                        1 => u8::from((i % 320) / (2 + case / 4) % 2 == 0) * 200,
                        2 => u8::from((i % 320 * (i % 320) / (90 + case)) % 2 == 0) * 220,
                        _ => 128,
                    }
                })
                .collect();
            assert_eq!(read(&Picture::new(&grey, 320, 200, 320).unwrap()), None, "case {case}");
        }
        assert!(Picture::new(&[0; 100], 320, 200, 320).is_none());
        assert!(Picture::new(&[0; 100], usize::MAX, usize::MAX, usize::MAX).is_none());
    }

    #[test]
    fn a_wrong_check_digit_is_not_read() {
        for code in ["4006381333932", "96385075"] {
            assert_eq!(seen(&Look::default(), code), None);
        }
    }
}
