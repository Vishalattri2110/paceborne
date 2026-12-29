// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{ago, day_name, local, midnight, today, App, Screen},
    system::origin_name,
    ui::{
        charts::{Bar, Bars, Line},
        icons::{Glyph, Icon},
        parts::{Empty, Head, Row, TabHead},
    },
};
use chrono::{Days, NaiveDate};
use dioxus::prelude::*;
use paceborne_core::{
    units::{count, duration},
    Units,
};
use paceborne_health::{Day, Kind, Sleep, StageKind};

pub fn kind_icon(kind: Kind) -> (Icon, &'static str) {
    match kind {
        Kind::Steps => (Icon::Steps, "move"),
        Kind::Distance => (Icon::Route, "move"),
        Kind::Floors | Kind::Ascent => (Icon::Stairs, "move"),
        Kind::Energy | Kind::ActiveEnergy => (Icon::Flame, "lamp"),
        Kind::Heart | Kind::BloodPressure => (Icon::Heart, "heart"),
        Kind::RestingHeart | Kind::Hrv => (Icon::Pulse, "heart"),
        Kind::Breathing | Kind::Vo2Max => (Icon::Lungs, "water"),
        Kind::Oxygen => (Icon::Oxygen, "water"),
        Kind::SkinTemperature | Kind::BodyTemperature => (Icon::Thermo, "lamp"),
        Kind::Weight | Kind::BodyFat => (Icon::Scale, ""),
        Kind::Glucose => (Icon::Water, "heart"),
        Kind::Water => (Icon::Water, "water"),
        Kind::Food => (Icon::Food, "lamp"),
    }
}

/// A value and its unit as people read them.
fn shown(kind: Kind, value: f64, value2: Option<f64>, units: Units) -> (String, String) {
    let unit = kind.unit().to_string();
    match kind {
        Kind::Steps => (count(value.round() as i64), String::new()),
        Kind::Distance => (units.distance(value), units.long_name().into()),
        Kind::Ascent => (units.height(value), String::new()),
        Kind::BloodPressure => (format!("{}/{}", value.round(), value2.unwrap_or(0.0).round()), unit),
        Kind::Energy | Kind::ActiveEnergy | Kind::Food => (count(value.round() as i64), unit),
        Kind::Weight if units == Units::Imperial => (format!("{:.1}", value * 2.204_623), "lb".into()),
        Kind::Weight
        | Kind::BodyFat
        | Kind::Breathing
        | Kind::BodyTemperature
        | Kind::Glucose
        | Kind::Water
        | Kind::Vo2Max => (format!("{value:.1}"), unit),
        Kind::SkinTemperature => (format!("{value:+.1}"), unit),
        _ => (format!("{}", value.round()), unit),
    }
}

/// Kinds that have a tile when there is a value, in this order.
const TILES: [Kind; 17] = [
    Kind::Steps,
    Kind::RestingHeart,
    Kind::Hrv,
    Kind::Distance,
    Kind::Floors,
    Kind::Energy,
    Kind::Heart,
    Kind::Breathing,
    Kind::Oxygen,
    Kind::SkinTemperature,
    Kind::Vo2Max,
    Kind::Weight,
    Kind::BodyFat,
    Kind::BloodPressure,
    Kind::Glucose,
    Kind::Water,
    Kind::Food,
];

