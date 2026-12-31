// SPDX-License-Identifier: Apache-2.0
//! The power of a ride without a meter, from the forces on a bicycle (Martin et al. 1998): weight on
//! the slope, rolling, air and changes of speed. Wind and other riders are not known, so it is only
//! a rough estimate of the average.

use crate::step_s;
use paceborne_core::{sport::Sport, track::Point};

/// The bicycle with bottles and clothes.
const BIKE_KG: f64 = 10.0;
/// Rolling on asphalt.
const ROLLING: f64 = 0.005;
/// Square metres of drag with the hands on the hoods.
const DRAG: f64 = 0.35;
/// Kilograms in a cubic metre of air at 15 degrees near the sea.
const AIR: f64 = 1.225;
/// What the chain leaves over.
const CHAIN: f64 = 0.975;
/// Slopes are taken over this many metres.
const SPAN: f64 = 100.0;

/// Watts at a steady speed on a slope.
pub fn watts(rider_kg: f64, speed: f64, slope: f64) -> f64 {
    let weight = (rider_kg + BIKE_KG) * 9.81;
    let force = weight * (slope + ROLLING) + 0.5 * AIR * DRAG * speed * speed;
    force * speed / CHAIN
}

/// The average over the time in motion, with 0 where the bicycle rolled by itself.
pub fn estimate(sport: Sport, rider_kg: Option<f64>, points: &[Point]) -> Option<f64> {
    let kg = rider_kg?;
    let measured = points.iter().any(|p| p.power.is_some());
    if !sport.is_ride() || !sport.is_outdoor() || sport == Sport::EBike || measured {
        return None;
    }
    let ways: Vec<&Point> = points.iter().filter(|p| p.alt.is_some() && p.pos.is_some()).collect();
    let (mut work, mut time, mut from) = (0.0, 0.0, 0);
    let mut seconds = 0.0;
    for i in 1..ways.len() {
        seconds += step_s(ways[i - 1], ways[i]);
        let long = ways[i].dist - ways[from].dist;
        if long < SPAN {
            continue;
        }
        if seconds > 0.0 {
            let up = f64::from(ways[i].alt? - ways[from].alt?);
            work += watts(kg, long / seconds, (up / long).clamp(-0.3, 0.3)).max(0.0) * seconds;
            time += seconds;
        }
        (from, seconds) = (i, 0.0);
    }
    (time >= 600.0).then_some(work / time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::steady;
    use paceborne_core::geo::Pos;

    #[test]
    fn power_from_the_forces() {
        // 30 km/h on the flat takes a rider of 75 kg some 160 to 180 W.
        let flat = watts(75.0, 30.0 / 3.6, 0.0);
        assert!((155.0..185.0).contains(&flat), "{flat}");
        assert!(watts(75.0, 4.0, 0.08) > 280.0 && watts(75.0, 10.0, -0.06) < 0.0);
        let mut points = steady(1200, 30.0 / 3.6, None);
        points.iter_mut().for_each(|p| p.pos = Some(Pos::new(46.0, 7.0)));
        let ride = estimate(Sport::Ride, Some(75.0), &points).unwrap();
        assert!((ride - flat).abs() < 1.0, "{ride}");
        assert_eq!(estimate(Sport::Ride, None, &points), None);
        assert_eq!(estimate(Sport::Run, Some(75.0), &points), None);
        assert_eq!(estimate(Sport::EBike, Some(75.0), &points), None);
        points[3].power = Some(200);
        assert_eq!(estimate(Sport::Ride, Some(75.0), &points), None);
    }
}
