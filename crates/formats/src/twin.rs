// SPDX-License-Identifier: Apache-2.0
//! Finds the same outing in two files, or from two devices.

use crate::Recording;
use paceborne_core::track::Activity;

const NEAR_MS: i64 = 120_000;

fn close(a: f64, b: f64, share: f64) -> bool {
    (a - b).abs() <= a.max(b) * share
}

/// Both start within two minutes and are about as long, or they share more than 70 % of the time of
/// the longer one. A zone that was written wrongly is not looked for.
pub fn is_same(a: &Activity, b: &Activity) -> bool {
    if a.sport != b.sport && (kind(a) != kind(b)) {
        return false;
    }
    let (sa, sb) = (&a.summary, &b.summary);
    let time = close(sa.elapsed_s, sb.elapsed_s, 0.05) || close(sa.moving_s, sb.moving_s, 0.05);
    let way = sa.meters <= 0.0 || sb.meters <= 0.0 || close(sa.meters, sb.meters, 0.05);
    if (a.start_ms - b.start_ms).abs() <= NEAR_MS && time && way {
        return true;
    }
    overlap(a, b) > 0.7
}

/// The time that both share, as a part of the longer one.
pub fn overlap(a: &Activity, b: &Activity) -> f64 {
    let both = a.end_ms().min(b.end_ms()) - a.start_ms.max(b.start_ms);
    let longer = (a.end_ms() - a.start_ms).max(b.end_ms() - b.start_ms);
    if longer <= 0 {
        return 0.0;
    }
    (both as f64 / longer as f64).max(0.0)
}

/// A watch may call a walk what a phone calls a hike. On foot and on wheels are never the same,
/// and a sport without a kind fits all.
fn kind(a: &Activity) -> u8 {
    let s = a.sport;
    if s.is_run() || s.is_walk() {
        1
    } else if s.is_ride() {
        2
    } else {
        3
    }
}

/// The places of `new` that are not yet in `old` and not twice in `new` itself.
pub fn only_new(old: &[Activity], new: &[Activity]) -> Vec<usize> {
    let mut keep: Vec<usize> = Vec::new();
    for (i, a) in new.iter().enumerate() {
        if !old.iter().chain(keep.iter().map(|k| &new[*k])).any(|b| is_same(a, b)) {
            keep.push(i);
        }
    }
    keep
}

/// Joins two recordings of one outing. The one with more in its points leads; the other gives
/// what is missing: heart rate, power, cadence, height, name, note, gear and laps.
pub fn merge(a: Recording, b: Recording) -> Recording {
    let (mut best, other) = if richness(&a) >= richness(&b) { (a, b) } else { (b, a) };
    let shift = best.activity.start_ms - other.activity.start_ms;
    for p in &mut best.points {
        let t = i64::from(p.t) + shift;
        let i = other.points.partition_point(|q| i64::from(q.t) < t);
        let near = [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|i| other.points.get(i));
        let Some(q) = near.min_by_key(|q| (i64::from(q.t) - t).abs()).filter(|q| (i64::from(q.t) - t).abs() <= 5000)
        else {
            continue;
        };
        p.heart = p.heart.or(q.heart);
        p.cadence = p.cadence.or(q.cadence);
        p.power = p.power.or(q.power);
        p.alt = p.alt.or(q.alt);
        p.pos = p.pos.or(q.pos);
    }
    let sum = paceborne_core::track::summarize(&best.points);
    let (x, y) = (&mut best.activity, other.activity);
    let s = &mut x.summary;
    let t = &y.summary;
    s.avg_heart = s.avg_heart.or(sum.avg_heart).or(t.avg_heart);
    s.max_heart = s.max_heart.or(sum.max_heart).or(t.max_heart);
    s.avg_cadence = s.avg_cadence.or(sum.avg_cadence).or(t.avg_cadence);
    s.avg_power = s.avg_power.or(sum.avg_power).or(t.avg_power);
    s.max_power = s.max_power.or(sum.max_power).or(t.max_power);
    s.ascent = s.ascent.or(sum.ascent).or(t.ascent);
    s.descent = s.descent.or(sum.descent).or(t.descent);
    s.steps = s.steps.or(t.steps);
    s.kcal = s.kcal.or(t.kcal);
    if s.meters <= 0.0 {
        s.meters = t.meters;
    }
    if x.name.is_empty() {
        x.name = y.name;
    }
    if x.note.is_empty() {
        x.note = y.note;
    }
    if x.laps.is_empty() {
        x.laps = y.laps;
        // Laps count from the start of their own recording.
        for l in &mut x.laps {
            l.from = (i64::from(l.from) - shift).max(0) as u32;
            l.to = (i64::from(l.to) - shift).max(0) as u32;
        }
        x.laps.retain(|l| l.to > l.from);
    }
    x.gear = x.gear.take().or(y.gear);
    x.felt = x.felt.or(y.felt);
    x.commute |= y.commute;
    x.race |= y.race;
    for (k, v) in y.extra {
        x.extra.entry(k).or_insert(v);
    }
    best
}

