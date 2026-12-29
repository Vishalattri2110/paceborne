// SPDX-License-Identifier: Apache-2.0
//! Medicines with their times, and what was taken. The app reminds and counts. It never says how
//! much to take.

use crate::{Entry, Item, Keep};
use chrono::{Datelike as _, Days, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rhythm {
    #[default]
    Daily,
    /// On these days of the week.
    Weekdays(Vec<Weekday>),
    /// Every so many days from the first day on.
    Every(u32),
    /// So many days with it and so many without, from the first day on.
    Cycle { on: u32, off: u32 },
    /// Only when it is needed. There is nothing to miss.
    AsNeeded,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Medicine {
    pub id: String,
    pub name: String,
    /// As it is on the prescription, such as `1 tablet, 50 mg`.
    pub dose: String,
    #[serde(default)]
    pub rhythm: Rhythm,
    /// Minutes after midnight on the clock of the place where the person is.
    #[serde(default)]
    pub times: Vec<u32>,
    pub from: NaiveDate,
    #[serde(default)]
    pub to: Option<NaiveDate>,
    /// Pieces that are left, and how many belong to one dose.
    #[serde(default)]
    pub left: Option<f64>,
    #[serde(default)]
    pub pieces: Option<f64>,
    #[serde(default)]
    pub note: String,
}

impl Keep for Medicine {
    const KIND: &'static str = "medicine";
    fn id(&self) -> &str {
        &self.id
    }
}

/// What happened with one dose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dose {
    pub medicine: String,
    /// The planned time that it answers. Nothing for one that was taken as needed.
    #[serde(default)]
    pub due: Option<Due>,
    /// False when it was left out on purpose.
    pub taken: bool,
}

/// A planned time by the clock, so that a flight does not move it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Due {
    pub day: NaiveDate,
    pub minute: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Later,
    /// The time has come and it can still be answered.
    Now,
    Taken,
    Skipped,
    Missed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Planned {
    pub medicine: String,
    pub name: String,
    pub dose: String,
    pub due: Due,
    pub state: State,
}

/// After this many minutes a dose without an answer counts as missed.
const GRACE: i64 = 240;

/// What a person can do about a missed dose. The app cannot know more.
pub const MISSED: &str =
    "Look at the leaflet or ask your pharmacist what to do about a missed dose. Do not take a double \
dose to make up for it.";

impl Medicine {
    pub fn is_on(&self, day: NaiveDate) -> bool {
        if day < self.from || self.to.is_some_and(|t| day > t) {
            return false;
        }
        let n = (day - self.from).num_days();
        match &self.rhythm {
            Rhythm::Daily => true,
            Rhythm::Weekdays(days) => days.contains(&day.weekday()),
            Rhythm::Every(k) => n % i64::from((*k).max(1)) == 0,
            Rhythm::Cycle { on, off } => n % i64::from((on + off).max(1)) < i64::from(*on),
            Rhythm::AsNeeded => false,
        }
    }

    fn dues(&self, day: NaiveDate) -> Vec<Due> {
        if !self.is_on(day) {
            return Vec::new();
        }
        let mut times: Vec<u32> = self.times.iter().copied().filter(|t| *t < 1440).collect();
        times.sort_unstable();
        times.dedup();
        times.into_iter().map(|minute| Due { day, minute }).collect()
    }

    /// Days until the pack is empty, or nothing when it is not counted.
    pub fn days_left(&self, today: NaiveDate) -> Option<u32> {
        let each = self.pieces.filter(|p| *p > 0.0)?;
        let mut left = self.left?;
        for n in 1..=400u32 {
            let day = today + Days::new(u64::from(n));
            left -= self.dues(day).len() as f64 * each;
            if left < 0.0 {
                return Some(n - 1);
            }
        }
        None
    }
}

/// The doses of a day with their state. `now` is the day and minute on the present clock.
pub fn day(medicines: &[Medicine], entries: &[Entry], day: NaiveDate, now: Due) -> Vec<Planned> {
    let mut out = Vec::new();
    for m in medicines {
        for due in m.dues(day) {
            let answer = entries.iter().rev().find_map(|e| match &e.item {
                Item::Dose(d) if d.medicine == m.id && d.due == Some(due) => Some(d.taken),
                _ => None,
            });
            let gone = (now.day - due.day).num_days() * 1440 + i64::from(now.minute) - i64::from(due.minute);
            let state = match answer {
                Some(true) => State::Taken,
                Some(false) => State::Skipped,
                None if gone < 0 => State::Later,
                None if gone <= GRACE => State::Now,
                None => State::Missed,
            };
            out.push(Planned { medicine: m.id.clone(), name: m.name.clone(), dose: m.dose.clone(), due, state });
        }
    }
    out.sort_by(|a, b| (a.due, &a.name).cmp(&(b.due, &b.name)));
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub planned: u32,
    pub taken: u32,
    pub skipped: u32,
    pub missed: u32,
}

/// The doses whose time is over, from `from` to the present.
pub fn kept(medicine: &Medicine, entries: &[Entry], from: NaiveDate, now: Due) -> Kept {
    let mut out = Kept::default();
    let list = std::slice::from_ref(medicine);
    for d in from.max(medicine.from).iter_days().take_while(|d| *d <= now.day) {
        for p in day(list, entries, d, now) {
            match p.state {
                State::Taken => out.taken += 1,
                State::Skipped => out.skipped += 1,
                State::Missed => out.missed += 1,
                State::Later | State::Now => continue,
            }
            out.planned += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{at, date};

    fn pill() -> Medicine {
        Medicine {
            id: "m1".into(),
            name: "Examplin".into(),
            dose: "1 tablet".into(),
            rhythm: Rhythm::Daily,
            times: vec![1200, 480, 480],
            from: date("2026-03-01"),
            to: None,
            left: Some(7.0),
            pieces: Some(1.0),
            note: String::new(),
        }
    }

    fn dose(day: &str, minute: u32, taken: bool) -> Entry {
        let due = Some(Due { day: date(day), minute });
        at(day, i64::from(minute / 60), Item::Dose(Dose { medicine: "m1".into(), due, taken }))
    }

    #[test]
    fn a_day_shows_what_is_open() {
        let now = |minute| Due { day: date("2026-03-02"), minute };
        let states = |now, entries: &[Entry]| {
            day(&[pill()], entries, date("2026-03-02"), now).iter().map(|p| p.state).collect::<Vec<_>>()
        };
        assert_eq!(states(now(400), &[]), [State::Later, State::Later]);
        assert_eq!(states(now(500), &[]), [State::Now, State::Later]);
        assert_eq!(states(now(900), &[]), [State::Missed, State::Later]);
        assert_eq!(states(now(900), &[dose("2026-03-02", 480, true)]), [State::Taken, State::Later]);
        // An answer that was changed.
        let twice = [dose("2026-03-02", 480, true), dose("2026-03-02", 480, false)];
        assert_eq!(states(now(900), &twice)[0], State::Skipped);
        // An hour after midnight the evening dose can still be taken.
        let night = Due { day: date("2026-03-03"), minute: 0 };
        assert_eq!(states(night, &[])[1], State::Now);
    }

    #[test]
    fn rhythms() {
        let on = |rhythm| {
            let m = Medicine { rhythm, to: Some(date("2026-03-12")), ..pill() };
            (1..=14).filter(|d| m.is_on(date(&format!("2026-03-{d:02}")))).collect::<Vec<u32>>()
        };
        assert_eq!(on(Rhythm::Every(3)), [1, 4, 7, 10]);
        assert_eq!(on(Rhythm::Weekdays(vec![Weekday::Mon])), [2, 9]);
        assert_eq!(on(Rhythm::Cycle { on: 3, off: 2 }), [1, 2, 3, 6, 7, 8, 11, 12]);
        assert!(on(Rhythm::AsNeeded).is_empty());
        assert_eq!(on(Rhythm::Every(0)).len(), 12);
    }

    #[test]
    fn counts_what_was_kept_and_what_is_left() {
        let entries = [dose("2026-03-01", 480, true), dose("2026-03-01", 1200, true), dose("2026-03-02", 480, false)];
        let k = kept(&pill(), &entries, date("2026-01-01"), Due { day: date("2026-03-02"), minute: 1430 });
        assert_eq!(k, Kept { planned: 3, taken: 2, skipped: 1, missed: 0 });
        let k = kept(&pill(), &entries, date("2026-01-01"), Due { day: date("2026-03-03"), minute: 1000 });
        assert_eq!((k.planned, k.missed), (5, 2));
        assert_eq!(pill().days_left(date("2026-03-03")), Some(3));
        assert_eq!(Medicine { left: None, ..pill() }.days_left(date("2026-03-03")), None);
    }
}
