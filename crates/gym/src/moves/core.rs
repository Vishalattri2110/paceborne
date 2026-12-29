// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

const LOW_PLANK: Pose =
    Pose { back: [84.0; 2], head: 86.0, fore: [92.0; 2], thigh: [264.0; 2], shin: [264.0; 2], ..PLANK };
const SIT: Pose = Pose { arm: [60.0; 2], fore: [-50.0; 2], thigh: [30.0; 2], shin: [154.0; 2], foot: [90.0; 2], ..LIE };
const BUG: Pose = Pose { arm: [2.0; 2], fore: [0.0; 2], thigh: [0.0; 2], shin: [92.0; 2], foot: [10.0; 2], ..LIE };
const FLAT: Pose = Pose {
    back: [90.0; 2],
    head: 88.0,
    arm: [88.0; 2],
    fore: [90.0; 2],
    thigh: [270.0; 2],
    shin: [270.0; 2],
    foot: [268.0; 2],
    ..STAND
};

const fn core(key: &'static str, name: &'static str, level: Level, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Core,
        level,
        gear: None,
        count: Count::Reps,
        sides: false,
        jumps: false,
        works: "Belly",
        how: &[],
        moving,
    }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        count: Count::Seconds,
        works: "Belly, back, shoulders",
        how: &[
            "Elbows under your shoulders, toes on the ground.",
            "Tighten your belly and your bottom. You are a board.",
            "Look at the ground and keep breathing.",
        ],
        ..core(
            "plank",
            "Plank",
            Level::Middle,
            side(
                Hand,
                Prop::Mat,
                &[(LOW_PLANK, 1.2, 1.2), (Pose { back: [82.5; 2], thigh: [265.0; 2], ..LOW_PLANK }, 1.2, 0.6)],
            ),
        )
    },
    Exercise {
        count: Count::Seconds,
        sides: true,
        works: "Side of the belly, shoulders, hips",
        how: &[
            "Lie on your side, the elbow under your shoulder.",
            "Lift your hips until you are one line.",
            "Too hard? Put your lower knee on the ground.",
        ],
        ..core(
            "side-plank",
            "Side plank",
            Level::Middle,
            front(
                Hand,
                Prop::Mat,
                &[
                    (
                        Pose {
                            arm: [180.0, 0.0],
                            fore: [95.0, 0.0],
                            foot: [215.0, 215.0],
                            back: [80.0; 2],
                            thigh: [260.0; 2],
                            shin: [260.0; 2],
                            ..LOW_PLANK
                        },
                        1.2,
                        1.5,
                    ),
                    (
                        Pose {
                            arm: [180.0, 4.0],
                            fore: [95.0, 2.0],
                            foot: [215.0, 215.0],
                            back: [82.0; 2],
                            thigh: [259.0; 2],
                            shin: [259.0; 2],
                            ..LOW_PLANK
                        },
                        1.2,
                        0.8,
                    ),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Lie on your back, feet on the ground, arms crossed on your chest.",
            "Roll up slowly until you sit.",
            "Roll down again, one part of the back after the other. No swinging.",
        ],
        ..core(
            "sit-up",
            "Sit-up",
            Level::Middle,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [342.0, 356.0], head: 366.0, arm: [148.0; 2], fore: [38.0; 2], ..SIT }, 1.4, 0.2),
                    (SIT, 1.6, 0.2),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Lie on your back, feet on the ground.",
            "Lift your head and shoulders a hand's width.",
            "Look up between your knees, not at your belly. Come down slowly.",
        ],
        ..core(
            "crunch",
            "Crunch",
            Level::Easy,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [272.0, 300.0], head: 312.0, arm: [80.0; 2], fore: [-28.0; 2], ..SIT }, 1.0, 0.4),
                    (SIT, 1.2, 0.2),
                ],
            ),
        )
    },
    Exercise {
        works: "Belly, back",
        how: &[
            "Lie on your back, arms up, knees above your hips.",
            "Stretch one arm behind you and the other leg away from you.",
            "Your lower back stays on the ground. Come back and change sides.",
        ],
        ..core(
            "dead-bug",
            "Beetle on its back",
            Level::Easy,
            side(
                Hip,
                Prop::Mat,
                &[
                    (
                        Pose { arm: [-78.0, 2.0], fore: [-80.0, 0.0], thigh: [0.0, 76.0], shin: [92.0, 80.0], ..BUG },
                        1.4,
                        0.5,
                    ),
                    (BUG, 1.1, 0.1),
                    (
                        Pose { arm: [2.0, -78.0], fore: [0.0, -80.0], thigh: [76.0, 0.0], shin: [80.0, 92.0], ..BUG },
                        1.4,
                        0.5,
                    ),
                    (BUG, 1.1, 0.1),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, bottom, belly",
        how: &[
            "Hands under your shoulders, knees under your hips.",
            "Stretch one arm forward and the other leg back.",
            "Hold still for a breath, as if a cup stood on your back.",
        ],
        ..core(
            "bird-dog",
            "Arm and leg long",
            Level::Easy,
            side(
                Hip,
                Prop::Mat,
                &[
                    (
                        Pose {
                            arm: [180.0, 76.0],
                            fore: [180.0, 76.0],
                            thigh: [264.0, 180.0],
                            shin: [264.0, 270.0],
                            foot: [190.0, 262.0],
                            ..FOURS
                        },
                        1.4,
                        1.0,
                    ),
                    (FOURS, 1.1, 0.1),
                    (
                        Pose {
                            arm: [76.0, 180.0],
                            fore: [76.0, 180.0],
                            thigh: [180.0, 264.0],
                            shin: [270.0, 264.0],
                            foot: [262.0, 190.0],
                            ..FOURS
                        },
                        1.4,
                        1.0,
                    ),
                    (FOURS, 1.1, 0.1),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Lie on your back, both legs up.",
            "Lower them only as far as your lower back stays on the ground.",
            "Bring them up again. Bent knees make it easier.",
        ],
        ..core(
            "leg-lower",
            "Lower the legs",
            Level::Hard,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { thigh: [72.0; 2], shin: [75.0; 2], foot: [5.0; 2], ..LIE }, 2.0, 0.2),
                    (Pose { thigh: [8.0; 2], shin: [12.0; 2], foot: [-58.0; 2], ..LIE }, 1.4, 0.2),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, bottom",
        how: &[
            "Lie on your belly, arms stretched forward.",
            "Lift arms, chest and legs a little at the same time.",
            "Look at the ground, so that your neck stays long.",
        ],
        ..core(
            "back-raise",
            "Flying on the belly",
            Level::Easy,
            side(
                Hip,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [82.0, 68.0],
                            head: 68.0,
                            arm: [70.0; 2],
                            fore: [70.0; 2],
                            thigh: [282.0; 2],
                            shin: [285.0; 2],
                            foot: [284.0; 2],
                            ..FLAT
                        },
                        1.1,
                        0.8,
                    ),
                    (FLAT, 1.3, 0.3),
                ],
            ),
        )
    },
];
