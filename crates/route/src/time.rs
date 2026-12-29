// SPDX-License-Identifier: Apache-2.0
//! How long a route takes, from the user's own speed and the slopes on the way.

use paceborne_core::{sport::Sport, track::Point};
use paceborne_map::elevation::Profile;
use paceborne_train::grade::{adjust, factor};
use serde::{Deserialize, Serialize};

/// The speed on the flat over some distance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pace {
    pub sport: Sport,
    /// Metres per second.
    pub speed: f64,
    /// The distance that goes with it. Longer ways are slower.
    pub meters: f64,
}

/// Times grow by this power of the distance (Riegel, 1981).
const TIRED: f64 = 1.06;

fn middle(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

impl Pace {
    /// What somebody without any activity may do. These are easy speeds of our own choice.
    pub fn usual(sport: Sport) -> Pace {
        let (speed, meters) = match sport {
            Sport::Ride => (6.5, 25_000.0),
            s if s.is_ride() => (5.0, 20_000.0),
            Sport::Hike => (1.2, 10_000.0),
            s if s.is_walk() => (1.35, 5000.0),
            Sport::TrailRun => (2.4, 8000.0),
            _ => (2.7, 5000.0),
        };
        Pace { sport, speed, meters }
    }

    /// From past activities of the sport, newest first. The middle one of the last ten counts, so
    /// that neither a race nor a stroll decides.
    pub fn from_past<'a>(sport: Sport, past: impl IntoIterator<Item = &'a [Point]>) -> Option<Pace> {
        let known: Vec<(f64, f64)> = past
            .into_iter()
            .filter_map(|points| {
                let long = points.last()?.dist;
                let speed = adjust(sport, points).map(|a| a.speed).or_else(|| {
                    let moving: u32 = points
                        .windows(2)
                        .filter(|w| w[1].moving)
                        .map(|w| w[1].t.saturating_sub(w[0].t).min(10_000))
                        .sum();
                    (moving > 0).then(|| long / (f64::from(moving) / 1000.0))
                })?;
                (long > 1000.0 && speed > 0.3).then_some((speed, long))
            })
            .take(10)
            .collect();
        Some(Pace {
            sport,
            speed: middle(known.iter().map(|k| k.0).collect())?,
            meters: middle(known.iter().map(|k| k.1).collect())?,
        })
    }

    /// The speed on a slope, height over distance.
    pub fn on(&self, slope: f64) -> f64 {
        if self.sport.is_ride() {
            return ride(self.speed, slope);
        }
        // Down a hill the body needs far less, but nobody runs that much faster.
        self.speed / factor(self.sport, slope).max(0.88)
    }

    /// Seconds for a route of `meters` with the heights from the map, when they are known.
    pub fn seconds(&self, meters: f64, profile: Option<&Profile>) -> f64 {
        self.along(meters, profile).last().map_or(0.0, |p| p.1)
    }

    /// Metres and seconds from the start at every step of the profile, to say when somebody is
    /// where.
    pub fn along(&self, meters: f64, profile: Option<&Profile>) -> Vec<(f64, f64)> {
        let tired = (meters / self.meters.max(500.0)).max(1.0).powf(TIRED - 1.0);
        let mut out = vec![(0.0, 0.0)];
        match profile.filter(|p| p.heights.len() > 1) {
            Some(p) => {
                // The profile and the route may differ by some metres.
                let scale = meters / p.heights[p.heights.len() - 1].0.max(1.0);
                let mut t = 0.0;
                for w in p.heights.windows(2) {
                    let long = (w[1].0 - w[0].0) * scale;
                    t += long * tired / self.on(p.slope((w[0].0 + w[1].0) / 2.0)).max(0.2);
                    out.push((w[1].0 * scale, t));
                }
            }
            None => out.push((meters, meters * tired / self.speed.max(0.2))),
        }
        out
    }
}

/// Rolling, air and gravity with the same power as on the flat. The numbers are for one person of
/// about 75 kg upright on a bicycle of 11 kg.
fn ride(flat: f64, slope: f64) -> f64 {
    const WEIGHT: f64 = 86.0 * 9.81;
    const ROLL: f64 = 0.007;
    const AIR: f64 = 0.25;
    /// Faster than this most people brake.
    const TOP: f64 = 13.0;
    let power = flat * WEIGHT * ROLL + AIR * flat.powi(3);
    let need = |v: f64| v * WEIGHT * (ROLL + slope) + AIR * v.powi(3);
    let (mut low, mut high) = (0.5, TOP.max(flat));
    if need(high) <= power {
        return high;
    }
    for _ in 0..30 {
        let v = (low + high) / 2.0;
        if need(v) < power {
            low = v
        } else {
            high = v
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::*;
    use paceborne_map::elevation::from_heights;

    #[test]
    fn hills_take_time() {
        let pace = Pace { sport: Sport::Run, speed: 3.0, meters: 5000.0 };
        assert!((pace.seconds(3000.0, None) - 1000.0).abs() < 1e-6);
        let flat = from_heights(&[10.0; 201], 15.0);
        assert!((pace.seconds(3000.0, Some(&flat)) - 1000.0).abs() < 1.0);
        // 75 m up and down again.
        let hill: Vec<f64> = (0..201).map(|i| 75.0 - (f64::from(i) - 100.0).abs() * 0.75).collect();
        let hilly = pace.seconds(3000.0, Some(&from_heights(&hill, 15.0)));
        assert!((1050.0..1200.0).contains(&hilly), "{hilly}");
        let long = pace.seconds(20_000.0, None);
        assert!(long > 20_000.0 / 3.0 * 1.08 && long < 20_000.0 / 3.0 * 1.09);
        let along = pace.along(3000.0, Some(&flat));
        assert!(along.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1));
        assert_eq!(pace.seconds(0.0, None), 0.0);
    }

    #[test]
    fn a_bicycle_rolls_down() {
        let ride = Pace { sport: Sport::Ride, speed: 6.0, meters: 20_000.0 };
        assert!((ride.on(0.0) - 6.0).abs() < 0.01);
        assert!((1.5..3.5).contains(&ride.on(0.06)), "{}", ride.on(0.06));
        assert!(ride.on(-0.05) > 9.0 && ride.on(-0.2) <= 13.0);
    }

    #[test]
    fn learns_the_own_pace() {
        let run = |speed: f64, n: u32| -> Vec<Point> {
            (0..n)
                .map(|i| Point { t: i * 1000, dist: f64::from(i) * speed, moving: true, ..Point::default() })
                .collect()
        };
        let past = [run(2.8, 1800), run(3.0, 1800), run(5.0, 600), run(2.0, 60)];
        let pace = Pace::from_past(Sport::Run, past.iter().map(Vec::as_slice)).unwrap();
        assert!((pace.speed - 3.0).abs() < 0.01 && (pace.meters - 5037.0).abs() < 5.0, "{pace:?}");
        assert_eq!(Pace::from_past(Sport::Run, []), None);
        assert!(Pace::usual(Sport::Ride).speed > Pace::usual(Sport::Run).speed);
    }
}
