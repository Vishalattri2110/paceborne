// SPDX-License-Identifier: Apache-2.0
//! Boxing into the air, dance steps, and slow floor work in the style of Pilates.

use super::*;
use Anchor::*;

/// Hands before the chin, one foot ahead.
const GUARD: Pose = Pose {
    back: [6.0; 2],
    arm: [150.0, 156.0],
    fore: [18.0, 22.0],
    thigh: [160.0, 200.0],
    shin: [178.0, 206.0],
    foot: [90.0, 116.0],
    ..STAND
};
const LEAD: Pose = Pose { back: [8.0; 2], arm: [94.0, 156.0], fore: [90.0, 22.0], ..GUARD };
const REAR: Pose = Pose { back: [12.0; 2], arm: [150.0, 94.0], fore: [18.0, 90.0], foot: [90.0, 130.0], ..GUARD };
const DUCK: Pose =
    Pose { back: [32.0; 2], head: 18.0, thigh: [118.0, 160.0], shin: [196.0, 226.0], foot: [90.0, 130.0], ..GUARD };

/// Seen from the front, feet below the hips, elbows bent.
const EASY: Pose = Pose { arm: [160.0, 200.0], fore: [140.0, 220.0], foot: [110.0, 250.0], ..STAND };
const WIDE: Pose =
    Pose { arm: [120.0, 240.0], fore: [100.0, 260.0], thigh: [160.0, 200.0], shin: [170.0, 190.0], ..EASY };

/// On the back like `LIE`, with angles that lead over the head when the body rolls up.
const LONG: Pose = Pose { back: [-90.0; 2], head: -90.0, arm: [-80.0; 2], fore: [-82.0; 2], ..LIE };
const HALF_UP: Pose = Pose { back: [-62.0, -24.0], head: 0.0, arm: [62.0; 2], fore: [62.0; 2], ..LONG };
const TALL: Pose = Pose { back: [0.0; 2], head: 0.0, arm: [94.0; 2], fore: [92.0; 2], ..LIE };
const HUNDRED: Pose = Pose {
    back: [272.0, 298.0],
    head: 312.0,
    arm: [84.0; 2],
    fore: [84.0; 2],
    thigh: [48.0; 2],
    shin: [48.0; 2],
    ..LIE
};
const LEG_UP: Pose = Pose { thigh: [8.0, 90.0], shin: [8.0, 90.0], foot: [-20.0, 20.0], ..LIE };
/// On the belly, the arms ahead.
const LONG_BELLY: Pose = Pose {
    back: [90.0, 86.0],
    head: 86.0,
    arm: [88.0; 2],
    fore: [88.0; 2],
    thigh: [270.0; 2],
    shin: [270.0; 2],
    foot: [268.0; 2],
    ..STAND
};

const fn cardio(key: &'static str, name: &'static str, level: Level, sides: bool, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Cardio,
        level,
        gear: None,
        count: Count::Seconds,
        sides,
        jumps: false,
        works: "Heart, shoulders, belly",
        how: &[],
        moving,
    }
}

const fn floor(key: &'static str, name: &'static str, level: Level, count: Count, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Core,
        level,
        gear: None,
        count,
        sides: false,
        jumps: false,
        works: "Belly",
        how: &[],
        moving,
    }
}

