// SPDX-License-Identifier: Apache-2.0
//! What the nights of one month were like, in plain words.

use super::{need::Need, regular::spread_of_times, Night};
use crate::stats::{clock_mean, median};
use chrono::{Datelike as _, NaiveDate};

/// Fewer nights do not tell anything about a month.
const LEAST: usize = 10;
/// A night that is shorter than the need by no more than this counts as enough, in minutes.
const NEAR: f64 = 30.0;
/// Times count as steady when half of the nights are this close to the usual time, in minutes.
const STEADY: f64 = 30.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Month {
    pub first: NaiveDate,
    pub nights: u32,
    /// The usual time asleep in minutes, the one in the middle.
    pub asleep: f64,
    /// Nights that were long enough.
    pub enough: u32,
    /// Usual times of going to bed and getting up, in minutes after midnight.
    pub bed: f64,
    pub wake: f64,
    /// Half of the nights were within this many minutes of the usual time.
    pub spread: f64,
    /// Minutes asleep against the month before, when that has enough nights too.
    pub change: Option<f64>,
}

impl Month {
    pub fn title(&self) -> &'static str {
        // Two of three nights, without parts of numbers.
        let long = self.enough * 3 >= self.nights * 2;
        match (long, self.spread <= STEADY) {
            (true, true) => "Long enough, at steady times",
            (true, false) => "Long enough, at changing times",
            (false, true) => "Often short, at steady times",
            (false, false) => "Often short, at changing times",
        }
    }
}

fn alone(nights: &[&Night], first: NaiveDate, need: Need) -> Option<Month> {
    let of: Vec<Night> = nights.iter().filter(|n| n.day.with_day(1) == Some(first)).map(|n| (*n).clone()).collect();
    if of.len() < LEAST {
        return None;
    }
    let clock = |f: fn(&Night) -> f64| clock_mean(&of.iter().map(f).collect::<Vec<_>>());
    Some(Month {
        first,
        nights: of.len() as u32,
        asleep: median(&of.iter().map(Night::asleep).collect::<Vec<_>>())?,
        enough: of.iter().filter(|n| n.asleep() >= need.minutes - NEAR).count() as u32,
        bed: clock(Night::bed_clock)?,
        wake: clock(Night::wake_clock)?,
        spread: spread_of_times(&of)?,
        change: None,
    })
}

/// The months up to and with that of `today`, the newest first. Months with too few nights are left
/// out.
pub fn months(nights: &[Night], need: Need, today: NaiveDate) -> Vec<Month> {
    let known: Vec<&Night> = nights.iter().filter(|n| n.day <= today).collect();
    let mut firsts: Vec<NaiveDate> = known.iter().filter_map(|n| n.day.with_day(1)).collect();
    firsts.sort();
    firsts.dedup();
    let mut out: Vec<Month> = Vec::new();
    for first in firsts {
        let Some(mut month) = alone(&known, first, need) else { continue };
        let before = first.pred_opt().and_then(|d| d.with_day(1));
        month.change = out.last().filter(|m| Some(m.first) == before).map(|m| month.asleep - m.asleep);
        out.push(month);
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::tests::date,
        sleep::{nights, tests::*},
    };

    #[test]
    fn says_what_a_month_was_like() {
        let mut all = even("2026-01-01", 45);
        // Short nights in the second month, at very different times.
        for (i, s) in all.iter_mut().enumerate().skip(31) {
            let day = (date("2026-01-01") + chrono::Days::new(i as u64)).to_string();
            let from = if i % 2 == 0 { -120 } else { 90 };
            *s = sleep(&day, from, from + 330, 10, "band");
        }
        let (n, _) = nights(&all, &[]);
        let need = Need::new(Some(7.5), None);
        let m = months(&n, need, date("2026-02-14"));
        assert_eq!(
            m.iter().map(|m| (m.first, m.nights)).collect::<Vec<_>>(),
            [(date("2026-02-01"), 14), (date("2026-01-01"), 31)]
        );
        assert_eq!((m[1].title(), m[1].enough, m[1].change), ("Long enough, at steady times", 31, None));
        assert_eq!((m[0].title(), m[0].enough), ("Often short, at changing times", 0));
        assert!(m[0].change.unwrap() < -100.0);
        assert!((m[1].wake - 420.0).abs() < 15.0 && m[1].spread < 15.0);
    }

    #[test]
    fn few_nights_say_nothing() {
        let (n, _) = nights(&even("2026-01-25", 9), &[]);
        assert!(months(&n, Need::new(None, Some(40.0)), date("2026-02-14")).is_empty());
    }
}
