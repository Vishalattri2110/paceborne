// SPDX-License-Identifier: Apache-2.0
//! GPX 1.1 (www.topografix.com/GPX/1/1), with the usual additions for heart rate, cadence, power
//! and temperature.

use crate::{
    course::{Course, Cue, Turn},
    damaged, names,
    raw::{temperature_at, Build, Raw},
    time,
    xml::{number, walk, Attrs, Visit, Writer},
    Error, Found, Recording, Result,
};
use paceborne_core::{geo::Pos, sport::Sport};
use std::io::BufRead;

/// Our own part, so that a file we wrote keeps the measured distance.
const OWN: &str = "https://github.com/ericcurtin/paceborne/gpx/1";

#[derive(Default)]
struct Way {
    cue: Cue,
    alt: Option<f64>,
    raw: Raw,
}

#[derive(Default)]
struct Reader {
    is_gpx: bool,
    creator: String,
    title: String,
    about: String,
    build: Build,
    kind: String,
    point: Way,
    /// Points of a track without times.
    plain: Vec<(Pos, Option<f32>)>,
    cues: Vec<Cue>,
    marks: Vec<Cue>,
    break_next: bool,
    out: Found,
}

fn is_point(name: &str) -> bool {
    matches!(name, "trkpt" | "rtept" | "wpt")
}

impl Visit for Reader {
    fn open(&mut self, path: &[String], attrs: &Attrs) -> Result<()> {
        let name = path[path.len() - 1].as_str();
        if path.len() == 1 {
            self.is_gpx = name == "gpx";
            self.creator = attrs.get("creator").unwrap_or("").into();
            return if self.is_gpx { Ok(()) } else { Err(Error::NotA("GPX")) };
        }
        match name {
            "trk" | "rte" => {
                self.build = Build { origin: self.creator.clone(), ..Build::default() };
                self.kind.clear();
                self.plain.clear();
                self.cues.clear();
                self.break_next = false;
            }
            "trkseg" => self.break_next = !self.build.raws.is_empty(),
            _ if is_point(name) => {
                let (lat, lon) = (attrs.number("lat"), attrs.number("lon"));
                let pos = lat.zip(lon).map(|(lat, lon)| Pos::new(lat, lon));
                self.point = Way { raw: Raw { pos, ..Raw::default() }, ..Way::default() };
            }
            _ => {}
        }
        Ok(())
    }

    fn close(&mut self, path: &[String], text: &str) -> Result<()> {
        let name = path[path.len() - 1].as_str();
        let within =
            path.iter().rev().skip(1).find(|p| is_point(p) || matches!(p.as_str(), "trk" | "rte" | "metadata"));
        match within.map(String::as_str) {
            Some("metadata") => match name {
                "name" => self.title = text.into(),
                "desc" => self.about = text.into(),
                _ => {}
            },
            Some("trk" | "rte") if !is_point(name) => match name {
                "name" => self.build.name = text.into(),
                "desc" => self.build.note = text.into(),
                "cmt" if self.build.note.is_empty() => self.build.note = text.into(),
                "type" => self.kind = text.into(),
                _ => {}
            },
            Some(_) if !is_point(name) => self.detail(name, text),
            _ => {}
        }
        match name {
            "trkpt" => self.end_track_point(),
            "rtept" => self.end_route_point(),
            "wpt" => {
                if let Some(cue) = self.cue() {
                    self.marks.push(cue);
                }
            }
            "trk" => self.end_track(),
            "rte" => self.end_route(),
            _ => {}
        }
        Ok(())
    }
}

impl Reader {
    fn detail(&mut self, name: &str, text: &str) {
        let p = &mut self.point;
        match name {
            "ele" => p.alt = number(text),
            "time" => p.raw.ms = time::iso(text).map_or(0, |t| t.ms),
            "hr" | "heartrate" => p.raw.heart = number(text),
            "cad" | "cadence" => p.raw.cadence = number(text),
            "power" | "PowerInWatts" | "watts" => p.raw.power = number(text),
            "atemp" | "temp" => p.raw.temp = number(text),
            "speed" => p.raw.speed = number(text),
            "distance" => p.raw.dist = number(text),
            "name" => p.cue.name = text.into(),
            "desc" | "cmt" if p.cue.note.is_empty() => p.cue.note = text.into(),
            "sym" | "type" if p.cue.turn == Turn::Note => p.cue.turn = Turn::from_name(text),
            _ => {}
        }
    }

    fn end_track_point(&mut self) {
        let mut raw = self.point.raw;
        raw.alt = self.point.alt;
        if let Some(pos) = raw.pos.filter(|p| p.is_valid()) {
            self.plain.push((pos, raw.alt.map(|a| a as f32)));
        }
        if raw.ms != 0 {
            raw.gap = std::mem::take(&mut self.break_next);
            self.build.raws.push(raw);
        }
    }

    fn cue(&mut self) -> Option<Cue> {
        let pos = self.point.raw.pos.filter(|p| p.is_valid())?;
        Some(Cue { pos, ..std::mem::take(&mut self.point.cue) })
    }

