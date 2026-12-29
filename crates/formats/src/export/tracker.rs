// SPDX-License-Identifier: Apache-2.0
//! The account archive of a wrist tracker. It has an older form in JSON ("Global Export Data") and a
//! newer one in tables ("Physical Activity_...", "Health Fitness Data_..."), often both for the same
//! days.
//!
//! What the files do not say themselves: times of steps, heart rate and exercises are UTC, those
//! of sleep and weight are on the wall, weight is in pounds and distance in centimetres.

use super::{
    all_bytes, base,
    buckets::Buckets,
    file,
    seen::Seen,
    table::{from_wall, moment, Row, Table},
    track, Item, Sink, Zone,
};
use crate::{
    names,
    raw::Build,
    reading::{Kind, Stage, StageKind},
    time,
    zip::{Entry, Zip},
    Reading, Recording, Result, Sleep,
};
use paceborne_core::track::Summary;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{Read, Seek},
};

const SOURCE: &str = "tracker-export";
const POUND: f64 = 0.453_592_37;

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => crate::xml::number(s),
        _ => None,
    }
}

fn get(v: &Value, key: &str) -> Option<f64> {
    num(v.get(key)?)
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

/// The part of the name before the date or number: `steps` for `steps-2026-05-01.json`.
fn stem(name: &str) -> &str {
    let name = base(name);
    let end = name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len());
    name[..end].trim_end_matches(['-', '_', ' ', '.']).trim_end_matches(".json").trim_end_matches(".csv")
}

#[derive(Deserialize)]
struct Sample {
    #[serde(rename = "dateTime")]
    at: String,
    value: Value,
}

pub fn json(name: &str, data: &[u8], zone: &Zone, sink: &mut Sink) -> Result<bool> {
    let stem = stem(name);
    let sums = match stem {
        "steps" => Some((Kind::Steps, 1.0)),
        "distance" => Some((Kind::Distance, 0.01)),
        "calories" => Some((Kind::TotalEnergy, 1.0)),
        "floors" => Some((Kind::Floors, 1.0)),
        "heart_rate" => Some((Kind::HeartRate, 1.0)),
        _ => None,
    };
    if let Some((kind, factor)) = sums {
        let list: Vec<Sample> = serde_json::from_slice(data).map_err(crate::damaged)?;
        let mut buckets = Buckets::new(kind, SOURCE);
        for s in list {
            let value = if kind == Kind::HeartRate { get(&s.value, "bpm") } else { num(&s.value) };
            if let (Some(ms), Some(v)) = (time::local(&s.at), value) {
                buckets.add(ms, v * factor);
            }
        }
        buckets.finish(sink);
        return Ok(true);
    }
    if !matches!(stem, "resting_heart_rate" | "demographic_vo" | "sleep" | "weight" | "exercise") {
        return Ok(false);
    }
    let list: Vec<Value> = serde_json::from_slice(data).map_err(crate::damaged)?;
    for v in &list {
        match stem {
            "sleep" => sleep(v, zone).into_iter().for_each(|s| sink(Item::Sleep(s))),
            "weight" => weight(v, zone).into_iter().for_each(|r| sink(Item::Reading(r))),
            "exercise" => {
                if let Some((_, r)) = exercise(v, zone) {
                    sink(Item::Recording(Box::new(r)));
                }
            }
            _ => {
                let inner = v.get("value").unwrap_or(v);
                let (kind, key) = if stem == "resting_heart_rate" {
                    (Kind::RestingHeart, "value")
                } else {
                    (Kind::Vo2Max, "demographicVO2Max")
                };
                let ms = text(v, "dateTime").and_then(time::local).map(|ms| from_wall(ms, zone));
                // Days without a value are written as 0, which `Reading` refuses.
                let r = ms.zip(get(inner, key)).and_then(|(ms, x)| Reading::new(kind, ms, ms, x, SOURCE));
                r.into_iter().for_each(|r| sink(Item::Reading(r)));
            }
        }
    }
    Ok(true)
}

