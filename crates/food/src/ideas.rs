// SPDX-License-Identifier: Apache-2.0
//! Simple dishes to choose from, worked out from the table of common foods.

use crate::table;
use paceborne_diary::food::{Food, Meal, Part, Recipe};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const SOURCE: &str = "idea";
pub const CREDIT: &str = "A simple dish from this app, worked out from the table of common foods. An estimate";

const TEXT: &str = include_str!("../data/ideas.txt");

/// What somebody may want to leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holds {
    Meat,
    Fish,
    Milk,
    Egg,
    Gluten,
    Nuts,
    Soy,
}

impl Holds {
    pub const ALL: [Holds; 7] =
        [Holds::Meat, Holds::Fish, Holds::Milk, Holds::Egg, Holds::Gluten, Holds::Nuts, Holds::Soy];

    pub fn name(self) -> &'static str {
        match self {
            Holds::Meat => "Meat",
            Holds::Fish => "Fish and seafood",
            Holds::Milk => "Milk",
            Holds::Egg => "Egg",
            Holds::Gluten => "Gluten",
            Holds::Nuts => "Nuts, peanuts and sesame",
            Holds::Soy => "Soy",
        }
    }
}

/// Every food of the dishes that holds something from the list. Oats count as gluten, because most
/// of them are not kept apart from wheat.
const HOLDING: [(&str, &[Holds]); 33] = [
    ("Oats, dry", &[Holds::Gluten]),
    ("Bread, rye", &[Holds::Gluten]),
    ("Bread, wholemeal", &[Holds::Gluten]),
    ("Pitta, wholemeal", &[Holds::Gluten]),
    ("Bulgur, cooked", &[Holds::Gluten]),
    ("Couscous, cooked", &[Holds::Gluten]),
    ("Pasta, cooked", &[Holds::Gluten]),
    ("Pasta, wholemeal, cooked", &[Holds::Gluten]),
    ("Milk, 2 % fat", &[Holds::Milk]),
    ("Kefir", &[Holds::Milk]),
    ("Butter, salted", &[Holds::Milk]),
    ("Yogurt, plain, low fat", &[Holds::Milk]),
    ("Yogurt, Greek, plain, fat free", &[Holds::Milk]),
    ("Cheese, cottage, 2 % fat", &[Holds::Milk]),
    ("Cheese, feta", &[Holds::Milk]),
    ("Cheese, Parmesan", &[Holds::Milk]),
    ("Cheese, ricotta", &[Holds::Milk]),
    ("Cheese, Cheddar", &[Holds::Milk]),
    ("Cheese, Gouda", &[Holds::Milk]),
    ("Egg, boiled", &[Holds::Egg]),
    ("Egg, fried", &[Holds::Egg]),
    ("Eggs, scrambled", &[Holds::Egg, Holds::Milk]),
    ("Walnuts", &[Holds::Nuts]),
    ("Almonds", &[Holds::Nuts]),
    ("Hazelnuts", &[Holds::Nuts]),
    ("Almond milk, unsweetened", &[Holds::Nuts]),
    ("Peanut butter", &[Holds::Nuts]),
    ("Hummus", &[Holds::Nuts]),
    ("Tahini", &[Holds::Nuts]),
    ("Sesame seeds", &[Holds::Nuts]),
    ("Soy milk, unsweetened", &[Holds::Soy]),
    ("Tofu, firm", &[Holds::Soy]),
    ("Soy sauce", &[Holds::Soy, Holds::Gluten]),
];

/// The rest of them, by the first word of the name.
const MEAT: [&str; 3] = ["Chicken", "Turkey", "Beef"];
const FISH: [&str; 4] = ["Tuna", "Salmon", "Cod", "Prawns"];

