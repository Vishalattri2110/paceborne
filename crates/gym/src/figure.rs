// SPDX-License-Identifier: Apache-2.0
//! The figure that shows an exercise: a few joints whose places are worked out from angles, so that
//! arms and legs always keep their length. The app draws the bones as thick round lines.
//!
//! Angles are in degrees and turn with the clock: 0 is up, 90 is to the front (right), 180 is down.

/// Lengths of a body that is about 1 tall.
const SHIN: f32 = 0.24;
const THIGH: f32 = 0.25;
/// Half of the trunk, so that a back can be round.
const BACK: f32 = 0.145;
const NECK: f32 = 0.12;
const ARM: f32 = 0.16;
const FORE: f32 = 0.17;
const FOOT: f32 = 0.08;
pub const HEAD_RADIUS: f32 = 0.062;
/// How high the bar for pull-ups hangs.
const BAR: f32 = 1.25;

/// Where the bones go from their upper end. For pairs the near side is first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// From the hip to the waist, and from there to the shoulders.
    pub back: [f32; 2],
    pub head: f32,
    pub arm: [f32; 2],
    pub fore: [f32; 2],
    pub thigh: [f32; 2],
    pub shin: [f32; 2],
    pub foot: [f32; 2],
    /// Metres above the ground, in a jump or on a box.
    pub lift: f32,
    /// How far the anchor is moved to the right.
    pub shift: f32,
}

/// Which joint stays where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Ankle,
    FarAnkle,
    Hand,
    Hip,
    Shoulder,
    /// Hands on a bar above the head.
    Bar,
}

/// A pose, the seconds to get there and the seconds to stay.
pub type Key = (Pose, f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub anchor: Anchor,
    /// It goes round: after the last pose comes the first.
    pub keys: &'static [Key],
    /// Seen from the front and not from the side.
    pub front: bool,
    pub prop: Prop,
}

/// A thing to draw with the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    None,
    Mat,
    /// Behind the back, at the hip.
    Wall,
    /// In front, at the hands.
    WallAhead,
    /// Under the hip.
    Chair,
    /// Under the hands, behind or before the body.
    Bench,
    /// Under the near foot.
    Step,
    /// One in each hand.
    Dumbbells,
    Bar,
    /// From the hands to a hook in front.
    Band,
}

/// The places of all joints. The ground is at 0 and up is more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    pub hip: Point,
    pub waist: Point,
    pub shoulder: Point,
    pub head: Point,
    pub elbow: [Point; 2],
    pub hand: [Point; 2],
    pub knee: [Point; 2],
    pub ankle: [Point; 2],
    pub toe: [Point; 2],
}

pub type Point = (f32, f32);

fn go(from: Point, angle: f32, length: f32) -> Point {
    let a = angle.to_radians();
    (from.0 + a.sin() * length, from.1 + a.cos() * length)
}

impl Pose {
    fn mix(&self, to: &Pose, share: f32) -> Pose {
        let m = |a: f32, b: f32| a + (b - a) * share;
        let two = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Pose {
            back: two(self.back, to.back),
            head: m(self.head, to.head),
            arm: two(self.arm, to.arm),
            fore: two(self.fore, to.fore),
            thigh: two(self.thigh, to.thigh),
            shin: two(self.shin, to.shin),
            foot: two(self.foot, to.foot),
            lift: m(self.lift, to.lift),
            shift: m(self.shift, to.shift),
        }
    }

