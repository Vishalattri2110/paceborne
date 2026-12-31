// SPDX-License-Identifier: Apache-2.0
//! The base: what is found on runs is spent on buildings, and buildings open new things.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

const fn item(id: &'static str, name: &'static str, about: &'static str) -> Item {
    Item { id, name, about }
}

pub const ITEMS: [Item; 12] = [
    item("lamp-oil", "Lamp oil", "Keeps the light burning."),
    item("rope", "Rope", "For boats, nets and ladders."),
    item("tins", "Tinned food", "Labels long gone. Every meal is a surprise."),
    item("bandage", "Bandages", "Clean, if you do not ask how old."),
    item("copper", "Copper wire", "Radios eat it by the metre."),
    item("timber", "Timber", "Doors, floors and firewood."),
    item("seeds", "Seeds", "Next year in a paper bag."),
    item("tools", "Hand tools", "Everybody borrows them. Nobody returns them."),
    item("batteries", "Batteries", "Half full is still full enough."),
    item("cloth", "Sailcloth", "Tents, coats and, once a year, sails."),
    item("books", "Books", "The school takes any of them."),
    item("medicine", "Medicine", "Goes straight to the infirmary."),
];

pub fn item_name(id: &str) -> String {
    ITEMS.iter().find(|i| i.id == id).map_or_else(|| id.replace('-', " "), |i| i.name.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Building {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub levels: u8,
    /// Needed for the first level; each level more needs as much again.
    pub cost: &'static [(&'static str, u32)],
    /// How much the settlement grows with each level.
    pub people: u32,
    pub after: Option<&'static str>,
}

