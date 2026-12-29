// SPDX-License-Identifier: Apache-2.0
//! How far somebody is in the story.

use paceborne_story::{base::Base, director::Outcome};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MissionDone {
    /// How often it was finished.
    pub times: u32,
    pub last_ms: i64,
    /// Where a mission that was left goes on.
    pub next_scene: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryProgress {
    pub missions: BTreeMap<String, MissionDone>,
    pub flags: BTreeSet<String>,
    pub codex: BTreeSet<String>,
    pub base: Base,
    pub escaped: u32,
    pub caught: u32,
}

impl StoryProgress {
    pub fn is_done(&self, mission: &str) -> bool {
        self.missions.get(mission).is_some_and(|m| m.times > 0)
    }

    pub fn add(&mut self, outcome: &Outcome, now_ms: i64) {
        let mission = self.missions.entry(outcome.mission.clone()).or_default();
        mission.last_ms = now_ms;
        if outcome.finished {
            mission.times += 1;
            mission.next_scene = 0;
        } else {
            mission.next_scene = outcome.next_scene;
        }
        // A choice made again replaces the one before.
        for flag in &outcome.flags {
            if let Some(other) = flag.strip_suffix("-a").map(|f| format!("{f}-b")) {
                self.flags.remove(&other);
            } else if let Some(other) = flag.strip_suffix("-b").map(|f| format!("{f}-a")) {
                self.flags.remove(&other);
            }
        }
        self.flags.extend(outcome.flags.iter().cloned());
        self.codex.extend(outcome.codex.iter().cloned());
        self.base.add(&outcome.items);
        self.escaped += outcome.escaped;
        self.caught += outcome.caught;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_where_a_mission_was_left() {
        let mut p = StoryProgress::default();
        let mut o =
            Outcome { mission: "m".into(), next_scene: 3, flags: ["road-a".to_string()].into(), ..Outcome::default() };
        p.add(&o, 10);
        assert!(!p.is_done("m") && p.missions["m"].next_scene == 3);
        o.finished = true;
        o.flags = ["road-b".to_string()].into();
        p.add(&o, 20);
        assert!(p.is_done("m") && p.missions["m"].next_scene == 0);
        assert_eq!(p.flags.iter().map(String::as_str).collect::<Vec<_>>(), ["road-b"]);
    }
}
