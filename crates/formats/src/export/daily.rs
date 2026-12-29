// SPDX-License-Identifier: Apache-2.0
//! An archive with "Daily activity metrics": tables for each day in steps of 15 minutes, sessions
//! in JSON ("All Sessions"), activities as TCX, and single values in "All Data".

use super::{all_bytes, base, file, in_folder, seen::Seen, table::Table, track, Item, Sink, Zone};
use crate::{
    names,
    raw::Build,
    reading::{Kind, Stage, StageKind},
    time,
    zip::{Entry, Zip},
    Reading, Result, Sleep,
};
use paceborne_core::track::Summary;
use serde_json::Value;
use std::io::{Read, Seek};

const SOURCE: &str = "daily-export";

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

pub fn csv(name: &str, data: &[u8], _zone: &Zone, sink: &mut Sink) -> Result<bool> {
    let Some(day) = base(name).strip_suffix(".csv").filter(|d| time::day(d).is_some()) else { return Ok(false) };
    let table = Table::read(data)?;
    if !table.has("start time") || !table.has("end time") {
        return Ok(false);
    }
    let columns = [
        ("step count", Kind::Steps),
        ("distance (m)", Kind::Distance),
        ("calories (kcal)", Kind::TotalEnergy),
        ("average heart rate (bpm)", Kind::HeartRate),
        ("move minutes count", Kind::ActiveMinutes),
        ("average weight (kg)", Kind::Weight),
    ];
    for row in table.rows() {
        // The table has the time of day with its zone, the name of the file has the day.
        let at = |name| Some(time::iso(&format!("{day}T{}", row.text(name)?))?.ms);
        let Some((start, mut end)) = at("start time").zip(at("end time")) else { continue };
        if end <= start {
            end += 86_400_000;
        }
        for (column, kind) in columns {
            if let Some(r) = row.number(column).and_then(|v| Reading::new(kind, start, end, v, SOURCE)) {
                sink(Item::Reading(r));
            }
        }
    }
    Ok(true)
}

pub fn json(_name: &str, data: &[u8], zone: &Zone, sink: &mut Sink) -> Result<bool> {
    let v: Value = serde_json::from_slice(data).map_err(crate::damaged)?;
    if v.get("fitnessActivity").is_some() {
        session(&v, zone).into_iter().for_each(sink);
        return Ok(true);
    }
    let Some(points) = v.get("Data Points").and_then(Value::as_array) else { return Ok(false) };
    let mut stages = Vec::new();
    for p in points {
        let nanos = |key| p.get(key).and_then(number).map(|n| (n / 1e6) as i64);
        let Some((start, end)) = nanos("startTimeNanos").zip(nanos("endTimeNanos")) else { continue };
        let value = p.get("fitValue").and_then(|f| f.get(0)?.get("value"));
        let value = value.and_then(|v| number(v.get("fpVal").or(v.get("intVal"))?));
        let Some(value) = value else { continue };
        let kind = match text(p, "dataTypeName").unwrap_or("").trim_start_matches("com.google.") {
            "weight" => Kind::Weight,
            "body.fat.percentage" => Kind::BodyFat,
            "height" => Kind::Height,
            "heart_rate.bpm" => Kind::HeartRate,
            "oxygen_saturation" => Kind::Oxygen,
            "hydration" => Kind::Water,
            "sleep.segment" => {
                let kind = match value as i64 {
                    1 | 3 => StageKind::Awake,
                    2 => StageKind::Asleep,
                    4 => StageKind::Light,
                    5 => StageKind::Deep,
                    6 => StageKind::Rem,
                    _ => continue,
                };
                stages.push(Stage { kind, start_ms: start, end_ms: end });
                continue;
            }
            _ => return Ok(true),
        };
        let value = if kind == Kind::Water { value * 1000.0 } else { value };
        if let Some(r) = Reading::new(kind, start, end, value, SOURCE) {
            sink(Item::Reading(r));
        }
    }
    nights(stages, SOURCE).into_iter().for_each(|s| sink(Item::Sleep(s)));
    Ok(true)
}

/// Whether a path is from such an archive. The folder above can have any name.
pub fn is_part(path: &str) -> bool {
    let single = base(path).starts_with("raw_com.") || base(path).starts_with("derived_com.");
    path.contains("Daily activity metrics")
        || in_folder(path, "All Sessions")
        || (in_folder(path, "All Data") && single)
}

