// SPDX-License-Identifier: Apache-2.0
//! The screen for while you move: few, large numbers and buttons that cold fingers can hit.

use crate::{
    model::App,
    run, system,
    ui::{
        charts::RouteShape,
        icons::{sport as sport_icon, Glyph, Icon},
        parts::Sheet,
    },
};
use dioxus::prelude::*;
use paceborne_core::{
    sport::Rate,
    units::{clock, Units},
    workout::Length,
    Command, Phase,
};
use paceborne_session::{MissionState, Notice, State};
use paceborne_story::{base::item_name, library::library};
use paceborne_tracker::{link::Ask, DeviceState, Status};

#[component]
pub fn Live() -> Element {
    let app = use_context::<App>();
    let Some(status) = app.live.read().clone() else {
        return rsx! {
            div { class: "live", style: "align-items:center;justify-content:center;text-align:center",
                p { class: "muted", role: "status", "Getting ready" }
                button { class: "text-button", onclick: move |_| { app.back(); }, "Back" }
            }
        };
    };
    let state = &status.state;
    let live = &state.live;
    let units = state.units;
    let ended = live.phase == Phase::Finished;
    let distance = live.sport.rate() != Rate::None;
    rsx! {
        div { class: "live",
            Top { status: status.clone() }
            if status.held {
                button { class: "card press flat", onclick: move |_| run::tell(app, Ask::Hold(false)),
                    b { "The sound is on hold" }
                    span { class: "muted", "Headphones were unplugged or a call came in. Touch to go on listening." }
                }
            }
            div { class: "live-main",
                p { class: "value", if distance { "{units.distance(live.meters)}" } else { "{clock(live.moving_s)}" } }
                p { class: "name",
                    match (live.phase, distance) {
                        (Phase::Paused, _) => "Paused",
                        (Phase::Resting, _) => "Resting; goes on when you do",
                        (Phase::Finished, _) => "Finished",
                        (_, true) if units == Units::Metric => "kilometres",
                        (_, true) => "miles",
                        _ => "minutes",
                    }
                }
            }
            div { class: "live-grid",
                if distance {
                    Cell { name: "Time", value: clock(live.moving_s) }
                    Cell { name: format!("Pace now {}", units.rate_name(live.sport)), value: units.rate(live.sport, live.speed) }
                    Cell { name: format!("Average {}", units.rate_name(live.sport)), value: units.rate(live.sport, live.avg_speed) }
                }
                Cell { name: "Heart rate", tone: "heart", value: live.heart.map_or("\u{2013}".into(), |h| h.to_string()) }
            }
            if let Some(w) = &state.workout {
                div { class: "live-story",
                    header { b { "{w.label}" } span { "{w.index} of {w.of}" } }
                    p { class: "big",
                        match w.left {
                            Some(Length::Seconds(s)) => clock(s),
                            Some(Length::Meters(m)) => format!("{} m", m.round()),
                            _ => "Press lap".into(),
                        }
                    }
                    div { class: "meter", i { style: "width:{w.done * 100.0:.0}%" } }
                    if let Some(next) = &w.next { p { class: "muted", "Then: {next}" } }
                }
            }
            if let Some(mission) = &state.mission { MissionPanel { mission: mission.clone(), line: status.line, state: state.clone() } }
            if state.mission.is_none() && state.workout.is_none() { Trace { status: status.clone() } }
            Controls { phase: live.phase, ended }
        }
    }
}

/// The way so far. It is drawn from what this screen has seen.
#[component]
fn Trace(status: Status) -> Element {
    let mut seen = use_signal(Vec::new);
    let pos = status.state.live.pos;
    use_effect(use_reactive!(|pos| {
        if let Some(pos) = pos {
            let far = seen.peek().last().is_none_or(|l: &paceborne_core::geo::Pos| l.distance(pos) > 4.0);
            if far {
                seen.write().push(pos);
            }
        }
    }));
    rsx! { RouteShape { points: seen.read().clone(), height: 200, live: true } }
}

#[component]
fn Cell(name: String, value: String, #[props(default)] tone: String) -> Element {
    rsx! {
        div { class: "live-cell {tone}",
            p { class: "value", "{value}" }
            p { class: "name", "{name}" }
        }
    }
}

