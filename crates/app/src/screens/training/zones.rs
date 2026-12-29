// SPDX-License-Identifier: Apache-2.0
use super::{
    parts::{Why, Working},
    Training,
};
use crate::{
    model::{today, App},
    ui::parts::{Head, Segments, Stat},
};
use chrono::Days;
use dioxus::prelude::*;
use paceborne_core::{units::duration, Sport, Units};
use paceborne_store::profile::Profile;
use paceborne_train::{
    athlete::Basis,
    zones::{IntensityMinutes, System, Zones, WEEKLY_ADVICE},
};

/// `5:30` in minutes, or a plain number of minutes, for one long unit.
pub fn parse_pace(text: &str, units: Units) -> Option<f32> {
    let text = text.trim().replace(',', ".");
    let seconds = match text.split_once(':') {
        Some((m, s)) => m.trim().parse::<f64>().ok()? * 60.0 + s.trim().parse::<f64>().ok().filter(|s| *s < 60.0)?,
        None => text.parse::<f64>().ok()? * 60.0,
    };
    let speed = units.long() / seconds;
    (1.0..=7.5).contains(&speed).then_some(speed as f32)
}

/// Lower ends count only when they rise.
pub fn rising(limits: &[u8; 5]) -> bool {
    limits[0] >= 30 && limits[4] <= 230 && limits.windows(2).all(|w| w[0] < w[1])
}

fn system_text(system: System) -> &'static str {
    match system {
        System::HeartMax => "Shares of your maximum heart rate",
        System::HeartReserve => "Between your resting and your maximum heart rate",
        System::HeartThreshold => "Shares of your threshold heart rate",
        System::Pace => "Shares of your threshold pace",
        System::Power => "Shares of your threshold power",
        System::Own => "Your own limits",
    }
}

/// The zones from hard to easy, with the time in them when it is known.
#[component]
pub fn ZoneBars(names: Vec<String>, ranges: Vec<String>, #[props(default)] seconds: Vec<f64>) -> Element {
    let all: f64 = seconds.iter().sum();
    let most = seconds.iter().copied().fold(1.0, f64::max);
    let count = names.len();
    rsx! {
        div { class: "zones",
            for i in (0..count).rev() {
                div { key: "{i}", class: "zone",
                    i { class: "zone-mark", style: "opacity:{0.25 + 0.75 * (i + 1) as f64 / count as f64:.2}" }
                    span { b { "{i + 1}. {names[i]}" } span { "{ranges[i]}" } }
                    if all > 0.0 {
                        span { class: "meter", i { style: "width:{seconds.get(i).unwrap_or(&0.0) / most * 100.0:.0}%" } }
                        span { class: "zone-time", "{duration(*seconds.get(i).unwrap_or(&0.0))}" }
                    }
                }
            }
        }
    }
}

pub fn ranges(zones: &Zones, text: impl Fn(f64) -> String, unit: &str) -> Vec<String> {
    zones
        .zones
        .iter()
        .map(|z| match z.high {
            Some(high) if z.low <= 0.0 => format!("below {} {unit}", text(high)),
            Some(high) => format!("{} to {} {unit}", text(z.low), text(high)),
            None => format!("from {} {unit}", text(z.low)),
        })
        .collect()
}

