// SPDX-License-Identifier: Apache-2.0
//! Draws one view of the map into a folder: `map.html` with one picture that holds everything, and
//! `still.png` without names.
//!
//!     cargo run --release -p paceborne-map --example view -- DIR LAT LON ZOOM [dark] [offline] [size=390x844]
//!
//! Without `offline` it asks the map server for what is not in DIR yet.

use paceborne_core::geo::Pos;
use paceborne_map::{style::css, Camera, Http, Look, Maps, Settings, Theme, View};
use std::{path::Path, sync::Arc, time::Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, lat, lon, zoom, flags @ ..] = &args[..] else {
        eprintln!("DIR LAT LON ZOOM [dark] [offline] [size=390x844]");
        std::process::exit(2);
    };
    let number = |s: &str| s.parse::<f64>().expect("a number");
    let has = |flag: &str| flags.iter().any(|f| f == flag);
    let size = flags.iter().find_map(|f| f.strip_prefix("size=")?.split_once('x'));
    let (wide, high) = size.map_or((390.0, 844.0), |(w, h)| (number(w), number(h)));
    let dir = Path::new(dir);
    let settings = Settings { online: !has("offline"), ..Settings::default() };
    let maps = Maps::open(dir, settings, Arc::new(Http::default())).expect("the cache");
    let theme = if has("dark") { Theme::Dark } else { Theme::Light };
    let camera = Camera::new(Pos::new(number(lat), number(lon)), number(zoom), wide, high);

    let mut view = View::new(camera, Look { theme, ..Look::default() });
    view.scale = true;
    let clock = Instant::now();
    let frame = maps.frame(&view);
    println!("{} tiles, names in {:.0?}", frame.tiles.len(), clock.elapsed());
    let clock = Instant::now();
    let (svg, missing) = maps.svg(&frame);
    println!(
        "{} kB in {:.0?}{}",
        svg.len() / 1000,
        clock.elapsed(),
        missing.map_or_else(String::new, |m| format!(", {m}"))
    );
    let page = format!(
        "<!doctype html><meta charset=utf-8><style>body{{margin:0;background:{}}}svg{{display:block}}</style>{svg}",
        css(theme.palette().land),
    );
    std::fs::write(dir.join("map.html"), page).expect("the page");
    let clock = Instant::now();
    let still = maps.still(&frame, 0.5).0.png();
    println!("a small picture of {} kB in {:.0?}", still.len() / 1000, clock.elapsed());
    std::fs::write(dir.join("still.png"), still).expect("the picture");
}
