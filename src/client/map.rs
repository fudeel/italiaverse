use super::{
    App, art, attr,
    command::Source,
    flat, good, ground, html,
    hud::{self, TROOPS},
    models,
    works::Building,
};
use crate::camp::{Army, MODELS, SCHOOL, count, main_unit};
use crate::{
    areas::{Ground, Way},
    game::*,
    geo::*,
    harbor::{Phase, Raid},
};
use std::fmt::Write;
pub const PALETTE: [&str; 20] = [
    "#96b2ce", "#d4b8db", "#deb26e", "#86b496", "#d09280", "#c9a7ba", "#a9cd95", "#da8a61",
    "#dfaf57", "#a299ce", "#7ab0c9", "#349971", "#d57966", "#afc77a", "#e2b85c", "#85b2a1",
    "#c297b8", "#bb7967", "#c19ac7", "#82b6a2",
];
/// Closest the camera comes, in pixels per map unit (about one kilometre). Close enough to
/// read the names of the smallest comuni.
pub const CLOSEST: f32 = 24.;
/// Pixels between the troops of different governments at one place.
const GUEST_STEP: f32 = 40.;
/// How far the flat map is drawn beyond every edge of the stage, in pixels. `#ink` in
/// `style.css` is larger by the same.
const RIM: f32 = 256.;
pub(super) fn path(points: &[Point], close: bool) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        write!(d, "{}{:.2},{:.2}", if i == 0 { "M" } else { " " }, x, y).unwrap()
    }
    if close {
        d.push('Z')
    }
    d
}
fn hue(v: u32) -> &'static str {
    match v {
        0..=24 => "#d94564",
        25..=49 => "#fa9478",
        50..=64 => "#8daec5",
        65..=79 => "#40c9a3",
        _ => "#119477",
    }
}
// Settlement scale depends on rank and population. Selection affects the label only.
pub(super) fn settlement(p: &crate::geo::Place) -> &'static str {
    match p.code.as_str() {
        "RM" => "rome",
        "MI" | "TO" | "NA" | "PA" | "GE" | "BO" | "FI" | "BA" | "VE" => "town",
        _ => "suburb",
    }
}
fn city_scale(p: &crate::geo::Place, population: u32, z: f32) -> f32 {
    let mass = (population as f32 / 10.).min(1.).sqrt();
    let base = match p.code.as_str() {
        "RM" => 0.53,
        "MI" | "TO" | "NA" => 0.46,
        _ if p.capital() => 0.36,
        _ => 0.20,
    };
    (base + 0.09 * mass) * (0.78 + z * 0.08).min(1.09)
}
fn opinion_color(v: i16) -> &'static str {
    match v {
        ..=-50 => "#b52f4a",
        -49..=-30 => "#ec5b60",
        -29..=-10 => "#fa937e",
        -9..=9 => "#92999e",
        10..=29 => "#78d8ac",
        30..=59 => "#26c090",
        _ => "#099577",
    }
}
/// The land of regions whose books are closed to the player.
const UNREAD: &str = "#4c6074";
/// The fixed facts the 3D scene is planted from: towns, volcanoes and rivers.
fn backdrop(w: &World) {
    let round = |v: f32| (v * 100.).round() / 100.;
    let towns: Vec<_> = w
        .places
        .iter()
        .enumerate()
        .map(|(i, p)| {
            serde_json::json!({
                "x": round(p.seat.0),
                "z": round(p.seat.1),
                "r": round(w.town_radius(i)),
                "capital": p.capital(),
                "landmark": super::props::landmark(&p.code),
            })
        })
        .collect();
    let volcanoes = [project(14.43, 40.82), project(15., 37.75)];
    let buoys: Vec<_> = w
        .areas
        .iter()
        .filter(|a| a.ground == Ground::Sea)
        .map(|a| (round(a.center.0), round(a.center.1)))
        .collect();
    let places = serde_json::json!({
        "towns": towns, "volcanoes": volcanoes, "buoys": buoys
    });
    attr("world", "data-places", &places.to_string());
    let rivers: Vec<_> = rivers()
        .iter()
        .map(|r| {
            let points: Vec<_> = r.points.iter().map(|p| (round(p.0), round(p.1))).collect();
            let width: Vec<_> = r.width.iter().map(|&v| round(v)).collect();
            serde_json::json!({"points": points, "width": width})
        })
        .collect();
    attr(
        "world",
        "data-rivers",
        &serde_json::Value::from(rivers).to_string(),
    );
}
pub fn init(w: &World) {
    backdrop(w);
    // The board carries all layers of the flat map, so that they move as one picture.
    let mut s = String::from(
        r##"<div id="board"><div id="paper"></div><div id="ink"><svg id="atlas" xmlns="http://www.w3.org/2000/svg"><defs>"##,
    );
    s += r#"<g id="figures"></g>"#;
    for (i, p) in w.places.iter().enumerate() {
        let mut d = String::new();
        for ring in &p.rings {
            d += &path(&w.ring(ring), true)
        }
        write!(
            s,
            r##"<path id="p{i}" vector-effect="non-scaling-stroke" fill-rule="evenodd" d="{d}"/><clipPath id="c{i}"><use href="#p{i}" clip-rule="evenodd"/></clipPath>"##
        )
        .unwrap()
    }
    // Voronoi cells stand in for the local areas until the municipalities load.
    s += r#"<g id="shapes">"#;
    for (k, a) in w.areas.iter().enumerate().filter(|(k, _)| w.land(*k)) {
        write!(s, r#"<path id="a{k}" d="{}"/>"#, path(&a.cell, true)).unwrap()
    }
    s += "</g>";
    for (key, hue) in [
        ("granted", "#7dffc4"),
        ("closed", "#ff6b6b"),
        ("seized", "#fff3d6"),
    ] {
        write!(s, r##"<pattern id="{key}" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V5" stroke="{hue}" stroke-width="1.8" opacity=".75"/></pattern>"##).unwrap()
    }
    // The local areas in sight, filled in by `veil`.
    s += r##"<clipPath id="seen"></clipPath><pattern id="grid" width="72" height="72" patternUnits="userSpaceOnUse"><path d="M72 0H0V72" fill="none" stroke="#88ceec" opacity=".16" stroke-width=".42"/></pattern></defs><g id="plane"><g id="base"></g>"##;
    for (x, y, a, name) in [
        (191, -118, 28, "Mare Adriatico"),
        (-68, 142, 14, "Mar Tirreno"),
        (-236, -223, -15, "Mar Ligure"),
        (381, 291, -28, "Mar Ionio"),
        (-284, -19, 79, "Corsica"),
    ] {
        write!(
            s,
            r#"<text class="sea" transform="translate({x} {y}) rotate({a})">{name}</text>"#
        )
        .unwrap()
    }
    // Roads are static. Text stays upright as the camera turns.
    let (mut roads, mut lanes, mut buoys) = (String::new(), String::new(), String::new());
    for (k, a) in w.areas.iter().enumerate() {
        for r in a.roads.iter().filter(|r| r.to > k) {
            let leg = path(&[a.center, w.areas[r.to].center], false);
            match r.way {
                Way::Road => roads += &leg,
                Way::Retired => (),
                _ => lanes += &leg,
            }
        }
        if a.ground == Ground::Sea {
            write!(buoys, "M{:.2} {:.2}h.01", a.center.0, a.center.1).unwrap()
        }
    }
    write!(s, r##"<g id="provinces"></g><g id="passage"></g><g id="occupied"></g><g id="outlines"></g><g id="roads"><path id="roadbed" clip-path="url(#seen)" d="{roads}" stroke="#0b2233" stroke-width="2.6"/><path id="roadway" clip-path="url(#seen)" d="{roads}" stroke="#f3dfae" stroke-width="1.1"/><path d="{buoys}" stroke="#ffd98a" stroke-width="5"/><path d="{lanes}" stroke="#9fdcff" stroke-width="1.3" stroke-dasharray="5 4"/></g><g id="veil"></g><g id="closures"></g><g id="borders"></g><g id="selection"></g></g><g id="areanames"></g><g id="scenery"></g><g id="labels"></g><g id="route"></g><g id="commerce"></g><g id="movement"></g></svg>"##).unwrap();
    // Weather floats above the map in a layer of its own, so its animations repaint only it.
    write!(s, r##"<svg id="weather" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><defs><g id="puffs"></g><path id="wdrops" d="M-15 -14l-2 6M-5 -9l-2 6M6 -15l-2 6M15 -8l-2 6M-11 1l-2 6M1 3l-2 6M11 4l-2 6" stroke="#cfe6ff" stroke-width="1.1" stroke-linecap="round"/><path id="wflakes" d="M-15 -13h.1M-5 -8h.1M6 -14h.1M15 -7h.1M-11 1h.1M1 4h.1M11 5h.1" stroke="#fff" stroke-width="2.6" stroke-linecap="round"/><radialGradient id="wflash"><stop offset="0" stop-color="#fff7c2"/><stop offset=".35" stop-color="#ffb43d" stop-opacity=".9"/><stop offset="1" stop-color="#ff5a1f" stop-opacity="0"/></radialGradient></defs><g id="fog"></g><g id="showers"></g><g id="fumes"></g><g id="sparks"></g></svg></div></div><script type="application/json" id="chart"></script>"##).unwrap();
    html("map", &s)
}
/// Put the pictures and the ground of one view into the map. In 3D these are the rendered models
/// and the relief, which also stand in for the scene without WebGL. The page asks for the image
/// of the relief only then, because it is large. The 2D map has flat signs and a drawn ground,
/// so that a small device neither renders models nor loads large images.
pub fn dress(w: &World, plain: bool) {
    if plain {
        html("figures", &flat::definitions());
        html("puffs", "");
        return ground::lay(true);
    }
    ground::lay(false);
    html("figures", &models::definitions());
    html("puffs", &models::sprites());
    let mut shores = String::new();
    for arc in w.arcs.iter().filter(|a| a.sides.len() == 1) {
        shores += &path(&arc.points, false);
        for (x, y) in arc.points.iter().rev() {
            write!(shores, "L{x:.2},{:.2}", y + 5.).unwrap()
        }
        shores.push('Z')
    }
    html(
        "base",
        &format!(
            r##"<image id="relief" x="-1000" y="-850" width="2000" height="1700" data-src="/relief.png"/><rect x="-1000" y="-850" width="2000" height="1700" fill="url(#grid)"/><path class="shelf" d="{shores}" fill="#173448" stroke="#22475b" stroke-width=".5"/>"##
        ),
    )
}
/// The tick on whatever is selected, so that nobody has to guess.
const TICK: &str = r##"<g class="tick"><circle r="9"/><path d="M-4 .2L-1.2 3.2L4.4 -3.2"/></g>"##;
/// The lines of the player's troops: green where they only march, orange where they attack.
pub const MARCH: &str = "#3fe07c";
pub const ASSAULT: &str = "#ff9d2e";
/// The dashes of a way that troops are on or will take.
const DASH: &str = "9 8";
/// The make-up of a force, for the figures that stand for it.
fn squad(army: crate::camp::Army) -> String {
    format!("data-army='{}'", army.map(|n| n.to_string()).join(" "))
}
impl App {
    /// The side of a government: `ours`, `friend` for partners and allies, `foe` at war, and
    /// nothing for everybody else. A marker carries it as `data-side`, on the group right around
    /// its model, and its outline follows on the flat map and in the 3D world.
    pub fn side(&self, r: usize) -> &'static str {
        let me = self.g.region;
        if r == me {
            "ours"
        } else if self.g.friends(r, me) {
            "friend"
        } else if self.g.diplomacy.at_war(r, me) {
            "foe"
        } else {
            ""
        }
    }
    /// The side of whoever holds a building. Only the Region view outlines buildings.
    pub fn built_side(&self, a: usize) -> &'static str {
        if self.layer == 3 {
            self.side(self.g.military_owner(&self.w, a))
        } else {
            ""
        }
    }
    pub fn pitch(&self) -> f32 {
        if self.solid {
            self.elevation.to_radians().sin()
        } else {
            1.
        }
    }
    fn yaw(&self) -> f32 {
        if self.solid { self.bearing } else { 0. }
    }
    /// Orthographic camera shared by terrain, picking, routes and labels.
    pub fn project(&self, (x, y): Point) -> Point {
        let (s, c) = self.yaw().to_radians().sin_cos();
        (x * c - y * s, (x * s + y * c) * self.pitch())
    }
    pub fn unproject(&self, (x, y): Point) -> Point {
        let (s, c) = self.yaw().to_radians().sin_cos();
        let y = y / self.pitch();
        (x * c + y * s, y * c - x * s)
    }
    pub fn orbit(&mut self, angle: f32, tilt: f32) {
        if !self.solid {
            return;
        }
        let focus = self.unproject(self.center);
        self.bearing = (self.bearing + angle).rem_euclid(360.);
        self.elevation = (self.elevation + tilt).clamp(28., 72.);
        self.center = self.project(focus);
        if self.tracking.is_some() {
            self.frame_shipment();
        }
        self.view();
        self.labels();
        self.movement();
        self.atmosphere()
    }
    pub fn at(&self, i: usize) -> Point {
        self.project(self.w.places[i].seat)
    }
    /// Where a town's name and garrison stand: in front of its last houses, so the 3D streets
    /// stay in view. The flat map keeps them at the seat.
    pub fn nameplate(&self, i: usize) -> Point {
        let (x, y) = self.at(i);
        if self.pitch() < 1. && self.scale > 1. {
            let depth = self.w.town_radius(i) * self.pitch() * 0.86;
            (x, y + depth * ((self.scale - 1.) / 0.8).min(1.))
        } else {
            (x, y)
        }
    }
    /// Center of a local area in screen-aligned map coordinates.
    pub fn spot(&self, a: usize) -> Point {
        self.project(self.w.areas[a].center)
    }
    /// The left and the top edge of the stage on the map. Keeps the camera over the map.
    fn corner(&mut self) -> Point {
        let (x, y) = self.center;
        let (fw, fh) = (self.width / self.scale, self.height / self.scale);
        let bound = |start: f32, size: f32, limit: f32| {
            if size > 2. * limit {
                -size * 0.5
            } else {
                start.clamp(-limit, limit - size)
            }
        };
        let (s, c) = self.yaw().to_radians().sin_cos();
        let left = bound(x - fw * self.anchor(), fw, 1000. * c.abs() + 850. * s.abs());
        let top = bound(
            y - fh * self.mid(),
            fh,
            (850. * c.abs() + 1000. * s.abs()) * self.pitch(),
        );
        self.center = (left + fw * self.anchor(), top + fh * self.mid());
        (left, top)
    }
    fn detail(&self) -> u8 {
        match self.scale {
            3.2.. => 2,
            1.25.. => 1,
            _ => 0,
        }
    }
    /// Draw the frame of the map where the camera stands.
    fn lay(&mut self) {
        let (left, top) = self.corner();
        let z = self.scale;
        let rim = if self.solid { 0. } else { RIM / z };
        let frame = format!(
            "{} {} {} {}",
            left - rim,
            top - rim,
            self.width / z + 2. * rim,
            self.height / z + 2. * rim
        );
        attr("atlas", "viewBox", &frame);
        attr("weather", "viewBox", &frame);
        self.laid = (left, top, z);
        attr("board", "style", "");
        // Where the drawn frame lies and what the camera sees, for `web/ground.js`.
        let place = format!("{left} {top} {z}");
        attr("board", "data-laid", &place);
        attr(
            "board",
            "data-camera",
            &format!("{place} {}", self.detail()),
        )
    }
    /// Follow a movement of the player. The browser only moves the finished picture of the flat
    /// map, which a phone does at every frame. `rest` draws what depends on the scale again.
    fn glide(&mut self) {
        if self.solid {
            return self.view();
        }
        let (left, top) = self.corner();
        let (l, t, z) = self.laid;
        let k = self.scale / z;
        let (dx, dy) = ((l - left) * self.scale, (t - top) * self.scale);
        // Drawing the frame again takes a phone some frames. Names may be missing at the edges
        // while two fingers bring the land closer together, but not under one finger.
        let bare = |shift: f32, size: f32| {
            let spare = if k == 1. { 0. } else { size * 0.35 };
            shift - RIM * k > spare || shift + (size + RIM) * k < size - spare
        };
        if bare(dx, self.width) || bare(dy, self.height) {
            return self.lay();
        }
        attr(
            "board",
            "style",
            &format!("transform:translate({dx}px,{dy}px) scale({k})"),
        );
        attr(
            "board",
            "data-camera",
            &format!("{left} {top} {} {}", self.scale, self.detail()),
        )
    }
    pub fn pan(&mut self, x: f32, y: f32) {
        self.center.0 -= x / self.scale;
        self.center.1 -= y / self.scale;
        self.glide()
    }
    /// The flat map stands still again: names and markers return to their own size.
    pub fn rest(&mut self) {
        if self.solid {
            return;
        }
        self.view();
        if self.lettered.get() != self.scale {
            self.labels();
            self.movement()
        }
    }
    pub fn view(&mut self) {
        let yaw = self.yaw();
        let pitch = self.pitch();
        attr(
            "plane",
            "transform",
            &format!("scale(1 {pitch}) rotate({yaw})"),
        );
        attr("stage", "data-bearing", &yaw.to_string());
        attr("stage", "data-pitch", &pitch.to_string());
        attr("needle", "transform", &format!("rotate({yaw} 20 20)"));
        attr(
            "stage",
            "data-tilt",
            if self.solid { "true" } else { "false" },
        );
        attr("game", "data-view", if self.solid { "3d" } else { "2d" });
        self.lay();
        self.fx_scale();
        attr("stage", "data-detail", &self.detail().to_string())
    }
    pub fn anchor(&self) -> f32 {
        0.5
    }
    pub fn mid(&self) -> f32 {
        0.5
    }
    pub fn fit_scale(&self) -> f32 {
        ((self.height - 118.) / (1190. * self.pitch()))
            .min((self.width - 60.) / 945.)
            .max(0.15)
    }
    pub fn min_scale(&self) -> f32 {
        (self.width / 1940.)
            .max(self.height / (1680. * self.pitch()))
            .min(self.fit_scale())
            .max(0.15)
    }
    pub fn focus(&mut self, id: usize) {
        self.center = self.at(id);
        self.scale = if self.width < 800. {
            1.63
        } else {
            (self.height / 360.).clamp(1.82, 2.85).max(self.min_scale())
        };
        self.center.1 -= 10.;
    }
    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        let z = (self.scale * factor).clamp(self.min_scale(), CLOSEST);
        let q = 1. / self.scale - 1. / z;
        self.center.0 += (x - self.width * self.anchor()) * q;
        self.center.1 += (y - self.height * self.mid()) * q;
        self.scale = z;
        if !self.solid {
            return self.glide();
        }
        self.view();
        self.labels();
        self.movement();
    }
    pub fn land(&self) {
        let mut s = String::new();
        for (i, p) in self.g.provinces.iter().enumerate() {
            let mut title = format!("{} · {}", self.w.places[i].name, REGIONS[p.owner]);
            let color = match self.layer {
                // Troops want to know whose land it is, not what people there think.
                0 | TROOPS if self.layer == TROOPS || self.lens == 1 => {
                    let tie = if self.layer == TROOPS {
                        self.footing(p.owner)
                    } else {
                        self.tie(p.owner)
                    };
                    let (_, label, color) = hud::all_ties()[tie];
                    write!(title, " · {label}").unwrap();
                    color
                }
                0 => {
                    let v = self.g.approval(i, self.g.region);
                    write!(
                        title,
                        " · {} {}",
                        if self.g.owns(i) {
                            super::council::mood(v)
                        } else {
                            crate::diplomacy::stance(v)
                        },
                        t!(
                            "map.toward",
                            REGIONS[self.g.region],
                            format_args!("{:+}", v)
                        )
                    )
                    .unwrap();
                    opinion_color(v)
                }
                1 if !self.reads(i) => UNREAD,
                1 if let Some(k) = self.goods => {
                    let v = self.g.daily_net(&self.w, i, k);
                    write!(
                        title,
                        " · {}",
                        t!("map.day", good(k), format_args!("{:+}", v))
                    )
                    .unwrap();
                    opinion_color(v.clamp(-100, 100) as i16)
                }
                1 => hue(p.wealth),
                4 => {
                    let sky = self.g.weather(i, self.g.now);
                    write!(title, " · {}", sky.name()).unwrap();
                    super::sky::TONES[sky as usize]
                }
                2 if self.feels(i) => hue(p.happiness),
                2 => UNREAD,
                _ => PALETTE[p.owner],
            };
            write!(s, r##"<use href="#p{i}" fill="{color}" stroke="#0c3341" stroke-width=".85" vector-effect="non-scaling-stroke" data-action="pick:{i}" data-drop="pick:{i}"><title>{title}</title></use>"##).unwrap()
        }
        html("provinces", &s);
        // Troops may cross these areas.
        let mut rights = String::new();
        if self.layer == TROOPS {
            for p in &self.g.diplomacy.passage {
                if p.guest == self.g.region && self.g.passage_valid(&self.w, p) {
                    let i = self.w.areas[p.area].province;
                    write!(rights, r##"<use href="#a{}" clip-path="url(#c{i})" fill="url(#granted)"><title>{} · {}</title></use>"##, p.area, self.w.areas[p.area].name, t!("map.passage_until", super::date(&self.g, p.until))).unwrap()
                }
            }
            // So may they cross every province that its government opened to them.
            for (i, p) in self.w.places.iter().enumerate() {
                if !self.g.owns(i) && self.gate(i) == Some("unlock") {
                    write!(rights, r##"<use href="#p{i}" clip-path="url(#c{i})" fill="url(#granted)"><title>{} · {}</title></use>"##, p.city(), t!("borders.open_you")).unwrap()
                }
            }
        }
        html("passage", &rights);
        self.borders();
        self.veil();
        let sizes: Vec<String> = self
            .g
            .provinces
            .iter()
            .map(|p| p.population.min(10).to_string())
            .collect();
        attr("world", "data-towns", &sizes.join(","));
    }
    /// The coast and the borders between governments, where `Frontier` shows them now.
    pub fn borders(&self) {
        let mut lines = [String::new(), String::new(), String::new()];
        let mut frontier = self.frontier.borrow_mut();
        let ready = frontier.ready();
        if ready {
            for line in frontier.lines(&self.w, self.g.region) {
                lines[1 + usize::from(line.own)] += &path(&line.points, false)
            }
        }
        for arc in &self.w.arcs {
            let a = &arc.sides;
            if a.is_empty() || ready && a.len() == 2 {
                continue;
            }
            if a.len() == 2 && self.g.provinces[a[0]].owner == self.g.provinces[a[1]].owner {
                continue;
            }
            // Rank 0 is open coast, 1 a border between others, 2 the player's own frontier.
            let layer = if a.len() < 2 {
                0
            } else if a.iter().any(|&i| self.g.owns(i)) {
                2
            } else {
                1
            };
            lines[layer] += &path(&arc.points, false)
        }
        // The Region view is about where a region starts and ends, so its borders are the
        // strongest lines on the map.
        let (widths, colors) = if self.layer == 3 {
            ([1.8, 7.6, 9.2], ["#ebf5ff", "#fffaf0", "#ffe27a"])
        } else {
            ([1.4, 2.4, 4.2], ["#ebf5ff", "#d9f4f6", "#92fff3"])
        };
        let mut b = String::new();
        for (i, line) in lines.iter().enumerate() {
            let (width, color) = (widths[i], colors[i]);
            write!(b, r##"<path d="{line}" stroke="#102c41" stroke-width="{width}"/><path data-rank="{i}" d="{line}" stroke="{color}" stroke-width="{}"/>"##, width*0.43).unwrap()
        }
        html("borders", &b)
    }
    /// Let the borders follow the troops. `jump` shows them in place at once.
    pub fn follow_borders(&self, jump: bool) {
        if self.w.comuni.is_empty() {
            return;
        }
        let moving = {
            let mut frontier = self.frontier.borrow_mut();
            if jump || !frontier.ready() {
                frontier.settle(&self.w, &self.g)
            }
            frontier.moving(&self.w, &self.g)
        };
        attr(
            "stage",
            "data-growing",
            if moving { "true" } else { "false" },
        )
    }
    /// One step of the borders on their way. The bridge asks for the next while some are left.
    pub fn grow(&self) {
        self.frontier.borrow_mut().advance(&self.w, &self.g);
        self.follow_borders(false);
        self.borders();
        self.occupation()
    }
    /// Whether the map shows what stands in a local area. Every view follows the same sight.
    /// The views that compare whole provinces keep the names of towns in the dark, dimmed.
    pub fn shows(&self, a: usize) -> bool {
        self.sight.lit(a)
    }
    /// The land out of sight: the scene and the flat map darken it in every view. Thin lines
    /// part the provinces of one government where the player sees them.
    fn veil(&self) {
        let (mut dark, mut lit) = (String::new(), String::new());
        for (i, p) in self.w.places.iter().enumerate() {
            let seen = p.areas.iter().filter(|&&a| self.shows(a)).count();
            if seen == 0 || seen == p.areas.len() {
                let part = if seen == 0 { &mut dark } else { &mut lit };
                write!(part, r##"<use href="#p{i}"/>"##).unwrap();
                continue;
            }
            for &a in &p.areas {
                let part = if self.sight.lit(a) {
                    &mut lit
                } else {
                    &mut dark
                };
                write!(part, r##"<use href="#a{a}" clip-path="url(#c{i})"/>"##).unwrap()
            }
        }
        let shown = |i: usize| self.w.places[i].areas.iter().any(|&a| self.shows(a));
        let owner = |i: usize| self.g.provinces[i].owner;
        let inner = self.w.arcs.iter().filter(
            |arc| matches!(arc.sides[..], [a, b] if owner(a) == owner(b) && (shown(a) || shown(b))),
        );
        let d: String = inner.map(|arc| path(&arc.points, false)).collect();
        html("outlines", &format!(r#"<path d="{d}"/>"#));
        html("veil", &dark);
        html("seen", &lit)
    }
    pub fn select_border(&self) {
        let i = self.selected;
        let mut s = String::new();
        // Troops are only selected in their own view, and workers in Economy.
        if self.dialog.is_empty() && (self.group.is_some() || count(self.force) > 0) {
            let reach = self.g.reachable(&self.w, i);
            for (j, &open) in reach.iter().enumerate() {
                if j == i {
                    continue;
                }
                if if self.group.is_some() {
                    self.g.owns(j) && self.g.worker_room(j) >= self.qty
                } else {
                    open
                } {
                    // Troops only move to friends, they never attack them.
                    let owner = self.g.provinces[j].owner;
                    let home = self.g.owns(j) || self.g.friends(owner, self.g.region);
                    let hue = if home { "#9af0ca" } else { "#ff9b80" };
                    write!(s, r##"<use href="#p{j}" stroke="{hue}" stroke-width="2.8" vector-effect="non-scaling-stroke" stroke-dasharray="6 3" fill="{hue}" fill-opacity=".17"/>"##).unwrap()
                }
            }
        }
        if self.show && self.node.is_none() {
            write!(s, r##"<use href="#p{i}" stroke="#ffffff" stroke-width="2.6" fill="#bffffb" fill-opacity=".12"/>"##).unwrap()
        }
        html("selection", &s)
    }
    /// The names of the waters, without those that would cover a unit or another name.
    /// Coordinates and exclusions are expressed in zoomed map pixels.
    fn districts(&self, mut boxes: Vec<(f32, f32, f32, f32)>) {
        let z = self.scale;
        if z < 3.2 || self.tracking.is_some() {
            html("areanames", "");
            return;
        }
        let mut names = String::new();
        for (i, area) in self.w.areas.iter().enumerate() {
            // Players choose provinces, so only the waters have names of their own.
            if area.ground != Ground::Sea {
                continue;
            }
            let harbor = self.w.harbor_of(i).and_then(|p| self.harbor_spot(p));
            let (x, y) = harbor.unwrap_or_else(|| self.spot(i));
            let (tx, ty) = (x * z, y * z + 16.);
            let width = area.name.chars().count() as f32 * 5.9;
            if boxes.iter().any(|&(a, b, w, h)| {
                (a - tx).abs() < (w + width) * 0.5 + 4. && (b - ty).abs() < h * 0.5 + 9.
            }) {
                continue;
            }
            boxes.push((tx, ty, width, 15.));
            write!(
                names,
                r#"<text transform="translate({x} {y}) scale({})" y="20">{}</text>"#,
                1. / z,
                area.name
            )
            .unwrap();
        }
        html("areanames", &names)
    }
    fn strategic_labels(&self) {
        let home = self.g.home(&self.w);
        let z = self.scale;
        let mut occupied: Vec<(f32, f32, f32, f32)> = vec![];
        if self.layer == TROOPS {
            for siege in &self.g.sieges {
                let (x, y) = self.spot(siege.area());
                occupied.push((x * z, y * z - 14., 124., 90.));
            }
        }
        let mut camps = String::new();
        let manned = if self.layer == TROOPS {
            self.garrisons(&mut occupied, &mut camps)
        } else {
            vec![]
        };
        let mut markers = String::new();
        let mut names = String::new();
        let mut ids = (0..self.w.places.len()).collect::<Vec<_>>();
        ids.sort_by_key(|&i| {
            (
                i != self.selected,
                i != home,
                !self.g.is_capital(i),
                !self.w.places[i].capital(),
                !self.g.owns(i),
            )
        });
        let tracked = self
            .tracking
            .and_then(|(id, _)| self.g.trade.shipments.iter().find(|s| s.id == id));
        for i in ids {
            let p = &self.w.places[i];
            let city = p.city();
            let (x, y) = self.nameplate(i);
            let province = &self.g.provinces[i];
            let main = self.show && i == self.selected;
            let seat = self.g.is_capital(i);
            let hub = p.capital() || seat;
            let highlight = main || i == home;
            let status = if self.layer == 0 {
                self.g.approval(i, self.g.region) as i64
            } else if self.layer == TROOPS {
                0
            } else if let Some(k) = self.goods {
                self.g.daily_net(&self.w, i, k)
            } else {
                self.g.province_income(i)
            };
            let hue = if self.layer == 0 && status.abs() < 10 {
                "#d5e5f6"
            } else if status < 0 {
                "#ff9b9b"
            } else if status == 0 {
                "#e6f4ff"
            } else {
                "#75f4bc"
            };
            let k = 1. / z;
            let own = if self.g.owns(i) { "#9effef" } else { "#fff" };
            // A town out of sight keeps its name and number, but nobody knows what it built.
            let lit = self.shows(self.w.depot(i));
            let class = if !lit {
                " unseen"
            } else if self.building == Some(Building::Town(i)) {
                " chosen"
            } else {
                ""
            };
            let peek = match self.layer {
                TROOPS => format!(r#"data-peek="city:{i}" data-hold="orders:pick:{i}""#),
                0 => format!(r#"data-peek="city:{i}""#),
                _ if lit => format!(r#"data-peek="town:{i}""#),
                _ => String::new(),
            };
            let group = format!(
                r#"<g class="town{class}" data-action="pick:{i}" data-drop="pick:{i}" {peek} transform="translate({x} {y}) scale({k})">"#
            );
            let tx = x * z;
            let ty = y * z;
            let model = lit
                && z > 1.0
                && tracked.is_none()
                && self.solid
                && self.layer != TROOPS
                && (highlight
                    || (hub && z > 1.05)
                    || (z > 2.65 || (self.layer == 1 && province.civic.market && z > 1.5)));
            let size = city_scale(p, province.population, z);
            let height = if model { 32. + 80. * size } else { 34. };
            let cy = ty + if model { 26. - height * 0.5 } else { 16. };
            // Nobody knows what a town gains whose books are closed.
            let show_score = (z > 1.05 || highlight)
                && match self.layer {
                    TROOPS => false,
                    0 => status != 0,
                    _ => self.reads(i),
                };
            // A star marks the capital of every government.
            let star = if seat { "★ " } else { "" };
            // The Economy view names the good that the number counts.
            let good = self.goods.filter(|_| show_score && self.layer == 1);
            let gap = if good.is_some() { 15. } else { 0. };
            // Otherwise it shows in front of the name what the province makes. The Political view
            // has the border there, where somebody opened or closed it.
            let line = match self.layer {
                0 => self.gate(i),
                1 if self.goods.is_none() && self.reads(i) => {
                    Some(art::GOOD_ICONS[self.g.product(&self.w, i)])
                }
                _ => None,
            };
            let front = if line.is_some() { 17. } else { 0. };
            let width = (city.chars().count() + star.chars().count()) as f32
                * if highlight { 8. } else { 7. }
                + front
                + if show_score { 58. + gap } else { 18. };
            // Among the armies, the player's own towns only have to keep their letters free.
            let tight = self.layer == TROOPS && self.g.owns(i);
            let (across, down) = if tight {
                (width - 26., 12.)
            } else {
                (width + 10., height + 6.)
            };
            let crowded = occupied.iter().any(|&(a, b, w, h)| {
                (a - tx).abs() < (w + across) * 0.5 && (b - cy).abs() < (h + down) * 0.5
            });
            let far = z < 1.08 && !hub && !main && !tight;
            if let Some(s) = tracked
                && s.trip.stops.contains(&self.w.depot(i))
            {
                continue;
            }
            // The troops of a town stand on it. They need no dot of their own.
            if (crowded || far) && manned.contains(&i) {
                continue;
            }
            if crowded || far || (tracked.is_some() && z < 2.8 && !hub) {
                if z > 0.85 || hub {
                    write!(markers, r##"{group}<circle r="3" fill="#102841" stroke="{own}" stroke-width="1.3"/></g>"##).unwrap()
                }
                continue;
            }
            occupied.push((
                tx,
                cy,
                if model { width.max(height) } else { width },
                height,
            ));
            names += &group;
            if model {
                let (key, action) = if self.layer == 0 || !self.reads(i) {
                    (settlement(p), "pick")
                } else {
                    // What the province makes, or the good that the view compares.
                    let good = self.goods.unwrap_or_else(|| self.g.product(&self.w, i));
                    let key = ["farm", "forest", "quarry"].get(good);
                    (*key.unwrap_or(&"works"), "building:town")
                };
                write!(names, r##"<ellipse rx="{}" ry="{}" fill="#0c223d" opacity=".55" stroke="{own}"/><use href="#m{key}" transform="scale({size})" class="model" data-action="{action}:{i}"/>"##, 46.*size, 15.*size).unwrap();
            } else {
                write!(
                    names,
                    r##"<circle r="4" fill="#0c2135" stroke="{own}" stroke-width="2"/>"##
                )
                .unwrap()
            }
            let border = if main { "#8cfff8" } else { "#d9f6ff66" };
            let fill = if main { "#06353f" } else { "#0d2134ea" };
            write!(names, r##"<rect x="{}" y="6" rx="6" width="{width}" height="{}" stroke="{border}" stroke-width="{}" fill="{fill}"/><text x="{}" y="{}" font-size="{}" fill="#f3faff">{star}{city}</text>"##, -width/2., if highlight{26}else{22}, if main{2}else{1}, front/2.+if show_score{-17.-gap/2.}else{0.}, if highlight{24}else{21}, if highlight{14}else{12}).unwrap();
            if let Some(symbol) = line {
                write!(
                    names,
                    r##"<use class="good" href="#i-{symbol}" x="{}" y="{}" width="14" height="14"/>"##,
                    8. - width / 2.,
                    if highlight { 12 } else { 10 }
                )
                .unwrap()
            }
            if show_score {
                let y = if highlight { 23 } else { 21 };
                if let Some(k) = good {
                    write!(
                        names,
                        r##"<use class="good" href="#i-{}" x="{}" y="{}" width="13" height="13"/>"##,
                        art::GOOD_ICONS[k],
                        width / 2. - 53.,
                        y - 11
                    )
                    .unwrap();
                }
                let sign = if status > 0 { "+" } else { "" };
                write!(
                    names,
                    r##"<text x="{}" y="{y}" font-size="12" fill="{hue}">{sign}{status}</text>"##,
                    width / 2. - 20.
                )
                .unwrap();
            }
            names += "</g>";
            if self.layer == 1 && self.g.owns(i) && (z >= 2.6 || main) && tracked.is_none() {
                self.idle_marker(&mut names, &mut occupied, i)
            }
        }
        self.districts(occupied);
        if self.layer == 1 {
            // Under the names, so that every number stays readable.
            self.road_markers(&mut markers);
            self.worksite_markers(&mut markers);
            self.depot_markers(&mut names)
        } else if self.layer == TROOPS {
            self.road_markers(&mut markers);
            self.port_markers(&mut markers)
        }
        html("labels", &(markers + &names + &camps))
    }
    /// Workers of a town without a job, below its name. A click selects them.
    fn idle_marker(&self, s: &mut String, occupied: &mut Vec<(f32, f32, f32, f32)>, i: usize) {
        let n = self.g.camps[i].idle();
        let (x, y) = self.nameplate(i);
        let (tx, ty) = (x * self.scale, y * self.scale + 43.);
        let crowded = |&(a, b, w, h): &(f32, f32, f32, f32)| {
            (a - tx).abs() < (w + 66.) * 0.5 && (b - ty).abs() < (h + 20.) * 0.5
        };
        if n == 0 || i != self.selected && occupied.iter().any(crowded) {
            return;
        }
        occupied.push((tx, ty, 66., 24.));
        let title = t!("map.choose_idle_workers", self.w.places[i].city());
        write!(s, r##"<g class="town" data-drop="pick:{i}" data-action="hands:{i}" transform="translate({x} {y}) scale({}) translate(0 43)"><title>{title}</title><rect x="-32" y="-9" width="64" height="19" rx="5" fill="#203932" stroke="#d4e4ae"/><use href="#mworker" transform="translate(-21 5) scale(.24)"/><text x="9" class="unitcount" y="4">{}</text></g>"##, 1. / self.scale, t!("barracks.idle", n)).unwrap()
    }
    /// The armies at rest, each on its own town, above its name. They come first, so that names
    /// give way to them. Returns the towns with troops on the map.
    fn garrisons(&self, occupied: &mut Vec<(f32, f32, f32, f32)>, s: &mut String) -> Vec<usize> {
        let z = self.scale;
        // Troops at intersections keep their place clear.
        let posts = self.g.network.nodes.iter();
        let posts = posts.filter(|(_, n)| count(n.army) > 0).map(|(&a, _)| a);
        let guests = self.g.network.guests.iter().filter_map(|g| g.junction);
        for a in posts.chain(guests).filter(|&a| self.w.junction(a)) {
            if self.shows(a) {
                let (x, y) = self.spot(a);
                let row = self.g.guests_at(&self.w, a).count() as f32 * GUEST_STEP;
                occupied.push((x * z + row / 2., y * z - 14., 44. + row, 44.))
            }
        }
        let mut order: Vec<usize> = (0..self.w.places.len())
            .filter(|&i| self.g.provinces[i].troops > 0 && self.shows(self.w.depot(i)))
            .collect();
        order.sort_by_key(|&i| (!self.g.owns(i), i != self.selected, !self.g.is_capital(i)));
        let mut shown = vec![];
        for i in order {
            let own = self.g.owns(i);
            let (x, y) = self.nameplate(i);
            let (x, y) = (x * z, y * z);
            let spots = [(0., 0.), (0., -26.), (-46., -4.), (46., -4.), (0., 78.)];
            let free = spots
                .into_iter()
                .take(if own { 5 } else { 1 })
                .find(|(dx, dy)| {
                    !occupied.iter().any(|&(a, b, w, h)| {
                        (a - x - dx).abs() < (w + 54.) / 2.
                            && (b - y - dy + 33.).abs() < (h + 58.) / 2.
                    })
                });
            // The player's own armies are never left out, so they can always be selected.
            let Some((dx, dy)) = free.or(own.then_some((0., 0.))) else {
                continue;
            };
            occupied.push((x + dx, y + dy - 33., 54., 58.));
            shown.push(i);
            self.garrison_marker(s, i, ((x + dx) / z, (y + dy) / z))
        }
        // Guests stand in a row beside the garrison.
        for (i, _) in self.w.places.iter().enumerate() {
            let hall = self.w.depot(i);
            if !self.shows(hall) {
                continue;
            }
            let (x, y) = self.nameplate(i);
            for (k, g) in self.g.guests_at(&self.w, hall).enumerate() {
                let dx = 44. + k as f32 * GUEST_STEP;
                occupied.push((x * z + dx, y * z - 24., 40., 50.));
                write!(s, "<g transform='translate({x} {y}) scale({})'>", 1. / z).unwrap();
                self.camp_marker(s, hall, g.region, g.army, dx);
                *s += "</g>"
            }
        }
        shown
    }
    /// Troops at an intersection, or guests at any place: a small marker beside the others there.
    fn camp_marker(&self, s: &mut String, a: usize, region: usize, army: Army, dx: f32) {
        let mine = region == self.g.region;
        let war = self.layer == TROOPS;
        let i = self.w.areas[a].province;
        let (camp, place) = if self.w.junction(a) {
            (format!("station:{a}"), format!("node:{a}"))
        } else {
            (format!("soldiers:{i}"), format!("pick:{i}"))
        };
        let action = if mine { &camp } else { &place };
        let chosen = war && mine && self.origin() == a && count(self.force) > 0;
        let (class, ring, tick) = if chosen {
            (" chosen", r#"<ellipse class="ring" rx="24" ry="9"/>"#, TICK)
        } else {
            ("", "", "")
        };
        let side = self.side(region);
        // A long press selects the player's troops. At those of others it opens the orders.
        let hold = if mine {
            camp.clone()
        } else {
            format!("orders:{place}")
        };
        let hue = PALETTE[region];
        let model = MODELS[main_unit(army)];
        let men = number(count(army) as i64);
        write!(s, r##"<g class="town camp{class}" data-side="{side}" data-action="{action}" data-hold="{hold}" data-drop="{place}" data-peek="army:{a}:{region}" transform="translate({dx} 0)"><rect class="hit" x="-20" y="-42" width="40" height="56"/><rect class="halo" x="-24" y="-42" width="52" height="60" rx="11"/>{ring}<use href="#m{model}" data-hue="{hue}" style="--hue:{hue}" {} class="model" transform="translate(2 -5) scale(.44)"/><rect x="-17" y="-4" width="34" height="17" rx="6" fill="#163952" stroke="{hue}"/><text y="8.5" class="unitcount">{men}</text><g transform="translate(28 -13)">{tick}</g></g>"##, squad(army)).unwrap()
    }
    fn garrison_marker(&self, s: &mut String, i: usize, (x, y): Point) {
        let own = self.g.owns(i);
        let state = &self.g.provinces[i];
        let camp = &self.g.camps[i];
        let u = main_unit(camp.army);
        let color = PALETTE[state.owner];
        let masked = camp.masked_defense.is_some();
        let force = if masked {
            String::new()
        } else {
            squad(camp.army)
        };
        let (model, lv) = if masked {
            ("rival", "?".to_string())
        } else {
            let level = self.g.levels[state.owner][SCHOOL[u]].to_string();
            (if !own && u == 0 { "rival" } else { MODELS[u] }, level)
        };
        let depot = self.w.depot(i);
        let (action, hold) = if own {
            ("soldiers", "soldiers")
        } else {
            ("pick", "orders:pick")
        };
        let badge = number(state.troops as i64);
        let width = (badge.len() as i32 * 8 + 12).max(44);
        // The army that will march, or the one selected for the next order.
        let chosen = own && self.node.is_none() && i == self.selected && self.column.is_none() && {
            count(self.force) > 0
        };
        let (class, ring, tick) = if chosen {
            (
                " chosen",
                r#"<ellipse class="ring" cy="-8" rx="28" ry="10"/>"#,
                TICK,
            )
        } else {
            ("", "", "")
        };
        let side = self.side(state.owner);
        // The level hangs on the flag, or on the corner of the flat sign.
        let corner = if self.solid { "-12 -58" } else { "-20 -42" };
        write!(s, r##"<g class="town{class}" data-side="{side}" data-action="{action}:{i}" data-hold="{hold}:{i}" data-drop="pick:{i}" data-peek="army:{depot}" transform="translate({x} {y}) scale({})"><rect class="hit" x="-27" y="-62" width="54" height="64"/><rect class="halo" x="-26" y="-50" width="58" height="57" rx="12"/>{ring}<ellipse cy="-8" rx="13" ry="4" fill="#28190c" opacity=".44"/><g class="flag" transform="translate(0 -8)"><path d="M-12 0V-54" stroke="#36251b" stroke-width="2"/><path d="M-12 -53Q-3 -57 11 -51L10 -36Q-1 -42 -12 -38Z" stroke="#cae7ff" stroke-width="1.4" fill="{color}"/></g><use href="#m{model}" data-hue="{color}" style="--hue:{color}" {force} transform="translate(3 -9) scale(.5)" class="model"/><rect x="{}" y="-15" width="{width}" height="17" rx="5" fill="#192528" stroke="#bad6eb"/><text y="-2.5" class="unitcount">{badge}</text><g transform="translate({corner})"><circle r="8" fill="#1e302d" stroke="#bad6eb"/><text y="3.5" class="unitcount">{lv}</text></g><g transform="translate(32 -22)">{tick}</g></g>"##, 1. / self.scale, -width/2).unwrap()
    }
    pub fn labels(&self) {
        self.lettered.set(self.scale);
        attr(
            "stage",
            "data-follow",
            if self.tracking.is_some() {
                "true"
            } else {
                "false"
            },
        );
        if matches!(self.layer, 0 | 1 | TROOPS) {
            return self.strategic_labels();
        }
        let z = self.scale;
        let u = (z / 2.25).clamp(0.75, 1.22);
        let k = u / z;
        let mut s = String::new();
        let mut occupied: Vec<(f32, f32, f32, f32)> = vec![];
        let mut fits = |x: f32, y: f32, w: f32, h: f32, force: bool| {
            if !force
                && occupied.iter().any(|&(a, b, c, d)| {
                    (x - a).abs() < (w + c) / 2. && (y - b).abs() < (h + d) / 2.
                })
            {
                false
            } else {
                occupied.push((x, y, w, h));
                true
            }
        };
        let home = self.g.home(&self.w);
        let mut order: Vec<usize> = (0..self.w.places.len()).collect();
        order.sort_by_key(|&i| {
            let p = &self.w.places[i];
            if i == self.selected {
                0
            } else if i == home {
                1
            } else if self.g.owns(i) {
                2
            } else if p.capital() || self.g.is_capital(i) {
                3
            } else {
                4
            }
        });
        for i in order {
            let lit = self.shows(self.w.depot(i));
            if !lit && self.layer == 3 {
                continue;
            }
            let p = &self.w.places[i];
            let (x, y) = self.nameplate(i);
            let state = &self.g.provinces[i];
            let seat = self.g.is_capital(i);
            let capital = p.capital() || seat;
            let main = i == self.selected && self.show && self.node.is_none();
            let city = p.city();
            let tw =
                (city.chars().count() as f32 * 7.5 + 12.).max(if matches!(self.layer, 2 | 4) {
                    66.
                } else {
                    44.
                });
            let scale = city_scale(p, state.population, z);
            let town = lit && (self.layer == 3 || self.solid) && (capital || main) && z >= 1.02;
            let h = if town {
                scale * 86. + 21.
            } else if matches!(self.layer, 2 | 4) {
                46.
            } else {
                20.
            };
            let dy = if town {
                16. - h * 0.5
            } else if matches!(self.layer, 2 | 4) {
                -4.
            } else {
                7.
            };
            let draw = (main || capital || z >= 1.4)
                && fits(
                    x,
                    y + dy * k,
                    if town { tw.max(scale * 105.) } else { tw } * k,
                    h * k,
                    main,
                );
            if !draw && !capital && z < 1.05 {
                continue;
            }
            let dim = if lit { "" } else { " unseen" };
            let peek = if self.layer == 3 {
                format!("data-peek='city:{i}'")
            } else {
                String::new()
            };
            write!(s, r#"<g class="town{dim}" data-action="pick:{i}" data-drop="pick:{i}" {peek} transform="translate({x} {y}) scale({k})">"#).unwrap();
            if draw && town {
                let model = settlement(p);
                write!(s, r##"<ellipse rx="{}" ry="{}" fill="#39240b" opacity=".42"/><use href="#m{model}" transform="scale({scale})" class="model"/>"##, scale*55., scale*17.).unwrap();
            } else {
                write!(
                    s,
                    r##"<circle r="{}" fill="#0a1c30" stroke="#c2efff" stroke-width="1.25"/>"##,
                    if capital { 4. } else { 2.8 }
                )
                .unwrap();
            }
            if draw {
                if main || i == home {
                    let w = tw + if seat { 23. } else { 10. };
                    write!(s, r##"<g transform="translate(0 11)"><rect x="{}" y="-12" width="{w}" height="25" rx="3" fill="#14222a" stroke="#70d7ff" stroke-width="1.4"/>"##, -w/2.).unwrap();
                    if seat {
                        write!(
                            s,
                            r##"<text x="{}" y="5" font-size="15" fill="#7ddaff">★</text>"##,
                            12. - w / 2.
                        )
                        .unwrap();
                    }
                    write!(
                        s,
                        r#"<text class="primarycity" x="{}" y="5">{city}</text></g>"#,
                        if seat { 8 } else { 0 }
                    )
                    .unwrap();
                } else {
                    write!(
                        s,
                        r#"<text y="{}" class="city {}">{}{city}</text>"#,
                        16,
                        if capital { "big" } else { "" },
                        if seat { "★ " } else { "" }
                    )
                    .unwrap()
                }
            }
            if draw && self.layer == 2 && self.feels(i) {
                let value = format!("{}%", state.happiness);
                let width = (value.len() as i32 * 7 + 14).max(43);
                let dy = if town { -scale * 79. } else { 0. };
                write!(s, r##"<g transform="translate(0 {dy})"><rect x="{}" y="-25" width="{width}" height="18" rx="5" fill="#152331" stroke="#bad6eb"/><text class="unitcount" y="-12">{value}</text></g>"##, -width/2).unwrap()
            }
            if draw && self.layer == 4 {
                let dy = if town { -scale * 42. } else { 0. };
                s += &super::sky::badge(self.g.weather(i, self.g.now), dy)
            }
            s += "</g>"
        }
        for b in &mut occupied {
            *b = (b.0 * z, b.1 * z, b.2 * z, b.3 * z)
        }
        self.districts(occupied);
        if self.layer == 3 || self.placing.is_some() {
            self.road_markers(&mut s)
        }
        if self.layer == 3 {
            self.port_markers(&mut s);
            self.depot_markers(&mut s)
        }
        html("labels", &s)
    }
    /// Whatever is on its way, in the view it belongs to: goods and workers in Economy, envoys
    /// in Political and all that fights in Troops.
    pub fn movement(&self) {
        let mut s = String::new();
        let mut lines = String::new();
        if self.layer == 1 {
            self.freight_map(&mut lines, &mut s);
            self.delivery_markers(&mut lines, &mut s);
            for a in &self.g.parties {
                self.party_marker(&mut s, a)
            }
        }
        for o in self
            .g
            .orders
            .iter()
            .filter(|o| self.layer == hud::view_of(o.kind))
        {
            self.column_marker(&mut s, o)
        }
        if self.layer == TROOPS {
            for siege in &self.g.sieges {
                self.siege_marker(&mut s, siege)
            }
            for raid in &self.g.harbors.raids {
                self.raid_marker(&mut s, raid)
            }
            self.raze_markers(&mut s)
        }
        html("commerce", &lines);
        html("movement", &s);
        self.peek_view();
        self.route_view()
    }
    fn party_marker(&self, s: &mut String, a: &crate::field::Party) {
        let key = format!("worker-{}-{}-{}-{}", a.start, a.end, a.from, a.to);
        let running = self.g.speed > 0;
        let (x, y) = self.at(a.from);
        let (u, v) = self.at(a.to);
        let t = (self.g.now - a.start) as f32 / (a.end - a.start) as f32;
        write!(s, r##"<path class="march lane" d="M{x} {y}L{u} {v}" stroke="#a9f9b9" stroke-width="2" stroke-dasharray=".1 7"/><g class="town" data-action="go:{}" data-peek="crew:{}:{}" data-travel="{key}" data-running="{running}" transform="translate({} {}) scale({})"><use href="#mworker" transform="scale(.56)"/><rect x="-31" y="3" width="62" height="17" rx="8" fill="#153d35"/><text y="15" class="unitcount">{} · {}</text></g>"##, a.to, a.from, a.to, x+(u-x)*t, y+(v-y)*t, 1./self.scale, a.amount, super::duration(a.end-self.g.now)).unwrap()
    }
    /// The sign of something that heads west looks to the left on the flat map.
    pub fn facing(&self, angle: f32) -> &'static str {
        if !self.solid && flat::westward(angle) {
            "-"
        } else {
            ""
        }
    }
    /// Whose way it is: a threat, an attack, a march of the player, their envoys or somebody
    /// else's.
    pub fn march_hue(&self, o: &Order) -> &'static str {
        if self.threatens(o) {
            "#ff6b6b"
        } else if o.kind == Mission::Attack {
            ASSAULT
        } else if o.region == self.g.region {
            if o.kind.armed() { MARCH } else { "#9ff6fc" }
        } else {
            "#cfd8e0"
        }
    }
    /// An attack on the player, or on a place that the player's troops defend with friends.
    fn threatens(&self, o: &Order) -> bool {
        let r = self.g.region;
        o.region != r
            && o.kind == Mission::Attack
            && (o.defender == Some(r) || {
                let to = o.target(&self.w);
                self.g.guests_at(&self.w, to).any(|g| g.region == r)
                    && self.g.opponents(&self.w, to, o.region).contains(&r)
            })
    }
    /// The way ahead of an order: its line, both ends and the heading. Armies follow their road
    /// itinerary. Envoys and older marches arc directly.
    pub fn course(&self, o: &Order) -> (String, Point, Point, f32) {
        let t = o.progress(self.g.now);
        if let Some(trip) = &o.trip {
            let (leg, f) = trip.leg_at(t);
            let (p, r) = self.spot(trip.stops[leg]);
            let (u, v) = self.spot(trip.stops[leg + 1]);
            let here = (p + (u - p) * f, r + (v - r) * f);
            let mut d = format!("M{} {}", here.0, here.1);
            for &k in &trip.stops[leg + 1..] {
                let (u, v) = self.spot(k);
                write!(d, "L{u} {v}").unwrap()
            }
            (
                d,
                here,
                self.spot(*trip.stops.last().unwrap()),
                ((v - r) / self.pitch()).atan2(u - p),
            )
        } else {
            let (x, y) = self.at(o.from);
            let (a, b) = self.at(o.to);
            let mid = distance((x, y), (a, b)) * 0.22;
            (
                format!("M{x} {y}Q{} {} {a} {b}", (x + a) * 0.5, (y + b) * 0.5 - mid),
                (x + (a - x) * t, y + (b - y) * t - 2. * mid * t * (1. - t)),
                (a, b),
                ((b - y - 2. * mid * (1. - 2. * t)) / self.pitch()).atan2(a - x),
            )
        }
    }
    /// The road an attack on a city still has to take behind the border of its province.
    fn beyond(&self, o: &Order) -> Vec<usize> {
        let to = o.target(&self.w);
        let entry = o.trip.as_ref().and_then(|t| t.stops.last().copied());
        match entry {
            Some(a)
                if o.kind == Mission::Attack
                    && !self.w.junction(to)
                    && self.w.areas[a].province == o.to =>
            {
                self.w.invasion(a)
            }
            _ => vec![],
        }
    }
    /// A marching column or envoys, with the way ahead of them.
    fn column_marker(&self, s: &mut String, o: &Order) {
        let own = o.region == self.g.region;
        // The way ahead is drawn for the player's troops and for whoever marches on the player.
        // The pointer shows it for everybody else.
        let threat = self.threatens(o);
        let q = 1. / self.scale;
        let color = self.march_hue(o);
        let (mut line, (x, y), (mut a, mut b), angle) = self.course(o);
        // The line of an attack goes on to the city itself.
        for area in self.beyond(o) {
            (a, b) = self.spot(area);
            write!(line, "L{a} {b}").unwrap()
        }
        let chosen = self.column == Some(o.id);
        if own || threat || chosen {
            let width = if chosen { 4. } else { 3. };
            // The scene lays roads on the ground. The selected column's stays on top of it.
            let [bed, lane] = if o.trip.is_some() && !chosen {
                ["class='march'", "class='march lane'"]
            } else {
                [""; 2]
            };
            write!(s, r##"<path {bed} d="{line}" stroke="#0a1c2c" stroke-width="{}" stroke-opacity=".7"/><path {lane} d="{line}" stroke="{color}" stroke-width="{width}" stroke-dasharray="{DASH}"/><circle cx="{a}" cy="{b}" r="{}" fill="none" stroke="{color}" stroke-width="{}"/>"##, width+2., 7.*q, 2.6*q).unwrap()
        }
        if own && !o.then.is_empty() {
            self.chain_line(s, Source::Next(o.id), o.target(&self.w), color, chosen)
        }
        let hue = PALETTE[o.region];
        let mut formation = String::new();
        let mut force = String::new();
        let at_sea = o
            .leg(self.g.now)
            .is_some_and(|([a, b], _)| self.w.ferry(a, b));
        let model = if at_sea {
            "ship"
        } else if o.kind.armed() {
            let u = main_unit(o.army);
            force = squad(o.army);
            for (idx, branch) in (0..o.army.len())
                .filter(|&j| j != u && o.army[j] > 0)
                .take(2)
                .enumerate()
            {
                let dx = if idx == 0 { -28 } else { 28 };
                write!(formation, r##"<use href="#m{}" transform="translate({dx} 0) scale(.5)" class="model aide" data-hue="{hue}" style="--hue:{hue}" data-azimuth="{angle}"/>"##, MODELS[branch]).unwrap()
            }
            MODELS[u]
        } else {
            "envoy"
        };
        let left = super::duration(o.end - self.g.now);
        let label = if o.kind.armed() {
            format!("{} · {left}", number(o.men as i64))
        } else {
            left
        };
        let width = (label.chars().count() as i32 * 7 + 14).max(56);
        let key = format!("mission-{}", o.id);
        let turn = self.facing(angle);
        let running = self.g.speed > 0;
        let (class, ring, tick) = if chosen {
            (
                " chosen",
                r#"<ellipse class="ring" rx="30" ry="11"/>"#,
                TICK,
            )
        } else {
            ("", "", "")
        };
        let side = if o.kind.armed() {
            self.side(o.region)
        } else {
            ""
        };
        // A long press selects them, and then opens their own orders.
        let hold = if own && chosen && o.trip.is_some() {
            "orders:column"
        } else {
            "column"
        };
        write!(s, r##"<g class="town column{class}" data-side="{side}" data-action="column:{}" data-hold="{hold}:{}" data-peek="column:{}" data-travel="{key}" data-running="{running}" transform="translate({x} {y}) scale({q})" aria-label="{} · {}"><rect class="hit" x="-27" y="-46" width="54" height="72"/><rect class="halo" x="-40" y="-57" width="80" height="88" rx="15"/>{ring}<ellipse rx="14" ry="5" fill="#0a1c2c" opacity=".5"/>{formation}<use href="#m{model}" transform="scale({turn}.72 .72)" class="model" data-hue="{hue}" style="--hue:{hue}" {force} data-azimuth="{angle}"/><rect x="{}" y="8" width="{width}" height="18" rx="9" fill="#0d2134" stroke="{color}"/><text class="unitcount" y="21">{label}</text><g transform="translate(40 -14)">{tick}</g></g>"##, o.id, o.id, o.id, REGIONS[o.region], self.order_route(o), -width/2).unwrap()
    }
    /// The steps of a chain after the order under way, each with its number at the end of its
    /// road. The first number stands where the troops are bound now.
    fn chain_line(&self, s: &mut String, source: Source, now: usize, hue: &str, chosen: bool) {
        let Some(ahead) = self.outlook(source) else {
            return;
        };
        let q = 1. / self.scale;
        let width = if chosen { 4. } else { 3. };
        let [bed, lane] = if chosen {
            [""; 2]
        } else {
            ["class='march'", "class='march lane'"]
        };
        // The number of a town stands beside its garrison, that of an intersection on it.
        let beside = |a: usize| {
            let (x, y) = self.spot(a);
            if self.w.junction(a) {
                (x, y)
            } else {
                (x + 36. * q, y - 6. * q)
            }
        };
        let mut flags = vec![(beside(now), hue, 1)];
        for leg in &ahead.legs {
            let mut road = leg.trip.stops.clone();
            let entry = *road.last().unwrap();
            let to = leg.step.to;
            if leg.step.attack
                && !self.w.junction(to)
                && self.w.areas[entry].province == self.w.areas[to].province
            {
                road.extend(self.w.invasion(entry).into_iter().skip(1))
            }
            let points: Vec<Point> = road.iter().map(|&a| self.spot(a)).collect();
            let d = path(&points, false);
            let hue = if leg.step.attack { ASSAULT } else { MARCH };
            write!(s, r##"<path {bed} d="{d}" stroke="#0a1c2c" stroke-width="{}" stroke-opacity=".6"/><path {lane} d="{d}" stroke="{hue}" stroke-width="{width}" stroke-dasharray="{DASH}"/>"##, width + 2.).unwrap();
            flags.push((beside(leg.step.to), hue, leg.index + 2))
        }
        for ((x, y), hue, n) in flags {
            write!(s, r##"<g class="step" transform="translate({x} {y}) scale({q})"><circle r="10" fill="#0a1c2c" stroke="{hue}" stroke-width="2.4"/><text class="unitcount" y="4">{n}</text></g>"##).unwrap()
        }
    }
    /// What a siege is doing, and who fights whom.
    pub fn siege_text(&self, siege: &crate::siege::Siege) -> (String, String) {
        let area = &self.w.areas[siege.area()].name;
        let title = if siege.fighting {
            t!("siege.battle", area)
        } else if siege.waiting() {
            t!("map.vehicles_at_wait_troops", area)
        } else {
            format!(
                "{} · {}",
                t!("map.occupying", area),
                t!("word.of", siege.taken + 1, siege.path.len())
            )
        };
        let detail = format!(
            "{} · {}",
            t!("map.vs", REGIONS[siege.region], REGIONS[siege.defender]),
            t!("barracks.troops", number(siege.men() as i64))
        );
        (title, detail)
    }
    /// The besieging army in the area it fights over, the road still to occupy and the time
    /// left in this stage.
    fn siege_marker(&self, s: &mut String, siege: &crate::siege::Siege) {
        let q = 1. / self.scale;
        let own = siege.region == self.g.region;
        let hue = if siege.fighting || own {
            ASSAULT
        } else {
            "#ffd38a"
        };
        let rest = &siege.path[siege.taken..];
        if rest.len() > 1 {
            let mut d = String::new();
            for (j, &a) in rest.iter().enumerate() {
                let (x, y) = self.spot(a);
                write!(d, "{}{x:.2} {y:.2}", if j == 0 { "M" } else { "L" }).unwrap()
            }
            let (x, y) = self.spot(*rest.last().unwrap());
            write!(s, r##"<path class="march" d="{d}" stroke="#45301c" stroke-width="4"/><path class="march lane" d="{d}" stroke="{hue}" stroke-width="3" stroke-dasharray="{DASH}"/><circle cx="{x}" cy="{y}" r="{}" fill="{hue}"/>"##, 4.*q).unwrap()
        }
        if own && !siege.then.is_empty() {
            let chosen = self.siege == Some(siege.province);
            let seat = self.w.depot(siege.province);
            self.chain_line(s, Source::Siege(siege.province), seat, hue, chosen)
        }
        let (x, y) = self.spot(siege.area());
        let (title, detail) = self.siege_text(siege);
        let left = super::duration(siege.until - self.g.now);
        let label = if siege.fighting {
            format!("{} · {left}", t!("map.battle"))
        } else if siege.waiting() {
            t!("map.needs_infantry").into()
        } else {
            format!("{}/{} · {left}", siege.taken + 1, siege.path.len())
        };
        let width = (label.chars().count() as i32 * 7 + 12).max(64);
        let done = siege.progress(self.g.now) * (width - 4) as f32;
        let model = MODELS[main_unit(siege.army)];
        let force = squad(siege.army);
        let color = PALETTE[siege.region];
        let side = self.side(siege.region);
        let province = siege.province;
        let chosen = self.siege == Some(province);
        let (class, tick) = if chosen { (" chosen", TICK) } else { ("", "") };
        let hold = if own && chosen {
            "orders:siege"
        } else {
            "siege"
        };
        // The scene shows the fight itself, the flat map a sign for it.
        let clash = if siege.fighting && !self.solid {
            r##"<g class="clash" transform="translate(32 -38)"><circle r="12" fill="#c8402f" stroke="#fff" stroke-width="1.7"/><use class="good" href="#i-swords" x="-7.5" y="-7.5" width="15" height="15"/></g>"##
        } else {
            ""
        };
        write!(s, r##"<g class="town siege{class}" data-side="{side}" data-battle="{}" data-foe="{}" data-action="siege:{province}" data-hold="{hold}:{province}" data-peek="siege:{province}" transform="translate({x} {y}) scale({q})" aria-label="{title} · {detail}"><rect class="halo" x="-38" y="-50" width="78" height="80" rx="14"/><ellipse rx="16" ry="5" fill="#2a1a10" opacity=".6"/><g class="flag"><path d="M-14 0V-54" stroke="#36251b" stroke-width="2"/><path d="M-14 -53Q-5 -57 9 -51L8 -36Q-3 -42 -14 -38Z" stroke="#ffe2c2" stroke-width="1.4" fill="{color}"/></g><use href="#m{model}" transform="translate(4 0) scale(.62)" class="model" data-hue="{color}" style="--hue:{color}" {force}/>{clash}<rect x="{}" y="3" width="{width}" height="17" rx="3" fill="#24160f" stroke="{hue}"/><text class="unitcount" y="15">{label}</text><rect x="{}" y="22" width="{}" height="3" rx="1.5" fill="#24160f"/><rect x="{}" y="22" width="{done:.1}" height="3" rx="1.5" fill="{hue}"/><g transform="translate(40 -12)">{tick}</g></g>"##, siege.fighting, PALETTE[siege.defender], -width/2, -width/2+2, width-4, -width/2+2).unwrap()
    }
}

/// Ports and siege ships.
impl App {
    /// Where the harbor of a province is drawn: on its shore, and clear of the name of the city
    /// when the camera is far away.
    pub fn harbor_spot(&self, i: usize) -> Option<Point> {
        let (x, y) = self.spot(self.w.places[i].harbor?);
        let (u, v) = self.at(i);
        let (dx, dy) = (x - u, y - v);
        let length = dx.hypot(dy).max(0.01);
        // The flat sign would cover the name of the town.
        let clear = if self.solid { 46. } else { 66. };
        let out = (clear / self.scale / length - 1.).max(0.);
        Some((x + dx * out, y + dy * out))
    }
    /// Whether siege ships fire at a port or troops tear it down.
    fn attacked(&self, i: usize) -> bool {
        let raids = &self.g.harbors.raids;
        raids
            .iter()
            .any(|x| x.to == i && x.phase == Phase::Shelling)
            || self.g.port(i).is_some_and(|p| p.raze.is_some())
    }
    /// The ports in sight, and the free shores where the player can build one.
    fn shows_port(&self, i: usize) -> bool {
        let Some(h) = self.w.places[i].harbor else {
            return false;
        };
        let port = self.g.port(i);
        let z = self.scale;
        self.placing.is_none()
            && self.tracking.is_none()
            && self.shows(h)
            && (self.show && self.node.is_none() && self.selected == i
                || self.building == Some(Building::Port(i))
                || self.attacked(i)
                || z >= 1.3 && port.is_some()
                || z >= 2.2 && self.g.owns(i))
    }
    fn port_markers(&self, s: &mut String) {
        for i in (0..self.w.places.len()).filter(|&i| self.shows_port(i)) {
            let Some((x, y)) = self.harbor_spot(i) else {
                continue;
            };
            let port = self.g.port(i);
            let class = if self.building == Some(Building::Port(i)) {
                " chosen"
            } else {
                ""
            };
            let model = match port {
                Some(p) if p.standing => "port",
                Some(p) if p.ruined => "ruins",
                _ => "",
            };
            let (u, v) = self.at(i);
            let azimuth = ((y - v) / self.pitch()).atan2(x - u);
            // Selected troops march to the city behind the harbor.
            let action = if self.source().is_some() {
                "pick"
            } else {
                "building:port"
            };
            // A free shore is no building yet.
            let side = if model.is_empty() {
                ""
            } else {
                self.built_side(self.w.depot(i))
            };
            write!(s, r##"<g class="town harbor{class}" data-side="{side}" data-battle="{}" data-action="{action}:{i}" data-drop="pick:{i}" data-peek="port:{i}" transform="translate({x} {y}) scale({})">"##, self.attacked(i), 1./self.scale).unwrap();
            if model.is_empty() {
                let hue = if self.g.owns(i) { "#9fdcff" } else { "#8f9399" };
                write!(s, r##"<circle r="11" fill="#0b2238" stroke="{hue}" stroke-width="1.7"/><use class="good" href="#i-anchor" x="-7" y="-7" width="14" height="14"/>"##).unwrap()
            } else {
                write!(s, r##"<rect class="hit" x="-24" y="-32" width="48" height="42"/><rect class="halo" x="-32" y="-42" width="64" height="58" rx="13"/><use href="#m{model}" class="model" transform="scale(.46)" data-azimuth="{azimuth}"/>"##).unwrap()
            }
            if port.is_some_and(|p| p.job.is_some()) {
                *s += r##"<use href="#mworker" class="model work" transform="translate(19 4) scale(.3)"/>"##
            }
            let ships = port.map_or(0, |p| p.ships);
            if ships > 0 {
                write!(s, r##"<g transform="translate(0 -42)"><rect x="-20" y="-10" width="40" height="18" rx="6" fill="#163952" stroke="#9fdcff"/><use class="good" href="#i-anchor" x="-15" y="-7.5" width="13" height="13"/><text x="8" y="3" class="unitcount">{ships}</text></g>"##).unwrap()
            }
            *s += "</g>"
        }
    }
    /// Siege ships at sea, or off the port they shell.
    fn raid_marker(&self, s: &mut String, raid: &Raid) {
        let q = 1. / self.scale;
        let own = raid.region == self.g.region;
        let threat = raid.defender == self.g.region && raid.phase != Phase::Returning;
        let color = if threat {
            "#ff6b6b"
        } else if own && raid.phase == Phase::Returning {
            MARCH
        } else if own {
            ASSAULT
        } else {
            "#cfd8e0"
        };
        let stops = &raid.trip.stops;
        let firing = raid.phase == Phase::Shelling;
        let ([a, b], f) = raid.leg(self.g.now);
        let from = if firing { stops[stops.len() - 2] } else { a };
        let ((p, r), (u, v)) = (self.spot(from), self.spot(b));
        let (dx, dy) = (u - p, v - r);
        let (x, y) = if firing {
            // They keep off the shore while they fire.
            let back = 62. * q / dx.hypot(dy).max(0.01);
            (u - dx * back, v - dy * back)
        } else {
            (p + dx * f, r + dy * f)
        };
        if (own || threat) && !firing {
            let leg = stops.iter().position(|&k| k == b).unwrap_or(0);
            let mut line = format!("M{x} {y}");
            for &k in &stops[leg..] {
                let (u, v) = self.spot(k);
                write!(line, "L{u} {v}").unwrap()
            }
            write!(s, r##"<path class="march" d="{line}" stroke="#0a1c2c" stroke-width="4.4" stroke-opacity=".7"/><path class="march lane" d="{line}" stroke="{color}" stroke-width="3" stroke-dasharray="{DASH}"/>"##).unwrap()
        }
        let azimuth = (dy / self.pitch()).atan2(dx);
        let turn = self.facing(azimuth);
        let side = self.side(raid.region);
        let label = format!(
            "{} · {}",
            raid.ships,
            super::duration(raid.end - self.g.now)
        );
        let width = (label.chars().count() as i32 * 7 + 14).max(56);
        let travel = if firing {
            String::new()
        } else {
            format!(r#"data-travel="raid-{}""#, raid.id)
        };
        write!(s, r##"<g class="town column" data-side="{side}" data-action="building:port:{}" data-peek="raid:{}" {travel} data-running="{}" transform="translate({x} {y}) scale({q})" aria-label="{} · {}"><rect class="hit" x="-26" y="-40" width="52" height="46"/><rect class="halo" x="-40" y="-48" width="80" height="80" rx="13"/>"##, raid.to, raid.id, self.g.speed>0, REGIONS[raid.region], self.raid_text(raid)).unwrap();
        for (dx, dy) in [(0, 0), (-30, -14), (30, -16)]
            .into_iter()
            .take(raid.ships as usize)
        {
            write!(s, r##"<use href="#msiegeship" class="model" transform="translate({dx} {dy}) scale({turn}.5 .5)" data-azimuth="{azimuth}"/>"##).unwrap()
        }
        write!(s, r##"<rect x="{}" y="8" width="{width}" height="18" rx="9" fill="#0d2134" stroke="{color}"/><text class="unitcount" y="21">{label}</text></g>"##, -width/2).unwrap()
    }
    /// The time left to a port that troops tear down.
    fn raze_markers(&self, s: &mut String) {
        for (&i, port) in &self.g.harbors.ports {
            let (Some(raze), Some((x, y))) = (port.raze, self.harbor_spot(i)) else {
                continue;
            };
            let label = super::duration(raze.end - self.g.now);
            let width = label.chars().count() as i32 * 7 + 34;
            let hue = if raze.region == self.g.region {
                ASSAULT
            } else {
                "#ff6b6b"
            };
            write!(s, r##"<g class="town" data-action="building:port:{i}" data-peek="port:{i}" transform="translate({x} {y}) scale({})"><rect x="{}" y="10" width="{width}" height="18" rx="9" fill="#24160f" stroke="{hue}"/><use class="good" href="#i-swords" x="{}" y="13" width="12" height="12"/><text x="8" class="unitcount" y="23">{label}</text></g>"##, 1./self.scale, -width/2, 7-width/2).unwrap()
        }
    }
}

impl App {
    fn road_markers(&self, s: &mut String) {
        let z = self.scale;
        let armed = self.source().is_some();
        for (a, area) in self.w.areas.iter().enumerate() {
            if !self.w.junction(a) || !self.shows(a) {
                continue;
            }
            let n = self.g.network.nodes.get(&a);
            let own = self.g.owns(area.province);
            let selected = self.node == Some(a);
            let city = self.show && self.node.is_none() && self.selected == area.province;
            // Troops stand in their own view alone. Region has everything that can be built.
            let war = self.layer == TROOPS;
            let region = self.layer == 3;
            let troops = n.filter(|_| war).map_or(0, |n| count(n.army));
            let guests: Vec<_> = if war {
                self.g.guests_at(&self.w, a).collect()
            } else {
                vec![]
            };
            let camped = troops > 0 || !guests.is_empty();
            let camp = &self.g.camps[area.province];
            let mut sites = self.g.sites_at(&self.w, a).into_iter().enumerate();
            let first = sites.find(|&(_, site)| self.concerns(site));
            let job = if region {
                self.g.busy(&self.w, a)
            } else {
                war && n.is_some_and(|n| n.job.is_some())
            };
            let manage = first.is_some() && self.g.controls_site(&self.w, a);
            let plot = camp.sites.iter().position(|&site| site == Some(a));
            let placing = self.placing.is_some();
            let valid = self
                .placing
                .as_ref()
                .is_some_and(|id| own && self.placement_order(a, id).is_ok());
            if placing && !own {
                continue;
            }
            let occupied = first.is_some() || (war || region) && plot.is_some() || camped || job;
            // An empty intersection is only a place to go to. It shows once troops are selected.
            let empty = if war {
                armed && z > 1.3
            } else {
                region && (city || z >= 2.8 || own && z > 1.3)
            };
            if !(placing || occupied || selected || empty) {
                continue;
            }
            let (x, y) = self.spot(a);
            let side = if first.is_some() {
                self.built_side(a)
            } else {
                ""
            };
            let hue = if placing {
                if valid { "#7fffd0" } else { "#8f9399" }
            } else if selected {
                "#ffffff"
            } else if n.is_some_and(|v| v.occupier.is_some()) {
                if self.g.military_owner(&self.w, a) == self.g.region {
                    "#7fffd0"
                } else {
                    "#ff9182"
                }
            } else if manage {
                "#65f6c6"
            } else {
                match side {
                    "friend" => "#3d94ff",
                    "foe" => "#ff403d",
                    _ => "#a7c7ed",
                }
            };
            let radius = if valid || occupied || selected {
                10
            } else if z > 3. || city {
                7
            } else {
                5
            };
            // Buildings show their model. An empty crossing shows that it is free.
            let badge = if placing {
                if valid { "+" } else { "×" }
            } else if job {
                "…"
            } else if first.is_none() && region && (z > 3. || city) && own {
                "+"
            } else {
                ""
            };
            let peek = if placing {
                String::new()
            } else {
                format!("data-peek='node:{a}'")
            };
            let title = if placing {
                format!(
                    "<title>{} · {} · #{a}</title>",
                    area.name,
                    t!("map.road_junction")
                )
            } else {
                String::new()
            };
            let class = match self.building {
                Some(Building::Site(b, _)) if a == b => " chosen",
                _ if selected && self.layer == 3 => " chosen",
                _ => "",
            };
            // The long press opens what can be done here, wherever that is more than to look. In
            // the Region view it always names the intersection first.
            let hold = if manage || camped || region {
                format!("data-hold='orders:node:{a}'")
            } else {
                String::new()
            };
            // In Region the marker as a whole answers only where there is room to build. One that
            // is taken has the same answer on its own shapes.
            let taken = region && (first.is_some() || job);
            let (free, full) = if taken {
                ("", hold.as_str())
            } else {
                (hold.as_str(), "")
            };
            write!(s, r##"<g class="town junction{class}" data-site="{valid}" data-action="node:{a}" data-drop="node:{a}" data-province="{}" {free} {peek} transform="translate({x} {y}) scale({})">{title}<circle class="hit" {full}/><circle class="spot" {full} r="{radius}" fill="#0b2238" stroke="{hue}" stroke-width="1.7"/><text y="3.3" font-size="9" fill="{hue}">{badge}</text>"##, area.province, 1./z).unwrap();
            if (z >= 2.4 || city || selected || manage || war || !side.is_empty())
                && let Some((n, site)) = first
            {
                let model = site.model();
                let offset = if camped { -30 } else { 0 };
                // Selected troops march to the intersection, whatever stands there. A new building
                // finds it taken.
                let open = if armed || placing {
                    String::new()
                } else if self.layer == 3 {
                    // The list of this building, also where others stand at the intersection.
                    format!("data-action='building:site:{a}:{n}' data-hold='orders:site:{a}:{n}'")
                } else {
                    format!("data-action='building:site:{a}:{n}' {hold}")
                };
                let peek = if placing {
                    String::new()
                } else {
                    format!("data-peek='site:{a}:{n}'")
                };
                let class = if self.building == Some(Building::Site(a, n)) {
                    "chosen"
                } else {
                    ""
                };
                write!(s, r##"<g class="{class}" {open} data-side="{side}" {peek} transform="translate({offset} -10)"><rect class="hit" x="-17" y="-27" width="34" height="36"/><rect class="halo" x="-22" y="-32" width="44" height="46" rx="11"/><use href="#m{model}" class="model" transform="scale(.36)"/></g>"##).unwrap()
            }
            if job {
                write!(s, r##"<use href="#mworker" {full} class="model work" transform="translate(17 2) scale(.3)"/>"##).unwrap()
            }
            if camped {
                // They are markers of their own, apart from the building and the crossing.
                let holder = self.g.military_owner(&self.w, a);
                let army = n.filter(|_| troops > 0).map(|n| (holder, n.army));
                let guests = guests.iter().map(|g| (g.region, g.army));
                for (k, (region, army)) in army.into_iter().chain(guests).enumerate() {
                    self.camp_marker(s, a, region, army, k as f32 * GUEST_STEP)
                }
            }
            *s += "</g>"
        }
    }
    fn delivery_markers(&self, lines: &mut String, s: &mut String) {
        for load in &self.g.network.commerce.loads {
            let t = &load.trip;
            let mut d = String::new();
            for (j, &stop) in t.stops.iter().enumerate() {
                let (x, y) = self.spot(stop);
                write!(d, "{}{x} {y}", if j == 0 { "M" } else { "L" }).unwrap()
            }
            let time = (self.g.now - load.start) as f32 / (load.end - load.start) as f32;
            let (leg, f) = t.leg_at(time);
            let (x, y) = self.spot(t.stops[leg]);
            let (u, v) = self.spot(t.stops[leg + 1]);
            let rig = if self.w.ferry(t.stops[leg], t.stops[leg + 1]) {
                4
            } else {
                match load.terms.good {
                    0 => 0,
                    1 => 1,
                    5 => 3,
                    _ => 2,
                }
            };
            let azimuth = ((v - y) / self.pitch()).atan2(u - x);
            let heading = if self.facing(azimuth).is_empty() {
                1
            } else {
                5
            };
            let id = load.id;
            let cargo = crate::logistics::Payment {
                good: Some(load.terms.good),
                amount: load.terms.qty,
            }
            .label();
            let width = cargo.chars().count() * 6 + 16;
            let a = if load.sender == self.g.region {
                load.from
            } else {
                load.terms.to
            };
            write!(lines, r##"<path d="{d}" fill="none" stroke="#7cf7e1" stroke-width="3" stroke-dasharray="2 6" vector-effect="non-scaling-stroke"/>"##).unwrap();
            write!(s, r##"<g class="town vehicle" data-action="{}" data-vehicle="warehouse-{id}" data-running="{}" transform="translate({} {})"><g transform="scale({})"><use href="#rig{rig}-{heading}" class="model" transform="scale(.5)" data-azimuth="{}"/><g transform="translate(0 17)"><rect x="-{}" y="-12" width="{width}" height="17" rx="8" fill="#153d35"/><text class="unitcount">{cargo}</text></g></g></g>"##, self.site_link(a), self.g.speed>0, x+(u-x)*f, y+(v-y)*f, 1./self.scale, azimuth, width / 2).unwrap()
        }
    }
}
