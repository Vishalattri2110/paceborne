// SPDX-License-Identifier: Apache-2.0
//! Opens voice packs as the app does, decodes every clip that the story needs from them and says
//! what is missing: `cargo run --release -p paceborne-audio --example packs -- FILE...`

use paceborne_audio::{Pack, Voices};
use paceborne_story::{
    format::{clip_id, Beat},
    library::library,
};
use std::{collections::BTreeMap, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut voices = Voices::default();
    let mut clips = 0;
    for file in std::env::args().skip(1) {
        match Pack::open(Path::new(&file)) {
            Ok(pack) => {
                println!("{file}: {} clips", pack.len());
                clips += pack.len();
                voices.add(pack);
            }
            Err(e) => {
                eprintln!("{file}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let mut wanted: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let cues = include_str!("../../../story/cues.txt").lines().filter(|l| !l.starts_with('#'));
    let cues = cues.filter_map(|l| l.split_once(": ")).map(|(id, _)| format!("cue-{id}"));
    wanted.insert("cues".into(), cues.collect());
    for mission in &library().missions {
        let ids = wanted.entry(mission.id.clone()).or_default();
        mission.walk(&mut |beat| {
            if let Beat::Say { who, style, text } = beat {
                ids.push(clip_id(&mission.id, who, style, text));
            }
        });
    }
    let (mut whole, mut bad, mut decoded, mut seconds) = (Vec::new(), 0, 0, 0.0);
    for (mission, ids) in &wanted {
        let there: Vec<_> = ids.iter().filter(|id| voices.has(id)).collect();
        for id in &there {
            let sound = voices.load(id).unwrap_or_default();
            let peak = sound.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            if sound.len() < 4_800 || !(0.05..=1.0).contains(&peak) {
                println!("bad clip {id}: {} samples, peak {peak:.2}", sound.len());
                bad += 1;
            }
            decoded += 1;
            seconds += sound.len() as f64 / 48_000.0;
        }
        match ids.len() - there.len() {
            0 => whole.push(mission.as_str()),
            n if !there.is_empty() => println!("{mission}: {n} of {} clips are not there", ids.len()),
            _ => {}
        }
    }
    println!("{clips} clips, {decoded} used, {:.1} minutes, {bad} bad. Whole: {}", seconds / 60.0, whole.join(" "));
    if bad == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
