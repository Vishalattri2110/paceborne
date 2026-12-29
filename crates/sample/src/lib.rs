// SPDX-License-Identifier: Apache-2.0
//! Half a year of a made-up person. Every value comes from arithmetic and not from anybody's body.
//! The same day always gives the same data. All sources are named `Sample data`, so a screen that
//! shows where a number comes from also shows that it is a sample. Never mix it with real data: load
//! it into a store of its own.

mod body;
mod diary;
mod sport;

use chrono::{Days, NaiveDate};
use paceborne_diary::{food::Food, medicine::Medicine, record::Record, Entry};
use paceborne_gym::log::Log;
use paceborne_health::{sleep, sleep::Night, History, Kind, Reading, Sleep, Span};
use paceborne_train::totals;

pub const PERSON: &str = "Robin Sample";
pub const LABEL: &str = "Sample data of a made-up person";
pub const ORIGIN: &str = "Sample data";
pub const HEIGHT_CM: f64 = 174.0;
pub const BORN: i32 = 1986;
pub const DAYS: u64 = 182;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

pub struct Sample {
    pub spans: Vec<Span>,
    /// Without those that belong to the entries of the diary, see `all_readings`.
    pub readings: Vec<Reading>,
    pub sleeps: Vec<Sleep>,
    pub activities: Vec<totals::Entry>,
    /// Start and end of each activity.
    pub busy: Vec<(i64, i64)>,
    pub entries: Vec<Entry>,
    pub medicines: Vec<Medicine>,
    pub records: Vec<Record>,
    pub foods: Vec<Food>,
    pub logs: Vec<Log>,
}

/// One day of the person: everything else follows from it.
pub(crate) struct Today {
    pub day: NaiveDate,
    pub start: i64,
    /// 0 for the first day.
    pub n: usize,
    /// 0 to 1 over the half year.
    pub along: f64,
    /// 0 to 1 in the week with a cold.
    pub ill: f64,
    /// The device lay in a drawer.
    pub bare: bool,
    pub run: Option<Run>,
}

#[derive(Clone, Copy)]
pub(crate) struct Run {
    pub start: i64,
    pub meters: f64,
    pub seconds: f64,
}

/// Even numbers from 0 to 1 that depend only on the day and on what they are for.
pub(crate) fn dice(day: usize, what: u64) -> f64 {
    let mut x = (day as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ what.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Around zero, mostly within one and never more than two.
pub(crate) fn wave(day: usize, what: u64) -> f64 {
    (0..4).map(|i| dice(day, what * 16 + i)).sum::<f64>() - 2.0
}

impl Sample {
    /// The half year up to `now_ms`. `offset_min` are the minutes of the clock east of UTC.
    pub fn new(now_ms: i64, offset_min: i32) -> Sample {
        let today = paceborne_train::day_at(now_ms, offset_min);
        let spans = Span::days(today - Days::new(DAYS - 1), today, offset_min);
        let days: Vec<Today> = spans.iter().enumerate().map(|(n, s)| Today::new(n, s)).collect();
        let mut out = Sample {
            readings: days.iter().flat_map(body::readings).collect(),
            sleeps: days.iter().filter_map(|d| body::sleep(d, offset_min)).collect(),
            activities: days.iter().filter_map(sport::activity).collect(),
            busy: days.iter().filter_map(|d| d.run.map(|r| (r.start, r.start + (r.seconds * 1000.0) as i64))).collect(),
            entries: days.iter().flat_map(|d| diary::entries(d, offset_min)).collect(),
            medicines: diary::medicines(spans[0].day),
            records: diary::records(today),
            foods: diary::foods(),
            logs: sport::logs(&days),
            spans,
        };
        // Nothing comes from the future.
        out.readings.retain(|r| r.end_ms <= now_ms);
        out.sleeps.retain(|s| s.end_ms <= now_ms);
        out.busy.retain(|b| b.1 <= now_ms);
        out.activities.truncate(out.busy.len());
        out.entries.retain(|e| e.at_ms <= now_ms);
        out.logs.retain(|l| l.end_ms <= now_ms);
        out
    }

    /// With the values that the diary adds, such as weight and water.
    pub fn all_readings(&self) -> Vec<Reading> {
        let diary = self.entries.iter().flat_map(|e| e.readings()).map(|r| Reading { origin: ORIGIN.into(), ..r });
        self.readings.iter().cloned().chain(diary).collect()
    }

    pub fn histories(&self) -> Vec<History> {
        let all = self.all_readings();
        let one = |k: &Kind| History::new(&all, *k, &self.spans, &[]);
        Kind::ALL.iter().map(one).filter(|h| !h.days.is_empty()).collect()
    }

    pub fn nights(&self) -> Vec<Night> {
        sleep::nights(&self.sleeps, &[]).0
    }
}

impl Today {
    fn new(n: usize, span: &Span) -> Today {
        let along = n as f64 / DAYS as f64;
        // The cold begins about six weeks before the end and is over after nine days.
        let since = n as f64 - (DAYS as f64 - 44.0);
        let ill = if (0.0..9.0).contains(&since) { (1.0 - (since - 2.5).abs() / 6.5).max(0.0) } else { 0.0 };
        let mut out = Today {
            day: span.day,
            start: span.from_ms,
            n,
            along,
            ill,
            bare: dice(n, 1) < 0.04 && ill == 0.0,
            run: None,
        };
        out.run = sport::run(&out);
        out
    }

    pub(crate) fn at(&self, hours: f64) -> i64 {
        self.start + (hours * HOUR as f64) as i64
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
