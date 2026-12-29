// SPDX-License-Identifier: Apache-2.0
//! Daily values and nights from files, in one neutral form. Nothing is joined or added up here.

use serde::{Deserialize, Serialize};

/// What was measured. The unit belongs to the kind and never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Number of steps in the time.
    Steps,
    /// Metres in the time.
    Distance,
    /// Number of floors in the time.
    Floors,
    /// Kilocalories above rest.
    ActiveEnergy,
    /// Kilocalories with rest.
    TotalEnergy,
    /// Beats per minute.
    HeartRate,
    /// Beats per minute, one for a day.
    RestingHeart,
    /// Milliseconds, as the root of the mean square of differences (RMSSD).
    HeartVariability,
    /// Milliseconds, as the standard deviation (SDNN). Not to be mixed with the other one.
    HeartVariabilitySdnn,
    /// Per cent.
    Oxygen,
    /// Breaths per minute.
    Breathing,
    /// Degrees Celsius above or below the own normal.
    SkinTemperatureChange,
    /// Degrees Celsius.
    BodyTemperature,
    /// Kilograms.
    Weight,
    /// Per cent.
    BodyFat,
    /// Kilograms.
    LeanMass,
    /// Metres.
    Height,
    /// Millilitres.
    Water,
    /// Kilocalories eaten.
    Food,
    /// Millimoles per litre.
    Glucose,
    /// Millimetres of mercury, with the lower value in `second`.
    BloodPressure,
    /// Millilitres per kilogram and minute.
    Vo2Max,
    /// The maker's own number from 0 to 100.
    Stress,
    /// Minutes of calm exercises.
    Mindful,
    /// Minutes of movement that counts, as the maker counted them.
    ActiveMinutes,
}

