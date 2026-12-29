// SPDX-License-Identifier: Apache-2.0
//! The process of the recording. It has no screen and calls the same tracker as every platform.

use crate::safe;
use jni::{
    objects::{JByteArray, JClass, JShortArray, JString},
    sys::{jboolean, jdouble, jfloat, jint, jlong, jstring},
    JNIEnv,
};
use paceborne_core::{filter::Fix, geo::Pos, Command, Input, Phase};
use paceborne_device::{Reading, Sensors};
use paceborne_tracker::{
    link::{now_ms, socket},
    Device, DeviceState, Host, Launch, Order,
};
use std::{
    path::Path,
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

static HOST: Mutex<Option<Arc<Host>>> = Mutex::new(None);
static SENSORS: Mutex<Option<Sensors>> = Mutex::new(None);

fn host() -> Option<Arc<Host>> {
    HOST.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// Makes this the run that the screen talks to.
fn set(dir: &Path, host: Host) -> bool {
    static SERVED: OnceLock<bool> = OnceLock::new();
    *HOST.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(host));
    *SENSORS.lock().unwrap_or_else(PoisonError::into_inner) = Some(Sensors::default());
    SERVED.get_or_init(|| socket::serve(dir, self::host).is_ok());
    true
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_begin<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
) -> jboolean {
    let dir = text(&mut env, &dir);
    let begun = safe(false, || {
        let dir = Path::new(&dir);
        let Some(launch) = Launch::read(dir) else { return false };
        let ms = now_ms();
        let Ok(host) = Host::begin(dir, launch.plan, ms) else { return false };
        host.command(ms, Command::Start);
        set(dir, host)
    });
    jboolean::from(begun)
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_resume<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
) -> jboolean {
    let dir = text(&mut env, &dir);
    let resumed = safe(false, || {
        let dir = Path::new(&dir);
        match Host::resume(dir) {
            Ok(Some(host)) => set(dir, host),
            _ => false,
        }
    });
    jboolean::from(resumed)
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_launch<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
) -> jstring {
    let dir = text(&mut env, &dir);
    let launch = Launch::read(Path::new(&dir)).unwrap_or_default();
    // The plan itself is of no use to Kotlin and can be long.
    let json = serde_json::json!({ "devices": launch.devices, "other_sound": launch.other_sound });
    give(&mut env, &json.to_string())
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_unrecorded(mut env: JNIEnv, _: JClass) -> jstring {
    let lines = safe(Vec::new(), || host().map(|h| h.unrecorded()).unwrap_or_default());
    let json = serde_json::to_string(&lines).unwrap_or_else(|_| "[]".into());
    give(&mut env, &json)
}

fn give(env: &mut JNIEnv, text: &str) -> jstring {
    env.new_string(text).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_fix(
    _: JNIEnv,
    _: JClass,
    ms: jlong,
    lat: jdouble,
    lon: jdouble,
    alt: jdouble,
    accuracy: jfloat,
    speed: jfloat,
) {
    let fix = Fix {
        pos: Pos::new(lat, lon),
        alt: alt.is_finite().then_some(alt as f32),
        accuracy,
        speed: speed.is_finite().then_some(speed),
    };
    sensor(ms, Input::Fix(fix));
}

fn sensor(ms: i64, input: Input) {
    if let Some(host) = host() {
        safe((), || host.sensor(ms, input));
    }
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_steps(_: JNIEnv, _: JClass, count: jint) {
    sensor(now_ms(), Input::Steps(count.max(0) as u32));
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_pressure(_: JNIEnv, _: JClass, hpa: jfloat) {
    sensor(now_ms(), Input::Pressure(hpa));
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_bytes<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    address: JString<'a>,
    characteristic: jint,
    value: JByteArray<'a>,
) {
    let address = text(&mut env, &address);
    let Ok(bytes) = env.convert_byte_array(&value) else { return };
    safe((), || {
        let readings = {
            let mut sensors = SENSORS.lock().unwrap_or_else(PoisonError::into_inner);
            sensors.get_or_insert_default().value(&address, characteristic as u16, &bytes)
        };
        let Some(host) = host() else { return };
        for reading in readings {
            match reading {
                Reading::Heart(bpm) => host.sensor(now_ms(), Input::Heart(bpm)),
                Reading::NoContact => host.sensor(now_ms(), Input::HeartLost),
                Reading::Speed(v) => host.sensor(now_ms(), Input::SensorSpeed(v)),
                Reading::Cadence(c) => host.sensor(now_ms(), Input::Cadence(c)),
                Reading::Watts(w) => host.sensor(now_ms(), Input::Power(w.max(0) as u16)),
                Reading::Battery(b) => host.battery(&address, b),
                Reading::Beat(_) | Reading::Distance(_) | Reading::Incline(_) => {}
            }
        }
    });
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_device<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    address: JString<'a>,
    name: JString<'a>,
    state: jint,
) {
    let (address, name) = (text(&mut env, &address), text(&mut env, &name));
    let state = match state {
        1 => DeviceState::Connected,
        2 => DeviceState::Lost,
        _ => DeviceState::Searching,
    };
    if let Some(host) = host() {
        safe((), || host.device(Device { address, name, state, battery: None }));
    }
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_command<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    name: JString<'a>,
) {
    let command = match text(&mut env, &name).as_str() {
        "pause" => Command::Pause,
        "resume" => Command::Resume,
        "lap" => Command::Lap,
        "finish" => Command::Finish,
        _ => return,
    };
    sensor(now_ms(), Input::Do(command));
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_tick(mut env: JNIEnv, _: JClass) -> jstring {
    let json = safe(String::from("{}"), || {
        let Some(host) = host() else { return "{}".into() };
        let ms = now_ms();
        let orders = host.tick(ms);
        if orders.contains(&Order::Close) {
            *HOST.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        let note = host.note();
        serde_json::json!({
            "orders": orders,
            "sound": host.wants_sound(),
            "title": note.title,
            "text": note.text,
            "phase": match note.phase { Phase::Paused | Phase::Resting => "paused", _ => "running" },
            // The notification counts by itself from here.
            "since": ms - (note.moving_s * 1000.0) as i64,
        })
        .to_string()
    });
    give(&mut env, &json)
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_fill(
    env: JNIEnv,
    _: JClass,
    buffer: JShortArray,
) -> jboolean {
    let Some(host) = host() else { return 0 };
    let length = env.get_array_length(&buffer).unwrap_or(0) as usize;
    let mut sound = vec![0i16; length];
    let more = safe(false, || host.fill(&mut sound));
    let _ = env.set_short_array_region(&buffer, 0, &sound);
    jboolean::from(more)
}

#[no_mangle]
extern "system" fn Java_io_github_ericcurtin_paceborne_Native_hold(_: JNIEnv, _: JClass, held: jboolean) {
    if let Some(host) = host() {
        host.hold(held != 0);
    }
}
