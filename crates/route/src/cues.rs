// SPDX-License-Identifier: Apache-2.0
//! Where to turn. A cue is given only where one could go wrong.

use crate::{
    graph::Graph,
    profile::Profile,
    search::{Route, Step},
};
use paceborne_core::{geo::Pos, sport::Sport, units::Units};
use paceborne_formats::course::{Course, Cue, Turn};
use paceborne_map::{features::Road, tile::between};

/// Directions are taken over this many metres, because corners on maps are cut in small steps.
const LOOK: f64 = 18.0;

/// Degrees to the right, below 0 to the left.
fn turn_angle(from: f64, to: f64) -> f64 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

fn turn_for(angle: f64) -> Turn {
    let right = angle > 0.0;
    match angle.abs() {
        a if a < 25.0 => Turn::Straight,
        a if a < 55.0 => {
            if right {
                Turn::SlightRight
            } else {
                Turn::SlightLeft
            }
        }
        a if a < 120.0 => {
            if right {
                Turn::Right
            } else {
                Turn::Left
            }
        }
        a if a < 165.0 => {
            if right {
                Turn::SharpRight
            } else {
                Turn::SharpLeft
            }
        }
        _ => Turn::UTurn,
    }
}

/// The direction in which a line sets out.
fn out_bearing(line: &[Pos]) -> f64 {
    let mut left = LOOK;
    for w in line.windows(2) {
        let long = w[0].distance(w[1]);
        if long >= left {
            return line[0].bearing(between(w[0], w[1], left / long));
        }
        left -= long;
    }
    line[0].bearing(line[line.len() - 1])
}

/// The direction in which a line arrives.
fn in_bearing(line: &[Pos]) -> f64 {
    let back: Vec<Pos> = line.iter().rev().copied().collect();
    (out_bearing(&back) + 180.0).rem_euclid(360.0)
}

/// The route as a course with its cues, ready to be followed, saved or sent to a watch.
pub fn course(graph: &Graph, profile: &Profile, route: &Route, name: &str, sport: Sport) -> Course {
    let mut course = Course::new(name, sport, route.line(graph).into_iter().map(|p| (p, None)));
    let mut way = 0.0;
    let mut lines: Vec<Vec<Pos>> = route.steps.iter().map(|s| s.line(graph)).collect();
    // Very short steps say nothing about the direction, so each line is taken with what follows.
    for i in (0..lines.len()).rev() {
        let long: f64 = lines[i].windows(2).map(|w| w[0].distance(w[1])).sum();
        if long < LOOK && i + 1 < lines.len() {
            let next: Vec<Pos> = lines[i + 1].iter().skip(1).take(12).copied().collect();
            lines[i].extend(next);
        }
    }
    let mut cues: Vec<Corner> = Vec::new();
    // The step after the last cue. What lies before it has another direction.
    let mut turned = 0;
    for i in 1..route.steps.len() {
        let (before, after) = (&route.steps[i - 1], &route.steps[i]);
        way += f64::from(before.meters());
        // The way so far, long enough to have a direction.
        let mut come = before.line(graph);
        let mut k = i - 1;
        while k > turned && come.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() < LOOK {
            k -= 1;
            let mut longer = route.steps[k].line(graph);
            longer.extend(come.into_iter().skip(1));
            come = longer;
        }
        if let Some(turn) = decide(graph, profile, before, after, &come, &lines[i]) {
            // "Turn left onto Mill Lane" would be wrong for somebody who is on it.
            let back = route.steps[..i].iter().rev();
            let come_on = near_name(graph, back.clone()).or_else(|| beside(graph, back.map(|s| (s, true))));
            let ahead = route.steps[i..].iter();
            let name = near_name(graph, ahead.clone())
                .or_else(|| beside(graph, ahead.map(|s| (s, false))))
                .filter(|n| come_on != Some(*n))
                // Said a moment ago, for a crossing on the way there.
                .filter(|n| cues.last().is_none_or(|l| l.cue.name != *n || way - l.cue.dist > 60.0))
                .unwrap_or_default()
                .to_string();
            turned = i;
            let cue = Cue { pos: lines[i][0], dist: way, turn, name, note: String::new() };
            cues.push(Corner { cue, arrive: in_bearing(&come), leave: out_bearing(&lines[i]) });
        }
    }
    course.cues = join_near(cues);
    let long = course.meters();
    // The sum of the steps and of the line differ by a few metres.
    if way > 0.0 {
        let all = route.meters();
        course.cues.iter_mut().for_each(|c| c.dist *= long / all.max(1.0));
    }
    course
}