fn stage(name: &str) -> Option<StageKind> {
    Some(match name.to_ascii_lowercase().as_str() {
        "wake" | "awake" => StageKind::Awake,
        "restless" => StageKind::Restless,
        "asleep" => StageKind::Asleep,
        "light" => StageKind::Light,
        "deep" => StageKind::Deep,
        "rem" => StageKind::Rem,
        _ => return None,
    })
}

fn sleep(v: &Value, zone: &Zone) -> Option<Sleep> {
    let wall = |key| text(v, key).and_then(time::local);
    let (start, end) = (wall("startTime")?, wall("endTime")?);
    // One zone for the whole night, so that a change of the clock does not cut it.
    let minutes = zone(start);
    let real = |ms: i64| ms - i64::from(minutes) * 60_000;
    let parts = |key: &str| v.get("levels")?.get(key)?.as_array();
    let read = |s: &Value| {
        let from = time::local(text(s, "dateTime")?)?;
        let kind = stage(text(s, "level")?)?;
        Some(Stage { kind, start_ms: real(from), end_ms: real(from + (get(s, "seconds")? * 1000.0) as i64) })
    };
    // Short wakings lie on top of the stages, so they are not put among them.
    let stages = parts("data").map(|l| l.iter().filter_map(read).collect()).unwrap_or_default();
    let mut s = Sleep::new(real(start), real(end), stages, SOURCE)?;
    s.offset_min = Some(minutes);
    s.nap = v.get("mainSleep").and_then(Value::as_bool) == Some(false);
    Some(s)
}

fn weight(v: &Value, zone: &Zone) -> Vec<Reading> {
    let when = text(v, "date").and_then(|d| time::local(&format!("{d} {}", text(v, "time").unwrap_or("00:00:00"))));
    let Some(ms) = when.map(|ms| from_wall(ms, zone)) else { return Vec::new() };
    let origin = text(v, "source").unwrap_or("");
    let make = |kind, value: Option<f64>| Some(Reading::new(kind, ms, ms, value?, SOURCE)?.from(origin));
    [make(Kind::Weight, get(v, "weight").map(|w| w * POUND)), make(Kind::BodyFat, get(v, "fat"))]
        .into_iter()
        .flatten()
        .collect()
}

/// The activity with the number that names its file with points.
fn exercise(v: &Value, zone: &Zone) -> Option<(String, Recording)> {
    let start = text(v, "startTime").and_then(time::local)?;
    let unit = match text(v, "distanceUnit").unwrap_or("Kilometer") {
        "Mile" => 1609.344,
        "Meter" => 1.0,
        _ => 1000.0,
    };
    let said = Summary {
        meters: get(v, "distance").unwrap_or(0.0) * unit,
        moving_s: get(v, "activeDuration").or(get(v, "duration")).unwrap_or(0.0) / 1000.0,
        elapsed_s: get(v, "duration").unwrap_or(0.0) / 1000.0,
        avg_heart: get(v, "averageHeartRate"),
        kcal: get(v, "calories"),
        steps: get(v, "steps").filter(|s| *s > 0.0).map(|s| s as u32),
        ..Summary::default()
    };
    let name = text(v, "activityName").unwrap_or("");
    let build = Build {
        sport: names::sport_like(name),
        origin: v.get("source").and_then(|s| text(s, "name")).unwrap_or(super::ACCOUNT).into(),
        start_ms: Some(start),
        offset_min: Some(zone(start)),
        said,
        ..Build::default()
    };
    let id = v.get("logId").map(|v| v.to_string().trim_matches('"').to_string()).unwrap_or_default();
    Some((id, build.finish()?))
}

