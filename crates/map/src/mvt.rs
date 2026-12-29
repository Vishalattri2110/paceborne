// SPDX-License-Identifier: Apache-2.0
//! Reads and writes Mapbox Vector Tiles, version 2 of the open specification. Strings are not
//! copied: a tile carries every name in many languages, and one is used.

use flate2::read::GzDecoder;
use std::{borrow::Cow, collections::HashMap, io::Read as _};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the map tile is damaged")]
pub struct Damaged;

/// Larger than any real tile once it is unpacked.
const MOST: u64 = 64 << 20;

/// The bytes without gzip around them.
pub fn plain(data: &[u8]) -> Result<Cow<'_, [u8]>, Damaged> {
    if !data.starts_with(&[0x1f, 0x8b]) {
        return Ok(Cow::Borrowed(data));
    }
    let mut out = Vec::with_capacity(data.len() * 2);
    GzDecoder::new(data).take(MOST).read_to_end(&mut out).map_err(|_| Damaged)?;
    Ok(Cow::Owned(out))
}

/// Protocol buffers: numbered fields, each a number or a run of bytes.
struct Fields<'a>(&'a [u8]);

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Four([u8; 4]),
    Eight([u8; 8]),
}

fn number(data: &mut &[u8]) -> Option<u64> {
    let mut v = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = data.split_first()?;
        *data = rest;
        v |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(v);
        }
    }
    None
}

