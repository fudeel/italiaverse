//! All control flow, view state and interface generation live in Rust.
mod art;
mod barracks;
mod cabinet;
mod council;
mod fleet;
mod market;
use crate::camp::*;
mod dialogs;
mod effects;
mod field;
use crate::field::*;
use field::PEOPLE;
mod hud;
mod map;
mod models;
mod roads;
mod treaties;
mod ui;
mod victory;
use crate::{game::*, geo::*};
use std::cell::RefCell;
use std::collections::BTreeMap;
#[link(wasm_import_module = "host")]
unsafe extern "C" {
    #[link_name = "html"]
    fn mount(p: *const u8, n: usize, q: *const u8, m: usize);
    #[link_name = "attr"]
    fn attribute(p: *const u8, n: usize, q: *const u8, m: usize, v: *const u8, k: usize);
    fn post(p: *const u8, n: usize);
    fn alert(p: *const u8, n: usize);
    fn mesh(p: *const u8, n: usize, angle: f32, vertices: *const f32, floats: usize);
}
fn html(id: &str, s: &str) {
    unsafe { mount(id.as_ptr(), id.len(), s.as_ptr(), s.len()) }
}
fn attr(id: &str, k: &str, v: &str) {
    unsafe {
        attribute(
            id.as_ptr(),
            id.len(),
            k.as_ptr(),
            k.len(),
            v.as_ptr(),
            v.len(),
        )
    }
}
fn notice(s: &str) {
    unsafe { alert(s.as_ptr(), s.len()) }
}
fn send(cmd: Command) {
    let s = serde_json::to_string(&cmd).unwrap();
    unsafe { post(s.as_ptr(), s.len()) }
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
#[unsafe(no_mangle)]
pub extern "C" fn allocate(n: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; n].into_boxed_slice()) as *mut u8
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn event(ptr: *mut u8, len: usize, x: f32, y: f32, z: f32) {
    // The bridge returns the allocation issued above once, unchanged in size.
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let s = std::str::from_utf8(&bytes).unwrap();
    APP.with(|app| {
        let mut app = app.borrow_mut();
        if let Some(data) = s.strip_prefix("geo:") {
            let w = World::new(data);
            let g = Game::new(&w, 11);
            let marinas = effects::marinas(&w);
            html("art", &art::definitions());
            map::init(&w);
            *app = Some(App {
                portal: false,
                selected: g.home(&w),
                w,
                g,
                center: (0., 0.),
                scale: 1.8,
                width: 0.,
                height: 0.,
                show: true,
                initialized: false,
                dialog: String::new(),
                layer: 0,
                local: false,
                group: None,
                tax_draft: None,
                goods: None,
                deal: None,
                weekly: false,
                tracking: None,
                ledger: 0,
                inclined: true,
                bearing: 0.,
                elevation: 41.,
                qty: 0,
                speed: 1,
                source: 0,
                mission: Mission::Attack,
                tab: 0,
                plot: 2,
                force: [0; 3],
                aim: None,
                negotiating: false,
                confirming: false,
                marinas,
                effects: true,
                lens: 0,
                peer: 0,
                draft: Default::default(),
                reform: None,
                pay: None,
                notes: vec![],
                name: "Player".into(),
            });
        } else if let Some(a) = app.as_mut() {
            a.handle(s, x, y, z)
        }
    })
}
struct App {
    portal: bool,
    w: World,
    g: Game,
    selected: usize,
    show: bool,
    initialized: bool,
    center: Point,
    scale: f32,
    width: f32,
    height: f32,
    dialog: String,
    layer: usize,
    local: bool,
    group: Option<usize>,
    tax_draft: Option<u32>,
    goods: Option<usize>,
    deal: Option<crate::economy::Deal>,
    weekly: bool,
    tracking: Option<(u32, bool)>,
    ledger: usize,
    inclined: bool,
    bearing: f32,
    elevation: f32,
    qty: u32,
    speed: u32,
    source: usize,
    mission: Mission,
    tab: usize,
    plot: usize,
    force: Army,
    /// Origin and province under a dragged force, for the live route preview.
    aim: Option<(usize, usize)>,
    /// Keep the planning dialog open while a passage request is answered.
    negotiating: bool,
    /// The march plan shows its conflicts once more before an attack or a trespass.
    confirming: bool,
    /// Sea spots near each seat where yachts anchor.
    marinas: Vec<Vec<Point>>,
    /// Weather, smoke and festivities on the map.
    effects: bool,
    /// Political lens: opinion or treaties.
    lens: usize,
    /// The government on the diplomacy screen.
    peer: usize,
    /// The deal being drafted for the peer.
    draft: crate::treaty::Offer,
    /// A reform being drafted on the government screen.
    reform: Option<(crate::politics::Form, Vec<crate::politics::Card>)>,
    /// Army pay on the ledger slider before it is applied.
    pay: Option<u32>,
    /// Events addressed to this seat, newest first, until dismissed.
    notes: Vec<Event>,
    /// The name this browser joins an online game with.
    name: String,
}
fn duration(m: i64) -> String {
    if m >= 60 {
        format!("{}h {:02}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}
fn time(m: i64) -> String {
    format!("{:02}:{:02}", m % 1440 / 60, m % 60)
}
fn date(m: i64) -> String {
    let mut days = m / 1440;
    let mut year = 2026;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let count = 365 + leap as i64;
        if days < count {
            for (mo, len) in [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]
            .into_iter()
            .zip([31, 28 + leap as i64, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31])
            {
                if days < len {
                    return format!("{} {mo} {year}", days + 1);
                }
                days -= len
            }
        }
        days -= count;
        year += 1;
    }
}
impl App {
    fn receive(&mut self, s: &str, ok: bool) {
        let g: Game = serde_json::from_str(s).unwrap();
        let negotiated = ok && std::mem::take(&mut self.negotiating);
        let ok = ok && !negotiated;
        if negotiated
            && let Some(item) = g.log.first()
            && self.g.log.first() != Some(item)
        {
            notice(&item.message)
        }
        let switching =
            !self.initialized || self.g.region != g.region || ok && self.dialog == "confirm";
        let show_result =
            g.victory.finished() && (switching || g.victory.result != self.g.victory.result);
        if switching {
            self.notes.clear();
            self.reform = None;
            self.pay = None;
            self.draft = Default::default();
        } else if !ok && !negotiated {
            let old = std::mem::take(&mut self.g.log);
            self.collect_notes(&old, &g);
            self.g.log = old;
        }
        if negotiated {
            self.reform = None;
            self.pay = None;
        }
        let orders =
            g.orders != self.g.orders || g.parties != self.g.parties || g.sieges != self.g.sieges;
        let changes = switching
            || g.players != self.g.players
            || g.diplomacy != self.g.diplomacy
            || g.trade != self.g.trade
            || g.now / 1440 != self.g.now / 1440
            || g.provinces != self.g.provinces
            || g.levels != self.g.levels
            || g.rules != self.g.rules;
        let redraw = changes
            || g.victory != self.g.victory
            || ok
            || orders
            || g.speed != self.g.speed
            || g.regions != self.g.regions
            || self.g.log != g.log;
        let id = self.selected;
        let fresh = g.camps[id] != self.g.camps[id];
        let jobs_changed = g.camps[id].assigned != self.g.camps[id].assigned
            || g.camps[id].fishing != self.g.camps[id].fishing;
        let worker_move = ok && self.dialog == "transfer";
        if g.speed > 0 {
            self.speed = g.speed
        }
        if ok && self.dialog == "confirm" {
            self.speed = 1
        }
        if ok && self.dialog == "send" && orders {
            let a = self.at(self.source);
            let b = self.at(id);
            self.scale = (self.width.min(self.height) * 0.63 / distance(a, b).max(1.))
                .clamp(self.min_scale(), 4.4);
            self.center = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5 - 16. / self.scale);
            self.local = false;
            self.view();
            notice(if !self.portal && g.speed == 0 {
                "On the way · Space to play"
            } else {
                "On the way"
            })
        }
        if ok
            && matches!(
                self.dialog.as_str(),
                "" | "relations" | "routes" | "deal" | "war" | "diplomacy"
            )
            && self.g.log != g.log
            && let Some(item) = g.log.first()
        {
            notice(&item.message)
        }
        let launched = if ok && self.dialog == "exchange" {
            g.trade
                .shipments
                .iter()
                .rev()
                .find(|s| {
                    Some(s.deal) == self.deal
                        && !self.g.trade.shipments.iter().any(|old| old.id == s.id)
                })
                .map(|s| s.id)
        } else {
            None
        };
        self.g = g;
        if switching {
            self.tracking = None;
            self.ledger = 0;
            self.deal = None;
            self.goods = None;
            self.selected = self.g.home(&self.w);
            self.focus(self.selected);
            self.view();
            self.initialized = true;
            self.tab = 3;
            self.reset_selection();
            self.local = false;
        }
        if let Some(id) = launched {
            self.follow(id, false);
        } else if let Some((id, _)) = self.tracking
            && self.g.trade.shipments.iter().all(|s| s.id != id)
        {
            self.tracking = None;
            self.focus(self.selected);
            self.view();
            notice("Shipment delivered");
        }
        if worker_move {
            self.reset_selection();
            self.local = false;
            notice("Workers on the way")
        }
        if self.dialog != "send" {
            if !self.g.owns(self.selected) {
                self.local = false;
                self.reset_selection()
            }
            if let Some(r) = self.group {
                let max = self.g.camps[self.selected].group(r);
                if max == 0 || ok && jobs_changed {
                    self.reset_selection()
                } else {
                    self.qty = self.qty.min(max)
                }
            }
            for (v, n) in self.force.iter_mut().zip(self.g.camps[self.selected].army) {
                *v = (*v).min(n)
            }
        }
        if show_result {
            self.open("result")
        } else if ok && self.dialog == "objectives" {
            self.open("victory")
        } else if ok && self.dialog == "victory" && !switching {
            self.dialog_view()
        } else if ok || switching {
            self.tax_draft = None;
            if self.dialog == "send" {
                // A dispatched army leaves the selection.
                self.dialog.clear();
                self.reset_selection()
            }
            self.open("")
        } else if self.dialog == "send" && redraw {
            if !self.g.owns(self.source)
                || self.source == id
                || self.g.owns(id) != (self.mission == Mission::Transfer)
            {
                self.open("");
                notice("Control changed · plan again")
            } else if self.mission.armed() {
                self.preview()
            } else if changes {
                self.dialog_view()
            }
        } else if self.dialog == "exchange" {
            if self.deal.is_some_and(|d| {
                !self.g.owns(d.home) || self.g.provinces[d.other].owner != d.partner
            }) {
                self.open("");
                notice("Control changed · plan again");
            } else {
                html("terms", &self.terms());
            }
        } else if self.dialog == "deal" {
            if !self.g.active_region(self.draft.to) {
                self.open("diplomacy")
            } else if redraw {
                html("verdict", &self.verdict())
            }
        } else if matches!(
            self.dialog.as_str(),
            "orders" | "active" | "transfer" | "relations" | "routes" | "ledger"
        ) || matches!(
            self.dialog.as_str(),
            "log"
                | "economy"
                | "peace"
                | "governments"
                | "nation"
                | "diplomacy"
                | "proposals"
                | "government"
                | "rankings"
                | "victory"
                | "result"
                | "war"
        ) && (redraw || negotiated)
        {
            self.dialog_view()
        }
        if redraw {
            self.header();
            self.tools()
        } else {
            html("date", &date(self.g.now));
            html("time", &time(self.g.now))
        }
        if changes
            || orders
            || ok
            || redraw && self.layer == 3
            || self.layer == 1 && self.goods.is_some() && fresh
        {
            self.land();
            self.labels();
            self.select_border()
        }
        if redraw
            || self.layer == 3 && fresh
            || self.layer == 1 && fresh
            || self.layer == 1 && !self.g.trade.shipments.is_empty()
            || !self.g.orders.is_empty()
            || self.g.field_events().next().is_some()
        {
            self.panel()
        }
        if changes
            || orders
            || !self.g.orders.is_empty()
            || !self.g.parties.is_empty()
            || !self.g.sieges.is_empty()
            || self.layer == 1 && !self.g.trade.shipments.is_empty()
        {
            self.movement()
        }
        self.atmosphere()
    }
    fn pick(&mut self, id: usize, focus: bool) {
        self.open("");
        self.tracking = None;
        if self.ledger == 1 {
            self.ledger = 0;
        }
        self.reset_selection();
        self.local = false;
        self.tab = 3;
        self.selected = id;
        self.show = true;
        if focus {
            self.focus(id);
            self.view();
        }
        self.movement();
        self.labels();
        self.select_border();
        self.tools();
        self.panel()
    }
    fn toggle(&mut self) {
        if self.g.victory.finished() {
            return self.open("result");
        }
        send(Command::Speed(if self.g.speed == 0 {
            self.speed
        } else {
            0
        }))
    }
    /// Civilian missions may start anywhere you hold, nearest first. Armies start only from
    /// the army the player selects.
    fn origins(&self) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.w.places.len())
            .filter(|&i| self.g.owns(i) && i != self.selected)
            .collect();
        let seat = self.w.places[self.selected].seat;
        ids.sort_by_cached_key(|&i| distance(self.w.places[i].seat, seat) as i64);
        ids
    }
    fn order(&mut self, k: Mission) {
        self.mission = k;
        self.source = self.origins().first().copied().unwrap_or(0);
        self.open("send");
        self.frame_route()
    }
    fn open(&mut self, dialog: &str) {
        if dialog == "camp" {
            self.start_camp();
            return;
        }
        self.negotiating = false;
        self.confirming = false;
        if self.dialog == "send" && dialog.is_empty() {
            // Cancelling a march plan keeps its army selected for the next order.
            if self.planning() && self.g.owns(self.source) {
                self.selected = self.source
            } else {
                self.reset_selection()
            }
        }
        self.dialog = dialog.into();
        self.dialog_view();
        if self.initialized {
            self.tools()
        }
    }
    fn handle(&mut self, s: &str, x: f32, y: f32, z: f32) {
        if s == "portal" {
            self.portal = true;
            return;
        }
        let (cmd, data) = s.split_once(':').unwrap_or((s, ""));
        let id = data.parse::<usize>().unwrap_or_default();
        if self.portal
            && (matches!(
                cmd,
                "play"
                    | "next"
                    | "speed"
                    | "jump"
                    | "arrive"
                    | "finish"
                    | "free-play"
                    | "switch"
                    | "join"
            ) || (cmd == "key" && matches!(data, " " | "n"))
                || (cmd == "open"
                    && matches!(
                        data,
                        "time" | "regions" | "admin" | "objectives" | "edit" | "confirm"
                    )))
        {
            return;
        }
        // Before the host seats this browser only the join screen and the camera respond.
        if !self.initialized
            && !matches!(
                cmd,
                "state"
                    | "ok"
                    | "lobby"
                    | "name"
                    | "join"
                    | "resize"
                    | "wheel"
                    | "pinch"
                    | "pan"
                    | "orbit"
                    | "north"
                    | "in"
                    | "out"
                    | "tilt"
                    | "mode"
            )
        {
            return;
        }
        match cmd {
            "resize" => {
                self.width = x;
                self.height = y.max(120.);
                self.scale = self.scale.max(self.min_scale());
                if self.tracking.is_some() {
                    self.frame_shipment()
                }
                self.view();
                if self.initialized {
                    self.tools();
                    self.labels();
                    self.movement()
                }
            }
            "state" | "ok" => self.receive(data, cmd == "ok"),
            "lobby" => {
                if let Ok(lobby) = serde_json::from_str::<hud::Lobby>(data) {
                    // A seat lost to another browser asks for a region again.
                    self.initialized = false;
                    self.lobby_view(&lobby)
                }
            }
            "name" => self.name = data.trim().chars().take(crate::lobby::MAX_NAME).collect(),
            "join" => send(Command::Join {
                region: id,
                name: if crate::lobby::valid_name(&self.name) {
                    self.name.trim().into()
                } else {
                    "Player".into()
                },
            }),
            "wheel" => self.zoom(if z < 0. { 1.17 } else { 1. / 1.17 }, x, y),
            "pinch" => self.zoom(z, x, y),
            "pan" => {
                self.center.0 -= x / self.scale;
                self.center.1 -= y / self.scale;
                self.view()
            }
            "orbit" => self.orbit(x, y),
            "north" => self.orbit(-self.bearing, 41. - self.elevation),
            "in" | "out" => self.zoom(
                if cmd == "in" { 1.3 } else { 1. / 1.3 },
                self.width * self.anchor(),
                self.height * self.mid(),
            ),
            "key" => match data {
                "Escape" if self.confirming => {
                    self.confirming = false;
                    self.dialog_view()
                }
                "Enter" if self.confirming => self.launch(),
                "Escape" => {
                    self.aim = None;
                    if self.dialog.is_empty() {
                        self.tracking = None;
                        if self.group.is_none() && count(self.force) == 0 {
                            self.local = false
                        }
                        self.reset_selection();
                        self.redraw()
                    } else {
                        let plan = self.dialog == "send";
                        self.open("");
                        if plan {
                            self.redraw();
                            self.route_view()
                        }
                    }
                }
                "1" | "2" | "3" | "4" => self.mode(data.parse::<usize>().unwrap() - 1),
                " " => self.toggle(),
                "+" | "=" => self.handle("in", 0., 0., 0.),
                "-" => self.handle("out", 0., 0., 0.),
                "Home" | "h" => self.handle("home", 0., 0., 0.),
                "f" => self.handle("fit", 0., 0., 0.),
                "q" => self.orbit(-20., 0.),
                "e" => self.orbit(20., 0.),
                "r" => self.handle("north", 0., 0., 0.),
                "n" => self.handle("next", 0., 0., 0.),
                "l" => self.open("log"),
                "?" => self.open("help"),
                "g" => self.open("government"),
                "d" => self.open("diplomacy"),
                "b" => self.open("ledger"),
                "w" => self.open("rankings"),
                "v" => self.open("victory"),
                "a" if self.layer == 3 && self.dialog.is_empty() && self.g.owns(self.selected) => {
                    self.choose_force(self.g.camps[self.selected].army);
                    self.redraw()
                }
                _ => {}
            },
            "review" => {
                self.confirming = false;
                self.dialog_view()
            }
            "launch" if self.confirming => self.launch(),
            "home" => self.pick(self.g.home(&self.w), true),
            "fit" => {
                self.bearing = 0.;
                self.elevation = 41.;
                self.scale = self.fit_scale();
                self.center = (
                    11. + (self.anchor() - 0.5) * self.width / self.scale,
                    68. * self.pitch() + (self.mid() - 0.46) * self.height / self.scale,
                );
                self.open("");
                self.local = false;
                self.show = true;
                self.tools();
                self.select_border();
                self.panel();
                self.view();
                self.labels();
                self.movement();
                self.atmosphere()
            }
            "pick" if self.planning() => self.retarget(id),
            "radial" => html("radial", &self.radial_menu(id)),
            "pick" => self.destination(id),
            "aim" => {
                // The bridge reports the dragged token and the province under the pointer.
                let aim = data.split_once('|').and_then(|(origin, target)| {
                    let to = target.strip_prefix("pick:")?.parse().ok()?;
                    let from = match origin.split_once(':') {
                        Some(("soldiers", n)) => n.parse().ok()?,
                        _ => self.selected,
                    };
                    Some((from, to))
                });
                if aim != self.aim {
                    self.aim = aim;
                    self.route_view()
                }
            }
            "passage" => {
                if let Some((owner, list)) = data.split_once(':')
                    && let Ok(owner) = owner.parse()
                {
                    let areas = list.split(',').filter_map(|a| a.parse().ok()).collect();
                    self.negotiating = !self.dialog.is_empty();
                    send(Command::Passage(owner, areas))
                }
            }
            // While planning, clicking one of your armies makes it the one that marches.
            "soldiers" if self.planning() && id != self.selected && self.g.owns(id) => {
                self.plan_from(id)
            }
            // Selected workers go to the town clicked. Selected troops switch to the army clicked.
            "soldiers" | "hands" if id != self.selected && self.group.is_some() => {
                self.destination(id)
            }
            "plot" if self.group.is_some() => self.work_here(3),
            "plot"
                if self.local
                    && count(self.force) > 0
                    && self.g.camps[self.selected].plots[id]
                        .is_some_and(|b| b.kind.bonus(self.g.scale) > 0) =>
            {
                self.post_force(LOTS[id].0 as f32, LOTS[id].1 as f32)
            }
            "go" => {
                if matches!(self.dialog.as_str(), "economy" | "ledger") {
                    self.ledger = 2;
                }
                self.pick(id, true)
            }
            "target" => {
                if count(self.force) == 0 {
                    self.choose_force(resize(
                        self.g.camps[self.selected].army,
                        self.g.provinces[self.selected].troops.div_ceil(2),
                    ))
                }
                if count(self.force) > 0 {
                    self.destination(id)
                } else {
                    notice("Train troops here first")
                }
            }
            "open" => {
                let send = self.dialog == "send";
                self.open(data);
                if send {
                    self.redraw()
                }
            }
            "mode" => self.mode(id),
            "effects" => {
                self.effects = !self.effects;
                self.tools();
                self.atmosphere();
                notice(if self.effects {
                    "Weather and effects on"
                } else {
                    "Weather and effects off"
                })
            }
            "tilt" => {
                let focus = self.unproject(self.center);
                self.inclined = !self.inclined;
                self.center = self.project(focus);
                self.frame_shipment();
                self.view();
                self.redraw()
            }
            "ledger" => {
                self.ledger = id;
                if self.tracking.take().is_some() && id != 1 {
                    self.focus(self.selected);
                    self.view();
                }
                self.redraw();
            }
            "track" | "guard" => {
                if self.layer != 1 {
                    self.mode(1)
                }
                self.open("");
                self.follow(id as u32, cmd == "guard");
                self.redraw()
            }
            "deselect" => {
                self.tracking = None;
                self.redraw()
            }
            "policy" => self.policy(data),
            "peer" if id < 20 && self.g.active_region(id) && id != self.g.region => {
                self.peer = id;
                if self.g.provinces[self.selected].owner != id {
                    // Trade and missions start from a province of theirs.
                    let seat = self.w.id(CAPITALS[id]);
                    let target = if self.g.provinces[seat].owner == id {
                        seat
                    } else {
                        self.g.provinces.iter().position(|p| p.owner == id).unwrap()
                    };
                    self.pick(target, false)
                }
                self.open("relations")
            }
            "deal" | "peace" => self.start_deal(id, cmd == "peace"),
            "give" | "take" | "cede" | "pledge" | "clear-deal" => self.edit_deal(cmd, data),
            "propose" => send(Command::Propose(self.draft.clone())),
            "answer" => {
                if let Some((n, yes)) = data.split_once(':')
                    && let Ok(n) = n.parse()
                {
                    self.negotiating = true;
                    send(Command::Answer(n, yes == "1"))
                }
            }
            "counter" => self.counter(id as u32),
            "retract" => {
                self.negotiating = true;
                send(Command::Retract(id as u32))
            }
            "declare" => send(Command::Declare(self.peer)),
            "lens" => {
                self.lens = id.min(1);
                self.land();
                self.tools()
            }
            "regime" | "card" | "reform" | "reform-reset" => self.draft_reform(cmd, id),
            "borrow" | "repay" => {
                self.negotiating = true;
                send(if cmd == "borrow" {
                    Command::Borrow
                } else {
                    Command::Repay
                })
            }
            "pay" => {
                self.pay = Some(id as u32);
                html("paylabel", &format!("{id}%"));
                html("payview", &self.pay_preview(id as u32))
            }
            "maintenance" => {
                self.negotiating = true;
                send(Command::Maintenance(id as u32))
            }
            "note" => self.open_note(id),
            "dismiss" => {
                if data == "all" {
                    self.notes.clear()
                } else if id < self.notes.len() {
                    self.notes.remove(id);
                }
                self.tools()
            }
            "supply" => send(Command::LocalSupply(self.selected, id)),
            "council" => {
                if self.layer != 0 {
                    self.mode(0)
                }
                self.pick(id, true);
                self.peer = self.g.provinces[id].owner;
                self.open("relations")
            }
            "goods" => {
                self.ledger = 0;
                if self.tracking.take().is_some() {
                    self.focus(self.selected);
                    self.view();
                }
                self.goods = (id < 3).then_some(id);
                self.redraw()
            }
            "trade" => self.start_trade(id),
            "stockroom" => {
                if let Some((i, k)) = data.split_once(':')
                    && let (Ok(i), Ok(k)) = (i.parse(), k.parse())
                    && self.g.owns(i)
                    && k < 3
                {
                    self.goods = Some(k);
                    self.ledger = 0;
                    self.pick(i, true);
                    self.redraw();
                }
            }
            "dealhome" | "dealer" | "cargo" | "lots" | "direction" | "weekly" | "best" => {
                self.trade_change(cmd, id)
            }
            "exchange" => {
                if let (Some(d), Ok(net)) = (self.deal, data.parse()) {
                    send(Command::Exchange(d, net, self.weekly));
                }
            }
            "endroute" => send(Command::EndRoute(id as u32)),
            "taxpreview" => {
                self.tax_draft = Some(id as u32);
                html("taxvalue", &format!("{id}%"));
                html("taxpreview", &self.tax_preview(id as u32))
            }
            "market" | "water" | "relief" => send(Command::Civic(
                self.selected,
                match cmd {
                    "market" => Project::Market,
                    "water" => Project::Water,
                    _ => Project::Relief,
                },
            )),
            "amount0" | "amount1" | "amount2" => {
                let u = cmd.as_bytes()[6] as usize - 48;
                self.force[u] = (id as u32).min(self.g.camps[self.selected].army[u]);
                html("chosen", &format!("{} selected", count(self.force)));
                self.tools();
                self.field();
                self.select_border();
                self.labels()
            }
            "drop" => self.drop_order(data, x, y),
            "box" => {
                let c = &self.g.camps[self.selected];
                self.choose_force(std::array::from_fn(|j| {
                    if id & (1 << j) != 0 { c.army[j] } else { 0 }
                }));
                self.redraw()
            }
            "view" | "ground" | "posted" | "unit" | "regroup" | "site" | "group" | "work"
            | "relocate" | "more" | "fewer" | "whole" | "clear" | "portion" | "soldiers"
            | "hands" => self.interact(cmd, id, x, y),
            "play" => self.toggle(),
            "fund-science" => send(Command::FundScience),
            "free-play" => send(Command::FreePlay),
            "develop" => {
                self.ledger = 2;
                self.mode(1);
                self.pick(id, true);
            }
            "services" => {
                self.mode(2);
                self.pick(id, true);
            }
            "speed" => send(Command::Speed(id as u32)),
            "arrive" => send(Command::AwaitShipment(id as u32)),
            "jump" => send(Command::Advance(id as i64)),
            "next" => {
                if self.g.next_event().is_some() {
                    send(Command::Next)
                } else {
                    self.open("time")
                }
            }
            "switch" => send(Command::Switch(id)),
            "rally" => {
                let target = (id != self.selected).then_some(id);
                self.tab = 0;
                send(Command::Rally(self.selected, target));
            }
            "default-rules" => send(Command::Configure(Rules::default())),
            "tab" | "plot" | "build" | "train" | "tech" | "improve" | "hire" | "worker+"
            | "worker-" | "cancel" | "demolish" | "remove" | "finish" | "erect" | "campgo" => {
                self.camp_action(cmd, id)
            }
            "preset" => {
                self.force = resize(
                    self.g.camps[self.source].army,
                    (self.g.provinces[self.source].troops as u64 * id as u64).div_ceil(100) as u32,
                );
                self.dialog_view()
            }
            "suggest" => {
                if let Some(army) = self.g.suggested_force(self.source, self.selected) {
                    self.force = army;
                    self.dialog_view();
                } else {
                    notice("Not enough troops here to win")
                }
            }
            "force" => {
                if let Ok(v) = serde_json::from_str::<Army>(data) {
                    self.force = v;
                    self.preview()
                }
            }
            "invest" => send(Command::Invest(self.selected)),
            "origin" => {
                self.source = id;
                self.dialog_view()
            }
            "with" if self.g.owns(id) => self.plan_from(id),
            "order" => self.order(match data {
                "talk" => Mission::Diplomacy,
                "ad" => Mission::Propaganda,
                _ => Mission::Aid,
            }),
            "form" => self.form(data),
            _ => {}
        }
    }
    fn form(&mut self, data: &str) {
        let f: BTreeMap<String, String> = serde_json::from_str(data).unwrap();
        let v = |s: &str| {
            f.get(s)
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or_default()
        };
        let id = self.selected;
        send(match f["form"].as_str() {
            "objectives" => {
                let path = v("path") as usize;
                Command::VictoryFocus(
                    path.checked_sub(1)
                        .and_then(|i| crate::victory::PATHS.get(i))
                        .copied(),
                )
            }
            "rules" => Command::Configure(Rules {
                threshold: v("threshold"),
                defense_pct: v("defense"),
                travel_pct: v("travel"),
                revenue_pct: v("revenue"),
                influence_daily: v("daily") as i64,
            }),
            "reset" => Command::Reset(v("owner") as usize),
            "funds" => Command::Funds {
                region: v("region") as usize,
                gold: v("gold") as i64,
                power: v("power") as i64,
            },
            "edit" => Command::Edit {
                target: id,
                owner: v("owner") as usize,
                population: v("pop"),
                troops: v("men"),
                jobs: v("jobs"),
                happiness: v("happy"),
                taxes: v("tax"),
                wealth: v("wealth"),
                support: v("support"),
                whole: f.contains_key("whole"),
            },
            "rate" => Command::Speed(v("rate")),
            "jump" => Command::Advance(v("hours") as i64 * 60),
            "tax" => Command::Tax(id, v("tax")),
            "march" => {
                self.force = [v("unit0"), v("unit1"), v("unit2")];
                let (_, closed) = self.march_route();
                if self.hostile(&closed) {
                    self.confirming = true;
                    return self.dialog_view();
                }
                Command::March {
                    from: self.source,
                    to: id,
                    kind: self.mission,
                    army: self.force,
                    trespass: false,
                }
            }
            "send" => Command::Send {
                from: self.source,
                to: id,
                kind: self.mission,
                men: v("men"),
            },
            _ => return,
        })
    }
}
