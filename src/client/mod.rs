//! All control flow, view state and interface generation live in Rust.
mod art;
mod balance;
mod barracks;
mod barter;
mod cabinet;
mod coach;
mod command;
mod council;
mod economy;
mod fleet;
mod ground;
mod market;
mod menu;
mod messages;
mod region;
mod research;
mod selection;
use crate::camp::*;
mod dialogs;
mod effects;
mod field;
mod flat;
use crate::catalog::{good, some_good};
use crate::field::*;
use economy::{MARKET, PRODUCTION};
use field::{LABOR, PEOPLE};
use hud::TROOPS;
mod happiness;
mod homeland;
mod hud;
mod map;
mod models;
mod neutrality;
mod peek;
mod props;
mod roads;
mod sky;
mod spies;
mod talents;
mod towns;
mod trade;
mod treaties;
mod ui;
mod victory;
mod warehouse;
mod works;
mod yard;
use crate::{game::*, geo::*, language};
use std::cell::{Cell, RefCell};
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
thread_local! {
    static APP:RefCell<Option<App>>=const{RefCell::new(None)};
    /// The player wants the flat map. The page says so before the map is there.
    static PLAIN:Cell<bool>=const{Cell::new(false)};
}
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
        // `it:{…}`, before anything else, so that no text is read in another language.
        if let Some((code, file)) = s.strip_prefix("language:").and_then(|s| s.split_once(':')) {
            language::configure(vec![(code.into(), file.into())]);
            language::speak(code)
        } else if let Some(data) = s.strip_prefix("catalog:") {
            if let Ok(sources) = serde_json::from_str(data) {
                crate::catalog::configure(sources)
            }
        } else if let Some(view) = s.strip_prefix("view:") {
            let plain = view == "2d";
            match app.as_mut() {
                Some(a) => a.show_in(plain),
                None => PLAIN.set(plain),
            }
        } else if let Some(data) = s.strip_prefix("comuni:")
            && let Some(a) = app.as_mut()
        {
            a.municipalities(data);
            if a.initialized {
                a.redraw()
            }
        } else if let Some(data) = s.strip_prefix("geo:") {
            let w = World::new(data);
            let g = Game::new(&w, 11);
            let sight = g.sight(&w, g.region);
            let marinas = effects::marinas(&w);
            html("art", &art::definitions());
            map::init(&w);
            let plain = PLAIN.get();
            map::dress(&w, plain);
            *app = Some(App {
                portal: false,
                selected: g.home(&w),
                w,
                g,
                sight,
                center: (0., 0.),
                scale: 1.8,
                width: 0.,
                height: 0.,
                laid: (0., 0., 1.),
                lettered: Cell::new(0.),
                show: false,
                node: None,
                market_good: 0,
                choosing: false,
                folded: false,
                initialized: false,
                dialog: String::new(),
                layer: 3,
                group: None,
                tax_draft: None,
                goods: None,
                weekly: false,
                storing: false,
                trade_side: warehouse::BUY,
                bid: Default::default(),
                till: None,
                swap: Default::default(),
                tracking: None,
                economy_tab: PRODUCTION,
                solid: !plain,
                bearing: 0.,
                elevation: 41.,
                qty: 0,
                speed: 1,
                target: None,
                column: None,
                siege: None,
                building: None,
                yard: false,
                gates: false,
                peek: None,
                frontier: Default::default(),
                worksites: vec![],
                steering: false,
                launched: false,
                tab: 0,
                plot: 2,
                force: Army::default(),
                aim: None,
                placing: None,
                negotiating: false,
                marinas,
                effects: true,
                lens: 0,
                peer: 0,
                letter: None,
                draft: Default::default(),
                reform: None,
                wing: 0,
                learn: vec![],
                talent: String::new(),
                unlearn: false,
                desk: None,
                roads: false,
                vow: None,
                lab: String::new(),
                study: String::new(),
                notes: vec![],
                name: t!("word.player").into(),
                lesson: None,
            });
        } else if let Some(a) = app.as_mut() {
            a.handle(s, x, y, z);
            a.guide()
        }
    })
}
struct App {
    portal: bool,
    w: World,
    g: Game,
    /// What the player's land, troops and buildings see. The map darkens the rest.
    sight: crate::sight::Sight,
    selected: usize,
    show: bool,
    node: Option<usize>,
    /// The good selected in the Economy panel.
    market_good: usize,
    /// The Production page lists what the province can turn to.
    choosing: bool,
    /// The balance of the region shows its title only.
    folded: bool,
    initialized: bool,
    center: Point,
    scale: f32,
    width: f32,
    height: f32,
    /// The left and the top edge and the scale of the frame the map is drawn for.
    laid: (f32, f32, f32),
    /// The scale that the names on the map were written for.
    lettered: Cell<f32>,
    dialog: String,
    layer: usize,
    group: Option<usize>,
    tax_draft: Option<u32>,
    /// The good on the Economy map, or wealth.
    goods: Option<usize>,
    /// Trade every day instead of once.
    weekly: bool,
    /// The card of the warehouse is open, with its goods.
    storing: bool,
    /// The market buys or sells, and what its form says.
    trade_side: usize,
    bid: trade::Bid,
    /// The small window with one number: what to buy, or to put into the warehouse.
    till: Option<trade::Till>,
    /// The exchange or the transport on the Exchange page.
    swap: barter::Swap,
    tracking: Option<(u32, bool)>,
    economy_tab: usize,
    /// The map is the 3D world. Otherwise it is flat, with a sign for every model.
    solid: bool,
    bearing: f32,
    elevation: f32,
    qty: u32,
    speed: u32,
    /// The destination of an order that waits for its confirmation, and whether it attacks.
    target: Option<(usize, bool)>,
    /// The marching column on the card.
    column: Option<u32>,
    /// The besieged province on the card.
    siege: Option<usize>,
    /// The building on the card.
    building: Option<works::Building>,
    /// The panel lists what can be built.
    yard: bool,
    /// The panel lists who may cross the border of a province.
    gates: bool,
    /// What the pointer rests on.
    peek: Option<peek::Peek>,
    /// Where the borders of the regions stand on the map, a little behind the news.
    frontier: std::cell::RefCell<crate::frontier::Frontier>,
    /// What every province makes, and the comuni where it does.
    worksites: Vec<(usize, Vec<usize>)>,
    /// The selected column leaves its road for the next place clicked. Otherwise it goes there
    /// once it has done everything it was told to.
    steering: bool,
    /// An order was given. The column it creates becomes the selection.
    launched: bool,
    tab: usize,
    plot: usize,
    force: Army,
    /// The troops and the local area under the pointer, for the live route preview.
    aim: Option<(command::Source, usize)>,
    placing: Option<String>,
    /// Keep the planning dialog open while a passage request is answered.
    negotiating: bool,
    /// Sea spots near each seat where yachts anchor.
    marinas: Vec<Vec<Point>>,
    /// Weather, smoke and festivities on the map.
    effects: bool,
    /// Political lens: opinion or treaties.
    lens: usize,
    /// The government on the diplomacy screen.
    peer: usize,
    /// The player whose messages are on the message screen.
    letter: Option<usize>,
    /// The deal being drafted for the peer.
    draft: crate::treaty::Offer,
    /// A reform being drafted on the government screen.
    reform: Option<(crate::politics::Form, Vec<crate::politics::Card>)>,
    /// The part of the government whose choices are open: the form, then its slots.
    desk: Option<usize>,
    /// The page of the government screen: the government or its influence.
    wing: usize,
    /// Talents that the player chose and did not learn yet, one entry for each point.
    learn: Vec<String>,
    /// The talent whose card is open.
    talent: String,
    /// The question before all talents go.
    unlearn: bool,
    /// Whether the roads stay open in the neutrality that is being drafted.
    roads: bool,
    /// An order that waits because it ends the neutrality of the player.
    vow: Option<neutrality::Vow>,
    /// The branch and the project selected on the research screen.
    lab: String,
    study: String,
    /// Events addressed to this seat, newest first, until dismissed.
    notes: Vec<Event>,
    /// The name this browser joins an online game with.
    name: String,
    /// The tutorial that this scene belongs to.
    lesson: Option<coach::Coach>,
}
fn duration(m: i64) -> String {
    if m >= 60 {
        t!("time.hours", m / 60, format_args!("{:02}", m % 60))
    } else {
        t!("time.minutes", m)
    }
}
/// The time of a minute of the campaign on the clocks of Italy, and its date.
fn time(g: &Game, at: i64) -> String {
    let m = g.date(at).rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn date(g: &Game, at: i64) -> String {
    let mut days = g.date(at) / 1440;
    let mut year = 2026;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let count = 365 + leap as i64;
        if days < count {
            for (month, len) in t!("time.months").split(',').zip([
                31,
                28 + leap as i64,
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ]) {
                if days < len {
                    return t!("time.date", days + 1, month, year);
                }
                days -= len
            }
        }
        days -= count;
        year += 1;
    }
}
/// The date in the top bar. A phone leaves out the year.
fn today(g: &Game) -> String {
    let day = date(g, g.now);
    match day.rsplit_once(' ') {
        Some((day, year)) => format!("{day}<i> {year}</i>"),
        None => day,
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
            self.learn.clear();
            self.study.clear();
            self.draft = Default::default();
            self.letter = None;
            self.bid = Default::default();
            self.swap = Default::default();
            self.till = None;
        } else if !ok && !negotiated {
            let old = std::mem::take(&mut self.g.log);
            self.collect_notes(&old, &g);
            self.g.log = old;
        }
        if negotiated {
            self.reform = None;
            self.learn.clear();
            self.unlearn = false;
        }
        if g.talents_check(&self.learn).is_err() {
            self.learn.clear()
        }
        // The words went out with the deal. The next one starts without them.
        if ok && self.dialog == "deal" && g.diplomacy.pending(g.region, self.draft.to).is_some() {
            self.draft.note.clear()
        }
        let mut own = g.network.commerce.listings.iter();
        if let Some(l) = own.rfind(|l| l.owner == g.region) {
            if l.id > self.bid.last {
                self.bid.price = 0
            }
            self.bid.last = self.bid.last.max(l.id)
        }
        let orders = g.orders != self.g.orders
            || g.parties != self.g.parties
            || g.sieges != self.g.sieges
            || g.harbors != self.g.harbors;
        let sight = g.sight(&self.w, g.region);
        let changes = switching
            || sight != self.sight
            || g.network != self.g.network
            || g.players != self.g.players
            || g.diplomacy != self.g.diplomacy
            || g.trade != self.g.trade
            || g.now / 1440 != self.g.now / 1440
            || g.provinces != self.g.provinces
            || g.levels != self.g.levels
            || g.rules != self.g.rules;
        // The sky changes on the hour, and the real one also with a new forecast.
        let slot = |g: &Game| g.date(g.now).div_euclid(g.slot());
        let sky = self.layer == 4 && (slot(&g) != slot(&self.g) || g.report != self.g.report);
        let redraw = changes
            || g.victory != self.g.victory
            || ok
            || orders
            || g.speed != self.g.speed
            || g.regions != self.g.regions
            || self.g.log != g.log;
        let id = self.selected;
        let fresh = g.camps[id] != self.g.camps[id];
        // A new choice closes the list and explains the good that was chosen.
        if g.camps[id].product != self.g.camps[id].product {
            self.choosing = false;
            self.market_good = g.product(&self.w, id)
        }
        let jobs_changed = g.camps[id].assigned != self.g.camps[id].assigned
            || g.camps[id].fishing != self.g.camps[id].fishing;
        let worker_move = ok && self.group.is_some() && g.parties.len() > self.g.parties.len();
        if g.speed > 0 {
            self.speed = g.speed
        }
        if ok && self.dialog == "confirm" {
            self.speed = 1
        }
        if ok
            && matches!(
                self.dialog.as_str(),
                "" | "relations" | "routes" | "deal" | "war" | "diplomacy"
            )
            && self.g.log != g.log
            && !self.launched
            && let Some(item) = g.log.first()
        {
            notice(&item.message)
        }
        // The column that just set out stays selected, so it can be stopped or sent elsewhere.
        let column = (ok && std::mem::take(&mut self.launched)).then(|| {
            g.orders
                .iter()
                .filter(|o| o.region == g.region && self.g.order(o.id).is_none())
                .max_by_key(|o| o.id)
                .map(|o| o.id)
                .or(self.column)
        });
        // A column that arrives goes on as a siege, and besiegers go on as a column.
        let (bound, camp) = (self.marching().cloned(), {
            let siege = self.siege.and_then(|i| self.g.siege(i, self.g.region));
            siege.map(|s| s.id)
        });
        self.g = g;
        self.sight = sight;
        self.settle_worksites();
        self.follow_borders(switching);
        if switching {
            self.placing = None;
            self.tracking = None;
            self.economy_tab = PRODUCTION;
            self.goods = None;
            self.selected = self.g.home(&self.w);
            self.focus(self.selected);
            self.view();
            self.initialized = true;
            self.tab = 1;
            self.show = false;
            self.node = None;
            self.reset_selection();
        }
        if let Some((id, _)) = self.tracking
            && self.g.trade.shipments.iter().all(|s| s.id != id)
        {
            self.tracking = None;
            self.focus(self.selected);
            self.view();
            notice(t!("app.shipment_delivered"));
        }
        if worker_move {
            self.reset_selection();

            notice(t!("app.workers_way"))
        }
        if let Some(id) = column.flatten()
            && let Some(o) = self.g.order(id)
        {
            let left = duration(o.end - self.g.now);
            notice(&if !self.portal && self.g.speed == 0 {
                t!("app.on_the_way_paused", left)
            } else {
                t!("app.on_the_way", left)
            });
            // The card stays for a change of mind, but the next click is free again.
            self.deselect();
            self.column = Some(id)
        } else if column.is_some()
            && self.node.is_none()
            && self.g.siege(self.selected, self.g.region).is_some()
        {
            // Troops who attack the city where they stand begin its siege at once.
            self.reset_selection();
            self.siege = Some(self.selected)
        }
        self.keep_command(bound, camp);
        // Whatever the card showed may have arrived, fallen or changed hands.
        if self.column.is_some_and(|id| self.g.order(id).is_none())
            || self
                .siege
                .is_some_and(|i| self.g.sieges.iter().all(|s| s.province != i))
        {
            self.reset_selection()
        }
        {
            if self.column.is_none()
                && self.siege.is_none()
                && self.building.is_none()
                && !self.controls_source()
            {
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
            let army = self.available_units();
            for (v, n) in self.force.iter_mut().zip(army) {
                *v = (*v).min(n)
            }
            if self.target.is_some() && self.plan().is_none() && self.dialog.is_empty() {
                self.target = None
            }
        }
        if show_result {
            self.open("result")
        } else if ok && self.dialog == "objectives" {
            self.open("victory")
        } else if !switching
            && (matches!(
                self.dialog.as_str(),
                "research" | "coalitions" | "diplomacy" | "espionage"
            ) || ok && self.dialog == "victory")
        {
            self.dialog_view()
        } else if !switching && self.dialog == "messages" {
            self.refresh_messages()
        } else if ok || switching {
            self.tax_draft = None;
            self.open("")
        } else if self.dialog == "deal" {
            if !self.g.active_region(self.draft.to) {
                self.open("diplomacy")
            } else if redraw {
                html("verdict", &self.verdict())
            }
        } else if matches!(self.dialog.as_str(), "orders" | "relations" | "routes")
            || matches!(
                self.dialog.as_str(),
                "log"
                    | "economy"
                    | "peace"
                    | "wellbeing"
                    | "governments"
                    | "nation"
                    | "diplomacy"
                    | "proposals"
                    | "government"
                    | "neutrality"
                    | "opening"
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
            html("date", &today(&self.g));
            html("time", &time(&self.g, self.g.now));
            html("calm", &self.peace_clock())
        }
        if changes
            || orders
            || ok
            || redraw && matches!(self.layer, 1 | 3 | TROOPS)
            || self.layer == 1 && fresh
            || sky
        {
            self.land();
            self.labels();
            self.select_border()
        }
        if redraw
            || sky
            || !self.g.network.spies.is_empty()
            || !self.g.network.agents.is_empty()
            || self.g.camps[self.selected].disrupted_until > self.g.now
            || self.node.is_some()
            || self.layer == 1
            || self.g.provinces[self.selected].civic.market_end.is_some()
            || self.g.provinces[self.selected].civic.water_end.is_some()
            || fresh
            || self.layer == 1
                && (!self.g.trade.shipments.is_empty() || !self.g.network.commerce.loads.is_empty())
            || !self.g.orders.is_empty()
            || self.g.field_events().next().is_some()
            || self.g.harbor_events().next().is_some()
        {
            self.panel()
        }
        if changes
            || orders
            || !self.g.orders.is_empty()
            || !self.g.parties.is_empty()
            || !self.g.sieges.is_empty()
            || self.g.harbor_events().next().is_some()
            || self.layer == 1
                && (!self.g.trade.shipments.is_empty() || !self.g.network.commerce.loads.is_empty())
        {
            self.movement()
        }
        self.atmosphere()
    }
    fn pick(&mut self, id: usize, focus: bool) {
        self.open("");
        self.tracking = None;
        self.weekly = false;
        self.choosing = false;
        // The market has no province. Nobody sends the workers or the goods of others around.
        if self.economy_tab == MARKET || !self.g.owns(id) {
            self.economy_tab = PRODUCTION
        }
        self.till = None;
        if self.economy_tab == PRODUCTION {
            self.market_good = self.goods.unwrap_or(self.g.product(&self.w, id))
        }
        self.reset_selection();

        self.tab = self.front();
        self.node = None;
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
    /// Change between the 3D world and the flat map, over the same place.
    fn show_in(&mut self, plain: bool) {
        if self.solid != plain {
            return;
        }
        let focus = self.unproject(self.center);
        self.solid = !plain;
        self.center = self.project(focus);
        map::dress(&self.w, plain);
        self.scale = self.scale.max(self.min_scale());
        self.frame_shipment();
        self.view();
        if self.initialized {
            self.redraw()
        }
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
    fn order(&mut self, k: Mission) {
        self.send_mission(self.selected, k)
    }
    fn open(&mut self, dialog: &str) {
        if dialog == "camp" {
            self.start_camp();
            return;
        }
        self.negotiating = false;
        self.desk = None;
        self.wing = 0;
        self.unlearn = false;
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
                    | "lesson"
                    | "lobby"
                    | "name"
                    | "join"
                    | "resize"
                    | "wheel"
                    | "pinch"
                    | "pan"
                    | "rest"
                    | "orbit"
                    | "north"
                    | "in"
                    | "out"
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
            "lesson" => self.learn(data),
            "coach" if data == "begin" => self.begin_lesson(),
            "coach" => self.find_lesson(),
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
                    t!("word.player").into()
                },
            }),
            "wheel" => self.zoom(if z < 0. { 1.17 } else { 1. / 1.17 }, x, y),
            "pinch" => self.zoom(z, x, y),
            "pan" => self.pan(x, y),
            "rest" => self.rest(),
            "orbit" => self.orbit(x, y),
            "north" => self.orbit(-self.bearing, 41. - self.elevation),
            "in" | "out" => {
                self.zoom(
                    if cmd == "in" { 1.3 } else { 1. / 1.3 },
                    self.width * self.anchor(),
                    self.height * self.mid(),
                );
                self.rest()
            }
            "key" => match data {
                "Escape" if self.placing.is_some() => self.cancel_placement(),
                "Escape" if !self.dialog.is_empty() => self.open(""),
                "Escape" if self.till.is_some() => {
                    self.till = None;
                    self.panel()
                }
                // First drop the order in review, then the selection.
                "Escape" => {
                    if self.target.take().is_none() {
                        self.deselect()
                    }
                    self.redraw()
                }
                // The same as the red button on the card.
                "Enter" => self.confirm(true),
                "s" => self.halt(),
                // The views in the order of their buttons.
                "1" | "2" | "3" | "4" | "5" | "6" => {
                    if let Some(lens) = hud::lenses().get(data.parse::<usize>().unwrap() - 1) {
                        self.mode(lens.0)
                    }
                }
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
                "m" => self.handle("marketplace", 0., 0., 0.),
                "?" => self.open("help"),
                "g" => self.open("government"),
                "d" => self.open("diplomacy"),
                "c" => self.open_messages(None),
                "b" => self.open("research"),
                "w" => self.open("rankings"),
                "v" => self.open("victory"),
                "a" if self.layer == TROOPS && self.dialog.is_empty() && self.controls_source() => {
                    self.choose_force(self.available_units());
                    self.redraw()
                }
                _ => {}
            },
            "launch" => self.confirm(false),
            "trespass" => self.confirm(true),
            "call-off" => {
                self.target = None;
                self.redraw()
            }
            "halt" => self.halt(),
            "column" => self.select_column(id as u32),
            "steer" => {
                self.steering = !self.steering;
                self.target = None;
                self.redraw()
            }
            "siege" => self.select_siege(id),
            "building" => {
                if let Some(b) = self.building(data) {
                    self.select_building(b)
                }
            }
            "peek" => self.peek_at(data),
            "grow" => self.grow(),
            "gather" if id < self.w.places.len() => send(Command::Gather(self.w.depot(id))),
            "muster" => send(Command::Gather(id)),
            "site" => {
                if let Some(a) = self.node {
                    match self.placement_order(a, data) {
                        Ok(order) => send(Command::Junction(order)),
                        Err(why) => notice(&why),
                    }
                }
            }
            "home" => self.pick(self.g.home(&self.w), true),
            "idle" => {
                if let Some(i) = self.idle_town() {
                    self.layer = 1;
                    self.economy_tab = LABOR;
                    self.pick(i, true);
                    self.redraw()
                }
            }
            "trade-food" if self.g.owns(id) => {
                self.pick(id, true);
                self.feed(id)
            }
            "fit" => {
                self.bearing = 0.;
                self.elevation = 41.;
                self.scale = self.fit_scale();
                self.center = (
                    11. + (self.anchor() - 0.5) * self.width / self.scale,
                    68. * self.pitch() + (self.mid() - 0.46) * self.height / self.scale,
                );
                self.open("");

                self.deselect();
                self.tools();
                self.select_border();
                self.panel();
                self.view();
                self.labels();
                self.movement();
                self.atmosphere()
            }
            "orders" => {
                self.mark_place(data);
                html("orders", &self.order_menu(data))
            }
            "act" => {
                if let Ok(order) = serde_json::from_str::<Command>(data) {
                    self.agree(order);
                    // The small window has done its work.
                    if self.till.take().is_some() {
                        self.panel()
                    }
                }
            }
            "inspect-node" | "node" | "station" | "quick" | "choose" | "marketplace" => {
                self.select_action(cmd, data, id)
            }
            "attack-now" | "move-now" | "half-now" | "enough-now" | "divert" | "sortie" => {
                self.menu_order(cmd, data)
            }
            "unstep" => self.unstep(id),
            "site-details" => {
                if let Some((Ok(a), Ok(slot))) = data
                    .split_once(':')
                    .map(|(a, k)| (a.parse::<usize>(), k.parse::<usize>()))
                    && self.g.controls_site(&self.w, a)
                    && slot < PLOTS
                {
                    let i = self.w.areas[a].province;
                    if self.g.camps[i].sites[slot] == Some(a) {
                        self.settle_layer();
                        self.pick(i, false);
                        self.camp_action("plot", slot);
                    }
                }
            }
            "manage-site" if id < PLOTS => {
                self.settle_layer();
                self.camp_action("plot", id);
            }
            "yard" => self.open_yard(),
            "gates" => {
                self.gates = !self.gates;
                self.panel()
            }
            "place" => self.begin_placement(data),
            "place-at" => self.commit_placement(id),
            "cancel-placement" => self.cancel_placement(),
            "pick" => self.destination(id),
            "aim" => {
                let aim = data.split_once('|').and_then(|(origin, target)| {
                    let area = |value: &str| {
                        let (key, n) = value.split_once(':')?;
                        let n = n.parse::<usize>().ok()?;
                        match key {
                            "station" | "node" if self.w.junction(n) => Some(n),
                            "soldiers" | "pick" if n < self.w.places.len() => Some(self.w.depot(n)),
                            _ => None,
                        }
                    };
                    let source = match origin.split_once(':')? {
                        ("column", id) => command::Source::Column(id.parse().ok()?),
                        ("next", id) => command::Source::Next(id.parse().ok()?),
                        ("siege", i) => command::Source::Siege(i.parse().ok()?),
                        _ => command::Source::Place(area(origin)?),
                    };
                    Some((source, area(target)?))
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
                    self.negotiating = true;
                    send(Command::Passage(owner, areas))
                }
            }
            // Selected workers go to the town clicked. Selected troops switch to the army clicked.
            "soldiers" | "hands" if id != self.selected && self.group.is_some() => {
                self.destination(id)
            }
            "spy-go" => {
                self.mode(0);
                self.pick(id, true);
            }
            "go" => {
                match self.dialog.as_str() {
                    "economy" => self.economy_tab = PRODUCTION,
                    // These lists lead to the orders that change them.
                    "peace" => self.mode(0),
                    "wellbeing" => self.mode(2),
                    _ => {}
                }
                self.pick(id, true)
            }
            "open" if data == "messages" => self.open_messages(None),
            "message" => self.open_messages(Some(id)),
            "open" => self.open(data),
            "mode" => self.mode(id),
            "effects" => {
                self.effects = !self.effects;
                self.tools();
                self.atmosphere();
                notice(if self.effects {
                    t!("app.effects_on")
                } else {
                    t!("app.effects_off")
                })
            }
            "economy_tab" => {
                self.turn_page(id);
                if self.tracking.take().is_some() {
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
                self.deselect();
                self.redraw()
            }
            "policy" => self.policy(data),
            "peer" if id < 20 && self.g.active_region(id) && id != self.g.region => {
                self.peer = id;
                if self.g.provinces[self.selected].owner != id {
                    // Trade and missions start from a province of theirs.
                    self.pick(self.g.capital(id), false)
                }
                self.open("relations")
            }
            "deal" | "peace" => self.start_deal(id, cmd == "peace"),
            "give" | "take" | "cede" | "pledge" | "deal-note" | "clear-deal" => {
                self.edit_deal(cmd, data)
            }
            "propose" => self.agree(Command::Propose(self.draft.clone())),
            "answer" => {
                if let Some((n, yes)) = data.split_once(':')
                    && let Ok(n) = n.parse()
                {
                    self.negotiating = true;
                    self.agree(Command::Answer(n, yes == "1"))
                }
            }
            "counter" => self.counter(id as u32),
            "retract" => {
                self.negotiating = true;
                send(Command::Retract(id as u32))
            }
            "declare" => send(Command::Declare(self.peer)),
            "vow" => self.answer_vow(id == 1),
            "roads" => self.choose_roads(id == 1),
            "neutral" | "renounce" => self.declare_neutrality(cmd == "neutral"),
            "lens" => {
                self.lens = id.min(1);
                self.land();
                self.tools()
            }
            "plan" | "desk" | "regime" | "card" | "reform" | "reform-reset" => {
                self.draft_reform(cmd, id)
            }
            "wing" | "talent" | "unlearn" => self.use_talents(cmd, data),
            "lab" | "study" => self.browse_lab(cmd, data),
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
            // The panel and the map can show different goods until one is chosen in the panel.
            "goods" if id < crate::catalog::GOODS => {
                self.market_good = id;
                self.goods = Some(id);
                self.till = None;
                self.redraw()
            }
            "lens-goods" => {
                self.goods = (id < crate::catalog::GOODS).then_some(id);
                self.market_good = self.goods.unwrap_or(self.market_good);
                self.till = None;
                self.redraw()
            }
            "trade-side" => {
                self.trade_side = id;
                self.till = None;
                self.panel()
            }
            "till" => self.open_till(data),
            "till-qty" | "bid-qty" | "bid-price" | "bid-town" => self.edit_bid(cmd, id),
            "partner" | "pick-good" | "swap-good" | "move-good" | "move-from" | "move-to"
            | "move-qty" => self.edit_swap(cmd, id),
            "shelf" => {
                self.storing = !self.storing;
                self.till = None;
                self.panel()
            }
            "choose-product" => {
                self.choosing = !self.choosing;
                self.panel()
            }
            "fold-balance" => {
                self.folded = !self.folded;
                self.tools()
            }
            "trade-daily" => {
                self.weekly = id == 1;
                self.panel()
            }
            // The buttons of a province in the Happiness and the Economy view are about it.
            "trade" | "sell" => {
                let here = matches!(self.layer, 1 | 2) && self.g.owns(self.selected);
                self.start_trade(id, here.then_some(self.selected));
                if cmd == "sell" {
                    self.trade_side = warehouse::SELL;
                    self.panel()
                }
            }
            "barter" if self.g.human(id) => self.swap_with(id),
            "stockroom" | "bring" => {
                if let Some((i, k)) = data.split_once(':')
                    && let (Ok(i), Ok(k)) = (i.parse(), k.parse())
                    && self.g.owns(i)
                    && k < 3
                {
                    if cmd == "bring" {
                        return self.bring(i, k);
                    }
                    self.goods = Some(k);
                    self.layer = 1;
                    self.economy_tab = PRODUCTION;
                    self.pick(i, true);
                    self.redraw();
                }
            }
            "endroute" => send(Command::EndRoute(id as u32)),
            "taxpreview" => {
                self.tax_draft = Some(id as u32);
                html("taxvalue", &format!("{id}%"));
                html("taxpreview", &self.tax_preview(id as u32))
            }
            "tax-all" => {
                let tax = self
                    .tax_draft
                    .unwrap_or(self.g.provinces[self.selected].taxes);
                send(Command::TaxRegion(tax))
            }
            "welfare" => {
                let form = self.g.government(self.g.region).form;
                send(Command::Reform(form, self.welfare_cards().0))
            }
            "market" => self.begin_placement("market_hall"),
            "water" => self.begin_placement("fountains"),
            "relief" => send(Command::Civic(self.selected, Project::Relief)),
            "amount0" | "amount1" | "amount2" | "amount3" | "amount4" => {
                let u = cmd.as_bytes()[6] as usize - 48;
                self.force[u] = (id as u32).min(self.available_units()[u]);
                self.tools();
                self.panel();
                self.select_border();
                self.route_view();
                self.labels()
            }
            "unit" | "regroup" | "group" | "more" | "fewer" | "whole" | "clear" | "portion"
            | "soldiers" | "hands" => self.interact(cmd, id),
            "rush" => send(Command::Rush(self.selected, id as u32)),
            "play" => self.toggle(),
            "fund-science" => send(Command::FundScience),
            "free-play" => send(Command::FreePlay),
            "services" | "develop" => {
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
                self.tab = 3;
                send(Command::Rally(self.selected, target));
            }
            "tech" => {
                if let Some((Ok(slot), Ok(level))) =
                    data.split_once(':').map(|(a, b)| (a.parse(), b.parse()))
                {
                    send(Command::UpgradeUnit(self.selected, slot, level))
                }
            }
            "default-rules" => send(Command::Configure(Rules::default())),
            "tab" | "plot" | "build" | "train" | "special" | "improve" | "hire" | "worker+"
            | "worker-" | "cancel" | "demolish" | "remove" | "finish" | "erect" | "campgo" => {
                self.camp_action(cmd, id)
            }
            "suggest" => {
                if let Some(p) = self.plan()
                    && self.sight.troops(p.to)
                    && let Some(army) = self.just_enough(&p)
                {
                    self.force = army;
                    self.redraw()
                }
            }
            "invest" => send(Command::Invest(self.selected)),
            "with" if self.g.owns(id) => self.send_from(id),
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
        if let Some(cmd) = self.operation(&f) {
            return self.agree(cmd);
        }
        let v = |s: &str| {
            f.get(s)
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or_default()
        };
        let known = |s: &str| f.get(s).and_then(|v| v.parse::<u32>().ok());
        let id = self.selected;
        let amount = |s: &str| {
            let n = f.get(s).and_then(|v| v.parse::<i64>().ok());
            n.unwrap_or_default()
        };
        send(match f["form"].as_str() {
            // Enter in the small window is its OK, and in the form for a transport its button.
            "till" => match self.till_order() {
                Some(cmd) => {
                    self.agree(cmd);
                    self.till = None;
                    return self.panel();
                }
                None => return,
            },
            "swap" => return self.agree(self.swap_order(amount("qty"), amount("amount"))),
            "move" => match self.move_order() {
                Some(Ok((d, net))) => Command::Exchange(d, net, self.weekly),
                _ => return,
            },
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
                jobs: known("jobs"),
                happiness: known("happy"),
                taxes: known("tax"),
                wealth: known("wealth"),
                support: v("support"),
                whole: f.contains_key("whole"),
            },
            "rate" => Command::Speed(v("rate")),
            "jump" => Command::Advance(v("hours") as i64 * 60),
            "tax" => Command::Tax(id, v("tax")),
            "message" => Command::Message {
                to: v("to") as usize,
                text: f["text"].clone(),
            },
            _ => return,
        })
    }
}
