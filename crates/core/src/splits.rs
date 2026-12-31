// SPDX-License-Identifier: Apache-2.0
//! Splits by distance, and energy use.

use crate::{sport::Sport, track::Point};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub meters: f64,
    pub seconds: f64,
    pub ascent: f64,
    pub descent: f64,
    pub heart: Option<f64>,
}

impl Split {
    pub fn speed(&self) -> Option<f64> {
        (self.seconds > 0.0).then_some(self.meters / self.seconds)
    }
}

/// Time in motion for every `length` metres; the last one is shorter.
pub fn splits(points: &[Point], length: f64) -> Vec<Split> {
    let mut out = Vec::new();
    let mut now = Split::default();
    let (mut beats, mut beat_s) = (0.0, 0.0);
    for pair in points.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let mut seconds = if b.moving { f64::from(b.t.saturating_sub(a.t)) / 1000.0 } else { 0.0 };
        let mut meters = (b.dist - a.dist).max(0.0);
        if seconds > 60.0 && meters < 1.0 {
            seconds = 0.0;
        }
        if let (Some(from), Some(to)) = (a.alt, b.alt) {
            let up = f64::from(to - from);
            now.ascent += up.max(0.0);
            now.descent += (-up).max(0.0);
        }
        if let Some(h) = b.heart {
            beats += f64::from(h) * seconds;
            beat_s += seconds;
        }
        while now.meters + meters >= length {
            let part = length - now.meters;
            let time = if meters > 0.0 { seconds * part / meters } else { 0.0 };
            now.meters = length;
            now.seconds += time;
            now.heart = (beat_s > 0.0).then_some(beats / beat_s);
            out.push(std::mem::take(&mut now));
            (beats, beat_s) = (0.0, 0.0);
            meters -= part;
            seconds -= time;
        }
        now.meters += meters;
        now.seconds += seconds;
    }
    if now.meters > length * 0.02 {
        now.heart = (beat_s > 0.0).then_some(beats / beat_s);
        out.push(now);
    }
    out
}

/// What the energy estimate needs to know about a person.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub weight_kg: f64,
    pub age: Option<f64>,
    /// 0.0 for women, 1.0 for men; half way when it is not given.
    pub male: f64,
}

/// Kilocalories of an activity, an estimate.
///
/// With heart rate: Keytel et al. 2005, "Prediction of energy expenditure from heart rate". On foot
/// with a known speed: the ACSM equations. Otherwise the Compendium value of the sport.
pub fn calories(sport: Sport, moving_s: f64, speed: Option<f64>, heart: Option<f64>, body: Body) -> f64 {
    let minutes = moving_s / 60.0;
    if let (Some(heart), Some(age)) = (heart.filter(|h| *h >= 90.0), body.age) {
        let man = -55.0969 + 0.6309 * heart + 0.1988 * body.weight_kg + 0.2017 * age;
        let woman = -20.4022 + 0.4472 * heart - 0.1263 * body.weight_kg + 0.074 * age;
        let kj = woman + (man - woman) * body.male;
        return (kj / 4.184 * minutes).max(0.0);
    }
    if let (true, Some(speed)) = (sport.is_run() || sport.is_walk(), speed) {
        let per_minute = speed * 60.0;
        // Oxygen in ml per kg and minute on level ground (American College of Sports Medicine);
        // 5 kcal for each litre. Running costs more than walking at the same speed, from about
        // 80 m a minute on.
        let runs = speed > 2.0 || (sport.is_run() && per_minute > 80.0);
        let oxygen = if runs { 0.2 * per_minute } else { 0.1 * per_minute } + 3.5;
        return oxygen * body.weight_kg / 1000.0 * 5.0 * minutes;
    }
    f64::from(sport.met()) * body.weight_kg * minutes / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_add_up() {
        let points: Vec<Point> = (0..=1000u32)
            .map(|i| Point {
                t: i * 1000,
                dist: f64::from(i) * 3.2,
                alt: Some(i as f32 / 10.0),
                heart: Some(150),
                moving: true,
                ..Point::default()
            })
            .collect();
        let s = splits(&points, 1000.0);
        assert_eq!(s.len(), 4);
        assert!((s[0].seconds - 312.5).abs() < 0.01 && (s[2].seconds - 312.5).abs() < 0.01);
        assert!((s.iter().map(|s| s.meters).sum::<f64>() - 3200.0).abs() < 0.01);
        assert!((s.iter().map(|s| s.seconds).sum::<f64>() - 1000.0).abs() < 0.01);
        assert_eq!(s[1].heart, Some(150.0));
        assert!(splits(&[], 1000.0).is_empty());
    }

    #[test]
    fn energy_is_plausible() {
        let body = Body { weight_kg: 70.0, age: Some(40.0), male: 1.0 };
        // About 1 kcal for each kilogram and kilometre.
        let run = calories(Sport::Run, 3600.0, Some(10_000.0 / 3600.0), None, body);
        assert!((650.0..850.0).contains(&run), "{run}");
        let slow = calories(Sport::Run, 2530.0, Some(5000.0 / 2530.0), None, body);
        assert!((330.0..420.0).contains(&slow), "{slow}");
        let by_heart = calories(Sport::Run, 3600.0, None, Some(150.0), body);
        assert!((600.0..1000.0).contains(&by_heart), "{by_heart}");
        let walk = calories(Sport::Walk, 3600.0, Some(1.4), None, body);
        assert!((200.0..320.0).contains(&walk), "{walk}");
        assert!(calories(Sport::Yoga, 3600.0, None, None, body) < 200.0);
    }
}
