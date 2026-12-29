// SPDX-License-Identifier: Apache-2.0
//! Goes along a course with a stream of positions: how far it is, what comes next, and whether
//! somebody has left the way.

use paceborne_core::{geo::Pos, track::climb};
use paceborne_formats::course::{Course, Cue};
use paceborne_map::tile::between;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The cue with this number comes in some metres.
    Soon { cue: usize, meters: f64 },
    /// The cue is here.
    Now { cue: usize },
    /// The way was left. `back` is the nearest place on it.
    Off { meters: f64, back: Pos, bearing: f64 },
    /// On the way again, perhaps farther along.
    Back,
    /// The end is reached.
    Finished,
}

/// Where somebody is on the course.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Metres from the start and to the end.
    pub done: f64,
    pub left: f64,
    /// Metres of climb to the end. Nothing when the course has no heights.
    pub up: Option<f64>,
    /// Metres beside the way.
    pub beside: f64,
    pub is_off: bool,
    /// The number of the next cue and the metres to it.
    pub next: Option<(usize, f64)>,
}

#[derive(Clone, Debug)]
pub struct Follower {
    course: Course,
    at: f64,
    started: bool,
    finished: bool,
    off: bool,
    /// Seconds of the first position beside the way.
    off_since: Option<f64>,
    last: Option<(f64, Pos)>,
    /// How much of each cue was said: 1 for soon, 2 for now.
    said: Vec<u8>,
    beside: f64,
    speed: f64,
}

/// A place on the course: metres beside it, metres along it, and where.
#[derive(Clone, Copy, Debug)]
struct Hit {
    beside: f64,
    along: f64,
    pos: Pos,
}

/// Farther than this many metres, plus what the satellites are unsure of, is off the way.
const WIDE: f64 = 30.0;
/// And for this many seconds, so that one wrong position does not count.
const PATIENCE: f64 = 6.0;

