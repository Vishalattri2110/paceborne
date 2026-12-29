// SPDX-License-Identifier: Apache-2.0
//! A way to follow: places in order, and what to do at some of them.

use paceborne_core::{geo::Pos, sport::Sport};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub pos: Pos,
    pub alt: Option<f32>,
    /// Metres from the start.
    pub dist: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Turn {
    Left,
    SlightLeft,
    SharpLeft,
    Right,
    SlightRight,
    SharpRight,
    Straight,
    UTurn,
    Summit,
    Valley,
    Water,
    Food,
    Danger,
    FirstAid,
    Sprint,
    #[default]
    Note,
}

impl Turn {
    pub const ALL: [Turn; 16] = [
        Turn::Left,
        Turn::SlightLeft,
        Turn::SharpLeft,
        Turn::Right,
        Turn::SlightRight,
        Turn::SharpRight,
        Turn::Straight,
        Turn::UTurn,
        Turn::Summit,
        Turn::Valley,
        Turn::Water,
        Turn::Food,
        Turn::Danger,
        Turn::FirstAid,
        Turn::Sprint,
        Turn::Note,
    ];

    /// A way to go, not a place on it.
    pub fn is_way(self) -> bool {
        use Turn::*;
        matches!(self, Left | SlightLeft | SharpLeft | Right | SlightRight | SharpRight | Straight | UTurn)
    }

