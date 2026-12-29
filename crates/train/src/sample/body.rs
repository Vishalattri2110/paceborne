// SPDX-License-Identifier: Apache-2.0
//! Moves the made-up athlete along a route: speed, heart rate, cadence and power.

use super::{world::Route, Chance, HOME, THRESHOLD_POWER};
use crate::{grade, race};
use paceborne_core::{
    geo::Pos,
    sport::Sport,
    track::{summarize, Lap, Point},
};

const REST: f64 = 54.0;
const MAX: f64 = 182.0;
/// Rider and bike.
const MASS: f64 = 86.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    Slow,
    Easy,
    Steady,
    Brisk,
    Hard,
    Quick,
}

impl Pace {
    /// The share of the running index, and that of the threshold power on the bike.
    fn shares(self) -> (f64, f64) {
        match self {
            Pace::Slow => (0.55, 0.45),
            Pace::Easy => (0.665, 0.66),
            Pace::Steady => (0.80, 0.82),
            Pace::Brisk => (0.87, 0.92),
            Pace::Hard => (0.97, 1.12),
            Pace::Quick => (1.12, 1.4),
        }
    }
}

pub struct Mover {
    index: f64,
    c: Chance,
    heart: f64,
    /// Beats above or below the usual on this day.
    mood: f64,
    drift: [f64; 3],
}

/// What goes on at one moment.
struct Now {
    speed: f64,
    /// 0 to 1 of the heart-rate reserve that the work asks for.
    load: f64,
    cadence: f64,
    power: Option<f64>,
}

impl Mover {
    pub fn new(index: f64, c: &mut Chance) -> Mover {
        let mood = c.bell() * 2.2;
        Mover { index, c: Chance::new(&[c.next()]), heart: 88.0 + mood, mood, drift: [0.0; 3] }
    }

    pub fn flat_speed(&self, pace: Pace) -> f64 {
        race::speed_at(self.index * pace.shares().0)
    }

    /// Slow noise that stays near zero.
    fn waver(&mut self, i: usize, keep: f64, size: f64) -> f64 {
        self.drift[i] = self.drift[i] * keep + self.c.bell() * size * (1.0 - keep * keep).sqrt();
        self.drift[i]
    }

    fn beat(&mut self, load: f64, seconds: f64, dt: f64) -> u8 {
        // The heart drifts upwards in long sessions.
        let late = ((seconds - 1200.0) / 3600.0).clamp(0.0, 2.5) * 0.028;
        let want = REST + (load + late).min(0.985) * (MAX - REST) + self.mood;
        let slow = if want > self.heart { 38.0 } else { 55.0 };
        self.heart += (want - self.heart) * (1.0 - (-dt / slow).exp());
        (self.heart + self.c.bell() * 0.7).round().clamp(50.0, MAX) as u8
    }

    /// The recorder's view of one moment. Positions waver by two or three metres.
    fn point(&mut self, route: &Route, seconds: f64, dt: f64, dist: f64, now: &Now, moving: bool) -> Point {
        let (x, y) = route.at(dist);
        let (east, north) = (self.waver(0, 0.93, 1.7), self.waver(1, 0.93, 1.7));
        Point {
            t: (seconds * 1000.0) as u32,
            pos: Some(Pos::from_flat(HOME, (x + east, y + north))),
            alt: Some((route.height(dist) + self.c.bell() * 0.12) as f32),
            dist,
            speed: Some(now.speed as f32),
            heart: Some(self.beat(now.load, seconds, dt)),
            cadence: Some(now.cadence.round().clamp(0.0, 250.0) as u8),
            power: now.power.map(|p| p.round() as u16),
            moving,
        }
    }

