// SPDX-License-Identifier: Apache-2.0
//! Prints every spoken line as one JSON object per line, for the tools that make the voices.
//! Cues come first, as the mission `cue`.

use paceborne_story::{
    format::{clip_id, Beat},
    library::library,
};
use std::collections::BTreeSet;

fn main() {
    let mut seen = BTreeSet::new();
    let mut print = |clip: String, mission: &str, who: &str, style: &str, text: &str| {
        if seen.insert(clip.clone()) {
            let line = serde_json::json!({"clip": clip, "mission": mission, "who": who, "style": style, "text": text});
            println!("{line}");
        }
    };
    let mut style = "";
    for line in include_str!("../../../story/cues.txt").lines() {
        if let Some(note) = line.strip_prefix("# ") {
            if note == "level" || note == "end" {
                style = note;
            }
        } else if let Some((id, text)) = line.split_once(": ") {
            print(format!("cue-{id}"), "cue", "coach", style, text);
        }
    }
    for mission in &library().missions {
        mission.walk(&mut |beat| {
            if let Beat::Say { who, style, text } = beat {
                print(clip_id(&mission.id, who, style, text), &mission.id, who, style, text);
            }
        });
    }
}