    /// The name in TCX files.
    pub fn name(self) -> &'static str {
        match self {
            Turn::Left => "Left",
            Turn::SlightLeft => "Slight Left",
            Turn::SharpLeft => "Sharp Left",
            Turn::Right => "Right",
            Turn::SlightRight => "Slight Right",
            Turn::SharpRight => "Sharp Right",
            Turn::Straight => "Straight",
            Turn::UTurn => "U Turn",
            Turn::Summit => "Summit",
            Turn::Valley => "Valley",
            Turn::Water => "Water",
            Turn::Food => "Food",
            Turn::Danger => "Danger",
            Turn::FirstAid => "First Aid",
            Turn::Sprint => "Sprint",
            Turn::Note => "Generic",
        }
    }

    pub fn from_name(name: &str) -> Turn {
        let key = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        let want = key(name);
        Turn::ALL
            .into_iter()
            .find(|t| key(t.name()) == want)
            .or(match want.as_str() {
                "turnleft" | "leftfork" => Some(Turn::Left),
                "turnright" | "rightfork" => Some(Turn::Right),
                "tsll" | "bearleft" | "keepleft" => Some(Turn::SlightLeft),
                "tslr" | "bearright" | "keepright" => Some(Turn::SlightRight),
                "tshl" => Some(Turn::SharpLeft),
                "tshr" => Some(Turn::SharpRight),
                "tl" => Some(Turn::Left),
                "tr" => Some(Turn::Right),
                "continue" | "c" | "middlefork" => Some(Turn::Straight),
                "tu" | "uturn" | "turnaround" => Some(Turn::UTurn),
                "drinkingwater" => Some(Turn::Water),
                "restaurant" => Some(Turn::Food),
                _ => None,
            })
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cue {
    pub pos: Pos,
    /// Metres from the start.
    pub dist: f64,
    pub turn: Turn,
    pub name: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Course {
    pub name: String,
    pub note: String,
    pub sport: Sport,
    pub places: Vec<Place>,
    pub cues: Vec<Cue>,
}

impl Course {
    pub fn new(name: &str, sport: Sport, ways: impl IntoIterator<Item = (Pos, Option<f32>)>) -> Course {
        let mut course = Course { name: name.into(), sport, ..Course::default() };
        for (pos, alt) in ways {
            let dist = course.places.last().map_or(0.0, |p| p.dist + p.pos.distance(pos));
            course.places.push(Place { pos, alt, dist });
        }
        course
    }

    pub fn meters(&self) -> f64 {
        self.places.last().map_or(0.0, |p| p.dist)
    }

    /// Puts a cue at the place next to it. When the way passes there more than once, the first time
    /// after the cue before it counts.
    pub fn add_cue(&mut self, mut cue: Cue) {
        let from = self.cues.last().map_or(0.0, |c| c.dist);
        let near = |places: &mut dyn Iterator<Item = &Place>| {
            let mut best: Option<(f64, f64)> = None;
            for p in places {
                let d = p.pos.distance(cue.pos);
                // A later pass has to be clearly nearer.
                if best.is_none_or(|b| d + 15.0 < b.0 || (d < b.0 && p.dist - b.1 < 100.0)) {
                    best = Some((d, p.dist));
                }
            }
            best
        };
        let later = near(&mut self.places.iter().filter(|p| p.dist >= from));
        let any = near(&mut self.places.iter());
        cue.dist = match (later, any) {
            (Some(l), Some(a)) if l.0 > a.0 + 50.0 => a.1,
            (Some(l), _) => l.1,
            (None, a) => a.map_or(0.0, |a| a.1),
        };
        self.cues.push(cue);
    }

    /// Puts a place with a name on the way, where it is nearest. Gives the metres beside the way.
    pub fn add_place(&mut self, mut cue: Cue) -> Option<f64> {
        let place = self.places.iter().min_by(|a, b| a.pos.distance(cue.pos).total_cmp(&b.pos.distance(cue.pos)))?;
        let beside = place.pos.distance(cue.pos);
        (cue.pos, cue.dist) = (place.pos, place.dist);
        self.cues.push(cue);
        self.sort_cues();
        Some(beside)
    }

    pub fn sort_cues(&mut self) {
        self.cues.sort_by(|a, b| a.dist.total_cmp(&b.dist));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Course {
        let start = Pos::new(-48.9, -12.3);
        let corner = start.moved(0.0, 500.0);
        let leg = |from: Pos, bearing| (0..10).map(move |i| (from.moved(bearing, f64::from(i) * 50.0), Some(12.0)));
        let mut c = Course::new("Harbour & back", Sport::Run, leg(start, 0.0).chain(leg(corner, 90.0)));
        c.note = "Quiet <roads>".into();
        c.add_cue(Cue { pos: corner, turn: Turn::Right, name: "Mill Lane".into(), ..Cue::default() });
        let end = c.places[19].pos;
        c.add_cue(Cue { pos: end, turn: Turn::Water, name: "Tap".into(), note: "Cold".into(), ..Cue::default() });
        c
    }

    #[test]
    fn cues_find_their_place() {
        let c = sample();
        assert!((c.meters() - 950.0).abs() < 1.0);
        assert!((c.cues[0].dist - 500.0).abs() < 1.0 && (c.cues[1].dist - 950.0).abs() < 1.0);
    }

    #[test]
    fn a_way_out_and_back_takes_cues_in_order() {
        let start = Pos::new(-48.9, -12.3);
        let ways = (0..=40).map(|i| (start.moved(0.0, 50.0 * f64::from(20 - (20i32 - i).abs())), None));
        let mut c = Course::new("", Sport::Run, ways);
        for _ in 0..2 {
            c.add_cue(Cue { pos: start.moved(0.0, 200.0), ..Cue::default() });
            c.add_cue(Cue { pos: start.moved(0.0, 1000.0), ..Cue::default() });
        }
        let at: Vec<i64> = c.cues.iter().map(|c| c.dist.round() as i64).collect();
        assert_eq!(at, [200, 1000, 1800, 1000]);
    }

    #[test]
    fn names_of_turns_read_back() {
        for t in Turn::ALL {
            assert_eq!(Turn::from_name(t.name()), t);
        }
        assert_eq!(Turn::from_name("U-turn"), Turn::UTurn);
        assert_eq!(Turn::from_name("castle"), Turn::Note);
    }

    #[test]
    fn places_on_the_way_keep_the_order() {
        let mut c = sample();
        let before = c.cues.len();
        let half = c.places[c.places.len() / 2];
        let near = half.pos.moved(3.0, 0.0);
        let beside =
            c.add_place(Cue { pos: near, name: "Spring".into(), turn: Turn::Water, ..Cue::default() }).unwrap();
        assert!(beside < 4.0, "{beside}");
        assert_eq!(c.cues.len(), before + 1);
        assert!(c.cues.windows(2).all(|w| w[0].dist <= w[1].dist));
        assert!(!Turn::Water.is_way() && Turn::UTurn.is_way());
        assert_eq!(Course::default().add_place(Cue::default()), None);
    }
}
