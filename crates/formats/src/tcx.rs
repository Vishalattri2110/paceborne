// SPDX-License-Identifier: Apache-2.0
//! Training Center XML, version 2: activities with laps, and courses with turn cues.

use crate::{
    course::{Course, Cue, Turn},
    damaged, names,
    raw::{Build, Raw, RawLap},
    time,
    xml::{number, walk, Attrs, Visit, Writer},
    Error, Found, Recording, Result,
};
use paceborne_core::{
    geo::Pos,
    sport::Sport,
    track::{Lap, Summary},
};
use std::io::BufRead;

const OWN: &str = "https://github.com/ericcurtin/paceborne/tcx/1";

#[derive(Default)]
struct Total {
    seconds: f64,
    meters: f64,
    kcal: f64,
}

#[derive(Default)]
struct Reader {
    build: Build,
    lap: RawLap,
    lap_said: Total,
    said: Total,
    point: Raw,
    lat: Option<f64>,
    lon: Option<f64>,
    tracks_in_lap: usize,
    break_next: bool,
    cue: Cue,
    cues: Vec<Cue>,
    is_tcx: bool,
    out: Found,
}

impl Visit for Reader {
    fn open(&mut self, path: &[String], attrs: &Attrs) -> Result<()> {
        let name = path[path.len() - 1].as_str();
        if path.len() == 1 {
            self.is_tcx = name == "TrainingCenterDatabase";
            return if self.is_tcx { Ok(()) } else { Err(Error::NotA("TCX")) };
        }
        match name {
            "Activity" | "Course" => {
                let sport = names::sport_like(attrs.get("Sport").unwrap_or("run"));
                self.build = Build { sport, ..Build::default() };
                self.said = Total::default();
                self.cues.clear();
                self.break_next = false;
            }
            "Lap" => {
                let from = attrs.get("StartTime").and_then(time::iso);
                if self.build.laps.is_empty() {
                    self.build.start_ms = from.map(|t| t.ms);
                    self.build.offset_min = from.and_then(|t| t.offset_min);
                }
                self.lap = RawLap { from_ms: from.map_or(0, |t| t.ms), ..RawLap::default() };
                self.lap_said = Total::default();
                self.tracks_in_lap = 0;
            }
            "Track" => {
                self.tracks_in_lap += 1;
                // A new lap goes on at once, a second track inside of a lap comes after a pause.
                self.break_next = self.tracks_in_lap > 1;
            }
            "Trackpoint" => (self.point, self.lat, self.lon) = Default::default(),
            "CoursePoint" => (self.cue, self.lat, self.lon) = Default::default(),
            _ => {}
        }
        Ok(())
    }

    fn close(&mut self, path: &[String], text: &str) -> Result<()> {
        let name = path[path.len() - 1].as_str();
        let up = path.iter().rev().nth(1).map_or("", String::as_str);
        let has = |name: &str| path.iter().any(|p| p == name);
        match name {
            "LatitudeDegrees" => self.lat = number(text),
            "LongitudeDegrees" => self.lon = number(text),
            "Trackpoint" => self.end_point(),
            "CoursePoint" => {
                self.cue.pos = self.pos().unwrap_or_default();
                let cue = std::mem::take(&mut self.cue);
                if cue.pos.is_valid() {
                    self.cues.push(cue);
                }
            }
            "Lap" => self.end_lap(),
            "Activity" => {
                let mut build = std::mem::take(&mut self.build);
                // Laps may leave out the last metres, the samples do not.
                let far = build.raws.iter().filter_map(|r| r.dist).fold(0.0, f64::max);
                build.said = Summary {
                    meters: self.said.meters.max(far),
                    // Then their time is too short as well, and the samples give it.
                    moving_s: if far > self.said.meters + 20.0 { 0.0 } else { self.said.seconds },
                    kcal: Some(self.said.kcal),
                    ..Summary::default()
                };
                self.out.recordings.extend(build.finish());
            }
            "Course" => self.end_course(),
            _ if has("Trackpoint") => self.point_value(name, up, text),
            _ if up == "CoursePoint" => match name {
                "Name" => self.cue.name = text.into(),
                "PointType" => self.cue.turn = Turn::from_name(text),
                "Notes" => self.cue.note = text.into(),
                _ => {}
            },
            _ if up == "Lap" => match name {
                "TotalTimeSeconds" => self.lap_said.seconds = number(text).unwrap_or(0.0).max(0.0),
                "DistanceMeters" => self.lap_said.meters = number(text).unwrap_or(0.0).max(0.0),
                "Calories" => self.lap_said.kcal = number(text).unwrap_or(0.0).max(0.0),
                "TriggerMethod" => self.lap.by_hand = text == "Manual",
                "Notes" => self.lap.label = text.into(),
                _ => {}
            },
            "Value" if up == "AverageHeartRateBpm" => self.lap.avg_heart = number(text),
            "AvgWatts" => self.lap.avg_power = number(text),
            _ if up == "Activity" || up == "Course" => match name {
                "Notes" => self.build.note = text.into(),
                "Name" => self.build.name = text.into(),
                "Id" if self.build.start_ms.is_none() => self.build.start_ms = time::iso(text).map(|t| t.ms),
                _ => {}
            },
            "Name" if up == "Creator" => self.build.origin = text.into(),
            "Sport" if up == "Extensions" => self.build.sport = names::sport(text).unwrap_or(self.build.sport),
            "Title" if up == "Extensions" => self.build.name = text.into(),
            _ => {}
        }
        Ok(())
    }
}