    fn end_route_point(&mut self) {
        if let Some(cue) = self.cue() {
            self.plain.push((cue.pos, self.point.alt.map(|a| a as f32)));
            if !cue.name.is_empty() || cue.turn != Turn::Note {
                self.cues.push(cue);
            }
        }
    }

    fn sport(&self) -> Sport {
        if self.kind.is_empty() {
            Sport::Run
        } else {
            names::sport_like(&self.kind)
        }
    }

    fn end_track(&mut self) {
        let mut build = std::mem::take(&mut self.build);
        build.sport = self.sport();
        if build.raws.len() * 2 >= self.plain.len() && build.raws.len() > 1 {
            self.out.recordings.extend(build.finish());
            return;
        }
        self.build = build;
        self.end_route();
    }

    fn end_route(&mut self) {
        let build = std::mem::take(&mut self.build);
        let mut course = Course::new(&build.name, self.sport(), std::mem::take(&mut self.plain));
        course.note = build.note;
        for cue in std::mem::take(&mut self.cues) {
            course.add_cue(cue);
        }
        if course.places.len() > 1 {
            self.out.courses.push(course);
        }
    }

    fn finish(mut self) -> Found {
        // Places outside of a way belong to the way that passes them.
        for mark in self.marks {
            let near = |c: &Course| {
                c.places.iter().map(|p| p.pos.distance(mark.pos)).min_by(f64::total_cmp).unwrap_or(f64::MAX)
            };
            let best = self.out.courses.iter_mut().map(|c| (near(c), c)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, course)) = best.filter(|(d, _)| *d < 300.0) {
                let mut alone = Course { places: std::mem::take(&mut course.places), ..Course::default() };
                alone.add_cue(mark);
                course.places = alone.places;
                course.cues.append(&mut alone.cues);
                course.sort_cues();
            }
        }
        if let ([only], []) = (&mut self.out.recordings[..], &self.out.courses[..]) {
            fill(&mut only.activity.name, &self.title);
            fill(&mut only.activity.note, &self.about);
        }
        if let ([], [only]) = (&self.out.recordings[..], &mut self.out.courses[..]) {
            fill(&mut only.name, &self.title);
            fill(&mut only.note, &self.about);
        }
        self.out
    }
}

fn fill(text: &mut String, with: &str) {
    if text.is_empty() {
        *text = with.into();
    }
}

pub fn read(from: impl BufRead) -> Result<Found> {
    let mut reader = Reader::default();
    walk(from, &mut reader)?;
    if !reader.is_gpx {
        return Err(damaged("no GPX inside"));
    }
    reader.finish().or_empty()
}

fn begin() -> Writer {
    let mut w = Writer::new();
    w.open(
        "gpx",
        &[
            ("version", "1.1"),
            ("creator", "Paceborne"),
            ("xmlns", "http://www.topografix.com/GPX/1/1"),
            ("xmlns:gpxtpx", "http://www.garmin.com/xmlschemas/TrackPointExtension/v1"),
            ("xmlns:pace", OWN),
        ],
    );
    w
}

fn place(pos: Pos) -> [String; 2] {
    [format!("{:.7}", pos.lat), format!("{:.7}", pos.lon)]
}

