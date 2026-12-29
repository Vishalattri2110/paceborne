// SPDX-License-Identifier: Apache-2.0
//! Photos of an activity. They are drawn again at a sensible size, stay on this device and are
//! placed on the map by the time they were taken.

use crate::{
    model::{local, App},
    ui::{
        icons::{Glyph, Icon},
        parts::Sheet,
    },
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;
use paceborne_core::{geo::Pos, Activity, Point};
use paceborne_formats::exif;
use paceborne_store::{new_id, Photo};
use serde::Deserialize;

/// A photo this long before the start or after the end still belongs to the activity.
const AROUND_MS: i64 = 30 * 60_000;

/// What the page hands over for each file. Everything is base64.
#[derive(Deserialize)]
struct Read {
    /// The first part of the file, with what the camera wrote.
    head: String,
    changed_ms: f64,
    small: String,
    data: String,
}

/// Where the camera says, or else where the user was at that time.
pub fn place(photo: &Photo, points: &[Point], start_ms: i64) -> Option<Pos> {
    let on_the_way = || {
        let t = photo.taken_ms? - start_ms;
        let near = points.iter().filter(|q| q.pos.is_some()).min_by_key(|q| (i64::from(q.t) - t).abs())?;
        ((i64::from(near.t) - t).abs() < 120_000).then_some(near.pos)?
    };
    photo.pos.or_else(on_the_way)
}

/// Where each photo belongs on the map, with its number in the list.
pub fn pins(photos: &[Photo], points: &[Point], start_ms: i64) -> Vec<(Pos, String)> {
    let numbered = photos.iter().enumerate();
    numbered.filter_map(|(i, p)| Some((place(p, points, start_ms)?, format!("{}", i + 1)))).collect()
}

/// The time from the camera, or that of the file when it fits the activity.
fn taken_ms(found: &exif::Taken, changed_ms: i64, activity: &Activity) -> Option<i64> {
    let fits = |t: &i64| (activity.start_ms - AROUND_MS..=activity.end_ms() + AROUND_MS).contains(t);
    found.at_ms(activity.offset_min).or(Some(changed_ms).filter(fits))
}

const READ: &str = "
const input = document.getElementById(ID), b64 = c => c.toDataURL('image/jpeg', 0.85).split(',')[1];
const files = [...input.files];
input.value = '';
for (const file of files) {
    try {
        const url = URL.createObjectURL(file), img = new Image();
        img.src = url;
        await img.decode();
        const draw = most => {
            const by = Math.min(1, most / Math.max(img.naturalWidth, img.naturalHeight)), c = document.createElement('canvas');
            c.width = Math.max(1, Math.round(img.naturalWidth * by));
            c.height = Math.max(1, Math.round(img.naturalHeight * by));
            const d = c.getContext('2d');
            d.fillStyle = '#fff';
            d.fillRect(0, 0, c.width, c.height);
            d.drawImage(img, 0, 0, c.width, c.height);
            return b64(c);
        };
        const bytes = new Uint8Array(await file.slice(0, 262144).arrayBuffer());
        let head = '';
        for (let i = 0; i < bytes.length; i += 8192) head += String.fromCharCode(...bytes.subarray(i, i + 8192));
        dioxus.send({ head: btoa(head), changed_ms: file.lastModified, small: draw(480), data: draw(1920) });
        URL.revokeObjectURL(url);
    } catch (_) { dioxus.send(null); }
}
dioxus.send('end');
";

#[component]
pub fn Photos(activity: Activity, photos: Signal<Vec<Photo>>) -> Element {
    let app = use_context::<App>();
    let id = use_hook(|| format!("photos-{}", dioxus::core::current_scope_id().0));
    let mut busy = use_signal(|| false);
    let mut open = use_signal(|| None::<usize>);
    let (to, about) = (id.clone(), activity.clone());
    let read = move |_| {
        let about = about.clone();
        let mut script = document::eval(&READ.replace("ID", &serde_json::json!(to).to_string()));
        busy.set(true);
        spawn(async move {
            let mut failed = 0;
            while let Ok(got) = script.recv::<serde_json::Value>().await {
                if got == "end" {
                    break;
                }
                let kept = serde_json::from_value::<Read>(got).ok().and_then(|r| keep(app, &about, &r));
                failed += usize::from(kept.is_none());
            }
            busy.set(false);
            photos.set(app.store().borrow().photos(&about.id).unwrap_or_default());
            match failed {
                0 => {}
                1 => app.warn("One picture could not be read."),
                n => app.warn(format!("{n} pictures could not be read.")),
            }
        });
    };
    let list = photos.read();
    rsx! {
        section { class: "card",
            div { class: "section-head", style: "margin:0",
                h2 { "Photos" }
                label { class: "text-button file-button", if *busy.read() { "One moment\u{2026}" } else { "Add" }
                    input { id: "{id}", r#type: "file", accept: "image/*", multiple: true, disabled: *busy.read(), "aria-label": "Add photos", onchange: read }
                }
            }
            if list.is_empty() {
                p { class: "fine", "They stay on this device and find their place on the map by the time they were taken." }
            } else {
                div { class: "photos",
                    for (i, p) in list.iter().enumerate() {
                        button { key: "{p.id}", "aria-label": if p.text.is_empty() { format!("Photo {}", i + 1) } else { p.text.clone() }, onclick: move |_| open.set(Some(i)),
                            img { src: "data:image/jpeg;base64,{STANDARD.encode(&p.small)}", alt: "" }
                            span { "{i + 1}" }
                        }
                    }
                }
            }
        }
        if let Some(photo) = open.read().and_then(|i| list.get(i).cloned()) {
            Large { key: "{photo.id}", photo, offset_min: activity.offset_min, onclose: move |()| {
                open.set(None);
                photos.set(app.store().borrow().photos(&activity.id).unwrap_or_default());
            } }
        }
    }
}

fn keep(app: App, activity: &Activity, read: &Read) -> Option<()> {
    let found = exif::read(&STANDARD.decode(&read.head).ok()?);
    let photo = Photo {
        id: new_id(paceborne_tracker::link::now_ms()),
        activity: activity.id.clone(),
        taken_ms: taken_ms(&found, read.changed_ms as i64, activity),
        pos: found.pos,
        text: String::new(),
        small: STANDARD.decode(&read.small).ok()?,
    };
    let data = STANDARD.decode(&read.data).ok()?;
    app.store().borrow().add_photo(&photo, &data).ok()
}

#[component]
fn Large(photo: Photo, offset_min: i32, onclose: EventHandler<()>) -> Element {
    let app = use_context::<App>();
    let id = photo.id.clone();
    let data = use_hook(|| STANDARD.encode(app.store().borrow().photo(&id).ok().flatten().unwrap_or_default()));
    let mut text = use_signal(|| photo.text.clone());
    let (saved, gone) = (photo.id.clone(), photo.id.clone());
    let when = photo.taken_ms.map(|t| local(t, offset_min).format("%-d %B, %H:%M").to_string());
    let done = move |()| {
        if *text.peek() != photo.text {
            let _ = app.store().borrow().write_under_photo(&saved, text.peek().trim());
        }
        onclose.call(());
    };
    let done_too = done.clone();
    rsx! {
        Sheet { title: when.unwrap_or_else(|| "Photo".into()), onclose: done,
            img { class: "photo", src: "data:image/jpeg;base64,{data}", alt: "{text}" }
            label { class: "field", span { "What is on it" }
                input { initial_value: "{text}", maxlength: "200", oninput: move |e| text.set(e.value()) }
            }
            div { class: "own-add",
                button { class: "button second", onclick: move |_| {
                    if app.store().borrow().delete_photo(&gone).is_err() {
                        app.warn("This photo could not be deleted.");
                    }
                    onclose.call(());
                }, Glyph { icon: Icon::Trash, size: 20 } "Delete" }
                button { class: "button", onclick: move |_| done_too(()), "Done" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_find_their_place() {
        let start_ms = 1_800_000_000_000;
        let at = |i: u32| Pos::new(48.0, 11.0).moved(90.0, f64::from(i) * 3.0);
        let points: Vec<Point> =
            (0..=600).map(|i| Point { t: i * 1000, pos: Some(at(i)), ..Point::default() }).collect();
        let summary = paceborne_core::Summary { elapsed_s: 600.0, ..Default::default() };
        let a = Activity { start_ms, offset_min: 60, summary, ..Activity::default() };
        let photo = |taken_ms| Photo { taken_ms, ..Photo::default() };
        let list = [photo(None), photo(Some(start_ms + 100_000)), photo(Some(start_ms + 3_600_000))];
        assert_eq!(pins(&list, &points, start_ms), [(at(100), "2".to_string())]);
        let camera = exif::Taken { wall_ms: Some(start_ms + 3_600_000 + 5000), ..exif::Taken::default() };
        assert_eq!(taken_ms(&camera, 0, &a), Some(start_ms + 5000));
        let none = exif::Taken::default();
        assert_eq!(taken_ms(&none, start_ms + 700_000, &a), Some(start_ms + 700_000));
        assert_eq!(taken_ms(&none, start_ms + 86_400_000, &a), None);
    }
}
