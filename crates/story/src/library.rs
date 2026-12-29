// SPDX-License-Identifier: Apache-2.0
//! The missions, cast and codex that come with the app. The texts live in the `story` folder.

use crate::format::{parse, Beat, Kind, Mission};
use serde::Serialize;
use std::{collections::BTreeSet, sync::OnceLock};

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

/// Sounds that a mission may ask for. The audio crate draws them.
pub const SFX: [&str; 20] = [
    "radio-on",
    "radio-off",
    "static",
    "door",
    "gate",
    "footsteps",
    "bell",
    "foghorn",
    "waves",
    "gulls",
    "wind",
    "rain",
    "thunder",
    "engine",
    "crash",
    "flare",
    "drift-far",
    "drift-near",
    "cheer",
    "heartbeat",
];

pub const MUSIC: [&str; 6] = ["theme", "calm", "tension", "chase", "hope", "loss"];

/// Styles a line may have.
pub const STYLES: [&str; 8] = ["", "whisper", "shout", "radio", "sad", "warm", "afraid", "laughing"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: String,
    pub about: String,
    /// Such as `woman, 34, Scottish`; the voice is chosen to fit.
    pub voice: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub text: String,
}

pub struct Library {
    pub missions: Vec<Mission>,
    pub cast: Vec<Person>,
    pub codex: Vec<Page>,
}

impl Library {
    pub fn mission(&self, id: &str) -> Option<&Mission> {
        self.missions.iter().find(|m| m.id == id)
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.cast.iter().find(|p| p.id == id)
    }

    pub fn season(&self, season: u32) -> impl Iterator<Item = &Mission> {
        self.missions.iter().filter(move |m| m.season == season && m.kind == Kind::Story)
    }
}

/// `## id: Title`, then paragraphs, up to the next heading.
fn pages(text: &str) -> Vec<Page> {
    text.split("\n## ")
        .skip(1)
        .filter_map(|part| {
            let (head, body) = part.split_once('\n')?;
            let (id, title) = head.split_once(':')?;
            Some(Page { id: id.trim().into(), title: title.trim().into(), text: body.trim().into() })
        })
        .collect()
}

/// `## id: Name`, then the lines `role`, `voice` and `about`.
fn cast(text: &str) -> Vec<Person> {
    let field = |page: &Page, key: &str| {
        let line = page.text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '));
        line.unwrap_or_default().trim().to_string()
    };
    pages(text)
        .into_iter()
        .map(|p| Person {
            role: field(&p, "role"),
            voice: field(&p, "voice"),
            about: field(&p, "about"),
            id: p.id,
            name: p.title,
        })
        .collect()
}

pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut missions: Vec<Mission> = MISSIONS.iter().filter_map(|(_, text)| parse(text).ok()).collect();
        missions.sort_by(|a, b| (a.season, a.number, &a.id).cmp(&(b.season, b.number, &b.id)));
        Library { missions, cast: cast(CAST), codex: pages(CODEX) }
    })
}

/// Everything wrong with a mission beyond its form. Empty when it is fine.
pub fn problems(mission: &Mission, library: &Library) -> Vec<String> {
    let mut out = BTreeSet::new();
    mission.walk(&mut |beat| {
        let bad = match beat {
            Beat::Say { who, style, text } => {
                if library.person(who).is_none() {
                    Some(format!("nobody is called \"{who}\""))
                } else if !STYLES.contains(&style.as_str()) {
                    Some(format!("there is no style \"{style}\""))
                } else {
                    (text.len() > 600).then(|| format!("a line of {who} is longer than 600 letters"))
                }
            }
            Beat::Sfx(name) => (!SFX.contains(&name.as_str())).then(|| format!("there is no sound \"{name}\"")),
            Beat::Music(name) => (!MUSIC.contains(&name.as_str())).then(|| format!("there is no music \"{name}\"")),
            Beat::Give { item, .. } => {
                (!crate::base::ITEMS.iter().any(|i| i.id == item)).then(|| format!("there is no item \"{item}\""))
            }
            Beat::Codex(page) => {
                (!library.codex.iter().any(|p| p.id == *page)).then(|| format!("there is no codex page \"{page}\""))
            }
            _ => None,
        };
        out.extend(bad);
    });
    for item in &mission.want {
        if !crate::base::ITEMS.iter().any(|i| i.id == item) {
            out.insert(format!("there is no item \"{item}\""));
        }
    }
    if let Some(needs) = mission.needs.as_ref().filter(|n| library.mission(n).is_none()) {
        out.insert(format!("it needs the unknown mission \"{needs}\""));
    }
    if !matches!(mission.scenes.first().map(|s| s.when), Some(crate::format::When::Start)) {
        out.insert("the first scene must be at the start".into());
    }
    if mission.scenes.len() < 2 || mission.scenes.last().map(|s| s.when) != Some(crate::format::When::End) {
        out.insert("the last scene must be at the end".into());
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_missions_are_sound() {
        let library = library();
        let mut bad = Vec::new();
        for (file, text) in MISSIONS {
            match parse(text) {
                Err(e) => bad.push(format!("{file}: {e}")),
                Ok(m) => {
                    bad.extend(problems(&m, library).into_iter().map(|p| format!("{file}: {p}")));
                    if !file.ends_with(&format!("{}.mission", m.id)) {
                        bad.push(format!("{file}: the file is not named after the mission"));
                    }
                }
            }
        }
        let ids: BTreeSet<&str> = library.missions.iter().map(|m| m.id.as_str()).collect();
        if bad.is_empty() && ids.len() != MISSIONS.len() {
            bad.push("two missions have the same id".into());
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn the_guide_is_true() {
        let guide = include_str!("../../../docs/MISSIONS.md");
        let example = guide.split("```mission\n").nth(1).and_then(|t| t.split("\n```").next()).unwrap();
        let mission = parse(example).unwrap();
        assert_eq!((mission.id.as_str(), mission.scenes.len(), mission.chases()), ("night-bread", 3, 1));
        assert_eq!(problems(&mission, library()), Vec::<String>::new());
        assert_eq!(parse(&mission.to_text()).unwrap(), mission);
        let items = crate::base::ITEMS.map(|i| i.id);
        for name in SFX.iter().chain(&MUSIC).chain(&STYLES).chain(&items).filter(|n| !n.is_empty()) {
            assert!(guide.contains(&format!("`{name}`")), "the guide does not name {name}");
        }
    }

    #[test]
    fn the_cast_is_complete() {
        for p in &library().cast {
            assert!(!p.voice.is_empty() && !p.role.is_empty() && !p.about.is_empty(), "{}", p.id);
        }
    }
}
