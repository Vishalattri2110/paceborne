// SPDX-License-Identifier: Apache-2.0
//! From the samples in a file to the points and totals of an activity. Every reader hands its
//! samples to `Build`, so that all of them fill gaps and find stops in the same way.

use crate::{time, Recording};
use paceborne_core::{
    geo::Pos,
    sport::{Rate, Sport},
    track::{climb, summarize, Activity, Lap, Point, Summary},
};
use serde_json::{json, Value};

/// One line of a file. What it does not say stays empty.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raw {
    pub ms: i64,
    pub pos: Option<Pos>,
    pub alt: Option<f64>,
    /// Metres since the start.
    pub dist: Option<f64>,
    pub speed: Option<f64>,
    pub heart: Option<f64>,
    pub cadence: Option<f64>,
    pub power: Option<f64>,
    /// Degrees Celsius.
    pub temp: Option<f64>,
    /// The recording was paused before this sample.
    pub gap: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawLap {
    pub from_ms: i64,
    pub to_ms: Option<i64>,
    pub by_hand: bool,
    pub label: String,
    /// When the file has no samples, its own numbers are used.
    pub moving_s: Option<f64>,
    pub meters: Option<f64>,
    pub ascent: Option<f64>,
    pub avg_heart: Option<f64>,
    pub avg_power: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Build {
    pub sport: Sport,
    pub name: String,
    pub note: String,
    pub origin: String,
    pub start_ms: Option<i64>,
    pub offset_min: Option<i32>,
    pub raws: Vec<Raw>,
    pub laps: Vec<RawLap>,
    /// What the file says itself counts more than what the points give.
    pub said: Summary,
}

const LONGEST_MS: i64 = u32::MAX as i64;

fn merge(a: &mut Raw, b: Raw) {
    a.pos = b.pos.or(a.pos);
    a.alt = b.alt.or(a.alt);
    a.dist = b.dist.or(a.dist);
    a.speed = b.speed.or(a.speed);
    a.heart = b.heart.or(a.heart);
    a.cadence = b.cadence.or(a.cadence);
    a.power = b.power.or(a.power);
    a.temp = b.temp.or(a.temp);
    a.gap |= b.gap;
}

fn in_range(v: Option<f64>, low: f64, high: f64) -> Option<f64> {
    v.filter(|v| (low..=high).contains(v))
}

impl Build {
    /// `None` when there is neither a start nor a length.
    pub fn finish(mut self) -> Option<Recording> {
        self.tidy();
        let start = self.start_ms.filter(|ms| time::is_sane(*ms)).or(self.raws.first().map(|r| r.ms))?;
        // A start that is written later than the first sample is wrong.
        let start =
            self.raws.first().map_or(start, |r| if start > r.ms || r.ms - start > 600_000 { r.ms } else { start });
        self.raws.retain(|r| r.ms - start <= LONGEST_MS);
        let points = self.points(start);
        let summary = self.summary(&points);
        if points.len() < 2 && summary.elapsed_s <= 0.0 && summary.meters <= 0.0 {
            return None;
        }
        let laps = self.laps(start, &points, &summary);
        let place = points.iter().find_map(|p| p.pos);
        let mut activity = Activity {
            sport: self.sport,
            name: self.name.trim().into(),
            note: self.note.trim().into(),
            start_ms: start,
            offset_min: self.offset_min.or(place.map(|p| time::zone_from_place(p.lon))).unwrap_or(0),
            source: "file".into(),
            origin: self.origin.trim().into(),
            summary,
            laps,
            ..Activity::default()
        };
        activity.id = id(&activity);
        if let Some(t) = temperature(start, &self.raws) {
            activity.extra.insert("temperature".into(), t);
        }
        Some(Recording { activity, points })
    }

    fn tidy(&mut self) {
        self.raws.retain(|r| time::is_sane(r.ms));
        self.raws.sort_by_key(|r| r.ms);
        self.raws.dedup_by(|b, a| {
            let same = a.ms == b.ms;
            if same {
                merge(a, *b);
            }
            same
        });
        // After two days of silence only a broken clock goes on.
        if let Some(i) = self.raws.windows(2).position(|w| w[1].ms - w[0].ms > 172_800_000) {
            self.raws.truncate(i + 1);
        }
        for r in &mut self.raws {
            r.pos = r.pos.filter(|p| p.is_valid());
            r.alt = in_range(r.alt, -500.0, 9000.0);
            r.dist = in_range(r.dist, 0.0, 1e8);
            r.speed = in_range(r.speed, 0.0, 100.0);
            r.heart = in_range(r.heart, 25.0, 250.0);
            r.cadence = in_range(r.cadence, 0.0, 250.0);
            r.power = in_range(r.power, 0.0, 3000.0);
            r.temp = in_range(r.temp, -60.0, 70.0);
        }
        if self.sport.has_steps() {
            double_steps(&mut self.raws);
        }
    }

    fn points(&self, start: i64) -> Vec<Point> {
        let dists = distances(&self.raws);
        let far = dists.last().copied().unwrap_or(0.0);
        let mut out: Vec<Point> = self
            .raws
            .iter()
            .zip(&dists)
            .map(|(r, dist)| Point {
                t: (r.ms - start) as u32,
                pos: r.pos,
                alt: r.alt.map(|a| a as f32),
                dist: *dist,
                speed: r.speed.map(|s| s as f32),
                heart: r.heart.map(|h| h.round() as u8),
                cadence: r.cadence.map(|c| c.round() as u8),
                power: r.power.map(|p| p.round() as u16),
                moving: !r.gap,
            })
            .collect();
        if far > 0.0 {
            fill_speed(&mut out);
        }
        // A file that marks its pauses knows them better than a guess does.
        let marked = self.raws.iter().skip(1).any(|r| r.gap);
        if !marked && far > 0.0 && self.sport.rate() != Rate::None {
            find_stops(&mut out, f64::from(self.sport.still_speed()));
        }
        out
    }

    fn summary(&self, points: &[Point]) -> Summary {
        let mut s = summarize(points);
        let said = &self.said;
        let better = |mine: &mut Option<f64>, theirs: Option<f64>| {
            *mine = theirs.filter(|v| v.is_finite() && *v >= 0.0).or(*mine);
        };
        if said.meters > 0.0 && said.meters.is_finite() {
            s.meters = said.meters;
        }
        if said.elapsed_s.is_finite() {
            s.elapsed_s = s.elapsed_s.max(said.elapsed_s);
        }
        if said.moving_s > 0.0 && said.moving_s.is_finite() {
            // A time that is as long as the whole outing only says that stops were not looked for.
            // When samples are missing at the end, the file knows more than its points.
            let covered = points.last().is_some_and(|p| f64::from(p.t) / 1000.0 > s.elapsed_s * 0.9);
            if !covered || said.moving_s < s.elapsed_s * 0.99 {
                s.moving_s = said.moving_s;
            }
            s.elapsed_s = s.elapsed_s.max(s.moving_s);
        }
        better(&mut s.ascent, said.ascent);
        better(&mut s.descent, said.descent);
        s.max_speed = s.max_speed.or(said.max_speed.filter(|v| *v > 0.0));
        better(&mut s.avg_heart, said.avg_heart.filter(|h| *h > 0.0));
        better(&mut s.max_heart, said.max_heart.filter(|h| *h > 0.0));
        s.avg_cadence = s.avg_cadence.or(said.avg_cadence.filter(|v| *v > 0.0));
        better(&mut s.avg_power, said.avg_power.filter(|p| *p > 0.0));
        better(&mut s.max_power, said.max_power.filter(|p| *p > 0.0));
        better(&mut s.kcal, said.kcal.filter(|k| *k > 0.0));
        s.steps = said.steps.or(s.steps);
        s.avg_speed = (s.moving_s > 0.0 && s.meters > 0.0).then_some(s.meters / s.moving_s);
        s
    }

    fn laps(&self, start: i64, points: &[Point], summary: &Summary) -> Vec<Lap> {
        let end = start + (summary.elapsed_s * 1000.0) as i64;
        let mut out = Vec::new();
        for (i, raw) in self.laps.iter().enumerate() {
            let next = self.laps.get(i + 1).map(|l| l.from_ms);
            let from = raw.from_ms.clamp(start, end);
            let to = raw.to_ms.or(next).unwrap_or(end).clamp(start, end);
            if to <= from {
                continue;
            }
            let mut lap = lap_of(points, (from - start) as u32, (to - start) as u32);
            lap.by_hand = raw.by_hand;
            lap.label = raw.label.clone();
            lap.moving_s = raw.moving_s.unwrap_or(lap.moving_s);
            lap.meters = raw.meters.unwrap_or(lap.meters);
            lap.ascent = raw.ascent.unwrap_or(lap.ascent);
            lap.avg_heart = raw.avg_heart.map(|h| h as f32).or(lap.avg_heart);
            lap.avg_power = raw.avg_power.map(|p| p as f32).or(lap.avg_power);
            out.push(lap);
        }
        // One lap over all of it says nothing.
        if out.len() < 2 && out.iter().all(|l| l.label.is_empty()) {
            out.clear();
        }
        out
    }
}

/// The numbers of the part between two times.
pub fn lap_of(points: &[Point], from: u32, to: u32) -> Lap {
    let a = points.partition_point(|p| p.t <= from).saturating_sub(1);
    let b = points.partition_point(|p| p.t <= to);
    let inside = summarize(&points[a.min(b)..b]);
    let near = |t: u32| {
        let i = points.partition_point(|p| p.t < t);
        points.get(i).or(points.last()).map_or(0.0, |p| p.dist)
    };
    Lap {
        from,
        to,
        moving_s: inside.moving_s,
        meters: near(to) - near(from),
        ascent: climb(points[a.min(b)..b].iter().filter_map(|p| p.alt.map(f64::from)), 3.0).map_or(0.0, |c| c.0),
        avg_heart: inside.avg_heart.map(|h| h as f32),
        avg_power: inside.avg_power.map(|p| p as f32),
        by_hand: false,
        label: String::new(),
    }
}

/// Most programs count one leg only. Nobody runs with more than 120 steps of one leg.
fn double_steps(raws: &mut [Raw]) {
    let steps: Vec<f64> = raws.iter().filter_map(|r| r.cadence).filter(|c| *c > 0.0).collect();
    if !steps.is_empty() && steps.iter().sum::<f64>() / (steps.len() as f64) < 105.0 {
        raws.iter_mut().filter_map(|r| r.cadence.as_mut()).for_each(|c| *c *= 2.0);
    }
}

/// Metres since the start for every sample: as the file says, or from positions, or from speed.
fn distances(raws: &[Raw]) -> Vec<f64> {
    let said = raws.iter().any(|r| r.dist.is_some_and(|d| d > 0.0));
    let placed = raws.iter().any(|r| r.pos.is_some());
    let mut out = Vec::with_capacity(raws.len());
    let mut sum: f64 = 0.0;
    let mut last: Option<Pos> = None;
    for (i, r) in raws.iter().enumerate() {
        if said {
            sum = sum.max(r.dist.unwrap_or(sum));
        } else if placed {
            if let (Some(a), Some(b)) = (last, r.pos) {
                // The way during a pause does not count.
                sum += if r.gap { 0.0 } else { a.distance(b) };
            }
            last = r.pos.or(last);
        } else if let (Some(v), true) = (r.speed, i > 0 && !r.gap) {
            sum += v * ((r.ms - raws[i - 1].ms) as f64 / 1000.0).min(10.0);
        }
        out.push(sum);
    }
    out
}

/// The distance over the last ten seconds, where the file has no speed.
fn fill_speed(points: &mut [Point]) {
    let mut from = 0;
    for to in 1..points.len() {
        if !points[to].moving {
            from = to;
        }
        while from + 1 < to && points[to].t - points[from].t > 10_000 {
            from += 1;
        }
        let dt = f64::from(points[to].t - points[from].t) / 1000.0;
        if points[to].speed.is_none() && dt > 0.0 {
            points[to].speed = Some(((points[to].dist - points[from].dist) / dt) as f32);
        }
    }
}

/// Marks where somebody stood still for six seconds or more.
fn find_stops(points: &mut [Point], still: f64) {
    let mut from = 0;
    for to in 1..points.len() {
        while from + 1 < to && points[to].t - points[from + 1].t >= 6000 {
            from += 1;
        }
        let dt = f64::from(points[to].t - points[from].t) / 1000.0;
        if dt >= 6.0 && (points[to].dist - points[from].dist) / dt < still {
            points[from + 1..=to].iter_mut().for_each(|p| p.moving = false);
        }
    }
}

/// Pairs of seconds and degrees, one for every change.
fn temperature(start: i64, raws: &[Raw]) -> Option<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut last = None;
    for r in raws {
        if let Some(t) = r.temp.filter(|t| last != Some(*t)) {
            out.push(json!([(r.ms - start) / 1000, t]));
            last = Some(t);
        }
    }
    (!out.is_empty()).then_some(Value::Array(out))
}

