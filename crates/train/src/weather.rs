// SPDX-License-Identifier: Apache-2.0
//! The weather of an activity, from the open service of open-meteo.com (data under CC BY 4.0).
//! Only asked when it is switched on. It gets a place rounded to about ten kilometres and a day.

use chrono::{DateTime, NaiveDate, Utc};
use paceborne_core::geo::Pos;
use serde::{Deserialize, Serialize};

/// The name under which an activity keeps it.
pub const KEY: &str = "weather";
pub const SOURCE: &str = "open-meteo.com";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weather {
    pub celsius: f64,
    /// Per cent.
    pub humidity: Option<f64>,
    /// Millimetres in that hour.
    pub rain: Option<f64>,
    /// Metres per second.
    pub wind: Option<f64>,
    /// Where the wind comes from, in degrees.
    pub from: Option<f64>,
    /// A number of the World Meteorological Organization, table 4677.
    pub code: Option<u8>,
}

/// Recent days come from the forecast service, older ones from the archive.
pub fn address(pos: Pos, start_ms: i64, now_ms: i64) -> Option<String> {
    let day = DateTime::<Utc>::from_timestamp_millis(start_ms)?.date_naive();
    let age = (DateTime::<Utc>::from_timestamp_millis(now_ms)?.date_naive() - day).num_days();
    if !(0..=30_000).contains(&age) || day < NaiveDate::from_ymd_opt(1940, 1, 2)? {
        return None;
    }
    let host = if age <= 60 { "api.open-meteo.com/v1/forecast" } else { "archive-api.open-meteo.com/v1/archive" };
    Some(format!(
        "https://{host}?latitude={:.1}&longitude={:.1}&start_date={day}&end_date={day}\
         &hourly=temperature_2m,relative_humidity_2m,precipitation,weather_code,wind_speed_10m,wind_direction_10m\
         &wind_speed_unit=ms&timezone=GMT",
        pos.lat, pos.lon
    ))
}

#[derive(Deserialize)]
struct Answer {
    hourly: Hourly,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    #[serde(default)]
    relative_humidity_2m: Vec<Option<f64>>,
    #[serde(default)]
    precipitation: Vec<Option<f64>>,
    #[serde(default)]
    weather_code: Vec<Option<f64>>,
    #[serde(default)]
    wind_speed_10m: Vec<Option<f64>>,
    #[serde(default)]
    wind_direction_10m: Vec<Option<f64>>,
}

/// The hour that is nearest to the moment, if it is in the answer.
pub fn read(json: &[u8], at_ms: i64) -> Option<Weather> {
    let h = serde_json::from_slice::<Answer>(json).ok()?.hourly;
    let hour = DateTime::<Utc>::from_timestamp_millis(at_ms)?.format("%Y-%m-%dT%H:00").to_string();
    let i = h.time.iter().position(|t| *t == hour)?;
    let value =
        |all: &[Option<f64>], low: f64, high: f64| all.get(i).copied().flatten().filter(|v| (low..=high).contains(v));
    Some(Weather {
        celsius: value(&h.temperature_2m, -90.0, 65.0)?,
        humidity: value(&h.relative_humidity_2m, 0.0, 100.0),
        rain: value(&h.precipitation, 0.0, 500.0),
        wind: value(&h.wind_speed_10m, 0.0, 120.0),
        from: value(&h.wind_direction_10m, 0.0, 360.0),
        code: value(&h.weather_code, 0.0, 99.0).map(|c| c as u8),
    })
}

impl Weather {
    /// The sky in words, by the WMO number.
    pub fn sky(&self) -> Option<&'static str> {
        Some(match self.code? {
            0 => "Clear",
            1 => "Mostly clear",
            2 => "Some clouds",
            3 => "Cloudy",
            45 | 48 => "Fog",
            51..=57 => "Drizzle",
            61 => "Light rain",
            63 => "Rain",
            65 => "Heavy rain",
            66 | 67 => "Freezing rain",
            71..=77 => "Snow",
            80 | 81 => "Showers",
            82 => "Heavy showers",
            85 | 86 => "Snow showers",
            95..=99 => "Thunderstorm",
            _ => return None,
        })
    }

    /// The side the wind comes from.
    pub fn wind_from(&self) -> Option<&'static str> {
        let names = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
        self.wind.filter(|w| *w >= 0.5)?;
        Some(names[((self.from? + 22.5) / 45.0) as usize % 8])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400_000;
    // 2026-12-28 13:20 UTC.
    const AT: i64 = 1_798_416_000_000 + 13 * 3_600_000 + 20 * 60_000;

    #[test]
    fn asks_with_a_rough_place() {
        let pos = Pos { lat: 52.123_456, lon: -7.987_654 };
        let url = address(pos, AT, AT + DAY).unwrap();
        assert!(
            url.starts_with("https://api.open-meteo.com/v1/forecast?latitude=52.1&longitude=-8.0&start_date="),
            "{url}"
        );
        assert!(!url.contains("123") && !url.contains("987") && !url.contains(' '));
        assert!(address(pos, AT, AT + 200 * DAY).unwrap().contains("archive-api"));
        assert_eq!(address(pos, AT + 3 * DAY, AT), None);
    }

    #[test]
    fn reads_the_hour() {
        let hour =
            |h: i64| DateTime::<Utc>::from_timestamp_millis(AT + h * 3_600_000).unwrap().format("%Y-%m-%dT%H:00");
        let json = format!(
            r#"{{"hourly":{{"time":["{}","{}"],"temperature_2m":[7.5,8.0],"relative_humidity_2m":[81,null],
            "precipitation":[0.4,0],"weather_code":[61,3],"wind_speed_10m":[4.2,0.1],"wind_direction_10m":[350,90]}}}}"#,
            hour(0),
            hour(1)
        );
        let w = read(json.as_bytes(), AT).unwrap();
        assert_eq!(
            (w.celsius, w.humidity, w.sky(), w.wind_from()),
            (7.5, Some(81.0), Some("Light rain"), Some("north"))
        );
        let next = read(json.as_bytes(), AT + 3_600_000).unwrap();
        assert_eq!((next.humidity, next.sky(), next.wind_from()), (None, Some("Cloudy"), None));
        assert_eq!(read(json.as_bytes(), AT + DAY), None);
        assert_eq!(read(b"<html>", AT), None);
    }
}
