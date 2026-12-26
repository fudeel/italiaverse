//! Weather and life on the map. Fog, rain and snow lie where the rules say so, smoke rises
//! where armies fight, very happy towns celebrate with yachts, balloons and fireworks, and districts full of
//! army works sit under smog. The textures come from the renderer in `models.rs`. The markup
//! depends only on slow state, never on the minute, so the browser keeps every animation
//! running between updates.
use super::{
    App, attr, html,
    map::{PALETTE, path},
};
use crate::areas::contains;
use crate::geo::{Point, World, distance, project};
use crate::weather::Weather;
use std::fmt::Write;

/// Happiness at which a province celebrates, and at which hot-air balloons rise too.
pub const FESTIVE: u32 = 85;
pub const JUBILANT: u32 = 92;
/// Army building levels in one province that make it an industrial district, and a choking one.
pub const SMOGGY: u32 = 4;
pub const CHOKING: u32 = 8;
const FIREWORKS: [&str; 6] = [
    "#ffd35c", "#ff5d7a", "#7ad7ff", "#b98cff", "#7dffb0", "#ff9e4a",
];

/// Deterministic scatter for delays and offsets.
fn noise(seed: u64) -> f32 {
    let mut h = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The countries around Italy.
pub fn abroad() -> Vec<Vec<Point>> {
    serde_json::from_str::<Vec<Vec<[f32; 2]>>>(include_str!("../../data/land.json"))
        .unwrap()
        .into_iter()
        .map(|r| {
            r.iter()
                .map(|[a, b]| project(a / 1000., b / 1000.))
                .collect()
        })
        .collect()
}
/// Sea spots near each province seat where yachts can anchor, nearest first. A spot lies
/// just off a coast and outside Italy and the surrounding countries.
pub fn marinas(w: &World) -> Vec<Vec<Point>> {
    let foreign = abroad();
    let rings: Vec<Vec<Vec<Point>>> = w
        .places
        .iter()
        .map(|p| p.rings.iter().map(|r| w.ring(r)).collect())
        .collect();
    let bounds = |r: &[Point]| {
        r.iter()
            .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| {
                (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
            })
    };
    let boxes: Vec<_> = rings
        .iter()
        .map(|rs| rs.iter().map(|r| bounds(r)).collect::<Vec<_>>())
        .collect();
    let land = |p: Point| {
        rings.iter().zip(&boxes).any(|(rs, bs)| {
            rs.iter().zip(bs).any(|(r, b)| {
                p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3 && contains(r, p)
            })
        }) || foreign.iter().any(|r| contains(r, p))
    };
    let mut spots = vec![vec![]; w.places.len()];
    for arc in w.arcs.iter().filter(|a| a.sides.len() == 1) {
        let i = arc.sides[0];
        for k in (0..arc.points.len().saturating_sub(1)).step_by(5) {
            let (p, q) = (arc.points[k], arc.points[k + 1]);
            let len = distance(p, q).max(0.01);
            let (nx, ny) = ((q.1 - p.1) / len, (p.0 - q.0) / len);
            for side in [1., -1.] {
                let at = |d: f32| (p.0 + nx * side * d, p.1 + ny * side * d);
                if !land(at(3.)) && !land(at(7.)) {
                    spots[i].push(at(7.));
                    break;
                }
            }
        }
    }
    for (i, list) in spots.iter_mut().enumerate() {
        let seat = w.places[i].seat;
        list.retain(|&p| distance(p, seat) < 40.);
        list.sort_by(|a, b| distance(*a, seat).total_cmp(&distance(*b, seat)));
        let mut kept: Vec<Point> = vec![];
        for &p in list.iter() {
            if kept.len() < 3 && kept.iter().all(|&q| distance(p, q) > 9.) {
                kept.push(p)
            }
        }
        *list = kept;
    }
    spots
}

impl App {
    /// Army building levels in a province. Every plot holds an army building.
    pub fn industry(&self, i: usize) -> u32 {
        self.g.camps[i]
            .plots
            .iter()
            .flatten()
            .map(|b| b.level as u32)
            .sum()
    }
    /// Scale of the effects: `--k` keeps screen pixels, `--u` grows a little as the camera
    /// closes in and `--fx` is both, for effects with a place of their own.
    pub fn fx_scale(&self) {
        let z = self.scale;
        let u = (0.55 + 0.25 * z).min(1.6);
        // Only where they count: the browser works out the style of everything below again.
        let sizes = format!("--k:{:.4};--u:{u:.3};--fx:{:.4}", 1. / z, u / z);
        attr("scenery", "style", &sizes);
        attr("weather", "style", &sizes)
    }
    /// Hour-driven weather only changes attributes, so nothing is rebuilt.
    pub fn weather_clock(&self) {
        let date = self.g.date(self.g.now);
        let hour = date % 1440 / 60;
        attr("weather", "data-clock", &(date % 1440).to_string());
        // Snow lies from November to March.
        let day = (date / 1440).rem_euclid(365) as f32;
        let winter = (1. - (day.min(365. - day) - 45.) / 50.).clamp(0., 1.);
        attr("weather", "data-winter", &format!("{winter:.2}"));
        attr(
            "weather",
            "data-night",
            if !(6..20).contains(&hour) {
                "true"
            } else {
                "false"
            },
        );
    }
    /// The attacker's color marks occupied areas. In the Region view all the land behind a
    /// moving border has the color of whoever holds it.
    pub fn occupation(&self) {
        let mut occupied = String::new();
        if self.layer == 3 {
            for ((p, r), group) in self.frontier.borrow().gains(&self.w, &self.g) {
                let land = self.w.union(group.iter().map(|&j| &self.w.comuni[j]));
                let d: String = land.iter().map(|ring| path(ring, true)).collect();
                write!(occupied,r##"<path class="gain" d="{d}" clip-path="url(#c{p})" fill="{}" fill-rule="evenodd"/>"##,PALETTE[r]).unwrap()
            }
        }
        for s in &self.g.sieges {
            let hue = PALETTE[s.region];
            let p = s.province;
            for &a in &s.path[..s.taken] {
                // A harbor has no land to color.
                if self.w.land(a) {
                    write!(occupied,r##"<use href="#a{a}" clip-path="url(#c{p})" fill="{hue}" fill-opacity=".5"/><use href="#a{a}" clip-path="url(#c{p})" fill="url(#seized)"/>"##).unwrap()
                }
            }
            // Troops that land fight for the town behind the harbor.
            let a = s.area();
            let ground = if self.w.land(a) { a } else { self.w.depot(p) };
            write!(occupied,r##"<use class="contested" href="#a{ground}" clip-path="url(#c{p})" fill="{hue}" fill-opacity=".22" stroke="{hue}"/>"##).unwrap()
        }
        html("occupied", &occupied)
    }
    /// Rebuild the occupied areas, scenery and weather. Unchanged markup is left in place.
    /// The flat map says the same with signs that stand still, without fire and smoke.
    pub fn atmosphere(&self) {
        attr("map", "data-fx", if self.effects { "on" } else { "off" });
        self.weather_clock();
        self.occupation();
        let (mut scenery, mut fog, mut fumes, mut sparks) =
            (String::new(), String::new(), String::new(), String::new());
        // Things beside a town keep their distance from its label in screen pixels.
        let beside = |out: &mut String, (x, y): Point, (dx, dy): Point, body: &str| {
            write!(out,r#"<g transform="translate({x:.1} {y:.1})"><g class="px"><g transform="translate({dx:.0} {dy:.0})"><g class="u">{body}</g></g></g></g>"#).unwrap()
        };
        // The game's weather. The scene draws clouds, rain and snow over every local area of
        // a province, the flat map one sprite at its seat.
        let mut showers = String::new();
        for i in 0..self.w.places.len() {
            let (x, y) = self.at(i);
            let sky = self.g.weather(i, self.g.now);
            if !self.shows(self.w.depot(i)) {
                continue;
            }
            // Gray clouds are for the scene. The flat map only warns of bad weather.
            if sky == Weather::Clear || sky == Weather::Cloudy && !self.solid {
                continue;
            }
            let kind = super::sky::ICONS[sky as usize];
            if !self.solid {
                let sign = format!(
                    r##"<g class="sign" data-sky="{kind}"><circle r="11"/><use class="ico" href="#i-{kind}" x="-7.5" y="-7.5" width="15" height="15"/></g>"##
                );
                // It stands beside the picture of a capital, or beside what a view shows above
                // the other towns. An army carries it on the corner of its own sign.
                let picture =
                    self.layer == 3 && (self.w.places[i].capital() || self.g.is_capital(i));
                let aside = match self.layer {
                    super::TROOPS if self.g.provinces[i].troops > 0 => (25., -44.),
                    _ if picture => (-58., -20.),
                    _ => (-36., -20.),
                };
                beside(&mut showers, (x, y), aside, &sign);
                continue;
            }
            for &a in &self.w.places[i].areas {
                let ((x, y), size) = (self.spot(a), self.w.areas[a].radius().clamp(4., 14.));
                write!(showers,r#"<g data-sky="{kind}" data-size="{size:.1}" transform="translate({x:.1} {y:.1})"/>"#).unwrap()
            }
            if sky == Weather::Cloudy {
                continue;
            }
            if sky != Weather::Fog {
                let sprite = if sky == Weather::Snow {
                    "flakes"
                } else {
                    "drops"
                };
                write!(showers,r##"<g class="fall" data-sky="{kind}" transform="translate({x:.1} {y:.1})"><g style="animation-delay:-{:.1}s"><use href="#w{sprite}"/></g></g>"##,noise(i as u64 * 53) * 2.).unwrap();
                continue;
            }
            let seed = i as u64 * 31;
            let s = 0.34 + noise(seed) * 0.26;
            write!(fog,r##"<g transform="translate({:.1} {:.1})"><g class="drift" style="animation-duration:{:.0}s;animation-delay:-{:.1}s"><use href="#wfog" transform="scale({s:.2} {:.2})"/></g></g>"##,x+(noise(seed+1)-0.5)*18.,y+(noise(seed+2)-0.5)*12.,38.+noise(seed+3)*30.,noise(seed+4)*40.,s*0.8).unwrap();
        }
        for (i, p) in self.g.provinces.iter().enumerate() {
            if !self.shows(self.w.depot(i)) {
                continue;
            }
            let seat = self.at(i);
            let seed = i as u64 * 977;
            let delay = |k: u64| noise(seed + k) * 6.;
            if p.happiness >= FESTIVE {
                // One sign tells it on the flat map.
                if self.solid || p.happiness < JUBILANT {
                    beside(
                        &mut scenery,
                        seat,
                        (-50., -44.),
                        &format!(
                            r##"<g class="float" style="animation-delay:-{:.1}s"><use href="#mballoons" transform="scale(.36)"/></g>"##,
                            delay(1)
                        ),
                    );
                }
                if p.happiness >= JUBILANT {
                    beside(
                        &mut scenery,
                        seat,
                        (52., -58.),
                        &format!(
                            r##"<g class="balloon" style="animation-delay:-{:.1}s"><use href="#mhotair" transform="scale(.44)"/></g>"##,
                            delay(2) * 3.
                        ),
                    );
                }
                let mut shells = String::new();
                for k in 0..if self.solid { 3u64 } else { 0 } {
                    let (dx, dy) = (
                        (noise(seed + 10 + k) - 0.5) * 90.,
                        -62. - noise(seed + 20 + k) * 30.,
                    );
                    let hue = FIREWORKS[((noise(seed + 30 + k) * 6.) as usize).min(5)];
                    let rays: String = (0..16)
                        .map(|j| {
                            let a = j as f32 * std::f32::consts::TAU / 16. + k as f32;
                            let (s, c) = a.sin_cos();
                            format!("M{:.1} {:.1}L{:.1} {:.1}", c * 7., s * 7., c * 34., s * 34.)
                        })
                        .collect();
                    write!(shells,r##"<g transform="translate({dx:.1} {dy:.1})"><g class="burst" style="animation-delay:-{:.2}s"><path d="{rays}" stroke="{hue}"/><circle r="4.5" fill="#fff6d8"/></g></g>"##,k as f32 * 0.93 + delay(40) * 0.3).unwrap();
                }
                beside(&mut sparks, seat, (0., 0.), &shells);
                for (k, &(u, v)) in self.marinas[i]
                    .iter()
                    .take(if self.solid { 2 } else { 0 })
                    .enumerate()
                {
                    let model = if k == 0 { "yacht" } else { "cruiser" };
                    let (u, v) = self.project((u, v));
                    write!(scenery,r##"<g transform="translate({u:.1} {v:.1})"><g class="fx"><g class="bob" style="animation-delay:-{:.1}s"><ellipse rx="22" ry="5" fill="#e9fbff" opacity=".3"/><use href="#m{model}" transform="scale(.4)"/></g></g></g>"##,delay(50 + k as u64)).unwrap();
                }
            }
            let industry = self.industry(i);
            if industry >= SMOGGY {
                let heavy = industry >= CHOKING;
                beside(
                    &mut scenery,
                    seat,
                    (-86., 4.),
                    r##"<use class="model" href="#mworks" transform="scale(.42)"/>"##,
                );
                if !self.solid {
                    continue;
                }
                let haze = if heavy { 0.5 } else { 0.36 };
                write!(fumes,r##"<g transform="translate({:.1} {:.1})"><g class="haze" style="animation-delay:-{:.1}s"><use href="#wsmog" transform="scale({haze} {:.2})"/></g></g>"##,seat.0,seat.1-6.,delay(60),haze*0.7).unwrap();
                let mut stacks = String::new();
                for (k, (cx, cy)) in [(9., -28.), (12., -22.), (18., -20.)]
                    .into_iter()
                    .enumerate()
                    .take(if heavy { 3 } else { 2 })
                {
                    for j in 0..3 {
                        write!(stacks,r##"<g transform="translate({cx} {cy})"><use class="rise fume {}" href="#w{}" style="animation-delay:-{:.2}s"/></g>"##,if heavy { "smog" } else { "" },if heavy { "smog" } else { "ash" },j as f32 * 2.3 + k as f32 * 0.7 + delay(70)).unwrap();
                    }
                }
                beside(&mut fumes, seat, (-86., 4.), &stacks);
            }
        }
        // Smoke rises where armies fight and where they passed.
        let fires = if self.solid { &self.g.sieges[..] } else { &[] };
        for (n, s) in fires.iter().enumerate() {
            for &a in &s.path[..s.taken] {
                let (x, y) = self.spot(a);
                write!(fumes,r##"<g class="smoulder" transform="translate({x:.1} {y:.1})"><g class="fx"><use class="rise" href="#wash" style="animation-delay:-{:.1}s;animation-duration:9s"/></g></g>"##,noise(a as u64) * 9.).unwrap();
            }
            let a = s.area();
            let (x, y) = self.spot(a);
            let seed = n as u64 * 7919 + a as u64;
            write!(
                fumes,
                r#"<g transform="translate({x:.1} {y:.1})"><g class="fx">"#
            )
            .unwrap();
            let (puffs, sprite) = if s.fighting { (6, "smoke") } else { (3, "ash") };
            for k in 0..puffs {
                let dx = (noise(seed + k) - 0.5) * 70.;
                write!(fumes,r##"<g transform="translate({dx:.1} {:.1})"><use class="rise battle" href="#w{sprite}" style="animation-delay:-{:.2}s"/></g>"##,-14. - noise(seed + 9 + k) * 12.,k as f32 * 0.85 + noise(seed + 20 + k)).unwrap();
            }
            // Flames burn either side of the army, clear of its label below.
            for k in 0..if s.fighting { 4 } else { 2 } {
                let side = if k % 2 == 0 { -1. } else { 1. };
                let dx = side * (22. + noise(seed + 40 + k) * 16.);
                write!(fumes,r##"<g transform="translate({dx:.1} {:.1}) scale(.34)"><use class="flame" href="#wfire" style="animation-delay:-{:.2}s"/></g>"##,-2. - noise(seed + 50 + k) * 12.,noise(seed + 60 + k)).unwrap();
            }
            if s.fighting {
                for k in 0..5 {
                    let (dx, dy) = (
                        (noise(seed + 70 + k) - 0.5) * 80.,
                        -6. - noise(seed + 80 + k) * 30.,
                    );
                    write!(fumes,r##"<circle class="flash" cx="{dx:.1}" cy="{dy:.1}" r="16" fill="url(#wflash)" style="animation-delay:-{:.2}s"/>"##,noise(seed + 90 + k) * 2.3).unwrap();
                }
            }
            fumes += "</g></g>";
        }
        html("scenery", &scenery);
        html("fog", &fog);
        html("showers", &showers);
        html("fumes", &fumes);
        html("sparks", &sparks);
    }
}