    /// With `whole` the last step ends where the loop ends.
    pub fn run(&mut self, route: &Route, steps: &[(Pace, f64)], whole: bool) -> Vec<Point> {
        let ends: Vec<f64> = steps
            .iter()
            .scan(0.0, |sum, s| {
                Some({
                    *sum += s.1;
                    *sum
                })
            })
            .collect();
        let all = ends.last().copied().unwrap_or(0.0);
        self.foot(route, |m, seconds, dist| {
            if if whole { dist >= route.meters() } else { seconds >= all } {
                return None;
            }
            let i = ends.partition_point(|e| *e <= seconds).min(steps.len() - 1);
            Some((m.flat_speed(steps[i].0), steps[i].0.shares().0))
        })
    }

    /// Evenly, a little careful at first and with what is left at the end.
    pub fn race(&mut self, route: &Route, meters: f64) -> Vec<Point> {
        let time = race::time_for(self.index, meters);
        let share = race_share(time / 60.0);
        self.foot(route, |_, _, dist| {
            let part = dist / meters;
            let push = if part > 0.93 { 1.03 } else { 1.0 - 0.012 * (1.0 - part * 2.0).max(0.0) };
            (dist < meters).then_some((meters / time * push, share * push))
        })
    }

    /// `want` gives the speed on the flat and the share of the running index, or the end.
    fn foot(&mut self, route: &Route, mut want: impl FnMut(&Mover, f64, f64) -> Option<(f64, f64)>) -> Vec<Point> {
        const DT: f64 = 2.0;
        let mut out = Vec::new();
        let (mut seconds, mut dist, mut speed) = (0.0, 0.0, 1.5);
        let race = route.sport == Sport::Other;
        let mut stopped = 0.0;
        while let Some((flat, share)) = want(self, seconds - stopped, dist) {
            let uphill = grade::run_cost(route.slope(dist)) / grade::run_cost(0.0);
            let goal = flat * uphill.powf(-0.75) * (1.0 + self.waver(2, 0.95, 0.016));
            speed += (goal - speed) * 0.35;
            let now = Now {
                speed,
                load: ((share * self.index - 3.5) / (self.index - 3.5) + 0.05) * uphill.powf(0.2),
                cadence: 163.0 + (speed - 2.7) * 14.0 + self.c.bell() * 1.2,
                power: None,
            };
            out.push(self.point(route, seconds, DT, dist, &now, true));
            seconds += DT;
            dist += speed * DT;
            // Now and then a red light.
            if !race && share < 0.75 && self.c.part() < 0.0009 {
                let wait = (self.c.between(12.0, 45.0) / DT).round() * DT;
                let still = Now { speed: 0.0, load: 0.35, cadence: 0.0, power: None };
                for i in 0..(wait / 6.0) as u32 {
                    out.push(self.point(route, seconds + f64::from(i) * 6.0, 6.0, dist, &still, false));
                }
                seconds += (wait / 6.0).floor() * 6.0;
                stopped += (wait / 6.0).floor() * 6.0;
                speed = 1.2;
            }
        }
        out
    }

    pub fn walk(&mut self, route: &Route, pace: f64) -> Vec<Point> {
        const DT: f64 = 4.0;
        let mut out = Vec::new();
        let (mut seconds, mut dist) = (0.0, 0.0);
        while dist < route.meters() {
            let uphill = grade::walk_cost(route.slope(dist)) / grade::walk_cost(0.0);
            let speed = pace * uphill.powf(-0.4) * (1.0 + self.waver(2, 0.9, 0.03));
            let now = Now { speed, load: 0.30 * uphill.powf(0.6), cadence: 70.0 + speed * 27.0, power: None };
            out.push(self.point(route, seconds, DT, dist, &now, true));
            seconds += DT;
            dist += speed * DT;
        }
        out
    }