#[component]
pub fn ZonesPage() -> Element {
    let app = use_context::<App>();
    let training = use_context::<Training>();
    let mut chosen = use_signal(|| 0usize);
    let who = *training.who.read();
    let units = app.profile.read().units;
    let from = today() - Days::new(27);
    let all = training.all.read();
    let recent = all.iter().filter(|i| i.entry.day >= from);
    let kind = *chosen.read();
    let zones = match kind {
        0 => Zones::heart(&who, Sport::Run),
        1 => who.threshold_speed.map(Zones::pace),
        _ => who.threshold_power.map(Zones::power),
    };
    let mut seconds = Vec::new();
    if let (0, Some(z)) = (kind, &zones) {
        seconds = vec![0.0; z.zones.len()];
        for i in recent.clone().filter(|i| i.heart_zones.len() == z.zones.len()) {
            seconds.iter_mut().zip(&i.heart_zones).for_each(|(sum, s)| *sum += s);
        }
    }
    let monday = crate::model::week_of(today());
    let mut minutes = IntensityMinutes::default();
    for i in all.iter().filter(|i| i.entry.day >= monday) {
        minutes.add(i.intensity);
    }
    let missing = match kind {
        0 => "Your year of birth or your maximum heart rate is needed.",
        1 => "A quicker run in the last three months, or your threshold pace below.",
        _ => "Rides with a power meter, or your threshold power below.",
    };
    rsx! {
        Head { title: "Zones" }
        Working {}
        Segments { label: "Kind of zones", options: vec!["Heart rate".into(), "Pace".into(), "Power".into()], chosen: kind, onchange: move |i| chosen.set(i) }
        section { class: "card",
            if let Some(z) = &zones {
                p { class: "muted", "{system_text(z.system)}" }
                ZoneBars {
                    names: z.zones.iter().map(|z| z.name.clone()).collect::<Vec<_>>(),
                    ranges: match kind {
                        0 => ranges(z, |v| format!("{v:.0}"), "bpm"),
                        1 => ranges(z, |v| units.rate(Sport::Run, Some(v)), units.rate_name(Sport::Run)),
                        _ => ranges(z, |v| format!("{v:.0}"), "W"),
                    },
                    seconds,
                }
                if kind == 0 { p { class: "fine", "Time in the zones: the last four weeks." } }
            } else {
                p { "{missing}" }
            }
            Why { topic: ["heart-zones", "pace-zones", "power-zones"][kind.min(2)] }
        }
        section { class: "card",
            h2 { "What they rest on" }
            match kind {
                0 => rsx! { HeartFields {} },
                1 => rsx! { PaceField {} },
                _ => rsx! { PowerField {} },
            }
        }
        section { class: "card",
            h2 { "Intensity minutes this week" }
            p { class: "big", "{minutes.total():.0}" small { " of {WEEKLY_ADVICE:.0}" } }
            span { class: "meter", i { style: "width:{(minutes.total() / WEEKLY_ADVICE * 100.0).min(100.0):.0}%" } }
            dl { class: "stats",
                Stat { name: "Moderate", value: "{minutes.moderate:.0}", unit: "min" }
                Stat { name: "Vigorous, count twice", value: "{minutes.vigorous:.0}", unit: "min" }
            }
            if minutes.without_heart { p { class: "fine", "Some of them were judged by speed or sport, because no heart rate was recorded." } }
            Why { topic: "intensity-minutes" }
        }
    }
}

/// A whole number that may be left empty.
#[component]
fn Number(
    label: String,
    value: Option<u16>,
    hint: String,
    low: u16,
    high: u16,
    onset: EventHandler<Option<u16>>,
) -> Element {
    let app = use_context::<App>();
    rsx! {
        label { class: "field", span { "{label}" }
            input { r#type: "text", inputmode: "numeric", placeholder: "{hint}", value: value.map_or(String::new(), |v| v.to_string()),
                onchange: move |e| {
                    let text = e.value();
                    match text.trim().parse::<u16>() {
                        _ if text.trim().is_empty() => onset.call(None),
                        Ok(v) if (low..=high).contains(&v) => onset.call(Some(v)),
                        _ => app.warn(format!("{label}: a number from {low} to {high} is needed.")),
                    }
                }
            }
        }
    }
}

fn hint(value: Option<f64>) -> String {
    value.map_or_else(String::new, |v| format!("{v:.0}, estimate"))
}