/// The name of the way at a turn. A crossing or a bit of pavement next to it has none.
fn near_name<'a>(graph: &'a Graph, steps: impl Iterator<Item = &'a Step>) -> Option<&'a str> {
    let mut way = 0.0;
    for s in steps {
        if let Some(name) = graph.name(s.edge) {
            return Some(name);
        }
        way += s.meters();
        if way > 30.0 {
            break;
        }
    }
    None
}

/// The street that a pavement without a name runs along: the same one is close at two places of the
/// next 55 metres. With `true` a step is followed backwards.
fn beside<'a>(graph: &'a Graph, steps: impl Iterator<Item = (&'a Step, bool)>) -> Option<&'a str> {
    let mut wanted = [25.0, 55.0].into_iter().peekable();
    let mut found = None;
    let mut way = 0.0;
    for (step, back) in steps {
        let mut line = step.line(graph);
        if back {
            line.reverse();
        }
        for w in line.windows(2) {
            let long = w[0].distance(w[1]);
            while let Some(at) = wanted.next_if(|at| *at <= way + long) {
                let pos = between(w[0], w[1], (at - way) / long.max(0.01));
                let near = graph.snap(pos, 16.0, |e| {
                    graph.name(e).is_some() && (Road::Primary..=Road::Quiet).contains(&graph.info(e).road)
                })?;
                let name = graph.name(near.edge)?;
                if *found.get_or_insert(name) != name {
                    return None;
                }
            }
            way += long;
        }
        if wanted.peek().is_none() {
            return found;
        }
    }
    None
}

fn decide(graph: &Graph, profile: &Profile, before: &Step, after: &Step, come: &[Pos], go: &[Pos]) -> Option<Turn> {
    if before.edge == after.edge && before.forward != after.forward {
        return Some(Turn::UTurn);
    }
    let node = if after.forward { graph.edges[after.edge as usize].a } else { graph.edges[after.edge as usize].b };
    let arrive = in_bearing(come);
    let angle = turn_angle(arrive, out_bearing(go));
    // The other ways that could be taken here by mistake.
    let mut others: Vec<f64> = Vec::new();
    for &edge in graph.links(node) {
        if edge == before.edge || edge == after.edge {
            continue;
        }
        let e = &graph.edges[edge as usize];
        let forward = e.a == node;
        let info = graph.info(edge);
        // Nobody takes a drive for the way, unless on one.
        if info.minor && !graph.info(after.edge).minor || profile.cost(graph, edge, forward).is_none() {
            continue;
        }
        let mut line = graph.line(edge);
        if !forward {
            line.reverse();
        }
        others.push(turn_angle(arrive, out_bearing(&line)));
    }
    if others.is_empty() {
        // The way bends and there is no other.
        return None;
    }
    let straightest = others.iter().copied().min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(180.0);
    let same = graph.name(before.edge).is_some() && graph.name(before.edge) == graph.name(after.edge);
    let turn = turn_for(angle);
    match turn {
        // Another way goes on just as straight: keep to one side.
        Turn::Straight | Turn::SlightLeft | Turn::SlightRight
            if straightest.abs() < 45.0 && (angle - straightest).abs() < 60.0 =>
        {
            let clear = same && angle.abs() + 15.0 < straightest.abs();
            if clear || angle.abs() < 12.0 && straightest.abs() > 25.0 {
                None
            } else {
                Some(if angle > straightest { Turn::SlightRight } else { Turn::SlightLeft })
            }
        }
        Turn::Straight => None,
        // The road itself bends.
        Turn::SlightLeft | Turn::SlightRight if same && straightest.abs() > 60.0 => None,
        turn => Some(turn),
    }
}

/// A cue with the directions before and after it.
struct Corner {
    cue: Cue,
    arrive: f64,
    leave: f64,
}

/// Two turns within a few steps, as at a staggered crossing, are one instruction: from the
/// direction before the first to the direction after the second.
fn join_near(corners: Vec<Corner>) -> Vec<Cue> {
    let mut out: Vec<Corner> = Vec::with_capacity(corners.len());
    for c in corners {
        let last = out
            .last_mut()
            .filter(|l| c.cue.dist - l.cue.dist < 14.0 && l.cue.turn != Turn::UTurn && c.cue.turn != Turn::UTurn);
        let Some(last) = last else {
            out.push(c);
            continue;
        };
        let side = |t: Turn| match t {
            Turn::SlightLeft | Turn::Left | Turn::SharpLeft => -1,
            Turn::SlightRight | Turn::Right | Turn::SharpRight => 1,
            _ => 0,
        };
        last.cue.turn = match (turn_for(turn_angle(last.arrive, c.leave)), side(last.cue.turn), side(c.cue.turn)) {
            // Two forks on the same side: still keep to that side.
            (Turn::Straight, 1, 1) => Turn::SlightRight,
            (Turn::Straight, -1, -1) => Turn::SlightLeft,
            (turn, ..) => turn,
        };
        last.leave = c.leave;
        if !c.cue.name.is_empty() {
            last.cue.name = c.cue.name;
        }
    }
    out.into_iter().map(|c| c.cue).filter(|c| c.turn != Turn::Straight).collect()
}

/// Cues for a line that is not on the network, such as one from a file: at its clear corners.
pub fn from_line(course: &mut Course) {
    let places = &course.places;
    let at = |dist: f64| -> Option<Pos> {
        let i = places.partition_point(|p| p.dist < dist).clamp(1, places.len() - 1);
        let (a, b) = (places[i - 1], places[i]);
        let part = if b.dist > a.dist { ((dist - a.dist) / (b.dist - a.dist)).clamp(0.0, 1.0) } else { 0.0 };
        Some(between(a.pos, b.pos, part))
    };
    if places.len() < 3 {
        return;
    }
    let long = course.meters();
    let mut found: Vec<(f64, f64)> = Vec::new();
    let mut d = 25.0;
    while d < long - 25.0 {
        if let (Some(a), Some(b), Some(c)) = (at(d - 25.0), at(d), at(d + 25.0)) {
            if a.distance(b) > 5.0 && b.distance(c) > 5.0 {
                let angle = turn_angle(a.bearing(b), b.bearing(c));
                if angle.abs() >= 50.0 {
                    match found.last_mut() {
                        // Only the sharpest place of a corner.
                        Some(l) if d - l.0 < 40.0 => {
                            if angle.abs() > l.1.abs() {
                                *l = (d, angle);
                            }
                        }
                        _ => found.push((d, angle)),
                    }
                }
            }
        }
        d += 5.0;
    }
    let cues: Vec<Cue> = found
        .into_iter()
        .filter_map(|(d, angle)| Some(Cue { pos: at(d)?, dist: d, turn: turn_for(angle), ..Cue::default() }))
        .collect();
    course.cues.extend(cues);
    course.sort_cues();
}

/// What to do, as it is spoken.
pub fn action(turn: Turn) -> &'static str {
    match turn {
        Turn::Left => "turn left",
        Turn::Right => "turn right",
        Turn::SlightLeft => "keep left",
        Turn::SlightRight => "keep right",
        Turn::SharpLeft => "turn sharp left",
        Turn::SharpRight => "turn sharp right",
        Turn::Straight => "go straight on",
        Turn::UTurn => "turn around",
        Turn::Summit => "you reach the top",
        Turn::Valley => "you reach the bottom",
        Turn::Water => "there is water",
        Turn::Food => "there is food",
        Turn::Danger => "take care",
        Turn::FirstAid => "there is first aid",
        Turn::Sprint => "the sprint begins",
        Turn::Note => "note",
    }
}

