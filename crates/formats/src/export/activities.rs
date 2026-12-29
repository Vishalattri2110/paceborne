// SPDX-License-Identifier: Apache-2.0
//! An account archive with a table `activities.csv`, which has one line for each activity, the
//! files that were once uploaded, and routes.

use super::{all_bytes, base, give, table::Table, track, Item, Sink, Zone};
use crate::{
    damaged, names,
    raw::Build,
    time,
    zip::{Entry, Zip},
    Recording, Result,
};
use paceborne_core::track::Summary;
use std::{
    collections::HashMap,
    io::{Read, Seek},
};

/// What the table says about one activity.
struct Line {
    file: Option<String>,
    build: Build,
    commute: bool,
    gear: Option<String>,
    felt: Option<u8>,
}

/// Whether the first line of a table has the columns that are read here.
pub fn has_columns(head: &[u8]) -> bool {
    let line = head.split(|b| *b == b'\n').next().unwrap_or(head);
    let line = String::from_utf8_lossy(line).to_ascii_lowercase();
    ["activity date", "activity type", "elapsed time"].iter().all(|c| line.contains(c))
}

fn lines(data: &[u8], zone: &Zone) -> Result<Vec<Line>> {
    let table = Table::read(data)?;
    if !table.has("activity date") {
        return Err(damaged("activities.csv has other columns than expected. Set the language of the account to English and ask for the archive again"));
    }
    let line = |row: super::table::Row| {
        // The times are UTC, whatever the account says.
        let start = row.text("activity date").and_then(time::local)?;
        let long = row.last_number("elapsed time").unwrap_or(0.0);
        let said = Summary {
            // The first column is rounded and in the unit of the account, the second in metres.
            meters: row.last_number("distance").unwrap_or(0.0),
            moving_s: row.last_number("moving time").unwrap_or(long),
            elapsed_s: long,
            ascent: row.last_number("elevation gain"),
            descent: row.last_number("elevation loss"),
            max_speed: row.last_number("max speed"),
            avg_heart: row.last_number("average heart rate"),
            max_heart: row.last_number("max heart rate"),
            avg_cadence: None,
            avg_power: row.last_number("average watts"),
            max_power: row.last_number("max watts"),
            kcal: row.last_number("calories"),
            ..Summary::default()
        };
        let build = Build {
            sport: names::sport_like(row.text("activity type").unwrap_or("")),
            name: row.text("activity name").unwrap_or("").into(),
            note: row.text("activity description").unwrap_or("").into(),
            origin: super::ACCOUNT.into(),
            start_ms: Some(start),
            offset_min: Some(zone(start)),
            said,
            ..Build::default()
        };
        let yes = |t: &str| matches!(t.to_ascii_lowercase().as_str(), "true" | "1" | "1.0");
        Some(Line {
            file: row.text("filename").map(str::to_string),
            build,
            commute: row.text("commute").is_some_and(yes),
            gear: row.text("activity gear").map(str::to_string),
            felt: row.number("perceived exertion").filter(|f| (1.0..=10.0).contains(f)).map(|f| f.round() as u8),
        })
    };
    Ok(table.rows().filter_map(line).collect())
}

impl Line {
    /// The points of the file with the words and numbers of the table.
    fn join(self, points: Option<Recording>) -> Option<Recording> {
        let mut r = match points {
            Some(mut r) => {
                let a = &mut r.activity;
                a.sport = self.build.sport;
                a.name = self.build.name;
                a.note = self.build.note;
                a.summary.kcal = self.build.said.kcal.filter(|k| *k > 0.0).or(a.summary.kcal);
                r
            }
            None => self.build.finish()?,
        };
        r.activity.commute = self.commute;
        r.activity.gear = self.gear;
        r.activity.felt = self.felt;
        Some(r)
    }
}

