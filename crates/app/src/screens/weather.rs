// SPDX-License-Identifier: Apache-2.0
//! The weather of an activity. Off until it is switched on.

use crate::{
    model::App,
    ui::parts::{Stat, Switch},
};
use dioxus::prelude::*;
use paceborne_core::{geo::Pos, Activity, Units};
use paceborne_map::net::{Ask, Fetch, Http};
use paceborne_train::weather::{address, read, Weather, KEY, SOURCE};

pub fn of(activity: &Activity) -> Option<Weather> {
    serde_json::from_value(activity.extra.get(KEY)?.clone()).ok()
}

#[component]
pub fn Setting() -> Element {
    let app = use_context::<App>();
    rsx! {
        Switch {
            title: "Weather of your activities",
            text: "When you open an outdoor activity, {SOURCE} gets its day and its place, rounded to about 10 km. Nothing else is sent.",
            on: app.profile.read().weather,
            onchange: move |on| app.set(|p| p.weather = on),
        }
    }
}

/// Shows what is known, and asks once for what is not.
#[component]
pub fn WeatherCard(activity: Activity, first: Pos) -> Element {
    let app = use_context::<App>();
    let units = app.profile.read().units;
    let known = of(&activity);
    let mut failed = use_signal(|| false);
    let (id, start, missing) = (activity.id.clone(), activity.start_ms, known.is_none());
    use_future(move || {
        let id = id.clone();
        async move {
            if !missing || !app.profile.peek().weather || *app.sample.peek() {
                return;
            }
            let Some(url) = address(first, start, chrono::Utc::now().timestamp_millis()) else { return };
            let answer =
                tokio::task::spawn_blocking(move || Http::default().fetch(&Ask { url: &url, ..Ask::default() })).await;
            let found = answer.ok().and_then(Result::ok).filter(|a| a.status == 200).and_then(|a| read(&a.body, start));
            let (Some(w), Some(mut now)) = (found, app.activity(&id)) else { return failed.set(true) };
            if let Ok(value) = serde_json::to_value(w) {
                now.extra.insert(KEY.into(), value);
                app.save_activity(now);
            }
        }
    });
    let Some(w) = known else {
        return rsx! {
            if failed() { p { class: "fine", "The weather could not be loaded. It is tried again when you come back to this page." } }
        };
    };
    let imperial = units == Units::Imperial;
    let (warmth, degree) = if imperial { (w.celsius * 1.8 + 32.0, "\u{b0}F") } else { (w.celsius, "\u{b0}C") };
    let speed = |v: f64| if imperial { v * 2.236_94 } else { v * 3.6 };
    rsx! {
        section { class: "card",
            h2 { "Weather at the start" }
            dl { class: "stats",
                Stat { name: w.sky().unwrap_or("Temperature"), value: "{warmth.round()}", unit: degree }
                if let Some(v) = w.wind {
                    Stat { name: w.wind_from().map_or_else(|| "Wind".to_string(), |n| format!("Wind from {n}")), value: "{speed(v).round()}", unit: if imperial { "mph" } else { "km/h" } }
                }
                if let Some(h) = w.humidity { Stat { name: "Humidity", value: "{h.round()}", unit: "%" } }
                if let Some(r) = w.rain.filter(|r| *r > 0.0) { Stat { name: "Rain in that hour", value: "{r:.1}", unit: "mm" } }
            }
            p { class: "fine", "From a weather model for the area, not measured where you were. Weather data by {SOURCE}, CC BY 4.0." }
        }
    }
}
