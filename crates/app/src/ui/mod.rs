// SPDX-License-Identifier: Apache-2.0
pub mod charts;
pub mod icons;
pub mod map;
pub mod parts;

pub const CSS: &str = concat!(
    include_str!("../../assets/app.css"),
    include_str!("../../assets/training.css"),
    include_str!("../../assets/map.css"),
    include_str!("../../assets/daily.css"),
    include_str!("../../assets/data.css"),
    include_str!("../../assets/friends.css")
);