#[component]
pub fn Health() -> Element {
    let app = use_context::<App>();
    let mut date = use_signal(today);
    if !app.has_health() {
        return rsx! {
            TabHead { title: "Health" }
            div { class: "card",
                Empty { icon: Icon::Pulse, title: "No health data yet",
                    text: "Watches, bands, rings and scales write to Health Connect on your phone. Paceborne reads it from there and keeps it on this device.",
                    if crate::system::IS_ANDROID {
                        button { class: "button lamp", onclick: move |_| app.open(Screen::Connect), "Connect a tracker" }
                    }
                }
            }
        };
    }
    let shown_day = *date.read();
    let day = app.day(shown_day);
    let units = app.profile.read().units;
    let missing: Vec<&str> = [(Kind::Oxygen, "Blood oxygen"), (Kind::Floors, "Floors")]
        .iter()
        .filter(|(k, _)| day.get(*k).is_none())
        .map(|m| m.1)
        .collect();
    rsx! {
        TabHead { title: "Health" }
        div { class: "section-head", style: "margin:0;align-items:center",
            button { class: "icon-button", "aria-label": "Day before", onclick: move |_| date.with_mut(|d| *d = *d - Days::new(1)), Glyph { icon: Icon::Back, size: 20 } }
            h2 { "aria-live": "polite", "{day_name(shown_day)}" }
            button { class: "icon-button", "aria-label": "Day after", disabled: shown_day >= today(), style: if shown_day >= today() { "visibility:hidden" }, onclick: move |_| date.with_mut(|d| *d = *d + Days::new(1)), Glyph { icon: Icon::Next, size: 20 } }
        }
        SleepCard { sleep: day.sleep.clone() }
        div { class: "tiles",
            for kind in TILES {
                if day.get(kind).is_some() { Tile { key: "{kind.key()}", kind, day: day.clone(), units } }
            }
        }
        if !missing.is_empty() {
            p { class: "fine", "Not here: {missing.join(\", \").to_lowercase()}. Either no device measures it, or its app does not share it." }
        }
        Sources {}
        p { class: "fine", "Paceborne is not a medical device. These numbers come from consumer devices and can be wrong. If something worries you, see a doctor." }
    }
}

#[component]
fn Tile(kind: Kind, day: Day, units: Units) -> Element {
    let app = use_context::<App>();
    let Some(v) = day.get(kind) else { return rsx! {} };
    let (icon, tone) = kind_icon(kind);
    let (value, unit) = shown(kind, v.value, v.value2, units);
    let from = v.origins.iter().map(|o| origin_name(o)).collect::<Vec<_>>().join(", ");
    rsx! {
        button { class: "tile", onclick: move |_| app.open(Screen::Kind(kind)),
            span { class: "tile-name", span { class: "tone-{tone}", Glyph { icon, size: 18 } } "{kind.name()}" }
            b { "{value}" if !unit.is_empty() { small { " {unit}" } } }
            span { "{from}" }
        }
    }
}

#[component]
fn SleepCard(sleep: Option<Sleep>) -> Element {
    let app = use_context::<App>();
    let Some(sleep) = sleep else {
        return rsx! {
            section { class: "card",
                span { class: "tile-name", span { class: "tone-sleep", Glyph { icon: Icon::Moon, size: 18 } } "Sleep" }
                p { class: "muted", "Nothing was recorded for this night." }
            }
        };
    };
    let at = |ms: i64| local(ms, sleep.offset_min).format("%H:%M").to_string();
    rsx! {
        button { class: "card press", onclick: move |_| app.open(Screen::Sleep),
            div { class: "section-head", style: "margin:0",
                span { class: "tile-name", span { class: "tone-sleep", Glyph { icon: Icon::Moon, size: 18 } } "Sleep" }
                span { class: "fine", "{at(sleep.start_ms)} to {at(sleep.end_ms)}" }
            }
            p { class: "big", style: "font-size:2rem", "{duration(sleep.asleep() * 60.0)}" }
            if sleep.has_stages() { Night { sleep: sleep.clone() } }
        }
    }
}

/// The stages over the night.
#[component]
fn Night(sleep: Sleep) -> Element {
    let all = (sleep.end_ms - sleep.start_ms).max(1) as f64;
    let part = |ms: i64| (ms - sleep.start_ms) as f64 / all * 100.0;
    let name = |k: StageKind| match k {
        StageKind::Awake => "awake",
        StageKind::Light => "light",
        StageKind::Deep => "deep",
        StageKind::Rem => "rem",
        StageKind::Asleep => "asleep",
    };
    rsx! {
        div { class: "night", role: "img", "aria-label": "Stages of sleep over the night",
            for (i, s) in sleep.stages.iter().enumerate() {
                i { key: "{i}", class: name(s.kind), style: "left:{part(s.from_ms):.2}%;width:{(part(s.to_ms) - part(s.from_ms)).max(0.4):.2}%" }
            }
        }
        div { class: "legend",
            for (kind, label) in [(StageKind::Awake, "Awake"), (StageKind::Rem, "REM"), (StageKind::Light, "Light"), (StageKind::Deep, "Deep")] {
                div { key: "{label}", span { class: "c-{name(kind)}", "{label}" } b { "{duration(sleep.minutes(kind) * 60.0)}" } }
            }
        }
    }
}

