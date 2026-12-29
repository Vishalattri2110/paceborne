// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

const LEAN: Pose = Pose {
    back: [55.0; 2],
    head: 55.0,
    arm: [180.0; 2],
    fore: [178.0; 2],
    thigh: [158.0; 2],
    shin: [188.0; 2],
    ..STAND
};
const KNEES: Pose =
    Pose { back: [53.0; 2], head: 60.0, thigh: [233.0; 2], shin: [325.0; 2], foot: [290.0; 2], ..PLANK };
const WALL: Pose =
    Pose { back: [12.0; 2], head: 12.0, arm: [98.0; 2], fore: [97.0; 2], thigh: [192.0; 2], shin: [192.0; 2], ..STAND };

const fn upper(key: &'static str, name: &'static str, level: Level, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Upper,
        level,
        gear: None,
        count: Count::Reps,
        sides: false,
        jumps: false,
        works: "Chest, arms, shoulders",
        how: &[],
        moving,
    }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        how: &[
            "Stand an arm's length from a wall and put your hands on it.",
            "Bend your arms until your nose is close to the wall.",
            "Your body stays one straight board. Push back.",
        ],
        ..upper(
            "wall-push-up",
            "Push-up at the wall",
            Level::Easy,
            side(
                Ankle,
                Prop::WallAhead,
                &[
                    (
                        Pose {
                            back: [22.0; 2],
                            head: 18.0,
                            arm: [150.0; 2],
                            fore: [45.0; 2],
                            thigh: [202.0; 2],
                            shin: [202.0; 2],
                            ..WALL
                        },
                        1.5,
                        0.2,
                    ),
                    (WALL, 1.0, 0.2),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Hands under your shoulders, knees on the ground.",
            "From the knees to the head you are one line.",
            "Go down until your chest nearly touches the ground, and push up.",
        ],
        ..upper(
            "knee-push-up",
            "Push-up on the knees",
            Level::Easy,
            side(
                Hand,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [75.0; 2],
                            head: 75.0,
                            arm: [275.0; 2],
                            fore: [160.0; 2],
                            thigh: [255.0; 2],
                            shin: [328.0; 2],
                            ..KNEES
                        },
                        1.5,
                        0.2,
                    ),
                    (KNEES, 1.0, 0.2),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Hands a little wider than your shoulders, feet together.",
            "Tighten your belly and your bottom. Nothing sags.",
            "Lower your chest to the ground, elbows half way to your sides.",
            "Push the ground away and breathe out.",
        ],
        ..upper(
            "push-up",
            "Push-up",
            Level::Middle,
            side(
                Hand,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [87.0; 2],
                            head: 85.0,
                            arm: [280.0; 2],
                            fore: [150.0; 2],
                            thigh: [267.0; 2],
                            shin: [267.0; 2],
                            ..PLANK
                        },
                        1.5,
                        0.2,
                    ),
                    (PLANK, 1.0, 0.2),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Chair),
        works: "Back of the arms, chest, shoulders",
        how: &[
            "Hold the edge of a chair that does not slip, legs in front of you.",
            "Bend your arms and let your bottom sink close to the chair.",
            "Stop before your shoulders hurt, and push up.",
        ],
        ..upper(
            "dip",
            "Chair dip",
            Level::Middle,
            side(
                Hand,
                Prop::Bench,
                &[
                    (
                        Pose {
                            arm: [265.0; 2],
                            fore: [175.0; 2],
                            thigh: [70.0; 2],
                            shin: [145.0; 2],
                            foot: [70.0; 2],
                            ..STAND
                        },
                        1.6,
                        0.2,
                    ),
                    (
                        Pose {
                            arm: [195.0; 2],
                            fore: [190.0; 2],
                            thigh: [118.0; 2],
                            shin: [134.0; 2],
                            foot: [62.0; 2],
                            ..STAND
                        },
                        1.1,
                        0.2,
                    ),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Dumbbells),
        works: "Back, front of the arms",
        how: &[
            "Lean forward with a long back, the weights hang down.",
            "Pull your elbows past your ribs.",
            "Lower the weights slowly. Your back does not move.",
        ],
        ..upper(
            "row",
            "Bent row",
            Level::Middle,
            side(
                Ankle,
                Prop::Dumbbells,
                &[(Pose { arm: [252.0; 2], fore: [174.0; 2], ..LEAN }, 1.0, 0.4), (LEAN, 1.5, 0.2)],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Band),
        works: "Back, front of the arms, back of the shoulders",
        how: &[
            "Fix the band at chest height so that it cannot come loose.",
            "Stand tall, arms long in front of you.",
            "Pull your hands to your ribs and your shoulder blades together.",
        ],
        ..upper(
            "band-row",
            "Row with a band",
            Level::Easy,
            side(
                Ankle,
                Prop::Band,
                &[
                    (Pose { back: [356.0; 2], arm: [222.0; 2], fore: [98.0; 2], head: 360.0, ..STAND }, 1.0, 0.5),
                    (Pose { back: [362.0; 2], arm: [96.0; 2], fore: [94.0; 2], head: 360.0, ..STAND }, 1.5, 0.2),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Dumbbells),
        works: "Shoulders, back of the arms",
        how: &[
            "Hold the weights next to your shoulders.",
            "Press them up until your arms are long.",
            "Your ribs stay down, your back does not bend.",
        ],
        ..upper(
            "press",
            "Overhead press",
            Level::Middle,
            side(
                Ankle,
                Prop::Dumbbells,
                &[
                    (Pose { arm: [8.0; 2], fore: [0.0; 2], ..STAND }, 1.1, 0.3),
                    (Pose { arm: [150.0; 2], fore: [5.0; 2], ..STAND }, 1.5, 0.2),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Dumbbells),
        works: "Front of the arms",
        how: &[
            "Stand tall, the weights beside your legs.",
            "Bend your arms. The elbows stay where they are.",
            "Let the weights down slowly.",
        ],
        ..upper(
            "curl",
            "Arm curl",
            Level::Easy,
            side(
                Ankle,
                Prop::Dumbbells,
                &[
                    (Pose { arm: [176.0; 2], fore: [35.0; 2], ..STAND }, 1.1, 0.3),
                    (Pose { arm: [182.0; 2], fore: [174.0; 2], ..STAND }, 1.7, 0.1),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Bar),
        works: "Back, front of the arms",
        how: &[
            "Hang from the bar, hands as wide as your shoulders.",
            "Pull your elbows down until your chin is above the bar.",
            "Come down slowly until your arms are long.",
            "If that is too hard yet, jump up and only come down slowly.",
        ],
        ..upper(
            "pull-up",
            "Pull-up",
            Level::Hard,
            side(
                Bar,
                Prop::Bar,
                &[
                    (
                        Pose {
                            back: [352.0; 2],
                            head: 356.0,
                            arm: [140.0; 2],
                            fore: [2.0; 2],
                            thigh: [170.0; 2],
                            shin: [215.0; 2],
                            foot: [160.0; 2],
                            ..STAND
                        },
                        1.4,
                        0.3,
                    ),
                    (
                        Pose {
                            back: [360.0; 2],
                            head: 362.0,
                            arm: [6.0; 2],
                            fore: [0.0; 2],
                            thigh: [180.0; 2],
                            shin: [205.0; 2],
                            foot: [155.0; 2],
                            ..STAND
                        },
                        2.0,
                        0.4,
                    ),
                ],
            ),
        )
    },
];
