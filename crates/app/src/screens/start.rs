// SPDX-License-Identifier: Apache-2.0
//! Choose what to record, then one large button.

use super::{
    story::next_mission,
    training::{session::Steps, Training},
};
use crate::{
    model::{today, App, Screen},
    run::{self, Choice},
    system,
    ui::{
        icons::{sport as sport_icon, Glyph, Icon},
        parts::{Head, Row, Segments, Sheet, Stepper, Switch},
    },
};
use dioxus::prelude::*;
use paceborne_core::{workout, workout::Workout, Sport};
use paceborne_story::{director::Plan as Length, library::library};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The session of the training plan.
    Plan,
    Free,
    Story,
    Intervals,
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    Open,
    Time,
    Distance,
}

/// (name, rounds, hard, easy) in seconds
const INTERVALS: [(&str, u32, f64, f64); 5] = [
    ("Short and quick", 10, 30.0, 60.0),
    ("One minute", 8, 60.0, 90.0),
    ("Three minutes", 5, 180.0, 120.0),
    ("Long blocks", 3, 480.0, 180.0),
    ("Run and walk", 10, 60.0, 60.0),
];

fn minutes(seconds: f64) -> String {
    let s = seconds as u32;
    match (s / 60, s % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m}:{s:02}"),
    }
}