pub const BUILDINGS: [Building; 9] = [
    Building {
        id: "lamp",
        name: "Lamp room",
        about: "A brighter light brings more people in.",
        levels: 5,
        cost: &[("lamp-oil", 3), ("copper", 1)],
        people: 4,
        after: None,
    },
    Building {
        id: "kitchen",
        name: "Kitchen",
        about: "Hot meals, and a table long enough for everybody.",
        levels: 4,
        cost: &[("tins", 3), ("timber", 2)],
        people: 5,
        after: None,
    },
    Building {
        id: "infirmary",
        name: "Infirmary",
        about: "Four beds and one very stubborn doctor.",
        levels: 4,
        cost: &[("bandage", 3), ("medicine", 1)],
        people: 3,
        after: Some("kitchen"),
    },
    Building {
        id: "radio",
        name: "Radio room",
        about: "Better reception, more broadcasts.",
        levels: 4,
        cost: &[("copper", 3), ("batteries", 2)],
        people: 2,
        after: Some("lamp"),
    },
    Building {
        id: "garden",
        name: "Walled garden",
        about: "Out of the wind. Potatoes first, flowers later.",
        levels: 4,
        cost: &[("seeds", 3), ("tools", 1)],
        people: 4,
        after: Some("kitchen"),
    },
    Building {
        id: "boats",
        name: "Boat shed",
        about: "From here the islands are within reach.",
        levels: 4,
        cost: &[("rope", 3), ("cloth", 2), ("timber", 1)],
        people: 3,
        after: Some("lamp"),
    },
    Building {
        id: "workshop",
        name: "Workshop",
        about: "If it is broken, it comes here. If it works, it comes here later.",
        levels: 4,
        cost: &[("tools", 3), ("timber", 2)],
        people: 3,
        after: Some("kitchen"),
    },
    Building {
        id: "school",
        name: "School",
        about: "One room, eleven children, no agreement on anything.",
        levels: 3,
        cost: &[("books", 4), ("timber", 2)],
        people: 6,
        after: Some("garden"),
    },
    Building {
        id: "wall",
        name: "Sea wall",
        about: "Everybody sleeps better behind it.",
        levels: 5,
        cost: &[("timber", 4), ("tools", 1), ("rope", 1)],
        people: 5,
        after: Some("workshop"),
    },
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Base {
    pub items: BTreeMap<String, u32>,
    pub built: BTreeMap<String, u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cannot {
    Unknown,
    Finished,
    NeedsFirst(&'static str),
    Missing,
}

impl Base {
    pub fn level(&self, building: &str) -> u8 {
        self.built.get(building).copied().unwrap_or(0)
    }

    pub fn add(&mut self, items: &BTreeMap<String, u32>) {
        for (item, count) in items {
            *self.items.entry(item.clone()).or_default() += count;
        }
    }

    pub fn cost(&self, building: &Building) -> Vec<(&'static str, u32)> {
        let times = u32::from(self.level(building.id)) + 1;
        building.cost.iter().map(|(item, n)| (*item, n * times)).collect()
    }

    pub fn can_build(&self, id: &str) -> Result<&'static Building, Cannot> {
        let building = BUILDINGS.iter().find(|b| b.id == id).ok_or(Cannot::Unknown)?;
        if self.level(id) >= building.levels {
            return Err(Cannot::Finished);
        }
        if let Some(after) = building.after.filter(|a| self.level(a) == 0) {
            return Err(Cannot::NeedsFirst(after));
        }
        let have = |(item, n): &(&str, u32)| self.items.get(*item).copied().unwrap_or(0) >= *n;
        self.cost(building).iter().all(have).then_some(building).ok_or(Cannot::Missing)
    }

    pub fn build(&mut self, id: &str) -> Result<u8, Cannot> {
        let building = self.can_build(id)?;
        for (item, n) in self.cost(building) {
            if let Some(have) = self.items.get_mut(item) {
                *have -= n;
            }
        }
        self.items.retain(|_, n| *n > 0);
        let level = self.built.entry(id.into()).or_default();
        *level += 1;
        Ok(*level)
    }

    /// Everything that the work so far has cost.
    pub fn spent(&self) -> BTreeMap<String, u32> {
        let mut out = BTreeMap::new();
        for b in &BUILDINGS {
            // Level n costs n times the first level.
            let level = u32::from(self.level(b.id));
            for (item, n) in b.cost.iter().filter(|_| level > 0) {
                *out.entry(item.to_string()).or_default() += n * level * (level + 1) / 2;
            }
        }
        out
    }

    /// Takes every building down and puts all it cost back into the store.
    pub fn restart(&mut self) {
        let back = self.spent();
        self.add(&back);
        self.built.clear();
    }

    /// People who live at the base.
    pub fn people(&self) -> u32 {
        14 + BUILDINGS.iter().map(|b| b.people * u32::from(self.level(b.id))).sum::<u32>()
    }

    /// The share of all building work that is done.
    pub fn progress(&self) -> f32 {
        let all: u32 = BUILDINGS.iter().map(|b| u32::from(b.levels)).sum();
        let done: u32 = BUILDINGS.iter().map(|b| u32::from(self.level(b.id))).sum();
        done as f32 / all as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_built_in_some_order() {
        let mut base = Base::default();
        assert_eq!(base.can_build("lamp"), Err(Cannot::Missing));
        assert_eq!(base.can_build("school"), Err(Cannot::NeedsFirst("garden")));
        base.add(&ITEMS.iter().map(|i| (i.id.to_string(), 500)).collect());
        while base.progress() < 1.0 {
            let before = base.progress();
            for b in &BUILDINGS {
                let _ = base.build(b.id);
            }
            assert!(base.progress() > before);
        }
        assert_eq!(base.build("lamp"), Err(Cannot::Finished));
        assert!(base.people() > 100);
    }

    #[test]
    fn a_new_start_gives_everything_back() {
        let mut base = Base::default();
        let all: BTreeMap<String, u32> = ITEMS.iter().map(|i| (i.id.to_string(), 60)).collect();
        base.add(&all);
        for id in ["lamp", "kitchen", "kitchen", "radio", "kitchen", "garden"] {
            base.build(id).unwrap();
        }
        assert_ne!(base.items, all);
        base.restart();
        assert_eq!((base.items, base.built.len()), (all, 0));
    }

    #[test]
    fn building_uses_the_items_up() {
        let mut base = Base::default();
        base.add(&BTreeMap::from([("lamp-oil".into(), 4), ("copper".into(), 1)]));
        assert_eq!(base.build("lamp"), Ok(1));
        assert_eq!(base.items, BTreeMap::from([("lamp-oil".to_string(), 1)]));
        assert_eq!(base.can_build("lamp"), Err(Cannot::Missing));
    }

    #[test]
    fn costs_name_real_items() {
        for b in &BUILDINGS {
            for (item, _) in b.cost {
                assert!(ITEMS.iter().any(|i| i.id == *item), "{item}");
            }
        }
    }
}