fn unfold(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

impl<'a> Fields<'a> {
    fn next(&mut self) -> Result<Option<(u32, Field<'a>)>, Damaged> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let key = number(&mut self.0).ok_or(Damaged)?;
        let mut take = |n: usize| {
            let (a, b) = self.0.split_at_checked(n).ok_or(Damaged)?;
            self.0 = b;
            Ok(a)
        };
        let field = match key & 7 {
            0 => Field::Number(number(&mut self.0).ok_or(Damaged)?),
            1 => Field::Eight(take(8)?.try_into().map_err(|_| Damaged)?),
            2 => {
                let n = number(&mut self.0).ok_or(Damaged)?;
                let (a, b) = self.0.split_at_checked(usize::try_from(n).map_err(|_| Damaged)?).ok_or(Damaged)?;
                self.0 = b;
                Field::Bytes(a)
            }
            5 => Field::Four(take(4)?.try_into().map_err(|_| Damaged)?),
            _ => return Err(Damaged),
        };
        Ok(Some((u32::try_from(key >> 3).map_err(|_| Damaged)?, field)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    Text(&'a str),
    Number(f64),
    Flag(bool),
}

impl<'a> Value<'a> {
    pub fn text(self) -> Option<&'a str> {
        if let Value::Text(t) = self {
            Some(t)
        } else {
            None
        }
    }

    /// A number, also when it is written as text.
    pub fn number(self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(n),
            Value::Text(t) => t.trim().parse().ok(),
            Value::Flag(_) => None,
        }
    }

    /// True for `true`, for a number that is not 0, and for `yes`.
    pub fn is_set(self) -> bool {
        match self {
            Value::Flag(f) => f,
            Value::Number(n) => n != 0.0,
            Value::Text(t) => matches!(t, "yes" | "true" | "1"),
        }
    }

    fn read(data: &'a [u8]) -> Result<Value<'a>, Damaged> {
        let mut out = Value::Flag(false);
        let mut fields = Fields(data);
        while let Some((id, field)) = fields.next()? {
            out = match (id, field) {
                (1, Field::Bytes(b)) => Value::Text(std::str::from_utf8(b).map_err(|_| Damaged)?),
                (2, Field::Four(b)) => Value::Number(f64::from(f32::from_le_bytes(b))),
                (3, Field::Eight(b)) => Value::Number(f64::from_le_bytes(b)),
                (4, Field::Number(n)) => Value::Number(n as i64 as f64),
                (5, Field::Number(n)) => Value::Number(n as f64),
                (6, Field::Number(n)) => Value::Number(unfold(n) as f64),
                (7, Field::Number(n)) => Value::Flag(n != 0),
                _ => out,
            };
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Geometry {
    #[default]
    Unknown,
    Points,
    Lines,
    Polygons,
}

pub struct Layer<'a> {
    pub name: &'a str,
    /// Units along one side.
    pub extent: u32,
    keys: Vec<&'a str>,
    values: Vec<Value<'a>>,
    features: Vec<&'a [u8]>,
}

pub struct Feature<'a, 'l> {
    layer: &'l Layer<'a>,
    pub geometry: Geometry,
    tags: &'a [u8],
    commands: &'a [u8],
}

pub fn layers(data: &[u8]) -> Result<Vec<Layer<'_>>, Damaged> {
    let mut out = Vec::new();
    let mut fields = Fields(data);
    while let Some((id, field)) = fields.next()? {
        if let (3, Field::Bytes(b)) = (id, field) {
            out.push(Layer::read(b)?);
        }
    }
    Ok(out)
}

impl<'a> Layer<'a> {
    fn read(data: &'a [u8]) -> Result<Layer<'a>, Damaged> {
        let mut layer = Layer { name: "", extent: 4096, keys: vec![], values: vec![], features: vec![] };
        let text = |b| std::str::from_utf8(b).map_err(|_| Damaged);
        let mut fields = Fields(data);
        while let Some((id, field)) = fields.next()? {
            match (id, field) {
                (1, Field::Bytes(b)) => layer.name = text(b)?,
                (2, Field::Bytes(b)) => layer.features.push(b),
                (3, Field::Bytes(b)) => layer.keys.push(text(b)?),
                (4, Field::Bytes(b)) => layer.values.push(Value::read(b)?),
                (5, Field::Number(n)) => layer.extent = u32::try_from(n).map_err(|_| Damaged)?.clamp(1, 1 << 20),
                _ => {}
            }
        }
        Ok(layer)
    }

    pub fn features(&self) -> impl Iterator<Item = Feature<'a, '_>> {
        self.features.iter().filter_map(|data| self.feature(data).ok())
    }

    fn feature(&self, data: &'a [u8]) -> Result<Feature<'a, '_>, Damaged> {
        let mut out = Feature { layer: self, geometry: Geometry::Unknown, tags: &[], commands: &[] };
        let mut fields = Fields(data);
        while let Some((id, field)) = fields.next()? {
            match (id, field) {
                (2, Field::Bytes(b)) => out.tags = b,
                (3, Field::Number(1)) => out.geometry = Geometry::Points,
                (3, Field::Number(2)) => out.geometry = Geometry::Lines,
                (3, Field::Number(3)) => out.geometry = Geometry::Polygons,
                (4, Field::Bytes(b)) => out.commands = b,
                _ => {}
            }
        }
        Ok(out)
    }
}

impl<'a> Feature<'a, '_> {
    pub fn tags(&self) -> impl Iterator<Item = (&'a str, Value<'a>)> + '_ {
        let mut data = self.tags;
        std::iter::from_fn(move || {
            let key = number(&mut data)? as usize;
            let value = number(&mut data)? as usize;
            Some((*self.layer.keys.get(key)?, *self.layer.values.get(value)?))
        })
    }

    /// Hands over every point, line or ring. The first point of a ring is not repeated.
    pub fn parts(&self, mut each: impl FnMut(&[(i32, i32)])) {
        let mut data = self.commands;
        let (mut x, mut y) = (0i64, 0i64);
        let mut part: Vec<(i32, i32)> = Vec::new();
        while let Some(command) = number(&mut data) {
            let count = command >> 3;
            match command & 7 {
                id @ (1 | 2) => {
                    for _ in 0..count {
                        let (Some(dx), Some(dy)) = (number(&mut data), number(&mut data)) else { return };
                        x = x.wrapping_add(unfold(dx));
                        y = y.wrapping_add(unfold(dy));
                        let (Ok(px), Ok(py)) = (i32::try_from(x), i32::try_from(y)) else { return };
                        if id == 1 && !part.is_empty() {
                            each(&part);
                            part.clear();
                        }
                        part.push((px, py));
                    }
                }
                7 => {}
                _ => return,
            }
        }
        if !part.is_empty() {
            each(&part);
        }
    }
}

/// Writes tiles, for made-up places and for tests.
#[derive(Default)]
pub struct Writer {
    layers: Vec<(String, Sheet)>,
}

#[derive(Default)]
struct Sheet {
    keys: Vec<String>,
    values: Vec<Vec<u8>>,
    seen: HashMap<Vec<u8>, u64>,
    features: Vec<Vec<u8>>,
}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_bytes(out: &mut Vec<u8>, id: u64, data: &[u8]) {
    put(out, id << 3 | 2);
    put(out, data.len() as u64);
    out.extend(data);
}

impl Writer {
    /// Adds a feature. Rings are given without repeating their first point; holes turn the other
    /// way round than the ring around them.
    pub fn add(&mut self, layer: &str, geometry: Geometry, tags: &[(&str, Value)], parts: &[Vec<(i32, i32)>]) {
        let at = self.layers.iter().position(|l| l.0 == layer).unwrap_or_else(|| {
            self.layers.push((layer.into(), Sheet::default()));
            self.layers.len() - 1
        });
        let sheet = &mut self.layers[at].1;
        let mut packed = Vec::new();
        for (key, value) in tags {
            let k = sheet.keys.iter().position(|k| k == key).unwrap_or_else(|| {
                sheet.keys.push((*key).into());
                sheet.keys.len() - 1
            });
            let mut data = Vec::new();
            match value {
                Value::Text(t) => put_bytes(&mut data, 1, t.as_bytes()),
                Value::Number(n) => {
                    data.push(3 << 3 | 1);
                    data.extend(n.to_le_bytes());
                }
                Value::Flag(f) => data.extend([7 << 3, u8::from(*f)]),
            }
            let next = sheet.values.len() as u64;
            let v = *sheet.seen.entry(data.clone()).or_insert(next);
            if v == next {
                sheet.values.push(data);
            }
            put(&mut packed, k as u64);
            put(&mut packed, v);
        }
        let mut commands = Vec::new();
        let mut last = (0, 0);
        let fold = |v: i32| u64::from(((v << 1) ^ (v >> 31)) as u32);
        for part in parts.iter().filter(|p| !p.is_empty()) {
            for (i, p) in part.iter().enumerate() {
                match i {
                    0 => put(&mut commands, 1 << 3 | 1),
                    1 => put(&mut commands, (part.len() as u64 - 1) << 3 | 2),
                    _ => {}
                }
                put(&mut commands, fold(p.0 - last.0));
                put(&mut commands, fold(p.1 - last.1));
                last = *p;
            }
            if geometry == Geometry::Polygons {
                put(&mut commands, 1 << 3 | 7);
            }
        }
        let mut feature = Vec::new();
        put_bytes(&mut feature, 2, &packed);
        let id = match geometry {
            Geometry::Unknown => 0,
            Geometry::Points => 1,
            Geometry::Lines => 2,
            Geometry::Polygons => 3,
        };
        feature.extend([3 << 3, id]);
        put_bytes(&mut feature, 4, &commands);
        sheet.features.push(feature);
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, sheet) in self.layers {
            let mut data = vec![15 << 3, 2];
            put_bytes(&mut data, 1, name.as_bytes());
            sheet.features.iter().for_each(|f| put_bytes(&mut data, 2, f));
            sheet.keys.iter().for_each(|k| put_bytes(&mut data, 3, k.as_bytes()));
            sheet.values.iter().for_each(|v| put_bytes(&mut data, 4, v));
            put(&mut data, 5 << 3);
            put(&mut data, 4096);
            put_bytes(&mut out, 3, &data);
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write as _;

    pub fn gzip(data: &[u8]) -> Vec<u8> {
        let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        out.write_all(data).unwrap();
        out.finish().unwrap()
    }

    fn sample() -> Vec<u8> {
        let mut w = Writer::default();
        let lines = [vec![(0, 0), (100, -50), (4096, 4200)], vec![(5, 5), (6, 6)]];
        w.add("road", Geometry::Lines, &[("class", Value::Text("path")), ("level", Value::Number(-1.0))], &lines);
        w.add("road", Geometry::Lines, &[("class", Value::Text("path")), ("toll", Value::Flag(true))], &lines[1..]);
        let ring = vec![(0, 0), (10, 0), (10, 10), (0, 10)];
        w.add("water", Geometry::Polygons, &[], &[ring]);
        w.add("poi", Geometry::Points, &[("name", Value::Text("Tap ü"))], &[vec![(7, 8)], vec![(9, 8)]]);
        w.finish()
    }

    #[test]
    fn reads_what_it_writes() {
        let data = gzip(&sample());
        let data = plain(&data).unwrap();
        let layers = layers(&data).unwrap();
        assert_eq!(layers.iter().map(|l| l.name).collect::<Vec<_>>(), ["road", "water", "poi"]);
        assert_eq!(layers[0].extent, 4096);
        assert_eq!(layers[0].values.len(), 3, "the same value is kept once");
        let roads: Vec<_> = layers[0].features().collect();
        let tags: Vec<_> = roads[0].tags().collect();
        assert_eq!(tags, [("class", Value::Text("path")), ("level", Value::Number(-1.0))]);
        let parts = |f: &Feature| {
            let mut out = Vec::new();
            f.parts(|p| out.push(p.to_vec()));
            out
        };
        assert_eq!(parts(&roads[0]), [vec![(0, 0), (100, -50), (4096, 4200)], vec![(5, 5), (6, 6)]]);
        let water: Vec<_> = layers[1].features().collect();
        assert_eq!((water[0].geometry, parts(&water[0])[0].len()), (Geometry::Polygons, 4));
        let poi: Vec<_> = layers[2].features().collect();
        assert_eq!(parts(&poi[0]), [vec![(7, 8)], vec![(9, 8)]]);
    }

    #[test]
    fn damaged_tiles_do_no_harm() {
        let good = sample();
        for cut in 0..good.len() {
            let mut bad = good[..cut].to_vec();
            let _ = layers(&bad).map(|l| l.iter().for_each(|l| l.features().for_each(|f| f.parts(|_| {}))));
            bad = good.clone();
            bad[cut] ^= 0x55;
            let _ = layers(&bad).map(|l| {
                l.iter().for_each(|l| {
                    l.features().for_each(|f| {
                        f.parts(|_| {});
                        f.tags().for_each(drop);
                    });
                });
            });
        }
        assert_eq!(plain(&[0x1f, 0x8b, 1, 2]), Err(Damaged));
        assert!(layers(&[]).unwrap().is_empty());
    }

    #[test]
    fn values_change_their_type() {
        assert_eq!(Value::Text(" 12.5").number(), Some(12.5));
        assert!(Value::Number(1.0).is_set() && Value::Text("yes").is_set() && !Value::Text("no").is_set());
    }
}