impl Reader {
    fn pos(&self) -> Option<Pos> {
        self.lat.zip(self.lon).map(|(lat, lon)| Pos::new(lat, lon)).filter(|p| p.is_valid())
    }

    fn point_value(&mut self, name: &str, up: &str, text: &str) {
        let p = &mut self.point;
        match name {
            "Time" => p.ms = time::iso(text).map_or(0, |t| t.ms),
            "AltitudeMeters" => p.alt = number(text),
            "DistanceMeters" => p.dist = number(text),
            "Value" if up == "HeartRateBpm" => p.heart = number(text),
            "Cadence" | "RunCadence" => p.cadence = number(text),
            "Watts" => p.power = number(text),
            "Speed" => p.speed = number(text),
            _ => {}
        }
    }

    fn end_point(&mut self) {
        let mut p = self.point;
        p.pos = self.pos();
        p.gap = std::mem::take(&mut self.break_next) && !self.build.raws.is_empty();
        // Courses often carry no times, and only their places count.
        self.build.raws.push(p);
    }

    fn end_lap(&mut self) {
        let mut lap = std::mem::take(&mut self.lap);
        let said = &self.lap_said;
        self.said.seconds += said.seconds;
        self.said.meters += said.meters;
        self.said.kcal += said.kcal;
        lap.moving_s = Some(said.seconds).filter(|s| *s > 0.0);
        lap.meters = Some(said.meters).filter(|m| *m > 0.0);
        self.build.laps.push(lap);
    }

    fn end_course(&mut self) {
        let build = std::mem::take(&mut self.build);
        let ways = build.raws.iter().filter_map(|r| Some((r.pos?, r.alt.map(|a| a as f32))));
        let mut course = Course::new(&build.name, build.sport, ways);
        course.note = build.note;
        for cue in std::mem::take(&mut self.cues) {
            course.add_cue(cue);
        }
        if course.places.len() > 1 {
            self.out.courses.push(course);
        }
    }
}

pub fn read(from: impl BufRead) -> Result<Found> {
    let mut reader = Reader::default();
    walk(from, &mut reader)?;
    if !reader.is_tcx {
        return Err(damaged("no TCX inside"));
    }
    reader.out.or_empty()
}

fn begin() -> Writer {
    let mut w = Writer::new();
    w.open(
        "TrainingCenterDatabase",
        &[
            ("xmlns", "http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2"),
            ("xmlns:x", "http://www.garmin.com/xmlschemas/ActivityExtension/v2"),
            ("xmlns:pace", OWN),
        ],
    );
    w
}

/// The format only knows two sports by name. Our own part keeps the real one.
fn kind(sport: Sport) -> &'static str {
    if sport.is_run() {
        "Running"
    } else if sport.is_ride() {
        "Biking"
    } else {
        "Other"
    }
}

fn position(w: &mut Writer, pos: Option<Pos>) {
    if let Some(pos) = pos {
        w.open("Position", &[]);
        w.text("LatitudeDegrees", format!("{:.7}", pos.lat));
        w.text("LongitudeDegrees", format!("{:.7}", pos.lon));
        w.close();
    }
}