/// A sentence for the voice: "In 100 metres, turn left onto Mill Lane." Without a distance it is
/// for right now.
pub fn phrase(cue: &Cue, meters: Option<f64>, units: Units) -> String {
    let what = match (cue.turn, cue.name.is_empty(), cue.note.is_empty()) {
        (Turn::Note, false, _) => cue.name.clone(),
        (Turn::Note, true, false) => cue.note.clone(),
        (Turn::UTurn, ..) | (_, true, _) => action(cue.turn).to_string(),
        (Turn::Left | Turn::Right | Turn::SharpLeft | Turn::SharpRight | Turn::SlightLeft | Turn::SlightRight, ..) => {
            format!("{} onto {}", action(cue.turn), cue.name)
        }
        _ => format!("{}: {}", action(cue.turn), cue.name),
    };
    let upper = |s: &str| {
        let mut c = s.chars();
        c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
    };
    match meters {
        Some(m) if m >= 15.0 => format!("In {}, {what}.", spoken(m, units)),
        _ => format!("{}.", upper(&what)),
    }
}

/// A distance in round words.
pub fn spoken(meters: f64, units: Units) -> String {
    let round = |v: f64, step: f64| (v / step).round().max(1.0) * step;
    match units {
        Units::Metric if meters >= 950.0 => {
            let km = (meters / 100.0).round() / 10.0;
            if km == 1.0 {
                "1 kilometre".into()
            } else {
                format!("{km} kilometres")
            }
        }
        Units::Metric => format!("{} metres", round(meters, if meters < 100.0 { 10.0 } else { 50.0 })),
        Units::Imperial if meters >= 0.45 * 1609.344 => {
            let miles = (meters / 160.9344).round() / 10.0;
            if miles == 1.0 {
                "1 mile".into()
            } else {
                format!("{miles} miles")
            }
        }
        Units::Imperial => {
            let feet = meters / 0.3048;
            format!("{} feet", round(feet, if feet < 300.0 { 50.0 } else { 100.0 }))
        }
    }
}

