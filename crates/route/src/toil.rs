// SPDX-License-Identifier: Apache-2.0
//! How hard a walk is, from its length and climb.
//!
//! The square root of twice the climb in feet times the miles, with the five levels of the United
//! States National Park Service, Shenandoah National Park, "How to Determine Hiking Difficulty".
//! It knows nothing of the ground, of the weather or of the walker.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Toil {
    Easy,
    Moderate,
    Demanding,
    Hard,
    VeryHard,
}

impl Toil {
    pub fn of(meters: f64, up: f64) -> Toil {
        let value = (up.max(0.0) / 0.3048 * 2.0 * meters.max(0.0) / 1609.344).sqrt();
        match value {
            v if v < 50.0 => Toil::Easy,
            v if v < 100.0 => Toil::Moderate,
            v if v < 150.0 => Toil::Demanding,
            v if v < 200.0 => Toil::Hard,
            _ => Toil::VeryHard,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Toil::Easy => "Easy",
            Toil::Moderate => "Moderate",
            Toil::Demanding => "Demanding",
            Toil::Hard => "Hard",
            Toil::VeryHard => "Very hard",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_steep_walks_are_harder() {
        // 1000 feet and 4 miles give the root of 8000, about 89.
        assert_eq!(Toil::of(4.0 * 1609.344, 304.8), Toil::Moderate);
        assert_eq!(Toil::of(5000.0, 10.0), Toil::Easy);
        assert_eq!(Toil::of(20_000.0, 1200.0), Toil::VeryHard);
        assert!(Toil::of(12_000.0, 400.0) < Toil::of(12_000.0, 900.0));
    }
}
