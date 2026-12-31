// SPDX-License-Identifier: Apache-2.0
//! Numbers as people read them.

use crate::sport::{Rate, Sport};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    #[default]
    Metric,
    Imperial,
}

pub const MILE: f64 = 1609.344;

impl Units {
    /// A kilometre or a mile in metres.
    pub fn long(self) -> f64 {
        match self {
            Units::Metric => 1000.0,
            Units::Imperial => MILE,
        }
    }

    pub fn long_name(self) -> &'static str {
        match self {
            Units::Metric => "km",
            Units::Imperial => "mi",
        }
    }

    /// `12.34`, `0.00`, from 100 on `123.4`, from 1000 on `1,234`.
    pub fn distance(self, meters: f64) -> String {
        let v = meters.max(0.0) / self.long();
        // Cut and not rounded: 4.999 km is not yet 5.00.
        if v >= 1000.0 {
            count(v as i64)
        } else if v >= 100.0 {
            format!("{:.1}", (v * 10.0).floor() / 10.0)
        } else {
            format!("{:.2}", (v * 100.0 + 1e-6).floor() / 100.0)
        }
    }

    pub fn distance_named(self, meters: f64) -> String {
        format!("{} {}", self.distance(meters), self.long_name())
    }

    pub fn height(self, meters: f64) -> String {
        match self {
            Units::Metric => format!("{} m", count(meters.round() as i64)),
            Units::Imperial => format!("{} ft", count((meters / 0.3048).round() as i64)),
        }
    }

    /// The length of one step.
    pub fn step(self, meters: f64) -> String {
        match self {
            Units::Metric => format!("{} cm", (meters * 100.0).round()),
            Units::Imperial => format!("{} in", (meters / 0.0254).round()),
        }
    }

    /// Pace or speed for a sport, without its unit. A dash when it is not known.
    pub fn rate(self, sport: Sport, speed: Option<f64>) -> String {
        let Some(speed) = speed.filter(|s| s.is_finite() && *s > 0.2) else { return "\u{2013}".into() };
        match sport.rate() {
            Rate::Pace | Rate::None => pace(self.long() / speed),
            Rate::SwimPace => pace(if self == Units::Metric { 100.0 } else { 91.44 } / speed),
            Rate::Speed => format!("{:.1}", speed * 3600.0 / self.long()),
        }
    }

    pub fn rate_name(self, sport: Sport) -> &'static str {
        match (sport.rate(), self) {
            (Rate::Pace | Rate::None, Units::Metric) => "/km",
            (Rate::Pace | Rate::None, Units::Imperial) => "/mi",
            (Rate::SwimPace, Units::Metric) => "/100 m",
            (Rate::SwimPace, Units::Imperial) => "/100 yd",
            (Rate::Speed, Units::Metric) => "km/h",
            (Rate::Speed, Units::Imperial) => "mph",
        }
    }
}

fn pace(seconds: f64) -> String {
    let s = seconds.round() as u64;
    if s >= 3600 {
        return "\u{2013}".into();
    }
    format!("{}:{:02}", s / 60, s % 60)
}

/// `5:07`, `1:05:07`.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// `42 min`, `1 h 05 min`.
pub fn duration(seconds: f64) -> String {
    let m = (seconds.max(0.0) / 60.0).round() as u64;
    if m >= 60 {
        format!("{} h {:02} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}

/// `12,345`
pub fn count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers() {
        let m = Units::Metric;
        assert_eq!(m.distance(4999.0), "4.99");
        assert_eq!(m.distance(5000.0), "5.00");
        assert_eq!(m.distance(123_456.0), "123.4");
        assert_eq!((m.distance(1_048_800.0), m.height(6882.4)), ("1,048".into(), "6,882 m".into()));
        assert_eq!(Units::Imperial.distance(5000.0), "3.10");
        assert_eq!(m.rate(Sport::Run, Some(1000.0 / 299.6)), "5:00");
        assert_eq!(m.rate(Sport::Run, None), "\u{2013}");
        assert_eq!(m.rate(Sport::Ride, Some(10.0)), "36.0");
        assert_eq!(m.rate(Sport::PoolSwim, Some(1.0)), "1:40");
        assert_eq!((clock(307.9), clock(3907.0)), ("5:07".into(), "1:05:07".into()));
        assert_eq!((duration(2520.0), duration(3900.0)), ("42 min".into(), "1 h 05 min".into()));
        assert_eq!((count(1_234_567), count(999), count(-1000)), ("1,234,567".into(), "999".into(), "-1,000".into()));
    }
}