#[component]
fn Top(status: Status) -> Element {
    let live = &status.state.live;
    let title = status.state.mission.as_ref().map_or_else(|| live.sport.name().to_string(), |m| m.title.clone());
    let (tone, text) = match live.accuracy {
        Some(a) if a <= 12.0 => ("good", "GPS"),
        Some(_) => ("", "GPS weak"),
        None if live.by_steps => ("", "By steps"),
        None if live.elapsed_s < 45.0 => ("", "Finding GPS"),
        None => ("poor", "No GPS"),
    };
    let app = use_context::<App>();
    let refused = system::IS_ANDROID && !*app.sample.read() && live.sport.is_outdoor() && live.accuracy.is_none();
    let may = use_memo(move || {
        let _ = (app.asked.read(), app.phone.read());
        system::has(system::LOCATION)
    });
    // The service starts to listen when it is told to go on.
    use_effect(move || {
        let of = |names: &[String]| names.iter().any(|n| n == system::LOCATION);
        let (granted, refused) = (of(&app.asked.read().granted), of(&app.asked.read().refused));
        let mut app = app;
        if granted || refused {
            app.asked.set(system::Asked::default());
        }
        if granted {
            system::act("resume");
        } else if refused {
            app.warn(
                "Without the position there is no route. You can allow it later in the phone's settings for Paceborne.",
            );
        }
    });
    rsx! {
        div { class: "live-top",
            span { class: "sport", Glyph { icon: sport_icon(live.sport) } "{title}" }
            if refused && !may() {
                button { class: "signal poor press", onclick: move |_| system::request(&[system::LOCATION, system::COARSE]),
                    Glyph { icon: Icon::Signal, size: 16 } "Allow position"
                }
            } else if refused && !app.phone.read().location_on {
                button { class: "signal poor press", onclick: move |_| system::act("location-settings"),
                    Glyph { icon: Icon::Signal, size: 16 } "Turn on position"
                }
            } else if live.sport.is_outdoor() {
                span { class: "signal {tone}", Glyph { icon: Icon::Signal, size: 16 } "{text}" }
            }
            for d in &status.devices {
                span { key: "{d.address}", class: if d.state == DeviceState::Connected { "signal good" } else { "signal poor" },
                    Glyph { icon: Icon::Bluetooth, size: 16 }
                    match (d.state, d.battery) {
                        (DeviceState::Connected, Some(b)) => format!("{b} %"),
                        (DeviceState::Connected, None) => "On".into(),
                        (DeviceState::Searching, _) => "Searching".into(),
                        (DeviceState::Lost, _) => "Lost".into(),
                    }
                }
            }
        }
    }
}

fn notice(n: &Notice, units: Units) -> Option<String> {
    Some(match n {
        Notice::Found(item, 1) => format!("+ {}", item_name(item)),
        Notice::Found(item, n) => format!("+ {n} {}", item_name(item)),
        Notice::Lost(item) => format!("Lost: {}", item_name(item)),
        Notice::Escaped => "You got away".into(),
        Notice::Caught => "They caught up".into(),
        Notice::Unseen => "Nobody saw how fast you were".into(),
        Notice::Codex(page) => {
            format!("New page: {}", library().codex.iter().find(|p| p.id == *page).map_or(page.as_str(), |p| &p.title))
        }
        Notice::Lap(n, meters, seconds) => format!("Lap {n}: {} in {}", units.distance_named(*meters), clock(*seconds)),
    })
}

