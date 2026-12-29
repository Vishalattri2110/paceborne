// SPDX-License-Identifier: Apache-2.0
//! A made-up person for the sample mode, and the clock of a run in this process.

use crate::town;
use paceborne_core::{filter::Fix, geo::Pos, track::Activity, Command, Input, Phase, Sport};
use paceborne_formats::course::Course;
use paceborne_health::{Kind, Reading, Sleep, Stage, StageKind};
use paceborne_session::Plan;
use paceborne_store::{
    profile::{Sensor, Sex},
    MissionProgress, Profile, Store, StoreError, StoryProgress,
};
use paceborne_tracker::{link::now_ms, Host, Order};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const DAY: i64 = 86_400_000;

fn wave(i: f64, seed: f64) -> f64 {
    ((i * 0.37 + seed).sin() + (i * 0.11 + seed * 2.0).sin()) / 2.0
}

/// Half a year of a made-up person called Robin.
pub fn fill(store: &Store) -> Result<(), StoreError> {
    let midnight = crate::model::midnight(crate::model::today());
    store.put(
        "profile",
        &Profile {
            welcomed: true,
            name: "Robin".into(),
            birth_year: Some(1988),
            sex: Sex::Man,
            max_heart: Some(182),
            height_cm: Some(172.0),
            weight_kg: Some(68.0),
            health_daily: true,
            ..Profile::default()
        },
    )?;
    let end = crate::model::today();
    let recent = paceborne_train::sample::history(3, end).filter(|(a, _)| a.start_ms > midnight - 190 * DAY);
    let mut newest = None;
    for (a, mut points) in recent.filter(|(a, _)| a.start_ms < now_ms() - 3 * 3_600_000) {
        // The same streets as in the rest of the sample mode.
        town::lay(&mut points, (a.start_ms / DAY % 97) as f64 * 0.7);
        store.save(&a, Some(&points))?;
        newest = Some(a).filter(|a| a.sport == Sport::Run).or(newest);
    }
    if let Some(run) = newest {
        store.save(&Activity { name: "The Last of the Oil".into(), ..run }, None)?;
    }
    let mut story = StoryProgress { escaped: 5, caught: 2, ..StoryProgress::default() };
    for (n, id) in ["s01m01", "s01m02", "s01m03"].into_iter().enumerate() {
        let done = MissionProgress { times: 1, last_ms: midnight - (n as i64 * 4) * DAY, next_scene: 0 };
        story.missions.insert(id.into(), done);
    }
    for (item, n) in
        [("lamp-oil", 5), ("tins", 7), ("timber", 4), ("rope", 2), ("copper", 4), ("batteries", 1), ("books", 2)]
    {
        story.base.items.insert(item.into(), n);
    }
    story.base.built.insert("lamp".into(), 1);
    story.base.built.insert("kitchen".into(), 1);
    story.codex.insert("drift".into());
    store.put("story", &story)?;
    for (kind, start_ms, end_ms, value, value2) in days(midnight) {
        store.add_reading(&Reading {
            kind,
            start_ms,
            end_ms,
            value,
            value2,
            source: "sample".into(),
            origin: "Sample tracker".into(),
            device: String::new(),
            record: format!("{}-{start_ms}", kind.key()),
        })?;
    }
    for day in 0..42 {
        store.add_sleep(&night(midnight - day * DAY, day as f64))?;
    }
    Ok(())
}

fn days(midnight: i64) -> Vec<(Kind, i64, i64, f64, Option<f64>)> {
    let mut out = Vec::new();
    for day in 0..42i64 {
        let from = midnight - day * DAY;
        let x = day as f64;
        for hour in 7..22 {
            let start = from + hour * 3_600_000;
            if start > now_ms() {
                break;
            }
            let busy = if matches!(hour, 8 | 12 | 13 | 17 | 18) { 900.0 } else { 260.0 };
            let steps = (busy * (1.0 + 0.5 * wave(x * 3.0 + hour as f64, 2.0))).max(20.0);
            let end = (start + 3_600_000).min(now_ms());
            out.push((Kind::Steps, start, end, steps, None));
            out.push((Kind::Distance, start, end, steps * 0.74, None));
        }
        let morning = from + 6 * 3_600_000;
        out.push((Kind::RestingHeart, morning, morning, (54.0 + 2.5 * wave(x, 0.3) + x * 0.04).round(), None));
        out.push((Kind::Hrv, morning, morning, (48.0 + 9.0 * wave(x, 1.7)).round(), None));
        out.push((Kind::Breathing, morning, morning, 14.2 + 0.6 * wave(x, 4.0), None));
        if day % 3 == 0 {
            out.push((Kind::Weight, morning, morning, 68.0 + 0.5 * wave(x, 0.9) + x * 0.02, None));
        }
    }
    out
}