/// Joins stages to nights. More than an hour without any begins a new one.
pub fn nights(mut stages: Vec<Stage>, source: &str) -> Vec<Sleep> {
    stages.sort_by_key(|s| s.start_ms);
    let mut groups: Vec<Vec<Stage>> = Vec::new();
    let mut end = i64::MIN;
    for s in stages {
        match groups.last_mut() {
            Some(g) if s.start_ms - end <= 3_600_000 => g.push(s),
            _ => groups.push(vec![s]),
        }
        end = if groups.last().is_some_and(|g| g.len() == 1) { s.end_ms } else { end.max(s.end_ms) };
    }
    let make = |g: Vec<Stage>| {
        let (start, end) = (g[0].start_ms, g.iter().map(|s| s.end_ms).max()?);
        Sleep::new(start, end, g, source)
    };
    groups.into_iter().filter_map(make).collect()
}

fn session(v: &Value, zone: &Zone) -> Option<Item> {
    let (start, end) = (time::iso(text(v, "startTime")?)?.ms, time::iso(text(v, "endTime")?)?.ms);
    let seconds = (end - start) as f64 / 1000.0;
    let name = text(v, "fitnessActivity")?;
    if name.contains("sleep") {
        return Sleep::new(start, end, Vec::new(), SOURCE).map(Item::Sleep);
    }
    let metric = |name: &str| {
        let list = v.get("aggregate")?.as_array()?;
        let m = list.iter().find(|m| text(m, "metricName").is_some_and(|n| n.contains(name)))?;
        number(m.get("floatValue").or(m.get("intValue"))?)
    };
    let said = Summary {
        meters: metric("distance").unwrap_or(0.0),
        moving_s: text(v, "duration").and_then(|d| d.trim_end_matches('s').parse().ok()).unwrap_or(seconds),
        elapsed_s: seconds,
        kcal: metric("calories"),
        steps: metric("step_count").map(|s| s as u32),
        ..Summary::default()
    };
    let build = Build {
        sport: names::sport_like(name),
        origin: super::ACCOUNT.into(),
        start_ms: Some(start),
        offset_min: Some(zone(start)),
        said,
        ..Build::default()
    };
    build.finish().map(|r| Item::Recording(Box::new(r)))
}