#[component]
fn Sources() -> Element {
    let app = use_context::<App>();
    let origins = app.origins.read();
    let order = app.profile.read().origins.clone();
    let mut sorted: Vec<(String, i64)> = origins.clone();
    sorted.sort_by_key(|o| order.iter().position(|x| *x == o.0).unwrap_or(order.len()));
    let names: Vec<String> = sorted.iter().map(|o| o.0.clone()).collect();
    rsx! {
        section {
            div { class: "section-head", style: "margin-bottom:.5rem", h2 { "Sources" } }
            div { class: "rows",
                for (i, (origin, ms)) in sorted.iter().enumerate() {
                    div { key: "{origin}", class: "row",
                        span { class: "row-text", b { "{origin_name(origin)}" } span { "Newest value {ago(*ms)}" } }
                        if i > 0 {
                            button { class: "text-button", onclick: {
                                let mut names = names.clone();
                                move |_| {
                                    let one = names.remove(i);
                                    names.insert(i - 1, one);
                                    let names = names.clone();
                                    app.set(|p| p.origins = names);
                                    app.reload();
                                }
                            }, "Trust more" }
                        }
                    }
                }
                if crate::system::IS_ANDROID {
                    Row { icon: Icon::Link, title: "Trackers and Health Connect", onclick: move |()| app.open(Screen::Connect) }
                }
            }
            if sorted.len() > 1 {
                p { class: "fine", style: "padding-top:.5rem", "When several sources saw the same walk, only the upper one is counted for that quarter of an hour." }
            }
        }
    }
}

const SPANS: [(&str, u64); 3] = [("Week", 7), ("Month", 30), ("Quarter", 91)];

#[component]
pub fn KindPage(kind: Kind) -> Element {
    let app = use_context::<App>();
    let units = app.profile.read().units;
    let mut span = use_signal(|| 1usize);
    let length = SPANS[*span.read()].1;
    let days: Vec<(NaiveDate, Day)> = use_memo(move || {
        let length = SPANS[*span.read()].1;
        (0..length)
            .rev()
            .map(|i| {
                let d = today() - Days::new(i);
                (d, of_day(app, d))
            })
            .collect::<Vec<_>>()
    })
    .read()
    .clone();
    let values: Vec<Option<f64>> = days.iter().map(|(_, d)| d.get(kind).map(|v| v.value)).collect();
    let known: Vec<f64> = values.iter().flatten().copied().collect();
    let (icon, tone) = kind_icon(kind);
    let mean = (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64);
    let show = |v: f64| {
        let (value, unit) = shown(kind, v, None, units);
        format!("{value} {unit}").trim().to_string()
    };
    let bars: Vec<Bar> = days
        .iter()
        .enumerate()
        .map(|(i, (date, d))| {
            let value = d.get(kind).map_or(0.0, |v| v.value);
            Bar {
                value,
                label: if length == 7 {
                    date.format("%a").to_string()
                } else if i % (length as usize / 4).max(1) == 0 {
                    date.format("%-d %b").to_string()
                } else {
                    String::new()
                },
                text: show(value),
                strong: *date == today(),
            }
        })
        .collect();
    let line_tone = match tone {
        "heart" => "heart",
        "move" => "move",
        _ => "lamp",
    };
    rsx! {
        Head { title: kind.name() }
        crate::ui::parts::Segments { label: "Time", options: SPANS.iter().map(|s| s.0.to_string()).collect::<Vec<_>>(), chosen: *span.read(), onchange: move |i| span.set(i) }
        section { class: "card",
            if let Some(mean) = mean {
                div { class: "hero",
                    span { class: "badge {tone}", Glyph { icon } }
                    div { p { class: "big", style: "font-size:2rem", "{show(mean)}" } p { class: "muted", if kind.is_sum() { "A day, on average" } else { "On average" } } }
                }
                if kind.is_sum() {
                    Bars { bars, tone: if tone == "move" { "move" } else { "" }, height: 150, goal: (kind == Kind::Steps).then(|| f64::from(app.profile.read().goals.steps)) }
                } else if known.len() > 1 {
                    Line { values, label: kind.name(), tone: line_tone, height: 150 }
                    div { class: "chart-names", span { "{days[0].0.format(\"%-d %b\")}" } span { "Today" } }
                }
                dl { class: "stats",
                    crate::ui::parts::Stat { name: "Lowest", value: show(known.iter().copied().fold(f64::INFINITY, f64::min)) }
                    crate::ui::parts::Stat { name: "Highest", value: show(known.iter().copied().fold(f64::NEG_INFINITY, f64::max)) }
                    crate::ui::parts::Stat { name: "Days with a value", value: "{known.len()}" }
                }
            } else {
                Empty { icon, title: "No values in this time", text: "No source has sent any." }
            }
        }
        p { class: "fine", "{about(kind)}" }
    }
}

