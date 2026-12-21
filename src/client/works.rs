//! Watchtowers, walls and work crews on the live map, the build grid they stand on and the fog
//! over what the player cannot see.
use super::{
    App, attr,
    barracks::{action, cost, model},
    duration, html, notice, send,
    ui::button,
};
use crate::camp::{MODELS, count, main_unit, resize, roster};
use crate::game::{Command, number};
use crate::geo::{Point, REGIONS, distance};
use crate::siege::Siege;
use crate::sight::TOWER_SIGHT;
use crate::works::{self, Cell, MAX_CREW, MAX_LINE, TOWER_RANGE, WORKS, Work};
use std::collections::HashMap;
use std::fmt::Write;

/// The zoom the build mode frames the land around a town at, in screen pixels per square.
const BUILD_ZOOM: f32 = 18.;
/// Model units across one grid square, and the smallest a structure is drawn on screen.
const SQUARE: f32 = 37.;
const MIN_SIZE: f32 = 0.23;

impl App {
    /// The point on the ground under a position on the screen.
    pub fn ground(&self, x: f32, y: f32) -> Point {
        self.unproject((
            self.center.0 + (x - self.width * self.anchor()) / self.scale,
            self.center.1 + (y - self.height * self.mid()) / self.scale,
        ))
    }
    /// Is a projected point within the screen, with a margin in screen pixels?
    fn on_screen(&self, (x, y): Point, margin: f32) -> bool {
        let z = self.scale;
        (x - self.center.0).abs() * z < self.width * 0.5 + margin
            && (y - self.center.1).abs() * z < self.height * 0.5 + margin
    }
    pub fn seen(&self, p: Point) -> bool {
        self.g.sees(&self.w, &self.sight, p)
    }
    /// A foreign garrison shows only while the player sees its town.
    pub fn garrison_seen(&self, i: usize) -> bool {
        self.sight.friend(self.g.provinces[i].owner) || self.seen(self.w.places[i].seat)
    }
    pub fn siege_seen(&self, s: &Siege) -> bool {
        self.sight.friend(s.region)
            || self.sight.friend(s.defender)
            || self.seen(self.w.areas[s.area()].center)
    }
    /// What the player sees, as a mask: the land of its government and allies, and a circle
    /// around every garrison, column, crew and structure. The terrain shader reads it too.
    pub fn veil(&self) {
        let mut s = String::new();
        for (i, p) in self.g.provinces.iter().enumerate() {
            if self.sight.friend(p.owner) {
                write!(s, r##"<use href="#p{i}" fill="#000"/>"##).unwrap()
            }
        }
        for &((x, y), r) in &self.sight.eyes {
            write!(
                s,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="url(#eyefade)"/>"##
            )
            .unwrap()
        }
        html("veil", &s)
    }
    /// Scale of a structure model: one grid square wide up close, still visible from afar.
    fn works_scale(&self) -> f32 {
        (1. / SQUARE).max(MIN_SIZE / self.scale)
    }
    /// Structures on the map. Wall squares join their neighbours with ramparts.
    pub fn structures(&self) {
        let now = self.g.now;
        let k = self.works_scale();
        let walls: HashMap<Cell, bool> = self
            .g
            .works
            .structures
            .iter()
            .filter(|s| s.kind == Work::Wall)
            .map(|s| (s.cell, s.standing(now)))
            .collect();
        let busy: Vec<u32> = self
            .g
            .works
            .crews
            .iter()
            .filter(|c| working(c, now))
            .filter_map(|c| {
                c.sites
                    .iter()
                    .find(|&&id| self.g.works.get(id).is_some_and(|s| !s.standing(now)))
                    .copied()
            })
            .collect();
        let mut s = String::new();
        for st in &self.g.works.structures {
            let (x, y) = self.project(st.at());
            if !self.on_screen((x, y), 160.) {
                continue;
            }
            let standing = st.standing(now);
            let owner = self.g.structure_owner(st);
            let key = match (st.kind, standing) {
                (Work::Tower, true) => "watch",
                (Work::Tower, false) => "scaffold",
                (Work::Wall, true) => "wall",
                (Work::Wall, false) => "footing",
            };
            let status = if standing {
                "standing".to_string()
            } else {
                format!("ready in {}", duration(st.ready - now))
            };
            write!(
                s,
                r##"<g class="town work" data-action="structure:{}" data-busy="{}" transform="translate({x:.3} {y:.3}) scale({k})"><title>{} · {} · near {} · {status}</title><use href="#m{key}" class="model"/></g>"##,
                st.id,
                busy.contains(&st.id),
                st.kind.name(),
                REGIONS[owner],
                self.w.places[st.province].city()
            )
            .unwrap();
            if st.kind != Work::Wall || !standing {
                continue;
            }
            let (c, r) = st.cell;
            for (dc, dr) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let n = (c + dc, r + dr);
                if walls.get(&n) != Some(&true) {
                    continue;
                }
                // A corner already closed by two straight ramparts needs no diagonal.
                if dc != 0
                    && dr != 0
                    && (walls.contains_key(&(c + dc, r)) || walls.contains_key(&(c, r + dr)))
                {
                    continue;
                }
                let (u, v) = self.project(works::center(n));
                let angle = ((v - y) / self.pitch()).atan2(u - x);
                let key = if dc != 0 && dr != 0 {
                    "rampartd"
                } else {
                    "rampart"
                };
                write!(
                    s,
                    r##"<g class="rampart" transform="translate({:.3} {:.3}) scale({k})"><use href="#m{key}" class="model" data-azimuth="{angle}"/></g>"##,
                    (x + u) * 0.5,
                    (y + v) * 0.5
                )
                .unwrap()
            }
        }
        html("works", &s)
    }
    /// Work crews, sorties and the bolts watchtowers fire, drawn with the columns.
    pub fn works_units(&self, s: &mut String) {
        if self.layer != 3 || self.local {
            return;
        }
        let now = self.g.now;
        let q = 1. / self.scale;
        let running = self.g.speed > 0;
        let figure = (0.3 + self.scale * 0.006).min(0.5);
        for c in &self.g.works.crews {
            let (x, y) = self.project(c.position(now));
            if !self.on_screen((x, y), 120.) {
                continue;
            }
            let next = c
                .path
                .partition_point(|p| p.at <= now)
                .min(c.path.len() - 1);
            let (u, v) = self.project(c.path[next].point());
            let at_work = working(c, now);
            let heading = if at_work || (u - x).hypot(v - y) < 1e-4 {
                String::new()
            } else {
                format!(
                    r#" data-azimuth="{}""#,
                    ((v - y) / self.pitch()).atan2(u - x)
                )
            };
            let city = self.w.places[c.home].city();
            let what = if at_work {
                "Building"
            } else if c.sites.is_empty() {
                "Heading home"
            } else {
                "On the way"
            };
            write!(s,r##"<g data-travel="crew-{}" data-running="{running}" transform="translate({x:.3} {y:.3}) scale({q})"><title>{} workers from {city} · {what} · home in {}</title>"##,c.id,c.workers,duration(c.end()-now)).unwrap();
            for (j, (dx, dy, key)) in [
                (-10., 2., "worker"),
                (10., 5., "mason"),
                (0., -5., "worker"),
            ]
            .into_iter()
            .take(c.workers.min(3) as usize)
            .enumerate()
            {
                let (dx, dy) = if at_work {
                    // Spread around the site while they build.
                    ([-26., 24., 4.][j], [10., 6., -16.][j])
                } else {
                    (dx, dy)
                };
                write!(s,r##"<use href="#m{key}" transform="translate({dx} {dy}) scale({figure})" class="model"{heading}/>"##).unwrap()
            }
            write!(s,r##"<rect x="-12" y="8" width="24" height="15" rx="3" fill="#153d35" stroke="#a9f9b9"/><text y="19.5" class="unitcount">{}</text></g>"##,c.workers).unwrap()
        }
        for x in &self.g.works.sorties {
            let p = x.position(now);
            let (a, b) = self.project(p);
            let color = if self.sight.friend(x.region) {
                "#ff9b78"
            } else {
                "#ff5f5f"
            };
            let mut d = String::new();
            let rest = x.path.partition_point(|w| w.at <= now);
            write!(d, "M{a:.3} {b:.3}").unwrap();
            for w in &x.path[rest.min(x.path.len())..] {
                let (u, v) = self.project(w.point());
                write!(d, "L{u:.3} {v:.3}").unwrap()
            }
            write!(s,r##"<path d="{d}" stroke="#45301c" stroke-width="4"/><path d="{d}" stroke="{color}" stroke-width="2.2" stroke-dasharray="3 6"/>"##).unwrap();
            if !self.on_screen((a, b), 120.) {
                continue;
            }
            let next = rest.min(x.path.len() - 1);
            let (u, v) = self.project(x.path[next].point());
            let angle = ((v - b) / self.pitch()).atan2(u - a);
            let label = match x.assault() {
                Some((start, end)) if (start..end).contains(&now) => {
                    format!("Razing · {}", duration(end - now))
                }
                _ => format!(
                    "{} · {}",
                    number(count(x.army) as i64),
                    duration(x.end() - now)
                ),
            };
            let width = (label.chars().count() as i32 * 7 + 12).max(56);
            write!(s,r##"<g data-travel="sortie-{}" data-running="{running}" transform="translate({a:.3} {b:.3}) scale({q})"><title>{} troops of {} off the road</title><ellipse rx="14" ry="5" fill="#4a2d18"/><use href="#m{}" transform="scale(.66)" class="model" data-azimuth="{angle}"/><rect x="{}" y="2" width="{width}" height="17" rx="3" fill="#24160f" stroke="{color}"/><text class="unitcount" y="14">{label}</text></g>"##,x.id,number(count(x.army) as i64),REGIONS[x.region],MODELS[main_unit(x.army)],-width/2).unwrap()
        }
        // Watchtowers in range of an enemy force fire on it every half hour.
        let tall = 100. * 0.925 * self.works_scale() * (1. - self.pitch() * self.pitch()).sqrt();
        for st in &self.g.works.structures {
            if let Some(t) = self.g.tower_target(&self.w, st) {
                let (x, y) = self.project(st.at());
                let (u, v) = self.project(t);
                let hue = if self.sight.friend(self.g.structure_owner(st)) {
                    "#ffd27a"
                } else {
                    "#ff6b5b"
                };
                let lift = (u - x).hypot(v - y) * 0.35;
                let top = y - tall;
                for (k, bend) in [(0, 1.), (1, 0.6)] {
                    write!(s,r##"<path class="volley v{k}" d="M{x:.3} {top:.3}Q{:.3} {:.3} {u:.3} {v:.3}" stroke="{hue}"/>"##,(x+u)*0.5,(top+v)*0.5-lift*bend).unwrap()
                }
                write!(s,r##"<circle class="impact" cx="{u:.3}" cy="{v:.3}" r="{:.3}" fill="{hue}"/><circle class="impact" cx="{x:.3}" cy="{top:.3}" r="{:.3}" fill="#fff3c4"/>"##,7.*q,3.5*q).unwrap()
            }
        }
    }
    /// The squares the current placement covers: one for a watchtower, a straight line from
    /// where the wall starts for a wall.
    fn squares(&self) -> Vec<Cell> {
        let Some(h) = self.hover else { return vec![] };
        match self.fortify {
            Some(Work::Wall) => {
                let Some(a) = self.anchor else {
                    return vec![h];
                };
                let mut cells = works::line(a, h);
                if self.chain {
                    // The line goes on from the last square already ordered.
                    cells.remove(0);
                }
                cells.truncate(MAX_LINE);
                cells
            }
            Some(Work::Tower) => vec![h],
            None => vec![],
        }
    }
    /// The placement preview in map coordinates: the grid, the squares taken, the squares
    /// under the pointer and, for a watchtower, its range and sight.
    pub fn ghost(&self) {
        let Some(kind) = self.fortify else {
            html("ghost", "");
            return;
        };
        let (cx, cy) = self.unproject(self.center);
        let reach = (self.width.hypot(self.height) / self.scale / self.pitch()).min(900.);
        let (x0, y0) = ((cx - reach).floor(), (cy - reach).floor());
        let mut s = format!(
            r##"<rect class="cells" x="{x0}" y="{y0}" width="{}" height="{}" fill="url(#cells)"/>"##,
            2. * reach + 2.,
            2. * reach + 2.
        );
        for st in &self.g.works.structures {
            if distance(st.at(), (cx, cy)) > reach {
                continue;
            }
            let (c, r) = st.cell;
            write!(
                s,
                r#"<rect class="taken" x="{c}" y="{r}" width="1" height="1"/>"#
            )
            .unwrap();
            if st.kind == Work::Tower && st.standing(self.g.now) {
                let (x, y) = st.at();
                let class = if self.sight.friend(self.g.structure_owner(st)) {
                    "range"
                } else {
                    "range hostile"
                };
                write!(
                    s,
                    r#"<circle class="{class}" cx="{x}" cy="{y}" r="{TOWER_RANGE}"/>"#
                )
                .unwrap()
            }
        }
        let cells = self.squares();
        for &(c, r) in &cells {
            let ok = self.g.site_check(&self.w, (c, r)).is_ok();
            write!(
                s,
                r#"<rect class="{}" x="{c}" y="{r}" width="1" height="1"/>"#,
                if ok { "site" } else { "site blocked" }
            )
            .unwrap()
        }
        if let Some((c, r)) = self.anchor
            && kind == Work::Wall
        {
            write!(
                s,
                r#"<rect class="start" x="{c}" y="{r}" width="1" height="1"/>"#
            )
            .unwrap()
        }
        if kind == Work::Tower
            && let Some(&cell) = cells.first()
        {
            let (x, y) = works::center(cell);
            write!(s,r#"<circle class="range" cx="{x}" cy="{y}" r="{TOWER_RANGE}"/><circle class="sight" cx="{x}" cy="{y}" r="{TOWER_SIGHT}"/>"#).unwrap()
        }
        html("ghost", &s)
    }
    /// One line for the hint bar while placing.
    pub fn fortify_hint(&self) -> Option<String> {
        let kind = self.fortify?;
        let cells = self.squares();
        let price = cost(self.g.works_price(kind, cells.len().max(1)));
        let from = cells
            .first()
            .and_then(|&c| self.crew_home(c))
            .map_or(String::new(), |i| {
                format!(" · workers from {}", self.w.places[i].city())
            });
        Some(match (kind, self.anchor) {
            (Work::Wall, None) => {
                format!("Click the square where the wall starts{from} · Esc to stop")
            }
            (Work::Wall, Some(_)) if cells.is_empty() => {
                "Click where the wall goes next · Esc to cancel".into()
            }
            (Work::Wall, Some(_)) => format!(
                "Click where it ends · {} squares · {price}{from} · Esc to cancel",
                cells.len()
            ),
            _ => format!("Click a square inside your borders · {price}{from} · Esc to stop"),
        })
    }
    /// The town of yours nearest a site with workers to spare.
    fn crew_home(&self, cell: Cell) -> Option<usize> {
        let p = works::center(cell);
        (0..self.w.places.len())
            .filter(|&i| self.g.owns(i) && self.g.crew_room(i) > 0)
            .min_by(|&a, &b| {
                distance(self.w.places[a].seat, p).total_cmp(&distance(self.w.places[b].seat, p))
            })
    }
    /// Build mode for a kind of structure, or none.
    pub fn set_fortify(&mut self, kind: Option<Work>) {
        self.fortify = kind;
        self.anchor = None;
        self.chain = false;
        attr(
            "game",
            "data-build",
            match kind {
                Some(Work::Tower) => "tower",
                Some(Work::Wall) => "wall",
                None => "",
            },
        );
        if kind.is_some() && self.scale < BUILD_ZOOM * 0.6 {
            // Frame the land around the town at a zoom where squares are easy to click.
            self.center = self.at(self.selected);
            self.scale = BUILD_ZOOM.min(super::map::MAX_SCALE);
            self.view();
            self.labels();
            self.movement();
            self.atmosphere();
        }
        self.ghost();
        self.tools();
        self.panel()
    }
    pub fn works_action(&mut self, cmd: &str, data: &str, x: f32, y: f32) {
        let id = data.parse::<u32>().unwrap_or_default();
        match cmd {
            "fortify" => {
                let kind = WORKS.get(id as usize).copied();
                if kind.is_some() && self.fortify == kind {
                    self.set_fortify(None)
                } else {
                    self.local = false;
                    self.reset_selection();
                    self.set_fortify(kind)
                }
            }
            "crew" => {
                let step = data.parse::<i32>().unwrap_or_default();
                self.crew = (self.crew as i32 + step).clamp(1, MAX_CREW as i32) as u32;
                self.panel();
                self.tools()
            }
            "hover" => {
                let cell = works::cell_at(self.ground(x, y));
                if self.hover != Some(cell) {
                    self.hover = Some(cell);
                    self.ghost();
                    if let Some(hint) = self.fortify_hint() {
                        html("hint", &hint)
                    }
                }
            }
            "place" => self.place(x, y),
            "recall" => send(Command::Recall(id)),
            "teardown" => {
                send(Command::Demolish(id));
                self.open("")
            }
            "structure" => {
                self.structure = Some(id);
                self.open("structure")
            }
            "raze" => {
                let from = id as usize;
                if let Some(target) = self.structure
                    && from < self.g.camps.len()
                {
                    let troops = self.g.provinces[from].troops.min(3000);
                    let army = resize(self.g.camps[from].army, troops);
                    if count(army) == 0 {
                        notice("No troops there");
                        return;
                    }
                    send(Command::Raze { from, target, army })
                }
            }
            _ => {}
        }
    }
    fn place(&mut self, x: f32, y: f32) {
        let Some(kind) = self.fortify else { return };
        let cell = works::cell_at(self.ground(x, y));
        self.hover = Some(cell);
        if kind == Work::Wall && self.anchor.is_none() {
            match self.g.site_check(&self.w, cell) {
                Ok(_) => {
                    self.anchor = Some(cell);
                    self.chain = false;
                    self.ghost();
                    self.tools()
                }
                Err(e) => notice(e.as_str()),
            }
            return;
        }
        let cells = self.squares();
        if cells.is_empty() {
            return;
        }
        if let Some(e) = cells
            .iter()
            .find_map(|&c| self.g.site_check(&self.w, c).err())
        {
            notice(e.as_str());
            return;
        }
        let Some(from) = self.crew_home(cells[0]) else {
            notice("No workers to spare in your towns");
            return;
        };
        let workers = self.crew.min(self.g.crew_room(from));
        send(Command::Build {
            from,
            kind,
            cells: cells.clone(),
            workers,
        });
        if kind == Work::Wall {
            // The next click goes on from the end of this stretch.
            self.anchor = cells.last().copied();
            self.chain = true;
            self.ghost();
            self.tools()
        } else {
            self.set_fortify(None)
        }
    }
    /// The Fortify tab: build mode, crew size, crews out and the structures of the province.
    pub fn fortify_tab(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let mut s = format!(
            "<div class='line'><b>{} workers to spare</b><span>{} out building</span></div>",
            g.crew_room(id),
            g.away(id)
        );
        write!(
            s,
            "<div class='line'><b>Crew of {}</b>{}{}</div>",
            self.crew,
            action("crew:-1", "−", "tiny", self.crew <= 1),
            action("crew:1", "+", "tiny", self.crew >= MAX_CREW)
        )
        .unwrap();
        for (k, kind) in WORKS.into_iter().enumerate() {
            let hours = duration((kind.labor() + self.crew as i64 - 1) / self.crew as i64);
            let what = match kind {
                Work::Tower => "Sees 14 km · fires on enemy troops within 5 km",
                Work::Wall => "Stops enemy columns on the roads it crosses",
            };
            let per = if kind == Work::Wall { " a square" } else { "" };
            write!(s,"<button class='row fortify' data-action='fortify:{k}' aria-pressed='{}'>{}<div><b>{}</b><small>{}{per} · {hours} of work</small><small>{what}</small></div></button>",self.fortify==Some(kind),model(kind.model()),kind.name(),cost(kind.price())).unwrap()
        }
        if self.fortify.is_some() {
            s += "<p class='tip'>Click squares on the map · Esc to stop. Workers walk the roads, then cross open country three times slower</p>"
        }
        let crews: Vec<_> = g.works.crews.iter().filter(|c| c.home == id).collect();
        if !crews.is_empty() {
            s += "<h3>Crews out</h3>";
            for c in crews {
                let what = if working(c, g.now) {
                    "Building"
                } else if c.sites.is_empty() {
                    "Heading home"
                } else {
                    "On the way"
                };
                write!(
                    s,
                    "<div class='line'><b>{} workers · {what}</b><span>home in {}</span>{}</div>",
                    c.workers,
                    duration(c.end() - g.now),
                    if c.sites.is_empty() {
                        String::new()
                    } else {
                        action(&format!("recall:{}", c.id), "Recall", "tiny", false)
                    }
                )
                .unwrap()
            }
        }
        let mut here: Vec<_> = g
            .works
            .structures
            .iter()
            .filter(|s| s.province == id)
            .collect();
        if !here.is_empty() {
            here.sort_by_key(|s| (s.kind as u8, s.ready));
            write!(s, "<h3>Structures · {}</h3>", here.len()).unwrap();
            for st in here.into_iter().take(12) {
                let status = if st.standing(g.now) {
                    "Standing".to_string()
                } else {
                    format!("Ready in {}", duration(st.ready - g.now))
                };
                write!(s,"<button class='row' data-action='structure:{}'>{}<div><b>{}</b><small>{status}</small></div></button>",st.id,model(st.kind.model()),st.kind.name()).unwrap()
            }
        }
        s
    }
    /// A structure's card: what it does and what can be done to it.
    pub fn structure_view(&self) -> (String, String) {
        let g = &self.g;
        let Some(st) = self.structure.and_then(|id| g.works.get(id)) else {
            return (
                "Structure".into(),
                "<p class='tip'>It no longer stands</p>".into(),
            );
        };
        let owner = g.structure_owner(st);
        let city = self.w.places[st.province].city();
        let mut s = format!(
            "<div class='line'><b>{}</b><span>near {city}</span></div>",
            REGIONS[owner]
        );
        let status = if st.standing(g.now) {
            "Standing".to_string()
        } else {
            format!("Ready in {}", duration(st.ready - g.now))
        };
        write!(s, "<p>{status}</p>").unwrap();
        s += match st.kind {
            Work::Tower => {
                "<p class='tip'>Sees 14 km around. Every half hour it fires on the nearest enemy force within 5 km</p>"
            }
            Work::Wall => {
                "<p class='tip'>Enemy columns stop where their road crosses it until they break through</p>"
            }
        };
        if owner == g.region {
            s += &button(
                &format!("teardown:{}", st.id),
                "close",
                "Tear down",
                "danger",
            );
        } else {
            let seat = st.at();
            let mut armies: Vec<usize> = (0..self.w.places.len())
                .filter(|&j| g.owns(j) && g.provinces[j].troops > 0)
                .collect();
            armies.sort_by_cached_key(|&j| distance(self.w.places[j].seat, seat) as i64);
            if !g.diplomacy.at_war(g.region, owner) {
                write!(
                    s,
                    "<p class='shortage'>Razing it is an act of war on {}</p>",
                    REGIONS[owner]
                )
                .unwrap()
            }
            if armies.is_empty() {
                s += "<p class='missing'>You have no army to send</p>"
            } else {
                s += "<h3>Raze with</h3>";
                for j in armies.into_iter().take(4) {
                    let army = resize(g.camps[j].army, g.provinces[j].troops.min(3000));
                    write!(s,"<button class='row' data-action='raze:{j}'>{}<div><b>{}</b><small>{}</small></div><strong>{} km</strong></button>",super::art::icon("swords"),self.w.places[j].city(),roster(army,g.levels[g.region]),(distance(self.w.places[j].seat,seat)*works::KM) as i64).unwrap()
                }
                s += "<p class='tip'>Troops leave the road for open country, three times slower</p>"
            }
        }
        (st.kind.name().into(), s)
    }
}
/// Is the crew at a site, building?
fn working(c: &works::Crew, now: i64) -> bool {
    let k = c.path.partition_point(|p| p.at <= now);
    k > 0 && k < c.path.len() && c.path[k - 1].point() == c.path[k].point()
}
