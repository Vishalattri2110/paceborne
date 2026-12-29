// SPDX-License-Identifier: Apache-2.0
//! Scales, cuffs, meters and thermometers: devices that send a result and not a stream.

use crate::{Bytes, Driver, Reading};
use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Measure {
    /// Kilograms, and per cent of body fat.
    Weight { kg: f64, fat: Option<f64> },
    /// Some scales send the body fat on its own.
    Fat(f64),
    /// Millimetres of mercury, and beats per minute.
    Pressure { upper: f64, lower: f64, pulse: Option<f64> },
    /// Millimoles per litre.
    Glucose(f64),
    /// Per cent, and beats per minute.
    Oxygen { share: f64, pulse: Option<f64> },
    /// Degrees Celsius.
    Temperature(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    pub value: Measure,
    /// The clock of the device, when it has one.
    pub at: Option<NaiveDateTime>,
    /// It goes on changing while the device is worn.
    pub live: bool,
}

fn done(value: Measure, at: Option<NaiveDateTime>) -> Option<Reading> {
    Some(Reading::Measured(Measured { value, at, live: false }))
}

const POUND: f64 = 0.453_592_37;
/// Milligrams per decilitre in one millimole of glucose per litre.
const GLUCOSE_MG: f64 = 18.0182;

/// The decimal numbers of medical devices; `None` for their "not a number" and "out of range".
fn short_float(b: &mut Bytes) -> Option<Option<f64>> {
    let raw = b.u16()?;
    let digits = i32::from((raw << 4) as i16 >> 4);
    let power = i32::from(raw as i16 >> 12);
    let special = matches!(raw & 0x0fff, 0x07fe..=0x0802);
    Some((!special).then(|| f64::from(digits) * 10f64.powi(power)))
}

fn long_float(b: &mut Bytes) -> Option<Option<f64>> {
    let raw = b.u32()?;
    let digits = (raw << 8) as i32 >> 8;
    let power = raw as i32 >> 24;
    let special = matches!(raw & 0x00ff_ffff, 0x007f_fffe..=0x0080_0002);
    Some((!special).then(|| f64::from(digits) * 10f64.powi(power)))
}

/// The outer `None` says that the value is too short, the inner one that the clock was never set.
fn time(b: &mut Bytes) -> Option<Option<NaiveDateTime>> {
    let (year, month, day) = (b.u16()?, b.u8()?, b.u8()?);
    let (hour, minute, second) = (b.u8()?, b.u8()?, b.u8()?);
    Some(
        NaiveDate::from_ymd_opt(i32::from(year), month.into(), day.into())
            .filter(|_| year != 0)
            .and_then(|d| d.and_hms_opt(hour.into(), minute.into(), second.into())),
    )
}

/// Weight Scale and Body Composition.
pub struct Scale;

impl Driver for Scale {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A9D, 0x2A9C]
    }

    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        let b = &mut Bytes(bytes);
        if characteristic == 0x2A9D { weight(b) } else { composition(b) }.into_iter().collect()
    }
}

fn weight(b: &mut Bytes) -> Option<Reading> {
    let flags = b.u8()?;
    let raw = b.u16()?;
    let at = if flags & 0b10 != 0 { time(b)? } else { None };
    // All bits set: the scale could not measure.
    (raw != 0xffff && raw != 0).then_some(())?;
    done(Measure::Weight { kg: mass(raw, flags & 1 != 0), fat: None }, at)
}

fn mass(raw: u16, pounds: bool) -> f64 {
    if pounds {
        f64::from(raw) * 0.01 * POUND
    } else {
        f64::from(raw) * 0.005
    }
}

fn composition(b: &mut Bytes) -> Option<Reading> {
    let flags = b.u16()?;
    let raw = b.u16()?;
    let has = |bit: u16| flags >> bit & 1 != 0;
    let at = if has(1) { time(b)? } else { None };
    if has(2) {
        b.u8()?;
    }
    // Energy at rest, muscle in two forms, mass without fat, soft mass, water, resistance.
    for bit in 3..=9 {
        if has(bit) {
            b.u16()?;
        }
    }
    let kg = if has(10) { Some(b.u16()?).filter(|w| *w != 0xffff && *w != 0) } else { None };
    let fat = (raw != 0xffff && raw != 0).then(|| f64::from(raw) / 10.0);
    match (kg, fat) {
        (Some(kg), fat) => done(Measure::Weight { kg: mass(kg, has(0)), fat }, at),
        (None, Some(fat)) => done(Measure::Fat(fat), at),
        (None, None) => None,
    }
}