fn richness(r: &Recording) -> usize {
    let some = |f: fn(&paceborne_core::Point) -> bool| r.points.iter().filter(|p| f(p)).count();
    some(|_| true) + some(|p| p.pos.is_some()) * 2 + some(|p| p.heart.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::tests::sample;
    use paceborne_core::{sport::Sport, track::Summary};

    fn act(start_s: i64, elapsed_s: f64, meters: f64) -> Activity {
        let summary = Summary { elapsed_s, moving_s: elapsed_s, meters, ..Summary::default() };
        Activity { start_ms: start_s * 1000, summary, ..Activity::default() }
    }

    #[test]
    fn finds_twins() {
        let a = act(10_000, 3600.0, 10_000.0);
        assert!(is_same(&a, &act(10_090, 3650.0, 10_200.0)));
        assert!(is_same(&a, &act(10_300, 3000.0, 0.0)), "overlap");
        assert!(!is_same(&a, &act(13_700, 3600.0, 10_000.0)), "the next hour");
        assert!(!is_same(&a, &act(10_000, 1200.0, 3000.0)), "only a part");
        assert!(!is_same(&a, &Activity { sport: Sport::Ride, ..a.clone() }));
        assert!(is_same(&a, &Activity { sport: Sport::TrailRun, ..a.clone() }));
        assert_eq!(
            only_new(std::slice::from_ref(&a), &[a.clone(), act(20_000, 60.0, 100.0), act(20_001, 60.0, 100.0)]),
            [1]
        );
    }

    #[test]
    fn joins_what_each_one_has() {
        let phone = {
            let mut r = sample();
            r.points.iter_mut().for_each(|p| (p.heart, p.power) = (None, None));
            r.activity.summary.avg_heart = None;
            r.activity.laps.clear();
            r
        };
        let watch = {
            let mut r = sample();
            r.points.iter_mut().for_each(|p| p.pos = None);
            r.points.retain(|p| p.t % 3000 == 0 && p.t >= 30_000);
            r.points.iter_mut().for_each(|p| p.t -= 30_000);
            r.activity.start_ms += 30_000;
            r.activity.name.clear();
            r.activity.laps.iter_mut().for_each(|l| l.from = l.from.saturating_sub(30_000));
            r.activity.laps.iter_mut().for_each(|l| l.to -= 30_000);
            r
        };
        for (a, b) in [(phone.clone(), watch.clone()), (watch, phone)] {
            let r = merge(a, b);
            assert_eq!((r.activity.name.as_str(), r.points.len()), ("Tom & Jo <3", 901));
            assert_eq!(r.points[300].heart, sample().points[300].heart);
            assert!(r.activity.summary.avg_heart.is_some() && r.points[300].pos.is_some());
            assert_eq!((r.activity.laps[1].from, r.activity.laps[1].to), (330_000, 700_000));
        }
    }
}
