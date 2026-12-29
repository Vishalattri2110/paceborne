// SPDX-License-Identifier: Apache-2.0
use super::{
    parts::{Nothing, Why, Working},
    Training,
};
use crate::{
    model::{day_name, today, App},
    ui::{
        icons::Icon,
        parts::{Empty, Head, Stat},
    },
};
use dioxus::prelude::*;
use paceborne_core::{units::clock, Sport};
use paceborne_train::{
    insight,
    race::{self, Prediction},
};

pub const DISTANCES: [(f64, &str); 5] = [
    (5000.0, "5 km"),
    (10_000.0, "10 km"),
    (16_093.4, "10 miles"),
    (race::HALF, "Half marathon"),
    (race::MARATHON, "Marathon"),
];

/// Whole minutes of a range need no seconds.
pub fn rough(seconds: f64) -> String {
    clock((seconds / 5.0).round() * 5.0)
}

#[component]
pub fn Races() -> Element {
    let app = use_context::<App>();
    let training = use_context::<Training>();
    let units = app.profile.read().units;
    let shown = insight::shown(&training.all.read());
    let list: Vec<(Prediction, &str)> =
        DISTANCES.iter().filter_map(|(m, name)| Some((race::predict(&shown, *m, today())?, *name))).collect();
    let index = insight::running_index(&training.all.read(), today());
    let Some((first, _)) = list.first().copied() else {
        return rsx! {
            Head { title: "Race times" }
            Working {}
            Nothing { div { class: "card",
                Empty { icon: Icon::Clock, title: "One quicker run is needed", text: "From a run of at least 1.5 km in the last three months, this page says what you could reach over other distances." }
            } }
        };
    };
    let from = first.from;
    let entered = app.profile.read().threshold_speed.is_some();
    rsx! {
        Head { title: "Race times" }
        Working {}
        section { class: "rows",
            for (p, name) in list {
                div { key: "{name}", class: "race",
                    div { h3 { "{name}" } span { class: "muted", "{units.rate(Sport::Run, Some(p.meters / p.likely))} {units.rate_name(Sport::Run)}" } }
                    div { b { "{rough(p.likely)}" } span { class: "muted", "{rough(p.fast)} to {rough(p.slow)}" } }
                }
            }
        }
        section { class: "card",
            h2 { "Where this comes from" }
            p { "Your 5 km estimate rests on {units.distance_named(from.meters)} in {clock(from.seconds)}, {day_name(from.day)}"
                if from.race { ", a race." } else { ", in training. A race or a run at full effort makes it better." }
            }
            p { class: "muted", "The large number is the likely time on a flat course in good weather, the small ones a very good and a hard day. A distance far from what you have run is less certain, and no formula knows whether you did the long runs." }
            dl { class: "stats",
                if let Some(i) = index { Stat { name: "Running index", value: "{i:.1}" } }
                if let Some(v) = training.who.read().threshold_speed {
                    Stat { name: if entered { "Threshold pace, entered" } else { "Threshold pace, estimate" }, value: units.rate(Sport::Run, Some(v)), unit: units.rate_name(Sport::Run) }
                }
            }
            Why { topic: "race-times" }
        }
    }
}
