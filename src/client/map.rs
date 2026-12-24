use super::{App, attr, html, models};
use crate::camp::{MODELS, main_unit};
use crate::{game::*, geo::*};
use std::fmt::Write;
pub const PALETTE: [&str; 20] = [
    "#96b2ce", "#d4b8db", "#deb26e", "#86b496", "#d09280", "#c9a7ba", "#a9cd95", "#da8a61",
    "#dfaf57", "#a299ce", "#7ab0c9", "#349971", "#d57966", "#afc77a", "#e2b85c", "#85b2a1",
    "#c297b8", "#bb7967", "#c19ac7", "#82b6a2",
];
/// Deepest zoom, in screen pixels per map unit (about one kilometre).
pub const DEEPEST: f32 = 32.;
/// From this zoom the map shows municipal borders, names and hover targets.
pub const TOWNS: f32 = 6.;
fn path(points: &[Point], close: bool) -> String {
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
fn opinion_color(v: i16) -> &'static str {
    match v {
        ..=-50 => "#b52f4a",
        -49..=-30 => "#ec5b60",
        -29..=-10 => "#fa937e",
        -9..=9 => "#b0bfd0",
        10..=29 => "#78d8ac",
        30..=59 => "#26c090",
        _ => "#099577",
    }
}
pub fn init(w: &World) {
    models::road_mesh(w);
    let mut s = String::from(r##"<svg id="atlas" xmlns="http://www.w3.org/2000/svg"><defs>"##);
    s += &models::definitions();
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
    // Voronoi cells stand in for the local areas until the municipalities arrive.
    s += r#"<g id="shapes">"#;
    for (k, a) in w.areas.iter().enumerate() {
        write!(s, r#"<path id="a{k}" d="{}"/>"#, path(&a.cell, true)).unwrap()
    }
    s += "</g>";
    for (key, hue) in [
        ("granted", "#7dffc4"),
        ("closed", "#ff6b6b"),
        ("seized", "#fff3d6"),
    ] {
        write!(s,r##"<pattern id="{key}" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V5" stroke="{hue}" stroke-width="1.8" opacity=".75"/></pattern>"##).unwrap()
    }
    s += r##"<pattern id="grid" width="72" height="72" patternUnits="userSpaceOnUse"><path d="M72 0H0V72" fill="none" stroke="#88ceec" opacity=".16" stroke-width=".42"/></pattern></defs><g id="plane"><image id="relief" x="-1000" y="-850" width="2000" height="1700" href="/relief.png"/><rect x="-1000" y="-850" width="2000" height="1700" fill="url(#grid)"/>"##;
    let mut shores = String::new();
    for arc in w.arcs.iter().filter(|a| a.sides.len() == 1) {
        shores += &path(&arc.points, false);
        for (x, y) in arc.points.iter().rev() {
            write!(shores, "L{x:.2},{:.2}", y + 5.).unwrap()
        }
        shores.push('Z')
    }
    write!(
        s,
        r##"<path class="shelf" d="{shores}" fill="#173448" stroke="#22475b" stroke-width=".5"/>"##
    )
    .unwrap();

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
    // Area outlines and roads are static. Text stays upright as the camera turns.
    let mut districts = String::new();
    for (i, p) in w.places.iter().enumerate() {
        let mut d = String::new();
        for &a in &p.areas {
            d += &path(&w.areas[a].cell, true)
        }
        write!(districts, r#"<path clip-path="url(#c{i})" d="{d}"/>"#).unwrap()
    }
    let (mut roads, mut ferries) = (String::new(), String::new());
    for (k, a) in w.areas.iter().enumerate() {
        for r in a.roads.iter().filter(|r| r.to > k) {
            let leg = path(&[a.center, w.areas[r.to].center], false);
            if r.ferry { &mut ferries } else { &mut roads }.push_str(&leg)
        }
    }
    write!(s,r##"<g id="provinces"></g><g id="comuni"></g><g id="passage"></g><g id="occupied"></g><g id="districts">{districts}</g><g id="townlines"></g><g id="roads"><path d="{roads}" stroke="#0b2233" stroke-width="2.6"/><path d="{roads}" stroke="#f3dfae" stroke-width="1.1"/><path d="{ferries}" stroke="#9fdcff" stroke-width="1.3" stroke-dasharray="5 4"/></g><g id="closures"></g><g id="borders"></g><g id="selection"></g></g><g id="areanames"></g><g id="scenery"></g><g id="labels"></g><g id="route"></g><g id="commerce"></g><g id="movement"></g></svg>"##).unwrap();
    // Weather floats above the map in a layer of its own, so its animations repaint only it.
    write!(s,r##"<svg id="weather" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><defs>{}<radialGradient id="wflash"><stop offset="0" stop-color="#fff7c2"/><stop offset=".35" stop-color="#ffb43d" stop-opacity=".9"/><stop offset="1" stop-color="#ff5a1f" stop-opacity="0"/></radialGradient></defs><g id="fog"></g><g id="fumes"></g><g id="sparks"></g></svg>"##,models::sprites()).unwrap();
    html("map", &s)
}
/// Each local area becomes the union of its comuni: the hatches of passage, occupation and
/// closed roads, and the dashed district lines, follow municipal borders from now on. Every
/// comune gets a hover target that picks and receives drops for its province.
pub fn municipalities(w: &World) {
    let mut shapes = String::new();
    for k in 0..w.areas.len() {
        let d: String = w.outline(k).iter().map(|r| path(r, true)).collect();
        write!(shapes, r#"<path id="a{k}" d="{d}"/>"#).unwrap()
    }
    html("shapes", &shapes);
    let (mut districts, mut towns) = (
        vec![String::new(); w.places.len()],
        vec![String::new(); w.places.len()],
    );
    for arc in &w.comune_arcs {
        let [a, b] = arc.sides[..] else { continue };
        let (a, b) = (&w.comuni[a], &w.comuni[b]);
        if a.province == b.province {
            let lines = if a.area == b.area {
                &mut towns
            } else {
                &mut districts
            };
            lines[a.province] += &path(&arc.points, false)
        }
    }
    let join = |lines: Vec<String>| -> String {
        lines
            .iter()
            .filter(|d| !d.is_empty())
            .map(|d| format!(r#"<path d="{d}"/>"#))
            .collect()
    };
    html("districts", &join(districts));
    html("townlines", &join(towns));
    let mut hits = String::new();
    for (j, c) in w.comuni.iter().enumerate() {
        let d: String = w.comune_shape(j).iter().map(|r| path(r, true)).collect();
        let p = c.province;
        write!(hits,r#"<path d="{d}" data-action="pick:{p}" data-drop="pick:{p}"><title>{} · {} · {} ({})</title></path>"#,c.name,w.areas[c.area].name,w.places[p].name,REGIONS[w.places[p].region]).unwrap()
    }
    html("comuni", &hits)
}
impl App {
    pub fn pitch(&self) -> f32 {
        if self.inclined {
            self.elevation.to_radians().sin()
        } else {
            1.
        }
    }
    fn yaw(&self) -> f32 {
        if self.inclined { self.bearing } else { 0. }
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
        if !self.inclined || self.local {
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
    /// Center of a local area in screen-aligned map coordinates.
    pub fn spot(&self, a: usize) -> Point {
        self.project(self.w.areas[a].center)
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
            if self.pitch() < 1. { "true" } else { "false" },
        );
        let (x, y) = self.center;
        let z = self.scale;
        let (fw, fh) = (self.width / z, self.height / z);
        let bound = |start: f32, size: f32, limit: f32| {
            if size > 2. * limit {
                -size * 0.5
            } else {
                start.clamp(-limit, limit - size)
            }
        };
        let (s, c) = yaw.to_radians().sin_cos();
        let left = bound(x - fw * self.anchor(), fw, 1000. * c.abs() + 850. * s.abs());
        let top = bound(
            y - fh * self.mid(),
            fh,
            (850. * c.abs() + 1000. * s.abs()) * pitch,
        );
        self.center = (left + fw * self.anchor(), top + fh * self.mid());
        let frame = format!("{left} {top} {fw} {fh}");
        attr("atlas", "viewBox", &frame);
        attr("weather", "viewBox", &frame);
        self.fx_scale();
        let detail = if z >= TOWNS {
            "3"
        } else if z >= 3.2 {
            "2"
        } else if z >= 1.25 {
            "1"
        } else {
            "0"
        };
        attr("stage", "data-detail", detail)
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
        let z = (self.scale * factor).clamp(self.min_scale(), DEEPEST);
        let q = 1. / self.scale - 1. / z;
        self.center.0 += (x - self.width * self.anchor()) * q;
        self.center.1 += (y - self.height * self.mid()) * q;
        self.scale = z;
        self.view();
        self.labels();
        self.movement();
    }
    pub fn land(&self) {
        let mut s = String::new();
        for (i, p) in self.g.provinces.iter().enumerate() {
            let mut title = format!("{} · {}", self.w.places[i].name, REGIONS[p.owner]);
            let color = match self.layer {
                0 if self.lens == 1 => {
                    let (_, label, color) = super::hud::TIES[self.tie(p.owner)];
                    write!(title, " · {label}").unwrap();
                    color
                }
                0 => {
                    let v = self.g.approval(i, self.g.region);
                    write!(
                        title,
                        " · {} toward {} ({v:+})",
                        super::council::mood(v),
                        REGIONS[self.g.region]
                    )
                    .unwrap();
                    opinion_color(v)
                }
                1 if let Some(k) = self.goods => {
                    let v = self.g.daily_balance(i, k);
                    write!(
                        title,
                        " · {} {v:+}/day · {} stored",
                        crate::camp::SUPPLIES[k],
                        self.g.camps[i].stores[k] / 5
                    )
                    .unwrap();
                    opinion_color(v.clamp(-100, 100) as i16)
                }
                1 => hue(p.wealth),
                2 => hue(p.happiness),
                _ => PALETTE[p.owner],
            };
            write!(s,r##"<use href="#p{i}" fill="{color}" stroke="#0c3341" stroke-width=".85" vector-effect="non-scaling-stroke" data-action="pick:{i}" data-drop="pick:{i}"><title>{title}</title></use>"##).unwrap()
        }
        html("provinces", &s);
        let mut rights = String::new();
        if self.layer != 2 {
            for p in &self.g.diplomacy.passage {
                if p.guest == self.g.region && self.g.passage_valid(&self.w, p) {
                    let i = self.w.areas[p.area].province;
                    write!(rights,r##"<use href="#a{}" clip-path="url(#c{i})" fill="url(#granted)"><title>{} · passage until {}</title></use>"##,p.area,self.w.areas[p.area].name,super::date(p.until)).unwrap()
                }
            }
        }
        html("passage", &rights);
        let mut lines = [String::new(), String::new(), String::new()];
        for arc in &self.w.arcs {
            let a = &arc.sides;
            if a.is_empty() {
                continue;
            }
            if a.len() == 2 && self.g.provinces[a[0]].owner == self.g.provinces[a[1]].owner {
                continue;
            }
            let layer = if a.iter().any(|&i| self.g.owns(i)) {
                2
            } else {
                usize::from(a.len() > 1)
            };
            lines[layer] += &path(&arc.points, false)
        }
        let mut b = String::new();
        for (i, line) in lines.iter().enumerate() {
            let width = [1.4, 2.4, 4.2][i];
            let color = ["#ebf5ff", "#d9f4f6", "#92fff3"][i];
            write!(b,r##"<path d="{line}" stroke="#102c41" stroke-width="{width}"/><path d="{line}" stroke="{color}" stroke-width="{}"/>"##,width*0.43).unwrap()
        }
        html("borders", &b);
    }
    pub fn select_border(&self) {
        let i = self.selected;
        let mut s = String::new();
        if self.layer == 3
            && self.dialog.is_empty()
            && (self.group.is_some() || crate::camp::count(self.force) > 0)
        {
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
                    let hue = if self.g.owns(j) { "#9af0ca" } else { "#ff9b80" };
                    write!(s,r##"<use href="#p{j}" stroke="{hue}" stroke-width="2.8" vector-effect="non-scaling-stroke" stroke-dasharray="6 3" fill="{hue}" fill-opacity=".17"/>"##).unwrap()
                }
            }
        }
        if self.show {
            write!(s,r##"<use href="#p{i}" stroke="#ffffff" stroke-width="2.6" fill="#bffffb" fill-opacity=".12"/>"##).unwrap()
        }
        html("selection", &s)
    }
    /// Omit district captions that would cover a unit or another caption.
    /// Coordinates and exclusions are expressed in zoomed map pixels.
    fn districts(&self, mut boxes: Vec<(f32, f32, f32, f32)>) {
        let z = self.scale;
        if z < 3.2 || self.tracking.is_some() {
            html("areanames", "");
            return;
        }
        let mut names = String::new();
        for (i, area) in self.w.areas.iter().enumerate() {
            if self.w.depot(area.province) == i {
                continue;
            }
            let (x, y) = self.spot(i);
            let (tx, ty) = (x * z, y * z + 10.);
            let width = area.name.chars().count() as f32 * 5.9;
            if boxes.iter().any(|&(a, b, w, h)| {
                (a - tx).abs() < (w + width) * 0.5 + 4. && (b - ty).abs() < h * 0.5 + 9.
            }) {
                continue;
            }
            boxes.push((tx, ty, width, 15.));
            write!(
                names,
                r#"<text transform="translate({x} {y}) scale({})" y="13">{}</text>"#,
                1. / z,
                area.name
            )
            .unwrap();
        }
        if z >= TOWNS {
            // Comuni in and around the view, larger ones first. A comune whose name would
            // spill far over its borders stays unnamed until the camera comes closer.
            let (fw, fh) = (self.width / z, self.height / z);
            let (cx, cy) = self.center;
            self.named.set(self.center);
            let mut near: Vec<(usize, Point)> = (0..self.w.comuni.len())
                .map(|j| (j, self.project(self.w.comuni[j].label)))
                .filter(|&(_, (x, y))| (x - cx).abs() < fw && (y - cy).abs() < fh)
                .collect();
            near.sort_by(|a, b| self.w.comuni[b.0].size.total_cmp(&self.w.comuni[a.0].size));
            for (j, (x, y)) in near.into_iter().take(500) {
                let c = &self.w.comuni[j];
                let width = c.name.chars().count() as f32 * 5.4 + 6.;
                let (tx, ty) = (x * z, y * z);
                if c.size.sqrt() * z < width * 0.55
                    || boxes.iter().any(|&(a, b, w, h)| {
                        (a - tx).abs() < (w + width) * 0.5 && (b - ty).abs() < (h + 13.) * 0.5
                    })
                {
                    continue;
                }
                boxes.push((tx, ty, width, 13.));
                write!(
                    names,
                    r#"<text class="comune" transform="translate({x} {y}) scale({})" y="3.5">{}</text>"#,
                    1. / z,
                    c.name
                )
                .unwrap();
            }
        }
        html("areanames", &names)
    }
    /// Panning far enough brings new comuni into view, so their names are laid out again.
    pub fn pan_names(&self) {
        let (x, y) = self.named.get();
        let z = self.scale;
        if z >= TOWNS
            && ((self.center.0 - x).abs() > self.width / z * 0.4
                || (self.center.1 - y).abs() > self.height / z * 0.4)
        {
            self.labels()
        }
    }
    fn strategic_labels(&self) {
        let home = self.g.home(&self.w);
        let z = self.scale;
        let mut occupied: Vec<(f32, f32, f32, f32)> = vec![];
        if self.layer == 0 {
            for siege in &self.g.sieges {
                let (x, y) = self.spot(siege.area());
                occupied.push((x * z, y * z - 14., 124., 90.));
            }
        }
        let mut markers = String::new();
        let mut names = String::new();
        let mut ids = (0..self.w.places.len()).collect::<Vec<_>>();
        ids.sort_by_key(|&i| {
            (
                i != self.selected,
                i != home,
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
            let (x, y) = self.at(i);
            let province = &self.g.provinces[i];
            let main = i == self.selected;
            let hub = p.capital() || i == home;
            let highlight = main || i == home;
            let status = if self.layer == 0 {
                self.g.approval(i, self.g.region) as i64
            } else if let Some(k) = self.goods {
                self.g.daily_balance(i, k)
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
            let group = format!(
                r#"<g class="town" data-action="pick:{i}" data-drop="pick:{i}" transform="translate({x} {y}) scale({k})"><title>{city} · {} · {status:+}</title>"#,
                REGIONS[province.owner]
            );
            let tx = x * z;
            let ty = y * z;
            let model = z > 1.0
                && tracked.is_none()
                && self.inclined
                && (highlight
                    || (hub && z > 1.05)
                    || (z > 2.65 || (self.layer == 1 && province.civic.market && z > 1.5)));
            let height = if model {
                if highlight {
                    (88. + z * 10.).min(150.)
                } else {
                    80.
                }
            } else {
                34.
            };
            let cy = ty + if model { 26. - height * 0.5 } else { 16. };
            let show_score = z > 1.05 || highlight;
            let width = city.chars().count() as f32 * if highlight { 8. } else { 7. }
                + if show_score { 58. } else { 18. };
            let crowded = occupied.iter().any(|&(a, b, w, h)| {
                (a - tx).abs() < (w + width) * 0.5 + 5. && (b - cy).abs() < (h + height) * 0.5 + 3.
            });
            if let Some(s) = tracked
                && s.trip.stops.contains(&self.w.depot(i))
            {
                continue;
            }
            if crowded || (z < 1.08 && !hub && !main) || (tracked.is_some() && z < 2.8 && !hub) {
                if z > 0.85 || hub {
                    write!(markers,r##"{group}<circle r="3" fill="#102841" stroke="{own}" stroke-width="1.3"/></g>"##).unwrap()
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
                let key = if self.layer == 0 {
                    if p.code == "RM" {
                        "rome"
                    } else if !hub && !main {
                        "suburb"
                    } else {
                        "town"
                    }
                } else if let Some(good) = self.goods {
                    ["farm", "forest", "quarry"][good]
                } else if highlight || province.civic.market {
                    "warehouse"
                } else {
                    "bank"
                };
                let size = if highlight {
                    (0.84 + z * 0.13).min(1.65)
                } else {
                    (0.55 + z * 0.045).min(0.85)
                };
                write!(names,r##"<ellipse rx="{}" ry="{}" fill="#0c223d" opacity=".55" stroke="{own}"/><use href="#m{key}" transform="scale({size})" class="model"/>"##,46.*size,15.*size).unwrap();
            } else {
                write!(
                    names,
                    r##"<circle r="4" fill="#0c2135" stroke="{own}" stroke-width="2"/>"##
                )
                .unwrap()
            }
            let border = if main { "#8cfff8" } else { "#d9f6ff66" };
            let fill = if main { "#06353f" } else { "#0d2134ea" };
            write!(names,r##"<rect x="{}" y="6" rx="6" width="{width}" height="{}" stroke="{border}" stroke-width="{}" fill="{fill}"/><text x="{}" y="{}" font-size="{}" fill="#f3faff">{city}</text>"##,-width/2.,if highlight{26}else{22},if main{2}else{1},if show_score{-17}else{0},if highlight{24}else{21},if highlight{14}else{12}).unwrap();
            if show_score {
                write!(
                    names,
                    r##"<text x="{}" y="{}" font-size="12" fill="{hue}">{status:+}</text>"##,
                    width / 2. - 20.,
                    if highlight { 23 } else { 21 }
                )
                .unwrap();
            }
            names += "</g>";
        }
        self.districts(occupied);
        html("labels", &(markers + &names))
    }
    pub fn labels(&self) {
        attr(
            "stage",
            "data-follow",
            if self.tracking.is_some() {
                "true"
            } else {
                "false"
            },
        );
        if self.layer <= 1 {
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
        // A battle timer occupies screen space even when a garrison moves.
        if self.layer == 3 {
            for siege in &self.g.sieges {
                let (x, y) = self.spot(siege.area());
                fits(x, y - 14. / z, 124. / z, 90. / z, true);
            }
        }
        // Reserve the selected camp before laying out nearby labels and units.
        let mut sites = vec![];
        if self.layer == 3
            && self.show
            && z > 2.65
            && self.group.is_none()
            && crate::camp::count(self.force) == 0
        {
            let i = self.selected;
            let (x, y) = self.at(i);
            for (slot, place) in self.g.camps[i].plots.iter().enumerate() {
                if let Some(b) = place {
                    let dx = (slot as f32 % 3. - 1.) * 55.;
                    let dy = if slot < 3 { -86. } else { 70. };
                    fits(x + dx * k, y + (dy - 14.) * k, 52. * k, 60. * k, true);
                    sites.push((slot, b, dx, dy));
                }
            }
        }
        for (x, y, size) in [
            (-122., -25., 0.48),
            (211., -68., 0.53),
            (-75., 219., 0.52),
            (-212., -184., 0.43),
            (332., -51., 0.38),
            (22., 358., 0.48),
        ] {
            if self.layer == 3 && z > 1.0 {
                let (x, y) = self.project((x, y));
                write!(s,r##"<g transform="translate({x} {y}) scale({})"><use class="ship" href="#mship"/></g>"##,size*k).unwrap()
            }
        }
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
            } else if p.capital() {
                3
            } else {
                4
            }
        });
        for i in order {
            let p = &self.w.places[i];
            let (x, y) = self.at(i);
            let state = &self.g.provinces[i];
            let capital = p.capital();
            let main = i == self.selected && self.show;
            let rome = p.code == "RM";
            let city = p.city();
            let tw = (city.chars().count() as f32 * 7.5 + 12.).max(if self.layer == 2 {
                66.
            } else {
                44.
            });
            let scale = if i == home {
                0.83
            } else if capital {
                0.56
            } else {
                0.40
            };
            let town = (self.layer == 3 || self.inclined) && (capital || main) && z >= 1.02;
            let h = if town {
                scale * 86. + 21.
            } else if self.layer == 2 {
                46.
            } else {
                20.
            };
            let dy = if town {
                16. - h * 0.5
            } else if self.layer == 2 {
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
            // Your armies stay on the map at every zoom so they can always be selected.
            let mine = self.layer == 3 && self.g.owns(i) && state.troops > 0;
            if !draw && !capital && !mine && z < 1.05 {
                continue;
            }
            write!(s,r#"<g class="town" data-action="pick:{i}" data-drop="pick:{i}" transform="translate({x} {y}) scale({k})">"#).unwrap();
            if draw && town {
                let model = if rome { "rome" } else { "town" };
                write!(s,r##"<ellipse rx="{}" ry="{}" fill="#39240b" opacity=".42"/><use href="#m{model}" transform="scale({scale})" class="model"/>"##,scale*55.,scale*17.).unwrap();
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
                    let w = tw + 23.;
                    write!(s,r##"<g transform="translate(0 11)"><rect x="{}" y="-12" width="{w}" height="25" rx="3" fill="#14222a" stroke="#70d7ff" stroke-width="1.4"/><text x="{}" y="5" font-size="15" fill="#7ddaff">★</text><text class="primarycity" x="8" y="5">{city}</text></g>"##,-w/2.,12.-w/2.).unwrap();
                } else {
                    write!(
                        s,
                        r#"<text y="{}" class="city {}">{city}</text>"#,
                        16,
                        if capital { "big" } else { "" }
                    )
                    .unwrap()
                }
            }
            if draw && self.layer == 2 {
                let value = format!("{}%", state.happiness);
                let width = (value.len() as i32 * 7 + 14).max(43);
                let dy = if town { -scale * 79. } else { 0. };
                write!(s,r##"<g transform="translate(0 {dy})"><rect x="{}" y="-25" width="{width}" height="18" rx="5" fill="#152331" stroke="#bad6eb"/><text class="unitcount" y="-12">{value}</text></g>"##,-width/2).unwrap()
            }
            s += "</g>";
            if self.layer == 3
                && self.g.owns(i)
                && draw
                && (main || z >= 1.8)
                && fits(x, y + 31. * k, 66. * k, 24. * k, main)
            {
                let n = self.g.camps[i].idle();
                write!(s,r##"<g class="town" data-drop="pick:{i}" data-drag="hands:{i}" data-action="hands:{i}" transform="translate({x} {y}) scale({k}) translate(0 32)"><title>Choose idle workers in {city}</title><rect x="-32" y="-9" width="64" height="19" rx="5" fill="#203932" stroke="#d4e4ae"/><use href="#mworker" transform="translate(-19 5) scale(.24)"/><text x="7" class="unitcount" y="4">{n} idle</text></g>"##).unwrap()
            }
            if self.layer == 3
                && (main || mine || z >= 1.28)
                && state.troops > 0
                && (main
                    || mine
                    || capital
                        && (!matches!(p.code.as_str(), "AN" | "CB" | "AQ" | "PZ") || z > 2.7)
                    || z > 3.)
            {
                let side = if matches!(p.code.as_str(), "NA" | "RM" | "PG" | "FI" | "CB") {
                    1.
                } else {
                    -1.
                };
                let off = if rome {
                    66.
                } else {
                    tw * 0.5 + if main { 42. } else { 26. }
                };
                let mut a = x + side * off * k;
                let mut b = y - 4. * k;
                // The army that will march, or the one selected for the next order.
                let chosen = mine
                    && if self.planning() {
                        i == self.source
                    } else {
                        i == self.selected && crate::camp::count(self.force) > 0
                    };
                // Displace a friendly formation before allowing it to cover a
                // neighbouring city. Never hide a player-controlled army.
                let placed = [
                    (side * off, -4.),
                    (-side * off, -4.),
                    (0., -27.),
                    (side * off, 46.),
                    (-side * off, 46.),
                ]
                .into_iter()
                .take(if mine || main { 5 } else { 1 })
                .any(|(dx, dy)| {
                    a = x + dx * k;
                    b = y + dy * k;
                    fits(a, b - 21. * k, 53. * k, 77. * k, false)
                });
                if !placed && mine {
                    a = x + side * off * k;
                    b = y - 4. * k;
                    fits(a, b - 21. * k, 53. * k, 77. * k, true);
                }
                if placed || mine {
                    let army = self.g.camps[i].army;
                    let u = main_unit(army);
                    let model = if !self.g.owns(i) && u == 0 {
                        "rival"
                    } else {
                        MODELS[u]
                    };
                    let lv = self.g.levels[state.owner][u];
                    let color = PALETTE[state.owner];
                    let title = crate::camp::roster(army, self.g.levels[state.owner]);
                    let action = if self.g.owns(i) { "soldiers" } else { "pick" };
                    let drag = if self.g.owns(i) {
                        format!("data-drag='soldiers:{i}'")
                    } else {
                        String::new()
                    };
                    let badge = number(state.troops as i64);
                    let width = (badge.len() as i32 * 7 + 10).max(44);
                    let (class, ring) = if chosen {
                        (" chosen", r#"<ellipse class="ring" rx="26" ry="9"/>"#)
                    } else {
                        ("", "")
                    };
                    write!(s,r##"<g class="town{class}" data-action="{action}:{i}" {drag} data-drop="pick:{i}" transform="translate({a} {b}) scale({k})"><title>{title}</title>{ring}<ellipse rx="13" ry="4" fill="#28190c" opacity=".44"/><path d="M-12 0V-58" stroke="#36251b" stroke-width="2"/><path d="M-12 -57Q-3 -61 11 -55L10 -40Q-1 -46 -12 -42Z" stroke="#cae7ff" stroke-width="1.4" fill="{color}"/><path d="M-7 -50L-2 -54L4 -50" stroke="white" stroke-width="2" fill="none"/><use href="#m{model}" transform="translate(3 0) scale(.5)" class="model"/><rect x="{}" y="-2" width="{width}" height="17" rx="3" fill="#192528" stroke="#bad6eb"/><text y="10" class="unitcount">{badge}</text><g transform="translate(-12 -54)"><circle r="8" fill="#1e302d" stroke="#bad6eb"/><text y="3.5" class="unitcount">{lv}</text></g></g>"##,-width/2).unwrap()
                }
            }
        }
        for (slot, b, dx, dy) in sites {
            let i = self.selected;
            let (x, y) = self.at(i);
            let city = self.w.places[i].city();
            let province = i;
            let (click, i) = if self.g.owns(i) {
                ("plot", slot)
            } else {
                ("pick", i)
            };
            write!(s,r##"<g class="town" data-drop="pick:{province}" data-action="{click}:{i}" transform="translate({x} {y}) scale({k}) translate({dx} {dy})"><title>{city} · {} · Lv {}</title><use href="#m{}" class="model" transform="scale(.48)"/><rect x="-15" y="0" width="30" height="13" rx="2" fill="#192528" stroke="#bad6eb"/><text y="10" class="unitcount">Lv {}</text></g>"##,b.kind.name(),b.level,b.kind.model(),b.level).unwrap()
        }
        for b in &mut occupied {
            *b = (b.0 * z, b.1 * z, b.2 * z, b.3 * z)
        }
        self.districts(occupied);
        html("labels", &s)
    }
    pub fn movement(&self) {
        let mut s = String::new();
        let mut lines = String::new();
        if self.layer == 1 {
            self.freight_map(&mut lines, &mut s)
        }
        if self.layer == 3 {
            for a in &self.g.parties {
                let key = format!("worker-{}-{}-{}-{}", a.start, a.end, a.from, a.to);
                let running = self.g.speed > 0;
                let (x, y) = self.at(a.from);
                let (u, v) = self.at(a.to);
                let t = (self.g.now - a.start) as f32 / (a.end - a.start) as f32;
                write!(s,r##"<path d="M{x} {y}L{u} {v}" stroke="#264131" stroke-width="4"/><path d="M{x} {y}L{u} {v}" stroke="#a9f9b9" stroke-width="2.5" stroke-dasharray=".1 7"/><circle cx="{x}" cy="{y}" r="{}" fill="#a9f9b9"/><circle cx="{u}" cy="{v}" r="{}" fill="#a9f9b9"/><g data-travel="{key}" data-running="{running}" transform="translate({} {}) scale({})"><use href="#mworker" transform="scale(.56)"/><rect x="-31" y="3" width="62" height="17" rx="4" fill="#153d35"/><text y="15" class="unitcount">{} · {}</text></g>"##,5./self.scale,5./self.scale,x+(u-x)*t,y+(v-y)*t,1./self.scale,a.amount,super::duration(a.end-self.g.now)).unwrap()
            }
        }
        for o in &self.g.orders {
            if !matches!(self.layer, 0 | 3) || o.kind.armed() != (self.layer == 3) {
                continue;
            }
            let (x, y) = self.at(o.from);
            // Attacks end at the border of their target, where the siege begins.
            let (a, b) = match o.trip.as_ref().and_then(|t| t.stops.last()) {
                Some(&k) => self.spot(k),
                None => self.at(o.to),
            };
            let t = (self.g.now - o.start) as f32 / (o.end - o.start) as f32;
            let model = if o.kind.armed() {
                MODELS[main_unit(o.army)]
            } else {
                "envoy"
            };
            let color = if o.kind == Mission::Attack {
                "#ff9b78"
            } else {
                "#9ff6fc"
            };
            let q = 1. / self.scale;
            let mut formation = String::new();
            if o.kind.armed() {
                let u = main_unit(o.army);
                for (idx, branch) in (0..3).filter(|&j| j != u && o.army[j] > 0).enumerate() {
                    let dx = if idx == 0 { -28 } else { 28 };
                    write!(formation,r##"<use href="#m{}" transform="translate({dx} 0) scale(.5)" class="model"/>"##,MODELS[branch]).unwrap()
                }
                let levels = self.g.levels[o.region];
                let info = crate::camp::roster(o.army, levels);
                let mut ranks = o
                    .army
                    .iter()
                    .zip(levels)
                    .filter(|(n, _)| **n > 0)
                    .map(|(_, lv)| lv)
                    .collect::<Vec<_>>();
                ranks.sort_unstable();
                ranks.dedup();
                let rank = if ranks.len() == 1 {
                    levels[u].to_string()
                } else {
                    format!("{}–{}", ranks[0], ranks.last().unwrap())
                };
                let label = format!("{} · Lv {rank}", number(o.men as i64));
                let width = (label.chars().count() as i32 * 7 + 8).max(88);
                write!(formation,r##"<g class="town" data-action="open:active"><title>{info}</title><rect x="{}" y="20" width="{width}" height="16" rx="3" fill="#162435" stroke="#e1be75"/><text class="unitcount" y="32">{label}</text></g>"##,-width/2).unwrap()
            }
            let key = format!("mission-{}-{}-{}-{}", o.start, o.end, o.from, o.to);
            let running = self.g.speed > 0;
            // Armies follow their road itinerary. Envoys and older marches arc directly.
            let (line, (ux, uy), angle) = if let Some(trip) = &o.trip {
                let mut d = String::new();
                for (j, &k) in trip.stops.iter().enumerate() {
                    let (u, v) = self.spot(k);
                    write!(d, "{}{u} {v}", if j == 0 { "M" } else { "L" }).unwrap()
                }
                let (leg, f) = trip.leg_at(t.clamp(0., 1.));
                let (p, r) = self.spot(trip.stops[leg]);
                let (u, v) = self.spot(trip.stops[leg + 1]);
                (
                    d,
                    (p + (u - p) * f, r + (v - r) * f),
                    ((v - r) / self.pitch()).atan2(u - p),
                )
            } else {
                let mid = distance((x, y), (a, b)) * 0.22;
                (
                    format!("M{x} {y}Q{} {} {a} {b}", (x + a) * 0.5, (y + b) * 0.5 - mid),
                    (x + (a - x) * t, y + (b - y) * t - 2. * mid * t * (1. - t)),
                    ((b - y - 2. * mid * (1. - 2. * t)) / self.pitch()).atan2(a - x),
                )
            };
            write!(s,r##"<path d="{line}" stroke="#45301c" stroke-width="4"/><path d="{line}" stroke="{color}" stroke-width="2.6" stroke-dasharray=".1 7"/><circle cx="{x}" cy="{y}" r="{}" fill="{color}"/><circle cx="{a}" cy="{b}" r="{}" fill="{color}"/><g data-travel="{key}" data-running="{running}" transform="translate({ux} {uy}) scale({q})"><ellipse rx="14" ry="5" fill="#4a2d18"/>{formation}<use href="#m{model}" transform="scale(.72)" class="model" data-azimuth="{angle}"/><rect x="-28" y="2" width="56" height="17" rx="3" fill="#14222a" stroke="{color}"/><text class="unitcount" y="14">{}</text></g>"##,5.*q,5.*q,super::duration(o.end-self.g.now)).unwrap()
        }
        if matches!(self.layer, 0 | 3) {
            for siege in &self.g.sieges {
                self.siege_marker(&mut s, siege)
            }
        }
        html("commerce", &lines);
        html("movement", &s);
        self.route_view()
    }
    /// What a siege is doing, and who fights whom.
    pub fn siege_text(&self, siege: &crate::siege::Siege) -> (String, String) {
        let area = &self.w.areas[siege.area()].name;
        let title = if siege.fighting {
            format!("Battle for {area}")
        } else {
            format!(
                "Occupying {area} · {} of {}",
                siege.taken + 1,
                siege.path.len()
            )
        };
        let detail = format!(
            "{} vs {} · {} troops",
            REGIONS[siege.region],
            REGIONS[siege.defender],
            number(siege.men() as i64)
        );
        (title, detail)
    }
    /// The besieging army in the area it fights over, the road still to occupy and the time
    /// left in this stage.
    fn siege_marker(&self, s: &mut String, siege: &crate::siege::Siege) {
        let q = 1. / self.scale;
        let hue = if siege.fighting { "#ff9b78" } else { "#ffd38a" };
        let rest = &siege.path[siege.taken..];
        if rest.len() > 1 {
            let mut d = String::new();
            for (j, &a) in rest.iter().enumerate() {
                let (x, y) = self.spot(a);
                write!(d, "{}{x:.2} {y:.2}", if j == 0 { "M" } else { "L" }).unwrap()
            }
            let (x, y) = self.spot(*rest.last().unwrap());
            write!(s,r##"<path d="{d}" stroke="#45301c" stroke-width="4"/><path d="{d}" stroke="{hue}" stroke-width="2.2" stroke-dasharray="4 6" stroke-linecap="round"/><circle cx="{x}" cy="{y}" r="{}" fill="{hue}"/>"##,4.*q).unwrap()
        }
        let (x, y) = self.spot(siege.area());
        let (title, detail) = self.siege_text(siege);
        let left = super::duration(siege.until - self.g.now);
        let label = if siege.fighting {
            format!("Battle · {left}")
        } else {
            format!("{}/{} · {left}", siege.taken + 1, siege.path.len())
        };
        let width = (label.chars().count() as i32 * 7 + 12).max(64);
        let done = siege.progress(self.g.now) * (width - 4) as f32;
        let model = MODELS[main_unit(siege.army)];
        let color = PALETTE[siege.region];
        write!(s,r##"<g class="town siege" data-battle="{}" data-action="open:active" transform="translate({x} {y}) scale({q})"><title>{title} · {detail}</title><ellipse rx="16" ry="5" fill="#2a1a10" opacity=".6"/><path d="M-14 0V-54" stroke="#36251b" stroke-width="2"/><path d="M-14 -53Q-5 -57 9 -51L8 -36Q-3 -42 -14 -38Z" stroke="#ffe2c2" stroke-width="1.4" fill="{color}"/><use href="#m{model}" transform="translate(4 0) scale(.62)" class="model"/><rect x="{}" y="3" width="{width}" height="17" rx="3" fill="#24160f" stroke="{hue}"/><text class="unitcount" y="15">{label}</text><rect x="{}" y="22" width="{}" height="3" rx="1.5" fill="#24160f"/><rect x="{}" y="22" width="{done:.1}" height="3" rx="1.5" fill="{hue}"/></g>"##,siege.fighting,-width/2,-width/2+2,width-4,-width/2+2).unwrap()
    }
}