pub fn read<R: Read + Seek>(zip: &mut Zip<R>, list: &[Entry], zone: &Zone, sink: &mut Sink) -> Result<()> {
    let mut seen = Seen::default();
    let ends = |e: &Entry, with: &str| e.name.to_ascii_lowercase().ends_with(with);
    // Activities with points first, then sessions for those that have none.
    let (tracks, rest): (Vec<_>, Vec<_>) = list.iter().partition(|e| ends(e, ".tcx"));
    let mut done = 0;
    for e in tracks {
        done += 1;
        sink(Item::Progress(done, list.len()));
        match all_bytes(&mut zip.read(e)?).and_then(|d| track(&d)) {
            Ok(found) => {
                for mut r in found.recordings {
                    // The kind of sport stands at the end of the name: ..._PT32M_Running.tcx
                    let name = base(&e.name).trim_end_matches(".tcx").rsplit('_').next().unwrap_or("");
                    r.activity.sport = names::sport(name).unwrap_or(r.activity.sport);
                    let item = Item::Recording(Box::new(r));
                    if seen.is_new(&item, zone) {
                        sink(item);
                    }
                }
            }
            Err(crate::Error::Empty) => {}
            Err(err) => sink(Item::Problem(format!("{}: {err}", base(&e.name)))),
        }
    }
    for e in rest {
        done += 1;
        sink(Item::Progress(done, list.len()));
        // "All Data" has each value from every app again; only the joined streams are read.
        let wanted = !e.name.contains("All Data") || base(&e.name).contains("merge");
        let daily =
            e.name.contains("Daily activity metrics") && time::day(base(&e.name).trim_end_matches(".csv")).is_some();
        if wanted && (ends(e, ".json") || daily) {
            file(zip, e, zone, &mut |item| {
                if seen.is_new(&item, zone) {
                    sink(item);
                }
            });
        }
    }
    sink(Item::Progress(list.len(), list.len()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        export::{
            read_all,
            tests::{zip, UTC},
        },
        raw,
        reading::Kind,
        tcx,
    };
    use paceborne_core::sport::Sport;

    #[test]
    fn reads_days_sessions_and_values() {
        let run = tcx::write(&raw::tests::sample());
        let session = |name: &str, day: &str| {
            format!(
                r#"{{"fitnessActivity":"{name}","startTime":"2026-05-0{day}T08:00:00Z","endTime":"2026-05-0{day}T08:16:00Z","duration":"900s","aggregate":[{{"metricName":"com.google.distance.delta","floatValue":2690.0}},{{"metricName":"com.google.step_count.delta","intValue":2500}}]}}"#
            )
        };
        let ns = |ms: i64| ms * 1_000_000;
        let t = 1_777_622_400_000;
        let weight = format!(
            r#"{{"Data Source":"x","Data Points":[{{"fitValue":[{{"value":{{"fpVal":74.5}}}}],"startTimeNanos":{0},"endTimeNanos":{0},"dataTypeName":"com.google.weight"}}]}}"#,
            ns(t)
        );
        let part = |a: i64, b: i64, k: i64| {
            format!(
                r#"{{"fitValue":[{{"value":{{"intVal":{k}}}}}],"startTimeNanos":{},"endTimeNanos":{},"dataTypeName":"com.google.sleep.segment"}}"#,
                ns(t + a * 60_000),
                ns(t + b * 60_000)
            )
        };
        let sleep = format!(r#"{{"Data Points":[{},{},{}]}}"#, part(0, 60, 4), part(60, 90, 5), part(600, 630, 2));
        let data = zip(&[
            ("Archive/Movement/Daily activity metrics/2026-05-01.csv", b"Start time,End time,Move Minutes count,Calories (kcal),Distance (m),Step count,Average weight (kg)\n08:00:00.000+02:00,08:15:00.000+02:00,5,30.5,700.25,900,\n23:45:00.000+02:00,00:00:00.000+02:00,,,,20,\n"),
            ("Archive/Movement/Daily activity metrics/Daily activity metrics.csv", b"Date,Step count\n2026-05-01,920\n"),
            ("Archive/Movement/Activities/2026-05-01T08_00_00Z_PT16M_Running.tcx", run.as_bytes()),
            ("Archive/Movement/All Sessions/a.json", session("running", "1").as_bytes()),
            ("Archive/Movement/All Sessions/b.json", session("walking", "2").as_bytes()),
            ("Archive/Movement/All Data/derived_com.google.weight_merge.json", weight.as_bytes()),
            ("Archive/Movement/All Data/raw_com.google.weight_app.json", weight.as_bytes()),
            ("Archive/Movement/All Data/derived_com.google.sleep.segment_merged.json", sleep.as_bytes()),
        ]);
        let f = read_all("t.zip", &data, UTC).unwrap();
        let steps: Vec<_> = f.readings.iter().filter(|r| r.kind == Kind::Steps).collect();
        assert_eq!(steps.iter().map(|r| r.value).collect::<Vec<_>>(), [900.0, 20.0]);
        assert_eq!((steps[0].start_ms, steps[1].end_ms - steps[1].start_ms), (t - 7_200_000, 900_000));
        assert_eq!(f.readings.iter().filter(|r| r.kind == Kind::Weight).count(), 1);
        assert_eq!((f.sleeps.len(), f.sleeps[0].stages.len(), f.sleeps[0].asleep_min()), (2, 2, 90.0));
        assert_eq!(f.recordings.len(), 2, "the run counts once");
        assert_eq!((f.recordings[0].activity.sport, f.recordings[0].points.len()), (Sport::Run, 901));
        assert_eq!((f.recordings[1].activity.sport, f.recordings[1].activity.summary.steps), (Sport::Walk, Some(2500)));
    }

    #[test]
    fn the_folder_above_can_have_any_name() {
        let walk = r#"{"fitnessActivity":"walking","startTime":"2026-05-02T08:00:00Z","endTime":"2026-05-02T08:16:00Z","duration":"900s"}"#;
        let day = b"Start time,End time,Step count\n08:00:00.000Z,08:15:00.000Z,900\n";
        for above in ["", "x/", "Folder nobody knows/Ünbekannt/"] {
            let data = zip(&[
                (&format!("{above}All Sessions/a.json"), walk.as_bytes()),
                (&format!("{above}Daily activity metrics/2026-05-01.csv"), day),
                (
                    &format!("{above}Daily activity metrics/Daily activity metrics.csv"),
                    b"Date,Step count\n2026-05-01,900\n",
                ),
            ]);
            let f = read_all("a.zip", &data, UTC).unwrap();
            assert_eq!((f.recordings.len(), f.readings.len()), (1, 1), "{above}: the table of all days is not added");
            let data = zip(&[(&format!("{above}All Sessions/a.json"), walk.as_bytes())]);
            assert_eq!(read_all("a.zip", &data, UTC).unwrap().recordings.len(), 1);
        }
    }
}
