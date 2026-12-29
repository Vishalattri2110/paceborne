// SPDX-License-Identifier: Apache-2.0
//! Round trips of a wished length from a place, in several directions. Each is laid around a
//! circle that touches the start, and gets a score for its length and for how nice it is.

use crate::{
    graph::{Graph, Snap},
    search::{Mix, NoWay, Route, Router},
};
use paceborne_core::geo::Pos;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub route: Route,
    pub mix: Mix,
    /// 0 to 1, for the order of the list.
    pub score: f64,
    /// The part of the way that is walked twice, 0 to 1.
    pub twice: f64,
    /// The direction in which it sets out, in degrees clockwise from north.
    pub toward: f64,
}

/// Suggests up to `most` loops of about `meters`, the best first. Loops that share most of their
/// way with a better one are left out.
pub fn loops(router: &mut Router, start: Pos, meters: f64, most: usize) -> Result<Vec<Loop>, NoWay> {
    let from = router.snap(start, crate::search::REACH).ok_or(NoWay::Far(0))?;
    let mut found: Vec<Loop> = Vec::new();
    for i in 0..8 {
        let toward = f64::from(i) * 45.0;
        // The way round changes which streets are met first, so both are tried in turn.
        if let Some(l) = one(router, &from, meters, toward, i % 2 == 0) {
            found.push(l);
        }
    }
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut out: Vec<Loop> = Vec::new();
    for l in found {
        if out.len() < most && out.iter().all(|o| shared(router.graph, &o.route, &l.route) < 0.6) {
            out.push(l);
        }
    }
    if out.is_empty() {
        Err(NoWay::Apart(0))
    } else {
        Ok(out)
    }
}

fn one(router: &mut Router, from: &Snap, meters: f64, toward: f64, right: bool) -> Option<Loop> {
    // Streets are not round: the way is longer than the circle by about this.
    let mut stretch = 1.3;
    let mut best: Option<Loop> = None;
    for _ in 0..4 {
        let radius = meters / stretch / std::f64::consts::TAU;
        let middle = from.pos.moved(toward, radius);
        let turn = if right { 1.0 } else { -1.0 };
        let mut stops = vec![*from];
        for part in [90.0, 180.0, 270.0] {
            let want = middle.moved(toward + 180.0 + turn * part, radius);
            // Not on a drive or in a dead end, if it can be helped.
            stops.extend(router.snap(want, (radius * 0.6).max(150.0)));
        }
        if stops.len() < 3 {
            return best;
        }
        stops.push(*from);
        let mut used: HashSet<u32> = HashSet::new();
        let mut route = Route::default();
        for w in stops.windows(2) {
            let Some(leg) = router.between(&w[0], &w[1], &|e| if used.contains(&e) { 4.0 } else { 1.0 }) else {
                return best;
            };
            used.extend(leg.steps.iter().map(|s| s.edge));
            route.cost += leg.cost;
            route.steps.extend(leg.steps);
        }
        let route = route.without_spurs();
        let long = route.meters();
        if long < meters * 0.2 {
            return best;
        }
        let l = judge(router, route, meters, toward);
        if best.as_ref().is_none_or(|b| l.score > b.score) {
            best = Some(l);
        }
        let off = long / meters;
        if (0.96..=1.04).contains(&off) {
            break;
        }
        stretch = (stretch * off).clamp(0.7, 4.0);
    }
    best.filter(|b| (0.6..=1.5).contains(&(b.mix.meters / meters)))
}

fn judge(router: &Router, route: Route, wanted: f64, toward: f64) -> Loop {
    let graph = router.graph;
    let mix = route.mix(graph);
    let mut times: HashMap<u32, f64> = HashMap::new();
    let mut twice = 0.0;
    for s in &route.steps {
        let long = f64::from(s.meters());
        match times.get_mut(&s.edge) {
            Some(_) => twice += long,
            None => {
                times.insert(s.edge, long);
            }
        }
    }
    let all = mix.meters.max(1.0);
    let twice = twice / all;
    let off = ((all - wanted) / wanted).abs();
    // The mean cost of a metre, after the liking of the user: about 0.7 in a park and 2 on a main road.
    let cost: f64 = route
        .steps
        .iter()
        .filter_map(|s| {
            let whole = f64::from(graph.edges[s.edge as usize].meters.max(0.01));
            Some(f64::from(router.edge_cost(s.edge, s.forward)?) * f64::from(s.meters()) / whole)
        })
        .sum::<f64>()
        / all;
    let nice = (1.0 - (cost - 0.65) / 1.1).clamp(0.0, 1.0);
    let length = (1.0 - off * 4.0).clamp(0.0, 1.0);
    let fresh = (1.0 - twice * 2.0).clamp(0.0, 1.0);
    let calm = 1.0 - (mix.busy / all).min(1.0);
    let score = 0.35 * nice + 0.3 * length + 0.2 * fresh + 0.15 * calm;
    Loop { route, mix, score, twice, toward }
}