/// Blood Pressure.
pub struct Cuff;

impl Driver for Cuff {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A35]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        cuff(&mut Bytes(bytes)).into_iter().collect()
    }
}

fn cuff(b: &mut Bytes) -> Option<Reading> {
    let flags = b.u8()?;
    let (upper, lower, _mean) = (short_float(b)?, short_float(b)?, short_float(b)?);
    let at = if flags & 0b10 != 0 { time(b)? } else { None };
    let pulse = if flags & 0b100 != 0 { short_float(b)? } else { None };
    // One kilopascal is 7.50062 millimetres of mercury.
    let unit = if flags & 1 != 0 { 7.500_62 } else { 1.0 };
    done(Measure::Pressure { upper: (upper? * unit).round(), lower: (lower? * unit).round(), pulse }, at)
}

/// Glucose. The meter sends its records after it was asked, see `OPENINGS`.
pub struct Glucose;

impl Driver for Glucose {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A18, 0x2A52]
    }

    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        if characteristic != 0x2A18 {
            return Vec::new();
        }
        glucose(&mut Bytes(bytes)).into_iter().collect()
    }
}

fn glucose(b: &mut Bytes) -> Option<Reading> {
    let flags = b.u8()?;
    let _number = b.u16()?;
    let base = time(b)?;
    let shift = if flags & 1 != 0 { b.i16()? } else { 0 };
    (flags & 0b10 != 0).then_some(())?;
    let amount = short_float(b)??;
    let kind = b.u8()? & 0x0f;
    // A test with the maker's liquid says nothing about a person.
    if kind == 10 {
        return None;
    }
    // Moles or kilograms per litre.
    let mmol = if flags & 0b100 != 0 { amount * 1000.0 } else { amount * 100_000.0 / GLUCOSE_MG };
    let at = base.and_then(|t| t.checked_add_signed(TimeDelta::minutes(shift.into())));
    done(Measure::Glucose(mmol), at)
}

/// Pulse Oximeter: a single result, or values as long as the finger is in.
pub struct Oximeter;

impl Driver for Oximeter {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A5E, 0x2A5F]
    }

    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        oxygen(&mut Bytes(bytes), characteristic == 0x2A5F).into_iter().collect()
    }
}

fn oxygen(b: &mut Bytes, live: bool) -> Option<Reading> {
    let flags = b.u8()?;
    let (share, pulse) = (short_float(b)?, short_float(b)?);
    let at = if !live && flags & 1 != 0 { time(b)? } else { None };
    let value = Measure::Oxygen { share: share.filter(|s| *s > 0.0)?, pulse: pulse.filter(|p| *p > 0.0) };
    Some(Reading::Measured(Measured { value, at, live }))
}

/// Health Thermometer.
pub struct Thermometer;

impl Driver for Thermometer {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A1C]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        temperature(&mut Bytes(bytes)).into_iter().collect()
    }
}

fn temperature(b: &mut Bytes) -> Option<Reading> {
    let flags = b.u8()?;
    let degrees = long_float(b)?;
    let at = if flags & 0b10 != 0 { time(b)? } else { None };
    let degrees = degrees?;
    done(Measure::Temperature(if flags & 1 != 0 { (degrees - 32.0) / 1.8 } else { degrees }), at)
}

/// One line in the list of what came from a device.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub value: Measure,
    pub at: NaiveDateTime,
    /// The time is that of the transfer, as the clock of the device is wrong or missing.
    pub on_arrival: bool,
    pub live: bool,
    pub device: String,
}

/// What came since the page was opened, the newest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Results {
    pub rows: Vec<Row>,
    fat: Option<(String, f64, NaiveDateTime)>,
}

