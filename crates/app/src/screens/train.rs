// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{date_of, day_name, local, today, week_of, App, Screen},
    ui::{
        charts::{Bar, Bars},
        icons::{sport, Glyph, Icon},
        parts::{Empty, TabHead},
    },
};
use chrono::Days;
use dioxus::prelude::*;
use paceborne_core::{sport::Rate, units::duration, Activity};

/// One activity in a list.
#[component]
pub fn ActivityRow(activity: Activity) -> Element {
    let app = use_context::<App>();
    let units = app.profile.read().units;
    let s = &activity.summary;
    let when = local(activity.start_ms, activity.offset_min);
    let mut text = format!("{}, {}", day_name(when.date_naive()), when.format("%H:%M"));
    if activity.sport.rate() != Rate::None && s.avg_speed.is_some() {
        text += &format!(" \u{b7} {} {}", units.rate(activity.sport, s.avg_speed), units.rate_name(activity.sport));
    }
    let story = activity.extra.contains_key("mission");
    let id = activity.id.clone();
    rsx! {
        button { class: "row", onclick: move |_| app.open(Screen::Activity(id.clone())),
            span { class: if story { "badge lamp" } else { "badge" }, Glyph { icon: if story { Icon::Story } else { sport(activity.sport) }, size: 22 } }
            span { class: "row-text", b { "{activity.title()}" } span { "{text}" } }
            span { class: "row-value",
                if s.meters >= 10.0 { "{units.distance_named(s.meters)}" } else { "{duration(s.moving_s)}" }
            }
        }
    }
}

#[component]
pub fn Train() -> Element {
    let app = use_context::<App>();
    let activities = app.activities.read();
    let units = app.profile.read().units;
    let mut shown = use_signal(|| 40usize);
    if activities.is_empty() {
        return rsx! {
            TabHead { title: "Train" }
            div { class: "card",
                Empty { icon: Icon::Run, title: "Nothing recorded yet", text: "Your runs, walks and rides will be listed here, week by week.",
                    button { class: "button lamp", onclick: move |_| app.open(Screen::Start(None)), "Record something" }
                }
            }
        };
    }
    let monday = week_of(today());
    let weeks: Vec<Bar> = (0..12u64)
        .rev()
        .map(|back| {
            let from = monday - Days::new(back * 7);
            let to = from + Days::new(7);
            let meters: f64 =
                activities.iter().filter(|a| (from..to).contains(&date_of(a))).map(|a| a.summary.meters).sum();
            Bar {
                value: meters,
                label: if back % 3 == 2 || back == 0 { from.format("%-d %b").to_string() } else { String::new() },
                text: units.distance_named(meters),
                strong: back == 0,
            }
        })
        .collect();
    let this = weeks.last().map_or(0.0, |b| b.value);
    let before: f64 = weeks[7..11].iter().map(|b| b.value).sum::<f64>() / 4.0;
    let mut groups: Vec<(String, f64, Vec<Activity>)> = Vec::new();
    let mut last = None;
    for a in activities.iter().take(*shown.read()) {
        let week = week_of(date_of(a));
        if last != Some(week) {
            last = Some(week);
            let name = match (monday - week).num_days() / 7 {
                0 => "This week".to_string(),
                1 => "Last week".to_string(),
                _ => format!("Week of {}", day_name(week)),
            };
            groups.push((name, 0.0, Vec::new()));
        }
        if let Some(group) = groups.last_mut() {
            group.1 += a.summary.meters;
            group.2.push(a.clone());
        }
    }
    let more = activities.len() > *shown.read();
    rsx! {
        TabHead { title: "Train" }
        section { class: "card",
            div {
                p { class: "muted", "Distance this week" }
                p { class: "big", "{units.distance(this)}" small { " {units.long_name()}" } }
                p { class: "fine", "Four weeks before, on average: {units.distance_named(before)}" }
            }
            Bars { bars: weeks, height: 110 }
        }
        for (name, meters, list) in groups {
            section { key: "{name}",
                div { class: "section-head", style: "margin-bottom:.5rem",
                    h2 { "{name}" }
                    span { class: "muted", "{units.distance_named(meters)}" }
                }
                div { class: "rows",
                    for a in list { ActivityRow { key: "{a.id}", activity: a } }
                }
            }
        }
        if more {
            button { class: "button second full", onclick: move |_| shown += 60, "Show older ones" }
        }
    }
}
