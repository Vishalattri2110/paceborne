// SPDX-License-Identifier: Apache-2.0
use super::{
    curves::{ticks, Curves, Series},
    parts::{Nothing, Why, Working},
    Training,
};
use crate::{
    model::{day_name, today, App, Screen},
    ui::{
        icons::Icon,
        parts::{Empty, Head, Segments, Stat},
    },
};
use dioxus::prelude::*;
use paceborne_core::units::{clock, Units};
use paceborne_train::{
    best::{self, Kind, Mark},
    critical, insight,
};

pub fn text_of(mark: &Mark, units: Units) -> String {
    match mark.kind {
        Kind::RunTime(_) | Kind::RideTime(_) => clock(mark.value),
        Kind::LongestRun | Kind::LongestRide | Kind::LongestWalk => units.distance_named(mark.value),
        Kind::BiggestClimb | Kind::MostClimbing => units.height(mark.value),
        Kind::Power(_) => format!("{:.0} W", mark.value),
    }
}

fn group(kind: &Kind) -> usize {
    match kind {
        Kind::RunTime(_) | Kind::LongestRun => 0,
        Kind::LongestWalk => 2,
        _ => 1,
    }
}

fn time_name(seconds: u32) -> String {
    match seconds {
        s if s < 60 => format!("{s} s"),
        s if s < 3600 => format!("{} min", s / 60),
        s => format!("{} h", f64::from(s) / 3600.0),
    }
}

#[component]
pub fn RecordsPage() -> Element {
    let app = use_context::<App>();
    let training = use_context::<Training>();
    let units = app.profile.read().units;
    let all = training.all.read();
    let records = insight::records(&all);
    let groups = ["Running", "Cycling", "Walking"];
    let has: Vec<usize> = (0..3).filter(|g| records.all().any(|(k, _)| group(k) == *g)).collect();
    let mut chosen = use_signal(|| None::<usize>);
    if has.is_empty() {
        return rsx! {
            Head { title: "Records" }
            Working {}
            Nothing { div { class: "card", Empty { icon: Icon::Clock, title: "No records yet", text: "Your best times, longest outings and biggest climbs are found by themselves in what you record or bring in." } } }
        };
    }
    let now = chosen.read().filter(|c| has.contains(c)).unwrap_or(has[0]);
    let curve = best::join_curves(all.iter().map(|i| i.power.as_slice()));
    let fresh =
        best::join_curves(all.iter().filter(|i| (today() - i.entry.day).num_days() <= 42).map(|i| i.power.as_slice()));
    let list: Vec<(String, Vec<Mark>)> = records
        .all()
        .filter(|(k, _)| group(k) == now && !matches!(k, Kind::Power(_)))
        .map(|(k, m)| (k.name(), m.to_vec()))
        .collect();
    rsx! {
        Head { title: "Records" }
        Working {}
        if has.len() > 1 {
            Segments { label: "Sport", options: has.iter().map(|g| groups[*g].to_string()).collect::<Vec<_>>(), chosen: has.iter().position(|g| *g == now).unwrap_or(0),
                onchange: { let has = has.clone(); move |i: usize| chosen.set(Some(has[i])) } }
        }
        if now == 1 && curve.len() > 2 { Power { curve, fresh } }
        div { class: "rows",
            for (name, marks) in list {
                div { key: "{name}", class: "record",
                    h3 { "{name}" }
                    for (i, m) in marks.into_iter().enumerate() {
                        button { key: "{i}", class: if i == 0 { "record-row first" } else { "record-row" },
                            onclick: { let id = m.activity.clone(); move |_| app.open(Screen::Activity(id.clone())) },
                            span { "{i + 1}." }
                            b { "{text_of(&m, units)}" }
                            span { "{day_name(m.day)}" }
                        }
                    }
                }
            }
        }
        Why { topic: "best-efforts" }
    }
}

/// The best mean power for every length of time.
#[component]
fn Power(curve: Vec<(u32, f64)>, fresh: Vec<(u32, f64)>) -> Element {
    let training = use_context::<Training>();
    let of = |list: &[(u32, f64)], name: &str, tone| {
        let at = |t: u32| list.iter().find(|(s, _)| *s == t).map(|(_, w)| *w);
        Series {
            name: name.into(),
            tone,
            values: curve.iter().map(|(t, _)| at(*t)).collect(),
            texts: curve.iter().map(|(t, _)| at(*t).map_or_else(String::new, |w| format!("{w:.0} W"))).collect(),
        }
    };
    let mut series = vec![of(&curve, "Ever", "one")];
    if fresh.len() > 2 {
        series.push(of(&fresh, "Last 6 weeks", "two"));
    }
    let high = curve.iter().map(|c| c.1).fold(0.0, f64::max);
    let names: Vec<String> = curve.iter().map(|(t, _)| time_name(*t)).collect();
    let each = curve.len().div_ceil(5).max(1);
    let marks: Vec<_> = names.iter().cloned().enumerate().step_by(each).collect();
    let grid = ticks(0.0, high).into_iter().map(|v| (v, format!("{v:.0} W"))).collect::<Vec<_>>();
    let start = curve.iter().position(|(t, _)| *t == 1200);
    let model = critical::critical_power(if fresh.len() > 2 { &fresh } else { &curve });
    let threshold = training.who.read().threshold_power;
    let weight = training.who.read().weight_kg;
    rsx! {
        section { class: "card",
            h2 { "Best power by time" }
            Curves { label: "Best mean power by length of time", series, names, marks, grid, start }
            dl { class: "stats",
                if let Some(t) = threshold {
                    Stat { name: "Threshold", value: "{t:.0}", unit: "W" }
                    if let Some(kg) = weight { Stat { name: "Per kilogram", value: "{t / kg:.1}", unit: "W/kg" } }
                }
                if let Some(c) = model { Stat { name: "Critical power", value: "{c.rate:.0}", unit: "W" } }
            }
            Why { topic: "power-curve" }
            if model.is_some() { Why { topic: "critical", text: "What critical power is" } }
        }
    }
}