pub fn write(recording: &Recording) -> String {
    let (a, points) = (&recording.activity, &recording.points);
    let s = &a.summary;
    let whole = Lap {
        to: (s.elapsed_s * 1000.0) as u32,
        moving_s: s.moving_s,
        meters: s.meters,
        avg_heart: s.avg_heart.map(|h| h as f32),
        ..Lap::default()
    };
    let laps = if a.laps.is_empty() { std::slice::from_ref(&whole) } else { &a.laps[..] };
    let mut w = begin();
    w.open("Activities", &[]);
    w.open("Activity", &[("Sport", kind(a.sport))]);
    w.text("Id", time::write(a.start_ms));
    let mut at = 0;
    for (i, lap) in laps.iter().enumerate() {
        let share = if s.moving_s > 0.0 { lap.moving_s / s.moving_s } else { 0.0 };
        w.open("Lap", &[("StartTime", &time::write(a.start_ms + i64::from(lap.from)))]);
        w.text("TotalTimeSeconds", format!("{:.3}", lap.moving_s));
        w.text("DistanceMeters", format!("{:.2}", lap.meters));
        w.text("Calories", (s.kcal.unwrap_or(0.0) * share).round());
        if let Some(h) = lap.avg_heart {
            w.open("AverageHeartRateBpm", &[]);
            w.text("Value", h.round());
            w.close();
        }
        w.text("Intensity", "Active");
        w.text("TriggerMethod", if lap.by_hand { "Manual" } else { "Distance" });
        let last = i + 1 == laps.len();
        let end = points[at..].iter().position(|p| p.t > lap.to && !last).map_or(points.len(), |n| at + n);
        track(&mut w, recording, at..end);
        at = end;
        w.maybe("Notes", (!lap.label.is_empty()).then_some(&lap.label));
        w.close();
    }
    w.maybe("Notes", (!a.note.is_empty()).then_some(&a.note));
    w.open("Extensions", &[]);
    w.text("pace:Sport", a.sport.key());
    w.maybe("pace:Title", (!a.name.is_empty()).then_some(&a.name));
    w.finish()
}

fn track(w: &mut Writer, recording: &Recording, range: std::ops::Range<usize>) {
    let (a, points) = (&recording.activity, &recording.points);
    let first = range.start;
    if range.is_empty() {
        return;
    }
    w.open("Track", &[]);
    for i in range {
        let p = &points[i];
        let paused = !p.moving && i > 0;
        if paused && points.get(i + 1).is_some_and(|n| !n.moving) {
            continue;
        }
        if paused && i > first {
            w.close();
            w.open("Track", &[]);
        }
        w.open("Trackpoint", &[]);
        w.text("Time", time::write(a.start_ms + i64::from(p.t)));
        position(w, p.pos);
        w.maybe("AltitudeMeters", p.alt.map(|a| format!("{a:.1}")));
        w.text("DistanceMeters", format!("{:.2}", p.dist));
        if let Some(h) = p.heart {
            w.open("HeartRateBpm", &[]);
            w.text("Value", h);
            w.close();
        }
        w.maybe("Cadence", p.cadence.filter(|_| !a.sport.has_steps()));
        w.open("Extensions", &[]);
        w.open("x:TPX", &[]);
        w.maybe("x:Speed", p.speed.map(|s| format!("{s:.2}")));
        w.maybe("x:RunCadence", p.cadence.filter(|_| a.sport.has_steps()).map(|c| c.div_ceil(2)));
        w.maybe("x:Watts", p.power);
        w.close();
        w.close();
        w.close();
    }
    w.close();
}