#[component]
fn HeartFields() -> Element {
    let app = use_context::<App>();
    let who = *use_context::<Training>().who.read();
    let p = app.profile.read();
    let max = who.max_heart().filter(|m| m.basis != Basis::Known).map(|m| m.value);
    let rest = who.rest_heart.map_or_else(String::new, |v| format!("{v:.0}, measured"));
    let own = p.own_heart;
    let lows = own.unwrap_or_else(|| {
        let zones = Zones::heart(&who, Sport::Run).filter(|z| z.zones.len() == 5);
        zones.map_or([95, 114, 133, 152, 171], |z| std::array::from_fn(|i| z.zones[i].low as u8))
    });
    rsx! {
        div { class: "pair",
            Number { label: "Resting heart rate", value: p.rest_heart.map(u16::from), hint: rest, low: 30, high: 110, onset: move |v: Option<u16>| app.set(|p| p.rest_heart = v.map(|v| v as u8)) }
            Number { label: "Maximum", value: p.max_heart.map(u16::from), hint: hint(max), low: 100, high: 230, onset: move |v: Option<u16>| app.set(|p| p.max_heart = v.map(|v| v as u8)) }
            Number { label: "Threshold", value: p.threshold_heart.map(u16::from), hint: "If you know it", low: 80, high: 220, onset: move |v: Option<u16>| app.set(|p| p.threshold_heart = v.map(|v| v as u8)) }
        }
        p { class: "fine", "Old activities are looked at again after a change." }
        Segments { label: "Limits", options: vec!["Worked out".into(), "My own limits".into()], chosen: usize::from(own.is_some()),
            onchange: move |i| app.set(|p| p.own_heart = (i == 1).then_some(lows)) }
        if own.is_some() {
            div { class: "pair",
                for i in 0..5usize {
                    Number { key: "{i}", label: "Zone {i + 1} from", value: Some(u16::from(lows[i])), hint: "", low: 30, high: 230,
                        onset: move |v: Option<u16>| {
                            let mut new = lows;
                            new[i] = v.map_or(lows[i], |v| v as u8);
                            if rising(&new) { app.set(|p| p.own_heart = Some(new)) } else { app.warn("Every zone has to begin above the one before it.") }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PaceField() -> Element {
    let app = use_context::<App>();
    let who = *use_context::<Training>().who.read();
    let p = app.profile.read();
    let units = p.units;
    let text = |v: Option<f64>| v.map_or_else(String::new, |v| units.rate(Sport::Run, Some(v)));
    let hint = who.threshold_speed.map_or_else(|| "5:30".into(), |v| format!("{}, estimate", text(Some(v))));
    rsx! {
        label { class: "field", span { "Threshold pace, {units.rate_name(Sport::Run)}" }
            input { r#type: "text", inputmode: "text", placeholder: "{hint}", value: text(p.threshold_speed.map(f64::from)),
                onchange: move |e| {
                    let entered = e.value();
                    let speed = parse_pace(&entered, units);
                    if speed.is_none() && !entered.trim().is_empty() {
                        app.warn("A pace such as 5:30 is needed.");
                    } else {
                        app.set(|p: &mut Profile| p.threshold_speed = speed);
                    }
                }
            }
        }
        p { class: "fine", "The pace that you could just hold for an hour. Left empty, it is estimated from your best effort of the last three months." }
    }
}

#[component]
fn PowerField() -> Element {
    let app = use_context::<App>();
    let who = *use_context::<Training>().who.read();
    let p = app.profile.read();
    rsx! {
        Number { label: "Threshold power in watts", value: p.threshold_power, hint: hint(who.threshold_power), low: 50, high: 600, onset: move |v| app.set(|p| p.threshold_power = v) }
        p { class: "fine", "The power that you could just hold for an hour. Left empty, it is estimated from your best 20 minutes of the last three months." }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pace_is_read_the_way_people_write_it() {
        assert_eq!(parse_pace("5:00", Units::Metric).map(|v| (v * 100.0).round()), Some(333.0));
        assert_eq!(parse_pace(" 5,5 ", Units::Metric).map(|v| (v * 100.0).round()), Some(303.0));
        assert_eq!(parse_pace("8:00", Units::Imperial).map(|v| (v * 100.0).round()), Some(335.0));
        for bad in ["", "5:75", "abc", "0", "1:00", "90:00"] {
            assert_eq!(parse_pace(bad, Units::Metric), None, "{bad}");
        }
    }

    #[test]
    fn own_limits_have_to_rise() {
        assert!(rising(&[95, 114, 133, 152, 171]));
        assert!(!rising(&[95, 114, 114, 152, 171]));
        assert!(!rising(&[10, 114, 133, 152, 171]));
    }

    #[test]
    fn ranges_say_where_a_zone_ends() {
        let zones = Zones::power(200.0);
        let texts = ranges(&zones, |v| format!("{v:.0}"), "W");
        assert!(texts[0].starts_with("below "), "{texts:?}");
        assert!(texts.last().unwrap().starts_with("from "), "{texts:?}");
    }
}
