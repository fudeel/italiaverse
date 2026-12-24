//! The Economy panel. The goods of a province come first, then its warehouse and trucks, and one
//! desk that buys, sends, sells and stores whichever good is selected.
use super::{
    art::{GOOD_ICONS, crest, icon},
    region::{action, title_case},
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
const SIDES: [&str; 4] = ["Buy", "Send", "Sell", "Store"];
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
        let mut s = String::from(
            "<div class='line goods-head'><h3>Production</h3><small>Every day</small></div><div class='goods'>",
        );
        for (j, name) in GOODS.iter().enumerate() {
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
                "<button data-action='goods:{j}' aria-pressed='{}' title='{name} · {net:+} a day' aria-label='{name}, {net:+} a day'>{}<b class='{class}'>{rate}<i>{arrow}</i></b><small>{stock}</small></button>",
                j == k,
                icon(GOOD_ICONS[j])
            )
            .unwrap()
        }
        s += "</div><div class='ledger'>";
        let sites = self.w.deposits(i, k) * PRICES.deposit_per_day;
        let mut entries = vec![("Sites", "+", sites)];
        if k < 3 {
            entries.insert(0, ("Made", "+", g.camps[i].hourly(k, g.scale) * 24));
            entries.push(("Used", "−", g.provinces[i].needs(i, g.scale)[k]));
            entries.push(("Arriving", "", g.trade.incoming(i)[k]));
        }
        for (label, sign, n) in entries.into_iter().filter(|e| e.2 > 0) {
            write!(s, "<span>{label}<b>{sign}{}</b></span>", number(n)).unwrap()
        }
        s += "</div>";
        if own && k < 3 && g.tonight(&self.w, i, k) < 0 {
            write!(
                s,
                "<p class='shortage'>{} runs out tonight. {}.</p>",
                GOODS[k],
                [
                    "Happiness falls by 3",
                    "Jobs fall by 2",
                    "Wealth falls by 2"
                ][k]
            )
            .unwrap()
        } else if own && k >= 3 {
            write!(
                s,
                "<p class='tip'>All your provinces share {}.</p>",
                GOODS[k].to_lowercase()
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
            title_case(&job.id),
            duration(job.end - self.g.now),
            action(
                Command::Junction(RoadOrder::Rush(a, job.key)),
                &format!("Finish · {} {}", job.paid.rush_tokens, icon("token")),
            ),
            action(Command::Junction(RoadOrder::Cancel(a, job.key)), "Cancel")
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
            "<div class='structure'>{picture}<div><b>{title}</b><small>{note}</small>{}{}</div><button class='tiny fill' data-action='{}' {}>Build</button></div>",
            self.price_tag(i, p.gold, p.materials(), minutes),
            why.as_ref().map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            )),
            order(&Command::Junction(RoadOrder::Build(a, id.into()))),
            if why.is_some() { "disabled" } else { "" }
        )
    }
    /// The warehouse and its trucks.
    fn storehouse(&self, i: usize) -> String {
        let g = &self.g;
        let a = self.w.depot(i);
        let node = g.network.nodes.get(&a);
        let job = node.and_then(|n| n.job.as_ref());
        let mut s = String::from("<h3>Warehouse</h3>");
        if let Some(n) = g.warehouse(&self.w, i) {
            let held: i64 = n.stock.iter().sum();
            let room = PRICES.warehouse_capacity;
            write!(
                s,
                "<div class='structure'>{}<div><b>{} of {} stored</b><div class='track'><i style='width:{}%'></i></div></div></div>",
                barracks::model("warehouse"),
                number(held),
                number(room),
                (held * 100 / room.max(1)).min(100)
            )
            .unwrap();
            let title = match n.trucks {
                0 => "No trucks yet".into(),
                all => format!("{} of {all} trucks free", g.free_trucks(&self.w, i)),
            };
            let note = format!("Each carries {TRUCK_LOAD} units for free");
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
            "Warehouse",
            &format!(
                "Stores {} goods and runs your own trucks",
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
            "<button class='row' data-action='quick:stock:{i}'>{}<div><b>Warehouse</b><small>Goods, trucks and trade</small></div><strong>Open</strong>{}</button>",
            icon("layers"),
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
            "<details class='roads'><summary>Demolish warehouse</summary><p class='tip'>It must be empty, with every truck at home. You get nothing back for it.</p>{}</details>",
            button(&order(&raze), "close", "Demolish", "danger")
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
                .ok_or("Your region needs a province first")?;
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
                reason.get_or_insert("Your daily routes already run there".to_owned());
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
                    SEND => "You have no other town",
                    BUY => "No town nearby has that much to spare",
                    _ => "No town nearby needs that much",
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
            "Your nearest town".to_owned()
        } else if d.domestic() {
            let daily = g.daily_net(&self.w, d.other, d.good);
            format!("Yours · {daily:+} a day")
        } else {
            REGIONS[owner].to_owned()
        };
        write!(note, " · {}", duration(time)).unwrap();
        if g.crew(&self.w, d) > 0 {
            note += " · your trucks"
        }
        let way = match (foreign, d.import) {
            (true, true) => "To ",
            (true, false) => "From ",
            _ => "",
        };
        let price = match net {
            0 => "Free".into(),
            n if n > 0 => format!("+{n} gold"),
            n => format!("{} gold", -n),
        };
        format!(
            "<button class='row deal' data-action='{}' title='{} {} {}'>{}<div><b>{way}{}</b><small>{note}</small></div><strong class='{}'>{price}{}</strong></button>",
            order(&Command::Exchange(d, net, self.weekly)),
            SIDES[self.side()],
            d.amount,
            GOODS[d.good].to_lowercase(),
            crest(owner),
            self.w.places[place].city(),
            if net > 0 { "positive" } else { "" },
            if self.weekly {
                "<small>each day</small>"
            } else {
                ""
            }
        )
    }
    /// Buy, send, sell or store the selected good.
    fn trade_desk(&self, i: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let k = self.market_good;
        let name = GOODS[k].to_lowercase();
        let side = self.side();
        let mut s = format!("<h3>{} {name}</h3>", SIDES[side]);
        let stored = own && g.warehouse(&self.w, i).is_some();
        let open = (0..SIDES.len()).filter(|&j| match j {
            SEND => own,
            STORE => stored,
            _ => true,
        });
        s += &segments(
            "trade-side",
            side as i64,
            open.map(|j| (j as i64, SIDES[j])),
        );
        if side == SEND && k >= 3 {
            return s
                + &format!(
                    "<p class='tip'>All your provinces already share {name}. There is nothing to send.</p>"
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
            [(0, "Once"), (1, "Every day for a week")].into_iter(),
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
        s + &button("plan-trade", "right", "Choose another town", "textlink")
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
                "Store",
                format!("{} outside · room for {}", number(held), number(room)),
                held.min(room),
            ),
            (
                true,
                "Take out",
                format!("{} in the warehouse", number(kept)),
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
        s + "<p class='tip'>Your people do not use what the warehouse keeps.</p>"
    }
    /// Oil, iron and the like belong to the whole region and trade on the open market.
    fn shared_goods(&self, i: usize, side: usize) -> String {
        let g = &self.g;
        let k = self.market_good;
        let name = GOODS[k].to_lowercase();
        if !g.owns(i) {
            return button("home", "focus", "Trade from home", "secondary");
        }
        if side != BUY {
            return self.sales(i);
        }
        let s = self.listings(i);
        if s.is_empty() {
            return format!(
                "<p class='tip'>Nobody sells {name} now. New offers come at midnight.</p>"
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
                "<button class='row deal' data-action='{}'>{}<div><b>{qty} from {}</b><small>{} gold each · here at once</small></div><strong>{} gold</strong></button>",
                order(&cmd),
                crest(l.seller),
                REGIONS[l.seller],
                l.unit,
                number(l.unit * qty)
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
                "<form class='operations' id='sell-{i}-{k}'><input type='hidden' name='form' value='sell'><input type='hidden' name='good' value='{k}'><input type='hidden' name='qty' value='{qty}'><label>Gold each<input required type='number' name='unit' min='1' max='100000' value='{}'></label><button class='primary'>Offer {qty}</button></form>",
                PRICES.surplus_price[k].max(1)
            )
            .unwrap()
        }
        s += if company {
            "<p class='tip'>Other players see your offer for 48 hours.</p>"
        } else {
            "<p class='tip'>Only other players buy it, and you play alone now.</p>"
        };
        for l in &g.network.commerce.listings {
            if l.seller == r {
                write!(
                    s,
                    "<div class='oprow'><b>{} {} · {} gold each</b><small>{} left</small></div>",
                    l.qty,
                    GOODS[l.good].to_lowercase(),
                    l.unit,
                    duration(l.until - g.now)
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
                "Trade without duty"
            } else if g.human(b) {
                "Needs a trade pact"
            } else {
                "Open to trade"
            });
        format!(
            "<button class='diplomat' data-action='peer:{b}'>{}<span><b>{}</b><small>{info} · Negotiate</small></span>{}{}</button>",
            crest(b),
            REGIONS[b],
            council::score(g.diplomacy.opinion[b][g.region]),
            icon("right")
        )
    }
    /// Show the desk with a good on it, ready to buy.
    pub fn start_trade(&mut self, good: usize) {
        let g = &self.g;
        let r = g.region;
        if !g.active_region(r) {
            notice("Your region needs a province first.");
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
        self.market_good = good.min(GOODS.len() - 1);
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
            write!(s,r##"<g class="town" data-action="building:{key}" data-peek="{key}" data-depot="{i}" transform="translate({x} {y}) scale({})"><g transform="translate({side} 2)"><rect class="hit" x="-17" y="-28" width="34" height="36"/><use href="#mwarehouse" class="model" transform="scale(.45)"/></g></g>"##,1./self.scale).unwrap()
        }
    }
}
