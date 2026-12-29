// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

/// One foot flat in front, the other knee on the ground.
const KNEEL: Pose = Pose {
    thigh: [95.0, 180.0],
    shin: [180.0, 270.0],
    foot: [90.0, 262.0],
    arm: [150.0, 150.0],
    fore: [110.0, 110.0],
    ..STAND
};

const fn mobility(key: &'static str, name: &'static str, count: Count, sides: bool, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Mobility,
        level: Level::Easy,
        gear: None,
        count,
        sides,
        jumps: false,
        works: "",
        how: &[],
        moving,
    }
}

const fn turn(angle: f32) -> Pose {
    Pose { arm: [angle; 2], fore: [angle; 2], ..STAND }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        works: "Hips, back of the thighs",
        how: &[
            "Hold on to something and stand on one leg.",
            "Swing the other leg forward and back, loose like a bell.",
            "Let it swing a little further each time. Never force it.",
        ],
        ..mobility(
            "leg-swing",
            "Leg swing",
            Count::Reps,
            true,
            side(
                FarAnkle,
                Prop::None,
                &[
                    (
                        Pose {
                            thigh: [122.0, 180.0],
                            shin: [126.0, 180.0],
                            foot: [40.0, 90.0],
                            arm: [210.0, 100.0],
                            fore: [200.0, 95.0],
                            ..STAND
                        },
                        0.8,
                        0.0,
                    ),
                    (
                        Pose {
                            back: [6.0; 2],
                            thigh: [208.0, 180.0],
                            shin: [226.0, 180.0],
                            foot: [150.0, 90.0],
                            arm: [170.0, 100.0],
                            fore: [165.0, 95.0],
                            ..STAND
                        },
                        0.8,
                        0.0,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Shoulders, chest",
        how: &[
            "Stand tall and let your arms hang.",
            "Draw big circles, forward and up, then back and down.",
            "Change the direction half way.",
        ],
        ..mobility(
            "arm-circle",
            "Arm circles",
            Count::Seconds,
            false,
            side(
                Ankle,
                Prop::None,
                &[
                    (turn(180.0), 0.0, 0.0),
                    (turn(90.0), 0.6, 0.0),
                    (turn(0.0), 0.6, 0.0),
                    (turn(-90.0), 0.6, 0.0),
                    (turn(-180.0), 0.6, 0.0),
                ],
            ),
        )
    },
    Exercise {
        works: "Ankles, calves",
        how: &[
            "Kneel with one foot flat in front of you.",
            "Push that knee forward over your toes. The heel stays down.",
            "Come back and do it again.",
        ],
        ..mobility(
            "ankle-rock",
            "Knee over the toes",
            Count::Reps,
            true,
            side(
                Ankle,
                Prop::Mat,
                &[(Pose { thigh: [98.0, 192.0], shin: [207.0, 272.0], ..KNEEL }, 1.2, 0.6), (KNEEL, 1.0, 0.2)],
            ),
        )
    },
    Exercise {
        works: "Calves",
        how: &[
            "Hands on a wall, one foot far behind you.",
            "Press the back heel to the ground and lean forward.",
            "It may pull, it must not hurt. Keep breathing.",
        ],
        ..mobility(
            "calf-stretch",
            "Calf stretch",
            Count::Seconds,
            true,
            side(
                FarAnkle,
                Prop::WallAhead,
                &[
                    (
                        Pose {
                            back: [20.0; 2],
                            head: 15.0,
                            arm: [100.0; 2],
                            fore: [85.0; 2],
                            thigh: [146.0, 212.0],
                            shin: [200.0, 212.0],
                            ..STAND
                        },
                        1.5,
                        2.0,
                    ),
                    (
                        Pose {
                            back: [16.0; 2],
                            head: 12.0,
                            arm: [105.0; 2],
                            fore: [82.0; 2],
                            thigh: [148.0, 210.0],
                            shin: [197.0, 210.0],
                            ..STAND
                        },
                        1.5,
                        0.5,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Front of the thighs",
        how: &[
            "Stand on one leg, a hand on the wall.",
            "Take the other foot and bring the heel to your bottom.",
            "Keep both knees side by side and push your hips forward.",
        ],
        ..mobility(
            "thigh-stretch",
            "Front of the thigh",
            Count::Seconds,
            true,
            side(
                FarAnkle,
                Prop::None,
                &[
                    (
                        Pose {
                            thigh: [194.0, 180.0],
                            shin: [340.0, 180.0],
                            foot: [292.0, 90.0],
                            arm: [206.0, 100.0],
                            fore: [203.0, 88.0],
                            ..STAND
                        },
                        1.5,
                        2.0,
                    ),
                    (
                        Pose {
                            thigh: [191.0, 180.0],
                            shin: [338.0, 180.0],
                            foot: [292.0, 90.0],
                            arm: [205.0, 100.0],
                            fore: [202.0, 88.0],
                            ..STAND
                        },
                        1.5,
                        0.5,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Back of the thighs",
        how: &[
            "Put one heel in front of you, that leg long, toes up.",
            "Bend the other knee and lean forward with a long back.",
            "Stop where it pulls, and stay there.",
        ],
        ..mobility(
            "hamstring-stretch",
            "Back of the thigh",
            Count::Seconds,
            true,
            side(
                FarAnkle,
                Prop::None,
                &[
                    (
                        Pose {
                            back: [48.0; 2],
                            head: 42.0,
                            thigh: [140.0, 146.0],
                            shin: [140.0, 214.0],
                            foot: [45.0, 90.0],
                            arm: [160.0; 2],
                            fore: [142.0; 2],
                            ..STAND
                        },
                        1.5,
                        2.0,
                    ),
                    (
                        Pose {
                            back: [40.0; 2],
                            head: 36.0,
                            thigh: [142.0, 148.0],
                            shin: [142.0, 212.0],
                            foot: [47.0, 90.0],
                            arm: [162.0; 2],
                            fore: [142.0; 2],
                            ..STAND
                        },
                        1.5,
                        0.5,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Front of the hips, thighs",
        how: &[
            "Kneel with one foot in front of you.",
            "Tighten your bottom and move your hips forward.",
            "Stay tall. You feel it at the front of the back leg.",
        ],
        ..mobility(
            "hip-stretch",
            "Front of the hip",
            Count::Seconds,
            true,
            side(
                Ankle,
                Prop::Mat,
                &[
                    (Pose { thigh: [88.0, 211.0], shin: [200.0, 270.0], ..KNEEL }, 1.8, 2.0),
                    (Pose { thigh: [92.0, 198.0], shin: [191.0, 270.0], ..KNEEL }, 1.5, 0.3),
                ],
            ),
        )
    },
    Exercise {
        works: "Side of the belly, back",
        how: &[
            "Stand with your feet apart and stretch your arms up.",
            "Make yourself long, then lean to one side like a tree in the wind.",
            "Come back through the middle.",
        ],
        ..mobility(
            "side-bend",
            "Side bend",
            Count::Reps,
            false,
            front(
                Hip,
                Prop::None,
                &[
                    (Pose { back: [10.0, 30.0], head: 34.0, arm: [44.0, 28.0], fore: [40.0, 38.0], ..WIDE }, 1.3, 0.6),
                    (WIDE, 1.1, 0.1),
                    (
                        Pose { back: [-10.0, -30.0], head: -34.0, arm: [-28.0, -44.0], fore: [-38.0, -40.0], ..WIDE },
                        1.3,
                        0.6,
                    ),
                    (WIDE, 1.1, 0.1),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, neck",
        how: &[
            "Hands under your shoulders, knees under your hips.",
            "Breathe out and make your back round like a frightened cat.",
            "Breathe in, let the belly sink and look forward.",
        ],
        ..mobility(
            "cat-cow",
            "Round back, long back",
            Count::Reps,
            false,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [44.0, 104.0], head: 140.0, ..FOURS }, 1.8, 0.4),
                    (Pose { back: [100.0, 50.0], head: 40.0, ..FOURS }, 1.8, 0.4),
                ],
            ),
        )
    },
];

const WIDE: Pose = Pose {
    arm: [8.0, -8.0],
    fore: [-2.0, 2.0],
    thigh: [168.0, 192.0],
    shin: [168.0, 192.0],
    foot: [105.0, 255.0],
    ..STAND
};
