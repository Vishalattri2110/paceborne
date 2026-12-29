// SPDX-License-Identifier: Apache-2.0
//! The account archive of Garmin: the original FIT files in inner archives, and JSON files with
//! names, days and nights. FIT files lead, the JSON files fill the holes.

use super::{all_bytes, base, file, seen::Seen, table::from_wall, Item, Sink, Zone};
use crate::{
    names,
    raw::Build,
    reading::Kind,
    time,
    twin::is_same,
    zip::{Entry, Zip},
    Reading, Recording, Result, Sleep,
};
use paceborne_core::track::Summary;
use serde_json::Value;
use std::io::{Read, Seek};

const SOURCE: &str = "garmin-export";

fn get(v: &Value, key: &str) -> Option<f64> {
    v.get(key)?.as_f64()
}

/// Days are written as text, or inside of an object in older archives.
fn day(v: &Value) -> Option<i64> {
    let d = v.get("calendarDate")?;
    time::local(d.as_str().or_else(|| d.get("date")?.as_str())?)
}

fn activities(v: &Value) -> Vec<Recording> {
    let lists = v.as_array().into_iter().flatten().filter_map(|o| o.get("summarizedActivitiesExport")?.as_array());
    lists.flatten().filter_map(activity).collect()
}

/// Times are in milliseconds, distances and heights in centimetres. The energy is left out,
/// because its unit is not written anywhere.
fn activity(v: &Value) -> Option<Recording> {
    let start = get(v, "startTimeGmt").or(get(v, "beginTimestamp"))? as i64;
    let long = get(v, "duration").unwrap_or(0.0) / 1000.0;
    let said = Summary {
        meters: get(v, "distance").unwrap_or(0.0) / 100.0,
        moving_s: get(v, "movingDuration").map(|d| d / 1000.0).filter(|d| *d > 0.0).unwrap_or(long),
        elapsed_s: get(v, "elapsedDuration").map(|d| d / 1000.0).unwrap_or(long).max(long),
        ascent: get(v, "elevationGain").map(|h| h / 100.0),
        descent: get(v, "elevationLoss").map(|h| h / 100.0),
        avg_heart: get(v, "avgHr"),
        max_heart: get(v, "maxHr"),
        avg_power: get(v, "avgPower"),
        steps: get(v, "steps").map(|s| s as u32),
        ..Summary::default()
    };
    let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("");
    let offset = get(v, "startTimeLocal").map(|l| ((l as i64 - start) / 60_000) as i32);
    Build {
        sport: names::sport_like(text("activityType")),
        name: text("name").into(),
        note: text("description").into(),
        origin: "Garmin".into(),
        start_ms: Some(start),
        offset_min: offset.filter(|o| o.abs() <= 900),
        said,
        ..Build::default()
    }
    .finish()
}

pub fn json(name: &str, data: &[u8], zone: &Zone, sink: &mut Sink) -> Result<bool> {
    let name = base(name);
    let is = |part: &str| name.contains(part);
    if !(is("summarizedActivities") || is("sleepData") || is("UDSFile") || is("userBioMetrics")) {
        return Ok(false);
    }
    let v: Value = serde_json::from_slice(data).map_err(crate::damaged)?;
    if is("summarizedActivities") {
        activities(&v).into_iter().for_each(|r| sink(Item::Recording(Box::new(r))));
        return Ok(true);
    }
    for v in v.as_array().into_iter().flatten() {
        if is("sleepData") {
            // Only the length of each stage is given and not when it was, so the stages stay away.
            let at = |key: &str| Some(time::iso(v.get(key)?.as_str()?)?.ms);
            let times = at("sleepStartTimestampGMT").zip(at("sleepEndTimestampGMT"));
            let night = times.and_then(|(a, b)| Sleep::new(a, b, Vec::new(), SOURCE));
            night.into_iter().for_each(|s| sink(Item::Sleep(s)));
            continue;
        }
        let Some(start) = day(v).map(|ms| from_wall(ms, zone)) else { continue };
        let list: &[(&str, Kind, f64, i64)] = if is("UDSFile") {
            &[
                ("totalSteps", Kind::Steps, 1.0, 86_400_000),
                ("totalDistanceMeters", Kind::Distance, 1.0, 86_400_000),
                ("activeKilocalories", Kind::ActiveEnergy, 1.0, 86_400_000),
                ("totalKilocalories", Kind::TotalEnergy, 1.0, 86_400_000),
                ("restingHeartRate", Kind::RestingHeart, 1.0, 0),
            ]
        } else {
            &[("weight", Kind::Weight, 0.001, 0), ("vo2Max", Kind::Vo2Max, 1.0, 0)]
        };
        for (key, kind, factor, long) in list {
            let value = v.get(*key).and_then(|x| x.as_f64().or_else(|| get(x, key)));
            let r = value.and_then(|x| Reading::new(*kind, start, start + long, x * factor, SOURCE));
            r.into_iter().for_each(|r| sink(Item::Reading(r)));
        }
    }
    Ok(true)
}