fn some(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

/// Fails for an activity without positions, because every point of a GPX file has one.
pub fn write(recording: &Recording) -> Result<String> {
    let (a, points) = (&recording.activity, &recording.points);
    if points.iter().filter(|p| p.pos.is_some()).count() < 2 {
        return Err(Error::NoPositions);
    }
    let mut w = begin();
    w.open("metadata", &[]);
    w.maybe("name", some(&a.name));
    w.text("time", time::write(a.start_ms));
    w.close();
    w.open("trk", &[]);
    w.maybe("name", some(&a.name));
    w.maybe("desc", some(&a.note));
    w.text("type", a.sport.key());
    w.open("trkseg", &[]);
    for (i, p) in points.iter().enumerate() {
        let Some(pos) = p.pos else { continue };
        let paused = !p.moving && i > 0;
        // Of a pause only its last point is kept, as the start of the next part.
        if paused && points.get(i + 1).is_some_and(|n| !n.moving) {
            continue;
        }
        if paused {
            w.close();
            w.open("trkseg", &[]);
        }
        let [lat, lon] = place(pos);
        w.open("trkpt", &[("lat", &lat), ("lon", &lon)]);
        w.maybe("ele", p.alt.map(|a| format!("{a:.1}")));
        w.text("time", time::write(a.start_ms + i64::from(p.t)));
        w.open("extensions", &[]);
        w.maybe("power", p.power);
        let temp = temperature_at(a, p.t);
        if p.heart.is_some() || p.cadence.is_some() || temp.is_some() {
            w.open("gpxtpx:TrackPointExtension", &[]);
            w.maybe("gpxtpx:atemp", temp);
            w.maybe("gpxtpx:hr", p.heart);
            w.maybe("gpxtpx:cad", p.cadence.map(|c| if a.sport.has_steps() { c.div_ceil(2) } else { c }));
            w.close();
        }
        w.text("pace:distance", format!("{:.2}", p.dist));
        w.close();
        w.close();
    }
    Ok(w.finish())
}

/// The way as a track, which every program follows, and the cues as places.
pub fn write_course(course: &Course) -> String {
    let mut w = begin();
    w.open("metadata", &[]);
    w.maybe("name", some(&course.name));
    w.close();
    for cue in &course.cues {
        let [lat, lon] = place(cue.pos);
        w.open("wpt", &[("lat", &lat), ("lon", &lon)]);
        w.maybe("name", some(&cue.name));
        w.maybe("desc", some(&cue.note));
        w.text("sym", cue.turn.name());
        w.close();
    }
    w.open("trk", &[]);
    w.maybe("name", some(&course.name));
    w.maybe("desc", some(&course.note));
    w.text("type", course.sport.key());
    w.open("trkseg", &[]);
    for p in &course.places {
        let [lat, lon] = place(p.pos);
        w.open("trkpt", &[("lat", &lat), ("lon", &lon)]);
        w.maybe("ele", p.alt.map(|a| format!("{a:.1}")));
        w.close();
    }
    w.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{course, raw};

    #[test]
    fn an_activity_comes_back() {
        let r = raw::tests::sample();
        let found = read(write(&r).unwrap().as_bytes()).unwrap();
        let back = &found.recordings[0];
        let (a, b) = (&r.activity, &back.activity);
        assert_eq!((&a.name, &a.note, a.sport, a.start_ms), (&b.name, &b.note, b.sport, b.start_ms));
        assert_eq!((b.summary.meters, b.summary.elapsed_s, b.summary.moving_s), (2700.0, 960.0, 899.0));
        assert_eq!(a.extra, b.extra);
        assert_eq!(b.origin, "Paceborne");
        assert_eq!(back.points.len(), r.points.len());
        let (p, q) = (&r.points[500], &back.points[500]);
        assert_eq!((p.heart, p.cadence, p.power, p.t), (q.heart, q.cadence, q.power, q.t));
        assert!(p.pos.unwrap().distance(q.pos.unwrap()) < 0.1);
    }

    #[test]
    fn reads_what_other_programs_write() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx creator="Some Watch" version="1.1" xmlns="http://www.topografix.com/GPX/1/1" xmlns:ns3="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">
 <metadata><time>2026-05-01T08:00:00.000Z</time></metadata>
 <trk><name>Out &amp; about</name><type>cycling</type><trkseg>
  <trkpt lat="-48.90" lon="-12.30"><ele>10.2</ele><time>2026-05-01T08:00:00.000Z</time><extensions><power>210</power><ns3:TrackPointExtension><ns3:atemp>14.0</ns3:atemp><ns3:hr>121</ns3:hr><ns3:cad>85</ns3:cad></ns3:TrackPointExtension></extensions></trkpt>
  <trkpt lat="-48.90" lon="-12.299"><ele>10.4</ele><time>2026-05-01T08:00:10.000Z</time><extensions><power>220</power><ns3:TrackPointExtension><ns3:hr>125</ns3:hr><ns3:cad>87</ns3:cad></ns3:TrackPointExtension></extensions></trkpt>
 </trkseg></trk></gpx>"#;
        let found = read(text.as_bytes()).unwrap();
        let r = &found.recordings[0];
        assert_eq!((r.activity.sport, r.activity.title()), (Sport::Ride, "Out & about".into()));
        assert_eq!((r.points[1].heart, r.points[1].cadence, r.points[1].power), (Some(125), Some(87), Some(220)));
        assert!((r.activity.summary.meters - 73.0).abs() < 1.0, "{}", r.activity.summary.meters);
    }

    #[test]
    fn a_course_comes_back() {
        let c = course::tests::sample();
        let found = read(write_course(&c).as_bytes()).unwrap();
        let back = &found.courses[0];
        assert_eq!((&back.name, &back.note, back.places.len()), (&c.name, &c.note, 20));
        assert_eq!(back.cues.len(), 2);
        assert_eq!((back.cues[0].turn, back.cues[1].note.as_str()), (Turn::Right, "Cold"));
        assert!((back.cues[0].dist - 500.0).abs() < 1.0);
        assert!(found.recordings.is_empty());
    }

    #[test]
    fn a_route_with_named_points_gives_cues() {
        let text = r#"<gpx version="1.1"><rte><name>R</name>
            <rtept lat="-48.9" lon="-12.3"/><rtept lat="-48.9" lon="-12.29"><name>Bridge</name><sym>Left</sym></rtept>
            <rtept lat="-48.89" lon="-12.29"/></rte></gpx>"#;
        let c = &read(text.as_bytes()).unwrap().courses[0];
        assert_eq!((c.places.len(), c.cues.len(), c.cues[0].turn), (3, 1, Turn::Left));
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(matches!(read(&b"<kml></kml>"[..]), Err(Error::NotA("GPX"))));
        assert!(matches!(read(&b"<gpx></gpx>"[..]), Err(Error::Empty)));
        assert!(matches!(read(&b"<gpx><trk>"[..]), Err(Error::Damaged(_))));
        assert!(read(&b""[..]).is_err());
        assert!(matches!(write(&Recording::default()), Err(Error::NoPositions)));
    }
}
