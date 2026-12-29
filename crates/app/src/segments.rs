// SPDX-License-Identifier: Apache-2.0
//! Segments of the user: stretches of a way with the own times on them. All of it stays here.

use crate::model::App;
use dioxus::prelude::*;
use paceborne_core::{Activity, Sport};
use paceborne_route::{segment::Effort, Segment};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One pass over a segment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Try {
    pub activity: String,
    /// When the activity began.
    pub start_ms: i64,
    /// Milliseconds since then.
    pub from: u32,
    pub to: u32,
    pub seconds: f64,
    pub avg_heart: Option<f64>,
}

/// What an activity looked like when its passes were counted. An edited one is counted again.
type Stamp = (i64, i64);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub segment: Segment,
    /// The fastest first.
    pub tries: Vec<Try>,
    seen: BTreeMap<String, Stamp>,
}

impl Mine {
    pub fn new(segment: Segment) -> Mine {
        Mine { segment, ..Mine::default() }
    }

    pub fn best(&self) -> Option<&Try> {
        self.tries.first()
    }

    fn wants(&self, a: &Activity) -> bool {
        same_kind(self.segment.sport, a.sport) && self.seen.get(&a.id) != Some(&stamp(a))
    }

    fn add(&mut self, a: &Activity, efforts: Vec<Effort>) {
        self.tries.retain(|t| t.activity != a.id);
        self.tries.extend(efforts.into_iter().map(|e| Try {
            activity: a.id.clone(),
            start_ms: a.start_ms,
            from: e.from,
            to: e.to,
            seconds: e.seconds,
            avg_heart: e.avg_heart,
        }));
        self.tries.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
        self.seen.insert(a.id.clone(), stamp(a));
    }

    /// Forgets activities that were deleted. True when there were some.
    fn tidy(&mut self, there: &[Activity]) -> bool {
        let before = self.seen.len();
        self.seen.retain(|id, _| there.iter().any(|a| a.id == *id));
        self.tries.retain(|t| self.seen.contains_key(&t.activity));
        before != self.seen.len()
    }
}

fn stamp(a: &Activity) -> Stamp {
    (a.start_ms, (a.summary.meters * 10.0) as i64)
}

/// Runs are compared with runs and rides with rides.
pub fn same_kind(a: Sport, b: Sport) -> bool {
    // A motor makes another sport of it.
    let motor = |s: Sport| s == Sport::EBike;
    a == b
        || (b.is_outdoor()
            && motor(a) == motor(b)
            && ((a.is_run() && b.is_run()) || (a.is_ride() && b.is_ride()) || (a.is_walk() && b.is_walk())))
}

const KEY: &str = "segments";

#[derive(Clone, Copy, PartialEq)]
pub struct Shelf {
    app: App,
    pub all: Signal<Vec<Mine>>,
    /// True while activities are looked through.
    pub busy: Signal<bool>,
}

impl Shelf {
    pub fn create(app: App) -> Shelf {
        let sample = *app.sample.peek();
        let all: Vec<Mine> = if sample {
            crate::town::segments().into_iter().map(Mine::new).collect()
        } else {
            app.store().borrow().get(KEY).unwrap_or_default()
        };
        Shelf { app, all: Signal::new(all), busy: Signal::new(false) }
    }

    pub fn get(self, id: &str) -> Option<Mine> {
        self.all.read().iter().find(|m| m.segment.id == id).cloned()
    }

    fn change(mut self, change: impl FnOnce(&mut Vec<Mine>)) -> bool {
        let before = self.all.peek().clone();
        change(&mut self.all.write());
        let fine = *self.app.sample.peek() || self.app.store().borrow().put(KEY, &*self.all.peek()).is_ok();
        if !fine {
            self.all.set(before);
            self.app.warn("The segment could not be saved. Is the storage full?");
        }
        fine
    }

