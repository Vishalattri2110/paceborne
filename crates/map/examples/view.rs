// SPDX-License-Identifier: Apache-2.0
//! Draws one view of the map into a folder: `map.html` with the tiles beside it.
//!
//!     cargo run --release -p paceborne-map --example view -- DIR LAT LON ZOOM [dark] [offline]
//!
//! Without `offline` it asks the map server for what is not in DIR yet.

use paceborne_core::geo::Pos;
use paceborne_map::{labels::svg, style::css, Camera, Http, Look, Maps, Settings, Theme};
use std::{fmt::Write as _, path::Path, sync::Arc, time::Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, lat, lon, zoom, flags @ ..] = &args[..] else {
        eprintln!("DIR LAT LON ZOOM [dark] [offline]");
        std::process::exit(2);
    };
    let number = |s: &String| s.parse::<f64>().expect("a number");
    let has = |flag: &str| flags.iter().any(|f| f == flag);
    let dir = Path::new(dir);
    let settings = Settings { online: !has("offline"), ..Settings::default() };
    let maps = Maps::open(dir, settings, Arc::new(Http::default())).expect("the cache");
    let theme = if has("dark") { Theme::Dark } else { Theme::Light };
    let look = Look { theme, ..Look::default() };
    let camera = Camera::new(Pos::new(number(lat), number(lon)), number(zoom), 393.0, 700.0);

    let mut html = format!(
        "<!doctype html><meta charset=utf-8><style>body{{margin:0;background:{}}}
         #map{{position:relative;width:{}px;height:{}px;overflow:hidden}} img{{position:absolute}}</style><div id=map>",
        css(theme.palette().land),
        camera.width,
        camera.height,
    );
    for t in camera.visible(0.0) {
        let from = Instant::now();
        let drawn = maps.picture(t.tile, &look);
        let ms = from.elapsed().as_secs_f64() * 1000.0;
        let name = format!("{}-{}-{}-{theme:?}.png", t.tile.z, t.tile.x, t.tile.y);
        std::fs::write(dir.join(&name), &*drawn.png).expect("a tile");
        let missing = drawn.missing.map_or_else(String::new, |m| format!(", {m}"));
        println!("{name}: {ms:.0} ms, {} kB{missing}", drawn.png.len() / 1000);
        let _ = write!(html, "<img src={name} style='left:{}px;top:{}px;width:{}px'>", t.left, t.top, t.side);
    }
    let labels = maps.labels(&camera, theme, &[], 0.0);
    let credits: Vec<String> = maps.credits().into_iter().map(|c| c.text).collect();
    let _ = write!(
        html,
        "<svg width={} height={} style='position:absolute;font-family:Inter,system-ui,sans-serif'>{}
         <text x=386 y=692 font-size=9 text-anchor=end fill='{}'>{}</text></svg></div>",
        camera.width,
        camera.height,
        svg(&labels, theme, "m"),
        css(theme.palette().soft_ink),
        credits.join(" · "),
    );
    std::fs::write(dir.join("map.html"), html).expect("the page");
}
