// SPDX-License-Identifier: Apache-2.0
use super::*;
use Anchor::*;

const DOG: Pose = Pose {
    back: [128.0; 2],
    head: 140.0,
    arm: [128.0; 2],
    fore: [128.0; 2],
    thigh: [219.0; 2],
    shin: [219.0; 2],
    foot: [100.0; 2],
    ..STAND
};
const FOLD: Pose = Pose {
    back: [115.0, 150.0],
    head: 175.0,
    arm: [170.0; 2],
    fore: [165.0; 2],
    thigh: [176.0; 2],
    shin: [184.0; 2],
    ..STAND
};
const ONE: Pose =
    Pose { arm: [4.0; 2], fore: [0.0; 2], thigh: [105.0, 231.0], shin: [183.0, 231.0], foot: [90.0, 105.0], ..STAND };
const SITTING: Pose =
    Pose { thigh: [90.0; 2], shin: [90.0; 2], foot: [12.0; 2], arm: [8.0; 2], fore: [2.0; 2], ..STAND };
const PRONE: Pose = Pose {
    back: [90.0; 2],
    head: 92.0,
    arm: [255.0; 2],
    fore: [120.0; 2],
    thigh: [270.0; 2],
    shin: [270.0; 2],
    foot: [268.0; 2],
    ..STAND
};
const HOLD: Pose = Pose { arm: [22.0, -22.0], fore: [-16.0, 16.0], ..STAND };

const fn yoga(key: &'static str, name: &'static str, level: Level, sides: bool, moving: Moving) -> Exercise {
    Exercise {
        key,
        name,
        group: Group::Yoga,
        level,
        gear: None,
        count: Count::Seconds,
        sides,
        jumps: false,
        works: "",
        how: &[],
        moving,
    }
}