fn night(midnight: i64, seed: f64) -> Sleep {
    let start = midnight - 3_600_000 + (30.0 * wave(seed, 3.0) * 60_000.0) as i64;
    let mut at = start;
    let mut stages = Vec::new();
    let plan = [
        (StageKind::Awake, 9.0),
        (StageKind::Light, 26.0),
        (StageKind::Deep, 41.0),
        (StageKind::Light, 22.0),
        (StageKind::Rem, 14.0),
        (StageKind::Light, 38.0),
        (StageKind::Deep, 28.0),
        (StageKind::Awake, 4.0),
        (StageKind::Light, 44.0),
        (StageKind::Rem, 31.0),
        (StageKind::Light, 47.0),
        (StageKind::Awake, 6.0),
        (StageKind::Light, 36.0),
        (StageKind::Rem, 43.0),
        (StageKind::Light, 24.0),
        (StageKind::Awake, 5.0),
    ];
    for (i, (kind, minutes)) in plan.into_iter().enumerate() {
        let long = (minutes * (1.0 + 0.25 * wave(i as f64 + seed * 5.0, 0.0)) * 60_000.0) as i64;
        stages.push(Stage { from_ms: at, to_ms: at + long, kind });
        at += long;
    }
    Sleep {
        record: format!("night-{midnight}"),
        start_ms: start,
        end_ms: at,
        offset_min: crate::system::offset_min(),
        stages,
        source: "sample".into(),
        origin: "Sample tracker".into(),
        device: String::new(),
    }
}

/// Starts a run in this process. In the sample mode somebody made up runs it.
pub fn start(dir: &Path, plan: Plan, sensors: &[Sensor], sample: bool) -> std::io::Result<Arc<Host>> {
    std::fs::create_dir_all(dir)?;
    let ms = now_ms();
    let host = Host::begin(dir, plan, ms)?;
    host.command(ms, Command::Start);
    Ok(run(host, sensors, sample))
}

/// A place on a route, and its height. At the end it begins again.
fn along(course: &Course, meters: f64) -> (Pos, f64) {
    let p = &course.places;
    let at = meters.rem_euclid(course.meters().max(1.0));
    let i = p.partition_point(|p| p.dist <= at).clamp(1, p.len() - 1);
    let (a, b) = (&p[i - 1], &p[i]);
    let part = ((at - a.dist) / (b.dist - a.dist).max(1e-6)).clamp(0.0, 1.0);
    let (east, north) = b.pos.flat(a.pos);
    (Pos::from_flat(a.pos, (east * part, north * part)), f64::from(a.alt.unwrap_or(20.0)))
}

/// The second hand of a run in this process.
pub fn run(host: Host, sensors: &[Sensor], sample: bool) -> Arc<Host> {
    let host = Arc::new(host);
    let course = host.course().filter(|c| sample && c.places.len() > 1);
    let given = host.clone();
    let connected = (!sample).then(|| crate::desktop::sensors(&host, sensors));
    let _ = std::thread::Builder::new().name("track".into()).spawn(move || {
        let mut meters = 0.0;
        let way = town::loop_for(5000.0, false);
        let mut next = Instant::now();
        let mixer = given.clone();
        let sound = paceborne_desk::sound::Sound::new(Arc::new(move |out| mixer.fill(out)));
        let _connected = connected;
        loop {
            next += Duration::from_secs(1);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            let ms = now_ms();
            let status = given.status();
            if sample && status.state.live.phase != Phase::Paused {
                let walks = status.state.live.sport.is_walk();
                let chased = status.state.mission.as_ref().is_some_and(|m| m.chase.is_some());
                let speed = if walks { 1.4 } else { 2.8 } * if chased { 1.22 } else { 1.0 };
                meters += speed;
                let (pos, alt) = match &course {
                    Some(course) => along(course, meters),
                    None => town::walk(meters, way, 0.4),
                };
                given.sensor(
                    ms,
                    Input::Fix(Fix { pos, alt: Some(alt as f32), accuracy: 4.0, speed: Some(speed as f32) }),
                );
                given.sensor(ms, Input::Steps(if walks { 2 } else { 3 }));
                given.sensor(ms, Input::Heart(if chased { 162 } else { 138 + (meters / 90.0).sin() as u8 }));
            }
            let orders = given.tick(ms);
            sound.want(given.wants_sound());
            if orders.contains(&Order::Close) {
                break;
            }
        }
    });
    host
}
