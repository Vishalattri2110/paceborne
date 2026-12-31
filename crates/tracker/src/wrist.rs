// SPDX-License-Identifier: Apache-2.0
//! What a watch with our app shows: the phase, the seconds of motion, a title and up to three
//! values, one to a line. The watch has its own heart rate. A line that begins with `!` is an alert.

use paceborne_core::Phase;
use paceborne_device::wrist::message;
use paceborne_session::{Buzz, State};

pub fn words(state: &State, title: &str) -> Vec<u8> {
    let live = &state.live;
    let phase = match live.phase {
        Phase::Ready => "ready",
        Phase::Running => "running",
        Phase::Paused => "paused",
        Phase::Resting => "resting",
        Phase::Finished => "finished",
    };
    let seconds = (live.moving_s as u64).to_string();
    let distance = state.units.distance_named(live.meters);
    let speed = live.speed.filter(|_| live.phase == Phase::Running).or(live.avg_speed);
    let rate =
        speed.map(|v| format!("{} {}", state.units.rate(live.sport, Some(v)), state.units.rate_name(live.sport)));
    let chase = state.mission.as_ref().and_then(|m| m.chase.as_ref());
    // A long title must not push out the values.
    let title: String = title.chars().filter(|c| !c.is_control()).take(30).collect();
    let chase = chase.map(|c| format!("Go faster: {} s", c.left.ceil()));
    let mut lines = vec![phase, &seconds, &title];
    lines.extend(chase.as_deref());
    lines.push(&distance);
    lines.extend(rate.as_deref());
    message(&lines)
}

pub fn alert(buzz: Buzz) -> &'static [u8] {
    match buzz {
        Buzz::Short => b"!short",
        Buzz::Long => b"!long",
        Buzz::Alarm => b"!alarm",
    }
}
