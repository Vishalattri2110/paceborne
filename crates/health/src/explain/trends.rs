// SPDX-License-Identifier: Apache-2.0
use super::Topic;

pub const TOPICS: &[Topic] = &[
    Topic {
        key: "sources",
        title: "Several sources of one value",
        meaning: "Where a number came from when a phone, a tracker and an app all saw the same day.",
        method: "For sums such as steps, the day is cut into quarters of an hour, and in each of them only the most trusted source that saw something counts. For single values the newest of the most trusted source counts. You choose the order of the sources. Values that no living person can have are left out.",
        formula: "day = sum over 96 quarters of the best source of each quarter",
        source: "Our own rule.",
        limits: "When two devices saw different parts of the same quarter of an hour, a little is lost. A wrong value that could be true is not noticed.",
    },
    Topic {
        key: "usual-range",
        title: "Usual for you",
        meaning: "The range in which this value lies on most of your days.",
        method: "The 28 days before are looked at. The middle value and the usual distance from it make the range, so that single wrong values do not matter. For steps and other sums the range leaves out the lowest and the highest tenth of the days. Seven days are needed, and until there are fourteen the range is called new. When you change your device, only days of the same device are compared.",
        formula: "range = median - 2 s to median + 2 s, with s = 1.4826 x median of |value - median|; heart-rate variability with logarithms; sums from the 10th to the 90th percentile",
        source: "Leys and others 2013, J Exp Soc Psychol 49:764-766. Logarithms for heart-rate variability: Plews and others 2013, Sports Med 43:773-781.",
        limits: "Usual does not mean healthy, and unusual does not mean ill. About one ordinary day in twenty lies outside. After a long change the range follows it within four weeks.",
    },
    Topic {
        key: "averages",
        title: "Averages of weeks, months and years",
        meaning: "The mean of a value for each day of a longer time.",
        method: "Only days with a value count. The screen says how many there were.",
        formula: "mean = sum of the daily values / days with a value",
        source: "Plain arithmetic, no estimate.",
        limits: "When you wear a tracker only on active days, the mean is too high.",
    },
    Topic {
        key: "change",
        title: "Change over time",
        meaning: "How much a value rises or falls in a week, and whether that is more than chance.",
        method: "The slope between every two days is worked out, and the middle one counts. The range around it holds the true change in about 95 of 100 cases. Days in a row are alike, so the range is made wider by how alike they are. Only when zero lies outside of the range does the app speak of a change.",
        formula: "change = median of (v2 - v1) / (t2 - t1) over all pairs; range from the ranks of Kendall's test, its variance times (1 + r) / (1 - r) with r the likeness of neighbours",
        source: "Theil 1950, Proc K Ned Akad Wet A 53:386-392. Sen 1968, J Am Stat Assoc 63:1379-1389. Likeness of neighbours: Yue and Wang 2004, Water Resour Manag 18:201-218.",
        limits: "It looks for a straight line. A value that went up and down again shows no change. It needs ten days over at least two weeks.",
    },
    Topic {
        key: "comparison",
        title: "Two times compared",
        meaning: "Whether a value differs between two stretches of time, such as this month and the last.",
        method: "The difference of the two means is shown with the range that holds the true difference in about 95 of 100 cases. Only when zero lies outside of the range does the app call it a difference.",
        formula: "difference +- t x sqrt(s1^2 / n1 + s2^2 / n2)",
        source: "Welch 1947, Biometrika 34:28-35.",
        limits: "It does not say why. Season, illness and a new device can all be the reason. Days in a row are alike, so it is a little too sure.",
    },
    Topic {
        key: "pairs",
        title: "What goes together",
        meaning: "Whether one value differs between days with little and with much of another one.",
        method: "The days are split at the middle of the first value. The mean of the second value is worked out for each half, at least ten days in each. Several pairs are looked at, so a range that holds the true difference in about 99 of 100 cases is used. Only when zero lies outside of it does the app call it more than chance.",
        formula: "difference = mean(much) - mean(little), +- t x sqrt(s1^2 / n1 + s2^2 / n2)",
        source: "Welch 1947, Biometrika 34:28-35. The split at the middle is our own choice, because it is easy to read.",
        limits: "Things that go together need not cause each other. A free day, warm weather or an illness can move both. It is a hint for something to try, not a finding.",
    },
];
