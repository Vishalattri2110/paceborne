// SPDX-License-Identifier: Apache-2.0
//! The made-up place: its hills and its routes.

use paceborne_core::{geo::Pos, sport::Sport};

/// In the open South Atlantic.
pub const HOME: Pos = Pos { lat: -48.9, lon: -12.3 };

/// Metres above the sea.
pub fn height(pos: Pos) -> f64 {
    let (x, y) = pos.flat(HOME);
    ground(x, y)
}

fn ground(x: f64, y: f64) -> f64 {
    let hill = |cx: f64, cy: f64, high: f64, wide: f64| {
        high * (-((x - cx).powi(2) + (y - cy).powi(2)) / (2.0 * wide * wide)).exp()
    };
    16.0 + 7.0 * (x / 900.0 + 1.0).sin()
        + 5.0 * (y / 700.0).sin() * (x / 1300.0).cos()
        + hill(-1500.0, 1300.0, 85.0, 750.0)
        + hill(-7500.0, 5200.0, 330.0, 2600.0)
        + hill(6500.0, 9500.0, 260.0, 2300.0)
        + hill(-11_000.0, -6000.0, 290.0, 2500.0)
}

pub struct Route {
    pub name: &'static str,
    pub sport: Sport,
    /// Metres from the start, and metres east and north of home.
    line: Vec<(f64, f64, f64)>,
}

/// Corners in any unit, the wanted length in metres, and where it starts.
struct Plan(&'static str, Sport, f64, (f64, f64), &'static [(f64, f64)]);

