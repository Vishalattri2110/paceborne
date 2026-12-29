// SPDX-License-Identifier: Apache-2.0
//! Statistics that one wrong value cannot upset.

/// The value in the middle.
pub fn median(values: &[f64]) -> Option<f64> {
    quantile(values, 0.5)
}

/// The value below which this share of the values lies, with even steps in between.
pub fn quantile(values: &[f64], share: f64) -> Option<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    let at = (v.len().checked_sub(1)?) as f64 * share.clamp(0.0, 1.0);
    let (low, high) = (v[at.floor() as usize], v[at.ceil() as usize]);
    Some(low + (high - low) * at.fract())
}

/// The spread as the middle distance from the middle, times 1.4826, so that it equals the standard
/// deviation for values that follow a bell curve (Leys and others 2013).
pub fn spread(values: &[f64]) -> Option<f64> {
    let middle = median(values)?;
    let away: Vec<f64> = values.iter().map(|v| (v - middle).abs()).collect();
    Some(median(&away)? * 1.4826)
}

pub fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// Around the mean, with one less than the count.
pub fn variance(values: &[f64]) -> Option<f64> {
    let m = mean(values)?;
    (values.len() > 1).then(|| values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64)
}

/// The value at `x` on a line through given points, level before the first and after the last.
pub fn along(points: &[(f64, f64)], x: f64) -> f64 {
    let Some(first) = points.first() else { return 0.0 };
    if x <= first.0 {
        return first.1;
    }
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    points[points.len() - 1].1
}

/// The mean of times on a clock of 24 hours, in minutes, so that 23:50 and 0:10 give midnight.
/// Nothing when the times are spread all around the clock.
pub fn clock_mean(minutes: &[f64]) -> Option<f64> {
    let turn = |m: &f64| m / 1440.0 * std::f64::consts::TAU;
    let (s, c) = minutes.iter().fold((0.0, 0.0), |(s, c), m| (s + turn(m).sin(), c + turn(m).cos()));
    let strength = s.hypot(c) / minutes.len().max(1) as f64;
    (strength > 0.1).then(|| s.atan2(c).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU * 1440.0)
}

/// How far `a` is after `b` on the clock, from -720 to 720 minutes.
pub fn clock_gap(a: f64, b: f64) -> f64 {
    (a - b + 720.0).rem_euclid(1440.0) - 720.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wrong_value_changes_little() {
        let good = [50.0, 51.0, 52.0, 53.0, 54.0];
        let bad = [50.0, 51.0, 52.0, 53.0, 540.0];
        assert_eq!((median(&good), median(&bad)), (Some(52.0), Some(52.0)));
        assert_eq!(spread(&good), spread(&bad));
        assert_eq!((median(&[]), quantile(&[1.0, 2.0], 0.25)), (None, Some(1.25)));
        assert_eq!(variance(&[1.0, 2.0, 3.0]), Some(1.0));
    }

    #[test]
    fn lines_and_clocks() {
        let points = [(0.0, 0.0), (10.0, 1.0)];
        assert_eq!((along(&points, -5.0), along(&points, 5.0), along(&points, 50.0)), (0.0, 0.5, 1.0));
        let m = clock_mean(&[1430.0, 10.0]).unwrap();
        assert!(clock_gap(m, 0.0).abs() < 1e-6, "{m}");
        assert_eq!(clock_mean(&[0.0, 720.0]), None);
        assert_eq!((clock_gap(10.0, 1430.0), clock_gap(1430.0, 10.0)), (20.0, -20.0));
    }
}
