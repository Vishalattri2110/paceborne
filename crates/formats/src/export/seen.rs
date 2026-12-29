// SPDX-License-Identifier: Apache-2.0
//! Archives often hold the same thing twice, in an old and a new form. The better form is read
//! first, and what comes later only fills the holes.

use super::{Item, Zone};
use crate::{reading::Kind, twin::is_same};
use paceborne_core::track::Activity;
use std::collections::HashSet;

#[derive(Default)]
pub struct Seen {
    activities: Vec<Activity>,
    nights: Vec<(i64, i64)>,
    days: HashSet<(Kind, i64)>,
    /// Days of the form that is being read, which do not shut out each other.
    now: HashSet<(Kind, i64)>,
}

impl Seen {
    /// The next form begins.
    pub fn next_form(&mut self) {
        self.days.extend(self.now.drain());
    }

    pub fn is_new(&mut self, item: &Item, zone: &Zone) -> bool {
        match item {
            Item::Recording(r) => {
                let new = !self.activities.iter().any(|a| is_same(a, &r.activity));
                if new {
                    // The laps and extras are not needed for comparing.
                    let summary = r.activity.summary.clone();
                    let (sport, start_ms) = (r.activity.sport, r.activity.start_ms);
                    self.activities.push(Activity { sport, start_ms, summary, ..Activity::default() });
                }
                new
            }
            Item::Sleep(s) => {
                let shared = |n: &(i64, i64)| (n.1.min(s.end_ms) - n.0.max(s.start_ms)) * 2 > s.end_ms - s.start_ms;
                let new = !self.nights.iter().any(shared);
                if new {
                    self.nights.push((s.start_ms, s.end_ms));
                }
                new
            }
            Item::Reading(r) => {
                let day = (r.start_ms + i64::from(zone(r.start_ms)) * 60_000).div_euclid(86_400_000);
                self.now.insert((r.kind, day));
                !self.days.contains(&(r.kind, day))
            }
            _ => true,
        }
    }
}
