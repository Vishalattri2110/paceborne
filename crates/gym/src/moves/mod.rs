// SPDX-License-Identifier: Apache-2.0
//! The library of exercises.

mod cardio;
mod core;
mod legs;
mod mobility;
mod studio;
mod upper;
mod yoga;

use crate::figure::{Anchor, Key, Moving, Pose, Prop};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Legs,
    Upper,
    Core,
    Cardio,
    Mobility,
    Yoga,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gear {
    Dumbbells,
    Band,
    Bar,
    /// A chair, a box or a low step that does not move.
    Chair,
}

/// Easy, middle, hard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Easy,
    Middle,
    Hard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Count {
    Reps,
    Seconds,
}

pub struct Exercise {
    pub key: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub level: Level,
    pub gear: Option<Gear>,
    pub count: Count,
    /// One side after the other.
    pub sides: bool,
    /// Makes noise on the floor below.
    pub jumps: bool,
    /// What works or is stretched, the most important first.
    pub works: &'static str,
    /// Shown one after the other and spoken in the first set.
    pub how: &'static [&'static str],
    pub moving: Moving,
}

impl Group {
    pub const ALL: [Group; 6] = [Group::Legs, Group::Upper, Group::Core, Group::Cardio, Group::Mobility, Group::Yoga];

    pub fn name(self) -> &'static str {
        match self {
            Group::Legs => "Legs and hips",
            Group::Upper => "Arms, chest and back",
            Group::Core => "Core",
            Group::Cardio => "Out of breath",
            Group::Mobility => "Mobility",
            Group::Yoga => "Yoga",
        }
    }

    /// How much energy it takes compared with sitting still. Ainsworth and others 2011, Med Sci
    /// Sports Exerc 43:1575-1581, codes 02054, 02022, 02020, 02101 and 02150.
    pub fn met(self) -> f64 {
        match self {
            Group::Legs | Group::Upper => 3.5,
            Group::Core => 3.8,
            Group::Cardio => 8.0,
            Group::Mobility => 2.3,
            Group::Yoga => 2.5,
        }
    }
}

impl Gear {
    pub const ALL: [Gear; 4] = [Gear::Dumbbells, Gear::Band, Gear::Bar, Gear::Chair];

    pub fn name(self) -> &'static str {
        match self {
            Gear::Dumbbells => "Dumbbells",
            Gear::Band => "Stretch band",
            Gear::Bar => "Pull-up bar",
            Gear::Chair => "Chair or step",
        }
    }
}

impl Exercise {
    /// Like `Group::met`, with the milder kinds apart: Pilates 3.0 (code 02105) and moves without
    /// leaps that everybody can do 5.0 (code 03020).
    pub fn met(&self) -> f64 {
        if studio::PILATES.iter().any(|e| e.key == self.key) {
            return 3.0;
        }
        match self.group {
            Group::Cardio if self.level == Level::Easy && !self.jumps => 5.0,
            group => group.met(),
        }
    }
}

pub fn all() -> impl Iterator<Item = &'static Exercise> + Clone {
    let studio = [studio::BOXING, studio::DANCE, studio::PILATES];
    [legs::ALL, upper::ALL, core::ALL, cardio::ALL, mobility::ALL, yoga::ALL].into_iter().chain(studio).flatten()
}

pub fn find(key: &str) -> Option<&'static Exercise> {
    all().find(|e| e.key == key)
}

/// What somebody looks for. Empty lists and `None` mean that it does not matter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub words: String,
    pub groups: Vec<Group>,
    /// The things that are there. Exercises that need others are left out.
    pub gear: Option<Vec<Gear>>,
    pub most: Option<Level>,
    pub quiet: bool,
}

impl Filter {
    pub fn fits(&self, e: &Exercise) -> bool {
        let text = format!("{} {} {}", e.name, e.works, e.group.name()).to_lowercase();
        self.words.to_lowercase().split_whitespace().all(|w| text.contains(w))
            && (self.groups.is_empty() || self.groups.contains(&e.group))
            && self.gear.as_ref().is_none_or(|have| e.gear.is_none_or(|g| have.contains(&g)))
            && self.most.is_none_or(|m| e.level <= m)
            && !(self.quiet && e.jumps)
    }
}

/// Others for the same part of the body, the ones closest in level first.
pub fn instead_of(key: &str, filter: &Filter) -> Vec<&'static Exercise> {
    let Some(old) = find(key) else { return Vec::new() };
    let filter = Filter { groups: vec![old.group], words: String::new(), ..filter.clone() };
    let mut out: Vec<_> = all().filter(|e| e.key != key && filter.fits(e)).collect();
    let main = old.works.split(',').next().unwrap_or_default();
    out.sort_by_key(|e| {
        (!e.works.contains(main), (e.level as i32 - old.level as i32).abs(), e.count != old.count, e.name)
    });
    out
}

