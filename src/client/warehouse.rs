//! The Economy panel. The goods of a province come first, then its warehouse and trucks, and one
//! desk that buys, sends, sells and stores whichever good is selected.
use super::{
    art::{GOOD_ICONS, crest, icon},
    region::{action, project},
    ui::button,
    *,
};
use crate::{
    catalog::{GOODS, PRICES, item},
    economy::{Deal, Quote},
    logistics::Action as Trade,
    network::{Construction, RoadOrder, Site, SiteAction},
    warehouse::{MAX_TRUCKS, TRUCK_LOAD, trucks_for},
};
use std::fmt::Write;

pub const BUY: usize = 0;
pub const SEND: usize = 1;
pub const STORE: usize = 3;
/// The sides of the desk in the order of their numbers.
fn side_name(side: usize) -> &'static str {
    [
        t!("warehouse.buy"),
        t!("word.send"),
        t!("warehouse.sell"),
        t!("warehouse.store"),
    ][side]
}
const AMOUNTS: [i64; 4] = [50, 100, 200, 500];
/// Offers on the desk, and how many nearby towns are asked for one.
const OFFERS: usize = 4;
const ASKED: usize = 12;

fn order(cmd: &Command) -> String {
    let json = serde_json::to_string(cmd).unwrap();
    format!("act:{}", json.replace('\'', "&#39;"))
}
/// Buttons of which one is chosen.
fn segments<'a>(cmd: &str, current: i64, options: impl Iterator<Item = (i64, &'a str)>) -> String {
    let mut s = String::from("<div class='segments'>");
    for (value, label) in options {
        write!(
            s,
            "<button data-action='{cmd}:{value}' aria-pressed='{}'>{label}</button>",
            value == current
        )
        .unwrap()
    }
    s + "</div>"
}
/// Which way a daily number goes.
pub fn trend(net: i64) -> (&'static str, &'static str) {
    match net.signum() {
        1 => ("positive", "▲"),
        -1 => ("negative", "▼"),
        _ => ("still", ""),
    }
}