/// Tables of the newer form, and the single tables of the older one.
pub fn csv(name: &str, data: &[u8], zone: &Zone, sink: &mut Sink) -> Result<bool> {
    let low = base(name).to_ascii_lowercase();
    let is = |start: &str| low.starts_with(start);
    if is("usersleepstages") {
        // Read together with the nights, see `read`.
        return Ok(true);
    }
    if is("usersleeps") && !is("usersleepscores") {
        nights(data, None)?.into_iter().for_each(|s| sink(Item::Sleep(s)));
        return Ok(true);
    }
    if is("userexercises") {
        for row in Table::read(data)?.rows() {
            user_exercise(&row, zone).into_iter().for_each(|r| sink(Item::Recording(Box::new(r))));
        }
        return Ok(true);
    }
    // The start of the file name, the kind, and a part of the name of the column.
    let list: &[(&str, Kind, &str)] = &[
        ("steps_", Kind::Steps, "steps"),
        ("distance_", Kind::Distance, "metres"),
        ("calories_", Kind::TotalEnergy, "calories"),
        ("floors_", Kind::Floors, "floors"),
        ("heart_rate_variability_", Kind::HeartVariability, "root mean"),
        ("heart_rate_", Kind::HeartRate, "beats per minute"),
        ("daily_resting_heart_rate", Kind::RestingHeart, "beats per minute"),
        ("daily_heart_rate_variability", Kind::HeartVariability, "average heart rate variability"),
        ("daily_oxygen_saturation", Kind::Oxygen, "average percentage"),
        ("daily_respiratory_rate", Kind::Breathing, "breaths per minute"),
        ("demographic_vo2max", Kind::Vo2Max, "vo2max"),
        ("weight", Kind::Weight, "weight grams"),
        ("body_fat", Kind::BodyFat, "body fat"),
        ("daily spo2", Kind::Oxygen, "average_value"),
        ("daily heart rate variability summary", Kind::HeartVariability, "rmssd"),
        ("daily respiratory rate summary", Kind::Breathing, "daily_respiratory_rate"),
        ("stress score", Kind::Stress, "stress_score"),
    ];
    let Some((_, kind, part)) = list.iter().find(|(start, ..)| is(start)) else { return Ok(false) };
    let table = Table::read(data)?;
    let Some(when) = table.place("timestamp").or(table.place("date")) else { return Ok(false) };
    let millis = |n: &str| if n.contains("milli") { 0.001 } else { 1.0 };
    let found = table.names.iter().position(|n| n.contains(part));
    let column = match kind {
        // The unit of distances has changed before, and the name of the column tells it.
        Kind::Distance => table.names.iter().position(|n| n.contains("meter") || n.contains("distance")),
        _ => found.or((table.names.len() > 1).then_some(if when == 0 { 1 } else { 0 })),
    };
    let Some(column) = column else { return Ok(false) };
    let head = table.names[column].as_str();
    let factor = match kind {
        Kind::Distance if head.contains("centi") => 0.01,
        Kind::Distance if head.contains("kilo") => 1000.0,
        Kind::Distance | Kind::Breathing => millis(head),
        Kind::Weight if head.contains("gram") && !head.contains("kilo") => 0.001,
        _ => 1.0,
    };
    let often = matches!(kind, Kind::Steps | Kind::Distance | Kind::TotalEnergy | Kind::Floors | Kind::HeartRate);
    let mut buckets = Buckets::new(*kind, SOURCE);
    for row in table.rows() {
        let Some(ms) = row.at(when).and_then(|t| moment(t, zone)) else { continue };
        let Some(v) = row.at(column).and_then(crate::xml::number).map(|v| v * factor) else { continue };
        if often {
            buckets.origin(row.text("data source").unwrap_or(""));
            buckets.add(ms, v);
        } else if let Some(r) = Reading::new(*kind, ms, ms, v, SOURCE) {
            sink(Item::Reading(r.from(row.text("data source").unwrap_or(""))));
        }
    }
    buckets.finish(sink);
    Ok(true)
}

fn user_exercise(row: &Row, zone: &Zone) -> Option<Recording> {
    let start = moment(row.text("exercise_start")?, zone)?;
    let end = moment(row.text("exercise_end")?, zone)?;
    let both = |a: &str, b: &str| row.number(a).or(row.number(b));
    let seconds = (end - start) as f64 / 1000.0;
    let said = Summary {
        meters: both("tracker_total_distance_mm", "manually_logged_total_distance_mm").unwrap_or(0.0) / 1000.0,
        moving_s: seconds,
        elapsed_s: seconds,
        avg_heart: row.number("tracker_avg_heart_rate"),
        max_heart: row.number("tracker_peak_heart_rate"),
        kcal: both("tracker_total_calories", "manually_logged_total_calories"),
        steps: both("tracker_total_steps", "manually_logged_total_steps").filter(|s| *s > 0.0).map(|s| s as u32),
        ..Summary::default()
    };
    Build {
        sport: names::sport_like(row.text("activity_name").unwrap_or("")),
        origin: super::ACCOUNT.into(),
        start_ms: Some(start),
        offset_min: row.text("utc_offset").and_then(time::offset).or(Some(zone(start))),
        said,
        ..Build::default()
    }
    .finish()
}

