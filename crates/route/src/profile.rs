// SPDX-License-Identifier: Apache-2.0
//! What a metre of each kind of way costs. 1 is a quiet street; the router looks for the way with
//! the least sum. The numbers are our own judgement and not measured.

use crate::graph::{Graph, Info};
use paceborne_core::sport::Sport;
use paceborne_map::features::{Access, Road, Surface};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Run,
    Walk,
    Hike,
    /// A road bicycle.
    Ride,
    Gravel,
}

impl Mode {
    pub fn for_sport(sport: Sport) -> Mode {
        match sport {
            Sport::Hike | Sport::TrailRun | Sport::Snowshoe => Mode::Hike,
            Sport::GravelRide | Sport::MountainBike => Mode::Gravel,
            s if s.is_ride() => Mode::Ride,
            s if s.is_walk() || s == Sport::Wheelchair => Mode::Walk,
            _ => Mode::Run,
        }
    }

    pub fn is_ride(self) -> bool {
        matches!(self, Mode::Ride | Mode::Gravel)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ground {
    #[default]
    Any,
    Paved,
    Trail,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hills {
    #[default]
    Any,
    /// Around them where that is not much longer.
    Flat,
    Hilly,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub mode: Mode,
    pub ground: Ground,
    pub hills: Hills,
    /// 0 for the shortest way, 1 for the usual care, 2 for long ways round large roads.
    pub quiet: f32,
    /// Parks, woods and water, in the same way.
    pub green: f32,
    pub no_steps: bool,
    /// Joins the places by straight lines and asks no map for ways.
    pub straight: bool,
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            mode: Mode::Run,
            ground: Ground::Any,
            hills: Hills::Any,
            quiet: 1.0,
            green: 1.0,
            no_steps: false,
            straight: false,
        }
    }
}

impl Profile {
    pub fn new(mode: Mode) -> Profile {
        Profile { mode, ..Profile::default() }
    }

    /// The least that a metre can cost, for the estimate of the rest of the way.
    pub(crate) fn least(&self) -> f32 {
        0.5
    }

    /// The cost of an edge, forward from `a` to `b` or back. Nothing when it may not be used.
    pub fn cost(&self, graph: &Graph, edge: u32, forward: bool) -> Option<f32> {
        let e = &graph.edges[edge as usize];
        let info = graph.info(edge);
        let ride = self.mode.is_ride();
        if ride && info.oneway != 0 && (info.oneway > 0) != forward {
            return None;
        }
        let base = if ride { self.ride(info)? } else { self.foot(info)? };
        // Dislike and delight grow and shrink with the wishes.
        let mut factor = if base > 1.0 { 1.0 + (base - 1.0) * self.quiet.clamp(0.0, 2.0) } else { base };
        if e.green {
            factor *= 1.0 - 0.18 * self.green.clamp(0.0, 2.0);
        }
        if e.water {
            factor *= 1.0 - 0.1 * self.green.clamp(0.0, 2.0);
        }
        factor *= match (self.ground, info.surface, info.road) {
            (Ground::Any, ..) => 1.0,
            (Ground::Paved, Surface::Unpaved, _) => 2.0,
            (Ground::Paved, Surface::Unknown, Road::Track | Road::Path | Road::Bridleway) => 1.8,
            (Ground::Paved, ..) => 1.0,
            (Ground::Trail, Surface::Unpaved, _) => 0.75,
            (Ground::Trail, Surface::Unknown, Road::Track | Road::Path | Road::Bridleway) => 0.8,
            (Ground::Trail, ..) => 1.35,
        };
        let mut cost = e.meters * factor.max(self.least());
        let rise = graph.rise(edge) * if forward { 1.0 } else { -1.0 };
        // Ten metres up take about as long as a hundred on the flat for a runner.
        cost += match self.hills {
            Hills::Any => rise.max(0.0) * 1.5,
            Hills::Flat => rise.max(0.0) * 12.0,
            Hills::Hilly => 0.0,
        };
        if info.road == Road::Steps && ride {
            cost += 150.0;
        }
        Some(cost)
    }

