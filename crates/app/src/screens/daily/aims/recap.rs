// SPDX-License-Identifier: Apache-2.0
//! The look back at a week, a month or a year.

use super::{badges::Medal, row_text, WEEK};
use crate::{
    model::{today, App, Screen},
    screens::daily::{data::Daily, parts::Wait},
    ui::{
        icons::{sport as sport_icon, Glyph, Icon},
        parts::{Empty, Head, Row, Segments},
    },
};
use chrono::Days;
use dioxus::prelude::*;
use paceborne_core::units::duration;
use paceborne_drive::{goals::Every, recap::recap};
use paceborne_train::totals::Period;

const PERIODS: [Period; 3] = [Period::Week, Period::Month, Period::Year];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[component]
pub fn RecapPage() -> Element {
    let app = use_context::<App>();
    let daily = use_context::<Daily>();
    let known = daily.known.read();
    let units = app.profile.read().units;
    let mut which = use_signal(|| 0usize);
    // On Monday the week before says more than an empty one.
    let mut day =
        use_signal(|| if today() == Period::Week.start(today(), WEEK) { today() - Days::new(1) } else { today() });
    let period = PERIODS[*which.read()];
    let start = period.start(*day.read(), WEEK);
    let Some(k) = known.as_ref() else {
        return rsx! { Head { title: "Look back" } Wait {} };
    };
    let r = recap(&k.facts, period, start, WEEK, k.today, units);
    let title = r.as_ref().map_or_else(|| start.format("%-d %B %Y").to_string(), |r| r.title.clone());
    let last = period.next(start) > k.today;
    let most = r.as_ref().map_or(1, |r| r.weekdays.iter().copied().max().unwrap_or(1).max(1));
    let time = r.as_ref().map_or(1.0, |r| r.sports.first().map_or(1.0, |s| s.1.max(1.0)));
    rsx! {
        Head { title: "Look back" }
        Segments { label: "Time", options: ["Week", "Month", "Year"].map(String::from).to_vec(), chosen: *which.read(), onchange: move |i| { which.set(i); day.set(today()); } }
        div { class: "day-pick",
            button { class: "icon-button", "aria-label": "Before", onclick: move |_| day.set(start - Days::new(1)), Glyph { icon: Icon::Back, size: 20 } }
            h2 { "aria-live": "polite", "{title}" }
            button { class: "icon-button", "aria-label": "After", disabled: last, onclick: move |_| day.set(period.next(start)), Glyph { icon: Icon::Next, size: 20 } }
        }
        if let Some(r) = r {
            section { class: "card",
                if r.open { p { class: "over", "Not over yet, so it is held against as many days of the time before" } }
                p { class: "lead", "{r.summary}" }
                if r.streak > 1 { p { class: "muted", "Active {row_text(r.streak, Every::Week)}." } }
            }
            div { class: "columns",
                section { class: "card",
                    h2 { "In numbers" }
                    ul { class: "plain-list",
                        for l in r.lines.iter() {
                            li { key: "{l.what.name()}", b { "{l.what.name()}" } p { "{l.text}" }
                                if let Some((d, v)) = l.best.filter(|b| r.lines.len() > 1 && !(l.what.is_counted() && b.1 <= 1.0)) { p { class: "fine", "Best: {l.what.text(v, units)}, {d.format(\"%A, %-d %B\")}" } }
                            }
                        }
                    }
                }
                div {
                    if !r.sports.is_empty() {
                        section { class: "card",
                            h2 { "Activities" }
                            ul { class: "plain-list",
                                for (sport, minutes, n) in r.sports.iter() {
                                    li { key: "{sport:?}",
                                        div { class: "between", b { class: "with-icon", Glyph { icon: sport_icon(*sport), size: 20 } "{sport.name()}" } span { if n.to_string() == "1" { "once" } else { "{n} times" } ", {duration(minutes * 60.0)}" } }
                                        div { class: "meter", "aria-hidden": "true", i { style: "width:{minutes / time * 100.0:.0}%" } }
                                    }
                                }
                            }
                            div { class: "week-bars", role: "img", "aria-label": "Activities by day of the week",
                                for (i, n) in r.weekdays.iter().enumerate() { div { key: "{i}", b { if *n > 0 { "{n}" } } i { style: "height:{*n as f64 / most as f64 * 100.0:.0}%" } span { "{DAYS[i]}" } } }
                            }
                        }
                    }
                    if let Some(id) = r.longest.clone() {
                        div { class: "rows", Row { icon: Icon::Clock, title: "The longest one", text: app.activity(&id).map(|a| a.name).filter(|n| !n.is_empty()).unwrap_or("Open the activity".into()), onclick: move |()| app.open(Screen::Activity(id.clone())) } }
                    }
                    if !r.badges.is_empty() {
                        section { class: "card", h2 { "New badges" } div { class: "medals", for b in r.badges.iter() { Medal { key: "{b.key}{b.level}", badge: b.clone(), units } } } }
                    }
                }
            }
        } else {
            section { class: "card", Empty { icon: Icon::Clock, title: "Nothing is known about this time", text: "Go to a later one, or bring in older data from your tracker." } }
        }
    }
}