    /// Adds a segment, or changes the one with the same id and keeps its times.
    pub fn keep(self, segment: Segment) -> bool {
        let fine = self.change(|all| match all.iter_mut().find(|m| m.segment.id == segment.id) {
            Some(m) if m.segment.line == segment.line => m.segment = segment,
            Some(m) => *m = Mine::new(segment),
            None => all.insert(0, Mine::new(segment)),
        });
        self.refresh();
        fine
    }

    pub fn delete(self, id: &str) -> bool {
        self.change(|all| all.retain(|m| m.segment.id != id))
    }

    /// Looks for passes in all activities that were not looked at yet.
    pub fn refresh(mut self) {
        if *self.busy.peek() {
            return;
        }
        self.busy.set(true);
        // It goes on when the screen is left.
        dioxus::core::spawn_forever(async move {
            // A segment that comes in between is taken in the next round.
            while self.round().await {}
            self.busy.set(false);
        });
    }

    async fn round(self) -> bool {
        let activities = self.app.activities.peek().clone();
        let mut all = self.all.peek().clone();
        let mut changed = false;
        for m in &mut all {
            changed |= m.tidy(&activities);
        }
        let mut count = 0u32;
        for a in activities.iter().filter(|a| a.sport.is_outdoor()) {
            if !all.iter().any(|m| m.wants(a)) {
                continue;
            }
            let Ok(points) = self.app.store().borrow().points(&a.id) else { continue };
            for m in all.iter_mut().filter(|m| m.wants(a)) {
                let efforts = m.segment.efforts(&points);
                m.add(a, efforts);
            }
            changed = true;
            count += 1;
            // Touches come first.
            if count.is_multiple_of(4) {
                tokio::time::sleep(std::time::Duration::from_millis(2)).await;
            }
        }
        changed
            && self.change(|now| {
                for m in now.iter_mut() {
                    let found = all.iter().find(|f| f.segment.id == m.segment.id && f.segment.line == m.segment.line);
                    if let Some(found) = found {
                        m.tries = found.tries.clone();
                        m.seen = found.seen.clone();
                    }
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paceborne_core::{geo::Pos, track::summarize, Point};

    fn run(id: &str, speed: f64) -> (Activity, Vec<Point>) {
        let start = Pos::new(-48.9, -12.3);
        let points: Vec<Point> = (0..400u32)
            .map(|i| {
                let dist = f64::from(i) * speed;
                Point { t: i * 1000, dist, pos: Some(start.moved(40.0, dist)), moving: true, ..Point::default() }
            })
            .collect();
        let a = Activity { id: id.into(), sport: Sport::Run, summary: summarize(&points), ..Activity::default() };
        (a, points)
    }

    #[test]
    fn times_are_in_order_and_follow_the_activities() {
        let (slow, fast) = (run("slow", 2.5), run("fast", 4.0));
        let mut m = Mine::new(Segment::cut("s", "S", Sport::Run, &slow.1, 100.0, 700.0).unwrap());
        for (a, points) in [&slow, &fast] {
            assert!(m.wants(a));
            let efforts = m.segment.efforts(points);
            m.add(a, efforts);
            assert!(!m.wants(a));
        }
        assert_eq!(m.tries.iter().map(|t| t.activity.as_str()).collect::<Vec<_>>(), ["fast", "slow"]);
        assert!((m.best().unwrap().seconds - 150.0).abs() < 3.0, "{:?}", m.best());
        let mut edited = fast.0.clone();
        edited.summary.meters -= 50.0;
        assert!(m.wants(&edited));
        assert!(m.tidy(&[slow.0]) && m.tries.len() == 1);
    }

    #[test]
    fn like_is_compared_with_like() {
        assert!(same_kind(Sport::Run, Sport::TrailRun) && same_kind(Sport::Ride, Sport::GravelRide));
        assert!(!same_kind(Sport::Run, Sport::Ride) && !same_kind(Sport::Ride, Sport::EBike));
        assert!(!same_kind(Sport::Run, Sport::Treadmill) && !same_kind(Sport::Run, Sport::Walk));
    }
}