/// Nights of the newer form. Their stages stand in a table of their own.
fn nights(data: &[u8], stages: Option<&HashMap<String, Vec<Stage>>>) -> Result<Vec<Sleep>> {
    let utc: &Zone = &|_| 0;
    let read = |row: Row| {
        let (start, end) = (moment(row.text("sleep_start")?, utc)?, moment(row.text("sleep_end")?, utc)?);
        let mine = stages.zip(row.text("sleep_id")).and_then(|(s, id)| s.get(id)).cloned();
        let mut s = Sleep::new(start, end, mine.unwrap_or_default(), SOURCE)?;
        s.offset_min = row.text("start_utc_offset").and_then(time::offset);
        Some(s)
    };
    Ok(Table::read(data)?.rows().filter_map(read).collect())
}

fn stages_by_night(data: &[u8], into: &mut HashMap<String, Vec<Stage>>) -> Result<()> {
    let utc: &Zone = &|_| 0;
    for row in Table::read(data)?.rows() {
        let read = || {
            let kind = stage(row.text("sleep_stage_type")?)?;
            let start_ms = moment(row.text("sleep_stage_start")?, utc)?;
            Some(Stage { kind, start_ms, end_ms: moment(row.text("sleep_stage_end")?, utc)? })
        };
        if let (Some(id), Some(s)) = (row.text("sleep_id"), read()) {
            into.entry(id.into()).or_default().push(s);
        }
    }
    Ok(())
}

pub fn read<R: Read + Seek>(zip: &mut Zip<R>, list: &[Entry], zone: &Zone, sink: &mut Sink) -> Result<()> {
    let mut seen = Seen::default();
    let all = list.len();
    let mut done = 0;
    let bad = |e: &Entry, err: crate::Error| Item::Problem(format!("{}: {err}", base(&e.name)));
    let low = |e: &Entry| e.name.to_ascii_lowercase();
    // First the exercises with their files of points, because the number in the name joins them.
    let tracks: HashMap<&str, &Entry> = list
        .iter()
        .filter(|e| low(e).ends_with(".tcx"))
        .map(|e| (base(&e.name).split('.').next().unwrap_or(""), e))
        .collect();
    let mut used = Vec::new();
    for e in list.iter().filter(|e| low(e).ends_with(".json") && stem(&e.name) == "exercise") {
        done += 1;
        sink(Item::Progress(done, all));
        let data = all_bytes(&mut zip.read(e)?).and_then(|d| serde_json::from_slice(&d).map_err(crate::damaged));
        let exercises: Vec<Value> = match data {
            Ok(list) => list,
            Err(err) => {
                sink(bad(e, err));
                continue;
            }
        };
        for (id, mut r) in exercises.iter().filter_map(|v| exercise(v, zone)) {
            if let Some(t) = tracks.get(id.as_str()) {
                used.push(id);
                match all_bytes(&mut zip.read(t)?).and_then(|d| track(&d)) {
                    Ok(found) => {
                        if let Some(with) = found.recordings.into_iter().next() {
                            let a = r.activity;
                            r = with;
                            (r.activity.sport, r.activity.origin) = (a.sport, a.origin);
                            r.activity.offset_min = a.offset_min;
                            let s = &mut r.activity.summary;
                            (s.kcal, s.steps) = (a.summary.kcal.or(s.kcal), a.summary.steps.or(s.steps));
                            s.avg_heart = s.avg_heart.or(a.summary.avg_heart);
                        }
                    }
                    Err(err) => sink(bad(t, err)),
                }
            }
            let item = Item::Recording(Box::new(r));
            if seen.is_new(&item, zone) {
                sink(item);
            }
        }
    }
    let mut stages = HashMap::new();
    for e in list.iter().filter(|e| low(e).contains("usersleepstages")) {
        if let Err(err) = all_bytes(&mut zip.read(e)?).and_then(|d| stages_by_night(&d, &mut stages)) {
            sink(bad(e, err));
        }
    }
    // Then the older form, then the newer one for the days that are missing.
    let newer = |e: &Entry| !low(e).ends_with(".json");
    for form in [false, true] {
        seen.next_form();
        for e in list.iter().filter(|e| newer(e) == form && stem(&e.name) != "exercise") {
            done += 1;
            sink(Item::Progress(done, all));
            let name = base(&e.name);
            if low(e).ends_with(".tcx") && used.iter().any(|id| name.starts_with(id.as_str())) {
                continue;
            }
            let mut fresh = |item: Item| {
                if seen.is_new(&item, zone) {
                    sink(item);
                }
            };
            let lower = name.to_ascii_lowercase();
            // These tables have no ending in some archives.
            if lower.starts_with("usersleeps") && !lower.starts_with("usersleepst") && !lower.starts_with("usersleepsc")
            {
                match all_bytes(&mut zip.read(e)?).and_then(|d| nights(&d, Some(&stages))) {
                    Ok(list) => list.into_iter().for_each(|s| fresh(Item::Sleep(s))),
                    Err(err) => fresh(bad(e, err)),
                }
            } else if lower.starts_with("userexercises") {
                let result = all_bytes(&mut zip.read(e)?).and_then(|d| csv(name, &d, zone, &mut fresh));
                result.err().into_iter().for_each(|err| fresh(bad(e, err)));
            } else if known(name) || lower.ends_with(".tcx") {
                file(zip, e, zone, &mut fresh);
            }
        }
    }
    sink(Item::Progress(all, all));
    Ok(())
}

