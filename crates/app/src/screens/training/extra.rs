// SPDX-License-Identifier: Apache-2.0
//! What the page of an activity says beyond what was recorded.

use super::{
    parts::Why,
    records::text_of,
    zones::{ranges, ZoneBars},
    Training,
};
use crate::{
    model::{day_name, App, Screen},
    ui::parts::Stat,
};
use chrono::NaiveDate;
use dioxus::prelude::*;
use paceborne_core::{sport::Rate, units::clock, Point, Sport};
use paceborne_train::{
    best::power_by_second,
    courses,
    effort::{weighted_power, work_kj},
    facts, insight, ride,
    zones::Zones,
};
use std::fmt::Write as _;


/// One time on a course: the day, the moving seconds and whether it is the activity on the page.
#[derive(Clone, Debug, PartialEq)]
struct Time {
    day: NaiveDate,
    seconds: f64,
    here: bool,
}

/// Where the points lie on a small chart: left to right from the oldest time to the newest,
/// and from the quickest at the top to the slowest at the bottom. Nothing for fewer than two.
fn places(seconds: &[f64]) -> Option<Vec<(f64, f64)>> {
    if seconds.len() < 2 {
        return None;
    }
    let (quick, slow) = seconds.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let n = seconds.len() as f64;
    Some(
        seconds
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let x = (i as f64 + 0.5) / n * 100.0;
                let y = if slow > quick { 8.0 + (s - quick) / (slow - quick) * 84.0 } else { 50.0 };
                (x, y)
            })
            .collect(),
    )
}

