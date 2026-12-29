// SPDX-License-Identifier: Apache-2.0
//! Shoes, bikes and what else wears out, with the way they have gone.

use crate::Keep;
use paceborne_core::{Activity, Sport};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Shoes,
    Bike,
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    pub id: String,
    pub name: String,
    pub sort: Sort,
    /// What it had already gone before the app knew it.
    pub before_m: f64,
    /// Remind when it has gone this far.
    pub limit_m: Option<f64>,
    /// New recordings of these sports use it.
    pub sports: Vec<Sport>,
    pub retired: bool,
}

impl Keep for Gear {
    const KIND: &'static str = "gear";
    fn id(&self) -> &str {
        &self.id
    }
}

impl Gear {
    /// An activity names its gear by id. One from a file brings a name.
    pub fn is(&self, named: &str) -> bool {
        self.id == named || self.name == named
    }

    pub fn meters(&self, activities: &[Activity]) -> f64 {
        let used = activities.iter().filter(|a| a.gear.as_deref().is_some_and(|g| self.is(g)));
        self.before_m + used.map(|a| a.summary.meters).sum::<f64>()
    }

    /// The part of its life that is used up.
    pub fn worn(&self, activities: &[Activity]) -> Option<f64> {
        self.limit_m.filter(|l| *l > 0.0).map(|l| self.meters(activities) / l)
    }
}

/// What a new recording of a sport uses.
pub fn usual(all: &[Gear], sport: Sport) -> Option<&Gear> {
    all.iter().find(|g| !g.retired && g.sports.contains(&sport))
}

/// Names in the activities that no gear has yet, each once.
pub fn unknown(all: &[Gear], activities: &[Activity]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in activities.iter().filter_map(|a| a.gear.as_ref()) {
        if !name.is_empty() && !out.contains(name) && !all.iter().any(|g| g.is(name)) {
            out.push(name.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use paceborne_core::Summary;

    #[test]
    fn counts_by_id_and_by_name() {
        let run = |gear: &str| Activity {
            gear: Some(gear.into()),
            summary: Summary { meters: 10_000.0, ..Summary::default() },
            ..Activity::default()
        };
        let list = [run("g1"), run("Blue"), run("Red"), run("Red")];
        let blue = Gear {
            id: "g1".into(),
            name: "Blue".into(),
            before_m: 5000.0,
            limit_m: Some(50_000.0),
            sports: vec![Sport::Run],
            ..Gear::default()
        };
        assert_eq!((blue.meters(&list), blue.worn(&list)), (25_000.0, Some(0.5)));
        assert_eq!(unknown(std::slice::from_ref(&blue), &list), ["Red"]);
        assert_eq!(usual(std::slice::from_ref(&blue), Sport::Run), Some(&blue));
        assert_eq!(usual(&[Gear { retired: true, ..blue }], Sport::Run), None);
    }
}
