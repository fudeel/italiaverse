use super::{App, attr, html, models};
use crate::camp::{MODELS, main_unit};
use crate::{game::*, geo::*};
use std::fmt::Write;
pub const PALETTE: [&str; 20] = [
    "#96b2ce", "#d4b8db", "#deb26e", "#86b496", "#d09280", "#c9a7ba", "#a9cd95", "#da8a61",
    "#dfaf57", "#a299ce", "#7ab0c9", "#349971", "#d57966", "#afc77a", "#e2b85c", "#85b2a1",
    "#c297b8", "#bb7967", "#c19ac7", "#82b6a2",
];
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
        0..=24 => "#b6473d",
        25..=49 => "#d68555",
        50..=64 => "#dfbc68",
        65..=79 => "#99b96d",
        _ => "#38916b",
    }
}
fn opinion_color(v: i16) -> &'static str {
    match v {
        ..=-50 => "#af343e",
        -49..=-30 => "#d25048",
        -29..=-10 => "#ea9174",
        -9..=9 => "#e9cf92",
        10..=29 => "#a9ce83",
        30..=59 => "#57b578",
        _ => "#239774",
    }
}
fn compass() -> String {
    let mut s = String::from(
        r##"<g transform="translate(-175 38)" fill="#f3d9a0" opacity=".58" stroke="#f3d9a0" stroke-width=".48"><circle r="35" fill="none"/><circle r="33" fill="none"/><circle r="30" fill="none" stroke-dasharray=".46 1.1" stroke-width="2"/><circle r="24" fill="none"/>"##,
    );
    for i in 0..16 {
        let l = if i % 4 == 0 {
            43
        } else if i % 2 == 0 {
            31
        } else {
            22
        };
        write!(s,r##"<g transform="rotate({})"><path d="M0 -{l}L-4 -5L0 0Z"/><path d="M0 -{l}L4 -5L0 0Z" fill="#213e4d"/></g>"##,i as f32*22.5).unwrap()
    }
    s += r##"<circle r="5" fill="#1e3e4f"/><circle r="2"/><g stroke="none" text-anchor="middle" font-family="Cinzel" font-size="8" font-weight="700"><text y="-47">N</text><text x="50" y="3">E</text><text y="53">S</text><text x="-50" y="3">W</text></g></g>"##;
    s
}
pub fn init(w: &World) {
    let mut s = String::from(r##"<svg id="atlas" xmlns="http://www.w3.org/2000/svg"><defs>"##);
    s += &models::definitions();
    for (i, p) in w.places.iter().enumerate() {
        let mut d = String::new();
        for ring in &p.rings {
            d += &path(&w.ring(ring), true)
        }
        write!(s, r#"<path id="p{i}" fill-rule="evenodd" d="{d}"/>"#).unwrap()
    }
    s += r##"<pattern id="grid" width="100" height="100" patternUnits="userSpaceOnUse"><path d="M100 0H0V100" fill="none" stroke="#ffe8b5" opacity=".2" stroke-width=".44"/></pattern>
 </defs><image x="-1000" y="-850" width="2000" height="1700" href="/relief.png"/><rect x="-1000" y="-850" width="2000" height="1700" fill="url(#grid)"/><rect x="-1000" y="-850" width="2000" height="1700" stroke="#1b2634" stroke-width="14" fill="none"/><rect x="-996" y="-846" width="1992" height="1692" stroke="#d8ae6b" stroke-width="2" fill="none"/>"##;
    for i in 0..12 {
        write!(s,r##"<path d="M-875 38H525" transform="rotate({} -175 38)" stroke="#ffedc5" opacity=".14" stroke-width=".34"/>"##,i*15).unwrap()
    }
    s += &compass();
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
    s += r#"<g id="provinces"></g><g id="borders"></g><g id="selection"></g><g id="commerce"></g><g id="labels"></g><g id="movement"></g></svg>"#;
    html("map", &s)
}
impl App {
    pub fn view(&mut self) {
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
        let left = bound(x - fw * self.anchor(), fw, 1000.);
        let top = bound(y - fh * self.mid(), fh, 850.);
        self.center = (left + fw * self.anchor(), top + fh * self.mid());
        attr("atlas", "viewBox", &format!("{left} {top} {fw} {fh}"))
    }
    pub fn anchor(&self) -> f32 {
        0.5
    }
    pub fn mid(&self) -> f32 {
        0.5
    }
    pub fn fit_scale(&self) -> f32 {
        ((self.height - 118.) / 1190.)
            .min((self.width - 60.) / 945.)
            .max(0.15)
    }
    pub fn min_scale(&self) -> f32 {
        (self.width / 1940.)
            .max(self.height / 1680.)
            .min(self.fit_scale())
            .max(0.15)
    }
    pub fn focus(&mut self, id: usize) {
        self.center = self.w.places[id].seat;
        self.scale = if self.width < 800. {
            1.63
        } else {
            (self.height / 445.).clamp(1.58, 2.42).max(self.min_scale())
        };
        self.center.1 -= 10.;
    }
    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        let z = (self.scale * factor).clamp(self.min_scale(), 7.);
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
            write!(s,r##"<use href="#p{i}" fill="{color}" stroke="#473222" stroke-width=".85" vector-effect="non-scaling-stroke" data-action="pick:{i}" data-drop="pick:{i}"><title>{title}</title></use>"##).unwrap()
        }
        html("provinces", &s);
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
            let width = [1.6, 2.8, 4.0][i];
            let color = ["#f8e6ab", "#ffdf9c", "#ffe595"][i];
            write!(b,r##"<path d="{line}" stroke="#322722" stroke-width="{width}"/><path d="{line}" stroke="{color}" stroke-width="{}"/>"##,width*0.43).unwrap()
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
            for j in 0..self.w.places.len() {
                if j == i {
                    continue;
                }
                if if self.group.is_some() {
                    self.g.owns(j) && self.g.worker_room(j) >= self.qty
                } else {
                    self.w.places[i].neighbors.contains(&j)
                } {
                    let hue = if self.g.owns(j) { "#9af0ca" } else { "#ff9b80" };
                    write!(s,r##"<use href="#p{j}" stroke="{hue}" stroke-width="2.8" vector-effect="non-scaling-stroke" stroke-dasharray="6 3" fill="{hue}" fill-opacity=".17"/>"##).unwrap()
                }
            }
        }
        if self.show {
            write!(s,r##"<use href="#p{i}" stroke="#fff094" stroke-width="2.1" fill="#ffef92" fill-opacity=".12"/>"##).unwrap()
        }
        html("selection", &s)
    }
    pub fn labels(&self) {
        let z = self.scale;
        let u = (z / 1.82).clamp(0.72, 1.42);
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
        // Reserve the selected camp before laying out nearby labels and units.
        let mut sites = vec![];
        if self.layer == 3
            && self.show
            && z > 2.65
            && self.group.is_none()
            && crate::camp::count(self.force) == 0
        {
            let i = self.selected;
            let (x, y) = self.w.places[i].seat;
            for (slot, place) in self.g.camps[i].plots.iter().enumerate() {
                if let Some(b) = place {
                    let dx = (slot as f32 % 3. - 1.) * 55.;
                    let dy = if slot < 3 { -86. } else { 70. };
                    fits(x + dx * k, y + (dy - 14.) * k, 52. * k, 60. * k, true);
                    sites.push((slot, b, dx, dy));
                }
            }
        }
        // Label anchors sit inside the geographic regions, even if political control changes.
        let positions = [
            (-352., -305., -45),
            (-386., -379., 0),
            (-217., -377., -12),
            (-93., -435., -9),
            (-22., -368., -15),
            (48., -414., 0),
            (-250., -234., -16),
            (-86., -259., 10),
            (-95., -120., -28),
            (-10., -83., 17),
            (59., -131., 48),
            (-6., -25., 3),
            (117., -11., 26),
            (173., 14., 21),
            (180., 98., 27),
            (327., 72., 34),
            (287., 156., -15),
            (284., 290., 74),
            (112., 449., -9),
            (-276., 183., 78),
        ];
        if self.layer == 0 && z >= 1.05 {
            for (r, (x, y, a)) in positions.into_iter().enumerate() {
                if self.g.provinces[self.w.id(CAPITALS[r])].owner != r {
                    continue;
                }
                let name = match r {
                    3 => "Trentino",
                    5 => "Friuli",
                    7 => "Emilia",
                    _ => REGIONS[r],
                };
                let size = if r == self.g.region {
                    12.
                } else if [1, 6, 9, 13].contains(&r) {
                    8.
                } else {
                    10.
                };
                let font = (size * z).clamp(11., 27.) / z;
                let spaced = if r == self.g.region { 0.28 } else { 0.15 };
                let w = font * name.chars().count() as f32 * (0.6 + spaced);
                if z < 1.38 && [1, 6, 9, 13].contains(&r) {
                    continue;
                }
                if fits(
                    x,
                    y - font * 0.35,
                    w,
                    font * 1.1 + w * (a as f32).to_radians().sin().abs() * 0.44,
                    false,
                ) {
                    write!(s,r#"<text class="region" transform="translate({x} {y}) rotate({a})" font-size="{font}" letter-spacing="{spaced}em">{}</text>"#,name.to_uppercase()).unwrap()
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
            } else if p.capital() {
                2
            } else if self.g.owns(i) {
                3
            } else {
                4
            }
        });
        for i in order {
            let p = &self.w.places[i];
            let (x, y) = p.seat;
            let state = &self.g.provinces[i];
            let capital = p.capital();
            let main = i == self.selected && self.show;
            let rome = p.code == "RM";
            let city = p.city();
            let tw =
                (city.chars().count() as f32 * 7.5 + 12.).max(if matches!(self.layer, 1 | 2) {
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
            let town = matches!(self.layer, 0 | 3) && (capital || main) && z >= 1.02;
            let h = if town {
                scale * 86. + 21.
            } else if matches!(self.layer, 1 | 2) {
                46.
            } else {
                20.
            };
            let above = self.layer == 0 && !town && z >= 1.4;
            let dy = if town {
                16. - h * 0.5
            } else if matches!(self.layer, 1 | 2) {
                -4.
            } else if above {
                -11.
            } else {
                7.
            };
            let draw = (main || capital || z >= 1.4)
                && fits(
                    x,
                    y + dy * k,
                    tw * k,
                    h * k,
                    main || self.layer == 0 && i == home,
                );
            if !draw && !capital && z < 1.05 {
                continue;
            }
            write!(s,r#"<g class="town" data-action="pick:{i}" data-drop="pick:{i}" transform="translate({x} {y}) scale({k})">"#).unwrap();
            if draw && town {
                let model = if rome { "rome" } else { "town" };
                write!(s,r##"<ellipse rx="{}" ry="{}" fill="#39240b" opacity=".42"/><use href="#m{model}" transform="scale({scale})" class="model"/>"##,scale*55.,scale*17.).unwrap();
            } else {
                write!(
                    s,
                    r##"<circle r="{}" fill="#392518" stroke="#fff0b8" stroke-width="1.25"/>"##,
                    if capital { 4. } else { 2.8 }
                )
                .unwrap();
            }
            if draw {
                if main || i == home {
                    let w = tw + 23.;
                    write!(s,r##"<g transform="translate(0 11)"><rect x="{}" y="-12" width="{w}" height="25" rx="3" fill="#14222a" stroke="#f4ce79" stroke-width="1.4"/><text x="{}" y="5" font-size="15" fill="#fce38c">★</text><text class="primarycity" x="8" y="5">{city}</text></g>"##,-w/2.,12.-w/2.).unwrap();
                } else {
                    write!(
                        s,
                        r#"<text y="{}" class="city {}">{city}</text>"#,
                        if above { -7 } else { 16 },
                        if capital { "big" } else { "" }
                    )
                    .unwrap()
                }
            }
            if draw && self.layer == 0 && (main || z >= 1.35) {
                let v = self.g.approval(i, self.g.region);
                let y = if main || i == home {
                    36.
                } else if above {
                    14.
                } else {
                    30.
                };
                if fits(x, y * k + self.w.places[i].seat.1, 43. * k, 18. * k, main) {
                    write!(s,r##"<g transform="translate(0 {y})"><rect x="-20" y="-9" width="40" height="18" rx="8" fill="#17252e" stroke="{}" stroke-width="1.5"/><text class="unitcount" y="4">{v:+}</text></g>"##,opinion_color(v)).unwrap()
                }
            }
            if draw && matches!(self.layer, 1 | 2) {
                let value = if self.layer == 1
                    && let Some(k) = self.goods
                {
                    format!("{:+}", self.g.daily_balance(i, k))
                } else if self.layer == 1 {
                    format!("{:+} g", self.g.rules.income(state))
                } else {
                    format!("{}%", state.happiness)
                };
                let width = (value.len() as i32 * 7 + 14).max(43);
                write!(s,r##"<rect x="{}" y="-25" width="{width}" height="18" rx="5" fill="#152331" stroke="#f1da98"/><text class="unitcount" y="-12">{value}</text>"##,-width/2).unwrap()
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
                && (main || z >= 1.28)
                && state.troops > 0
                && (main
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
                let (a, b) = (x + side * off * k, y - 4. * k);
                if fits(a, b - 19. * k, 45. * k, 64. * k, main) {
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
                    write!(s,r##"<g class="town" data-action="{action}:{i}" {drag} data-drop="pick:{i}" transform="translate({a} {b}) scale({k})"><title>{title}</title><ellipse rx="13" ry="4" fill="#28190c" opacity=".44"/><path d="M-12 0V-58" stroke="#36251b" stroke-width="2"/><path d="M-12 -57Q-3 -61 11 -55L10 -40Q-1 -46 -12 -42Z" stroke="#ffe396" stroke-width="1.4" fill="{color}"/><use href="#eagle" x="-9" y="-56" width="14" height="14" fill="#fff3ba"/><use href="#m{model}" transform="translate(3 0) scale(.5)" class="model"/><rect x="{}" y="-2" width="{width}" height="17" rx="3" fill="#192528" stroke="#ebcc88"/><text y="10" class="unitcount">{badge}</text><g transform="translate(-12 -54)"><circle r="8" fill="#1e302d" stroke="#efcf8e"/><text y="3.5" class="unitcount">{lv}</text></g></g>"##,-width/2).unwrap()
                }
            }
        }
        for (slot, b, dx, dy) in sites {
            let i = self.selected;
            let (x, y) = self.w.places[i].seat;
            let city = self.w.places[i].city();
            let province = i;
            let (click, i) = if self.g.owns(i) {
                ("plot", slot)
            } else {
                ("pick", i)
            };
            write!(s,r##"<g class="town" data-drop="pick:{province}" data-action="{click}:{i}" transform="translate({x} {y}) scale({k}) translate({dx} {dy})"><title>{city} · {} · Lv {}</title><use href="#m{}" class="model" transform="scale(.48)"/><rect x="-15" y="0" width="30" height="13" rx="2" fill="#192528" stroke="#efcf8e"/><text y="10" class="unitcount">Lv {}</text></g>"##,b.kind.name(),b.level,b.kind.model(),b.level).unwrap()
        }
        html("labels", &s)
    }
    pub fn movement(&self) {
        let mut s = String::new();
        let mut lines = String::new();
        if self.layer == 1 {
            for route in &self.g.trade.routes {
                let d = route.deal;
                if ![d.region, d.partner].contains(&self.g.region)
                    || self.goods.is_some_and(|k| k != d.good)
                {
                    continue;
                }
                let (from, to) = d.endpoints();
                let (x, y) = self.w.places[from].seat;
                let (a, b) = self.w.places[to].seat;
                let h = distance((x, y), (a, b)) * 0.16;
                let line = format!("M{x} {y}Q{} {} {a} {b}", (x + a) * 0.5, (y + b) * 0.5 - h);
                write!(lines,r##"<path d="{line}" stroke="#142c32" stroke-width="4"/><path d="{line}" stroke="#96ffe1" stroke-width="2.4" stroke-dasharray="6 4"/>"##).unwrap();
                if distance((x, y), (a, b)) * self.scale > 90. {
                    write!(s,r##"<g class="town" data-action="open:routes" transform="translate({} {}) scale({})"><rect x="-38" y="-10" width="76" height="20" rx="6" fill="#123836" stroke="#96ffe1"/><text class="unitcount" y="4">{} {}</text></g>"##,(x+a)*0.5,(y+b-h)*0.5,1./self.scale,d.amount,crate::camp::SUPPLIES[d.good]).unwrap()
                }
            }
        }
        if self.layer == 3 {
            for a in &self.g.parties {
                let (x, y) = self.w.places[a.from].seat;
                let (u, v) = self.w.places[a.to].seat;
                let t = (self.g.now - a.start) as f32 / (a.end - a.start) as f32;
                write!(s,r##"<path d="M{x} {y}L{u} {v}" stroke="#264131" stroke-width="4"/><path d="M{x} {y}L{u} {v}" stroke="#a9f9b9" stroke-width="2.5" stroke-dasharray="5 5"/><g transform="translate({} {}) scale({})"><use href="#mworker" transform="scale(.56)"/><rect x="-31" y="3" width="62" height="17" rx="4" fill="#153d35"/><text y="15" class="unitcount">{} · {}</text></g>"##,x+(u-x)*t,y+(v-y)*t,1./self.scale,a.amount,super::duration(a.end-self.g.now)).unwrap()
            }
        }
        for o in &self.g.orders {
            if !matches!(self.layer, 0 | 3) || o.kind.armed() != (self.layer == 3) {
                continue;
            }
            let (x, y) = self.w.places[o.from].seat;
            let (a, b) = self.w.places[o.to].seat;
            let t = (self.g.now - o.start) as f32 / (o.end - o.start) as f32;
            let model = if o.kind.armed() {
                MODELS[main_unit(o.army)]
            } else {
                "envoy"
            };
            let color = if o.kind == Mission::Attack {
                "#ff9b78"
            } else {
                "#fff5b3"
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
            let mid = distance((x, y), (a, b)) * 0.22;
            let line = format!("M{x} {y}Q{} {} {a} {b}", (x + a) * 0.5, (y + b) * 0.5 - mid);
            write!(s,r##"<path d="{line}" stroke="#45301c" stroke-width="4"/><path d="{line}" stroke="{color}" stroke-width="2.6" stroke-dasharray="6 4"/><g transform="translate({} {}) scale({q})"><ellipse rx="14" ry="5" fill="#4a2d18"/>{formation}<use href="#m{model}" transform="scale(.72)" class="model"/><rect x="-28" y="2" width="56" height="17" rx="3" fill="#14222a" stroke="{color}"/><text class="unitcount" y="14">{}</text></g>"##,x+(a-x)*t,y+(b-y)*t-2.*mid*t*(1.-t),super::duration(o.end-self.g.now)).unwrap()
        }
        html("commerce", &lines);
        html("movement", &s)
    }
}