/// True for ways that a car may come along, for a word of care before a crossing.
pub fn has_cars(road: Road) -> bool {
    road <= Road::Service
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        graph::tests::{town, T},
        profile::Mode,
        search::{
            tests::{at, grid},
            Router,
        },
    };

    fn plan(features: &paceborne_map::Features, places: &[Pos]) -> Course {
        let g = Graph::new(&[(T, features)]);
        let p = Profile { quiet: 0.0, ..Profile::new(Mode::Run) };
        let way = Router::new(&g, p).route(places).unwrap();
        course(&g, &p, &way, "Test", Sport::Run)
    }

    #[test]
    fn says_where_to_turn_and_onto_what() {
        // East along B Row, right into 5 Street, left into F Row.
        let c = plan(&grid(), &[at(400, 600), at(1800, 600), at(1800, 2200), at(3000, 2200)]);
        let cues: Vec<(Turn, &str)> = c.cues.iter().map(|c| (c.turn, c.name.as_str())).collect();
        assert_eq!(cues, [(Turn::Right, "5 Street"), (Turn::Left, "F Row")]);
        let unit = T.meters() / 4096.0;
        assert!((c.cues[0].dist - 1400.0 * unit).abs() < 3.0 && (c.cues[1].dist - 3000.0 * unit).abs() < 5.0);
        assert!(c.cues[0].pos.distance(at(1800, 600)) < 1.0);
        assert_eq!(phrase(&c.cues[0], Some(104.0), Units::Metric), "In 100 metres, turn right onto 5 Street.");
        assert_eq!(phrase(&c.cues[1], None, Units::Metric), "Turn left onto F Row.");
    }

    #[test]
    fn a_bend_without_a_choice_is_silent_and_a_fork_is_not() {
        let f = town(&[
            ("path", "", &[(100, 1000), (1000, 1000), (1000, 2000)]),
            // A fork: both branches go on nearly straight.
            ("path", "", &[(1000, 2000), (1150, 2600)]),
            ("path", "", &[(1000, 2000), (850, 2600)]),
        ]);
        let c = plan(&f, &[at(200, 1000), at(1140, 2560)]);
        // Going south, east is to the left.
        assert_eq!(c.cues.iter().map(|c| c.turn).collect::<Vec<_>>(), [Turn::SlightLeft]);
        assert_eq!(phrase(&c.cues[0], Some(40.0), Units::Metric), "In 40 metres, keep left.");
    }

    #[test]
    fn a_staggered_crossing_is_no_turn() {
        let f = town(&[
            ("path", "", &[(1000, 100), (1000, 1000)]),
            ("minor", "Cross Street", &[(100, 1000), (3000, 1000)]),
            ("path", "", &[(1018, 1000), (1018, 2000)]),
        ]);
        let c = plan(&f, &[at(1000, 200), at(1018, 1900)]);
        assert!(c.cues.is_empty(), "{:?}", c.cues);
        let c = plan(&f, &[at(1000, 200), at(1500, 1000)]);
        assert_eq!(c.cues.len(), 1);
        assert_eq!((c.cues[0].turn, c.cues[0].name.as_str()), (Turn::Left, "Cross Street"));
    }

    #[test]
    fn a_pavement_has_the_name_of_its_street() {
        // About 0.4 metres to a unit: the pavement is 10 metres from the street.
        let f = town(&[
            ("minor", "Mill Lane", &[(100, 1000), (3000, 1000)]),
            ("path", "", &[(1000, 2000), (1000, 1025), (3000, 1025)]),
            ("path", "", &[(1000, 1025), (200, 1025)]),
            ("path", "", &[(2000, 1025), (2000, 2500), (3000, 2500)]),
            ("path", "", &[(2000, 2500), (1500, 2500)]),
        ]);
        let words = |from, to| -> Vec<String> {
            plan(&f, &[from, to]).cues.iter().map(|c| phrase(c, None, Units::Metric)).collect()
        };
        assert_eq!(words(at(1000, 1900), at(1900, 1025)), ["Turn right onto Mill Lane."]);
        assert_eq!(words(at(1200, 1025), at(2900, 2500)), ["Turn right.", "Turn left."], "away from all streets");
    }

    #[test]
    fn a_street_that_turns_is_not_named_again() {
        let f = town(&[
            ("minor", "Mill Lane", &[(100, 1000), (1000, 1000), (1000, 2000)]),
            ("minor", "High Street", &[(1000, 1000), (3000, 1000)]),
        ]);
        let c = plan(&f, &[at(200, 1000), at(1000, 1900)]);
        assert_eq!(c.cues.iter().map(|c| phrase(c, None, Units::Metric)).collect::<Vec<_>>(), ["Turn right."]);
        let c = plan(&f, &[at(1000, 1900), at(2900, 1000)]);
        assert_eq!(phrase(&c.cues[0], None, Units::Metric), "Turn right onto High Street.");
    }

    #[test]
    fn turning_back_is_said() {
        let c = plan(&grid(), &[at(400, 600), at(900, 600), at(400, 600)]);
        assert_eq!(c.cues.iter().map(|c| c.turn).collect::<Vec<_>>(), [Turn::UTurn]);
    }

    #[test]
    fn a_line_from_a_file_has_its_corners() {
        let a = at(1000, 1000);
        let b = a.moved(0.0, 500.0);
        let c = b.moved(90.0, 300.0);
        let mut course = Course::new("", Sport::Run, [a, b, c, c.moved(110.0, 300.0)].map(|p| (p, None)));
        from_line(&mut course);
        assert_eq!(course.cues.len(), 1);
        assert_eq!(course.cues[0].turn, Turn::Right);
        assert!((course.cues[0].dist - 500.0).abs() < 15.0);
        let mut short = Course::new("", Sport::Run, [(a, None)]);
        from_line(&mut short);
        assert!(short.cues.is_empty());
    }

    #[test]
    fn distances_are_round() {
        let m = |v| spoken(v, Units::Metric);
        assert_eq!(
            [m(23.0), m(87.0), m(212.0), m(1000.0), m(1840.0)],
            ["20 metres", "90 metres", "200 metres", "1 kilometre", "1.8 kilometres"]
        );
        assert_eq!(spoken(60.0, Units::Imperial), "200 feet");
        assert_eq!(spoken(1609.0, Units::Imperial), "1 mile");
    }
}