    pub fn joints(&self, anchor: Anchor) -> Joints {
        let hip = (0.0, 0.0);
        let waist = go(hip, self.back[0], BACK);
        let shoulder = go(waist, self.back[1], BACK);
        let pair = |from: [Point; 2], angle: [f32; 2], l: f32| [go(from[0], angle[0], l), go(from[1], angle[1], l)];
        let elbow = pair([shoulder; 2], self.arm, ARM);
        let knee = pair([hip; 2], self.thigh, THIGH);
        let ankle = pair(knee, self.shin, SHIN);
        let mut j = Joints {
            hip,
            waist,
            shoulder,
            head: go(shoulder, self.head, NECK),
            elbow,
            hand: pair(elbow, self.fore, FORE),
            knee,
            ankle,
            toe: pair(ankle, self.foot, FOOT),
        };
        let fixed = match anchor {
            Anchor::Ankle => j.ankle[0],
            Anchor::FarAnkle => j.ankle[1],
            Anchor::Hand | Anchor::Bar => j.hand[0],
            Anchor::Hip => j.hip,
            Anchor::Shoulder => j.shoulder,
        };
        let up = if anchor == Anchor::Bar { BAR - fixed.1 } else { self.lift - j.low() };
        j.each(|p| *p = (p.0 - fixed.0 + self.shift, p.1 + up));
        j
    }
}

impl Joints {
    fn each(&mut self, mut change: impl FnMut(&mut Point)) {
        [&mut self.hip, &mut self.waist, &mut self.shoulder, &mut self.head].into_iter().for_each(&mut change);
        for pair in [&mut self.elbow, &mut self.hand, &mut self.knee, &mut self.ankle, &mut self.toe] {
            pair.iter_mut().for_each(&mut change);
        }
    }

    pub fn all(&self) -> Vec<Point> {
        let mut out = Vec::with_capacity(14);
        let mut copy = *self;
        copy.each(|p| out.push(*p));
        out
    }

    /// The lowest point of the body, the head with its size.
    fn low(&self) -> f32 {
        self.all().iter().map(|p| p.1).fold(self.head.1 - HEAD_RADIUS, f32::min)
    }

    /// Bones to draw from the far side to the near side. `true` is the near side.
    pub fn bones(&self) -> Vec<(Point, Point, bool)> {
        let mut out = Vec::with_capacity(13);
        for (i, near) in [(1, false), (0, true)] {
            out.push((self.hip, self.knee[i], near));
            out.push((self.knee[i], self.ankle[i], near));
            out.push((self.ankle[i], self.toe[i], near));
            if near {
                out.push((self.hip, self.waist, true));
                out.push((self.waist, self.shoulder, true));
                out.push((self.shoulder, self.head, true));
            }
            out.push((self.shoulder, self.elbow[i], near));
            out.push((self.elbow[i], self.hand[i], near));
        }
        out
    }
}

impl Moving {
    /// Seconds of one round.
    pub fn seconds(&self) -> f32 {
        self.keys.iter().map(|k| k.1 + k.2).sum()
    }

    /// The figure `t` seconds after the start. `mirror` shows the other side.
    pub fn at(&self, t: f32, mirror: bool) -> Joints {
        let mut left = t.max(0.0) % self.seconds().max(0.01);
        let mut from = &self.keys[self.keys.len() - 1].0;
        let mut pose = *from;
        for (to, go, stay) in self.keys {
            if left < go + stay {
                let x = if *go > 0.0 { (left / go).min(1.0) } else { 1.0 };
                pose = from.mix(to, x * x * (3.0 - 2.0 * x));
                break;
            }
            left -= go + stay;
            from = to;
        }
        let mut joints = pose.joints(self.anchor);
        if mirror {
            joints.each(|p| p.0 = -p.0);
        }
        joints
    }

    /// Left, right and top of all that the figure reaches, so that the picture stands still.
    pub fn frame(&self) -> (f32, f32, f32) {
        let steps = (self.seconds() * 10.0).ceil() as u32;
        let points = (0..=steps).flat_map(|i| self.at(i as f32 * 0.1, false).all());
        let (l, r, t) = points.fold((0.0f32, 0.0f32, 0.0f32), |(l, r, t), p| (l.min(p.0), r.max(p.0), t.max(p.1)));
        (l - HEAD_RADIUS, r + HEAD_RADIUS, t + HEAD_RADIUS)
    }
}