const PLANS: &[Plan] = &[
    Plan(
        "Harbour loop",
        Sport::Run,
        5150.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (3.0, 0.4),
            (6.5, 0.0),
            (7.4, -3.0),
            (6.8, -6.0),
            (3.0, -6.6),
            (1.0, -5.0),
            (-1.0, -4.6),
            (-1.2, -1.5),
        ],
    ),
    Plan(
        "Mill stream",
        Sport::Run,
        6500.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (-2.0, -2.5),
            (-5.0, -3.0),
            (-8.0, -2.0),
            (-9.0, 1.0),
            (-7.0, 3.2),
            (-5.4, 2.4),
            (-3.6, 3.4),
            (-1.0, 2.0),
        ],
    ),
    Plan(
        "Old wall",
        Sport::Run,
        8100.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (0.5, 4.0),
            (3.0, 5.5),
            (2.8, 8.0),
            (6.0, 9.0),
            (8.0, 7.0),
            (7.5, 4.0),
            (9.0, 2.0),
            (6.0, -0.5),
            (3.0, 0.6),
        ],
    ),
    Plan(
        "Lighthouse",
        Sport::Run,
        10_300.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (4.0, -1.0),
            (7.0, -3.0),
            (11.0, -2.6),
            (14.0, -5.0),
            (15.0, -8.0),
            (12.0, -8.4),
            (9.6, -6.0),
            (6.0, -7.0),
            (2.0, -5.0),
        ],
    ),
    Plan(
        "North shore",
        Sport::Run,
        13_100.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (1.0, 5.0),
            (-1.0, 9.0),
            (1.5, 13.0),
            (6.0, 14.0),
            (9.0, 11.5),
            (12.0, 12.0),
            (12.4, 7.0),
            (8.0, 5.0),
            (7.0, 1.5),
            (3.0, 0.6),
        ],
    ),
    Plan(
        "Two bridges",
        Sport::Run,
        16_600.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (-3.0, -4.0),
            (-2.0, -9.0),
            (-6.0, -13.0),
            (-3.0, -17.0),
            (3.0, -16.0),
            (6.0, -18.0),
            (9.0, -13.0),
            (7.0, -9.0),
            (8.0, -4.0),
            (3.0, -2.0),
        ],
    ),
    Plan(
        "Long cape",
        Sport::Run,
        21_400.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (5.0, -3.0),
            (12.0, -4.0),
            (18.0, -9.0),
            (24.0, -9.4),
            (27.0, -14.0),
            (22.0, -16.0),
            (17.0, -14.0),
            (12.0, -17.0),
            (6.0, -12.0),
            (1.0, -7.0),
        ],
    ),
    Plan(
        "Cape and back",
        Sport::Run,
        26_500.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (6.0, 3.0),
            (12.0, 1.0),
            (19.0, 4.0),
            (25.0, 1.0),
            (31.0, -4.0),
            (27.0, -11.0),
            (20.0, -9.0),
            (13.0, -13.0),
            (6.0, -9.0),
            (2.0, -4.0),
        ],
    ),
    Plan(
        "High moor",
        Sport::TrailRun,
        7600.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (-3.0, 2.0),
            (-5.0, 5.0),
            (-8.0, 6.0),
            (-10.0, 9.0),
            (-7.0, 11.0),
            (-4.0, 9.0),
            (-3.0, 6.0),
            (-1.0, 3.0),
        ],
    ),
    Plan(
        "Stadium",
        Sport::TrackRun,
        400.0,
        (420.0, -260.0),
        &[
            (0.0, 0.0),
            (4.2, 0.0),
            (8.4, 0.0),
            (10.6, 1.2),
            (11.6, 3.6),
            (10.6, 6.0),
            (8.4, 7.2),
            (4.2, 7.2),
            (0.0, 7.2),
            (-2.2, 6.0),
            (-3.2, 3.6),
            (-2.2, 1.2),
        ],
    ),
    Plan(
        "Harbour 5 km",
        Sport::Other,
        2500.0,
        (500.0, -900.0),
        &[(0.0, 0.0), (5.0, 0.6), (9.0, -1.0), (10.0, -4.0), (6.0, -5.0), (1.0, -4.0)],
    ),
    Plan(
        "Saltmarsh 10 km",
        Sport::Other,
        5000.0,
        (1200.0, -600.0),
        &[(0.0, 0.0), (6.0, 1.0), (11.0, 0.0), (12.0, -5.0), (8.0, -7.0), (4.0, -5.0), (-1.0, -6.0)],
    ),
    Plan(
        "Kelp Bay Half Marathon",
        Sport::Other,
        21_097.5,
        (600.0, -300.0),
        &[
            (0.0, 0.0),
            (6.0, 2.0),
            (13.0, 1.0),
            (18.0, 5.0),
            (25.0, 4.0),
            (28.0, -2.0),
            (22.0, -6.0),
            (15.0, -5.0),
            (9.0, -9.0),
            (2.0, -6.0),
        ],
    ),
    Plan(
        "Cape Marathon",
        Sport::Other,
        42_195.0,
        (600.0, -300.0),
        &[
            (0.0, 0.0),
            (9.0, 3.0),
            (20.0, 1.0),
            (30.0, 6.0),
            (41.0, 2.0),
            (44.0, -8.0),
            (33.0, -12.0),
            (22.0, -9.0),
            (12.0, -14.0),
            (2.0, -8.0),
        ],
    ),
    Plan(
        "Valley road",
        Sport::Ride,
        27_000.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (-6.0, -4.0),
            (-14.0, -5.0),
            (-22.0, -11.0),
            (-20.0, -19.0),
            (-11.0, -20.0),
            (-5.0, -14.0),
            (1.0, -9.0),
        ],
    ),
    Plan(
        "Causeway",
        Sport::Ride,
        42_500.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (9.0, 5.0),
            (21.0, 6.0),
            (30.0, 14.0),
            (41.0, 12.0),
            (44.0, 2.0),
            (36.0, -8.0),
            (24.0, -7.0),
            (13.0, -12.0),
            (4.0, -6.0),
        ],
    ),
    Plan(
        "Causeway 40 km",
        Sport::Other,
        40_000.0,
        (300.0, 200.0),
        &[
            (0.0, 0.0),
            (9.0, 4.0),
            (22.0, 5.0),
            (31.0, 11.0),
            (41.0, 9.0),
            (43.0, 0.0),
            (35.0, -9.0),
            (24.0, -8.0),
            (12.0, -11.0),
            (3.0, -5.0),
        ],
    ),
    Plan(
        "Three hills",
        Sport::Ride,
        61_000.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (-7.0, 3.0),
            (-15.0, 11.0),
            (-23.0, 9.0),
            (-31.0, 2.0),
            (-28.0, -9.0),
            (-34.0, -17.0),
            (-24.0, -23.0),
            (-12.0, -18.0),
            (-5.0, -8.0),
        ],
    ),
    Plan(
        "Island round",
        Sport::Ride,
        88_000.0,
        (0.0, 0.0),
        &[
            (0.0, 0.0),
            (8.0, 9.0),
            (18.0, 25.0),
            (30.0, 31.0),
            (37.0, 22.0),
            (30.0, 8.0),
            (38.0, -6.0),
            (27.0, -17.0),
            (9.0, -20.0),
            (-6.0, -26.0),
            (-17.0, -14.0),
            (-7.0, -5.0),
        ],
    ),
    Plan("Dunes", Sport::Walk, 3300.0, (0.0, 0.0), &[(0.0, 0.0), (3.0, -1.0), (5.0, -4.0), (2.5, -5.4), (-1.0, -3.4)]),
    Plan(
        "Quay and gardens",
        Sport::Walk,
        4600.0,
        (0.0, 0.0),
        &[(0.0, 0.0), (2.0, 3.0), (5.0, 3.6), (7.0, 0.6), (5.6, -2.6), (2.0, -2.0)],
    ),
    Plan(
        "Beacon hill",
        Sport::Hike,
        9600.0,
        (0.0, 0.0),
        &[(0.0, 0.0), (-4.0, 2.0), (-7.0, 6.0), (-11.0, 8.0), (-14.0, 13.0), (-9.0, 15.0), (-6.0, 11.0), (-3.0, 6.0)],
    ),
];