const STAND: Pose = Pose {
    back: [0.0; 2],
    head: 0.0,
    arm: [180.0; 2],
    fore: [172.0; 2],
    thigh: [180.0; 2],
    shin: [180.0; 2],
    foot: [90.0; 2],
    lift: 0.0,
    shift: 0.0,
};

/// On the back, the head to the left.
const LIE: Pose = Pose {
    back: [270.0; 2],
    head: 270.0,
    arm: [92.0; 2],
    fore: [90.0; 2],
    thigh: [90.0; 2],
    shin: [90.0; 2],
    foot: [20.0; 2],
    ..STAND
};

/// On hands and knees.
const FOURS: Pose = Pose { back: [74.0; 2], head: 80.0, fore: [180.0; 2], shin: [270.0; 2], foot: [262.0; 2], ..STAND };

/// Hands and toes, the body in one line.
const PLANK: Pose = Pose {
    back: [72.0; 2],
    head: 78.0,
    fore: [180.0; 2],
    thigh: [252.0; 2],
    shin: [252.0; 2],
    foot: [180.0; 2],
    ..STAND
};

const HANDS_ON_HIPS: Pose = Pose { arm: [145.0, 215.0], fore: [205.0, 155.0], foot: [110.0, 250.0], ..STAND };

const fn side(anchor: Anchor, prop: Prop, keys: &'static [Key]) -> Moving {
    Moving { anchor, keys, front: false, prop }
}

const fn front(anchor: Anchor, prop: Prop, keys: &'static [Key]) -> Moving {
    Moving { anchor, keys, front: true, prop }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn library_is_whole() {
        let keys: BTreeSet<_> = all().map(|e| e.key).collect();
        let names: BTreeSet<_> = all().map(|e| e.name).collect();
        assert!(keys.len() == all().count() && names.len() == keys.len() && keys.len() >= 55);
        for e in all() {
            assert!(e.how.len() >= 2 && e.how.iter().all(|h| h.ends_with('.')), "{}", e.key);
            assert!(!e.works.is_empty() && e.moving.seconds() >= 0.5, "{}", e.key);
        }
        for g in Group::ALL {
            assert!(all().filter(|e| e.group == g).count() >= 7, "{g:?}");
        }
    }

    /// Knees and elbows only bend the way they do, and nothing sinks into the ground.
    #[test]
    fn bodies_can_do_it() {
        for e in all() {
            let m = &e.moving;
            for (pose, _, _) in m.keys {
                for i in 0..2 {
                    let knee = pose.shin[i] - pose.thigh[i];
                    let elbow = pose.arm[i] - pose.fore[i];
                    if !m.front {
                        assert!((-6.0..=160.0).contains(&knee), "{} knee {knee}", e.key);
                        assert!((-6.0..=160.0).contains(&elbow), "{} elbow {elbow}", e.key);
                    }
                }
                assert!((pose.back[0] - pose.back[1]).abs() <= 70.0, "{} back", e.key);
            }
            for i in 0..100 {
                let j = m.at(m.seconds() * i as f32 / 100.0, false);
                assert!(j.all().iter().all(|p| p.1 >= -0.001 && p.0.abs() < 1.3), "{}", e.key);
            }
        }
    }

    /// From one tenth of a second to the next nothing jumps, also at the end of a round.
    #[test]
    fn figures_move_smoothly() {
        for e in all() {
            let m = &e.moving;
            let steps = (m.seconds() * 60.0) as usize;
            for i in 0..=steps {
                let (a, b) = (m.at(i as f32 / 60.0, false), m.at((i + 1) as f32 / 60.0, false));
                for (p, q) in a.all().iter().zip(b.all()) {
                    let d = (p.0 - q.0).hypot(p.1 - q.1);
                    assert!(d < 0.09, "{} jumps by {d} at {i}", e.key);
                }
            }
        }
    }

    #[test]
    fn mild_moves_take_less() {
        let met = |key| find(key).unwrap().met();
        assert_eq!((met("arm-pump"), met("step-touch"), met("march")), (3.0, 5.0, 5.0));
        assert_eq!((met("burpee"), met("jumping-jack"), met("crunch")), (8.0, 8.0, 3.8));
    }

    #[test]
    fn filter_and_swap() {
        let none = Filter { gear: Some(vec![]), quiet: true, most: Some(Level::Easy), ..Filter::default() };
        let list: Vec<_> = all().filter(|e| none.fits(e)).collect();
        assert!(list.len() > 10 && list.iter().all(|e| e.gear.is_none() && !e.jumps && e.level == Level::Easy));
        let words = Filter { words: "push CHEST".into(), ..Filter::default() };
        assert!(all().filter(|e| words.fits(e)).any(|e| e.key == "push-up"));
        let other = instead_of("push-up", &Filter::default());
        assert!(other.iter().take(3).any(|e| e.key == "knee-push-up"), "{:?}", other[0].key);
        assert!(other.iter().all(|e| e.group == Group::Upper && e.key != "push-up"));
        assert!(instead_of("nothing", &Filter::default()).is_empty());
    }
}
