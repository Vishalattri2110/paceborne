// SPDX-License-Identifier: Apache-2.0
//! Turns the bytes of Bluetooth sensors into values. The services and their formats are published
//! by the Bluetooth SIG (Assigned Numbers and the GATT Specification Supplement).
//!
//! A kind of sensor is one `Driver` in one file with recorded test data. The host connects, passes
//! every value it is sent to `Sensor::value` and gets back what it means.

mod bike;
mod heart;
mod machine;
mod measure;
mod run;
mod trainer;
pub mod wrist;

pub use measure::{Measure, Measured, Results, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use trainer::{Load, CONTROL};
pub use wrist::Wish;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reading {
    /// Beats per minute.
    Heart(u8),
    /// Milliseconds between two beats.
    Beat(f32),
    /// The sensor says that it does not touch the skin.
    NoContact,
    /// Metres per second.
    Speed(f32),
    /// Steps or turns per minute.
    Cadence(f32),
    Watts(i16),
    /// Metres since the machine was started.
    Distance(f64),
    /// Per cent.
    Incline(f32),
    Battery(u8),
    /// The machine agrees to be steered, or not.
    Steered(bool),
    /// Somebody touched a button of our app on the watch.
    Wish(Wish),
    /// A result for the diary and not for a run.
    Measured(Measured),
}

/// One kind of sensor.
pub trait Driver: Send {
    /// Short numbers of the characteristics that this driver reads.
    fn characteristics(&self) -> &'static [u16];
    fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading>;
}

pub fn drivers() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(heart::Heart),
        Box::new(run::Run),
        Box::<bike::Bike>::default(),
        Box::new(machine::Machine),
        Box::new(trainer::Trainer),
        Box::new(measure::Scale),
        Box::new(measure::Cuff),
        Box::new(measure::Glucose),
        Box::new(measure::Oximeter),
        Box::new(measure::Thermometer),
        Box::new(wrist::Wrist),
        Box::new(Battery),
    ]
}

struct Battery;

impl Driver for Battery {
    fn characteristics(&self) -> &'static [u16] {
        &[0x2A19]
    }

    fn value(&mut self, _: u16, bytes: &[u8]) -> Vec<Reading> {
        bytes.first().filter(|b| **b <= 100).map(|b| Reading::Battery(*b)).into_iter().collect()
    }
}

/// The services of sensors that can be used in a recording.
pub const SERVICES: [(u16, &str); 5] = [
    (0x180D, "Heart rate"),
    (0x1814, "Running speed and cadence"),
    (0x1816, "Cycling speed and cadence"),
    (0x1818, "Cycling power"),
    (0x1826, "Fitness machine"),
];

/// The services of devices that measure something about the body.
pub const METERS: [(u16, &str); 6] = [
    (0x181D, "Weight"),
    (0x181B, "Body composition"),
    (0x1810, "Blood pressure"),
    (0x1808, "Blood glucose"),
    (0x1822, "Blood oxygen"),
    (0x1809, "Temperature"),
];

/// What is written to a device after everything is listened to. Glucose meters send nothing before
/// they are asked for all their records.
pub const OPENINGS: [(u16, &[u8]); 2] = [(0x2A52, &[1, 1]), (CONTROL, trainer::REQUEST)];

/// Whether a driver reads this characteristic.
pub fn is_known(characteristic: u16) -> bool {
    drivers().iter().any(|d| d.characteristics().contains(&characteristic))
}

pub fn service_name(service: u16) -> Option<&'static str> {
    SERVICES.iter().chain(&METERS).find(|s| s.0 == service).map(|s| s.1)
}

/// A connected device, which can have several services at once.
pub struct Sensor {
    drivers: Vec<Box<dyn Driver>>,
}

impl Default for Sensor {
    fn default() -> Self {
        Sensor { drivers: drivers() }
    }
}

impl Sensor {
    pub fn value(&mut self, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        self.drivers
            .iter_mut()
            .find(|d| d.characteristics().contains(&characteristic))
            .map_or_else(Vec::new, |d| d.value(characteristic, bytes))
    }
}

/// All devices of a run by their addresses.
#[derive(Default)]
pub struct Sensors(BTreeMap<String, Sensor>);

impl Sensors {
    pub fn value(&mut self, address: &str, characteristic: u16, bytes: &[u8]) -> Vec<Reading> {
        if !self.0.contains_key(address) {
            self.0.insert(address.into(), Sensor::default());
        }
        self.0.get_mut(address).map_or_else(Vec::new, |s| s.value(characteristic, bytes))
    }
}

/// Reads numbers from the front of a value. Everything is little-endian.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u8(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes([self.u8()?, self.u8()?]))
    }

    fn i16(&mut self) -> Option<i16> {
        self.u16().map(|v| v as i16)
    }

    fn u24(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes([self.u8()?, self.u8()?, self.u8()?, 0]))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from(self.u16()?) | u32::from(self.u16()?) << 16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_unknown_values_are_no_harm() {
        let mut sensors = Sensors::default();
        for characteristic in [
            0x2A37, 0x2A53, 0x2A5B, 0x2A63, 0x2ACD, 0x2AD2, 0x2AD1, 0x2A19, 0x1234, 0x2A9D, 0x2A9C, 0x2A35, 0x2A18,
            0x2A52, 0x2A5E, 0x2A5F, 0x2A1C, 0xFA52,
        ] {
            for length in 0..24 {
                for fill in [0x00, 0xff, 0x5a] {
                    sensors.value("x", characteristic, &vec![fill; length]);
                }
            }
        }
        assert_eq!(sensors.value("x", 0x2A19, &[87]), [Reading::Battery(87)]);
    }
}
