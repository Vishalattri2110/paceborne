// SPDX-License-Identifier: Apache-2.0
//! Records from a file of a clinic: what is in it, and what of it to keep.

use super::SaveButton;
use crate::{
    model::{today, App, Screen},
    screens::daily::{data::Daily, Page},
    system,
    ui::{
        icons::Icon,
        parts::{Empty, Head, Row, Switch},
    },
};
use dioxus::prelude::*;
use paceborne_diary::clinic::{looks_like_one, read, Found};
use std::rc::Rc;

/// What the last file held, until it is kept or left.
static FOUND: GlobalSignal<Option<Rc<Found>>> = Signal::global(|| None);

const LONGEST: u64 = 64 << 20;

/// Takes the files that hold health records, and gives back the others.
pub fn take(app: App, files: Vec<Option<String>>) -> Vec<Option<String>> {
    let mut rest = Vec::new();
    let mut all: Option<Found> = None;
    for file in files {
        let small = file.as_ref().filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() < LONGEST));
        let text = small.and_then(|f| std::fs::read_to_string(f).ok()).filter(|t| looks_like_one(t));
        let Some(text) = text else {
            rest.push(file);
            continue;
        };
        if let Some(copy) = file.as_ref().filter(|_| system::IS_ANDROID) {
            let _ = std::fs::remove_file(copy);
        }
        let new = read(&text, today()).unwrap_or_default();
        let old = all.get_or_insert_default();
        if old.person.is_empty() {
            old.person = new.person;
        } else if !new.person.is_empty() && new.person != old.person {
            app.warn("The files are about different people. Open them one after the other.");
            return rest;
        }
        old.records.extend(new.records);
        old.medicines.extend(new.medicines);
        old.left_out += new.left_out;
    }
    if let Some(found) = all {
        *FOUND.write() = Some(Rc::new(found));
        app.open(Screen::Daily(Page::Clinic));
    }
    rest
}

/// The names of a group in the order of the file, each once.
fn names(all: impl Iterator<Item = String>) -> String {
    let mut out: Vec<String> = Vec::new();
    for n in all {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    let more = out.len().saturating_sub(6);
    out.truncate(6);
    let list = out.join(", ");
    if more > 0 {
        format!("{list} and {more} more")
    } else {
        list
    }
}

#[component]
pub fn ClinicPage() -> Element {
    let app = use_context::<App>();
    let daily = use_context::<Daily>();
    let mut off = use_signal(Vec::<&'static str>::new);
    let Some(found) = FOUND.read().clone() else {
        return rsx! {
            Head { title: "From a clinic" }
            section { class: "card form",
                p { "Many clinics, insurers and patient portals can give you your records as a file. Paceborne reads files in the format FHIR, which end in .json or .ndjson." }
                p { class: "muted", "Vaccinations, allergies, conditions, operations, visits, laboratory values and medicines are taken over. You see what is in the file before anything is kept. It stays on this device." }
                button { class: "button lamp full", onclick: move |_| system::act("pick"), "Choose a file" }
            }
        };
    };
    let diary = daily.diary.read();
    let new: Vec<_> = found.records.iter().filter(|r| !diary.records.iter().any(|o| o.id == r.id)).cloned().collect();
    let pills: Vec<_> =
        found.medicines.iter().filter(|m| !diary.medicines.iter().any(|o| o.id == m.id)).cloned().collect();
    let here = found.records.len() + found.medicines.len() - new.len() - pills.len();
    let mut groups: Vec<(&'static str, usize, String)> = Vec::new();
    for r in &new {
        if !groups.iter().any(|g| g.0 == r.group()) {
            let list: Vec<_> = new.iter().filter(|o| o.group() == r.group()).collect();
            groups.push((r.group(), list.len(), names(list.iter().map(|r| r.title.clone()))));
        }
    }
    if !pills.is_empty() {
        groups.push(("Medicines", pills.len(), names(pills.iter().map(|m| m.name.clone()))));
    }
    let has_pills = !pills.is_empty();
    let nothing = groups.is_empty();
    let save = move |()| {
        let off = off.peek().clone();
        let records: Vec<_> = new.iter().filter(|r| !off.contains(&r.group())).cloned().collect();
        let pills = if off.contains(&"Medicines") { Vec::new() } else { pills.clone() };
        if daily.keep_all(&records) && daily.keep_all(&pills) {
            app.say(format!("{} records added", records.len() + pills.len()));
            app.back();
            *FOUND.write() = None;
        }
    };
    rsx! {
        Head { title: "From a clinic" }
        if !found.person.is_empty() { p { class: "note", "The file is about {found.person}." } }
        if nothing {
            section { class: "card",
                Empty { icon: Icon::Info, title: "Nothing new in this file", text: if here > 0 { "Everything that can be kept from it is here already." } else { "It holds no records that have a place here." } }
            }
        } else {
            div { class: "rows",
                for (name, count, text) in groups {
                    Switch { key: "{name}", title: format!("{name}: {count}"), text, on: !off.read().contains(&name), onchange: move |on| off.with_mut(|o| { o.retain(|n| *n != name); if !on { o.push(name); } }) }
                }
            }
            if has_pills { p { class: "fine", "Medicines come without times. Open each one and set when you take it. Until then nothing is planned and nothing reminds you." } }
            SaveButton { onclick: save }
        }
        if here > 0 && !nothing { p { class: "fine", "{here} are here already and stay as they are." } }
        if found.left_out > 0 { p { class: "fine", "Left out: {found.left_out}. Other kinds, taken back by the clinic, or without a name or a value." } }
        div { class: "rows", Row { icon: Icon::Download, title: "Choose another file", onclick: move |()| system::act("pick") } }
    }
}
