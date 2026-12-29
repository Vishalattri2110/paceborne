// SPDX-License-Identifier: Apache-2.0
//! Mood, stress, symptoms and quiet minutes, as people enter them.

use crate::{Entry, Item};
use chrono::NaiveDate;
use paceborne_health::Numbers;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mood {
    /// 1 to 5, see `WORDS`.
    pub mood: u8,
    /// 1 to 5, relaxed to very tense.
    pub stress: Option<u8>,
    pub tags: Vec<String>,
}

pub const WORDS: [&str; 5] = ["Very low", "Low", "All right", "Good", "Very good"];
pub const STRESS: [&str; 5] = ["Relaxed", "Mostly calm", "Some tension", "Tense", "Very tense"];
pub const TAGS: [&str; 16] = [
    "Work",
    "Family",
    "Friends",
    "Alone",
    "Outside",
    "Sport",
    "Rest",
    "Travel",
    "Poor sleep",
    "Good sleep",
    "Alcohol",
    "Coffee late",
    "Illness",
    "Pain",
    "Worries",
    "Good news",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Symptom {
    pub name: String,
    /// 1 mild, 2 clear, 3 strong.
    #[serde(default = "mild")]
    pub strength: u8,
}

fn mild() -> u8 {
    1
}

pub const SYMPTOMS: [&str; 18] = [
    "Headache",
    "Migraine",
    "Fever",
    "Cough",
    "Sore throat",
    "Runny nose",
    "Stomach pain",
    "Nausea",
    "Diarrhoea",
    "Heartburn",
    "Dizziness",
    "Tiredness",
    "Back pain",
    "Joint pain",
    "Muscle pain",
    "Rash",
    "Short breath",
    "Allergy",
];

/// A breathing exercise or a meditation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calm {
    pub minutes: f64,
    pub what: String,
    /// Heart-rate variability before and after, in milliseconds.
    #[serde(default)]
    pub hrv: Option<(f64, f64)>,
}

/// The mean mood of each day.
pub fn by_day(entries: &[Entry], stress: bool) -> Numbers {
    let mut all: BTreeMap<NaiveDate, (f64, f64)> = BTreeMap::new();
    for e in entries {
        if let Item::Mood(m) = &e.item {
            if let Some(v) = if stress { m.stress } else { Some(m.mood) } {
                let cell = all.entry(e.day()).or_default();
                *cell = (cell.0 + f64::from(v), cell.1 + 1.0);
            }
        }
    }
    all.into_iter().map(|(d, (sum, n))| (d, sum / n)).collect()
}

/// Two things that went together. It does not say that one made the other.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    pub tag: String,
    /// Mean mood on days with the tag less that on days without it.
    pub difference: f64,
    pub with: usize,
    pub without: usize,
}

/// Tags with at least five days with and without them, the biggest difference first. Differences
/// that could be chance are left out.
pub fn links(entries: &[Entry]) -> Vec<Link> {
    let days = by_day(entries, false);
    let mut tags: BTreeMap<&str, BTreeSet<NaiveDate>> = BTreeMap::new();
    for e in entries {
        if let Item::Mood(m) = &e.item {
            for t in &m.tags {
                tags.entry(t).or_default().insert(e.day());
            }
        }
    }
    let mut out: Vec<Link> = tags
        .into_iter()
        .filter_map(|(tag, on)| {
            let (with, without): (Vec<_>, Vec<_>) = days.iter().partition(|(d, _)| on.contains(d));
            let v = |l: &[(&NaiveDate, &f64)]| l.iter().map(|x| *x.1).collect::<Vec<f64>>();
            let (a, b) = (v(&with), v(&without));
            if a.len() < 5 || b.len() < 5 {
                return None;
            }
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let var = |v: &[f64]| v.iter().map(|x| (x - mean(v)).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
            let error = (var(&a) / a.len() as f64 + var(&b) / b.len() as f64).sqrt();
            let difference = mean(&a) - mean(&b);
            // Many tags are tried, so more than the usual two errors are asked for.
            (difference.abs() > 3.0 * error.max(0.1)).then(|| Link {
                tag: tag.into(),
                difference,
                with: a.len(),
                without: b.len(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.difference.abs().total_cmp(&a.difference.abs()));
    out
}

/// Shown when the mood was low on most days of two weeks.
pub const LOW: &str = "Your entries were low on most days of the last two weeks. You do not have to manage that alone: talk \
to somebody you trust or to a doctor. If you think of harming yourself, call the emergency number or a crisis line now.";

pub fn is_low(entries: &[Entry], today: NaiveDate) -> bool {
    let days = by_day(entries, false);
    let recent: Vec<f64> = days.range(today - chrono::Days::new(13)..=today).map(|(_, v)| *v).collect();
    recent.len() >= 7 && recent.iter().filter(|v| **v <= 2.0).count() * 10 >= recent.len() * 7
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{at, date};
    use chrono::Days;

    fn mood(day: u64, mood: u8, tags: &[&str]) -> Entry {
        let day = (date("2026-03-01") + Days::new(day)).to_string();
        let tags = tags.iter().map(|t| t.to_string()).collect();
        at(&day, 20, Item::Mood(Mood { mood, stress: Some(6 - mood), tags }))
    }

    #[test]
    fn finds_what_goes_together() {
        let list: Vec<Entry> = (0..24)
            .map(|i| match i % 3 {
                0 => mood(i, 5, &["Outside", "Work"]),
                1 => mood(i, 3, &["Work"]),
                _ => mood(i, 2 + (i % 2) as u8, &[]),
            })
            .collect();
        let l = links(&list);
        assert_eq!(l[0].tag, "Outside");
        assert!(l[0].difference > 1.5 && (l[0].with, l[0].without) == (8, 16));
        assert!(links(&list[..8]).is_empty());
        assert_eq!(by_day(&list, true)[&date("2026-03-01")], 1.0);
    }

    #[test]
    fn sees_two_low_weeks() {
        let low: Vec<Entry> = (0..12).map(|i| mood(i, if i == 4 { 4 } else { 2 }, &[])).collect();
        assert!(is_low(&low, date("2026-03-13")));
        assert!(!is_low(&low, date("2026-04-13")));
        let fine: Vec<Entry> = (0..12).map(|i| mood(i, 3, &[])).collect();
        assert!(!is_low(&fine, date("2026-03-13")));
    }
}