pub fn write_course(course: &Course) -> String {
    let speed = if course.sport.is_ride() { 6.0 } else { 2.8 };
    // The format wants a time for every point, so an even pace from a fixed day is used.
    let when = |dist: f64| time::write(1_767_225_600_000 + (dist / speed) as i64 * 1000);
    let mut w = begin();
    w.open("Courses", &[]);
    w.open("Course", &[]);
    // Devices cut or refuse names of more than 15 letters.
    w.text("Name", course.name.chars().take(15).collect::<String>().trim());
    w.open("Lap", &[]);
    w.text("TotalTimeSeconds", (course.meters() / speed).round());
    w.text("DistanceMeters", format!("{:.1}", course.meters()));
    w.text("Intensity", "Active");
    w.close();
    w.open("Track", &[]);
    for p in &course.places {
        w.open("Trackpoint", &[]);
        w.text("Time", when(p.dist));
        position(&mut w, Some(p.pos));
        w.maybe("AltitudeMeters", p.alt.map(|a| format!("{a:.1}")));
        w.text("DistanceMeters", format!("{:.1}", p.dist));
        w.close();
    }
    w.close();
    w.maybe("Notes", (!course.note.is_empty()).then_some(&course.note));
    for cue in &course.cues {
        w.open("CoursePoint", &[]);
        let name = if cue.name.is_empty() { cue.turn.name() } else { &cue.name };
        w.text("Name", name.chars().take(10).collect::<String>().trim());
        w.text("Time", when(cue.dist));
        position(&mut w, Some(cue.pos));
        w.text("PointType", kind_of_turn(cue.turn));
        let long = name.chars().count() > 10;
        let note = [if long { name } else { "" }, &cue.note].join(" ");
        w.maybe("Notes", Some(note.trim()).filter(|n| !n.is_empty()));
        w.close();
    }
    w.open("Extensions", &[]);
    w.text("pace:Sport", course.sport.key());
    w.text("pace:Title", &course.name);
    w.finish()
}

/// The format has fewer kinds than we do.
fn kind_of_turn(turn: Turn) -> &'static str {
    match turn {
        Turn::SlightLeft | Turn::SharpLeft => "Left",
        Turn::SlightRight | Turn::SharpRight => "Right",
        Turn::UTurn => "Generic",
        t => t.name(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{course, raw};

    #[test]
    fn an_activity_comes_back_with_its_laps() {
        let mut r = raw::tests::sample();
        r.activity.sport = Sport::Walk;
        r.activity.laps[1].by_hand = true;
        r.activity.laps[1].label = "Hard 1 of 2".into();
        let found = read(write(&r).as_bytes()).unwrap();
        let back = &found.recordings[0];
        let (a, b) = (&r.activity, &back.activity);
        assert_eq!((&a.name, &a.note, a.sport, a.start_ms), (&b.name, &b.note, b.sport, b.start_ms));
        assert_eq!((b.summary.meters, b.summary.elapsed_s, b.summary.moving_s), (2700.0, 960.0, 899.0));
        assert_eq!(a.laps.len(), b.laps.len());
        for (x, y) in a.laps.iter().zip(&b.laps) {
            assert_eq!((x.from, x.to, x.meters, x.by_hand, &x.label), (y.from, y.to, y.meters, y.by_hand, &y.label));
        }
        assert_eq!(back.points.len(), r.points.len());
        let (p, q) = (&r.points[700], &back.points[700]);
        assert_eq!((p.heart, p.cadence, p.power, p.speed, p.dist), (q.heart, q.cadence, q.power, q.speed, q.dist));
    }

    #[test]
    fn an_indoor_activity_needs_no_positions() {
        let mut r = raw::tests::sample();
        r.points.iter_mut().for_each(|p| p.pos = None);
        let back = read(write(&r).as_bytes()).unwrap();
        assert_eq!(back.recordings[0].activity.summary.meters, 2700.0);
        assert!(back.recordings[0].points.iter().all(|p| p.pos.is_none()));
    }

    #[test]
    fn a_course_comes_back() {
        let c = course::tests::sample();
        let found = read(write_course(&c).as_bytes()).unwrap();
        let back = &found.courses[0];
        assert_eq!((&back.name, &back.note, back.sport, back.places.len()), (&c.name, &c.note, c.sport, 20));
        assert_eq!((back.cues[0].turn, back.cues[0].name.as_str()), (Turn::Right, "Mill Lane"));
        assert!((back.cues[1].dist - 950.0).abs() < 1.0);
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(matches!(read(&b"<gpx></gpx>"[..]), Err(Error::NotA("TCX"))));
        assert!(matches!(read(&b"<TrainingCenterDatabase/>"[..]), Err(Error::Empty)));
        assert!(matches!(read(&b"<TrainingCenterDatabase><Activities>"[..]), Err(Error::Damaged(_))));
    }
}
