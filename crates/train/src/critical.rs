// SPDX-License-Identifier: Apache-2.0
//! Critical speed and critical power: the fastest that can be held for a long time, and the fixed
//! store above it (Monod and Scherrer 1965; Jones et al. 2010).

use crate::line;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Critical {
    /// Metres per second, or watts.
    pub rate: f64,
    /// Metres, or joules, that can be spent above the rate.
    pub store: f64,
    /// 0 to 1: how well the line fits.
    pub fit: f64,
    pub efforts: usize,
}

/// `efforts` are seconds with metres or joules, each the best for its time. Those between two and
/// twenty minutes count, because outside of that the straight line does not hold. At least three
/// are needed, and the longest has to last twice as long as the shortest.
pub fn critical(efforts: &[(f64, f64)]) -> Option<Critical> {
    let useful: Vec<(f64, f64)> =
        efforts.iter().copied().filter(|(s, amount)| (120.0..=1200.0).contains(s) && *amount > 0.0).collect();
    let (short, long) = useful.iter().fold((f64::MAX, 0.0f64), |(a, b), e| (a.min(e.0), b.max(e.0)));
    if useful.len() < 3 || long < short * 2.0 {
        return None;
    }
    let (rate, store, fit) = line(&useful)?;
    (rate > 0.0 && store >= 0.0 && fit >= 0.95).then_some(Critical { rate, store, fit, efforts: useful.len() })
}

/// From a power curve of seconds and watts.
pub fn critical_power(curve: &[(u32, f64)]) -> Option<Critical> {
    let work: Vec<(f64, f64)> = curve.iter().map(|(t, w)| (f64::from(*t), w * f64::from(*t))).collect();
    critical(&work)
}

/// 95 % of the best twenty minutes (Allen and Coggan). Only right when they were ridden all out.
pub fn threshold_power(curve: &[(u32, f64)]) -> Option<f64> {
    curve.iter().find(|(t, _)| *t == 1200).map(|(_, w)| w * 0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_made_the_efforts() {
        let made: Vec<(f64, f64)> = [60.0, 180.0, 400.0, 720.0, 1100.0, 3600.0].map(|t| (t, 4.2 * t + 180.0)).into();
        let c = critical(&made).unwrap();
        assert!((c.rate - 4.2).abs() < 1e-6 && (c.store - 180.0).abs() < 1e-3 && c.efforts == 4);
        let curve: Vec<(u32, f64)> = [180, 300, 600, 1200].map(|t| (t, 250.0 + 20_000.0 / f64::from(t))).into();
        let p = critical_power(&curve).unwrap();
        assert!((p.rate - 250.0).abs() < 1e-6 && (p.store - 20_000.0).abs() < 1e-3);
        assert!((threshold_power(&curve).unwrap() - 253.3).abs() < 0.1);
    }

    #[test]
    fn refuses_what_does_not_fit() {
        assert_eq!(critical(&[(180.0, 900.0), (400.0, 1800.0)]), None);
        assert_eq!(critical(&[(180.0, 900.0), (200.0, 1000.0), (220.0, 1050.0)]), None);
        assert_eq!(critical(&[(180.0, 900.0), (400.0, 700.0), (900.0, 5000.0)]), None);
    }
}
