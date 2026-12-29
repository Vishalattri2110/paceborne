// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{local, today, App, Screen},
    screens::{maps::TraceCard, photos, private, tags},
    system,
    ui::{
        charts::Line,
        icons::{Glyph, Icon},
        parts::{Empty, Head, Sheet, Stat, Switch},
    },
};
use dioxus::prelude::*;
use paceborne_core::{
    splits::splits,
    sport::Rate,
    units::{clock, count, Units},
    Activity, Lap, Point, Sport,
};
use paceborne_diary::gear::{Gear, Sort};
use paceborne_files::give::{file_name, Format};
use paceborne_story::{base::item_name, director::Outcome};
use paceborne_train::insight::NO_RECORDS;

/// A mean for each of about 120 parts of the time.
fn thin(points: &[Point], value: impl Fn(&Point) -> Option<f64>) -> Vec<Option<f64>> {
    let size = points.len().div_ceil(120).max(1);
    points
        .chunks(size)
        .map(|part| {
            let known: Vec<f64> = part.iter().filter(|p| p.moving).filter_map(&value).collect();
            (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
        })
        .collect()
}

#[component]
pub fn ActivityPage(id: String) -> Element {
    let app = use_context::<App>();
    let units = app.profile.read().units;
    let key = id.clone();
    let points = use_memo(move || app.store().borrow().points(&key).unwrap_or_default());
    let key = id.clone();
    let photos = use_signal(move || app.store().borrow().photos(&key).unwrap_or_default());
    let mut menu = use_signal(|| false);
    let Some(a) = app.activity(&id) else {
        return rsx! {
            Head { title: "Activity" }
            Empty { icon: Icon::Info, title: "This activity is gone", text: "It was deleted, or it belongs to another device." }
        };
    };
    let track = points;
    let points = points.read();
    let s = a.summary.clone();
    let has_route = points.iter().filter(|p| p.pos.is_some()).nth(1).is_some();
    let has_rate = a.sport.rate() != Rate::None && s.meters > 10.0;
    let parts = if has_rate { splits(&points, units.long()) } else { Vec::new() };
    let best = parts.iter().filter(|p| p.meters > units.long() * 0.98).filter_map(|p| p.speed()).fold(0.0, f64::max);
    let when = local(a.start_ms, a.offset_min).format("%A, %-d %B %Y, %H:%M").to_string();
    let outcome: Option<Outcome> = a.extra.get("mission").and_then(|m| serde_json::from_value(m.clone()).ok());
    let pace = thin(&points, |p| p.speed.map(f64::from).filter(|v| *v > 0.3));
    let heart = thin(&points, |p| p.heart.map(f64::from));
    let height = thin(&points, |p| p.alt.map(f64::from));
    let has = |v: &Vec<Option<f64>>| v.iter().flatten().count() > 3;
    let waits = a.extra.contains_key("route_waiting");
    rsx! {
        Head { title: a.title(), sub: when,
            button { class: "icon-button", "aria-label": "Edit, share or delete", onclick: move |_| menu.set(true), Glyph { icon: Icon::Edit, size: 22 } }
        }
        if has_route { TraceCard { id: id.clone(), points: track, pins: photos::pins(&photos.read(), &points, a.start_ms) } }
        div { class: "columns",
            div {
                section { class: "card",
                    if s.meters > 10.0 {
                        p { class: "big", "{units.distance(s.meters)}" small { " {units.long_name()}" } }
                    } else {
                        p { class: "big", "{clock(s.moving_s)}" }
                    }
                    dl { class: "stats",
                        if s.meters > 10.0 { Stat { name: "Moving time", value: clock(s.moving_s) } }
                        if has_rate {
                            Stat { name: if a.sport.rate() == Rate::Speed { "Average speed" } else { "Average pace" }, value: units.rate(a.sport, s.avg_speed), unit: units.rate_name(a.sport) }
                        }
                        if s.elapsed_s - s.moving_s > 30.0 { Stat { name: "Elapsed", value: clock(s.elapsed_s) } }
                        if let Some(h) = s.avg_heart { Stat { name: "Heart rate", value: "{h.round()}", unit: "bpm" } }
                        if let Some(h) = s.max_heart { Stat { name: "Highest", value: "{h.round()}", unit: "bpm" } }
                        if let Some(up) = s.ascent.filter(|u| *u >= 1.0) { Stat { name: "Climbed", value: units.height(up) } }
                        if let Some(c) = s.avg_cadence { Stat { name: "Cadence", value: "{c.round()}", unit: "/min" } }
                        if let Some(n) = s.steps { Stat { name: "Steps", value: count(i64::from(n)) } }
                        if let Some(k) = s.kcal { Stat { name: "Energy, estimate", value: "{k.round()}", unit: "kcal" } }
                    }
                    tags::Tags { activity: a.clone() }
                    if !a.note.is_empty() { p { class: "prose", "{a.note}" } }
                    if a.source != "paceborne" && a.source != "sample" {
                        p { class: "fine", "From {system::origin_name(&a.origin)}" }
                    }
                    if a.extra.contains_key("pace_by_hand") {
                        p { class: "fine", "The distance comes from the speed that you set by hand." }
                    }
                    if let Some(m) = a.extra.get("pool_m").and_then(|m| m.as_f64()).filter(|m| *m > 0.0) {
                        p { class: "fine", "{(s.meters / m).round()} lengths of {(m * 10.0).round() / 10.0} m, counted by hand." }
                    }
                    if waits {
                        p { class: "fine", "The route of this activity has not arrived yet. Android hands it over only while Paceborne is open." }
                    }
                }
                if let Some(outcome) = outcome { StoryResult { outcome } }
                if a.sport.is_run() && local(a.start_ms, a.offset_min).date_naive() == today() { super::daily::gym::BesideRun { after: true } }
                photos::Photos { activity: a.clone(), photos }
                if let Some(first) = points.iter().find_map(|p| p.pos).filter(|_| a.sport.is_outdoor()) {
                    super::weather::WeatherCard { activity: a.clone(), first }
                }
                super::training::extra::Extra { id: a.id.clone() }
                if has_route && a.sport.is_outdoor() { super::segments::ActivitySegments { activity: a.clone() } }
                if parts.len() > 1 {
                    section { class: "card",
                        h2 { "Splits" }
                        div {
                            for (i, p) in parts.iter().enumerate() {
                                div { key: "{i}", class: if p.speed().is_some_and(|v| v == best) { "split best" } else { "split" },
                                    span { if p.meters > units.long() * 0.98 { "{i + 1}" } else { "{units.distance(p.meters)}" } }
                                    span { class: "meter", i { style: "width:{(p.speed().unwrap_or(0.0) / best.max(0.1) * 100.0).min(100.0):.0}%" } }
                                    b { "{units.rate(a.sport, p.speed())}" }
                                    span { if let Some(h) = p.heart { "{h.round()} bpm" } }
                                }
                            }
                        }
                    }
                }
            }
            div {
                if a.laps.iter().any(|l| l.by_hand || !l.label.is_empty()) { Laps { laps: a.laps.clone(), sport: a.sport, units } }
                if has_rate && has(&pace) {
                    Chart { title: if a.sport.rate() == Rate::Speed { "Speed" } else { "Pace" }, values: pace, tone: "lamp", low: format!("{} {}", units.rate(a.sport, s.avg_speed), units.rate_name(a.sport)), seconds: s.elapsed_s }
                }
                if has(&heart) {
                    Chart { title: "Heart rate", values: heart, tone: "heart", low: s.avg_heart.map_or_else(String::new, |h| format!("{} bpm on average", h.round())), seconds: s.elapsed_s }
                }
                if has(&height) {
                    Chart { title: "Height", values: height, tone: "move", low: s.ascent.map_or_else(String::new, |u| format!("{} up", units.height(u))), seconds: s.elapsed_s }
                }
            }
        }
        if *menu.read() { Edit { activity: a, onclose: move |()| menu.set(false) } }
    }
}

#[component]
fn Chart(title: String, values: Vec<Option<f64>>, tone: String, low: String, seconds: f64) -> Element {
    rsx! {
        section { class: "card",
            div { class: "section-head", style: "margin:0", h2 { "{title}" } span { class: "muted", "{low}" } }
            Line { values, label: title.clone(), tone }
            div { class: "chart-names", span { "0:00" } span { "{clock(seconds / 2.0)}" } span { "{clock(seconds)}" } }
        }
    }
}

#[component]
fn StoryResult(outcome: Outcome) -> Element {
    let app = use_context::<App>();
    let Some(mission) = super::builder::find(app, &outcome.mission) else { return rsx! {} };
    let id = mission.id.clone();
    rsx! {
        section { class: "card",
            div { class: "section-head", style: "margin:0",
                h2 { "{mission.title}" }
                span { class: "muted", if outcome.finished { "Finished" } else { "To be continued" } }
            }
            dl { class: "stats",
                if outcome.escaped + outcome.caught > 0 {
                    Stat { name: "Chases", value: "{outcome.escaped} of {outcome.escaped + outcome.caught}", unit: "escaped" }
                }
                Stat { name: "Brought home", value: "{outcome.items.values().sum::<u32>()}", unit: if outcome.items.values().sum::<u32>() == 1 { "thing" } else { "things" } }
            }
            if !outcome.items.is_empty() {
                div { class: "items",
                    for (item, n) in &outcome.items { span { key: "{item}", class: "item", "{n} \u{d7} {item_name(item)}" } }
                }
            }
            div { class: "actions",
                button { class: "button small second", onclick: move |_| app.open(Screen::Base), "Use them at Harrow Light" }
                button { class: "button small second", onclick: move |_| app.open(Screen::Mission(id.clone())), "Read the mission" }
            }
        }
    }
}

#[component]
fn Edit(activity: Activity, onclose: EventHandler<()>) -> Element {
    let app = use_context::<App>();
    let mut name = use_signal(|| activity.name.clone());
    let mut note = use_signal(|| activity.note.clone());
    let mut felt = use_signal(|| activity.felt);
    let (saved, removed, shared) = (activity.clone(), activity.id.clone(), activity.clone());
    let mut gear = use_signal(|| activity.gear.clone());
    let words_on_it = use_signal(|| tags::of(&activity));
    let mut no_records = use_signal(|| activity.extra.contains_key(NO_RECORDS));
    let hidden = use_hook(|| private::is_hidden(app, &activity.id));
    let leave_out = use_signal(|| true);
    let things: Vec<Gear> = app.store().borrow().kept().unwrap_or_default();
    let changed = !paceborne_core::edit::made_from(&activity).is_empty();
    let (drawn, cut, undone, post) =
        (activity.id.clone(), activity.id.clone(), activity.id.clone(), activity.id.clone());
    let friends = use_context::<super::friends::Friends>();
    let words = ["Very easy", "Easy", "Moderate", "Hard", "All out"];
    rsx! {
        Sheet { title: "This activity", onclose,
            label { class: "field", span { "Name" }
                input { initial_value: "{name}", placeholder: "{activity.title()}", maxlength: "80", oninput: move |e| name.set(e.value()) }
            }
            label { class: "field", span { "Note" }
                textarea { rows: "3", initial_value: "{note}", maxlength: "2000", oninput: move |e| note.set(e.value()) }
            }
            div { class: "field", span { "How did it feel?" }
                div { class: "chips",
                    for (i, word) in words.iter().enumerate() {
                        button { key: "{word}", class: "chip", style: "padding-left:1rem", "aria-pressed": "{*felt.read() == Some(i as u8 * 2 + 2)}",
                            onclick: move |_| felt.set(Some(i as u8 * 2 + 2)), "{word}" }
                    }
                }
            }
            if !things.is_empty() {
                label { class: "field", span { "Gear" }
                    select { onchange: move |e| gear.set(Some(e.value()).filter(|v| !v.is_empty())),
                        option { value: "", selected: gear.read().is_none(), "None" }
                        for g in things.iter().filter(|g| g.sort != Sort::Part).filter(|g| !g.retired || gear.read().as_deref().is_some_and(|n| g.is(n))) {
                            option { key: "{g.id}", value: "{g.id}", selected: gear.read().as_deref().is_some_and(|n| g.is(n)), "{g.name}" }
                        }
                    }
                }
            }
            tags::TagInput { tags: words_on_it }
            Switch {
                title: "Leave out of the records",
                text: "For a wrong distance or a ride in a car. The totals keep it.",
                on: *no_records.read(),
                onchange: move |on| no_records.set(on),
            }
            button { class: "button full", onclick: move |_| {
                let mut new = Activity { name: name.read().trim().into(), note: note.read().trim().into(), felt: *felt.read(), gear: gear.read().clone(), ..saved.clone() };
                tags::set(&mut new, &words_on_it.read());
                if *no_records.read() {
                    new.extra.insert(NO_RECORDS.into(), true.into());
                } else {
                    new.extra.remove(NO_RECORDS);
                }
                app.save_activity(new);
                onclose.call(());
            }, "Save" }
            private::LeaveOut { hidden, on: leave_out }
            div { class: "actions",
                if friends.is_in() {
                    button { class: "button second", onclick: move |_| { onclose.call(()); app.open(Screen::Friends(super::friends::Page::Share(post.clone()))); }, Glyph { icon: Icon::People, size: 20 } "Share with friends" }
                }
                button { class: "button second", onclick: move |_| { onclose.call(()); app.open(Screen::Picture(drawn.clone())); }, Glyph { icon: Icon::Share, size: 20 } "Make a picture" }
                button { class: "button second", onclick: move |_| { onclose.call(()); app.open(Screen::Change(cut.clone())); }, Glyph { icon: Icon::Edit, size: 20 } "Crop, divide, join or correct" }
                if changed {
                    button { class: "button second", onclick: move |_| { onclose.call(()); app.undo(&undone); }, "Bring back the original" }
                }
                div { class: "field", span { if system::IS_PHONE { "Send as a file" } else { "Save as a file" } }
                    div { class: "chips",
                        for format in Format::ALL {
                            {
                                let shared = shared.clone();
                                rsx! { button { key: "{format.key()}", class: "chip", style: "padding-left:1rem", onclick: move |_| { share(app, &shared, format, *leave_out.read()); onclose.call(()); }, {format.key().to_uppercase()} } }
                            }
                        }
                    }
                }
                button { class: "button bad", onclick: move |_| { app.delete_activity(&removed); onclose.call(()); app.back(); }, Glyph { icon: Icon::Trash, size: 20 } "Delete" }
            }
        }
    }
}

fn share(app: App, activity: &Activity, format: Format, private: bool) {
    let points = app.store().borrow().points(&activity.id).unwrap_or_default();
    if format == Format::Gpx && !points.iter().any(|p| p.pos.is_some()) {
        return app.warn("This activity has no route, and GPX is only for routes. Take FIT or TCX.");
    }
    let Some(zones) = private::to_leave_out(app, private) else { return };
    let Some((activity, points)) = private::shown(activity, &points, &zones) else {
        return app.warn("All of this activity lies in your private places.");
    };
    let name = file_name(&activity, format);
    let written = format
        .write(&paceborne_formats::Recording { activity, points })
        .is_ok_and(|data| std::fs::write(system::share_dir().join(&name), data).is_ok());
    if !written {
        return app.warn("The file could not be written. Is the storage full?");
    }
    let what = if system::IS_PHONE { "share" } else { "save" };
    system::ask(serde_json::json!({ "do": what, "name": name, "type": format.media() }));
}

/// Laps taken by hand and the steps of a workout.
#[component]
fn Laps(laps: Vec<Lap>, sport: Sport, units: Units) -> Element {
    let rated = sport.rate() != Rate::None;
    let hearts = laps.iter().any(|l| l.avg_heart.is_some());
    rsx! {
        section { class: "card",
            h2 { "Laps" }
            div { style: "overflow-x:auto",
                table { class: "plain",
                    thead { tr {
                        th { scope: "col", "Lap" }
                        th { scope: "col", "Time" }
                        if rated { th { scope: "col", "{units.long_name()}" } th { scope: "col", "{units.rate_name(sport)}" } }
                        if hearts { th { scope: "col", "bpm" } }
                    } }
                    tbody {
                        for (i, l) in laps.iter().enumerate() {
                            tr { key: "{i}",
                                th { scope: "row", if l.label.is_empty() { "{i + 1}" } else { "{l.label}" } }
                                td { "{clock(l.moving_s)}" }
                                if rated {
                                    td { "{units.distance(l.meters)}" }
                                    td { "{units.rate(sport, (l.moving_s > 1.0 && l.meters > 5.0).then(|| l.meters / l.moving_s))}" }
                                }
                                if hearts { td { {l.avg_heart.map_or_else(|| "\u{2013}".to_string(), |h| format!("{h:.0}"))} } }
                            }
                        }
                    }
                }
            }
        }
    }
}
