// SPDX-License-Identifier: Apache-2.0
//! A made-up person for the sample mode, and the clock of a run in this process.

use paceborne_core::{
    filter::Fix,
    geo::Pos,
    track::{summarize, Activity, Point},
    Command, Input, Phase, Sport,
};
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

/// Open sea in the South Atlantic, so that nobody's street is shown.
pub const PLACE: Pos = Pos { lat: -48.9, lon: -12.3 };
const DAY: i64 = 86_400_000;

fn wave(i: f64, seed: f64) -> f64 {
    ((i * 0.37 + seed).sin() + (i * 0.11 + seed * 2.0).sin()) / 2.0
}

/// A loop over imagined hills.
pub fn place(meters: f64, seed: f64) -> (Pos, f64) {
    let turn = meters / 5200.0 * std::f64::consts::TAU;
    let r = 760.0 + 190.0 * (turn * 2.0 + seed).sin() + 110.0 * (turn * 3.0 - seed).cos();
    let pos = PLACE.moved((turn.to_degrees() + seed * 40.0).rem_euclid(360.0), r).moved(90.0, seed * 60.0);
    (pos, 42.0 + 18.0 * (turn + seed).sin() + 9.0 * (turn * 4.0).sin())
}

fn activity(sport: Sport, start_ms: i64, seconds: u32, speed: f64, seed: f64) -> (Activity, Vec<Point>) {
    let mut dist = 0.0;
    let points: Vec<Point> = (0..=seconds)
        .step_by(2)
        .map(|s| {
            let v = speed * (1.0 + 0.08 * wave(f64::from(s) / 40.0, seed));
            if s > 0 {
                dist += v * 2.0;
            }
            let (pos, alt) = place(dist, seed);
            let warm = (f64::from(s) / 240.0).min(1.0);
            let base = if sport.is_walk() { 98.0 } else { 146.0 };
            let heart =
                92.0 + (base - 92.0) * warm + 7.0 * wave(f64::from(s) / 90.0, seed + 1.0) + f64::from(s) / 400.0;
            Point {
                t: s * 1000,
                pos: Some(pos),
                alt: Some(alt as f32),
                dist,
                speed: Some(v as f32),
                heart: Some(heart as u8),
                cadence: Some(if sport.is_walk() { 112 } else { 168 }),
                power: None,
                moving: true,
            }
        })
        .collect();
    let mut summary = summarize(&points);
    summary.kcal = Some(summary.meters / 1000.0 * 64.0);
    summary.steps = Some((f64::from(seconds) / 60.0 * if sport.is_walk() { 112.0 } else { 168.0 }) as u32);
    let id = paceborne_store::new_id(start_ms);
    (
        Activity {
            id,
            sport,
            start_ms,
            offset_min: crate::system::offset_min(),
            source: "sample".into(),
            summary,
            ..Activity::default()
        },
        points,
    )
}

/// Six weeks of a made-up person called Robin.
pub fn fill(store: &Store) -> Result<(), StoreError> {
    let midnight = crate::model::midnight(crate::model::today());
    store.put(
        "profile",
        &Profile {
            welcomed: true,
            name: "Robin".into(),
            birth_year: Some(1988),
            sex: Sex::Unsaid,
            height_cm: Some(172.0),
            weight_kg: Some(68.0),
            health_daily: true,
            ..Profile::default()
        },
    )?;
    let plans: [(i64, i64, Sport, u32, f64, &str); 9] = [
        (0, 7, Sport::Run, 1860, 2.72, "The Last of the Oil"),
        (2, 18, Sport::Run, 2520, 2.81, ""),
        (3, 12, Sport::Walk, 2700, 1.42, ""),
        (5, 9, Sport::Run, 4380, 2.66, "Long one round the bay"),
        (7, 18, Sport::Run, 1980, 2.9, ""),
        (9, 17, Sport::Walk, 3300, 1.38, ""),
        (11, 18, Sport::Run, 2340, 2.7, ""),
        (12, 10, Sport::Run, 4020, 2.6, ""),
        (14, 7, Sport::Run, 1800, 2.76, ""),
    ];
    for block in 0..3 {
        for (n, (day, hour, sport, seconds, speed, name)) in plans.iter().enumerate() {
            let start = midnight - (day + block * 14) * DAY + hour * 3_600_000 + 540_000;
            if start > now_ms() - 3_600_000 {
                continue;
            }
            let seed = n as f64 * 0.7 + block as f64;
            let (mut a, points) = activity(*sport, start, *seconds, speed - block as f64 * 0.06, seed);
            if block == 0 {
                a.name = name.to_string();
            }
            store.save(&a, Some(&points))?;
        }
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

/// The second hand of a run in this process.
pub fn run(host: Host, sensors: &[Sensor], sample: bool) -> Arc<Host> {
    let host = Arc::new(host);
    let given = host.clone();
    let connected = (!sample).then(|| crate::desktop::sensors(&host, sensors));
    let _ = std::thread::Builder::new().name("track".into()).spawn(move || {
        let mut meters = 0.0;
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
                let (pos, alt) = place(meters, 0.4);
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