/// The part of `b` that `a` has as well.
fn shared(graph: &Graph, a: &Route, b: &Route) -> f64 {
    let edges: HashSet<u32> = a.steps.iter().map(|s| s.edge).collect();
    let long = |edge: u32| f64::from(graph.edges[edge as usize].meters);
    let of_b: HashSet<u32> = b.steps.iter().map(|s| s.edge).collect();
    let same: f64 = of_b.iter().filter(|e| edges.contains(e)).map(|e| long(*e)).sum();
    same / of_b.iter().map(|e| long(*e)).sum::<f64>().max(1.0)
}

/// How much the user likes each edge, from past tracks: 1 for never, down to 0.75 for often. For
/// `Router::liking`.
pub fn liking<T: AsRef<[Pos]>>(graph: &Graph, tracks: impl IntoIterator<Item = T>) -> Vec<f32> {
    let mut visits = vec![0u32; graph.edges.len()];
    for track in tracks {
        let mut seen = HashSet::new();
        let mut last: Option<Pos> = None;
        for p in track.as_ref() {
            if last.is_some_and(|l| l.distance(*p) < 25.0) {
                continue;
            }
            last = Some(*p);
            if let Some(edge) = graph.nearest(*p, 20.0) {
                if seen.insert(edge) {
                    visits[edge as usize] += 1;
                }
            }
        }
    }
    visits.into_iter().map(|v| 1.0 - 0.25 * (v as f32 / 6.0).min(1.0).sqrt()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graph::tests::T,
        profile::{Mode, Profile},
        search::tests::{at, grid},
    };

    #[test]
    fn makes_loops_of_the_wished_length() {
        let f = grid();
        let g = Graph::new(&[(T, &f)]);
        let mut r = Router::new(&g, Profile::new(Mode::Run));
        let start = at(1800, 1400);
        let loops = loops(&mut r, start, 2500.0, 3).unwrap();
        assert!(!loops.is_empty());
        for l in &loops {
            assert!((l.mix.meters - 2500.0).abs() < 500.0, "{}", l.mix.meters);
            assert!(l.twice < 0.15, "{}", l.twice);
            let line = l.route.line(&g);
            assert!(line[0].distance(start) < 5.0 && line[line.len() - 1].distance(start) < 5.0);
            // The steps hang together.
            assert!(line.windows(2).all(|w| w[0].distance(w[1]) < 1500.0));
        }
        assert!(loops.windows(2).all(|w| w[0].score >= w[1].score));
        for (i, a) in loops.iter().enumerate() {
            assert!(loops[i + 1..].iter().all(|b| shared(&g, &a.route, &b.route) < 0.6));
        }
        assert_eq!(super::loops(&mut r, start.moved(0.0, 9000.0), 2500.0, 3), Err(NoWay::Far(0)));
    }

    #[test]
    fn known_ways_are_liked() {
        let f = grid();
        let g = Graph::new(&[(T, &f)]);
        // Always along the third street down.
        let track: Vec<Pos> = (0..60).map(|i| at(1000, 200 + i * 60)).collect();
        let liking = liking(&g, vec![track; 6]);
        let edge = g.nearest(at(1000, 900), 10.0).unwrap();
        assert!((liking[edge as usize] - 0.75).abs() < 1e-6);
        assert!(liking.iter().filter(|l| **l < 1.0).count() < 14);
        let mut r = Router::new(&g, Profile::new(Mode::Run));
        r.liking = Some(&liking);
        // Both ways are equally long, and the known one is taken.
        let way = r.route(&[at(600, 1000), at(1000, 3000)]).unwrap();
        let on = way.line(&g).iter().filter(|p| (p.lon - at(1000, 0).lon).abs() < 1e-5).count();
        assert!(on >= 5, "{on}");
    }
}