impl Follower {
    pub fn new(course: Course) -> Follower {
        let said = vec![0; course.cues.len()];
        Follower {
            course,
            at: 0.0,
            started: false,
            finished: false,
            off: false,
            off_since: None,
            last: None,
            said,
            beside: 0.0,
            speed: 0.0,
        }
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    pub fn cue(&self, i: usize) -> Option<&Cue> {
        self.course.cues.get(i)
    }

    /// The nearest place between two distances. Where the course passes a place more than once, the
    /// next pass after the present place counts, which keeps the order on a way out and back.
    fn likely(&self, pos: Pos, from: f64, to: f64) -> Option<Hit> {
        self.search(pos, from, to, |along| {
            let ahead = along - self.at;
            if ahead < 0.0 {
                (ahead * -0.5).min(30.0)
            } else {
                (ahead * 0.02).min(8.0)
            }
        })
    }

    fn nearest(&self, pos: Pos, from: f64, to: f64) -> Option<Hit> {
        self.search(pos, from, to, |_| 0.0)
    }

    /// The place with the least sum of the metres beside it and of `dislike`, which gets the metres
    /// along the course.
    fn search(&self, pos: Pos, from: f64, to: f64, dislike: impl Fn(f64) -> f64) -> Option<Hit> {
        let places = &self.course.places;
        let first = places.partition_point(|p| p.dist < from).saturating_sub(1);
        let mut best: Option<(f64, Hit)> = None;
        for w in places[first..].windows(2) {
            if w[0].dist > to {
                break;
            }
            let end = w[1].pos.flat(w[0].pos);
            let p = pos.flat(w[0].pos);
            let long = end.0 * end.0 + end.1 * end.1;
            let t = if long > 0.0 { ((p.0 * end.0 + p.1 * end.1) / long).clamp(0.0, 1.0) } else { 0.0 };
            let along = w[0].dist + (w[1].dist - w[0].dist) * t;
            if along < from || along > to {
                continue;
            }
            let beside = (p.0 - end.0 * t).hypot(p.1 - end.1 * t);
            let sum = beside + dislike(along);
            if best.is_none_or(|b| sum < b.0) {
                best = Some((sum, Hit { beside, along, pos: between(w[0].pos, w[1].pos, t) }));
            }
        }
        best.map(|b| b.1)
    }

    /// One position with its time in seconds and how sure it is in metres.
    pub fn update(&mut self, t: f64, pos: Pos, accuracy: f64) -> Vec<News> {
        let mut news = Vec::new();
        if self.finished || self.course.places.len() < 2 {
            return news;
        }
        let long = self.course.meters();
        let wide = WIDE + accuracy.clamp(0.0, 40.0);
        let (dt, moved) = self.last.map_or((0.0, 0.0), |(s, p)| ((t - s).max(0.0), p.distance(pos)));
        self.last = Some((t, pos));

        // First where it can be from the last place on, then anywhere.
        let reach = moved * 1.5 + 60.0 + dt.min(60.0) * 2.0;
        let near =
            if self.started && !self.off { self.likely(pos, (self.at - 40.0).max(0.0), self.at + reach) } else { None };
        let hit = match near.filter(|h| h.beside <= wide) {
            Some(hit) => Some(hit),
            None if self.started && !self.off => near,
            None => {
                let ahead = self.likely(pos, (self.at - 200.0).max(0.0), long);
                let any = self.likely(pos, 0.0, long);
                // Going on ahead is likelier than going back.
                match (ahead, any) {
                    (Some(a), Some(b)) if a.beside <= wide || a.beside <= b.beside + 5.0 => Some(a),
                    (_, any) => any,
                }
            }
        };
        let Some(hit) = hit else { return news };
        self.beside = hit.beside;

        if hit.beside <= if self.off { wide * 0.7 } else { wide } {
            self.off_since = None;
            if self.off {
                self.off = false;
                news.push(News::Back);
            }
            // Metres a second along the course, which does not jump about like single positions.
            if self.started && dt > 0.0 && hit.along >= self.at {
                let now = ((hit.along - self.at) / dt).min(25.0);
                self.speed += (now - self.speed) * (dt / 15.0).min(1.0);
            }
            self.started = true;
            // A short way back is noise.
            if hit.along > self.at || self.at - hit.along > 25.0 || self.at == 0.0 {
                self.at = hit.along;
            }
        } else if self.started {
            let since = *self.off_since.get_or_insert(t);
            if !self.off && t - since >= PATIENCE {
                self.off = true;
                let back = self.nearest(pos, 0.0, long).unwrap_or(hit);
                news.push(News::Off { meters: back.beside, back: back.pos, bearing: pos.bearing(back.pos) });
            }
            return news;
        } else {
            return news;
        }

        // Early enough to hear it out: about 25 s before, at least 40 m.
        let soon = (self.speed * 25.0).clamp(40.0, 300.0);
        let now = (self.speed * 4.0).clamp(12.0, 50.0);
        for (i, cue) in self.course.cues.iter().enumerate() {
            let left = cue.dist - self.at;
            if left < -20.0 {
                self.said[i] = 2;
            } else if left <= now && self.said[i] < 2 {
                self.said[i] = 2;
                news.push(News::Now { cue: i });
            } else if left <= soon && left > now && self.said[i] < 1 {
                self.said[i] = 1;
                news.push(News::Soon { cue: i, meters: left });
            }
        }
        if long - self.at < 15.0 && self.started && long > 50.0 {
            self.finished = true;
            news.push(News::Finished);
        }
        news
    }

    pub fn progress(&self) -> Progress {
        let next = self
            .course
            .cues
            .iter()
            .enumerate()
            .find(|(_, c)| c.dist > self.at + 1.0)
            .map(|(i, c)| (i, c.dist - self.at));
        Progress {
            done: self.at,
            left: (self.course.meters() - self.at).max(0.0),
            up: self.up(),
            beside: self.beside,
            is_off: self.off,
            next,
        }
    }

    fn up(&self) -> Option<f64> {
        let ahead = &self.course.places[self.course.places.partition_point(|p| p.dist < self.at)..];
        let known = ahead.iter().filter(|p| p.alt.is_some()).count();
        // Steps below three metres are noise of the heights.
        (known > ahead.len() / 2)
            .then(|| climb(ahead.iter().filter_map(|p| p.alt).map(f64::from), 3.0).map(|(up, _)| up))
            .flatten()
    }

    /// The place to come back to: a little ahead of the nearest one, so that nobody runs back for
    /// nothing. A router finds the way to it.
    pub fn rejoin(&self, pos: Pos) -> Option<Pos> {
        let long = self.course.meters();
        let hit = self.nearest(pos, self.at, long).or_else(|| self.nearest(pos, 0.0, long))?;
        let want = (hit.along + hit.beside * 0.5).min(long);
        let i = self.course.places.partition_point(|p| p.dist < want).clamp(1, self.course.places.len() - 1);
        let (a, b) = (self.course.places[i - 1], self.course.places[i]);
        let part = if b.dist > a.dist { (want - a.dist) / (b.dist - a.dist) } else { 0.0 };
        Some(between(a.pos, b.pos, part.clamp(0.0, 1.0)))
    }

    /// Goes on with a new way to the end, such as one from `rejoin` on.
    pub fn replace(&mut self, course: Course) {
        *self = Follower { last: self.last, speed: self.speed, ..Follower::new(course) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paceborne_core::sport::Sport;
    use paceborne_formats::course::Turn;

    const HOME: Pos = Pos { lat: -48.9, lon: -12.3 };

    /// 500 m north, then 500 m east.
    fn corner() -> Course {
        let b = HOME.moved(0.0, 500.0);
        let mut c = Course::new("", Sport::Run, [HOME, b, b.moved(90.0, 500.0)].map(|p| (p, None)));
        c.add_cue(Cue { pos: b, turn: Turn::Right, ..Cue::default() });
        c
    }

    /// Runs along `line` at 3 m/s with some noise and collects the news with the seconds.
    fn run(f: &mut Follower, line: &[Pos], from: f64) -> Vec<(f64, News)> {
        let mut out = Vec::new();
        let mut t = from;
        for w in line.windows(2) {
            let long = w[0].distance(w[1]);
            let mut d = 0.0;
            while d < long {
                let noise = f64::from((t as i32 * 7919) % 13) - 6.0;
                let p = between(w[0], w[1], d / long).moved(f64::from((t as i32 * 31) % 360), noise);
                out.extend(f.update(t, p, 6.0).into_iter().map(|n| (t, n)));
                d += 3.0;
                t += 1.0;
            }
        }
        out
    }

    #[test]
    fn announces_a_turn_twice_and_the_end_once() {
        let c = corner();
        let line: Vec<Pos> = c.places.iter().map(|p| p.pos).collect();
        let mut f = Follower::new(c);
        let news = run(&mut f, &line, 0.0);
        let kinds: Vec<&News> = news.iter().map(|n| &n.1).collect();
        assert_eq!(kinds.len(), 3, "{news:?}");
        assert!(matches!(kinds[0], News::Soon { cue: 0, meters } if (40.0..=130.0).contains(meters)));
        assert!(matches!(kinds[1], News::Now { cue: 0 }));
        assert!((news[1].0 - 163.0).abs() < 8.0);
        assert_eq!(*kinds[2], News::Finished);
        assert!(f.progress().left < 20.0);
    }

    #[test]
    fn climb_that_is_left() {
        let places = [5.0, 45.0, 20.0, 50.0, 10.0];
        let hills = places.iter().enumerate().map(|(i, a)| (HOME.moved(0.0, i as f64 * 200.0), Some(*a)));
        let mut f = Follower::new(Course::new("", Sport::Run, hills));
        assert_eq!(f.progress().up, Some(70.0));
        f.update(0.0, HOME, 5.0);
        run(&mut f, &[HOME, HOME.moved(0.0, 300.0)], 1.0);
        assert_eq!(f.progress().up, Some(30.0));
        assert_eq!(Follower::new(corner()).progress().up, None);
    }

    #[test]
    fn notices_a_missed_turn_and_the_way_back() {
        let c = corner();
        let b = c.places[1].pos;
        let mut f = Follower::new(c);
        // On at the corner for 200 m, then across to the course again.
        let wrong = b.moved(0.0, 200.0);
        let back = b.moved(90.0, 250.0);
        let news = run(&mut f, &[HOME, b, wrong, back, b.moved(90.0, 500.0)], 0.0);
        let off = news.iter().find(|n| matches!(n.1, News::Off { .. })).unwrap();
        assert!((172.0..200.0).contains(&off.0), "{off:?}");
        let News::Off { meters, bearing, .. } = off.1 else { panic!() };
        assert!((30.0..80.0).contains(&meters) && (bearing - 180.0).abs() < 25.0, "{off:?}");
        assert_eq!(news.iter().filter(|n| n.1 == News::Back).count(), 1);
        assert_eq!(news.last().unwrap().1, News::Finished);
        let ahead = Follower::new(corner()).rejoin(wrong).unwrap();
        assert!(ahead.distance(b) < 120.0);
    }

    #[test]
    fn out_and_back_keeps_the_order() {
        let far = HOME.moved(0.0, 600.0);
        let mut c = Course::new("", Sport::Run, [HOME, far, HOME].map(|p| (p, None)));
        c.cues.push(Cue { pos: far, dist: 600.0, turn: Turn::UTurn, ..Cue::default() });
        let mut f = Follower::new(c);
        let news = run(&mut f, &[HOME, HOME.moved(0.0, 300.0)], 0.0);
        assert!(news.is_empty(), "{news:?}");
        assert!((f.progress().done - 300.0).abs() < 20.0, "{:?}", f.progress());
        let news = run(&mut f, &[HOME.moved(0.0, 300.0), far, HOME], 100.0);
        assert_eq!(news.last().unwrap().1, News::Finished);
        assert!(!news.iter().any(|n| matches!(n.1, News::Off { .. })));
    }

    #[test]
    fn begins_in_the_middle() {
        let mut f = Follower::new(corner());
        assert!(f.update(0.0, HOME.moved(180.0, 900.0), 5.0).is_empty(), "not there yet");
        assert_eq!(f.progress().done, 0.0);
        f.update(500.0, HOME.moved(0.0, 200.0), 5.0);
        assert!((f.progress().done - 200.0).abs() < 1.0);
        assert_eq!(f.progress().next.map(|n| n.1.round()), Some(300.0));
        assert!(Follower::new(Course::default()).update(0.0, HOME, 5.0).is_empty());
    }
}
