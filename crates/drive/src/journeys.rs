// SPDX-License-Identifier: Apache-2.0
//! Walks through made-up country. The distance of each day moves the walker along the path.

use crate::{Facts, What};
use chrono::NaiveDate;
use serde::Serialize;

pub struct Stop {
    pub km: f64,
    pub name: &'static str,
    pub text: &'static str,
}

pub struct Journey {
    pub key: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub stops: &'static [Stop],
}

macro_rules! journey {
    ($key:literal $name:literal $text:literal $($km:literal $stop:literal $what:literal;)*) => {
        Journey { key: $key, name: $name, text: $text, stops: &[$(Stop { km: $km, name: $stop, text: $what },)*] }
    };
}

pub const JOURNEYS: &[Journey] = &[
    journey! { "shore" "The Shore Path" "Two easy weeks between dunes and boats."
        0.0 "Ferry steps" "The ferry has gone. Gulls argue about a crust, and the path begins behind the last bollard.";
        7.0 "Net lofts" "Black sheds stand in a row. Somebody mends a net and nods without looking up.";
        18.0 "Whale bench" "A bench stands here, made of driftwood. At low tide you see the old harbour wall.";
        31.0 "Salt gardens" "Shallow basins shine like windows. The salt crunches under your shoes.";
        45.0 "Stump light" "Only the lower half of the tower is left. The lamp still burns, now at the height of your eyes.";
        60.0 "Long sands" "Nothing but beach for an hour. Your own steps are the only line in it.";
        75.0 "Harbour of the reeds" "Smoke, bread and a bell. You have walked the whole shore.";
    },
    journey! { "pass" "Over the High Pass" "Up through three valleys and down on the other side."
        0.0 "Mill bridge" "The river is loud here. A yellow sign with a boot points up.";
        12.0 "Cherry terraces" "Walls of dry stone hold up the trees. A dog walks with you to the last house.";
        27.0 "Bell meadow" "The cows wear bells of different size. It sounds like a slow song.";
        44.0 "Tree line" "The last pines are no taller than you. Behind them everything is sky.";
        58.0 "Hut of the two stoves" "Soup from the left stove, tea from the right one. Your name goes into the book.";
        71.0 "The High Pass" "Wind from both sides at once. On the stone somebody painted a small sun.";
        90.0 "Glacier lake" "The water is green and still. A block of ice turns over with a sigh.";
        115.0 "Larch road" "The needles are soft under your feet. You hear a train for the first time in days.";
        140.0 "Station in the valley" "The clock is five minutes slow. You are over the mountains.";
    },
    journey! { "river" "From Spring to Sea" "One river, from the first drop to the salt water."
        0.0 "The spring" "The river is as wide as your hand. You step over it, just because you can.";
        25.0 "First mill" "The wheel turns for nobody. A kingfisher owns the place now.";
        60.0 "Meeting of waters" "Brown water joins the clear one. For a while they flow side by side.";
        105.0 "Rope ferry" "You pull yourself across. The rope is wet and the far bank smells of mint.";
        160.0 "Old locks" "Eleven gates, eleven gardens. In each garden a different kind of beans.";
        220.0 "City of bridges" "You count nineteen bridges and lose count twice. The river does not hurry.";
        290.0 "Willow islands" "The path jumps from island to island on low wooden planks.";
        350.0 "Last lock" "Beyond this gate the water rises and falls. A seal looks at you, and is not impressed.";
        400.0 "The sea" "The river ends without a sign. You came the whole way with it.";
    },
    journey! { "round" "The Great Round" "A year of days on foot, once around a whole island."
        0.0 "Stone of the start" "Every walk around the island begins at this stone. Left or right is the same. You go left.";
        80.0 "Cape of cranes" "They stand on one leg and wait for a wind that suits them.";
        190.0 "Glass dunes" "Lightning struck the sand here. It lies there in thin pipes.";
        320.0 "Wine road" "Every gate has a table with a jug of water for people who walk.";
        480.0 "Quiet city" "Nobody has lived here for a hundred years. Fig trees grow out of the windows.";
        650.0 "Black beach" "The stones are warm until midnight. You can hear the mountain grumble.";
        830.0 "Thousand steps" "There are 1022. Everybody counts, and everybody agrees that 1022 sounds worse.";
        1000.0 "Lighthouse of two keepers" "They have not spoken for years, but they made soup for you together.";
        1200.0 "Stone of the start" "The moss on the stone is a little thicker. You are around.";
    },
];

pub fn find(key: &str) -> Option<&'static Journey> {
    JOURNEYS.iter().find(|j| j.key == key)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Standing {
    pub km: f64,
    pub length: f64,
    /// Number of the last stop that was reached.
    pub at: usize,
    pub next: Option<usize>,
    /// The day of each stop that was reached.
    pub reached: Vec<NaiveDate>,
    pub finished: Option<NaiveDate>,
}

impl Journey {
    pub fn length(&self) -> f64 {
        self.stops.last().map_or(0.0, |s| s.km)
    }

    /// Where somebody is who set out on `from`.
    pub fn standing(&self, facts: &Facts, from: NaiveDate, today: NaiveDate) -> Standing {
        let mut km = 0.0;
        let mut reached = vec![from];
        for (day, meters) in facts.numbers(What::Distance).range(from..=today.max(from)) {
            km += meters / 1000.0;
            while self.stops.get(reached.len()).is_some_and(|s| km >= s.km) {
                reached.push(*day);
            }
        }
        let done = reached.len() == self.stops.len();
        Standing {
            km: km.min(self.length()),
            length: self.length(),
            at: reached.len() - 1,
            next: (!done).then_some(reached.len()),
            finished: if done { reached.last().copied() } else { None },
            reached,
        }
    }

    /// The path as points between 0 and 1, one for each half per cent, always the same for the same
    /// journey. The walker is at `share * 200`.
    pub fn path(&self) -> Vec<[f32; 2]> {
        let seed = self.key.bytes().fold(0.0f32, |s, b| (s * 1.7 + f32::from(b)) % 97.0);
        let points = (0..=200).map(|i| {
            let t = i as f32 / 200.0;
            let sway = (t * 9.0 + seed).sin() * 0.16 + (t * 21.0 + seed * 2.0).sin() * 0.07;
            [0.04 + 0.92 * t, 0.5 + sway * (0.4 + t) + 0.12 * (t * 4.0 + seed).cos()]
        });
        points.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::{date, even};

    #[test]
    fn walks_from_stop_to_stop() {
        let f = Facts::new(vec![]).with(What::Distance, even("2026-03-01", 20, 6000.0));
        let shore = find("shore").unwrap();
        let s = shore.standing(&f, date("2026-03-03"), date("2026-03-06"));
        assert_eq!((s.km, s.at, s.next, s.finished), (24.0, 2, Some(3), None));
        assert_eq!(s.reached, [date("2026-03-03"), date("2026-03-04"), date("2026-03-05")]);
        let s = shore.standing(&f, date("2026-03-01"), date("2026-03-31"));
        assert_eq!((s.km, s.next, s.finished), (75.0, None, Some(date("2026-03-13"))));
    }

    #[test]
    fn paths_are_whole() {
        for j in JOURNEYS {
            assert!(j.stops[0].km == 0.0 && j.stops.windows(2).all(|w| w[0].km < w[1].km), "{}", j.key);
            assert!(j.path().iter().flatten().all(|v| (0.0..=1.0).contains(v)), "{}", j.key);
            assert!(j.stops.iter().all(|s| s.text.ends_with('.') && !s.text.contains("  ")), "{}", j.key);
        }
    }
}