    pub fn ride(&mut self, route: &Route, steps: &[(Pace, f64)]) -> Vec<Point> {
        const DT: f64 = 2.0;
        let mut out = Vec::new();
        let (mut seconds, mut dist, mut speed) = (0.0, 0.0, 3.0f64);
        let mut watts = 100.0;
        for (pace, length) in steps {
            let until = seconds + length;
            while seconds < until {
                let slope = route.slope(dist);
                // Harder uphill, and no pedalling on a fast descent.
                let feel = (1.0 + slope * 6.0).clamp(0.55, 1.28);
                let coast = slope < -0.03 && speed > 10.5;
                let goal = if coast { 0.0 } else { THRESHOLD_POWER * pace.shares().1 * feel };
                watts += (goal - watts) * 0.4;
                let push = (watts * (1.0 + self.waver(2, 0.6, 0.11))).max(0.0);
                // Rolling, climbing and air, with usual values for a road bike.
                let force =
                    push * 0.97 / speed.max(1.5) - MASS * 9.81 * (0.005 + slope) - 0.5 * 1.22 * 0.34 * speed * speed;
                speed = (speed + force / MASS * DT).clamp(1.8, 17.0);
                let now = Now {
                    speed,
                    load: (0.12 + 0.68 * watts / THRESHOLD_POWER).min(0.95),
                    cadence: if coast { 0.0 } else { 84.0 - slope * 160.0 + self.c.bell() * 2.0 },
                    power: Some(push),
                };
                out.push(self.point(route, seconds, DT, dist, &now, true));
                seconds += DT;
                dist += speed * DT;
            }
        }
        out
    }

    pub fn indoors(&mut self, length: f64, load: f64) -> Vec<Point> {
        (0..(length / 5.0) as u32)
            .map(|i| {
                let seconds = f64::from(i) * 5.0;
                // Sets and rests.
                let set = if load > 0.3 && ((seconds / 60.0) as u32).is_multiple_of(3) { 0.16 } else { 0.0 };
                Point {
                    t: (seconds * 1000.0) as u32,
                    heart: Some(self.beat(load + set, seconds, 5.0)),
                    moving: true,
                    ..Point::default()
                }
            })
            .collect()
    }
}

/// The share of the running index that a race of some minutes takes.
fn race_share(minutes: f64) -> f64 {
    0.8 + 0.1894393 * (-0.012778 * minutes).exp() + 0.2989558 * (-0.1932605 * minutes).exp()
}

fn lap(points: &[Point], from: usize, to: usize, label: &str) -> Lap {
    let s = summarize(&points[from..=to]);
    Lap {
        from: points[from].t,
        to: points[to].t,
        moving_s: s.moving_s,
        meters: points[to].dist - points[from].dist,
        ascent: s.ascent.unwrap_or(0.0),
        avg_heart: s.avg_heart.map(|h| h as f32),
        avg_power: s.avg_power.map(|p| p as f32),
        by_hand: false,
        label: label.into(),
    }
}

pub fn laps_every(points: &[Point], meters: f64) -> Vec<Lap> {
    let mut out = Vec::new();
    let mut from = 0;
    for to in 1..points.len() {
        let done = points[to].dist - points[from].dist >= meters;
        if done || (to + 1 == points.len() && points[to].dist - points[from].dist > 1.0) {
            out.push(lap(points, from, to, ""));
            from = to;
        }
    }
    out
}

pub fn laps_of_steps<'a>(points: &[Point], steps: impl Iterator<Item = (f64, &'a str)>) -> Vec<Lap> {
    let mut out = Vec::new();
    let (mut from, mut until) = (0, 0.0);
    let steps: Vec<_> = steps.collect();
    let mut moving = vec![0.0; points.len()];
    for i in 1..points.len() {
        moving[i] = moving[i - 1] + crate::step_s(&points[i - 1], &points[i]);
    }
    for (i, (seconds, label)) in steps.iter().enumerate() {
        until += seconds;
        // The last step goes on until the end.
        let last = points.len().saturating_sub(1);
        let to = if i + 1 == steps.len() { last } else { moving.partition_point(|m| *m < until).min(last) };
        if to > from {
            out.push(lap(points, from, to, label));
            from = to;
        }
    }
    out
}