pub const ALL: &[Exercise] = &[
    Exercise {
        works: "Posture, breath",
        how: &[
            "Stand with your feet side by side, your weight in the middle.",
            "Breathe in and lift your arms.",
            "Breathe out and let them come down.",
        ],
        ..yoga(
            "mountain",
            "Mountain",
            Level::Easy,
            false,
            side(Ankle, Prop::Mat, &[(Pose { arm: [4.0; 2], fore: [0.0; 2], ..STAND }, 3.0, 1.5), (STAND, 3.5, 1.0)]),
        )
    },
    Exercise {
        works: "Back of the thighs, back",
        how: &[
            "Bend forward from the hips and let your head hang.",
            "Your knees may be soft.",
            "With each breath out, sink a little deeper.",
        ],
        ..yoga(
            "forward-fold",
            "Forward fold",
            Level::Easy,
            false,
            side(Ankle, Prop::Mat, &[(FOLD, 2.5, 3.0), (Pose { back: [105.0, 135.0], head: 160.0, ..FOLD }, 2.0, 0.3)]),
        )
    },
    Exercise {
        works: "Shoulders, back of the legs",
        how: &[
            "From hands and knees, lift your hips up and back.",
            "Push the ground away and let your head hang between your arms.",
            "A long back matters more than straight legs.",
        ],
        ..yoga(
            "dog",
            "Downward dog",
            Level::Middle,
            false,
            side(Hand, Prop::Mat, &[(DOG, 2.0, 3.0), (Pose { thigh: [213.0; 2], shin: [226.0; 2], ..DOG }, 1.5, 0.3)]),
        )
    },
    Exercise {
        works: "Back, chest",
        how: &[
            "Lie on your belly, hands beside your chest.",
            "Lift your chest with your back, not with your arms.",
            "Your shoulders stay away from your ears.",
        ],
        ..yoga(
            "cobra",
            "Cobra",
            Level::Easy,
            false,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [64.0, 32.0], head: 15.0, arm: [238.0; 2], fore: [141.0; 2], ..PRONE }, 2.5, 2.5),
                    (PRONE, 2.5, 0.5),
                ],
            ),
        )
    },
    Exercise {
        works: "Thighs, hips, shoulders",
        how: &[
            "Take a big step, the front knee bent, the back leg long.",
            "Turn your hips to the front and lift your arms.",
            "Look ahead and stay strong in both feet.",
        ],
        ..yoga(
            "warrior-one",
            "Warrior, arms up",
            Level::Middle,
            true,
            side(
                Ankle,
                Prop::Mat,
                &[(ONE, 2.0, 3.0), (Pose { thigh: [116.0, 224.0], shin: [182.0, 224.0], ..ONE }, 1.8, 0.4)],
            ),
        )
    },
    Exercise {
        works: "Thighs, hips, shoulders",
        how: &[
            "Feet far apart, the front knee bent over its foot.",
            "Open your hips to the side and stretch your arms level.",
            "Look over the front hand.",
        ],
        ..yoga(
            "warrior-two",
            "Warrior, arms wide",
            Level::Middle,
            true,
            front(
                Ankle,
                Prop::Mat,
                &[
                    (Pose { arm: [90.0, 270.0], fore: [90.0, 270.0], foot: [90.0, 250.0], ..ONE }, 2.0, 3.0),
                    (
                        Pose {
                            arm: [94.0, 266.0],
                            fore: [92.0, 268.0],
                            foot: [90.0, 250.0],
                            thigh: [116.0, 224.0],
                            shin: [182.0, 224.0],
                            ..ONE
                        },
                        1.8,
                        0.4,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Side of the body, back of the thighs",
        how: &[
            "Feet far apart, both legs long.",
            "Reach far to the side, then lower that hand to your shin.",
            "The other arm points up. Open your chest.",
        ],
        ..yoga(
            "triangle",
            "Triangle",
            Level::Middle,
            true,
            front(
                Ankle,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [70.0, 82.0],
                            head: 84.0,
                            arm: [178.0, 2.0],
                            fore: [180.0, 0.0],
                            thigh: [148.0, 212.0],
                            shin: [148.0, 212.0],
                            foot: [90.0, 250.0],
                            ..STAND
                        },
                        2.5,
                        3.0,
                    ),
                    (
                        Pose {
                            back: [62.0, 74.0],
                            head: 78.0,
                            arm: [172.0, 6.0],
                            fore: [176.0, 4.0],
                            thigh: [148.0, 212.0],
                            shin: [148.0, 212.0],
                            foot: [90.0, 250.0],
                            ..STAND
                        },
                        2.0,
                        0.4,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Balance, hips",
        how: &[
            "Stand on one leg and put the other foot on its calf or thigh, never on the knee.",
            "Look at one point that does not move.",
            "Bring your hands together above your head, if you are steady.",
        ],
        ..yoga(
            "tree",
            "Tree",
            Level::Easy,
            true,
            front(
                FarAnkle,
                Prop::Mat,
                &[
                    (Pose { thigh: [128.0, 180.0], shin: [262.0, 180.0], foot: [200.0, 250.0], ..HOLD }, 2.0, 3.0),
                    (
                        Pose {
                            thigh: [129.0, 180.0],
                            shin: [262.0, 180.0],
                            foot: [200.0, 250.0],
                            back: [1.5; 2],
                            ..HOLD
                        },
                        1.5,
                        0.5,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Thighs, bottom, shoulders",
        how: &[
            "Feet together. Sit back as if on a high chair.",
            "Stretch your arms up beside your ears.",
            "Your weight is on your heels.",
        ],
        ..yoga(
            "chair",
            "Chair without a chair",
            Level::Middle,
            false,
            side(
                Ankle,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [28.0; 2],
                            head: 22.0,
                            arm: [24.0; 2],
                            fore: [18.0; 2],
                            thigh: [118.0; 2],
                            shin: [204.0; 2],
                            ..STAND
                        },
                        2.0,
                        3.0,
                    ),
                    (
                        Pose {
                            back: [24.0; 2],
                            head: 18.0,
                            arm: [20.0; 2],
                            fore: [14.0; 2],
                            thigh: [126.0; 2],
                            shin: [202.0; 2],
                            ..STAND
                        },
                        1.5,
                        0.4,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Back of the thighs, back",
        how: &[
            "Sit with your legs long. Breathe in and stretch up.",
            "Breathe out and lean forward from the hips.",
            "Hold your shins or your feet, whatever you reach.",
        ],
        ..yoga(
            "seated-fold",
            "Seated fold",
            Level::Easy,
            false,
            side(
                Hip,
                Prop::Mat,
                &[
                    (Pose { back: [48.0, 76.0], head: 84.0, arm: [108.0; 2], fore: [98.0; 2], ..SITTING }, 3.0, 3.5),
                    (SITTING, 2.5, 0.8),
                ],
            ),
        )
    },
    Exercise {
        works: "Back, hips, rest",
        how: &[
            "Kneel, sit on your heels and lean forward.",
            "Put your forehead on the ground, your arms long or beside you.",
            "Breathe into your back.",
        ],
        ..yoga(
            "child",
            "Child's pose",
            Level::Easy,
            false,
            side(Hip, Prop::Mat, &[(CHILD, 2.0, 3.0), (Pose { back: [84.0, 104.0], ..CHILD }, 2.0, 0.5)]),
        )
    },
    Exercise {
        works: "Belly, front of the hips",
        how: &[
            "Sit, lean back a little and lift your feet.",
            "Your shins are level, your arms stretch forward.",
            "Your chest stays open. Stretch your legs if that is easy.",
        ],
        ..yoga(
            "boat",
            "Boat",
            Level::Hard,
            false,
            side(
                Hip,
                Prop::Mat,
                &[
                    (
                        Pose {
                            back: [328.0; 2],
                            head: 340.0,
                            arm: [90.0; 2],
                            fore: [88.0; 2],
                            thigh: [42.0; 2],
                            shin: [86.0; 2],
                            foot: [30.0; 2],
                            ..SITTING
                        },
                        2.0,
                        3.0,
                    ),
                    (
                        Pose {
                            back: [325.0; 2],
                            head: 338.0,
                            arm: [90.0; 2],
                            fore: [88.0; 2],
                            thigh: [46.0; 2],
                            shin: [88.0; 2],
                            foot: [32.0; 2],
                            ..SITTING
                        },
                        1.5,
                        0.4,
                    ),
                ],
            ),
        )
    },
    Exercise {
        works: "Rest",
        how: &["Lie on your back, arms and legs a little apart.", "There is nothing to do. Let the ground carry you."],
        ..yoga(
            "rest",
            "Final rest",
            Level::Easy,
            false,
            side(Hip, Prop::Mat, &[(LIE, 2.0, 2.0), (Pose { back: [270.0, 272.0], ..LIE }, 2.0, 0.5)]),
        )
    },
];

const CHILD: Pose = Pose {
    back: [88.0, 108.0],
    head: 106.0,
    arm: [94.0; 2],
    fore: [92.0; 2],
    thigh: [110.0; 2],
    shin: [270.0; 2],
    foot: [264.0; 2],
    ..STAND
};
