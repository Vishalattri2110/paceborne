// SPDX-License-Identifier: Apache-2.0
//! Times as other programs write them.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, TimeZone, Utc};

/// A moment and, when the text has one, the zone in minutes east of UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub ms: i64,
    pub offset_min: Option<i32>,
}

/// 1980 to 2100. Anything else is a clock that was never set, or damage.
pub fn is_sane(ms: i64) -> bool {
    (315_532_800_000..4_102_444_800_000).contains(&ms)
}

/// `2026-05-01T08:00:00Z`, with a zone, with parts of a second, or without a zone, which then
/// counts as UTC.
pub fn iso(text: &str) -> Option<Stamp> {
    let text = text.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(text) {
        let offset = t.offset().local_minus_utc() / 60;
        let named = !text.ends_with(['Z', 'z']);
        return Some(Stamp { ms: t.timestamp_millis(), offset_min: named.then_some(offset) });
    }
    let zoned = ["%Y-%m-%d %H:%M:%S %z", "%Y-%m-%d %H:%M:%S%.f%z", "%Y-%m-%dT%H:%M:%S%.f%z"];
    if let Some(t) = zoned.iter().find_map(|f| DateTime::parse_from_str(text, f).ok()) {
        return Some(Stamp { ms: t.timestamp_millis(), offset_min: Some(t.offset().local_minus_utc() / 60) });
    }
    local(text).map(|ms| Stamp { ms, offset_min: None })
}

const LOCAL: &[&str] = &[
    "%Y-%m-%dT%H:%M:%S%.f",
    "%Y-%m-%d %H:%M:%S%.f",
    "%Y-%m-%d %H:%M:%S%.f UTC",
    "%Y-%m-%dT%H:%M",
    "%Y-%m-%d %H:%M",
    "%m/%d/%y %H:%M:%S",
    "%m/%d/%Y %H:%M:%S",
    "%d.%m.%Y %H:%M:%S",
    "%d.%m.%Y %H:%M",
    "%Y/%m/%d %H:%M:%S",
    "%b %d, %Y, %I:%M:%S %p",
    "%b %d, %Y %I:%M:%S %p",
    "%d %b %Y, %H:%M:%S",
    "%d %b %Y %H:%M:%S",
];

const DAYS: &[&str] = &["%Y-%m-%d", "%m/%d/%y", "%m/%d/%Y", "%d.%m.%Y", "%Y/%m/%d", "%Y%m%d", "%b %d, %Y", "%d %b %Y"];

/// A time on the wall, in milliseconds as if it were UTC. A day alone is its midnight.
pub fn local(text: &str) -> Option<i64> {
    let text = text.trim().replace(['\u{202f}', '\u{a0}'], " ");
    LOCAL
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(&text, f).ok())
        .or_else(|| day(&text).map(|d| d.and_time(NaiveTime::MIN)))
        .map(|t| t.and_utc().timestamp_millis())
}

pub fn day(text: &str) -> Option<NaiveDate> {
    // `%Y` also takes the two digits of a short year, so the year is checked.
    let sane = |d: &NaiveDate| is_sane(d.and_time(NaiveTime::MIN).and_utc().timestamp_millis());
    DAYS.iter().find_map(|f| NaiveDate::parse_from_str(text.trim(), f).ok().filter(sane))
}

/// `1:05:07`, `5:07`, `307.5`, in seconds.
pub fn clock(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    parts.iter().try_fold(0.0, |sum, part| {
        let v: f64 = part.parse().ok().filter(|v: &f64| v.is_finite() && *v >= 0.0)?;
        Some(sum * 60.0 + v)
    })
}

/// `+05:30`, `-0100`, in minutes.
pub fn offset(text: &str) -> Option<i32> {
    let text = text.trim();
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        b'Z' => return Some(0),
        _ => return None,
    };
    let digits: String = digits.chars().filter(char::is_ascii_digit).collect();
    let (h, m) = (digits.get(..2)?.parse::<i32>().ok()?, digits.get(2..4).map_or(Some(0), |m| m.parse().ok())?);
    (h <= 15 && m < 60).then_some(sign * (h * 60 + m))
}

/// `2026-05-01T08:00:00.000Z`
pub fn write(ms: i64) -> String {
    match Utc.timestamp_millis_opt(ms).single() {
        Some(t) if ms % 1000 == 0 => t.to_rfc3339_opts(SecondsFormat::Secs, true),
        Some(t) => t.to_rfc3339_opts(SecondsFormat::Millis, true),
        None => "1970-01-01T00:00:00Z".into(),
    }
}

/// A guess of the zone from the place, by the sun and in whole hours. It is up to two hours off
/// and only serves to name the time of day.
pub fn zone_from_place(lon: f64) -> i32 {
    (lon / 15.0).round() as i32 * 60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times() {
        let ms = 1_777_622_400_000;
        let utc = Some(Stamp { ms, offset_min: None });
        assert_eq!(iso("2026-05-01T08:00:00Z"), utc);
        assert_eq!(iso("2026-05-01T08:00:00"), utc);
        assert_eq!(iso("2026-05-01T10:00:00+02:00"), Some(Stamp { ms, offset_min: Some(120) }));
        assert_eq!(iso("2026-05-01 10:00:00 +0200"), Some(Stamp { ms, offset_min: Some(120) }));
        assert_eq!(iso("2026-05-01 10:00:00.000+0200"), Some(Stamp { ms, offset_min: Some(120) }));
        assert_eq!(iso("2026-05-01T08:00:00.250Z").unwrap().ms, ms + 250);
        for text in ["05/01/26 08:00:00", "May 1, 2026, 8:00:00 AM", "2026-05-01 08:00", "1 May 2026, 08:00:00"] {
            assert_eq!(local(text), Some(ms), "{text}");
        }
        assert_eq!(local("2026-05-01"), Some(ms - 8 * 3_600_000));
        assert_eq!((iso("yesterday"), day("31/31/26")), (None, None));
        assert_eq!((write(ms), write(ms + 5)), ("2026-05-01T08:00:00Z".into(), "2026-05-01T08:00:00.005Z".into()));
    }

    #[test]
    fn reads_clocks() {
        assert_eq!((clock("1:05:07"), clock("5:07"), clock("30.5")), (Some(3907.0), Some(307.0), Some(30.5)));
        assert_eq!(
            (offset("+05:30"), offset("-0100"), offset("Z"), offset("x")),
            (Some(330), Some(-60), Some(0), None)
        );
        assert_eq!((clock("a"), clock("-1"), clock("1:2:3:4")), (None, None, None));
    }
}
