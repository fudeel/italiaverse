//! The warehouse of a province with its trucks, on top of the page where goods are exchanged and
//! in the lists of what can be built. Also the best towns nearby to sell to.
use super::{
    art::icon,
    economy::strip,
    region::{action, project},
    trade::Counter,
    ui::button,
    *,
};
use crate::{
    catalog::{GOODS, PRICES, item},
    economy::{Deal, Quote},
    logistics::Action as Trade,
    network::{Construction, RoadOrder, Site, SiteAction},
    warehouse::{MAX_TRUCKS, TRUCK_LOAD},
};
use std::fmt::Write;

/// The two sides of the market.
pub const BUY: usize = 0;
pub const SELL: usize = 2;
/// Towns that buy, and how many nearby towns are asked for it.
const OFFERS: usize = 4;
const ASKED: usize = 12;

pub fn order(cmd: &Command) -> String {
    let json = serde_json::to_string(cmd).unwrap();
    format!("act:{}", json.replace('\'', "&#39;"))
}
/// Buttons of which one is chosen.
pub fn segments<'a>(
    cmd: &str,
    current: i64,
    options: impl Iterator<Item = (i64, &'a str)>,
) -> String {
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
        let minutes = g.work_minutes(g.region, p.minutes, true);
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
    /// The warehouse in the page of the exchange. Without one the card says what it is good for and
    /// what it costs. With one it shows how full it is, and opens to put goods in or take them out.
    pub fn depot_card(&self, i: usize) -> String {
        let g = &self.g;
        let a = self.w.depot(i);
        let job = g.network.nodes.get(&a).and_then(|n| n.job.as_ref());
        let bar = job.map_or(String::new(), |job| self.job_bar(a, job));
        let city = self.w.places[i].city();
        let head = format!(
            "{}<div><b>{}</b><small>{}{city}</small>",
            barracks::model("warehouse"),
            t!("site.warehouse"),
            icon("map")
        );
        let Some(n) = g.warehouse(&self.w, i) else {
            let p = item("warehouse");
            let minutes = g.work_minutes(g.region, p.minutes, true);
            let why = g.node_plan(&self.w, a, "warehouse").err();
            let build = if job.is_some() {
                String::new()
            } else {
                format!(
                    "<button type='button' class='tiny fill' data-action='{}' {}>{}</button>",
                    order(&Command::Junction(RoadOrder::Build(a, "warehouse".into()))),
                    if why.is_some() { "disabled" } else { "" },
                    t!("barracks.build")
                )
            };
            let note = why.filter(|_| job.is_none()).map_or(String::new(), |why| {
                format!("<em class='missing'>{why}</em>")
            });
            let price = if job.is_some() {
                String::new()
            } else {
                self.price_tag(i, p.gold, p.materials(), minutes)
            };
            // What it opens. The region may barter with the warehouse of another province.
            let perk = |symbol: &str, text: &str, has: bool| {
                format!(
                    "<li class='{}'>{}<span>{text}</span>{}</li>",
                    if has { "has" } else { "" },
                    icon(symbol),
                    icon(if has { "check" } else { "lock" })
                )
            };
            return format!(
                "<section class='depot none'><div class='face'>{head}{price}{note}</div>{build}</div>{bar}<ul>{}{}{}</ul></section>",
                perk("swap", t!("warehouse.perk_swap"), g.barters(g.region)),
                perk("truck", t!("warehouse.perk_trucks"), false),
                perk(
                    "shield",
                    &t!("warehouse.perk_stock", number(PRICES.warehouse_capacity)),
                    false
                )
            );
        };
        let held: i64 = n.stock.iter().sum();
        let room = PRICES.warehouse_capacity;
        let mut s = format!(
            "<section class='depot'><button type='button' class='face' data-action='shelf' aria-expanded='{}'>{head}<i class='track'><i style='width:{}%'></i></i></div><span>{}<small>/ {}</small></span>{}</button>",
            self.storing,
            (held * 100 / room.max(1)).min(100),
            number(held),
            number(room),
            icon("chev")
        );
        if self.storing {
            let shelf = match self.till.as_ref().map(|t| t.counter) {
                Some(Counter::Shelf(k)) => Some(k),
                _ => None,
            };
            s += &strip("till:shelf", shelf, 0..GOODS, |k| match n.stock[k] {
                0 => ("still", "0".into()),
                v => ("", economy::short(v)),
            });
            if shelf.is_some() {
                s += &self.till_view()
            }
        }
        let mut more = String::new();
        if job.is_none() && n.trucks < MAX_TRUCKS {
            let label = t!("site.truck");
            let p = item("truck");
            let why = g.node_plan(&self.w, a, "truck").err();
            let minutes = g.work_minutes(g.region, p.minutes, true);
            write!(
                more,
                "{}<button type='button' class='only' data-action='{}' title='{label}' aria-label='{label}' {}>{}</button>",
                self.price_tag(i, p.gold, p.materials(), minutes),
                order(&Command::Junction(RoadOrder::Build(a, "truck".into()))),
                if why.is_some() { "disabled" } else { "" },
                icon("plus")
            )
            .unwrap()
        }
        write!(
            s,
            "<div class='trucks' title='{}'>{}<b>{}<small>/ {}</small></b>{more}</div>{bar}",
            t!("warehouse.each_carries_units_free", TRUCK_LOAD),
            fleet::vehicle(1),
            g.free_trucks(&self.w, i),
            n.trucks
        )
        .unwrap();
        if self.storing {
            s += &self.demolition(i)
        }
        s + "</section>"
    }
    /// How much of a good fits into the warehouse on the page, and how much is in it.
    pub fn shelf_room(&self, k: usize) -> (i64, i64) {
        let g = &self.g;
        let i = self.yard_town();
        let Some(n) = g.warehouse(&self.w, i) else {
            return (0, 0);
        };
        let room = g.storage_room(self.w.depot(i)).max(0);
        (g.available_stock(g.region, i, k).clamp(0, room), n.stock[k])
    }
    /// Put so much of a good into the warehouse, or take it out.
    pub fn shelf_out(&self, k: usize, qty: i64) -> String {
        let (into, out) = self.shelf_room(k);
        let mut s = String::new();
        for (withdraw, label, symbol, most) in [
            (false, t!("warehouse.store"), "plus", into),
            (true, t!("warehouse.take_out"), "minus", out),
        ] {
            let cmd = Command::Trade(Trade::Store {
                area: self.w.depot(self.yard_town()),
                good: k,
                qty,
                withdraw,
            });
            write!(
                s,
                "<button type='button' class='{}' data-action='{}' {}>{}<span>{label}</span></button>",
                if withdraw { "secondary" } else { "primary" },
                order(&cmd),
                if (1..=most).contains(&qty) { "" } else { "disabled" },
                icon(symbol)
            )
            .unwrap()
        }
        s
    }
    /// The trucks of the warehouse of a town, and the next one while there is room for it and
    /// nothing else is under way.
    fn truck_offer(&self, i: usize) -> String {
        let g = &self.g;
        let Some(n) = g.warehouse(&self.w, i) else {
            return String::new();
        };
        let title = match n.trucks {
            0 => t!("warehouse.no_trucks_yet").into(),
            all => t!("warehouse.trucks_free", g.free_trucks(&self.w, i), all),
        };
        let note = t!("warehouse.each_carries_units_free", TRUCK_LOAD);
        if n.job.is_none() && n.trucks < MAX_TRUCKS {
            return self.offer_in_town(i, "truck", fleet::vehicle(1), &title, &note);
        }
        format!(
            "<div class='structure'>{}<div><b>{title}</b><small>{note}</small></div></div>",
            fleet::vehicle(1)
        )
    }
    /// What the warehouse on the map makes: the next truck, or the one under way.
    pub fn garage(&self, i: usize) -> String {
        let a = self.w.depot(i);
        let job = self.g.network.nodes.get(&a).and_then(|n| n.job.as_ref());
        let job = job.map_or(String::new(), |job| self.job_bar(a, job));
        let title = t!("barracks.new_units");
        format!("<h3>{title}</h3>{}{job}", self.truck_offer(i))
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
        let place = self.g.sites_at(&self.w, a);
        let place = place.iter().position(|&s| s == Site::Warehouse);
        if let Some(job) = self.g.network.nodes.get(&a).and_then(|n| n.job.as_ref()) {
            return self.job_bar(a, job);
        }
        let Some(n) = place else {
            return self.depot_offer(i);
        };
        format!(
            "<button class='row' data-action='building:site:{a}:{n}'>{}<div><b>{}</b><small>{}</small></div><strong>{}</strong>{}</button>",
            icon("layers"),
            t!("site.warehouse"),
            t!("ui.stores_goods_runs_trucks"),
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
    /// The towns abroad that pay most for goods of an own town, or why none buys.
    pub fn deals(&self, i: usize, amount: i64, daily: bool) -> Result<Vec<(Deal, Quote)>, String> {
        let g = &self.g;
        let k = self.market_good;
        let seat = self.w.places[i].seat;
        let mut towns: Vec<usize> = (0..g.provinces.len()).filter(|&j| !g.owns(j)).collect();
        towns.sort_by_cached_key(|&j| distance(self.w.places[j].seat, seat) as i64);
        // Leave out whoever needs nothing, before looking for a road.
        towns.retain(|&j| {
            let held = g.camps[j].stores[k] / 5;
            let need = g.provinces[j].needs(j, g.scale)[k];
            held + g.trade.incoming(j)[k] + amount <= 2 * need
        });
        let mut found = vec![];
        let mut reason = None;
        for j in towns.into_iter().take(ASKED) {
            let d = Deal {
                region: g.region,
                home: i,
                other: j,
                partner: g.provinces[j].owner,
                good: k,
                amount,
                import: false,
            };
            let running = |r: &crate::economy::Route| {
                r.deal.good == d.good && r.deal.endpoints() == d.endpoints()
            };
            if daily && g.trade.routes.iter().any(running) {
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
            return Err(reason.unwrap_or_else(|| t!("warehouse.no_town_nearby_needs").into()));
        }
        found.sort_by_key(|(d, q)| -q.net(*d));
        found.truncate(OFFERS);
        Ok(found)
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
            let beside = if east { -54 } else { 54 };
            let side = self.built_side(a);
            let class = if self.building == Some(super::works::Building::Site(a, 0)) {
                " chosen"
            } else {
                ""
            };
            write!(s, r##"<g class="town{class}" data-side="{side}" data-action="building:{key}" data-peek="{key}" data-depot="{i}" transform="translate({x} {y}) scale({}) translate({beside} 2)"><rect class="hit" x="-17" y="-28" width="34" height="36"/><rect class="halo" x="-26" y="-36" width="52" height="50" rx="12"/><use href="#mwarehouse" class="model" transform="scale(.45)"/></g>"##, 1./self.scale).unwrap()
        }
    }
}
