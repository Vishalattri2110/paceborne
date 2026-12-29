// SPDX-License-Identifier: Apache-2.0
use super::Topic;

pub const TOPICS: &[Topic] = &[
    Topic {
        key: "readiness",
        title: "Readiness",
        meaning: "How rested your body looks this morning, out of 100, against what is usual for you.",
        method: "Heart-rate variability gives 30 points, sleep 25, resting heart rate 20, recent training 15, breathing rate 5 and skin temperature 5. Each heart value is compared with your own last 28 days. A value as usual gives three quarters of its points. Seven nights are needed, and one of the two heart values. What is missing is named, and the other parts count for all. With less than half of the points known there is no number.",
        formula: "share of a part = 0 at 2.5 steps on the bad side, 0.45 at 1, 0.75 as usual, 1 at 1 step on the good side, with a step of 1.4826 x median of |value - median|",
        source: "Our own weights. Variability and resting heart rate as signs of recovery: Buchheit 2014, Front Physiol 5:73, and Plews and others 2013, Sports Med 43:773-781. Training: the fatigue model of Banister, see the training page.",
        limits: "An estimate without a trial behind its weights. It compares you only with yourself. Alcohol, heat, a late meal and a cold move it. When you feel well and the number is low, or the other way round, trust how you feel.",
    },
    Topic {
        key: "together",
        title: "Several values away from usual",
        meaning: "A note that at least three of your night values left your usual range at the same time.",
        method: "Resting heart rate, breathing rate and skin temperature above, and variability below the usual range are counted. Three of them in one night, and two in the night before, bring the note.",
        formula: "note = 3 of 4 values more than 2 steps from the middle, 2 of 4 the night before",
        source: "Our own rule, after the finding that resting heart rate often rises before a cold is felt: Mishra and others 2020, Nat Biomed Eng 4:1208-1220.",
        limits: "It does not name a reason and misses most illnesses. No note does not mean that you are well. See a doctor when you feel ill.",
    },
    Topic {
        key: "tension",
        title: "Tension through the day",
        meaning: "Whether your heart beat faster at rest than is usual for you, as a sign of strain. 50 is as usual.",
        method: "Only minutes awake and at rest count: no steps for 20 minutes, no exercise for an hour. Their heart rate is compared with your quiet heart rate of the weeks before, in blocks of a quarter of an hour. The variability of the last night moves the number by at most ten. Seven days with half an hour of rest each are needed.",
        formula: "value = 50 + 20 x (heart rate - usual) / usual spread, held between 0 and 100",
        source: "Our own rule. Heart rate, its variability and strain: Kim and others 2018, Psychiatry Investig 15:235-245.",
        limits: "An estimate. Coffee, heat, a meal, a cold, medicines and joy lift the heart rate as worry does. Your own entry of how tense you feel is worth more. The skin sensor of a tracker is not read.",
    },
    Topic {
        key: "mood",
        title: "Mood and stress log",
        meaning: "How you felt, in your own words and on a scale from 1 to 5.",
        method: "You enter it. The app shows means and which of your tags went together with better or worse days, once there are at least five days with and without a tag.",
        formula: "difference = mean on days with the tag - mean on days without",
        source: "Plain arithmetic, no estimate.",
        limits: "Two things that go together need not cause each other. If you feel low for more than two weeks, or life feels too much, talk to a doctor or somebody you trust. In a crisis call the emergency number.",
    },
];