impl Kind {
    pub fn unit(self) -> &'static str {
        match self {
            Kind::Steps | Kind::Floors | Kind::Stress => "",
            Kind::Distance | Kind::Height => "m",
            Kind::ActiveEnergy | Kind::TotalEnergy | Kind::Food => "kcal",
            Kind::HeartRate | Kind::RestingHeart | Kind::Breathing => "/min",
            Kind::HeartVariability | Kind::HeartVariabilitySdnn => "ms",
            Kind::Oxygen | Kind::BodyFat => "%",
            Kind::SkinTemperatureChange | Kind::BodyTemperature => "\u{b0}C",
            Kind::Weight | Kind::LeanMass => "kg",
            Kind::Water => "ml",
            Kind::Glucose => "mmol/l",
            Kind::BloodPressure => "mmHg",
            Kind::Vo2Max => "ml/kg/min",
            Kind::Mindful | Kind::ActiveMinutes => "min",
        }
    }

    /// Outside of this a value is damage and not a measurement.
    fn range(self) -> (f64, f64) {
        match self {
            Kind::Steps => (0.0, 200_000.0),
            Kind::Distance => (0.0, 1_000_000.0),
            Kind::Floors => (0.0, 5000.0),
            Kind::ActiveEnergy | Kind::TotalEnergy | Kind::Food => (0.0, 30_000.0),
            Kind::HeartRate | Kind::RestingHeart => (20.0, 250.0),
            Kind::HeartVariability | Kind::HeartVariabilitySdnn => (1.0, 500.0),
            Kind::Oxygen => (50.0, 100.0),
            Kind::Breathing => (4.0, 60.0),
            Kind::SkinTemperatureChange => (-15.0, 15.0),
            Kind::BodyTemperature => (30.0, 45.0),
            Kind::Weight | Kind::LeanMass => (2.0, 500.0),
            Kind::BodyFat => (1.0, 80.0),
            Kind::Height => (0.3, 2.8),
            Kind::Water => (0.0, 20_000.0),
            Kind::Glucose => (0.5, 60.0),
            Kind::BloodPressure => (30.0, 300.0),
            Kind::Vo2Max => (5.0, 100.0),
            Kind::Stress => (0.0, 100.0),
            Kind::Mindful | Kind::ActiveMinutes => (0.0, 2880.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub kind: Kind,
    /// Milliseconds since 1970.
    pub start_ms: i64,
    /// The same as the start for a single moment.
    pub end_ms: i64,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<f64>,
    /// The kind of file, such as `tracker-export`.
    pub source: String,
    /// The app or device named in the file.
    #[serde(default)]
    pub origin: String,
}

impl Reading {
    /// `None` for times and values that cannot be.
    pub fn new(kind: Kind, start_ms: i64, end_ms: i64, value: f64, source: &str) -> Option<Reading> {
        let (low, high) = kind.range();
        let fits = (low..=high).contains(&value) && crate::time::is_sane(start_ms) && crate::time::is_sane(end_ms);
        (fits && start_ms <= end_ms).then(|| Reading {
            kind,
            start_ms,
            end_ms,
            value,
            second: None,
            source: source.into(),
            origin: String::new(),
        })
    }

    pub fn from(mut self, origin: &str) -> Reading {
        self.origin = origin.into();
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageKind {
    Awake,
    /// A short waking of less than three minutes that some makers note on top of the stages.
    Restless,
    /// Asleep, without a word on how deep.
    Asleep,
    Light,
    Deep,
    Rem,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub kind: StageKind,
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sleep {
    pub start_ms: i64,
    pub end_ms: i64,
    /// Minutes east of UTC, when the file says so.
    #[serde(default)]
    pub offset_min: Option<i32>,
    /// In order and without overlaps. Empty when only start and end are known.
    #[serde(default)]
    pub stages: Vec<Stage>,
    /// Short beside the night.
    #[serde(default)]
    pub nap: bool,
    pub source: String,
    #[serde(default)]
    pub origin: String,
}

impl Sleep {
    /// Puts the stages in order and cuts overlaps, the later one gives way.
    pub fn new(start_ms: i64, end_ms: i64, mut stages: Vec<Stage>, source: &str) -> Option<Sleep> {
        let long = end_ms - start_ms;
        if !crate::time::is_sane(start_ms) || !crate::time::is_sane(end_ms) || !(60_000..=172_800_000).contains(&long) {
            return None;
        }
        stages.sort_by_key(|s| (s.start_ms, s.end_ms));
        let mut at = start_ms;
        stages.retain_mut(|s| {
            s.start_ms = s.start_ms.max(at);
            s.end_ms = s.end_ms.min(end_ms);
            let real = s.end_ms > s.start_ms;
            if real {
                at = s.end_ms;
            }
            real
        });
        Some(Sleep {
            start_ms,
            end_ms,
            offset_min: None,
            stages,
            nap: false,
            source: source.into(),
            origin: String::new(),
        })
    }

    /// Minutes asleep: all stages that are no waking, or the whole time when there are none.
    pub fn asleep_min(&self) -> f64 {
        if self.stages.is_empty() {
            return (self.end_ms - self.start_ms) as f64 / 60_000.0;
        }
        let asleep = self.stages.iter().filter(|s| !matches!(s.kind, StageKind::Awake | StageKind::Restless));
        asleep.map(|s| (s.end_ms - s.start_ms) as f64 / 60_000.0).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: i64 = 1_777_622_400_000;

    #[test]
    fn refuses_what_cannot_be() {
        assert!(Reading::new(Kind::HeartRate, T, T, 61.0, "x").is_some());
        assert!(Reading::new(Kind::HeartRate, T, T, 0.0, "x").is_none());
        assert!(Reading::new(Kind::Steps, T, T - 1, 5.0, "x").is_none());
        assert!(Reading::new(Kind::Steps, 0, T, 5.0, "x").is_none());
        assert!(Reading::new(Kind::Weight, T, T, f64::NAN, "x").is_none());
    }

    #[test]
    fn stages_do_not_overlap() {
        let s = |kind, a: i64, b: i64| Stage { kind, start_ms: T + a * 60_000, end_ms: T + b * 60_000 };
        let night = Sleep::new(
            T,
            T + 60 * 60_000,
            vec![
                s(StageKind::Deep, 20, 40),
                s(StageKind::Light, 0, 25),
                s(StageKind::Awake, 40, 90),
                s(StageKind::Rem, 30, 35),
            ],
            "x",
        )
        .unwrap();
        let kinds: Vec<_> = night.stages.iter().map(|s| (s.end_ms - s.start_ms) / 60_000).collect();
        assert_eq!(kinds, [25, 15, 20]);
        assert_eq!(night.asleep_min(), 40.0);
        assert!(Sleep::new(T, T, vec![], "x").is_none());
    }
}