/// The times on one course at a glance, with one point for each time and the quickest at the top.
#[component]
fn CourseTimes(times: Vec<Time>) -> Element {
    let seconds: Vec<f64> = times.iter().map(|t| t.seconds).collect();
    let Some(at) = places(&seconds) else { return rsx! {} };
    let count = times.len();
    let (first, last) = (&times[0], &times[count - 1]);
    let quick = seconds.iter().copied().fold(f64::MAX, f64::min);
    let mut path = String::new();
    for (i, (x, y)) in at.iter().enumerate() {
        let _ = write!(path, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, x * 6.0, y);
    }
    let quickest = match times.iter().position(|t| t.seconds <= quick) {
        Some(i) => format!(" The quickest is {} on {}.", clock(quick), day_name(times[i].day)),
        None => String::new(),
    };
    let latest = if last.seconds < first.seconds {
        format!(" The latest is {} quicker than the first.", clock(first.seconds - last.seconds))
    } else if last.seconds > first.seconds {
        format!(" The latest is {} slower than the first.", clock(last.seconds - first.seconds))
    } else {
        " The latest is the same time as the first.".to_string()
    };
    let here = times.iter().position(|t| t.here).map(|i| {
        let place = times.iter().filter(|t| t.seconds < times[i].seconds).count() + 1;
        format!(
            " This activity is {} on {}, number {place} of {count}.",
            clock(times[i].seconds),
            day_name(times[i].day)
        )
    });
    let summary = format!(
        "{count} times on this course, from {} on {} to {} on {}.{quickest}{latest}{}",
        clock(first.seconds),
        day_name(first.day),
        clock(last.seconds),
        day_name(last.day),
        here.unwrap_or_default()
    );
    rsx! {
        figure { class: if count > 30 { "trend course-times dense" } else { "trend course-times" },
            figcaption { "aria-hidden": "true", span { class: "course-hint", "Quicker is higher ↑" } }
            div { class: "trend-plot", style: "height:120px", role: "img", "aria-label": "{summary}",
                svg { view_box: "0 0 600 100", preserve_aspect_ratio: "none", "aria-hidden": "true", path { d: "{path}" } }
                for (i, t) in times.iter().enumerate() {
                    i { key: "{i}", class: if t.here { "trend-point at" } else { "trend-point" }, style: "left:{at[i].0:.2}%;top:{at[i].1:.1}%" }
                }
            }
            div { class: "chart-names", "aria-hidden": "true",
                span { "{first.day.format(\"%-d %b\")}" }
                span { "{times[count / 2].day.format(\"%-d %b\")}" }
                span { "{day_name(last.day)}" }
            }
            details { class: "trend-table",
                summary { "All {count} times as a list" }
                table {
                    thead { tr { th { scope: "col", "Day" } th { scope: "col", "Time" } th { scope: "col", "" } } }
                    tbody {
                        for (i, t) in times.iter().enumerate().rev() {
                            tr { key: "{i}",
                                td { "{t.day.format(\"%a %-d %b\")}" }
                                td { "{clock(t.seconds)}" }
                                td { if t.here { "This activity" } else { "" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The outing in a few sentences, and the best three things about it.
#[component]
pub fn InShort(id: String, points: Memo<Vec<Point>>) -> Element {
    let app = use_context::<App>();
    let training = use_context::<Training>();
    let words = use_memo(move || {
        let units = app.profile.read().units;
        let all = training.all.read();
        let this = all.iter().find(|i| i.id == id)?;
        Some((facts::summary(this, &all, &points.read(), units), facts::top(this, &all)))
    });
    let Some((text, top)) = words.read().clone() else { return rsx! {} };
    if text.is_empty() && top.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "card",
            h2 { "In short" }
            p { class: "prose", {text.join(" ")} }
            if !top.is_empty() {
                ul { class: "facts", for fact in top { li { key: "{fact}", "{fact}" } } }
            }
        }
    }
}

/// Power from a meter, or a rough estimate for a ride without one.
#[component]
pub fn PowerCard(sport: Sport, points: Memo<Vec<Point>>) -> Element {
    let training = use_context::<Training>();
    let numbers = use_memo(move || {
        let points = points.read();
        let who = training.who.read();
        if points.iter().all(|p| p.power.is_none()) {
            let mean = ride::estimate(sport, who.weight_kg, &points)?;
            return Some((mean, None, None, None));
        }
        let watts = power_by_second(&points);
        let mean = watts.iter().sum::<f64>() / watts.len().max(1) as f64;
        let weighted = weighted_power(&points);
        let share = weighted.zip(who.threshold_power.filter(|_| sport.is_ride())).map(|(w, t)| w / t);
        Some((mean, weighted, share, Some(work_kj(&points))))
    });
    let Some((mean, weighted, share, work)) = *numbers.read() else { return rsx! {} };
    rsx! {
        section { class: "card",
            h2 { "Power" }
            dl { class: "stats",
                Stat { name: if work.is_some() { "Average" } else { "Average, estimate" }, value: "{mean.round()}", unit: "W" }
                if let Some(w) = weighted { Stat { name: "Weighted", value: "{w.round()}", unit: "W" } }
                if let Some(s) = share { Stat { name: "Of your threshold", value: "{(s * 100.0).round()}", unit: "%" } }
                if let Some(k) = work { Stat { name: "Work", value: "{k.round()}", unit: "kJ" } }
            }
            if work.is_some() {
                p { class: "fine", "In the weighted power hard parts count more, as they do for the body: the mean over 30 seconds, to the fourth power, averaged." }
            } else {
                p { class: "fine", "From your weight, your speed and the slopes, as if there were no wind." }
                Why { topic: "ride-power" }
            }
        }
    }
}

#[component]
pub fn Extra(id: String) -> Element {
    let app = use_context::<App>();
    let training = use_context::<Training>();
    let units = app.profile.read().units;
    let all = training.all.read();
    let Some(i) = all.iter().find(|i| i.id == id) else { return rsx! {} };
    let sport = i.entry.sport;
    let records = insight::records(&all);
    let reached: Vec<(String, String, usize)> =
        records.of(&id).into_iter().map(|(place, m)| (m.kind.name(), text_of(m, units), place)).collect();
    let zones = Zones::heart(&training.who.read(), sport).filter(|z| z.zones.len() == i.heart_zones.len());
    let timed: f64 = i.heart_zones.iter().sum();
    let same = insight::matched(&all, &id);
    let speeds: Vec<_> = same
        .iter()
        .filter(|i| i.entry.moving_s > 0.0)
        .map(|i| (i.entry.day, i.entry.meters / i.entry.moving_s))
        .collect();
    let trend = courses::trend(&speeds);
    let quickest = same.iter().map(|i| i.entry.moving_s).fold(f64::MAX, f64::min);
    let flat = i.flat_speed.filter(|_| sport.rate() == Rate::Pace && i.entry.ascent > 30.0);
    rsx! {
        if !reached.is_empty() {
            section { class: "card",
                h2 { if reached.iter().any(|r| r.2 == 1) { "A record" } else { "Among your best" } }
                for (name, value, place) in reached {
                    div { key: "{name}", class: "reached",
                        span { "{name}" }
                        b { "{value}" }
                        span { match place { 1 => "best ever", 2 => "2nd best", _ => "3rd best" } }
                    }
                }
            }
        }
        if i.effort.is_some() || i.intensity.total() >= 1.0 || i.vo2.is_some() || flat.is_some() {
            section { class: "card",
                h2 { "Training effect" }
                dl { class: "stats",
                    if let Some(e) = &i.effort { Stat { name: "Effort", value: "{e.score:.0}" } }
                    if i.intensity.total() >= 1.0 { Stat { name: "Intensity minutes", value: "{i.intensity.total():.0}" } }
                    if let Some(v) = i.vo2 { Stat { name: "VO2 max, estimate", value: "{v.value:.0}" } }
                    if let Some(v) = flat { Stat { name: "Pace on level ground", value: units.rate(sport, Some(v)), unit: units.rate_name(sport) } }
                }
                if let Some(e) = &i.effort { p { class: "fine", "Effort {e.method.name()}. An hour as hard as you can is 100." } }
                Why { topic: "effort" }
            }
        }
        if let Some(z) = zones.filter(|_| timed > 60.0) {
            section { class: "card",
                h2 { "Heart-rate zones" }
                ZoneBars { names: z.zones.iter().map(|z| z.name.clone()).collect::<Vec<_>>(), ranges: ranges(&z, |v| format!("{v:.0}"), "bpm"), seconds: i.heart_zones.clone() }
                Why { topic: "heart-zones" }
            }
        }
        if same.len() > 1 {
            {
                let times: Vec<Time> = same
                    .iter()
                    .map(|other| Time { day: other.entry.day, seconds: other.entry.moving_s, here: other.id == id })
                    .collect();
                rsx! {
                    section { class: "card",
                        h2 { "The same course, {same.len()} times" }
                        CourseTimes { times }
                        for other in same.iter().rev().take(6) {
                    {
                        let (key, here) = (other.id.clone(), other.id == id);
                        rsx! {
                            button { key: "{key}", class: if here { "reached here" } else { "reached" }, disabled: here, onclick: move |_| app.open(Screen::Activity(key.clone())),
                                span { "{day_name(other.entry.day)}" }
                                b { "{clock(other.entry.moving_s)}" }
                                span { if other.entry.moving_s <= quickest { "quickest" } else { "+{clock(other.entry.moving_s - quickest)}" } }
                            }
                        }
                    }
                }
                if let Some(t) = trend {
                    p { class: "fine", if t.fit < 0.2 { "Your pace here stays about the same." } else if t.per_month > 0.0 { "You are getting quicker here." } else { "You have been slower here lately." } }
                }
                Why { topic: "same-course" }
            }
        }
    }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_puts_the_quickest_at_the_top() {
        let two = places(&[3000.0, 2400.0]).unwrap();
        assert_eq!(two.len(), 2);
        assert!(two[0].0 < two[1].0, "the oldest on the left");
        assert!(two[1].1 < two[0].1, "the quicker higher");
        assert_eq!((two[0].1, two[1].1), (92.0, 8.0));
        let level = places(&[3000.0, 3000.0]).unwrap();
        assert!(level.iter().all(|(_, y)| *y == 50.0));
        let many: Vec<f64> = (0..50).map(|i| 1800.0 + f64::from(i) * 3.0).collect();
        let points = places(&many).unwrap();
        assert_eq!(points.len(), 50);
        assert!(points.iter().all(|(x, y)| (0.0..100.0).contains(x) && (8.0..=92.0).contains(y)));
        assert_eq!(places(&[3000.0]), None);
    }
}