fn holds(food: &str) -> Vec<Holds> {
    let first = food.split([',', ' ']).next().unwrap_or_default();
    if MEAT.contains(&first) {
        return vec![Holds::Meat];
    }
    if FISH.contains(&first) {
        return vec![Holds::Fish];
    }
    if first == "Edamame" {
        return vec![Holds::Soy];
    }
    HOLDING.iter().find(|h| h.0 == food).map(|h| h.1.to_vec()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Idea {
    pub meals: Vec<Meal>,
    pub holds: Vec<Holds>,
    pub recipe: Recipe,
    /// One serving of it, as something that can be written down.
    pub food: Food,
}

impl Idea {
    pub fn kcal(&self) -> f64 {
        let grams = self.food.portions.first().map_or(0.0, |p| p.grams);
        self.food.per_100.kcal.unwrap_or(0.0) * grams / 100.0
    }

    pub fn protein(&self) -> f64 {
        let grams = self.food.portions.first().map_or(0.0, |p| p.grams);
        self.food.per_100.protein.unwrap_or(0.0) * grams / 100.0
    }
}

fn line(line: &str) -> Option<Idea> {
    let cells: Vec<&str> = line.split('|').collect();
    let [key, name, meals, parts, steps] = cells[..] else { return None };
    let part = |p: &str| {
        let (name, grams) = p.split_once('=')?;
        let food = table::common().iter().find(|f| f.name == name)?;
        Some(Part { name: name.into(), grams: grams.parse().ok()?, per_100: food.per_100 })
    };
    let parts = parts.split(';').map(part).collect::<Option<Vec<Part>>>()?;
    let mut holds: Vec<Holds> = parts.iter().flat_map(|p| holds(&p.name)).collect();
    holds.sort_unstable();
    holds.dedup();
    let recipe =
        Recipe { id: key.into(), name: name.into(), parts, servings: 1.0, steps: steps.into(), ..Recipe::default() };
    let food = Food { id: format!("{SOURCE}-{key}"), source: SOURCE.into(), ..recipe.food()? };
    let meals = [('B', Meal::Breakfast), ('L', Meal::Lunch), ('D', Meal::Dinner), ('S', Meal::Snack)]
        .into_iter()
        .filter(|(c, _)| meals.contains(*c))
        .map(|(_, m)| m)
        .collect();
    Some(Idea { meals, holds, recipe, food })
}

pub fn all() -> &'static [Idea] {
    static IDEAS: OnceLock<Vec<Idea>> = OnceLock::new();
    IDEAS.get_or_init(|| TEXT.lines().filter(|l| !l.starts_with('#')).filter_map(line).collect())
}

/// The energy that suits a meal: its usual share of the day, but not more than what is left.
/// Nothing when hardly anything is left, so that nobody is told to eat a tiny dinner.
pub fn room(meal: Meal, goal: f64, eaten: f64) -> Option<f64> {
    let share = match meal {
        Meal::Breakfast => 0.25,
        Meal::Lunch | Meal::Dinner => 0.32,
        Meal::Snack => 0.11,
    };
    let left = goal - eaten;
    (left >= goal * 0.1).then(|| (goal * share).min(left))
}

/// The dishes for a meal without what is left out. With a room for energy the nearest come first.
pub fn fitting(meal: Meal, room: Option<f64>, leave_out: &[Holds]) -> Vec<&'static Idea> {
    let mut list: Vec<&Idea> =
        all().iter().filter(|i| i.meals.contains(&meal) && !i.holds.iter().any(|h| leave_out.contains(h))).collect();
    if let Some(room) = room {
        list.sort_by(|a, b| (a.kcal() - room).abs().total_cmp(&(b.kcal() - room).abs()));
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_read_and_makes_sense() {
        let lines = TEXT.lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(all().len(), lines);
        for i in all() {
            assert!((80.0..900.0).contains(&i.kcal()), "{} has {}", i.recipe.name, i.kcal());
            assert!(!i.meals.is_empty() && i.recipe.steps.ends_with('.'));
        }
        for m in Meal::ALL {
            assert!(fitting(m, None, &[]).len() >= 6, "{}", m.name());
        }
    }

    #[test]
    fn a_food_that_holds_something_is_known() {
        // These words in the name of a food tell what it holds.
        let words: [(&str, Holds); 12] = [
            ("milk, 2", Holds::Milk),
            ("cheese", Holds::Milk),
            ("yogurt", Holds::Milk),
            ("butter, salted", Holds::Milk),
            ("bread", Holds::Gluten),
            ("pasta, ", Holds::Gluten),
            ("egg", Holds::Egg),
            ("nuts", Holds::Nuts),
            ("almond", Holds::Nuts),
            ("sesame", Holds::Nuts),
            ("soy", Holds::Soy),
            ("chicken", Holds::Meat),
        ];
        for i in all() {
            for p in &i.recipe.parts {
                for (word, holds) in words {
                    if p.name.to_lowercase().contains(word) {
                        assert!(i.holds.contains(&holds), "{} in {}", p.name, i.recipe.name);
                    }
                }
            }
        }
        for (name, _) in HOLDING {
            assert!(all().iter().any(|i| i.recipe.parts.iter().any(|p| p.name == name)), "{name}");
        }
    }

    #[test]
    fn what_is_left_out_stays_out_and_the_nearest_is_first() {
        let vegan = [Holds::Meat, Holds::Fish, Holds::Milk, Holds::Egg];
        for m in Meal::ALL {
            let list = fitting(m, Some(500.0), &vegan);
            assert!(list.len() >= 2, "{}", m.name());
            assert!(list.iter().all(|i| !i.holds.iter().any(|h| vegan.contains(h))));
            assert!((list[0].kcal() - 500.0).abs() <= (list[1].kcal() - 500.0).abs());
        }
    }

    #[test]
    fn nobody_is_told_to_eat_a_tiny_dinner() {
        assert_eq!(room(Meal::Dinner, 2000.0, 1000.0), Some(640.0));
        assert_eq!(room(Meal::Dinner, 2000.0, 1500.0), Some(500.0));
        assert_eq!(room(Meal::Dinner, 2000.0, 1950.0), None);
    }
}
