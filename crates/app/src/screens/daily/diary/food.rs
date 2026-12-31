// SPDX-License-Identifier: Apache-2.0
//! What somebody ate on a day, against goals.

use crate::{
    model::{date_of, today, App},
    screens::daily::{
        data::{clock_of, Daily},
        known::{body, Known},
        open,
        parts::{dots, DayPick, MissingList, Trend, Why},
        Page,
    },
    ui::{
        counted,
        icons::{Glyph, Icon},
        parts::{Head, Ring, Row, Stepper},
    },
};
use chrono::Days;
use dioxus::prelude::*;
use paceborne_core::units::count;
use paceborne_diary::{
    food::{self, energy_goal, goals, Goals, Meal, NAMES},
    Item,
};
use paceborne_health::{energy, Kind, Missing, Numbers};
use paceborne_store::Profile;

/// The energy of a usual day of the last four weeks, and the goal that comes from it.
pub struct Plan {
    pub goals: Option<Goals>,
    /// The goal was held up because less would be too little.
    pub held: bool,
    pub missing: Vec<Missing>,
}

pub fn plan(k: &Known, profile: &Profile, daily: Daily, activities: &[paceborne_core::Activity]) -> Plan {
    const SPAN: u64 = 28;
    let who = body(profile, k.today);
    let from = k.today - Days::new(SPAN);
    let recent: Vec<_> = activities.iter().filter(|a| (from..k.today).contains(&date_of(a))).collect();
    let mean = |n: Numbers| {
        let part: Vec<f64> = n.range(from..k.today).map(|(_, v)| *v).collect();
        (!part.is_empty()).then(|| part.iter().sum::<f64>() / part.len() as f64)
    };
    let on_foot =
        recent.iter().filter(|a| a.sport.is_run() || a.sport.is_walk()).map(|a| a.summary.meters).sum::<f64>();
    let walked = mean(k.numbers(Kind::Distance))
        .or_else(|| mean(k.numbers(Kind::Steps)).map(|s| energy::meters_of_steps(s, &who)))
        .map(|m| (m - on_foot / SPAN as f64).max(0.0));
    let burnt = recent.iter().filter_map(|a| a.summary.kcal).sum::<f64>() / SPAN as f64;
    let use_of_day = energy::day(&who, 1.0, walked, burnt);
    let settings = daily.settings.read();
    let trains = recent.len() >= 8;
    let change = settings
        .weight
        .as_ref()
        .and_then(|g| paceborne_diary::body::way(&k.numbers(Kind::Weight), g, k.today))
        .map_or(0.0, |w| w.energy);
    if let Some(own) = settings.kcal {
        return Plan { goals: Some(goals(own, who.weight_kg, trains)), held: false, missing: Vec::new() };
    }
    match use_of_day.total.value {
        Some(uses) => {
            let (kcal, held) = energy_goal(uses, use_of_day.resting, change);
            Plan { goals: Some(goals(kcal, who.weight_kg, trains)), held, missing: Vec::new() }
        }
        None => Plan { goals: None, held: false, missing: use_of_day.total.missing },
    }
}

pub fn amount(v: f64) -> String {
    if v < 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    }
}