/// Whether a path is from such an archive. The folder above can have any name.
pub fn is_part(path: &str) -> bool {
    let name = base(path);
    path.contains("Global Export Data")
        || path.contains("Physical Activity_")
        || path.contains("Health Fitness Data_")
        || ["UserSleeps_", "UserSleepStages_", "UserExercises_", "Daily SpO2 - "].iter().any(|s| name.starts_with(s))
        || ["Daily Heart Rate Variability Summary", "Daily Respiratory Rate Summary"]
            .iter()
            .any(|s| name.starts_with(s))
        || name == "Stress Score.csv"
}

/// The archive also holds questions, badges and settings, which are nothing to import.
fn known(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    let starts = [
        "steps",
        "distance",
        "calories",
        "floors",
        "heart_rate",
        "resting_heart_rate",
        "demographic_vo2",
        "sleep-",
        "weight",
        "body_fat",
        "daily_resting",
        "daily_heart",
        "daily_oxygen",
        "daily_respiratory",
        "daily spo2",
        "daily heart rate variability summary",
        "daily respiratory rate summary",
        "stress score.csv",
    ];
    (low.ends_with(".json") || low.ends_with(".csv")) && starts.iter().any(|s| low.starts_with(s))
}

#[cfg(test)]
mod tests {
    use crate::{
        export::{read_all, tests::zip, Zone},
        raw,
        reading::{Kind, StageKind},
        tcx, Found,
    };
    use paceborne_core::sport::Sport;

    const EAST: &Zone = &|_| 60;
    const T: i64 = 1_777_622_400_000;