pub fn read<R: Read + Seek>(zip: &mut Zip<R>, list: &[Entry], zone: &Zone, sink: &mut Sink) -> Result<()> {
    // Names of activities stand only in the JSON files.
    let mut named: Vec<Recording> = Vec::new();
    for e in list.iter().filter(|e| base(&e.name).contains("summarizedActivities")) {
        match all_bytes(&mut zip.read(e)?).and_then(|d| serde_json::from_slice(&d).map_err(crate::damaged)) {
            Ok(v) => named.extend(activities(&v)),
            Err(err) => sink(Item::Problem(format!("{}: {err}", base(&e.name)))),
        }
    }
    let mut seen = Seen::default();
    let is_json = |e: &Entry| e.name.to_ascii_lowercase().ends_with(".json");
    let mut done = 0;
    for form in [false, true] {
        seen.next_form();
        for e in list.iter().filter(|e| is_json(e) == form && !e.name.contains("summarizedActivities")) {
            done += 1;
            sink(Item::Progress(done, list.len()));
            file(zip, e, zone, &mut |mut item| {
                if let Item::Recording(r) = &mut item {
                    if let Some(n) = named.iter().find(|n| is_same(&n.activity, &r.activity)) {
                        r.activity.name = n.activity.name.clone();
                        r.activity.note = n.activity.note.clone();
                    }
                }
                if seen.is_new(&item, zone) {
                    sink(item);
                }
            });
        }
    }
    for r in named {
        let item = Item::Recording(Box::new(r));
        if seen.is_new(&item, zone) {
            sink(item);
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
        fit, raw,
        reading::Kind,
    };
    use paceborne_core::sport::Sport;

    #[test]
    fn files_lead_and_tables_fill() {
        let t = raw::tests::START;
        let inner = zip(&[("me_1.fit", &fit::write(&raw::tests::sample())), ("me_2.fit", b"junk")]);
        let summary = format!(
            r#"[{{"summarizedActivitiesExport":[
            {{"activityId":1,"name":"Harbour run","activityType":"running","startTimeGmt":{t}.0,"startTimeLocal":{}.0,"duration":899000.0,"elapsedDuration":960000.0,"distance":270000.0}},
            {{"activityId":2,"name":"Lifting","activityType":"strength_training","startTimeGmt":{}.0,"duration":1800000.0,"avgHr":101}}]}}]"#,
            t - 3_600_000,
            t + 86_400_000
        );
        let day = r#"[{"calendarDate":"2026-05-01","totalSteps":8000,"restingHeartRate":51,"totalKilocalories":2300.0},{"calendarDate":{"date":"2026-05-02"},"totalSteps":9000}]"#;
        let night = r#"[{"calendarDate":"2026-05-01","sleepStartTimestampGMT":"2026-04-30T22:00:00.0","sleepEndTimestampGMT":"2026-05-01T05:30:00.0","deepSleepSeconds":3600}]"#;
        let data = zip(&[
            ("DI_CONNECT/DI-Connect-Uploaded-Files/UploadedFiles_0-_Part1.zip", &inner),
            ("DI_CONNECT/DI-Connect-Fitness/me_0_summarizedActivities.json", summary.as_bytes()),
            ("DI_CONNECT/DI-Connect-Aggregator/UDSFile_2026-05-01.json", day.as_bytes()),
            ("DI_CONNECT/DI-Connect-Wellness/2026_sleepData.json", night.as_bytes()),
            ("DI_CONNECT/DI-Connect-User/user_profile.json", b"{}"),
        ]);
        let f = read_all("g.zip", &data, UTC).unwrap();
        assert_eq!(f.recordings.len(), 2);
        assert_eq!((f.recordings[0].points.len(), f.recordings[0].activity.name.as_str()), (901, "Harbour run"));
        let b = &f.recordings[1].activity;
        assert_eq!((b.sport, b.summary.moving_s, b.summary.avg_heart), (Sport::Strength, 1800.0, Some(101.0)));
        let steps: Vec<_> = f.readings.iter().filter(|r| r.kind == Kind::Steps).map(|r| r.value).collect();
        assert_eq!((steps, f.sleeps[0].asleep_min()), (vec![8000.0, 9000.0], 450.0));
    }
}