impl Results {
    pub fn add(&mut self, device: &str, m: Measured, now: NaiveDateTime) {
        // Meters keep a few months. A date far away means that the clock was never set.
        let own = m.at.filter(|t| *t <= now + TimeDelta::minutes(10) && *t > now - TimeDelta::days(366));
        let at = own.unwrap_or(now);
        let near = |t: NaiveDateTime| (t - at).abs() <= TimeDelta::minutes(2);
        let mut value = m.value;
        match &mut value {
            Measure::Fat(share) => {
                let same = |r: &&mut Row| r.device == device && near(r.at) && matches!(r.value, Measure::Weight { .. });
                if let Some(Measure::Weight { fat, .. }) = self.rows.iter_mut().find(same).map(|r| &mut r.value) {
                    *fat = Some(*share);
                } else {
                    self.fat = Some((device.into(), *share, at));
                }
                return;
            }
            Measure::Weight { fat, .. } if fat.is_none() => {
                *fat = self.fat.take_if(|f| f.0 == device && near(f.2)).map(|f| f.1);
            }
            _ => {}
        }
        let row = Row { value, at, on_arrival: own.is_none() && !m.live, live: m.live, device: device.into() };
        // Scales and cuffs often send a result twice.
        self.rows.retain(|r| {
            let again = r.at == row.at || row.on_arrival && r.on_arrival && near(r.at);
            r.device != row.device || !(row.live && r.live || again && same_kind(r.value, row.value))
        });
        let place = self.rows.iter().position(|r| r.at <= row.at).unwrap_or(self.rows.len());
        self.rows.insert(place, row);
    }
}