/// The temperature at a time, for writing.
pub fn temperature_at(activity: &Activity, t: u32) -> Option<f64> {
    let list = activity.extra.get("temperature")?.as_array()?;
    let second = i64::from(t / 1000);
    let i = list.partition_point(|v| v.get(0).and_then(Value::as_i64).is_some_and(|s| s <= second));
    list.get(i.checked_sub(1)?)?.get(1)?.as_f64()
}

/// The same activity always gets the same name (FNV-1a over what makes it up).
fn id(a: &Activity) -> String {
    let text = format!("{}/{}/{:.0}/{:.0}", a.start_ms, a.sport.key(), a.summary.meters, a.summary.elapsed_s);
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("file-{hash:016x}")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const START: i64 = 1_777_622_400_000;

    /// Ten minutes of running, a pause of a minute, five more minutes.
    pub fn sample() -> Recording {
        let from = Pos::new(-48.9, -12.3);
        let mut raws = Vec::new();
        for i in 0..=900i64 {
            let paused = if i > 600 { 60_000 } else { 0 };
            raws.push(Raw {
                ms: START + i * 1000 + paused,
                pos: Some(from.moved(40.0, i as f64 * 3.0)),
                alt: Some(20.0 + (i as f64 / 90.0).sin() * 15.0),
                dist: Some(i as f64 * 3.0),
                speed: Some(3.0),
                heart: Some(130.0 + (i / 60) as f64),
                cadence: Some(168.0),
                power: Some(240.0),
                temp: Some(if i < 300 { 11.0 } else { 12.0 }),
                gap: i == 601,
            });
        }
        let lap = |from: i64, label: &str| RawLap { from_ms: START + from, label: label.into(), ..RawLap::default() };
        Build {
            sport: Sport::Run,
            name: "Tom & Jo <3".into(),
            note: "Windy".into(),
            origin: "Test".into(),
            raws,
            laps: vec![lap(0, ""), lap(330_000, ""), lap(700_000, "")],
            ..Build::default()
        }
        .finish()
        .unwrap()
    }

    #[test]
    fn builds_an_activity() {
        let r = sample();
        let s = &r.activity.summary;
        assert_eq!((s.meters, s.elapsed_s, s.moving_s), (2700.0, 960.0, 899.0));
        assert_eq!(r.activity.laps.len(), 3);
        assert_eq!(r.activity.laps[0].meters, 990.0);
        assert_eq!(r.activity.laps.iter().map(|l| l.meters).sum::<f64>(), 2700.0);
        assert_eq!(r.activity.offset_min, -60);
        assert_eq!(temperature_at(&r.activity, 299_000), Some(11.0));
        assert_eq!(temperature_at(&r.activity, 300_000), Some(12.0));
        assert_eq!(r.points[0].cadence, Some(168));
    }

    #[test]
    fn finds_stops_and_distance_from_positions() {
        let from = Pos::new(-48.9, -12.3);
        let raws = (0..600i64)
            .map(|i| Raw {
                ms: START + i * 1000,
                pos: Some(from.moved(10.0, 3.0 * i.min(300).max(i - 100) as f64)),
                cadence: Some(84.0),
                ..Raw::default()
            })
            .collect();
        let r = Build { sport: Sport::Run, raws, ..Build::default() }.finish().unwrap();
        let s = &r.activity.summary;
        assert!((s.meters - 499.0 * 3.0).abs() < 1.0, "{}", s.meters);
        assert!((s.moving_s - 499.0).abs() < 8.0, "{}", s.moving_s);
        assert_eq!(r.points[5].cadence, Some(168));
    }

    #[test]
    fn numbers_without_points_are_enough() {
        let said = Summary { meters: 5000.0, elapsed_s: 1500.0, moving_s: 1450.0, ..Summary::default() };
        let r = Build { start_ms: Some(START), said, ..Build::default() }.finish().unwrap();
        assert_eq!((r.activity.summary.moving_s, r.points.len()), (1450.0, 0));
        assert!(Build::default().finish().is_none());
        assert!(Build { start_ms: Some(START), ..Build::default() }.finish().is_none());
    }
}
