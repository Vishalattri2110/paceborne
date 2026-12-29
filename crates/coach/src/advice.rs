// SPDX-License-Identifier: Apache-2.0
use crate::rules;
use chrono::NaiveDate;
use paceborne_drive::facts::Facts;
use paceborne_health::{readiness::Together, stress::Tension, Score};
use paceborne_train::fitness::Loads;
use serde::Serialize;
use std::collections::BTreeMap;

/// All that the rules may look at. What is not known stays empty, and the rules for it stay quiet.
pub struct Known<'a> {
    pub today: NaiveDate,
    /// Minutes since midnight.
    pub minute: u32,
    pub facts: &'a Facts,
    pub loads: &'a Loads,
    pub readiness: Option<&'a Score>,
    pub together: Option<&'a Together>,
    /// Minutes of sleep that are open.
    pub sleep_debt: Option<f64>,
    /// Minutes by which the times of going to bed differ.
    pub bed_spread: Option<f64>,
    pub tension: Option<&'a Tension>,
    /// The mood was low for a while.
    pub low_mood: bool,
    /// The plan has something hard for today, with its name.
    pub hard_today: Option<&'a str>,
    /// Millilitres of the day's goal. Nothing when no drinks are written down.
    pub water_goal: Option<f64>,
}

/// What a button under the advice can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    None,
    EasyRun,
    Walk,
    /// Opens the plan to move or shorten a day.
    ChangePlan,
    Strength,
    Breathe,
    Bedtime,
    Drink,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Advice {
    pub key: &'static str,
    pub title: &'static str,
    pub text: String,
    /// The values that led to it.
    pub because: Vec<String>,
    /// The rule in one sentence, with its public source, or that it is a habit among coaches.
    pub rule: &'static str,
    pub action: Action,
    /// 1 is nice to know, 5 comes first.
    pub weight: u8,
}

/// Advice that somebody does not want to see until a day.
pub type Muted = BTreeMap<String, NaiveDate>;

/// The most important first, and never more than `most`: a coach who says ten things says nothing.
pub fn advise(known: &Known, muted: &Muted, most: usize) -> Vec<Advice> {
    let mut out: Vec<Advice> = rules::ALL.iter().filter_map(|rule| rule(known)).collect();
    out.retain(|a| muted.get(a.key).is_none_or(|until| *until < known.today));
    out.sort_by_key(|a| (std::cmp::Reverse(a.weight), a.key));
    // Somebody who should rest does not need a push on the same day.
    if out.iter().any(|a| a.weight >= 4) {
        out.retain(|a| a.weight >= 4 || !matches!(a.action, Action::EasyRun | Action::Strength | Action::Walk));
    }
    out.truncate(most);
    out
}
