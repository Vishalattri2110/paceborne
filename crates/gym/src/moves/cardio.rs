// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

const RUN: Pose = Pose { back: [4.0; 2], arm: [216.0, 146.0], fore: [122.0, 56.0], ..STAND };
const KNEE_UP: Pose = Pose {
    thigh: [88.0, 180.0],
    shin: [182.0, 183.0],
    foot: [95.0, 108.0],
    arm: [146.0, 216.0],
    fore: [56.0, 122.0],
    ..RUN
};
const OTHER_UP: Pose = Pose { thigh: [180.0, 88.0], shin: [183.0, 182.0], foot: [108.0, 95.0], ..RUN };
const CROUCH: Pose = Pose {
    back: [65.0; 2],
    head: 60.0,
    arm: [130.0; 2],
    fore: [128.0; 2],
    thigh: [85.0; 2],
    shin: [215.0; 2],
    ..STAND
};
const JUMP: Pose = Pose { arm: [20.0; 2], fore: [10.0; 2], foot: [150.0; 2], lift: 0.14, ..STAND };
const FEET_OUT: Pose = Pose { foot: [110.0, 250.0], arm: [168.0, 192.0], fore: [172.0, 188.0], ..STAND };

const fn cardio(key: &'static str, name: &'static str, level: Level, jumps: bool, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Cardio,
        level,
        gear: None,
        count: Count::Seconds,
        sides: false,
        jumps,
        works: "Heart, legs",
        how: &[],
        moving,
    }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        how: &["Walk on the spot and swing your arms.", "Lift your knees a little higher with time."],
        ..cardio(
            "march",
            "Walk on the spot",
            Level::Easy,
            false,
            side(
                Hip,
                Prop::None,
                &[
                    (Pose { thigh: [130.0, 180.0], shin: [192.0, 182.0], foot: [105.0, 90.0], ..KNEE_UP }, 0.45, 0.05),
                    (Pose { thigh: [180.0, 130.0], shin: [182.0, 192.0], foot: [90.0, 105.0], ..OTHER_UP }, 0.45, 0.05),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Jump your feet apart and swing your arms up.",
            "Jump back together. Land softly with loose knees.",
            "No jumping today? Step to the side instead.",
        ],
        ..cardio(
            "jumping-jack",
            "Jumping jack",
            Level::Easy,
            true,
            front(
                Hip,
                Prop::None,
                &[
                    (
                        Pose {
                            thigh: [166.0, 194.0],
                            shin: [172.0, 188.0],
                            arm: [90.0, 270.0],
                            fore: [86.0, 274.0],
                            lift: 0.05,
                            ..FEET_OUT
                        },
                        0.25,
                        0.0,
                    ),
                    (
                        Pose {
                            thigh: [156.0, 204.0],
                            shin: [160.0, 200.0],
                            arm: [22.0, 338.0],
                            fore: [2.0, 358.0],
                            ..FEET_OUT
                        },
                        0.25,
                        0.05,
                    ),
                    (
                        Pose {
                            thigh: [166.0, 194.0],
                            shin: [172.0, 188.0],
                            arm: [90.0, 270.0],
                            fore: [86.0, 274.0],
                            lift: 0.05,
                            ..FEET_OUT
                        },
                        0.25,
                        0.0,
                    ),
                    (FEET_OUT, 0.25, 0.05),
                ],
            ),
        )
    },
    Exercise {
        how: &[
            "Run on the spot and bring your knees up to your hips.",
            "Stay on the front of your feet, and land quietly.",
            "Your arms run too.",
        ],
        ..cardio(
            "high-knees",
            "High knees",
            Level::Middle,
            true,
            side(Hip, Prop::None, &[(KNEE_UP, 0.3, 0.02), (OTHER_UP, 0.3, 0.02)]),
        )
    },
    Exercise {
        works: "Heart, belly, shoulders",
        how: &[
            "Start like for a push-up.",
            "Bring one knee under your chest, then the other, as if you ran.",
            "Your hips stay low, your hands stay under your shoulders.",
        ],
        ..cardio(
            "climber",
            "Run in the plank",
            Level::Middle,
            false,
            side(
                Hand,
                Prop::Mat,
                &[
                    (Pose { thigh: [125.0, 252.0], shin: [262.0, 252.0], foot: [205.0, 180.0], ..PLANK }, 0.4, 0.05),
                    (Pose { thigh: [252.0, 125.0], shin: [252.0, 262.0], foot: [180.0, 205.0], ..PLANK }, 0.4, 0.05),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, legs, arms",
        how: &[
            "Crouch down and put your hands on the ground.",
            "Jump or step back into the plank.",
            "Jump forward again, stand up and leap with your arms up.",
        ],
        ..cardio(
            "burpee",
            "Down, back and up",
            Level::Hard,
            true,
            side(
                Hand,
                Prop::None,
                &[
                    (Pose { shift: 0.0, ..CROUCH }, 0.7, 0.05),
                    (PLANK, 0.4, 0.2),
                    (CROUCH, 0.45, 0.05),
                    (Pose { shift: -0.26, ..JUMP }, 0.45, 0.0),
                    (Pose { shift: -0.3, ..STAND }, 0.35, 0.15),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, side of the hips, balance",
        how: &[
            "Leap to one side and land on that foot.",
            "The other leg swings behind you.",
            "Wait until you stand still, then leap to the other side.",
        ],
        ..cardio(
            "skater",
            "Side to side",
            Level::Middle,
            true,
            front(
                Hip,
                Prop::None,
                &[
                    (
                        Pose {
                            shift: 0.2,
                            back: [-6.0; 2],
                            thigh: [160.0, 196.0],
                            shin: [192.0, 150.0],
                            arm: [215.0, 240.0],
                            fore: [225.0, 200.0],
                            ..FEET_OUT
                        },
                        0.35,
                        0.35,
                    ),
                    (
                        Pose {
                            lift: 0.06,
                            thigh: [160.0, 200.0],
                            shin: [172.0, 188.0],
                            arm: [150.0, 210.0],
                            ..FEET_OUT
                        },
                        0.25,
                        0.0,
                    ),
                    (
                        Pose {
                            shift: -0.2,
                            back: [6.0; 2],
                            thigh: [164.0, 200.0],
                            shin: [210.0, 168.0],
                            arm: [120.0, 145.0],
                            fore: [160.0, 135.0],
                            ..FEET_OUT
                        },
                        0.35,
                        0.35,
                    ),
                    (
                        Pose {
                            lift: 0.06,
                            thigh: [160.0, 200.0],
                            shin: [172.0, 188.0],
                            arm: [150.0, 210.0],
                            ..FEET_OUT
                        },
                        0.25,
                        0.0,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, thighs, bottom",
        how: &[
            "Go down into a half squat.",
            "Jump up and stretch your whole body.",
            "Land softly, and go straight into the next one.",
        ],
        ..cardio(
            "squat-jump",
            "Squat jump",
            Level::Hard,
            true,
            side(
                Ankle,
                Prop::None,
                &[
                    (
                        Pose {
                            back: [38.0; 2],
                            head: 25.0,
                            arm: [215.0; 2],
                            fore: [200.0; 2],
                            thigh: [110.0; 2],
                            shin: [207.0; 2],
                            ..STAND
                        },
                        0.6,
                        0.1,
                    ),
                    (JUMP, 0.45, 0.0),
                    (
                        Pose { arm: [120.0; 2], fore: [90.0; 2], thigh: [165.0; 2], shin: [192.0; 2], ..STAND },
                        0.3,
                        0.05,
                    ),
                ],
            ),
        )
    },
];