impl App {
    pub fn goods_panel(&self) -> String {
        let i = self.selected;
        let own = self.g.owns(i);
        let mut s = self.yields(i);
        if own {
            s += &self.storehouse(i)
        }
        s += &self.trade_desk(i);
        if !own {
            s += &self.trade_ties(self.g.provinces[i].owner)
        }
        s += &self.routes(false, true);
        s += &self.manifest(true);
        if own && self.g.warehouse(&self.w, i).is_some() {
            s += &self.partner_requests(self.w.depot(i));
            s += &self.demolition(i)
        }
        s
    }
    /// Every good with what the province gains or loses in a day, and one of them in detail.
    fn yields(&self, i: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let k = self.market_good;
        let mut s = String::from(&format!(
            "<div class='line goods-head'><h3>{}</h3><small>{}</small></div><div class='goods'>",
            t!("warehouse.production"),
            t!("works.every_day")
        ));
        for (j, symbol) in GOOD_ICONS.iter().enumerate() {
            let name = good(j);
            let net = g.daily_net(&self.w, i, j);
            let (class, arrow) = trend(net);
            // What a foreign region shares among its provinces is its own business.
            let stock = if j < 3 || own {
                number(g.available_stock(g.region, i, j))
            } else {
                "?".into()
            };
            let rate = if net == 0 {
                "0".into()
            } else {
                format!("{}{}", if net > 0 { "+" } else { "−" }, number(net.abs()))
            };
            write!(
                s,
                "<button data-action='goods:{j}' aria-pressed='{}' title='{name} · {}' aria-label='{}'>{}<b class='{class}'>{rate}<i>{arrow}</i></b><small>{stock}</small></button>",
                j == k,
                t!("hud.day", format_args!("{:+}", net)),
                t!("warehouse.day", name, format_args!("{:+}", net)),
                icon(symbol)
            )
            .unwrap()
        }
        s += "</div><div class='ledger'>";
        let sites = self.w.deposits(i, k) * PRICES.deposit_per_day;
        let mut entries = vec![(t!("warehouse.sites"), "+", sites)];
        if k < 3 {
            entries.insert(
                0,
                (
                    t!("warehouse.made"),
                    "+",
                    g.camps[i].hourly(k, g.scale) * 24,
                ),
            );
            entries.push((
                t!("warehouse.used"),
                "−",
                g.provinces[i].needs(i, g.scale)[k],
            ));
            entries.push((t!("warehouse.arriving"), "", g.trade.incoming(i)[k]));
        }
        for (label, sign, n) in entries.into_iter().filter(|e| e.2 > 0) {
            write!(s, "<span>{label}<b>{sign}{}</b></span>", number(n)).unwrap()
        }
        s += "</div>";
        if own && k < 3 && g.tonight(&self.w, i, k) < 0 {
            write!(
                s,
                "<p class='shortage'>{}</p>",
                t!(
                    "warehouse.runs_out_tonight",
                    good(k),
                    [
                        t!("warehouse.happiness_falls_by_3"),
                        t!("warehouse.jobs_fall_by_2"),
                        t!("warehouse.wealth_falls_by_2")
                    ][k]
                )
            )
            .unwrap()
        } else if own && k >= 3 {
            write!(
                s,
                "<p class='tip'>{}</p>",
                t!("warehouse.all_provinces_share", some_good(k))
            )
            .unwrap()
        }
        s
    }
    /// What is under way at a place, with the ways to finish or cancel it.
    pub fn job_bar(&self, a: usize, job: &Construction) -> String {
        let done = (self.g.now - job.start) * 100 / (job.end - job.start).max(1);
        format!(
            "<div class='job'><div><b>{}</b><small>{}</small><div class='track'><i style='width:{done}%'></i></div></div>{}{}</div>",
            project(&job.id),
            duration(job.end - self.g.now),
            action(
                Command::Junction(RoadOrder::Rush(a, job.key)),
                &format!(
                    "{} · {} {}",
                    t!("word.finish"),
                    job.paid.rush_tokens,
                    icon("token")
                ),
            ),
            action(
                Command::Junction(RoadOrder::Cancel(a, job.key)),
                t!("word.cancel")
            )
        )
    }
    /// One thing to build in the main town, with its price or why it has to wait.
    fn offer_in_town(
        &self,
        i: usize,
        id: &str,
        picture: String,
        title: &str,
        note: &str,
    ) -> String {
        let g = &self.g;
        let a = self.w.depot(i);
        let p = item(id);
        let minutes = g.network.regions[g.region].minutes(p.minutes, true);
        let why = g.node_plan(&self.w, a, id).err();
        format!(
            "<div class='structure'>{picture}<div><b>{title}</b><small>{note}</small>{}{}</div><button class='tiny fill' data-action='{}' {}>{}</button></div>",
            self.price_tag(i, p.gold, p.materials(), minutes),
            why.as_ref().map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            )),
            order(&Command::Junction(RoadOrder::Build(a, id.into()))),
            if why.is_some() { "disabled" } else { "" },
            t!("barracks.build")
        )
    }
    /// The warehouse and its trucks.
    fn storehouse(&self, i: usize) -> String {
        let g = &self.g;
        let a = self.w.depot(i);
        let node = g.network.nodes.get(&a);
        let job = node.and_then(|n| n.job.as_ref());
        let mut s = String::from(&format!("<h3>{}</h3>", t!("site.warehouse")));
        if let Some(n) = g.warehouse(&self.w, i) {
            let held: i64 = n.stock.iter().sum();
            let room = PRICES.warehouse_capacity;
            write!(
                s,
                "<div class='structure'>{}<div><b>{}</b><div class='track'><i style='width:{}%'></i></div></div></div>",
                barracks::model("warehouse"),
                t!("warehouse.stored", number(held), number(room)),
                (held * 100 / room.max(1)).min(100)
            )
            .unwrap();
            let title = match n.trucks {
                0 => t!("warehouse.no_trucks_yet").into(),
                all => t!("warehouse.trucks_free", g.free_trucks(&self.w, i), all),
            };
            let note = t!("warehouse.each_carries_units_free", TRUCK_LOAD);
            if job.is_none() && n.trucks < MAX_TRUCKS {
                s += &self.offer_in_town(i, "truck", fleet::vehicle(1), &title, &note)
            } else {
                write!(
                    s,
                    "<div class='structure'>{}<div><b>{title}</b><small>{note}</small></div></div>",
                    fleet::vehicle(1)
                )
                .unwrap()
            }
        } else if job.is_none() {
            s += &self.depot_offer(i)
        }
        if let Some(job) = job {
            s += &self.job_bar(a, job)
        }
        s
    }
    fn depot_offer(&self, i: usize) -> String {
        self.offer_in_town(
            i,
            "warehouse",
            barracks::model("warehouse"),
            t!("site.warehouse"),
            &t!(
                "warehouse.stores_goods_runs_own",
                number(PRICES.warehouse_capacity)
            ),
        )
    }
    /// The warehouse in the list of what can be built.
    pub fn depot_row(&self) -> String {
        let i = self.selected;
        let a = self.w.depot(i);
        if let Some(job) = self.g.network.nodes.get(&a).and_then(|n| n.job.as_ref()) {
            return self.job_bar(a, job);
        }
        if self.g.warehouse(&self.w, i).is_none() {
            return self.depot_offer(i);
        }
        format!(
            "<button class='row' data-action='quick:stock:{i}'>{}<div><b>{}</b><small>{}</small></div><strong>{}</strong>{}</button>",
            icon("layers"),
            t!("site.warehouse"),
            t!("warehouse.goods_trucks_trade"),
            t!("word.open"),
            icon("right")
        )
    }
    fn demolition(&self, i: usize) -> String {
        let raze = Command::Junction(RoadOrder::Manage {
            area: self.w.depot(i),
            site: Site::Warehouse,
            action: SiteAction::Demolish,
        });
        format!(
            "<details class='roads'><summary>{}</summary><p class='tip'>{}</p>{}</details>",
            t!("warehouse.demolish_warehouse"),
            t!("warehouse.must_be_empty_every"),
            button(&order(&raze), "close", t!("barracks.demolish"), "danger")
        )
    }
    /// The side of the desk in use. A foreign town only buys and sells.
    pub fn side(&self) -> usize {
        let i = self.selected;
        match self.trade_side {
            SEND if !self.g.owns(i) => BUY,
            STORE if !self.g.owns(i) || self.g.warehouse(&self.w, i).is_none() => BUY,
            side => side.min(STORE),
        }
    }
    /// The own town that trades with a foreign one: the nearest with trucks to spare, or the
    /// nearest of all.
    fn trading_post(&self, other: usize, amount: i64) -> Option<usize> {
        let g = &self.g;
        let seat = self.w.places[other].seat;
        (0..g.provinces.len())
            .filter(|&j| g.owns(j))
            .min_by_key(|&j| {
                (
                    g.free_trucks(&self.w, j) < trucks_for(amount),
                    distance(self.w.places[j].seat, seat) as i64,
                )
            })
    }
    /// The best deals for the good, the side and the amount on the desk, or why there are none.
    fn deals(&self, i: usize, side: usize) -> Result<Vec<(Deal, Quote)>, String> {
        let g = &self.g;
        let k = self.market_good;
        let amount = self.trade_qty;
        let deal = |home: usize, other: usize| Deal {
            region: g.region,
            home,
            other,
            partner: g.provinces[other].owner,
            good: k,
            amount,
            import: side == BUY,
        };
        if !g.owns(i) {
            let home = self
                .trading_post(i, amount)
                .ok_or(t!("warehouse.region_needs_province_first"))?;
            let d = deal(home, i);
            return g.quote(&self.w, d).map(|q| vec![(d, q)]);
        }
        let seat = self.w.places[i].seat;
        let mut towns: Vec<usize> = (0..g.provinces.len()).filter(|&j| j != i).collect();
        towns.sort_by_cached_key(|&j| distance(self.w.places[j].seat, seat) as i64);
        // Leave out whoever has nothing to give or needs nothing, before looking for a road.
        let willing = |&j: &usize| {
            let held = g.camps[j].stores[k] / 5;
            let need = g.provinces[j].needs(j, g.scale)[k];
            match side {
                SEND => g.owns(j),
                BUY if g.owns(j) => held - amount >= need,
                BUY => held - amount >= need / 5,
                _ => !g.owns(j) && held + g.trade.incoming(j)[k] + amount <= 2 * need,
            }
        };
        towns.retain(willing);
        if side == SEND {
            towns.sort_by_cached_key(|&j| g.tonight(&self.w, j, k))
        }
        let mut found = vec![];
        let mut reason = None;
        for j in towns.into_iter().take(ASKED) {
            let d = deal(i, j);
            let running = |r: &crate::economy::Route| {
                r.deal.good == d.good && r.deal.endpoints() == d.endpoints()
            };
            if self.weekly && g.trade.routes.iter().any(running) {
                reason.get_or_insert(t!("warehouse.daily_routes_already_run").to_owned());
                continue;
            }
            match g.quote(&self.w, d) {
                Ok(q) => found.push((d, q)),
                Err(why) => {
                    reason.get_or_insert(why);
                }
            }
        }
        if found.is_empty() {
            return Err(reason.unwrap_or_else(|| {
                match side {
                    SEND => t!("warehouse.you_have_no_other"),
                    BUY => t!("warehouse.no_town_nearby_has"),
                    _ => t!("warehouse.no_town_nearby_needs"),
                }
                .into()
            }));
        }
        if side != SEND {
            found.sort_by_key(|(d, q)| -q.net(*d))
        }
        found.truncate(OFFERS);
        Ok(found)
    }
    fn deal_row(&self, d: Deal, q: Quote) -> String {
        let g = &self.g;
        let foreign = !g.owns(self.selected);
        let place = if foreign { d.home } else { d.other };
        let owner = g.provinces[place].owner;
        let net = q.net(d);
        let time = g
            .cargo_route(&self.w, d)
            .map_or(0, |trip| trip.duration(g.rules.travel_pct));
        let mut note = if foreign {
            t!("warehouse.nearest_town").to_owned()
        } else if d.domestic() {
            let daily = g.daily_net(&self.w, d.other, d.good);
            format!(
                "{} · {}",
                t!("warehouse.yours"),
                t!("hud.day", format_args!("{:+}", daily))
            )
        } else {
            REGIONS[owner].to_owned()
        };
        write!(note, " · {}", duration(time)).unwrap();
        if g.crew(&self.w, d) > 0 {
            write!(note, " · {}", t!("market.trucks")).unwrap()
        }
        let city = self.w.places[place].city();
        let way = match (foreign, d.import) {
            (true, true) => t!("warehouse.to", city),
            (true, false) => t!("warehouse.from", city),
            _ => city.into(),
        };
        let price = match net {
            0 => t!("happiness.free").into(),
            n if n > 0 => t!("warehouse.gold", n),
            n => t!("treaty.gold", -n),
        };
        format!(
            "<button class='row deal' data-action='{}' title='{} {} {}'>{}<div><b>{way}</b><small>{note}</small></div><strong class='{}'>{price}{}</strong></button>",
            order(&Command::Exchange(d, net, self.weekly)),
            side_name(self.side()),
            d.amount,
            some_good(d.good),
            crest(owner),
            if net > 0 { "positive" } else { "" },
            if self.weekly {
                format!("<small>{}</small>", t!("warehouse.each_day"))
            } else {
                String::new()
            }
        )
    }
    /// Buy, send, sell or store the selected good.
    fn trade_desk(&self, i: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let k = self.market_good;
        let name = some_good(k);
        let side = self.side();
        let mut s = format!("<h3>{} {name}</h3>", side_name(side));
        let stored = own && g.warehouse(&self.w, i).is_some();
        let open = (0..4).filter(|&j| match j {
            SEND => own,
            STORE => stored,
            _ => true,
        });
        s += &segments(
            "trade-side",
            side as i64,
            open.map(|j| (j as i64, side_name(j))),
        );
        if side == SEND && k >= 3 {
            return s + &format!(
                "<p class='tip'>{}</p>",
                t!("warehouse.all_provinces_already_share", name)
            );
        }
        let labels = AMOUNTS.map(|n| n.to_string());
        let amounts = AMOUNTS.into_iter().zip(labels.iter().map(String::as_str));
        s += &segments("trade-qty", self.trade_qty, amounts);
        if side == STORE {
            return s + &self.shelves(i);
        }
        if k >= 3 {
            return s + &self.shared_goods(i, side);
        }
        s += &segments(
            "trade-daily",
            i64::from(self.weekly),
            [(0, t!("market.once")), (1, t!("warehouse.every_day_week"))].into_iter(),
        );
        match self.deals(i, side) {
            Ok(list) => {
                for (d, q) in list {
                    s += &self.deal_row(d, q)
                }
            }
            Err(why) => write!(s, "<p class='tip'>{why}.</p>").unwrap(),
        }
        if side == BUY && own {
            s += &self.listings(i)
        }
        s + &button(
            "plan-trade",
            "right",
            t!("warehouse.choose_another_town"),
            "textlink",
        )
    }
    /// Move goods between the town, which uses them, and its warehouse, which keeps them.
    fn shelves(&self, i: usize) -> String {
        let g = &self.g;
        let a = self.w.depot(i);
        let k = self.market_good;
        let kept = g.network.nodes[&a].stock[k];
        let held = g.available_stock(g.region, i, k);
        let room = g.storage_room(a).max(0);
        let mut s = String::new();
        for (withdraw, label, note, most) in [
            (
                false,
                t!("warehouse.store"),
                format!(
                    "{} · {}",
                    t!("warehouse.outside", number(held)),
                    t!("warehouse.room", number(room))
                ),
                held.min(room),
            ),
            (
                true,
                t!("warehouse.take_out"),
                t!("warehouse.warehouse", number(kept)),
                kept,
            ),
        ] {
            let qty = self.trade_qty.min(most);
            let cmd = Command::Trade(Trade::Store {
                area: a,
                good: k,
                qty,
                withdraw,
            });
            write!(
                s,
                "<button class='row' data-action='{}' {}>{}<div><b>{label} {}</b><small>{note}</small></div>{}</button>",
                order(&cmd),
                if qty > 0 { "" } else { "disabled" },
                icon(GOOD_ICONS[k]),
                if qty > 0 { number(qty) } else { "nothing".into() },
                icon(if withdraw { "minus" } else { "plus" })
            )
            .unwrap()
        }
        s + &format!("<p class='tip'>{}</p>", t!("warehouse.people_do_not_use"))
    }
    /// Oil, iron and the like belong to the whole region and trade on the open market.
    fn shared_goods(&self, i: usize, side: usize) -> String {
        let g = &self.g;
        let k = self.market_good;
        let name = some_good(k);
        if !g.owns(i) {
            return button(
                "home",
                "focus",
                t!("warehouse.trade_from_home"),
                "secondary",
            );
        }
        if side != BUY {
            return self.sales(i);
        }
        let s = self.listings(i);
        if s.is_empty() {
            return format!(
                "<p class='tip'>{}</p>",
                t!("warehouse.nobody_sells_now_new", name)
            );
        }
        s
    }
    /// Offers of other governments, the cheapest first. They change hands at once.
    fn listings(&self, i: usize) -> String {
        let g = &self.g;
        let k = self.market_good;
        let mut s = String::new();
        let foreign = g.network.commerce.listings.iter();
        for l in foreign
            .filter(|l| l.good == k && l.seller != g.region)
            .take(OFFERS)
        {
            let qty = self.trade_qty.min(l.qty);
            let cmd = Command::Trade(Trade::Buy {
                province: i,
                listing: l.id,
                qty,
            });
            write!(
                s,
                "<button class='row deal' data-action='{}'>{}<div><b>{}</b><small>{} · {}</small></div><strong>{}</strong></button>",
                order(&cmd),
                crest(l.seller),
                t!("warehouse.from_2", qty, REGIONS[l.seller]),
                t!("market.gold_each", l.unit),
                t!("warehouse.here_at_once"),
                t!("treaty.gold", number(l.unit * qty))
            )
            .unwrap()
        }
        s
    }
    /// Offer goods to the other players.
    fn sales(&self, i: usize) -> String {
        let g = &self.g;
        let r = g.region;
        let k = self.market_good;
        let qty = self.trade_qty.min(g.available_stock(r, i, k));
        let mut s = String::new();
        let company = g.players.iter().any(|p| p.region != r);
        if qty > 0 && company {
            write!(
                s,
                "<form class='operations' id='sell-{i}-{k}'><input type='hidden' name='form' value='sell'><input type='hidden' name='good' value='{k}'><input type='hidden' name='qty' value='{qty}'><label>{}<input required type='number' name='unit' min='1' max='100000' value='{}'></label><button class='primary'>{}</button></form>",
                t!("warehouse.gold_each"),
                PRICES.surplus_price[k].max(1),
                t!("warehouse.offer", qty)
            )
            .unwrap()
        }
        let note = if company {
            t!("warehouse.other_players_see_offer")
        } else {
            t!("warehouse.only_other_players_buy")
        };
        write!(s, "<p class='tip'>{note}</p>").unwrap();
        for l in &g.network.commerce.listings {
            if l.seller == r {
                write!(
                    s,
                    "<div class='oprow'><b>{} {} · {}</b><small>{}</small></div>",
                    l.qty,
                    some_good(l.good),
                    t!("market.gold_each", l.unit),
                    t!("time.left", duration(l.until - g.now))
                )
                .unwrap()
            }
        }
        s
    }
    /// Whether a government trades with the player, and the way to talk to it.
    fn trade_ties(&self, b: usize) -> String {
        let g = &self.g;
        let info = g
            .diplomacy
            .block(g.region, b)
            .unwrap_or(if g.diplomacy.pact(g.region, b) {
                t!("warehouse.trade_without_duty")
            } else if g.human(b) {
                t!("warehouse.needs_trade_pact")
            } else {
                t!("warehouse.open_trade")
            });
        format!(
            "<button class='diplomat' data-action='peer:{b}'>{}<span><b>{}</b><small>{info} · {}</small></span>{}{}</button>",
            crest(b),
            REGIONS[b],
            t!("warehouse.negotiate"),
            council::score(g.diplomacy.opinion[b][g.region]),
            icon("right")
        )
    }
    /// Show the desk with a good on it, ready to buy.
    pub fn start_trade(&mut self, good: usize) {
        let g = &self.g;
        let r = g.region;
        if !g.active_region(r) {
            notice(t!("warehouse.region_needs_province_first_2"));
            return;
        }
        let other = g.provinces[self.selected].owner;
        if r != other && g.human(other) && !g.diplomacy.pact(r, other) {
            self.peer = other;
            self.open("relations");
            return;
        }
        self.open("");
        if self.layer != 1 || self.tracking.is_some() {
            self.mode(1)
        }
        self.reset_selection();
        self.node = None;
        self.economy_tab = 0;
        self.market_good = good.min(GOODS - 1);
        self.trade_side = BUY;
        self.show = true;
        self.redraw()
    }
    /// Warehouses beside the main towns, clear of the labels of passing trucks.
    pub fn depot_markers(&self, s: &mut String) {
        if self.scale < 1.6 {
            return;
        }
        for i in 0..self.w.places.len() {
            let a = self.w.depot(i);
            if self.g.warehouse(&self.w, i).is_none() {
                continue;
            }
            let (x, y) = self.spot(a);
            let key = format!("site:{a}:0");
            // On the land side of the city, across from its harbor.
            let east = self.harbor_spot(i).is_some_and(|h| h.0 > x);
            let side = if east { -54 } else { 54 };
            write!(s, r##"<g class="town" data-action="building:{key}" data-peek="{key}" data-depot="{i}" transform="translate({x} {y}) scale({})"><g transform="translate({side} 2)"><rect class="hit" x="-17" y="-28" width="34" height="36"/><use href="#mwarehouse" class="model" transform="scale(.45)"/></g></g>"##, 1./self.scale).unwrap()
        }
    }
}