#[component]
pub fn Start(mission: Option<String>) -> Element {
    let app = use_context::<App>();
    let units = app.profile.read().units;
    let training = use_context::<Training>();
    // What was chosen on the page of a session, or what the plan has for today.
    let session = use_hook(|| {
        let mut next = training.next;
        let chosen = next.peek().clone();
        next.set(None);
        chosen.or_else(|| {
            let course = training.course.peek();
            let open = course.plan.as_ref()?.on(today()).find(|s| s.is_open())?;
            Some((open.sport, open.workout.clone()))
        })
    });
    let next = next_mission(&app.story.read()).map(|m| m.0.id.clone());
    let id = mission.clone().or(next);
    let of_story = id.as_deref().and_then(|id| library().mission(id)).cloned();
    let mut sport = use_signal(|| match &session {
        Some((sport, _)) if mission.is_none() => *sport,
        _ => app.profile.peek().last_sport,
    });
    let mut mode = use_signal(|| match (&mission, &session) {
        (Some(_), _) => Mode::Story,
        (None, Some(_)) => Mode::Plan,
        _ => Mode::Free,
    });
    let mut goal = use_signal(|| Goal::Open);
    let mut time = use_signal(|| 30i32);
    let mut distance = use_signal(|| 5i32);
    let mut planned = use_signal(|| of_story.as_ref().map_or(30, |m| m.minutes as i32));
    let mut interval = use_signal(|| 1usize);
    let mut all = use_signal(|| false);
    let mut asking = use_signal(|| None::<Choice>);
    let mut modes = vec![(Mode::Free, "Free"), (Mode::Story, "Story"), (Mode::Intervals, "Intervals")];
    if session.is_some() {
        modes.insert(0, (Mode::Plan, "Plan"));
    }
    let from_scene =
        of_story.as_ref().and_then(|m| app.story.read().missions.get(&m.id).map(|d| d.next_scene)).unwrap_or(0);

    let choice = {
        let of_story = of_story.clone();
        let session = session.clone();
        move || {
            let mode = *mode.read();
            let length = match (mode, *goal.read()) {
                (Mode::Story, _) => Some(Length::Seconds(f64::from(*planned.read()) * 60.0)),
                (Mode::Free, Goal::Time) => Some(Length::Seconds(f64::from(*time.read()) * 60.0)),
                (Mode::Free, Goal::Distance) => Some(Length::Meters(f64::from(*distance.read()) * units.long())),
                _ => None,
            };
            let (name, rounds, hard, easy) = INTERVALS[*interval.read()];
            Choice {
                sport: *sport.read(),
                mission: of_story.as_ref().filter(|_| mode == Mode::Story).map(|m| m.id.clone()),
                from_scene,
                length,
                workout: match mode {
                    Mode::Plan => session.as_ref().map(|s| s.1.clone()),
                    Mode::Intervals => Some(Workout::intervals(
                        name,
                        300.0,
                        rounds,
                        workout::Length::Seconds(hard),
                        workout::Length::Seconds(easy),
                        300.0,
                    )),
                    _ => None,
                },
            }
        }
    };
    let go = move |_| {
        let choice = choice();
        if run::missing(app, choice.sport).is_empty() {
            run::begin(app, &choice);
        } else {
            asking.set(Some(choice));
        }
    };
    let phone = app.phone.read();
    let outdoor = sport.read().is_outdoor();
    rsx! {
        Head { title: "Start" }
        div { class: "chips", role: "group", "aria-label": "Sport",
            for s in app.sports() {
                button { key: "{s.key()}", class: "chip", "aria-pressed": "{*sport.read() == s}", onclick: move |_| sport.set(s),
                    Glyph { icon: sport_icon(s), size: 20 } "{s.name()}"
                }
            }
            button { class: "chip", style: "padding-left:1rem", onclick: move |_| all.set(true), "All sports" }
        }
        Segments {
            label: "Kind",
            options: modes.iter().map(|m| m.1.to_string()).collect::<Vec<_>>(),
            chosen: modes.iter().position(|m| m.0 == *mode.read()).unwrap_or(0),
            onchange: move |i: usize| mode.set(modes[i].0),
        }
        match *mode.read() {
            Mode::Plan => rsx! {
                if let Some((sport, workout)) = session.clone() {
                    section { class: "card", h2 { "{workout.name}" } Steps { workout, sport } }
                }
            },
            Mode::Free => rsx! {
                section { class: "card",
                    h2 { "Goal" }
                    Segments {
                        label: "Goal",
                        options: vec!["None".into(), "Time".into(), "Distance".into()],
                        chosen: match *goal.read() { Goal::Open => 0, Goal::Time => 1, Goal::Distance => 2 },
                        onchange: move |i: usize| goal.set([Goal::Open, Goal::Time, Goal::Distance][i]),
                    }
                    match *goal.read() {
                        Goal::Open => rsx! { p { class: "muted", "Just go. The coach tells you distance and pace on the way." } },
                        Goal::Time => rsx! {
                            Stepper { label: "Minutes", text: "{time} min", onstep: move |d: i32| time.with_mut(|t| *t = (*t + d * 5).clamp(5, 600)) }
                        },
                        Goal::Distance => rsx! {
                            Stepper { label: "Distance", text: "{distance} {units.long_name()}", onstep: move |d: i32| distance.with_mut(|t| *t = (*t + d).clamp(1, 200)) }
                        },
                    }
                }
            },
            Mode::Story => match &of_story {
                Some(m) => rsx! {
                    section { class: "card",
                        p { class: "over", if from_scene > 0 { "Goes on at part {from_scene + 1} of {m.scenes.len()}" } else { "Mission" } }
                        h2 { style: "font-size:1.375rem", "{m.title}" }
                        p { class: "muted", "{m.summary}" }
                        Stepper { label: "Minutes", text: "{planned} min", onstep: move |d: i32| planned.with_mut(|t| *t = (*t + d * 5).clamp(10, 240)) }
                        p { class: "fine", "The story spreads over this time. Between its parts you hear your own music: start it now in your usual player." }
                    }
                    div { class: "rows",
                        Switch {
                            title: "Chases",
                            text: "Now and then, go a little faster for about a minute. Works at walking pace.",
                            on: app.profile.read().chase.on,
                            onchange: move |on| app.set(|p| p.chase.on = on),
                        }
                        Row { title: "Another mission", onclick: move |()| app.open(Screen::Story) }
                    }
                },
                None => rsx! { p { class: "muted", "You have finished every mission." } },
            },
            Mode::Intervals => rsx! {
                section { class: "rows", role: "radiogroup", "aria-label": "Intervals",
                    for (i, (name, rounds, hard, easy)) in INTERVALS.iter().enumerate() {
                        button { key: "{name}", class: "row", role: "radio", "aria-checked": "{*interval.read() == i}", onclick: move |_| interval.set(i),
                            span { class: "row-text", b { "{name}" } span { "{rounds} \u{d7} {minutes(*hard)}, with {minutes(*easy)} easy between" } }
                            if *interval.read() == i { span { class: "tone-move", Glyph { icon: Icon::Check } } }
                        }
                    }
                }
                p { class: "fine", "Five minutes to warm up and five to cool down are added." }
            },
        }
        if outdoor { super::routes::ChosenRoute {} }
        if system::IS_ANDROID {
            div { class: "rows",
                SensorsRow {}
                if outdoor && !phone.location_on {
                    Row { icon: Icon::Alert, tone: "heart", title: "Location is switched off", text: "Without it there is no route, and distance comes from your steps.", onclick: |()| system::act("location-settings") }
                }
                if !phone.battery_free {
                    Row { icon: Icon::Battery, tone: "lamp", title: "Let it run with the screen off", text: "This phone may stop the recording to save power. Two settings prevent that.", onclick: move |()| app.open(Screen::KeepAlive) }
                }
            }
        }
        div { class: "dock",
            button { class: "button lamp full", style: "min-height:4rem;font-size:1.1875rem", onclick: go, Glyph { icon: Icon::Go } "Start" }
        }
        if *all.read() {
            Sheet { title: "All sports", onclose: move |()| all.set(false),
                div { class: "sheet-list",
                    for &s in Sport::ALL {
                        button { key: "{s.key()}", class: "chip", "aria-pressed": "{*sport.read() == s}", onclick: move |_| { sport.set(s); app.set(|p| p.last_sport = s); all.set(false); },
                            Glyph { icon: sport_icon(s), size: 20 } "{s.name()}"
                        }
                    }
                }
            }
        }
        if let Some(choice) = asking.read().clone() { Permissions { choice, onclose: move |()| asking.set(None) } }
    }
}