#[component]
fn MissionPanel(mission: MissionState, line: Option<usize>, state: State) -> Element {
    let app = use_context::<App>();
    let units = state.units;
    if let Some(chase) = &mission.chase {
        // The bar is the lead over them.
        let lead = ((1.0 - chase.closeness) * 100.0).clamp(2.0, 100.0);
        return rsx! {
            div { class: "chase", role: "alert",
                h2 { span { "Go faster" } span { "{chase.left.ceil()} s" } }
                div { class: "track", i { style: "width:{lead:.0}%" } }
                p { "{chase.gap.round()} m ahead of them. Hold {units.rate(state.live.sport, Some(f64::from(chase.target)))} {units.rate_name(state.live.sport)} or quicker." }
            }
        };
    }
    if let Some(choice) = &mission.choice {
        let left = (choice.until_s - state.live.moving_s).max(0.0).ceil();
        return rsx! {
            div { class: "live-story choice",
                p { b { "Which way? " } "Touch one, or speed up for the first. {left} s" }
                button { class: "button lamp", onclick: move |_| run::tell(app, Ask::Choose(0)), "{choice.options[0]}" }
                button { class: "button second", onclick: move |_| run::tell(app, Ask::Choose(1)), "{choice.options[1]}" }
            }
        };
    }
    let captions = app.profile.read().captions;
    let said = line.and_then(|i| mission.lines.get(i)).filter(|_| captions && mission.speaking).cloned();
    let news: Vec<String> =
        state.notices.iter().filter(|n| state.live.moving_s - n.0 < 25.0).filter_map(|n| notice(&n.1, units)).collect();
    rsx! {
        div { class: "live-story",
            header { b { if mission.finished { "Mission finished" } else { "Part {mission.scene.max(1)} of {mission.scenes}" } } span { "{mission.items} found" }
                if mission.speaking && !mission.finished {
                    button { class: "text-button", onclick: move |_| run::tell(app, Ask::Skip), "Skip this scene" }
                }
            }
            div { class: "meter", i { style: "width:{mission.progress * 100.0:.0}%" } }
            div { key: "{line:?}", class: "caption",
                if let Some((who, text)) = said {
                    b { "{library().person(&who).map_or(who.as_str(), |p| p.name.as_str())}" }
                    "{text}"
                } else if mission.speaking {
                    span { class: "muted", "Listening" }
                } else if mission.finished {
                    span { class: "muted", "The story is told. Run on for as long as you like." }
                } else {
                    span { class: "muted", "Your own music now. The story goes on by itself." }
                }
            }
            div { class: "live-notes", "aria-live": "polite",
                for (i, text) in news.iter().enumerate() { span { key: "{i}-{text}", class: "note", "{text}" } }
            }
        }
    }
}

#[component]
fn Controls(phase: Phase, ended: bool) -> Element {
    let app = use_context::<App>();
    let mut holding = use_signal(|| 0u32);
    let mut asking = use_signal(|| false);
    if ended {
        return rsx! {
            div { class: "push",
                p { class: "muted", style: "text-align:center;padding-bottom:.75rem", role: "status", "Saving. The last scene plays to its end." }
            }
        };
    }
    let paused = matches!(phase, Phase::Paused);
    let mut release = move || {
        if *holding.peek() % 2 == 1 {
            holding += 1;
        }
    };
    rsx! {
        div { class: "push live-bottom",
            div { class: "live-controls",
                button { class: "side", "aria-label": "Lap", onclick: move |_| run::tell(app, Ask::Do(Command::Lap)), Glyph { icon: Icon::Lap, size: 28 } }
                button { class: "main", "aria-label": if paused { "Go on" } else { "Pause" },
                    onclick: move |_| run::tell(app, Ask::Do(if paused { Command::Resume } else { Command::Pause })),
                    Glyph { icon: if paused { Icon::Go } else { Icon::Pause }, size: 40 }
                }
                button {
                    class: if *holding.read() % 2 == 1 { "side stop holding" } else { "side stop" },
                    "aria-label": "Finish",
                    // A finger has to stay for a second, so that a sleeve ends nothing. A short touch asks.
                    onpointerdown: move |_| {
                        holding += 1;
                        let mine = *holding.peek();
                        spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
                            if *holding.peek() == mine {
                                holding += 1;
                                run::finish(app);
                            }
                        });
                    },
                    onpointerup: move |_| release(),
                    onpointerleave: move |_| release(),
                    onpointercancel: move |_| release(),
                    onclick: move |_| asking.set(true),
                    span { class: "fill" }
                    Glyph { icon: Icon::Stop, size: 28 }
                }
            }
            div { class: "control-names", "aria-hidden": "true",
                span { "Lap" }
                span { if paused { "Go on" } else { "Pause" } }
                span { "Finish" }
            }
        }
        if *asking.read() {
            Sheet { title: "Finish now?", onclose: move |()| asking.set(false),
                p { class: "muted", "Next time you can also hold the button for a second." }
                button { class: "button lamp full", onclick: move |_| { asking.set(false); run::finish(app); }, "Finish and save" }
                button { class: "button second full", onclick: move |_| asking.set(false), "Keep recording" }
                button { class: "text-button tone-heart", onclick: move |_| { asking.set(false); run::tell(app, Ask::Discard); app.back(); }, "Throw it away" }
            }
        }
    }
}