fn of_day(app: App, date: NaiveDate) -> Day {
    let (from, to) = (midnight(date), midnight(date + Days::new(1)));
    let store = app.store();
    let store = store.borrow();
    let order = app.profile.read().origins.clone();
    Day::new(
        &store.readings(from, to).unwrap_or_default(),
        &store.sleeps(from, to).unwrap_or_default(),
        from,
        to,
        &order,
    )
}

fn about(kind: Kind) -> &'static str {
    match kind {
        Kind::Steps => "Counted by your phone or tracker. Adults over 60 gain most up to about 6,000 to 8,000 steps a day, younger ones up to about 8,000 to 10,000 (Paluch and others, The Lancet Public Health, 2022).",
        Kind::RestingHeart => "The pulse at full rest. It differs a lot from person to person, so compare it with your own values. It often rises for a few days with illness, alcohol, heat or hard training.",
        Kind::Hrv => "How much the time between heartbeats varies during sleep, as RMSSD. Only the comparison with your own values means something.",
        Kind::Oxygen => "How much oxygen the blood carries. Wrist devices are often a few per cent off. If you feel short of breath, see a doctor, whatever the number says.",
        Kind::Vo2Max => "How much oxygen your body can use at full effort. This is an estimate by your device and not a laboratory test.",
        Kind::SkinTemperature => "The change of skin temperature in the night against your usual one.",
        Kind::BloodPressure => "A single value says little. If yours is often 140/90 or higher at rest, talk to a doctor.",
        _ => "Values are shown as the source sent them.",
    }
}

#[component]
pub fn SleepPage() -> Element {
    let app = use_context::<App>();
    let nights: Vec<Sleep> = use_memo(move || {
        let from = midnight(today() - Days::new(13));
        let store = app.store();
        let all = store.borrow().sleeps(from, midnight(today() + Days::new(1))).unwrap_or_default();
        all
    })
    .read()
    .clone();
    let bars: Vec<Bar> = (0..14u64)
        .rev()
        .map(|i| {
            let date = today() - Days::new(i);
            let day = of_day(app, date);
            let minutes = day.sleep.as_ref().map_or(0.0, Sleep::asleep);
            Bar {
                value: minutes,
                label: if i % 2 == 0 { date.format("%-d").to_string() } else { String::new() },
                text: duration(minutes * 60.0),
                strong: i == 0,
            }
        })
        .collect();
    let known: Vec<f64> = bars.iter().map(|b| b.value).filter(|v| *v > 0.0).collect();
    let mean = known.iter().sum::<f64>() / known.len().max(1) as f64;
    let last = of_day(app, today()).sleep.or_else(|| nights.last().cloned());
    rsx! {
        Head { title: "Sleep" }
        if known.is_empty() {
            Empty { icon: Icon::Moon, title: "No nights yet", text: "A tracker that you wear in bed sends them." }
        } else {
            if let Some(last) = last { SleepCard { sleep: Some(last) } }
            section { class: "card",
                div { class: "section-head", style: "margin:0", h2 { "Two weeks" } span { class: "muted", "{duration(mean * 60.0)} on average" } }
                Bars { bars, tone: "sleep", height: 130, goal: Some(420.0) }
                p { class: "fine", "The line is at seven hours, the least that the American Academy of Sleep Medicine advises for adults." }
            }
            p { class: "fine", "Trackers guess the stages from movement and pulse. Total time is fairly reliable, single stages are not." }
        }
    }
}