#[component]
fn SensorsRow() -> Element {
    let app = use_context::<App>();
    let sensors = app.profile.read().sensors.clone();
    let names: Vec<String> = sensors.iter().map(|s| s.name.clone()).collect();
    rsx! {
        Row {
            icon: Icon::Bluetooth,
            title: if names.is_empty() { "Add a heart-rate sensor".to_string() } else { names.join(", ") },
            text: if names.is_empty() { "A strap, or a watch or band that broadcasts." } else { "Connects when you start." },
            onclick: move |()| app.open(Screen::Sensors),
        }
    }
}

/// Says why before the system asks. Every one of them can be refused.
#[component]
fn Permissions(choice: Choice, onclose: EventHandler<()>) -> Element {
    let mut app = use_context::<App>();
    // The list as it was when the sheet opened, so that nothing jumps while the system asks.
    let needed = use_hook(|| run::missing(app, choice.sport));
    let mut sent = use_signal(|| false);
    let (first, second) = (choice.clone(), choice.clone());
    use_effect(move || {
        let answered = !app.asked.read().granted.is_empty() || !app.asked.read().refused.is_empty();
        if answered && *sent.peek() {
            sent.set(false);
            onclose.call(());
            run::begin(app, &first);
        }
    });
    let mut names: Vec<&'static str> = needed.iter().map(|n| n.0).collect();
    if names.contains(&system::LOCATION) {
        names.push(system::COARSE);
    }
    rsx! {
        Sheet { title: "Before the first start", onclose,
            p { class: "muted", "Android asks for these one after the other. You can say no; the recording then works with what is left." }
            for (_, name, why) in needed.iter() {
                div { key: "{name}", b { "{name}" } p { class: "muted", "{why}" } }
            }
            button { class: "button lamp full", disabled: *sent.read(), onclick: move |_| {
                app.asked.set(system::Asked::default());
                sent.set(true);
                system::request(&names);
            }, "Go on" }
            button { class: "text-button", onclick: move |_| { onclose.call(()); run::begin(app, &second); }, "Start without them" }
        }
    }
}