pub fn read<R: Read + Seek>(zip: &mut Zip<R>, list: &[Entry], zone: &Zone, sink: &mut Sink) -> Result<()> {
    let table = list.iter().find(|e| base(&e.name) == "activities.csv").ok_or_else(|| damaged("no activities.csv"))?;
    let root = table.name.trim_end_matches("activities.csv");
    let files: HashMap<&str, &Entry> = list.iter().map(|e| (e.name.strip_prefix(root).unwrap_or(&e.name), e)).collect();
    let data = all_bytes(&mut zip.read(table)?)?;
    let lines = lines(&data, zone)?;
    let count = lines.len();
    for (i, line) in lines.into_iter().enumerate() {
        sink(Item::Progress(i, count));
        let entry = line.file.as_deref().and_then(|f| files.get(f));
        let points = match entry {
            Some(e) => match all_bytes(&mut zip.read(e)?).and_then(|d| track(&d)) {
                Ok(found) => found.recordings.into_iter().next(),
                Err(err) => {
                    sink(Item::Problem(format!("{}: {err}", base(&e.name))));
                    None
                }
            },
            None => None,
        };
        if let Some(r) = line.join(points) {
            sink(Item::Recording(Box::new(r)));
        }
    }
    for (name, e) in files.iter().filter(|(n, _)| n.starts_with("routes/")) {
        match all_bytes(&mut zip.read(e)?).and_then(|d| track(&d)) {
            Ok(found) => give(found, sink),
            Err(err) => sink(Item::Problem(format!("{name}: {err}"))),
        }
    }
    sink(Item::Progress(count, count));
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        course,
        export::{
            read_all,
            tests::{gz, zip, UTC},
        },
        fit, gpx, raw,
    };
    use paceborne_core::sport::Sport;

    const TABLE: &str = "Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance,Max Heart Rate,Commute,Activity Gear,Filename,Elapsed Time,Moving Time,Distance,Elevation Gain,Average Heart Rate,Calories,Perceived Exertion
11,\"May 1, 2026, 8:00:00 AM\",\"Hills, hills\",Run,\"two
lines\",960,2.70,146,false,Old shoes,activities/11.fit.gz,960.0,899.0,2700.0,50.0,138.0,210.0,6.0
12,\"May 2, 2026, 5:30:00 PM\",To work,Ride,,1500,8.10,,true,,,1500.0,1400.0,8100.5,,,,
13,\"May 3, 2026, 5:30:00 PM\",Broken,Ride,,1500,8.10,,true,,activities/13.gpx,1500.0,1400.0,8100.5,,,,
";

    #[test]
    fn joins_the_table_and_the_files() {
        let file = gz(&fit::write(&raw::tests::sample()));
        let route = gpx::write_course(&course::tests::sample());
        let data = zip(&[
            ("activities.csv", TABLE.as_bytes()),
            ("activities/11.fit.gz", &file),
            ("activities/13.gpx", b"<gpx><trk>"),
            ("routes/1.gpx", route.as_bytes()),
            ("media/a.jpg", b"x"),
        ]);
        let found = read_all("export_1.zip", &data, UTC).unwrap();
        assert_eq!((found.recordings.len(), found.courses.len(), found.problems.len()), (3, 1, 1));
        let r = &found.recordings[0];
        assert_eq!(
            (r.points.len(), r.activity.name.as_str(), r.activity.note.as_str()),
            (901, "Hills, hills", "two\nlines")
        );
        assert_eq!(
            (r.activity.felt, r.activity.gear.as_deref(), r.activity.summary.kcal),
            (Some(6), Some("Old shoes"), Some(210.0))
        );
        let ride = &found.recordings[1].activity;
        assert_eq!((ride.sport, ride.commute, ride.summary.meters), (Sport::Ride, true, 8100.5));
        assert_eq!(ride.start_ms, 1_777_743_000_000);
        assert!(found.recordings[2].points.is_empty(), "the numbers stay when the file is broken");
    }

    #[test]
    fn an_archive_without_uploaded_files_is_known_by_its_columns() {
        let data = zip(&[("some folder/activities.csv", TABLE.as_bytes()), ("some folder/profile.csv", b"Name\nA\n")]);
        let found = read_all("export.zip", &data, UTC).unwrap();
        assert_eq!((found.recordings.len(), found.recordings[1].activity.summary.meters), (3, 8100.5));
        assert_eq!(found.recordings[1].activity.origin, "Account export");
    }

    #[test]
    fn another_language_is_explained() {
        let data = zip(&[("activities.csv", b"ID,Datum\n1,2\n"), ("activities/1.gpx", b"")]);
        assert!(read_all("x.zip", &data, UTC).unwrap_err().to_string().contains("English"));
    }
}
