// SPDX-License-Identifier: Apache-2.0
//! The outer form of FIT files: headers, definitions and fields. What the numbers mean stands in
//! the parent module.

use crate::{damaged, Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// One or more whole numbers; those that mean "nothing" are left out.
    Whole(Vec<i64>),
    Real(Vec<f64>),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub number: u16,
    pub fields: Vec<(u8, Value)>,
}

impl Message {
    pub fn get(&self, field: u8) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| *n == field).map(|(_, v)| v)
    }

    pub fn whole(&self, field: u8) -> Option<i64> {
        match self.get(field)? {
            Value::Whole(v) => v.first().copied(),
            Value::Real(v) => v.first().map(|v| *v as i64),
            Value::Text(_) => None,
        }
    }

    /// The number divided by its scale.
    pub fn number(&self, field: u8, scale: f64) -> Option<f64> {
        match self.get(field)? {
            Value::Whole(v) => v.first().map(|v| *v as f64 / scale),
            Value::Real(v) => v.first().map(|v| v / scale),
            Value::Text(_) => None,
        }
    }

    pub fn text(&self, field: u8) -> Option<&str> {
        match self.get(field)? {
            Value::Text(t) if !t.is_empty() => Some(t),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Definition {
    number: u16,
    big: bool,
    /// Number, size in bytes, kind of number.
    fields: Vec<(u8, usize, u8)>,
    /// Bytes of fields that a maker added.
    extra: usize,
}

struct Input<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let part = self.at.checked_add(n).and_then(|end| self.data.get(self.at..end));
        self.at += n;
        part.ok_or_else(|| damaged("it ends too early"))
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
}

/// CRC-16 with the turned polynomial 0xA001, as the protocol asks.
pub fn checksum(data: &[u8]) -> u16 {
    data.iter().fold(0, |crc, byte| {
        (0..8).fold(crc ^ u16::from(*byte), |c, _| if c & 1 == 1 { c >> 1 ^ 0xA001 } else { c >> 1 })
    })
}

pub fn is_fit(data: &[u8]) -> bool {
    data.get(8..12) == Some(b".FIT")
}

/// All messages, and what is wrong with the file. A watch whose battery died leaves a file without
/// an end, and its first part is still good.
pub fn messages(data: &[u8]) -> Result<(Vec<Message>, Option<String>)> {
    if !is_fit(data) {
        return Err(Error::NotA("FIT"));
    }
    let mut out = Vec::new();
    let mut rest = data;
    // Several files may follow each other.
    while is_fit(rest) {
        let head = usize::from(rest[0]);
        let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        if head < 12 || head > rest.len() {
            return Err(damaged("the header has a wrong length"));
        }
        let end = head.saturating_add(size);
        let body = &rest[head..end.min(rest.len())];
        if let Err(e) = body_messages(body, &mut out) {
            return partly(out, e.to_string());
        }
        let Some(sum) = rest.get(end..end.saturating_add(2)).filter(|s| s.len() == 2) else {
            return partly(out, damaged("it ends too early").to_string());
        };
        if checksum(&rest[..end]) != u16::from_le_bytes([sum[0], sum[1]]) {
            return partly(out, damaged("the checksum is wrong").to_string());
        }
        rest = &rest[end + 2..];
    }
    Ok((out, None))
}

fn partly(out: Vec<Message>, why: String) -> Result<(Vec<Message>, Option<String>)> {
    if out.is_empty() {
        return Err(Error::Damaged(why));
    }
    Ok((out, Some(why)))
}

fn body_messages(data: &[u8], out: &mut Vec<Message>) -> Result<()> {
    let mut input = Input { data, at: 0 };
    let mut kinds: [Option<Definition>; 16] = Default::default();
    let mut clock: Option<u32> = None;
    while input.at < data.len() {
        let head = input.byte()?;
        let short = head & 0x80 != 0;
        if !short && head & 0x40 != 0 {
            kinds[usize::from(head & 0x0f)] = Some(definition(&mut input, head & 0x20 != 0)?);
            continue;
        }
        let kind = if short { head >> 5 & 0x03 } else { head & 0x0f };
        let kind = kinds[usize::from(kind)].as_ref().ok_or_else(|| damaged("a message without its description"))?;
        let mut m = message(&mut input, kind)?;
        if let Some(t) = m.whole(253) {
            clock = Some(t as u32);
        } else if let (true, Some(last)) = (short, clock) {
            // Only the last five bits of the time are given.
            let low = u32::from(head & 0x1f);
            let t = last.wrapping_add(low.wrapping_sub(last) & 0x1f);
            clock = Some(t);
            m.fields.push((253, Value::Whole(vec![i64::from(t)])));
        }
        out.push(m);
    }
    Ok(())
}

fn definition(input: &mut Input, more: bool) -> Result<Definition> {
    let head = input.take(5)?;
    let big = head[1] == 1;
    let number = if big { u16::from_be_bytes([head[2], head[3]]) } else { u16::from_le_bytes([head[2], head[3]]) };
    let mut d = Definition { number, big, ..Definition::default() };
    for _ in 0..head[4] {
        let f = input.take(3)?;
        d.fields.push((f[0], usize::from(f[1]), f[2]));
    }
    if more {
        for _ in 0..input.byte()? {
            d.extra += usize::from(input.take(3)?[1]);
        }
    }
    Ok(d)
}

fn message(input: &mut Input, kind: &Definition) -> Result<Message> {
    let mut fields = Vec::with_capacity(kind.fields.len());
    for (number, size, base) in &kind.fields {
        if let Some(v) = value(input.take(*size)?, *base, kind.big) {
            fields.push((*number, v));
        }
    }
    input.take(kind.extra)?;
    Ok(Message { number: kind.number, fields })
}

/// `None` when nothing was measured: each kind of number has one value that says so.
fn value(data: &[u8], base: u8, big: bool) -> Option<Value> {
    if base == 0x07 {
        let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
        return Some(Value::Text(String::from_utf8_lossy(&data[..end]).trim().to_string()));
    }
    let (size, signed, zero) = match base {
        0x00 | 0x02 | 0x0D => (1, false, false),
        0x0A => (1, false, true),
        0x01 => (1, true, false),
        0x83 => (2, true, false),
        0x84 => (2, false, false),
        0x8B => (2, false, true),
        0x85 => (4, true, false),
        0x86 => (4, false, false),
        0x8C => (4, false, true),
        0x88 => (4, false, false),
        0x89 | 0x8F => (8, false, false),
        0x8E => (8, true, false),
        0x90 => (8, false, true),
        _ => return None,
    };
    let raw = data.chunks_exact(size).map(|c| {
        let add = |v: u64, b: &u8| v << 8 | u64::from(*b);
        if big {
            c.iter().fold(0, add)
        } else {
            c.iter().rev().fold(0, add)
        }
    });
    if base == 0x88 || base == 0x89 {
        let real = raw.map(|v| if size == 4 { f64::from(f32::from_bits(v as u32)) } else { f64::from_bits(v) });
        let real: Vec<f64> = real.filter(|v| v.is_finite()).collect();
        return (!real.is_empty()).then_some(Value::Real(real));
    }
    let bits = size * 8;
    let all = u64::MAX >> (64 - bits);
    let nothing = match (signed, zero) {
        (_, true) => 0,
        (true, _) => all >> 1,
        (false, _) => all,
    };
    let whole: Vec<i64> = raw
        .filter(|v| *v != nothing)
        .map(|v| if signed && v > all >> 1 { (v | !all) as i64 } else { v as i64 })
        .collect();
    (!whole.is_empty()).then_some(Value::Whole(whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_checksum() {
        // The check value of CRC-16/ARC.
        assert_eq!(checksum(b"123456789"), 0xBB3D);
    }

    #[test]
    fn reads_numbers() {
        assert_eq!(value(&[0xff], 0x02, false), None);
        assert_eq!(value(&[0xfe], 0x01, false), Some(Value::Whole(vec![-2])));
        assert_eq!(value(&[0x01, 0x02], 0x84, true), Some(Value::Whole(vec![0x0102])));
        assert_eq!(value(&[0x01, 0x02], 0x84, false), Some(Value::Whole(vec![0x0201])));
        assert_eq!(value(&[0xff, 0xff, 0xff, 0x7f], 0x85, false), None);
        assert_eq!(value(b"abc\0x", 0x07, false), Some(Value::Text("abc".into())));
        assert_eq!(value(&1.5f32.to_le_bytes(), 0x88, false), Some(Value::Real(vec![1.5])));
    }

    /// A header, a definition with a time and one byte, and messages with short times.
    #[test]
    fn short_times_go_on() {
        let mut body = vec![0x40, 0, 0, 20, 0, 2, 253, 4, 0x86, 3, 1, 0x02];
        body.extend([0x00]);
        body.extend(1_000_000_030u32.to_le_bytes());
        body.push(120);
        body.extend([0x41, 0, 0, 20, 0, 1, 3, 1, 0x02]);
        let last = 1_000_000_030u32 & 0x1f;
        body.extend([0x80 | 1 << 5 | ((last + 1) & 0x1f) as u8, 121]);
        body.extend([0x80 | 1 << 5 | ((last + 5) & 0x1f) as u8, 122]);
        let mut data = vec![12, 0x10, 0, 0];
        data.extend((body.len() as u32).to_le_bytes());
        data.extend(b".FIT");
        data.extend(body);
        let sum = checksum(&data);
        data.extend(sum.to_le_bytes());
        let (list, problem) = messages(&data).unwrap();
        let times: Vec<i64> = list.iter().map(|m| m.whole(253).unwrap() - 1_000_000_030).collect();
        assert_eq!((times, problem), (vec![0, 1, 5], None));
        assert_eq!(list[2].whole(3), Some(122));
    }
}