    fn values(f: &Found, kind: Kind) -> Vec<(i64, f64)> {
        f.readings
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| ((r.start_ms - T) / 60_000, (r.value * 100.0).round() / 100.0))
            .collect()
    }

    #[test]
    fn reads_the_older_form() {
        let run = tcx::write(&raw::tests::sample());
        let sleep = r#"[{"logId":1,"dateOfSleep":"2026-05-01","startTime":"2026-04-30T23:30:00.000","endTime":"2026-05-01T06:30:00.000","mainSleep":true,
            "levels":{"data":[{"dateTime":"2026-04-30T23:30:00.000","level":"light","seconds":3600},{"dateTime":"2026-05-01T00:30:00.000","level":"deep","seconds":3600},{"dateTime":"2026-05-01T01:30:00.000","level":"wake","seconds":600}],
            "shortData":[{"dateTime":"2026-05-01T00:40:00.000","level":"wake","seconds":60}]}}]"#;
        let exercise = r#"[{"logId":77,"activityName":"Run","averageHeartRate":138,"calories":210,"duration":960000,"activeDuration":899000,"steps":2500,"distance":2.7,"distanceUnit":"Kilometer","startTime":"05/01/26 08:00:00","source":{"name":"Wrist tracker"}},
            {"logId":78,"activityName":"Weights","calories":100,"duration":1800000,"startTime":"05/02/26 08:00:00"}]"#;
        let g = "Archive/Wrist/Global Export Data/";
        let data = zip(&[
            (&format!("{g}steps-2026-05-01.json"), br#"[{"dateTime":"05/01/26 08:00:00","value":"60"},{"dateTime":"05/01/26 08:01:00","value":"40"},{"dateTime":"05/01/26 08:15:00","value":"0"}]"#),
            (&format!("{g}heart_rate-2026-05-01.json"), br#"[{"dateTime":"05/01/26 08:00:05","value":{"bpm":60,"confidence":3}},{"dateTime":"05/01/26 08:00:10","value":{"bpm":64,"confidence":3}}]"#),
            (&format!("{g}resting_heart_rate-2026-05-01.json"), br#"[{"dateTime":"05/01/26 00:00:00","value":{"date":"05/01/26","value":57.5,"error":3}},{"dateTime":"05/02/26 00:00:00","value":{"date":null,"value":0.0,"error":0}}]"#),
            (&format!("{g}weight-2026-05-01.json"), br#"[{"logId":1,"weight":165.3,"bmi":23.1,"fat":18.5,"date":"05/01/26","time":"07:00:00","source":"Scale"}]"#),
            (&format!("{g}sleep-2026-05-01.json"), sleep.as_bytes()),
            (&format!("{g}exercise-0.json"), exercise.as_bytes()),
            (&format!("{g}badge.json"), b"[]"),
            (&format!("{g}distance-2026-05-01.json"), b"[broken"),
            ("Archive/Wrist/Activities/77.tcx", run.as_bytes()),
            ("Archive/Wrist/Physical Activity_Tables/steps_2026-05-01.csv", b"timestamp,steps,data source\n2026-05-01T08:00:00Z,61,Wrist tracker\n2026-05-02T08:00:00Z,9,Wrist tracker\n"),
        ]);
        let f = read_all("archive.zip", &data, EAST).unwrap();
        // The day that both forms have counts once.
        assert_eq!(values(&f, Kind::Steps), [(0, 100.0), (15, 0.0), (1440, 9.0)]);
        assert_eq!(values(&f, Kind::HeartRate), [(0, 62.0)]);
        assert_eq!(values(&f, Kind::RestingHeart), [(-540, 57.5)]);
        assert_eq!(values(&f, Kind::Weight), [(-120, 74.98)]);
        assert_eq!(values(&f, Kind::BodyFat), [(-120, 18.5)]);
        let night = &f.sleeps[0];
        assert_eq!((night.start_ms - T) / 60_000, -570, "22:30 UTC the evening before");
        assert_eq!((night.stages.len(), night.asleep_min(), night.stages[2].kind), (3, 120.0, StageKind::Awake));
        assert_eq!(f.recordings.len(), 2);
        let a = &f.recordings[0];
        assert_eq!(
            (a.points.len(), a.activity.origin.as_str(), a.activity.summary.steps),
            (901, "Wrist tracker", Some(2500))
        );
        assert_eq!(f.recordings[1].activity.sport, Sport::Strength);
        assert_eq!(f.problems.len(), 1, "{:?}", f.problems);
    }

    #[test]
    fn reads_the_newer_form() {
        let h = "Archive/Wrist/Health Fitness Data_Tables/";
        let p = "Archive/Wrist/Physical Activity_Tables/";
        let data = zip(&[
            (&format!("{h}UserSleeps_2026-05-01"), b"sleep_id,sleep_type,minutes_asleep,sleep_start,start_utc_offset,sleep_end\n5,STAGES,120,2026-04-30T22:30:00Z,+01:00,2026-05-01T00:40:00Z\n"),
            (&format!("{h}UserSleepStages_2026-05-01"), b"sleep_id,sleep_stage_type,sleep_stage_start,sleep_stage_end\n5,LIGHT,2026-04-30T22:30:00Z,2026-04-30T23:30:00Z\n5,REM,2026-04-30T23:30:00Z,2026-05-01T00:30:00Z\n5,AWAKE,2026-05-01T00:30:00Z,2026-05-01T00:40:00Z\n"),
            (&format!("{h}UserExercises_2026-05-01.csv"), b"exercise_id,exercise_start,exercise_end,utc_offset,activity_name,tracker_total_distance_mm,tracker_avg_heart_rate,tracker_total_calories\n1,2026-05-01T08:00:00Z,2026-05-01T08:30:00Z,+01:00,Outdoor Bike,12000000,131,250\n"),
            (&format!("{p}distance_2026-05-01.csv"), b"timestamp,millimeters,data source\n2026-05-01T08:00:00Z,70000,Wrist tracker\n"),
            (&format!("{p}daily_resting_heart_rate.csv"), b"timestamp,beats per minute,data source\n2026-05-01T00:00:00Z,58,Wrist tracker\n"),
            (&format!("{p}weight.csv"), b"timestamp,weight grams,data source\n2026-05-01T07:00:00Z,75000,Scale\n"),
            (&format!("{p}daily_respiratory_rate.csv"), b"timestamp,full sleep stats - milli breaths per minute\n2026-05-01T07:00:00Z,14200\n"),
        ]);
        let f = read_all("archive.zip", &data, EAST).unwrap();
        assert_eq!(values(&f, Kind::Distance), [(0, 70.0)]);
        assert_eq!((values(&f, Kind::Weight), values(&f, Kind::RestingHeart)), (vec![(-60, 75.0)], vec![(-480, 58.0)]));
        assert_eq!(values(&f, Kind::Breathing), [(-60, 14.2)]);
        assert_eq!((f.sleeps[0].asleep_min(), f.sleeps[0].offset_min), (120.0, Some(60)));
        let a = &f.recordings[0].activity;
        assert_eq!((a.sport, a.summary.meters, a.summary.moving_s, a.offset_min), (Sport::Ride, 12_000.0, 1800.0, 60));
        assert!(f.problems.is_empty(), "{:?}", f.problems);
    }

    #[test]
    fn the_folder_above_can_have_any_name() {
        let older = br#"[{"dateTime":"05/01/26 08:00:00","value":"60"}]"#;
        let newer = b"timestamp,steps,data source\n2026-05-01T08:00:00Z,61,Wrist tracker\n";
        let night = b"sleep_id,sleep_start,sleep_end\n5,2026-04-30T22:30:00Z,2026-05-01T00:40:00Z\n";
        for above in ["", "x/", "Folder nobody knows/Ünbekannt/"] {
            let data = zip(&[
                (&format!("{above}Physical Activity_Any/steps_2026-05-01.csv"), newer),
                (&format!("{above}Global Export Data/steps-2026-05-01.json"), older),
                (&format!("{above}Health Fitness Data_Any/UserSleeps_2026-05-01"), night),
            ]);
            let f = read_all("a.zip", &data, EAST).unwrap();
            assert_eq!((values(&f, Kind::Steps), f.sleeps.len()), (vec![(0, 60.0)], 1), "{above}: the day counts once");
            for (name, content) in [
                ("Physical Activity_Any/steps_2026-05-01.csv", &newer[..]),
                ("Global Export Data/steps-2026-05-01.json", older),
                ("Health Fitness Data_Any/UserSleeps_2026-05-01", night),
            ] {
                let f = read_all("a.zip", &zip(&[(&format!("{above}{name}"), content)]), EAST).unwrap();
                assert_eq!(f.readings.len() + f.sleeps.len(), 1, "{above}{name}");
            }
        }
    }
}