pub fn routes() -> Vec<Route> {
    PLANS.iter().map(Route::new).collect()
}

/// The route with this name; the names are fixed, so there always is one.
pub fn find<'a>(routes: &'a [Route], name: &str) -> &'a Route {
    routes.iter().find(|r| r.name == name).unwrap_or(&routes[0])
}

/// The route for a sport whose length is nearest.
pub fn pick(routes: &[Route], sport: Sport, meters: f64) -> &Route {
    let off = |r: &&Route| (r.meters() / meters.max(1.0)).ln().abs();
    routes.iter().filter(|r| r.sport == sport).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(&routes[0])
}

impl Route {
    fn new(plan: &Plan) -> Route {
        let Plan(name, sport, meters, from, corners) = plan;
        let mut line: Vec<(f64, f64)> = corners.to_vec();
        // Corners are cut twice, which leaves the bends of a road (Chaikin).
        for _ in 0..2 {
            let n = line.len();
            line = (0..n)
                .flat_map(|i| {
                    let (a, b) = (line[i], line[(i + 1) % n]);
                    let mix = |s: f64| (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s);
                    [mix(0.2), mix(0.8)]
                })
                .collect();
        }
        line.push(line[0]);
        let mut line = wind(&line, *meters);
        // Winding makes it longer, so the scale is set at the end.
        let length = |l: &[(f64, f64)]| l.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f64>();
        let scale = meters / length(&line);
        let first = line[0];
        line.iter_mut().for_each(|p| *p = ((p.0 - first.0) * scale + from.0, (p.1 - first.1) * scale + from.1));
        let mut dist = 0.0;
        let mut out = Vec::with_capacity(line.len());
        for (i, p) in line.iter().enumerate() {
            if i > 0 {
                dist += (p.0 - line[i - 1].0).hypot(p.1 - line[i - 1].1);
            }
            out.push((dist, p.0, p.1));
        }
        Route { name, sport: *sport, line: out }
    }

    pub fn meters(&self) -> f64 {
        self.line[self.line.len() - 1].0
    }

    /// The place after some metres. After the end it goes round again.
    pub fn at(&self, dist: f64) -> (f64, f64) {
        let d = dist.max(0.0) % self.meters();
        let i = self.line.partition_point(|p| p.0 <= d).clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let part = (d - a.0) / (b.0 - a.0).max(1e-9);
        (a.1 + (b.1 - a.1) * part, a.2 + (b.2 - a.2) * part)
    }

    pub fn height(&self, dist: f64) -> f64 {
        let (x, y) = self.at(dist);
        ground(x, y)
    }

    pub fn slope(&self, dist: f64) -> f64 {
        let ahead = 30.0f64.min(self.meters() / 20.0);
        (self.height(dist + ahead) - self.height(dist)) / ahead
    }
}

/// Real roads are never straight. Pieces of about 80 m move a little to the side.
fn wind(line: &[(f64, f64)], meters: f64) -> Vec<(f64, f64)> {
    let all: f64 = line.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let unit = all / meters;
    let bend = if meters < 1000.0 { 0.0 } else { 14.0 * unit };
    let mut out = Vec::new();
    let mut gone = 0.0;
    for w in line.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let length = dx.hypot(dy);
        let n = (length / (unit * 40.0)).ceil().max(1.0) as usize;
        for i in 0..n {
            let part = i as f64 / n as f64;
            let d = (gone + length * part) / unit;
            // Nothing at both ends, so that the loop closes.
            let calm = (d / 200.0).min((meters - d) / 200.0).clamp(0.0, 1.0);
            let side = bend * calm * ((d / 97.0).sin() + 0.6 * (d / 41.0 + 1.0).sin() + 1.4 * (d / 310.0).sin());
            out.push((w[0].0 + dx * part - dy / length * side, w[0].1 + dy * part + dx / length * side));
        }
        gone += length;
    }
    out.push(line[line.len() - 1]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_have_their_length_and_close() {
        for (r, p) in routes().iter().zip(PLANS) {
            assert!((r.meters() - p.2).abs() < 1.0, "{}", r.name);
            let (a, b) = (r.at(0.0), r.at(r.meters() - 0.01));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 30.0, "{}", r.name);
            let steep = (0..500).map(|i| r.slope(f64::from(i) * r.meters() / 500.0).abs()).fold(0.0, f64::max);
            assert!(steep < 0.16, "{}: {steep}", r.name);
        }
        assert_eq!(pick(&routes(), Sport::Run, 5000.0).name, "Harbour loop");
        assert!((height(HOME) - ground(0.0, 0.0)).abs() < 1e-9);
    }
}