pub const BOXING: &[Exercise] = &[
    Exercise {
        how: &[
            "Stand with one foot ahead, knees loose, fists before your chin.",
            "Punch straight ahead with one hand, then with the other. Turn the hip with the rear hand.",
            "Pull each fist straight back to your chin. Never lock the elbow.",
        ],
        ..cardio(
            "straight-punch",
            "Straight punches into the air",
            Level::Easy,
            true,
            side(Ankle, Prop::None, &[(LEAD, 0.24, 0.04), (GUARD, 0.24, 0.02), (REAR, 0.26, 0.04), (GUARD, 0.26, 0.2)]),
        )
    },
    Exercise {
        works: "Heart, thighs, belly",
        how: &[
            "Stand with one foot ahead, fists before your chin.",
            "Bend your knees and duck, as if under a rope. Your back stays long.",
            "Come up and punch once with each hand.",
        ],
        ..cardio(
            "duck-punch",
            "Duck and punch",
            Level::Middle,
            true,
            side(
                Ankle,
                Prop::None,
                &[
                    (DUCK, 0.45, 0.1),
                    (GUARD, 0.4, 0.05),
                    (LEAD, 0.24, 0.04),
                    (GUARD, 0.24, 0.02),
                    (REAR, 0.26, 0.04),
                    (GUARD, 0.26, 0.1),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, belly, hips",
        how: &[
            "Stand with one foot ahead and reach up with both hands.",
            "Pull your hands down and bring the rear knee up to meet them.",
            "Put the foot back where it was. Hold on to something if you sway.",
        ],
        ..cardio(
            "knee-strike",
            "Pull down, knee up",
            Level::Middle,
            true,
            side(
                Ankle,
                Prop::None,
                &[
                    (
                        Pose {
                            back: [4.0, 16.0],
                            arm: [130.0; 2],
                            fore: [100.0; 2],
                            thigh: [176.0, 74.0],
                            shin: [180.0, 176.0],
                            foot: [90.0, 110.0],
                            ..GUARD
                        },
                        0.4,
                        0.08,
                    ),
                    (Pose { arm: [48.0; 2], fore: [26.0; 2], ..GUARD }, 0.45, 0.1),
                ],
            ),
        )
    },
];

pub const DANCE: &[Exercise] = &[
    Exercise {
        works: "Heart, legs",
        how: &[
            "Step to one side and bring the other foot beside it.",
            "Then the same to the other side. Let your arms swing along.",
            "Put on music that you like and step on the beat.",
        ],
        ..cardio(
            "step-touch",
            "Step and touch",
            Level::Easy,
            false,
            front(
                Hip,
                Prop::None,
                &[
                    (WIDE, 0.3, 0.0),
                    (Pose { shift: 0.14, ..EASY }, 0.3, 0.05),
                    (WIDE, 0.3, 0.0),
                    (Pose { shift: -0.14, ..EASY }, 0.3, 0.05),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, hips, sides",
        how: &[
            "Feet a little apart, knees loose.",
            "Shift your hips to one side and reach up with that arm.",
            "Change sides on the beat. Your feet stay on the ground.",
        ],
        ..cardio(
            "hip-sway",
            "Sway and reach",
            Level::Easy,
            false,
            front(
                Hip,
                Prop::None,
                &[
                    (
                        Pose {
                            shift: 0.05,
                            back: [-4.0, 4.0],
                            arm: [24.0, 222.0],
                            fore: [10.0, 160.0],
                            thigh: [174.0, 208.0],
                            shin: [178.0, 196.0],
                            ..EASY
                        },
                        0.5,
                        0.08,
                    ),
                    (
                        Pose {
                            shift: -0.05,
                            back: [4.0, -4.0],
                            arm: [138.0, 336.0],
                            fore: [200.0, 350.0],
                            thigh: [152.0, 186.0],
                            shin: [164.0, 182.0],
                            ..EASY
                        },
                        0.5,
                        0.08,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Heart, thighs, calves",
        how: &[
            "Stand tall, elbows bent.",
            "Kick one foot softly forward, put it down, then the other.",
            "Small and light. A bigger kick is not a better one.",
        ],
        ..cardio(
            "soft-kick",
            "Small kicks to the front",
            Level::Easy,
            false,
            side(
                Hip,
                Prop::None,
                &[
                    (
                        Pose {
                            arm: [200.0, 160.0],
                            fore: [130.0, 90.0],
                            thigh: [142.0, 182.0],
                            shin: [146.0, 184.0],
                            foot: [80.0, 94.0],
                            ..STAND
                        },
                        0.35,
                        0.04,
                    ),
                    (
                        Pose { arm: [180.0; 2], fore: [110.0; 2], thigh: [172.0; 2], shin: [186.0; 2], ..STAND },
                        0.25,
                        0.02,
                    ),
                    (
                        Pose {
                            arm: [160.0, 200.0],
                            fore: [90.0, 130.0],
                            thigh: [182.0, 142.0],
                            shin: [184.0, 146.0],
                            foot: [94.0, 80.0],
                            ..STAND
                        },
                        0.35,
                        0.04,
                    ),
                    (
                        Pose { arm: [180.0; 2], fore: [110.0; 2], thigh: [172.0; 2], shin: [186.0; 2], ..STAND },
                        0.25,
                        0.02,
                    ),
                ],
            ),
        )
    },
];

pub const PILATES: &[Exercise] = &[
    Exercise {
        how: &[
            "Lie on your back, lift your head and shoulders, and stretch your legs up at a slant.",
            "Pump your straight arms up and down in small moves.",
            "Breathe in for five pumps and out for five. Bend your knees when your back leaves the ground.",
        ],
        ..floor(
            "arm-pump",
            "Pumping arms",
            Level::Middle,
            Count::Seconds,
            side(
                Hip,
                Prop::Mat,
                &[(HUNDRED, 0.25, 0.0), (Pose { arm: [97.0; 2], fore: [97.0; 2], ..HUNDRED }, 0.25, 0.0)],
            ),
        )
    },
    Exercise {
        works: "Belly, back of the legs",
        how: &[
            "Lie long with your arms behind your head.",
            "Bring your arms forward and roll up, one bone of the back after the other.",
            "Sit tall for a breath, then roll down just as slowly. Bend your knees when it jerks.",
        ],
        ..floor(
            "roll-up",
            "Roll up and down",
            Level::Hard,
            Count::Reps,
            side(Hip, Prop::Mat, &[(HALF_UP, 1.4, 0.0), (TALL, 1.2, 0.5), (HALF_UP, 1.4, 0.0), (LONG, 1.4, 0.4)]),
        )
    },
    Exercise {
        sides: true,
        works: "Belly, hips",
        how: &[
            "Lie on your back and stretch one leg up. A bent knee is fine.",
            "Draw a circle on the ceiling with your foot, no bigger than your hips can stay still.",
            "Change the direction after half of them.",
        ],
        ..floor(
            "leg-circle",
            "One leg in circles",
            Level::Easy,
            Count::Reps,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { thigh: [30.0, 90.0], shin: [30.0, 90.0], foot: [2.0, 20.0], ..LIE }, 0.9, 0.0),
                    (LEG_UP, 0.9, 0.1),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, bottom, shoulders",
        how: &[
            "Lie on your belly with your arms ahead and look at the ground.",
            "Lift one arm and the other leg a hand's width, then change, like slow swimming.",
            "Stay long rather than high.",
        ],
        ..floor(
            "dry-swim",
            "Swimming on the mat",
            Level::Middle,
            Count::Seconds,
            side(
                Hip,
                Prop::Mat,
                &[
                    (
                        Pose {
                            arm: [74.0, 90.0],
                            fore: [74.0, 90.0],
                            thigh: [270.0, 282.0],
                            shin: [270.0, 282.0],
                            ..LONG_BELLY
                        },
                        0.5,
                        0.1,
                    ),
                    (
                        Pose {
                            arm: [90.0, 74.0],
                            fore: [90.0, 74.0],
                            thigh: [282.0, 270.0],
                            shin: [282.0, 270.0],
                            ..LONG_BELLY
                        },
                        0.5,
                        0.1,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, back of the legs",
        how: &[
            "Sit tall with your legs ahead of you. Sit on a cushion when your back is round.",
            "Breathe out and reach forward over your toes, the head first.",
            "Breathe in and grow tall again, from the bottom up.",
        ],
        ..floor(
            "reach-long",
            "Long reach while sitting",
            Level::Easy,
            Count::Reps,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [14.0, 58.0], head: 86.0, arm: [100.0; 2], fore: [96.0; 2], ..TALL }, 1.8, 0.5),
                    (TALL, 1.6, 0.3),
                ],
            ),
        )
    },
];
