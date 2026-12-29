// SPDX-License-Identifier: Apache-2.0
//! Real-sized activities of the sample athlete through every format.

use paceborne_core::track::summarize;
use paceborne_formats::{fit, gpx, tcx, twin, Recording};

fn near(a: f64, b: f64, by: f64, what: &str) {
    assert!((a - b).abs() <= by, "{what}: {a} and {b}");
}

#[test]
fn activities_survive_every_format() {
    let end = "2026-12-20".parse().unwrap();
    let mut formats = 0;
    for (activity, points) in paceborne_train::sample::history(5, end).take(30) {
        let r = Recording { activity, points };
        let title = r.activity.title();
        let mut files = vec![("tcx", tcx::read(tcx::write(&r).as_bytes())), ("fit", fit::read(&fit::write(&r)))];
        if r.points.iter().any(|p| p.pos.is_some()) {
            files.push(("gpx", gpx::read(gpx::write(&r).unwrap().as_bytes())));
        }
        for (name, found) in files {
            formats += 1;
            let back = found.unwrap().recordings.remove(0);
            let what = format!("{title} as {name}");
            let (a, b) = (&r.activity, &back.activity);
            assert_eq!((a.sport, a.start_ms), (b.sport, b.start_ms), "{what}");
            near(a.summary.meters, b.summary.meters, 1.0, &what);
            near(a.summary.moving_s, b.summary.moving_s, 3.0, &what);
            near(a.summary.elapsed_s, b.summary.elapsed_s, 1.0, &what);
            near(a.summary.avg_heart.unwrap(), b.summary.avg_heart.unwrap(), 1.0, &what);
            if let (Some(x), Some(y)) = (a.summary.avg_power, b.summary.avg_power) {
                near(x, y, 1.0, &what);
            }
            near(summarize(&r.points).moving_s, summarize(&back.points).moving_s, 3.0, &what);
            assert!(twin::is_same(a, b), "{what}");
            assert!(b.laps.is_empty() || b.laps.len() == a.laps.len(), "{what}");
        }
    }
    assert!(formats > 75);
}