/// Whether both are the same result, or the same with more to it.
fn same_kind(a: Measure, b: Measure) -> bool {
    match (a, b) {
        (Measure::Weight { kg: a, .. }, Measure::Weight { kg: b, .. }) => (a - b).abs() < 0.001,
        (a, b) => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(characteristic: u16, bytes: &[u8]) -> Option<Measured> {
        let readings = crate::Sensor::default().value(characteristic, bytes);
        readings.first().map(|r| match r {
            Reading::Measured(m) => *m,
            other => panic!("{other:?}"),
        })
    }

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 3, day).unwrap().and_hms_opt(hour, minute, 0).unwrap()
    }

    const MORNING: [u8; 7] = [0xea, 0x07, 3, 9, 7, 30, 0];

    fn bytes(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn scales() {
        // 14 100 steps of 5 grams.
        let m = read(0x2A9D, &bytes(&[&[0b10, 0x14, 0x37], &MORNING])).unwrap();
        assert_eq!(m, Measured { value: Measure::Weight { kg: 70.5, fat: None }, at: Some(at(9, 7, 30)), live: false });
        let Some(Measured { value: Measure::Weight { kg, .. }, at: None, .. }) = read(0x2A9D, &[1, 0x98, 0x3a]) else {
            panic!()
        };
        assert!((kg - 68.04).abs() < 0.01, "150 pounds are {kg}");
        assert_eq!(read(0x2A9D, &[0, 0xff, 0xff]), None);
        // Fat alone, then fat with muscle and weight.
        assert_eq!(read(0x2A9C, &[0, 0, 0xd5, 0]).unwrap().value, Measure::Fat(21.3));
        let full = [0x10, 0x04, 0xd5, 0, 0x90, 1, 0x14, 0x37];
        assert_eq!(read(0x2A9C, &full).unwrap().value, Measure::Weight { kg: 70.5, fat: Some(21.3) });
    }

    #[test]
    fn cuffs() {
        let m = read(0x2A35, &bytes(&[&[0b110, 128, 0, 82, 0, 97, 0], &MORNING, &[64, 0]])).unwrap();
        assert_eq!(m.value, Measure::Pressure { upper: 128.0, lower: 82.0, pulse: Some(64.0) });
        assert_eq!(m.at, Some(at(9, 7, 30)));
        // 16.0 and 10.7 kilopascal with one digit after the point.
        let m = read(0x2A35, &[1, 160, 0xf0, 107, 0xf0, 0xff, 0x07]).unwrap();
        assert_eq!(m.value, Measure::Pressure { upper: 120.0, lower: 80.0, pulse: None });
        // Not a number: the cuff was too loose.
        assert_eq!(read(0x2A35, &[0, 0xff, 0x07, 0xff, 0x07, 0xff, 0x07]), None);
    }

    #[test]
    fn meters() {
        // 5.6 mmol/L as 56 x 10^-4 mol/L, ten minutes after the base time.
        let m = read(0x2A18, &bytes(&[&[0b111, 1, 0], &MORNING, &[10, 0, 56, 0xc0, 0x11]])).unwrap();
        let Measure::Glucose(mmol) = m.value else { panic!() };
        assert!((mmol - 5.6).abs() < 1e-9);
        assert_eq!(m.at, Some(at(9, 7, 40)));
        // 100 mg/dL as 100 x 10^-5 kg/L.
        let Measure::Glucose(mmol) =
            read(0x2A18, &bytes(&[&[0b10, 2, 0], &MORNING, &[100, 0xb0, 0x11]])).unwrap().value
        else {
            panic!()
        };
        assert!((mmol - 5.55).abs() < 0.001);
        // The liquid for checking the meter.
        assert_eq!(read(0x2A18, &bytes(&[&[0b10, 3, 0], &MORNING, &[100, 0xb0, 0x1a]])), None);
        assert_eq!(read(0x2A52, &[6, 0, 1, 1]), None);
    }

    #[test]
    fn oximeters_and_thermometers() {
        let m = read(0x2A5E, &bytes(&[&[1, 97, 0, 61, 0], &MORNING])).unwrap();
        assert_eq!((m.value, m.live), (Measure::Oxygen { share: 97.0, pulse: Some(61.0) }, false));
        let m = read(0x2A5F, &[0, 96, 0, 0xff, 0x07]).unwrap();
        assert_eq!((m.value, m.live), (Measure::Oxygen { share: 96.0, pulse: None }, true));
        // 36.7 degrees, and 98.6 Fahrenheit.
        let m = read(0x2A1C, &[0, 0x6f, 1, 0, 0xff]).unwrap();
        let Measure::Temperature(c) = m.value else { panic!() };
        assert!((c - 36.7).abs() < 1e-9);
        let Measure::Temperature(c) = read(0x2A1C, &[1, 0xda, 3, 0, 0xff]).unwrap().value else { panic!() };
        assert!((c - 37.0).abs() < 1e-9);
        assert_eq!(read(0x2A1C, &[0, 0xff, 0xff, 0x7f, 0]), None);
    }

    #[test]
    fn fat_and_weight_belong_together_and_nothing_is_there_twice() {
        let now = at(10, 8, 0);
        let weight = Measured { value: Measure::Weight { kg: 70.5, fat: None }, at: None, live: false };
        let fat = Measured { value: Measure::Fat(21.0), ..weight };
        for order in [[weight, fat, weight], [fat, weight, weight]] {
            let mut all = Results::default();
            order.into_iter().for_each(|m| all.add("Scale", m, now));
            assert_eq!(all.rows.len(), 1, "{all:?}");
            assert!(all.rows[0].on_arrival);
        }
        let mut all = Results::default();
        all.add("Scale", weight, now);
        all.add("Scale", fat, now);
        assert_eq!(all.rows[0].value, Measure::Weight { kg: 70.5, fat: Some(21.0) });
    }

    #[test]
    fn a_clock_that_was_never_set_is_not_believed() {
        let now = at(10, 8, 0);
        let sugar = |v, at| Measured { value: Measure::Glucose(v), at, live: false };
        let mut all = Results::default();
        all.add("Meter", sugar(5.0, Some(at(8, 7, 0))), now);
        all.add("Meter", sugar(6.0, Some(at(9, 7, 0))), now);
        all.add("Meter", sugar(6.0, Some(at(9, 7, 0))), now);
        all.add("Meter", sugar(7.0, NaiveDate::from_ymd_opt(2009, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0))), now);
        let list: Vec<_> = all.rows.iter().map(|r| (r.value, r.at, r.on_arrival)).collect();
        let want = [(7.0, now, true), (6.0, at(9, 7, 0), false), (5.0, at(8, 7, 0), false)];
        assert_eq!(list, want.map(|(v, t, a)| (Measure::Glucose(v), t, a)));
    }

    #[test]
    fn a_live_value_replaces_the_one_before() {
        let mut all = Results::default();
        for share in [95.0, 96.0, 97.0] {
            let value = Measure::Oxygen { share, pulse: None };
            all.add("Clip", Measured { value, at: None, live: true }, at(10, 8, share as u32 - 90));
        }
        assert_eq!(all.rows.len(), 1);
        assert_eq!(all.rows[0].value, Measure::Oxygen { share: 97.0, pulse: None });
    }
}
