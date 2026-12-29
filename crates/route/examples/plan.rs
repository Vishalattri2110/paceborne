// SPDX-License-Identifier: Apache-2.0
//! Suggests round trips and draws the best one into a folder: `plan.html` with the map, the route
//! and its cues, and some pictures of a flight along it.
//!
//!     cargo run --release -p paceborne-route --example plan -- DIR LAT LON METERS [dark] [offline] [hike] [ride] [gravel] [grade] [others] [size=390x560]
//!
//! With `to=LAT,LON` it plans the way to that place instead.

use paceborne_core::{
    geo::{Bounds, Pos},
    sport::Sport,
    units::Units,
};
use paceborne_map::{
    fly::Flight, overlay::Shade, style::css, view::Margin, Camera, Http, Look, Maps, Overlay, Settings, Theme, Tone,
    View,
};
use paceborne_route::{
    cues::phrase,
    plan::{area_around, area_for_loops, router, Land},
    Mode, Pace, Profile,
};
use std::{fmt::Write as _, path::Path, sync::Arc, time::Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, lat, lon, meters, flags @ ..] = &args[..] else {
        eprintln!(
            "DIR LAT LON METERS [dark] [offline] [hike] [ride] [gravel] [grade] [others] [size=390x560] [to=LAT,LON]"
        );
        std::process::exit(2);
    };
    let number = |s: &str| s.parse::<f64>().expect("a number");
    let has = |flag: &str| flags.iter().any(|f| f == flag);
    let size = flags.iter().find_map(|f| f.strip_prefix("size=")?.split_once('x'));
    let (wide, high) = size.map_or((390.0, 560.0), |(w, h)| (number(w), number(h)));
    let dir = Path::new(dir);
    let settings = Settings { online: !has("offline"), ..Settings::default() };
    let maps = Maps::open(dir, settings, Arc::new(Http::default())).expect("the cache");
    let theme = if has("dark") { Theme::Dark } else { Theme::Light };
    let (mode, sport) = match () {
        () if has("hike") => (Mode::Hike, Sport::Hike),
        () if has("ride") => (Mode::Ride, Sport::Ride),
        () if has("gravel") => (Mode::Gravel, Sport::GravelRide),
        () => (Mode::Run, Sport::Run),
    };
    let start = Pos::new(number(lat), number(lon));
    let to =
        flags.iter().find_map(|f| f.strip_prefix("to=")?.split_once(',')).map(|t| Pos::new(number(t.0), number(t.1)));

    let clock = Instant::now();
    let area = match to {
        Some(to) => area_around(&[start, to]),
        None => area_for_loops(start, number(meters)),
    };
    let land = Land::load(&maps, area.expect("a place")).expect("the network");
    println!("{} ways between {} nodes in {:.0?}", land.graph.edges.len(), land.graph.node_count(), clock.elapsed());
    if let Some(why) = &land.missing {
        println!("{} tiles are missing: {why}", land.gaps);
    }
    let clock = Instant::now();
    let mut router = router(&land, Profile::new(mode), None);
    let pace = Pace::usual(sport);
    let plans = match to {
        Some(to) => land.route(&maps, &mut router, &[start, to], &pace).map(|p| vec![p]),
        None => land.loops(&maps, &mut router, start, number(meters), 4, &pace),
    }
    .expect("a way");
    println!("{} routes in {:.0?}", plans.len(), clock.elapsed());
    for p in &plans {
        let up = p.profile.as_ref().map_or(0.0, |p| p.up);
        println!(
            "{}: {:.0} m, {up:.0} m up, {:.0} min, score {:.2}, green {:.0} %, paths {:.0} %, busy {:.0} %, {} cues",
            p.course.name,
            p.mix.meters,
            p.seconds / 60.0,
            p.score.unwrap_or_default(),
            p.mix.green / p.mix.meters * 100.0,
            p.mix.paths / p.mix.meters * 100.0,
            p.mix.busy / p.mix.meters * 100.0,
            p.course.cues.len(),
        );
    }
    let plan = &plans[0];
    for c in &plan.course.cues {
        println!("{:>6.0} m  {}", c.dist, phrase(c, None, Units::Metric));
    }

    let line: Vec<Pos> = plan.course.places.iter().map(|p| p.pos).collect();
    let camera = Camera::fit(Bounds::of(line.iter().copied()).expect("a line"), wide, high, Margin::all(40.0), 17.0);
    let mut view = View::new(camera, Look { theme, ..Look::default() });
    view.scale = true;
    for other in plans.iter().skip(1).filter(|_| has("others")) {
        view.overlays.push(Overlay::route(other.course.places.iter().map(|p| p.pos), Tone::Quiet));
    }
    let slope = |dist| plan.profile.as_ref().map(|p| p.slope(dist));
    view.overlays.push(if has("grade") {
        let way = plan.course.places.iter().map(|p| (p.pos, slope(p.dist))).collect();
        Overlay::Shaded { way, shade: Shade::Slope }
    } else {
        Overlay::route(line.iter().copied(), Tone::Strong)
    });
    view.overlays.push(Overlay::Arrows { way: line.iter().copied().collect() });
    view.overlays.push(Overlay::Marks { way: plan.course.places.iter().map(|p| (p.pos, p.dist)).collect() });
    let frame = maps.frame(&view);
    let mut html = format!(
        "<!doctype html><meta charset=utf-8><style>body{{margin:0;background:{};width:{wide}px}}svg{{display:block}}</style>{}",
        css(theme.palette().land),
        maps.svg(&frame).0,
    );
    std::fs::write(dir.join("still.png"), maps.still(&frame, 0.5).0.png()).expect("the picture");
    if let Some(p) = &plan.profile {
        let long = p.heights[p.heights.len() - 1].0;
        let room = (p.high - p.low).max(20.0);
        let mut path = String::from("M0 80");
        for (d, h) in &p.heights {
            let _ = write!(path, "L{:.1} {:.1}", d / long * wide, 72.0 - (h - p.low) / room * 60.0);
        }
        let _ = write!(html, "<svg width={wide} height=80><path d='{path}L{wide} 80Z' fill='#137a68' /></svg>");
    }
    if let Some(flight) = Flight::new(&line) {
        let clock = Instant::now();
        let (ground, _) = maps.ground(flight.area(), theme, 240);
        println!("ground in {:.0?}", clock.elapsed());
        for i in 0..4 {
            let clock = Instant::now();
            let frame = ground.frame(&flight, 0.08 + 0.28 * f64::from(i), 786, 440);
            println!("frame in {:.0?}", clock.elapsed());
            std::fs::write(dir.join(format!("fly{i}.png")), frame.png()).expect("a frame");
            let _ = write!(html, "<img src=fly{i}.png width={wide} style='display:block'>");
        }
    }
    std::fs::write(dir.join("plan.html"), html).expect("the page");
}