#[component]
pub fn FoodPage() -> Element {
    let app = use_context::<App>();
    let daily = use_context::<Daily>();
    let day = *daily.day.read();
    let diary = daily.diary.read();
    let eaten = food::day(&diary.entries, day);
    let known = daily.known.read();
    let plan = known.as_ref().map(|k| plan(k, &app.profile.read(), daily, &app.activities.read()));
    let aims = plan.as_ref().and_then(|p| p.goals);
    let kcal = eaten.total.kcal.unwrap_or(0.0);
    let aim = aims.as_ref().and_then(|g| g.kcal);
    let own = daily.settings.read().kcal.is_some();
    let mut numbers = Numbers::new();
    for e in &diary.entries {
        if let (Item::Meal(m), true) = (&e.item, (today() - e.day()).num_days() < 40) {
            if let Some(k) = m.nutrients().kcal {
                *numbers.entry(e.day()).or_default() += k;
            }
        }
    }
    let ids = |list: &[String]| -> Vec<(String, String, String, String)> {
        diary
            .entries
            .iter()
            .filter(|e| list.contains(&e.id))
            .filter_map(|e| match &e.item {
                Item::Meal(m) => {
                    let kcal = m.nutrients().kcal.map(|k| format!("{k:.0} kcal")).unwrap_or("not known".into());
                    Some((e.id.clone(), m.name.clone(), format!("{:.0} g at {}", m.grams, clock_of(e)), kcal))
                }
                _ => None,
            })
            .collect()
    };
    rsx! {
        Head { title: "Food" }
        DayPick { day: daily.day }
        div { class: "columns",
            div {
                section { class: "card",
                    div { class: "hero",
                        Ring { part: aim.map_or(0.0, |a| kcal / a), size: 132, b { "{count(kcal.round() as i64)}" } span { if let Some(a) = aim { "of {count(a as i64)} kcal" } else { "kcal" } } }
                        div { class: "hero-side",
                            if let Some(a) = aim {
                                h2 { if kcal > a * 1.05 { "{count((kcal - a) as i64)} kcal over" } else { "{count((a - kcal).max(0.0) as i64)} kcal left" } }
                                p { class: "muted", if own { "Your own goal." } else { "A goal worked out from how much you usually use. An estimate." } }
                            } else { h2 { "No goal yet" } p { class: "muted", "Set one on this page, or complete your profile." } }
                        }
                    }
                    if let Some(p) = &plan { MissingList { title: "Needed for a goal", missing: p.missing.clone() } }
                    if plan.as_ref().is_some_and(|p| p.held) {
                        p { class: "care", Glyph { icon: Icon::Info, size: 18 } "Your weight goal asks for less than your body needs at rest. The plan does not go below that. Talk to a doctor or dietitian if you want to lose weight faster." }
                    }
                }
                for meal in Meal::ALL {
                    MealCard { key: "{meal.name()}", meal,
                        kcal: eaten.meals.iter().find(|m| m.0 == meal).and_then(|m| m.1.kcal),
                        items: eaten.meals.iter().find(|m| m.0 == meal).map(|m| ids(&m.2)).unwrap_or_default() }
                }
            }
            div {
                section { class: "card",
                    h2 { "What was in it" }
                    Nutrition { total: eaten.total.list(), unknown: eaten.unknown, aims }
                    Why { topic: "food-goals" }
                }
                section { class: "card",
                    h2 { "The last 30 days" }
                    Trend { name: "Energy", dots: dots(&numbers, 30, |v| format!("{} kcal", count(v.round() as i64))), bars: true, tone: "lamp", goal: aim }
                }
                section { class: "card",
                    h2 { "Energy goal" }
                    Stepper { label: "Energy for a day", text: format!("{} kcal", count(aim.unwrap_or(2000.0) as i64)),
                        onstep: move |d: i32| { let now = aim.unwrap_or(2000.0); daily.set(|s| s.kcal = Some(((now / 50.0).round() * 50.0 + f64::from(d) * 50.0).clamp(1200.0, 6000.0))) } }
                    if own { button { class: "text-button why", onclick: move |_| daily.set(|s| s.kcal = None), "Use the estimate again" } }
                    p { class: "fine", "The page does not go under 1,200 kcal. If food is on your mind all the time, talk to somebody you trust or to a doctor." }
                }
                div { class: "rows",
                    Row { icon: Icon::Food, title: "Own foods and recipes", text: format!("{}, {}", counted(diary.foods.len(), "food", "foods"), counted(diary.recipes.len(), "recipe", "recipes")), onclick: move |()| open(app, Page::OwnFoods) }
                }
            }
        }
    }
}

#[component]
fn MealCard(meal: Meal, kcal: Option<f64>, items: Vec<(String, String, String, String)>) -> Element {
    let app = use_context::<App>();
    let daily = use_context::<Daily>();
    rsx! {
        section { class: "rows entries",
            div { class: "row meal-head",
                span { class: "row-text", h2 { "{meal.name()}" } }
                if let Some(k) = kcal { span { class: "row-value", "{k:.0} kcal" } }
                button { class: "icon-button", "aria-label": "Add to {meal.name()}", onclick: move |_| open(app, Page::AddFood(meal)), Glyph { icon: Icon::Plus } }
            }
            for (id, name, text, value) in items {
                div { key: "{id}", class: "row",
                    span { class: "row-text", b { "{name}" } span { "{text}" } }
                    span { class: "row-value muted", "{value}" }
                    button { class: "icon-button", "aria-label": "Delete {name}", onclick: move |_| daily.delete(&id), Glyph { icon: Icon::Trash, size: 20 } }
                }
            }
        }
    }
}

/// Every nutrient with its goal, as words and as a bar.
#[component]
pub fn Nutrition(total: [Option<f64>; 8], unknown: [usize; 8], #[props(default)] aims: Option<Goals>) -> Element {
    let aim = |i: usize| -> (Option<f64>, String) {
        let Some(g) = &aims else { return (None, String::new()) };
        let between =
            |r: Option<(f64, f64)>| r.map_or((None, String::new()), |(a, b)| (Some(b), format!("{a:.0} to {b:.0} g")));
        let most = |v: Option<f64>| v.map_or((None, String::new()), |v| (Some(v), format!("at most {v:.0} g")));
        match i {
            0 => g.kcal.map_or((None, String::new()), |v| {
                (Some(v), format!("about {} kcal", paceborne_core::units::count(v.round() as i64)))
            }),
            1 => between(g.protein),
            2 => between(g.fat),
            3 => most(g.saturated),
            4 => between(g.carbs),
            5 => most(g.sugar),
            6 => g.fibre.map_or((None, String::new()), |v| (Some(v), format!("at least {v:.0} g"))),
            _ => most(g.salt),
        }
    };
    rsx! {
        ul { class: "nutrition",
            for (i, (name, unit)) in NAMES.iter().enumerate() {
                li { key: "{name}", class: if name.starts_with("of it") { "inner" },
                    div {
                        span { "{name}" }
                        b { if let Some(v) = total[i] { "{amount(v)} {unit}" } else { "–" } }
                    }
                    if let Some(most) = aim(i).0 {
                        div { class: "meter", "aria-hidden": "true", i { style: "width:{(total[i].unwrap_or(0.0) / most * 100.0).clamp(0.0, 100.0):.0}%" } }
                        small { "{aim(i).1}" }
                    }
                    if unknown[i] > 0 { small { if unknown[i] == 1 { "One food does not say. It is more than this." } else { "{unknown[i]} foods do not say. It is more than this." } } }
                }
            }
        }
    }
}
