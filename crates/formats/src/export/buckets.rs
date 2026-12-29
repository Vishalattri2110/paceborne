// SPDX-License-Identifier: Apache-2.0
//! Trackers write a value for every few seconds. Over ten years that is more than anybody needs,
//! so values are joined: heart rate to the mean of a minute, counts to sums of fifteen minutes.

use super::{Item, Sink};
use crate::{reading::Kind, Reading};
use std::collections::BTreeMap;

pub struct Buckets {
    kind: Kind,
    source: &'static str,
    origin: String,
    /// Sum and number by the start of each piece.
    pieces: BTreeMap<i64, (f64, u32)>,
}

impl Buckets {
    pub fn new(kind: Kind, source: &'static str) -> Buckets {
        Buckets { kind, source, origin: String::new(), pieces: BTreeMap::new() }
    }

    fn is_mean(&self) -> bool {
        matches!(self.kind, Kind::HeartRate | Kind::Oxygen)
    }

    fn width(&self) -> i64 {
        if self.is_mean() {
            60_000
        } else {
            900_000
        }
    }

    /// A true zero stays: it says that the tracker was worn.
    pub fn add(&mut self, ms: i64, value: f64) {
        if value.is_finite() {
            let piece = self.pieces.entry(ms.div_euclid(self.width()) * self.width()).or_default();
            piece.0 += value;
            piece.1 += 1;
        }
    }

    pub fn origin(&mut self, origin: &str) {
        if self.origin.is_empty() {
            self.origin = origin.into();
        }
    }

    pub fn finish(self, sink: &mut Sink) {
        let (width, mean) = (self.width(), self.is_mean());
        for (start, (sum, n)) in self.pieces {
            let value = if mean { (sum / f64::from(n)).round() } else { sum };
            if let Some(r) = Reading::new(self.kind, start, start + width, value, self.source) {
                sink(Item::Reading(r.from(&self.origin)));
            }
        }
    }
}
