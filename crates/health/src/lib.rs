// SPDX-License-Identifier: Apache-2.0
//! Daily health. Every value keeps the name of where it came from, and several sources of the same
//! thing are joined without counting twice.

pub mod connect;
pub mod day;
pub mod merge;

pub use day::Day;

use serde::{Deserialize, Serialize};

macro_rules! kinds {
    ($($id:ident $key:literal $name:literal $unit:literal $sum:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Kind {
            $(#[serde(rename = $key)] $id,)*
        }

        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Kind::$id,)*];

            pub fn key(self) -> &'static str {
                match self { $(Kind::$id => $key,)* }
            }

            pub fn name(self) -> &'static str {
                match self { $(Kind::$id => $name,)* }
            }

            pub fn unit(self) -> &'static str {
                match self { $(Kind::$id => $unit,)* }
            }

            /// Added up over a day; the others are looked at one by one.
            pub fn is_sum(self) -> bool {
                match self { $(Kind::$id => $sum,)* }
            }
        }
    };
}

kinds! {
    Steps "steps" "Steps" "" true;
    Distance "distance" "Distance" "m" true;
    Floors "floors" "Floors" "" true;
    Ascent "ascent" "Climbed" "m" true;
    Energy "energy" "Energy" "kcal" true;
    ActiveEnergy "active-energy" "Active energy" "kcal" true;
    Heart "heart" "Heart rate" "bpm" false;
    RestingHeart "resting-heart" "Resting heart rate" "bpm" false;
    Hrv "hrv" "Heart-rate variability" "ms" false;
    Breathing "breathing" "Breathing rate" "a minute" false;
    Oxygen "oxygen" "Blood oxygen" "%" false;
    SkinTemperature "skin-temperature" "Skin temperature" "\u{b0}C" false;
    BodyTemperature "body-temperature" "Body temperature" "\u{b0}C" false;
    Vo2Max "vo2max" "VO\u{2082} max" "ml/kg/min" false;
    Weight "weight" "Weight" "kg" false;
    BodyFat "body-fat" "Body fat" "%" false;
    Glucose "glucose" "Blood glucose" "mmol/l" false;
    BloodPressure "blood-pressure" "Blood pressure" "mmHg" false;
    Water "water" "Water" "l" true;
    Food "food" "Food" "kcal" true;
}

impl Kind {
    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.key() == key)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub kind: Kind,
    pub start_ms: i64,
    pub end_ms: i64,
    pub value: f64,
    /// The lower blood pressure, or the highest heart rate of the minute.
    pub value2: Option<f64>,
    /// The way it came: `health-connect`, `manual`, `phone`, `file`.
    pub source: String,
    /// The app that wrote it, such as `com.example.tracker`.
    pub origin: String,
    pub device: String,
    /// The name of the record at the source, to change or delete it.
    pub record: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StageKind {
    Awake,
    Light,
    Deep,
    Rem,
    /// Asleep, but the source does not say how.
    Asleep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub from_ms: i64,
    pub to_ms: i64,
    pub kind: StageKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sleep {
    pub record: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub offset_min: i32,
    pub stages: Vec<Stage>,
    pub source: String,
    pub origin: String,
    pub device: String,
}

impl Sleep {
    pub fn minutes(&self, kind: StageKind) -> f64 {
        self.stages.iter().filter(|s| s.kind == kind).map(|s| (s.to_ms - s.from_ms) as f64 / 60_000.0).sum()
    }

    /// Minutes asleep. Without stages, the whole time in bed.
    pub fn asleep(&self) -> f64 {
        let all = (self.end_ms - self.start_ms) as f64 / 60_000.0;
        if self.stages.is_empty() {
            all
        } else {
            [StageKind::Light, StageKind::Deep, StageKind::Rem, StageKind::Asleep].map(|k| self.minutes(k)).iter().sum()
        }
    }

    pub fn has_stages(&self) -> bool {
        self.stages.iter().any(|s| matches!(s.kind, StageKind::Light | StageKind::Deep | StageKind::Rem))
    }
}

/// A name for the origins that Paceborne knows by itself: the phone and its own recordings. Any other
/// origin comes back as it is, and the platform is asked for the name of that app.
pub fn origin_name(origin: &str) -> String {
    match origin {
        "android" | "com.google.android.healthconnect.controller" => "This phone".into(),
        "paceborne" => "Paceborne".into(),
        _ => origin.into(),
    }
}