    fn foot(&self, i: &Info) -> Option<f32> {
        let allowed = matches!(i.foot, Access::Yes | Access::Designated);
        if i.foot == Access::No || i.access == Access::No && !allowed {
            return None;
        }
        let hike = self.mode == Mode::Hike;
        Some(match i.road {
            Road::Motorway => return None,
            Road::Trunk if allowed => 3.0,
            Road::Trunk => 6.0,
            Road::Primary => 2.4,
            Road::Secondary => 1.9,
            Road::Tertiary => 1.45,
            Road::Street => 1.1,
            Road::Quiet => 1.0,
            Road::Service if i.minor => 1.7,
            Road::Service => 1.15,
            Road::Pedestrian => 0.95,
            Road::Track => {
                if hike {
                    0.8
                } else {
                    0.92
                }
            }
            Road::Path => {
                if hike {
                    0.72
                } else {
                    0.88
                }
            }
            Road::Bridleway => {
                if hike {
                    0.8
                } else {
                    1.0
                }
            }
            Road::Footway => 0.92,
            Road::Cycleway => 1.0,
            Road::Steps if self.no_steps => return None,
            Road::Steps => {
                if self.mode == Mode::Run {
                    1.6
                } else {
                    1.2
                }
            }
            Road::Pier => 1.1,
            _ => return None,
        })
    }

    fn ride(&self, i: &Info) -> Option<f32> {
        let allowed = matches!(i.bicycle, Access::Yes | Access::Designated);
        if i.bicycle == Access::No || i.access == Access::No && !allowed {
            return None;
        }
        let gravel = self.mode == Mode::Gravel;
        let paved = i.surface == Surface::Paved;
        Some(match i.road {
            Road::Motorway => return None,
            Road::Trunk => {
                if allowed {
                    2.5
                } else {
                    5.0
                }
            }
            Road::Primary => {
                if gravel {
                    2.6
                } else {
                    1.9
                }
            }
            Road::Secondary => {
                if gravel {
                    1.8
                } else {
                    1.35
                }
            }
            Road::Tertiary => {
                if gravel {
                    1.3
                } else {
                    1.05
                }
            }
            Road::Street => 1.05,
            Road::Quiet => 1.2,
            Road::Service => {
                if i.minor {
                    2.5
                } else {
                    1.4
                }
            }
            Road::Pedestrian => {
                if allowed {
                    1.5
                } else {
                    4.0
                }
            }
            Road::Cycleway => {
                if paved || gravel {
                    0.85
                } else {
                    0.95
                }
            }
            Road::Track if gravel => 0.75,
            Road::Track => {
                if paved {
                    1.1
                } else {
                    5.0
                }
            }
            Road::Path if gravel => {
                if allowed {
                    0.85
                } else {
                    1.3
                }
            }
            Road::Path => {
                if paved && allowed {
                    1.1
                } else {
                    6.0
                }
            }
            Road::Bridleway => {
                if gravel {
                    1.2
                } else {
                    6.0
                }
            }
            Road::Footway if allowed => 1.4,
            // Carried or pushed, only to get across.
            Road::Footway => 6.0,
            Road::Steps if self.no_steps => return None,
            Road::Steps => 8.0,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::{town, T};

    fn costs(class: &str, p: &Profile) -> [Option<f32>; 2] {
        let f = town(&[(class, "", &[(1000, 1000), (2000, 1000)])]);
        let g = Graph::new(&[(T, &f)]);
        let long = g.edges[0].meters;
        [true, false].map(|forward| p.cost(&g, 0, forward).map(|c| c / long))
    }

    #[test]
    fn each_mode_has_its_ways() {
        let (run, ride, gravel) = (Profile::new(Mode::Run), Profile::new(Mode::Ride), Profile::new(Mode::Gravel));
        assert_eq!(costs("motorway", &run), [None, None]);
        assert!(
            costs("path", &run)[0] < costs("minor", &run)[0] && costs("minor", &run)[0] < costs("primary", &run)[0]
        );
        assert_eq!(costs("minor private", &run), [None, None]);
        assert!(costs("minor oneway", &run)[1].is_some());
        assert!(costs("minor oneway", &ride)[0].is_some() && costs("minor oneway", &ride)[1].is_none());
        assert!(costs("track", &ride)[0] > costs("secondary", &ride)[0]);
        assert!(costs("track", &gravel)[0] < costs("tertiary", &gravel)[0]);
        assert_eq!(costs("steps", &Profile { no_steps: true, ..run }), [None, None]);
        assert_eq!(Mode::for_sport(Sport::MountainBike), Mode::Gravel);
        assert_eq!(Mode::for_sport(Sport::Treadmill), Mode::Run);
    }

    #[test]
    fn wishes_change_the_cost() {
        let run = Profile::new(Mode::Run);
        let short = Profile { quiet: 0.0, green: 0.0, ..run };
        assert_eq!(costs("primary", &short)[0], Some(1.0));
        let trail = Profile { ground: Ground::Trail, ..run };
        assert!(costs("path unpaved", &trail)[0] < costs("path unpaved", &run)[0]);
        assert!(costs("minor", &trail)[0] > costs("minor", &run)[0]);
    }
}
