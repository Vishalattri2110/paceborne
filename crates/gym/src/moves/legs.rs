// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

const LOW: Pose =
    Pose { back: [38.0; 2], head: 20.0, arm: [90.0; 2], fore: [86.0; 2], thigh: [97.0; 2], shin: [205.0; 2], ..STAND };
const SPLIT: Pose = Pose {
    thigh: [160.0, 192.0],
    shin: [180.0, 217.0],
    foot: [90.0, 130.0],
    arm: [150.0; 2],
    fore: [70.0; 2],
    ..STAND
};
const BEND: Pose = Pose { back: [72.0; 2], head: 65.0, thigh: [155.0; 2], shin: [186.0; 2], fore: [178.0; 2], ..STAND };
const BRIDGE: Pose = Pose { thigh: [30.0; 2], shin: [154.0; 2], foot: [90.0; 2], ..LIE };
const BRIDGE_UP: Pose = Pose {
    back: [240.0; 2],
    head: 275.0,
    arm: [104.0; 2],
    fore: [100.0; 2],
    thigh: [68.0; 2],
    shin: [172.0; 2],
    ..BRIDGE
};

const fn legs(key: &'static str, name: &'static str, level: Level, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Legs,
        level,
        gear: None,
        count: Count::Reps,
        sides: false,
        jumps: false,
        works: "Thighs, bottom",
        how: &[],
        moving,
    }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        gear: Some(Gear::Chair),
        how: &[
            "Stand in front of a chair, feet as wide as your hips.",
            "Move your hips back and sit down slowly.",
            "Lean forward a little and stand up without swinging.",
        ],
        ..legs(
            "chair-squat",
            "Stand up, sit down",
            Level::Easy,
            side(
                Ankle,
                Prop::Chair,
                &[(Pose { thigh: [92.0; 2], shin: [190.0; 2], back: [22.0; 2], ..LOW }, 1.8, 0.4), (STAND, 1.3, 0.4)],
            ),
        )
    },
    Exercise {
        how: &[
            "Feet a little wider than your hips, toes slightly out.",
            "Move your hips back and down, as if there were a chair.",
            "Your heels stay on the ground, and your knees point where your toes point.",
            "Push the ground away and stand tall.",
        ],
        ..legs("squat", "Squat", Level::Middle, side(Ankle, Prop::None, &[(LOW, 1.6, 0.2), (STAND, 1.1, 0.2)]))
    },
    Exercise {
        gear: Some(Gear::Dumbbells),
        how: &[
            "Hold the weight close to your chest.",
            "Go down as far as your back stays long.",
            "Breathe out while you stand up.",
        ],
        ..legs(
            "weight-squat",
            "Squat with weight",
            Level::Hard,
            side(
                Ankle,
                Prop::Dumbbells,
                &[
                    (Pose { back: [30.0; 2], arm: [165.0; 2], fore: [35.0; 2], ..LOW }, 2.0, 0.3),
                    (Pose { arm: [165.0; 2], fore: [20.0; 2], ..STAND }, 1.3, 0.3),
                ],
            ),
        )
    },
    Exercise {
        sides: true,
        how: &[
            "One foot far in front, the other behind you on its toes.",
            "Let the back knee sink towards the ground.",
            "Most of your weight is on the front heel. Push up from there.",
        ],
        ..legs(
            "split-squat",
            "Split squat",
            Level::Middle,
            side(
                Ankle,
                Prop::None,
                &[
                    (Pose { thigh: [97.0, 190.0], shin: [184.0, 280.0], foot: [90.0, 155.0], ..SPLIT }, 1.6, 0.3),
                    (SPLIT, 1.1, 0.2),
                ],
            ),
        )
    },
    Exercise {
        sides: true,
        gear: Some(Gear::Chair),
        works: "Thighs, bottom, balance",
        how: &[
            "Put one whole foot on a step that does not move.",
            "Lean forward a little and stand up with that leg alone.",
            "Come down slowly. The lower foot only touches the ground.",
        ],
        ..legs(
            "step-up",
            "Step up",
            Level::Middle,
            side(
                Ankle,
                Prop::Step,
                &[
                    (
                        Pose {
                            back: [15.0; 2],
                            thigh: [100.0, 180.0],
                            shin: [188.0, 184.0],
                            arm: [205.0, 150.0],
                            fore: [130.0, 80.0],
                            ..STAND
                        },
                        1.5,
                        0.3,
                    ),
                    (Pose { lift: 0.2, arm: [170.0, 190.0], fore: [110.0, 120.0], ..STAND }, 1.2, 0.3),
                ],
            ),
        )
    },
    Exercise {
        works: "Calves",
        how: &[
            "Stand tall, a hand on the wall if you like.",
            "Rise onto your toes as high as you can.",
            "Come down in three seconds.",
        ],
        ..legs(
            "calf-raise",
            "Calf raise",
            Level::Easy,
            side(Ankle, Prop::None, &[(Pose { foot: [138.0; 2], ..STAND }, 0.9, 0.5), (STAND, 2.0, 0.2)]),
        )
    },
    Exercise {
        count: Count::Seconds,
        how: &[
            "Lean your back against a wall and slide down.",
            "Stop when your thighs are level, or higher if that is too much.",
            "Keep breathing. Your hands do not help.",
        ],
        ..legs(
            "wall-sit",
            "Wall sit",
            Level::Middle,
            side(
                Ankle,
                Prop::Wall,
                &[
                    (Pose { thigh: [92.0; 2], arm: [176.0; 2], ..STAND }, 1.0, 2.0),
                    (Pose { thigh: [94.0; 2], arm: [174.0; 2], ..STAND }, 1.0, 1.0),
                ],
            ),
        )
    },
    Exercise {
        works: "Bottom, back of the thighs",
        how: &[
            "Lie on your back, your feet close to your bottom.",
            "Press your heels down and lift your hips.",
            "Shoulders, hips and knees make one line. Come down slowly.",
        ],
        ..legs(
            "bridge",
            "Hip bridge",
            Level::Easy,
            side(Shoulder, Prop::Mat, &[(BRIDGE_UP, 1.2, 0.8), (BRIDGE, 1.5, 0.2)]),
        )
    },
    Exercise {
        sides: true,
        works: "Bottom, back of the thighs, core",
        how: &[
            "Lie on your back, one foot on the ground, the other leg stretched out.",
            "Press the heel down and lift your hips.",
            "Both sides of the hips stay level.",
        ],
        ..legs(
            "one-leg-bridge",
            "Hip bridge on one leg",
            Level::Hard,
            side(
                Shoulder,
                Prop::Mat,
                &[
                    (Pose { thigh: [66.0, 68.0], shin: [66.0, 172.0], foot: [350.0, 90.0], ..BRIDGE_UP }, 1.2, 0.6),
                    (Pose { thigh: [62.0, 30.0], shin: [62.0, 154.0], foot: [350.0, 90.0], ..BRIDGE }, 1.5, 0.2),
                ],
            ),
        )
    },
    Exercise {
        sides: true,
        works: "Side of the hips, balance",
        how: &[
            "Stand tall on one leg.",
            "Lift the other leg to the side without leaning over.",
            "Lower it slowly, and do not put it down.",
        ],
        ..legs(
            "side-leg-raise",
            "Leg to the side",
            Level::Easy,
            front(
                FarAnkle,
                Prop::None,
                &[
                    (
                        Pose { thigh: [142.0, 180.0], shin: [142.0, 180.0], foot: [82.0, 250.0], ..HANDS_ON_HIPS },
                        1.0,
                        0.4,
                    ),
                    (Pose { thigh: [174.0, 180.0], shin: [174.0, 180.0], ..HANDS_ON_HIPS }, 1.4, 0.1),
                ],
            ),
        )
    },
    Exercise {
        gear: Some(Gear::Dumbbells),
        works: "Back of the thighs, bottom, back",
        how: &[
            "Hold the weights in front of your thighs, knees a little soft.",
            "Push your hips far back. The weights slide down along your legs.",
            "Your back stays long. Turn around when the back of your legs pulls.",
            "Bring the hips forward and stand up.",
        ],
        ..legs(
            "deadlift",
            "Hip hinge with weight",
            Level::Middle,
            side(
                Ankle,
                Prop::Dumbbells,
                &[(BEND, 1.9, 0.2), (Pose { thigh: [177.0; 2], shin: [182.0; 2], ..STAND }, 1.2, 0.3)],
            ),
        )
    },
    Exercise {
        sides: true,
        works: "Back of the thighs, bottom, balance",
        how: &[
            "Stand on one leg, that knee a little soft.",
            "Tip forward while the other leg goes back. Head to heel is one line.",
            "Your hips look at the ground and do not turn open.",
        ],
        ..legs(
            "one-leg-hinge",
            "Scale on one leg",
            Level::Hard,
            side(
                FarAnkle,
                Prop::None,
                &[
                    (
                        Pose {
                            back: [80.0; 2],
                            head: 75.0,
                            fore: [178.0; 2],
                            thigh: [262.0, 172.0],
                            shin: [264.0, 184.0],
                            foot: [190.0, 90.0],
                            ..STAND
                        },
                        1.8,
                        0.5,
                    ),
                    (Pose { thigh: [186.0, 178.0], shin: [200.0, 182.0], foot: [120.0, 90.0], ..STAND }, 1.5, 0.3),
                ],
            ),
        )
    },
];
