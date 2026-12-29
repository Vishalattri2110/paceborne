// SPDX-License-Identifier: Apache-2.0
//! Workouts to start with. Each one can be copied into the builder and changed.

use crate::workout::{Amount, Block, Step, Workout};

fn r(key: &str, n: u32) -> Step {
    Step::new(key, Amount::Reps(n))
}

fn s(key: &str, n: u32) -> Step {
    Step::new(key, Amount::Seconds(n))
}

pub(crate) fn warm() -> Block {
    Block::new("Warm up", 1, 0, 20, vec![s("march", 60), s("arm-circle", 20), r("leg-swing", 8), r("side-bend", 3)])
}

pub(crate) fn cool() -> Block {
    let steps = vec![s("calf-stretch", 25), s("thigh-stretch", 25), s("hamstring-stretch", 25), s("child", 40)];
    Block::new("Cool down", 1, 5, 0, steps)
}

pub fn all() -> Vec<Workout> {
    let w = Workout::new;
    let main = |rounds, rest, round_rest, steps| Block::new("Main part", rounds, rest, round_rest, steps);
    vec![
        w(
            "first-steps",
            "First strength",
            "All of the body, slowly, without any gear but a chair.",
            vec![
                warm(),
                main(
                    2,
                    20,
                    60,
                    vec![
                        r("chair-squat", 8),
                        r("wall-push-up", 8),
                        r("bridge", 8),
                        r("bird-dog", 4),
                        r("calf-raise", 10),
                    ],
                ),
                cool(),
            ],
        ),
        w(
            "whole-body",
            "Whole body",
            "The big moves without gear.",
            vec![
                warm(),
                main(
                    3,
                    25,
                    75,
                    vec![r("squat", 10), r("push-up", 8), r("split-squat", 8), r("back-raise", 8), s("plank", 30)],
                ),
                cool(),
            ],
        ),
        w(
            "weights",
            "Whole body with dumbbells",
            "Choose weights with which two more would be possible at the end.",
            vec![
                warm(),
                main(
                    3,
                    45,
                    90,
                    vec![r("weight-squat", 10), r("row", 10), r("press", 10), r("deadlift", 10), r("curl", 10)],
                ),
                cool(),
            ],
        ),
        w(
            "runner-legs",
            "Legs for runners",
            "One leg at a time, since running is just that.",
            vec![
                warm(),
                main(
                    3,
                    25,
                    60,
                    vec![
                        r("split-squat", 8),
                        r("one-leg-bridge", 8),
                        r("calf-raise", 15),
                        r("side-leg-raise", 10),
                        r("one-leg-hinge", 6),
                    ],
                ),
                cool(),
            ],
        ),
        w(
            "upper-body",
            "Arms, chest and back",
            "Needs a chair and a band.",
            vec![
                warm(),
                main(3, 30, 75, vec![r("push-up", 8), r("band-row", 12), r("dip", 8), r("back-raise", 10)]),
                cool(),
            ],
        ),
        w(
            "core",
            "Firm middle",
            "Belly, back and sides on a mat.",
            vec![main(
                3,
                12,
                40,
                vec![r("dead-bug", 6), s("side-plank", 20), r("crunch", 12), r("bird-dog", 4), s("plank", 30)],
            )],
        ),
        w(
            "quick-hot",
            "Short and hard",
            "Twenty seconds fast, ten seconds rest. Only when you are healthy and rested.",
            vec![
                warm(),
                main(4, 10, 40, vec![s("jumping-jack", 20), s("climber", 20), s("high-knees", 20), s("skater", 20)]),
                cool(),
            ],
        ),
        w(
            "quiet-hot",
            "Hard but quiet",
            "No jumping, for a home with neighbours below.",
            vec![
                warm(),
                main(4, 15, 45, vec![s("climber", 30), r("squat", 15), s("march", 30), r("bridge", 12)]),
                cool(),
            ],
        ),
        w(
            "very-hard",
            "All out",
            "Leaps, weights of your own body and little rest. For days when you slept well.",
            vec![
                warm(),
                main(5, 15, 60, vec![s("burpee", 30), s("squat-jump", 25), r("push-up", 12), s("climber", 30)]),
                cool(),
            ],
        ),
        w(
            "boxing",
            "Boxing without a partner",
            "Punches into the air, in rounds with a rest. Your hands need nothing.",
            vec![
                warm(),
                main(
                    4,
                    10,
                    45,
                    vec![s("straight-punch", 30), s("duck-punch", 30), s("knee-strike", 20), s("high-knees", 20)],
                ),
                cool(),
            ],
        ),
        w(
            "dance",
            "Dance in the kitchen",
            "Easy steps without leaps. Put on three songs that you like.",
            vec![
                Block::new("Find the beat", 1, 0, 10, vec![s("march", 40), s("hip-sway", 40)]),
                main(3, 5, 25, vec![s("step-touch", 45), s("soft-kick", 40), s("hip-sway", 40), s("march", 30)]),
                Block::new("Cool down", 1, 5, 0, vec![s("calf-stretch", 25), r("side-bend", 4)]),
            ],
        ),
        w(
            "pilates",
            "Long and strong",
            "Slow floor work in the style of Pilates, for belly and back.",
            vec![
                Block::new("Loosen", 1, 5, 15, vec![r("cat-cow", 5), r("reach-long", 5)]),
                main(
                    2,
                    15,
                    40,
                    vec![
                        s("arm-pump", 40),
                        r("roll-up", 6),
                        r("leg-circle", 8),
                        s("dry-swim", 30),
                        r("bridge", 10),
                        s("side-plank", 20),
                    ],
                ),
                Block::new("Cool down", 1, 5, 0, vec![s("child", 45)]),
            ],
        ),
        w(
            "before-run",
            "Wake the legs",
            "A few minutes before a run.",
            vec![Block::new(
                "Loosen",
                1,
                0,
                0,
                vec![s("march", 45), r("leg-swing", 10), r("ankle-rock", 6), r("squat", 6), s("high-knees", 20)],
            )],
        ),
        w(
            "after-run",
            "After the run",
            "Long and quiet stretches while you are still warm.",
            vec![Block::new(
                "Stretch",
                1,
                5,
                0,
                vec![
                    s("calf-stretch", 40),
                    s("thigh-stretch", 40),
                    s("hamstring-stretch", 40),
                    s("hip-stretch", 40),
                    s("child", 45),
                ],
            )],
        ),
        w(
            "desk-back",
            "For a day of sitting",
            "Hips, back and shoulders.",
            vec![Block::new(
                "Loosen",
                2,
                5,
                15,
                vec![r("cat-cow", 5), s("hip-stretch", 25), r("side-bend", 3), s("arm-circle", 20), r("bridge", 6)],
            )],
        ),
        w(
            "morning-flow",
            "Morning flow",
            "Yoga that begins softly and ends standing.",
            vec![Block::new(
                "Flow",
                2,
                4,
                10,
                vec![
                    r("cat-cow", 5),
                    s("dog", 30),
                    s("forward-fold", 20),
                    s("chair", 20),
                    s("warrior-one", 20),
                    s("warrior-two", 20),
                    s("mountain", 25),
                ],
            )],
        ),
        w(
            "evening-flow",
            "Evening flow",
            "Yoga close to the ground, for the end of the day.",
            vec![Block::new(
                "Flow",
                1,
                6,
                0,
                vec![
                    r("cat-cow", 6),
                    s("child", 60),
                    s("cobra", 30),
                    s("hip-stretch", 40),
                    s("seated-fold", 60),
                    s("rest", 180),
                ],
            )],
        ),
        w(
            "balance-flow",
            "Steady on one leg",
            "Yoga for balance and strong legs.",
            vec![Block::new(
                "Flow",
                2,
                6,
                20,
                vec![
                    s("mountain", 20),
                    s("tree", 30),
                    s("warrior-two", 25),
                    s("triangle", 25),
                    s("boat", 20),
                    s("dog", 30),
                ],
            )],
        ),
    ]
}

pub fn find(id: &str) -> Option<Workout> {
    all().into_iter().find(|w| w.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Group;
    use std::collections::BTreeSet;

    #[test]
    fn all_can_be_started() {
        let list = all();
        for w in &list {
            assert_eq!(w.problems(), Vec::<String>::new(), "{}", w.id);
            assert!((3..=50).contains(&w.minutes()), "{} {}", w.id, w.minutes());
        }
        assert_eq!(list.iter().map(|w| &w.id).collect::<BTreeSet<_>>().len(), list.len());
        let quiet = find("quiet-hot").unwrap();
        assert!(!quiet.has_jumps() && find("quick-hot").unwrap().has_jumps());
        assert!(find("morning-flow").unwrap().groups().contains(&Group::Yoga));
        let first = find("first-steps").unwrap();
        assert!(first.aims().contains(&Group::Legs) && first.aims().len() < first.groups().len());
        assert_eq!(find("core").unwrap().minutes(), 12);
    }
}
