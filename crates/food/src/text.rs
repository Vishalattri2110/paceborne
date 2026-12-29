// SPDX-License-Identifier: Apache-2.0
//! Understands a line such as `2 slices of bread, a banana and 200 ml whole milk`.

use crate::table::{search, words};
use paceborne_diary::food::Food;

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The part of the text that it came from.
    pub text: String,
    /// Nothing when no food fits.
    pub food: Option<Food>,
    pub grams: f64,
    /// The amount was not said or not known for this food, so the person has to look at it.
    pub guessed: bool,
}

/// Grams, or millilitres taken as grams, for a unit of measure.
fn measure(word: &str) -> Option<f64> {
    Some(match word {
        "g" | "gram" | "gramme" | "ml" => 1.0,
        "kg" | "l" | "liter" | "litre" => 1000.0,
        "cl" => 10.0,
        "oz" | "ounce" => 28.35,
        "lb" | "pound" => 453.6,
        _ => return None,
    })
}

/// What a piece or a vessel holds when the food does not say so itself.
fn usual(word: &str) -> Option<f64> {
    Some(match word {
        "slice" => 35.0,
        "cup" | "mug" => 240.0,
        "glass" => 250.0,
        "bowl" => 300.0,
        "bottle" => 500.0,
        "can" => 330.0,
        "tbsp" | "tablespoon" => 15.0,
        "tsp" | "teaspoon" => 5.0,
        "handful" => 30.0,
        "piece" | "portion" | "serving" | "plate" => 150.0,
        _ => return None,
    })
}

fn count(word: &str) -> Option<f64> {
    let named = [
        ("a", 1.0),
        ("an", 1.0),
        ("one", 1.0),
        ("two", 2.0),
        ("three", 3.0),
        ("four", 4.0),
        ("five", 5.0),
        ("six", 6.0),
        ("half", 0.5),
        ("some", 1.0),
    ];
    if let Some(n) = named.iter().find(|n| n.0 == word) {
        return Some(n.1);
    }
    match word.split_once('/') {
        Some((a, b)) => Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?),
        None => word.replace(',', ".").parse().ok(),
    }
    .filter(|n: &f64| n.is_finite() && *n > 0.0)
}

/// Splits `200g` into the number and the unit.
fn apart(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let word = word.to_lowercase();
        let end = word.find(|c: char| c.is_alphabetic()).unwrap_or(word.len());
        if end > 0 && end < word.len() && word.starts_with(|c: char| c.is_ascii_digit()) {
            out.extend([word[..end].to_string(), word[end..].to_string()]);
        } else {
            out.push(word);
        }
    }
    out
}

/// One entry for each food in the text. Commas in numbers stay, the others part two foods.
pub fn understand(text: &str, own: &[Food]) -> Vec<Found> {
    let text = text.replace(" and ", "\n").replace(" with ", "\n").replace(" + ", "\n").replace(", ", "\n");
    let parts = text.split(['\n', ';']).map(|p| p.trim().trim_end_matches(['.', ','])).filter(|p| !p.is_empty());
    parts.map(|p| one(p, own)).collect()
}

fn one(text: &str, own: &[Food]) -> Found {
    let mut list = apart(text);
    let number = list.first().and_then(|w| count(w));
    if number.is_some() {
        list.remove(0);
        // `half a melon`
        if list.first().is_some_and(|w| w == "a" || w == "an") {
            list.remove(0);
        }
    }
    let n = number.unwrap_or(1.0);
    let unit = list.first().and_then(|w| words(w).into_iter().next()).unwrap_or_default();
    let (weight, vessel) = (measure(&unit).filter(|_| number.is_some()), usual(&unit));
    if list.len() > 1 && (weight.is_some() || vessel.is_some()) {
        list.remove(0);
    }
    if list.first().is_some_and(|w| w == "of") {
        list.remove(0);
    }
    let food = search(&list.join(" "), own, 1).first().map(|f| (*f).clone());
    let own_size = food.as_ref().and_then(|f| {
        let named = f.portions.iter().find(|p| !unit.is_empty() && words(&p.name).contains(&unit));
        // A medium one, when nothing else is said.
        let medium = f.portions.iter().find(|p| p.name.ends_with("medium")).or(f.portions.first());
        named.or(medium.filter(|_| vessel.is_none())).map(|p| p.grams)
    });
    let (grams, guessed) = match (weight, own_size, vessel) {
        (Some(w), ..) => (n * w, false),
        (_, Some(g), _) => (n * g, number.is_none()),
        (_, _, Some(g)) => (n * g, true),
        _ => (n * 100.0, true),
    };
    Found { text: text.into(), guessed: guessed || food.is_none(), food, grams: grams.clamp(0.1, 5000.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breakfast_in_one_line() {
        let all = understand("2 slices of white bread, a banana and 200ml whole milk.", &[]);
        let short: Vec<(&str, f64, bool)> =
            all.iter().map(|f| (f.food.as_ref().unwrap().name.as_str(), f.grams.round(), f.guessed)).collect();
        assert_eq!(short[2], ("Milk, whole", 200.0, false));
        assert_eq!((short[0].0, short[0].2, short[1].0), ("Bread, white", false, "Banana"));
        assert!((40.0..80.0).contains(&short[0].1) && (70.0..140.0).contains(&short[1].1), "{short:?}");
    }

    #[test]
    fn says_when_it_had_to_guess() {
        let f = &understand("a bowl of lentil soup", &[])[0];
        assert_eq!((f.grams, f.guessed), (300.0, true));
        let f = &understand("half a xyzzy", &[])[0];
        assert!(f.food.is_none() && f.guessed);
        let f = &understand("1,5 kg potato", &[])[0];
        assert_eq!((f.grams, f.guessed), (1500.0, false));
        assert!(understand(" , ", &[]).is_empty());
        let f = &understand("1/2 cup milk", &[])[0];
        assert!(f.food.as_ref().unwrap().name.starts_with("Milk") && (110.0..130.0).contains(&f.grams));
    }
}
