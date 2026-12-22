//! Goods inspector, live prices and route management. Quotes use the same Rust rules as the host.
use super::{art::icon, ui::button, *};
use crate::economy::{Deal, LOT, MAX_LOTS};
use crate::passage::{Travel, plural};
use std::fmt::Write;

fn select_option(id: usize, current: usize, label: &str) -> String {
    format!(
        "<option value='{id}' {}>{label}</option>",
        if id == current { "selected" } else { "" }
    )
}

impl App {
    pub fn inventory(&self) -> String {
        let i = self.selected;
        let g = &self.g;
        let c = &g.camps[i];
        let mut s = String::from(
            "<div class='line goods-head'><h3>City stock</h3><small>Stock · Daily balance</small></div><div class='commodities'>",
        );
        let incoming = g.trade.incoming(i);
        for (k, name) in SUPPLIES.iter().enumerate() {
            let balance = g.daily_balance(i, k);
            let low = g.forecast_stock(i, k) < 0;
            write!(s,"<button data-action='goods:{k}' aria-pressed='{}'>{}<small>{name}</small><b>{}</b><small class='{}'>{balance:+} / day</small></button>",self.goods==Some(k),fleet::vehicle(k),number(c.stores[k]/5),if low||balance<0 {"negative"}else{"positive"}).unwrap();
        }
        s += "</div>";
        s += "<div class='duo'>";
        s += &button(
            &format!("trade:{}", self.goods.unwrap_or(1)),
            "truck",
            "Dispatch",
            "primary",
        );
        s += &button("economy_tab:1", "map", "Local routes", "secondary");
        s += "</div>";
        if let Some(k) = self.goods {
            let p = &g.provinces[i];
            let after = g.forecast_stock(i, k);
            let change = g.route_balance(i, k);
            write!(s,"<div class='balance'><div class='line'>Production<b>{} / hour</b></div><div class='line'>Daily demand<b>{}</b></div><div class='line'>Inbound cargo<b>{}</b></div><div class='line'>Free capacity<b>{}</b></div><div class='line'>Trade by midnight<b>{change:+}</b></div><div class='line'>After midnight<b class='{}'>{}</b></div></div>",c.hourly(k,g.scale),p.needs(i,g.scale)[k],number(incoming[k]),number((MAX_STOCK*5-c.stores[k])/5-incoming[k]),if after<0 {"negative"}else{"positive"},if after<0 {format!("{} short",-after)}else{number(after)}).unwrap();
            write!(s,"<small class='footnote'>If {} runs out at midnight, {}. Forecast assumes current workers and scheduled deliveries.</small>",SUPPLIES[k].to_lowercase(),["happiness falls by 3","employment falls by 2","wealth falls by 2"][k]).unwrap();
        } else {
            write!(s,"<button class='freight-row' data-action='economy_tab:1'>{}<span><b>Protected payments</b><small>{} gold on the way to you</small></span>{}</button>",fleet::vehicle(3),number(g.trade.shipments.iter().filter(|s|s.deal.seller()==g.region && s.deal.endpoints().0==i).map(|s|s.quote.proceeds(s.deal)).sum()),icon("right")).unwrap();
            let shortages: Vec<_> = (0..3)
                .filter(|&k| g.forecast_stock(i, k) < 0)
                .map(|k| SUPPLIES[k])
                .collect();
            if !shortages.is_empty() {
                write!(
                    s,
                    "<small class='shortage'>At risk tonight · {}</small>",
                    shortages.join(", ")
                )
                .unwrap()
            }
        }
        if self.goods.is_none() {
            s += &self.manifest(true);
            write!(s,"<h3>Local economy</h3><button class='policy' data-action='economy_tab:2'><div><b>{:+} gold per day</b><small>{}% tax · {}% employment · {}% wealth</small></div>{}</button>",g.province_income(i),g.provinces[i].taxes,g.provinces[i].jobs,g.provinces[i].wealth,icon("right")).unwrap();
        }
        if g.owns(i)
            && let Some(k) = self.goods
        {
            let reason = g.supply_check(i, k).err();
            write!(s,"<button class='policy' data-action='supply:{k}' {}><div><b>{}</b><small>Spend {} {} · +6 {} · once daily</small>{}</div>{}</button>",if reason.is_some(){"disabled"}else{""},crate::economy::PROGRAMS[k],crate::economy::supply_cost(k),SUPPLIES[k],["happiness","employment","wealth"][k],reason.map(|msg|format!("<small class='missing'>{msg}</small>")).unwrap_or_default(),icon("right")).unwrap()
        }
        if !g.owns(i) {
            let b = g.provinces[i].owner;
            let info = g
                .diplomacy
                .block(g.region, b)
                .unwrap_or(if g.diplomacy.pact(g.region, b) {
                    "Duty-free trade"
                } else if g.human(b) {
                    "Trade pact required"
                } else {
                    "Trade open"
                });
            write!(s,"<button class='diplomat' data-action='peer:{b}'>{}<span><b>{}</b><small>{info} · Negotiate</small></span>{}{}</button>",art::crest(b),REGIONS[b],council::score(g.diplomacy.opinion[b][g.region]),icon("right")).unwrap();
        }
        s
    }
    pub fn accounts(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::from("<div class='balance'>");
        for (key, n) in [
            ("Taxes less upkeep", g.income(r) - g.pact_income(r)),
            ("Trade pacts per day", g.pact_income(r)),
            ("Trade by midnight", g.route_net(r)),
            ("Expected at midnight", g.income(r) + g.route_net(r)),
            ("Trade today", g.trade.today[r]),
            ("Trade yesterday", g.trade.yesterday[r]),
        ] {
            write!(s, "<div class='line'>{key}<b>{n:+} gold</b></div>").unwrap()
        }
        s += "</div>";
        s += &button("open:routes", "map", "Manage routes", "secondary");
        s + &self.shortages()
    }
    /// Provinces that run out of a good at midnight.
    pub fn shortages(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let mut risks = Vec::new();
        for i in 0..g.provinces.len() {
            if g.owns(i) {
                for (k, name) in SUPPLIES.iter().enumerate() {
                    let left = g.forecast_stock(i, k);
                    if left < 0 {
                        risks.push((left, i, k, name))
                    }
                }
            }
        }
        if !risks.is_empty() {
            risks.sort();
            s += "<h3>Shortages tonight</h3>";
            for (left, i, k, name) in risks {
                write!(s,"<button class='policy' data-action='stockroom:{i}:{k}'><div><b>{}</b><small>{name} · {} short</small></div>{}</button>",self.w.places[i].city(),-left,icon("right")).unwrap();
            }
        }
        s
    }
    pub fn start_trade(&mut self, good: usize) {
        let g = &self.g;
        let r = g.region;
        let i = self.selected;
        if !g.active_region(r) {
            notice("Your region needs a province first.");
            return;
        }
        let other = g.provinces[i].owner;
        if r != other && g.human(other) && !g.diplomacy.pact(r, other) {
            self.peer = other;
            self.open("relations");
            return;
        }
        let home = if g.owns(i) { i } else { g.home(&self.w) };
        // Keep the chosen province. Prefer an executable import and reduce the lot if necessary.
        let mut candidates = (0..g.provinces.len())
            .filter(|&j| j != home && (g.owns(i) || j == i))
            .collect::<Vec<_>>();
        candidates.sort_by_cached_key(|&j| {
            let b = g.provinces[j].owner;
            (
                g.diplomacy.block(r, b).is_some(),
                self.deal.is_none_or(|d| d.other != j),
                b == r,
                !g.diplomacy.pact(r, b),
                self.w.itinerary(home, j).crossings(&self.w),
                -g.diplomacy.mutual(r, b),
                distance(self.w.places[j].seat, self.w.places[home].seat) as i32,
            )
        });
        let Some(&first) = candidates.first() else {
            return;
        };
        let offer = |other: usize, amount, import| Deal {
            region: r,
            home,
            other,
            partner: g.provinces[other].owner,
            good: good.min(2),
            amount,
            import,
        };
        self.deal = Some(
            [(100, true), (LOT, true), (100, false), (LOT, false)]
                .into_iter()
                .find_map(|(qty, buy)| {
                    candidates
                        .iter()
                        .map(|&j| offer(j, qty, buy))
                        .find(|&d| g.quote(&self.w, d).is_ok())
                })
                .unwrap_or_else(|| offer(first, 100, true)),
        );
        self.weekly = false;
        if self.layer != 1 {
            self.mode(1)
        }
        self.open("exchange");
        self.frame_route()
    }
    pub fn trade_change(&mut self, cmd: &str, id: usize) {
        let Some(mut d) = self.deal else { return };
        match cmd {
            "dealhome" if self.g.owns(id) => {
                if id == d.other {
                    d.other = d.home
                }
                d.home = id
            }
            "dealer" if id < self.g.provinces.len() => d.other = id,
            "cargo" if id < 3 => d.good = id,
            "lots" => d.amount = id as i64 * LOT,
            "direction" => d.import = id == 0,
            "weekly" => self.weekly = id == 1,
            "best" => {
                let best = self
                    .g
                    .provinces
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.owner != d.region)
                    .filter_map(|(i, p)| {
                        let test = Deal {
                            other: i,
                            partner: p.owner,
                            ..d
                        };
                        self.g.quote(&self.w, test).ok().map(|q| (q.net(test), i))
                    })
                    .max();
                if let Some((_, i)) = best {
                    d.other = i
                } else {
                    notice("No foreign offers available for that quantity.");
                    return;
                }
            }
            _ => return,
        }
        d.partner = self.g.provinces[d.other].owner;
        self.deal = Some(d);
        self.dialog_view();
        if matches!(cmd, "dealhome" | "dealer" | "best") {
            self.frame_route()
        }
    }
    pub fn exchange_ui(&self) -> String {
        let Some(d) = self.deal else {
            return String::new();
        };
        let mut s = String::from(
            "<div class='trade-form'><div class='fields'><label>Your province<select data-change='dealhome'>",
        );
        for (i, p) in self
            .w
            .places
            .iter()
            .enumerate()
            .filter(|(i, _)| self.g.owns(*i))
        {
            s += &select_option(i, d.home, p.city())
        }
        s += "</select></label><label>Trading partner<select data-change='dealer'>";
        for owner in std::iter::once(d.region).chain((0..20).filter(|&b| b != d.region)) {
            let mut rows = String::new();
            for (i, p) in self
                .w
                .places
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != d.home && self.g.provinces[*i].owner == owner)
            {
                rows += &select_option(i, d.other, p.city())
            }
            if !rows.is_empty() {
                write!(
                    s,
                    "<optgroup label=\"{}\">{rows}</optgroup>",
                    if owner == d.region {
                        "Internal transfers"
                    } else {
                        REGIONS[owner]
                    }
                )
                .unwrap()
            }
        }
        s += "</select></label></div><div class='segments'>";
        for (k, name) in if d.domestic() {
            ["Receive", "Send"]
        } else {
            ["Import", "Export"]
        }
        .iter()
        .enumerate()
        {
            write!(
                s,
                "<button data-action='direction:{k}' aria-pressed='{}'>{name}</button>",
                d.import == (k == 0)
            )
            .unwrap()
        }
        s += "</div><div class='fields'><label>Goods<select data-change='cargo'>";
        for (k, name) in SUPPLIES.iter().enumerate() {
            s += &select_option(k, d.good, name)
        }
        s += "</select></label><label>Units per shipment<select data-change='lots'>";
        for n in 1..=MAX_LOTS {
            s += &select_option(
                n as usize,
                (d.amount / LOT) as usize,
                &(n * LOT).to_string(),
            )
        }
        s += "</select></label></div>";
        write!(s,"<div class='segments'><button data-action='weekly:0' aria-pressed='{}'>Once</button><button data-action='weekly:1' aria-pressed='{}'>7 deliveries</button></div>",!self.weekly,self.weekly).unwrap();
        s += "<div class='line comparison'><small>Compare foreign markets</small><button class='tiny' data-action='best'>Best offer</button></div>";
        write!(s, "<div id='terms'>{}</div></div>", self.terms()).unwrap();
        s
    }
    pub fn terms(&self) -> String {
        let Some(d) = self.deal else {
            return String::new();
        };
        let g = &self.g;
        let (src, dst) = d.endpoints();
        let k = d.good;
        let mut s = format!(
            "<div class='shipment'><div><b>{}</b><small>{} in stock</small></div>{}<div><b>{}</b><small>{} in stock</small></div></div>",
            self.w.places[src].city(),
            number(g.camps[src].stores[k] / 5),
            icon("right"),
            self.w.places[dst].city(),
            number(g.camps[dst].stores[k] / 5)
        );
        // Cargo crosses its own and the partner's areas. Anyone else's need passage.
        let travel = Travel::Cargo {
            region: d.region,
            partner: d.partner,
        };
        let (trip, closed) = g.route(&self.w, src, dst, travel);
        let eta = trip.duration(g.rules.travel_pct);
        let crossings = trip.crossings(&self.w);
        let summary = if closed.is_empty() {
            format!(
                "<b>{} km · {}</b><small>{} · ETA {} {}</small>",
                trip.km,
                duration(eta),
                match crossings {
                    0 => "Road".into(),
                    1 => "1 ferry".into(),
                    n => format!("{n} ferries"),
                },
                date(g.now + eta),
                time(g.now + eta)
            )
        } else {
            format!(
                "<b class='missing'>No passage</b><small>{} closed · ask below</small>",
                plural(closed.len(), "area")
            )
        };
        write!(
            s,
            "<div class='quote-rig'>{}<div>{summary}</div>{}</div>",
            fleet::vehicle(k),
            if d.domestic() {
                String::new()
            } else {
                fleet::vehicle(3)
            }
        )
        .unwrap();
        s += &self.waypoints(&trip, &closed);
        if !d.domestic() {
            let v = g.diplomacy.opinion[d.partner][d.region];
            write!(
                s,
                "<div class='line comparison'><span>{} · {}</span>{}</div>",
                REGIONS[d.partner],
                if g.diplomacy.pact(d.region, d.partner) {
                    "Pact"
                } else {
                    crate::diplomacy::stance(v)
                },
                council::score(v)
            )
            .unwrap()
        }
        if self.weekly {
            s += "<small class='footnote'>One departure now, then six at midnight at this price. A missed shipment ends the contract.</small>";
            if g.trade
                .routes
                .iter()
                .any(|r| r.deal.good == d.good && r.deal.endpoints() == d.endpoints())
            {
                s += "<p class='shortage'>This route already runs daily.</p>";
                s += &button("open:routes", "map", "Manage routes", "secondary");
                return s;
            }
        }
        match g.quote(&self.w, d) {
            Ok(q) => {
                let net = q.net(d);
                write!(s,"<div class='balance'><div class='line'>Goods value<b>{} gold</b></div><div class='line'>Freight / duty<b>{} / {} gold</b></div><div class='line'>{}<b>{} → {}</b></div></div>",q.value,q.freight,q.duty,if net>0{"On arrival"}else{"At dispatch"},number(g.regions[d.region].gold),number(g.regions[d.region].gold+net)).unwrap();
                if !d.domestic() {
                    write!(s,"<small class='footnote'>Armored payment · Seller receives {} gold at arrival.</small>",q.proceeds(d)).unwrap();
                    if !g.human(d.partner) {
                        let desc = if (g.now + eta) / 1440 > g.now / 1440 || g.goodwill_available(d)
                        {
                            "Computer opinion +3 on delivery"
                        } else {
                            "Today's goodwill already earned"
                        };
                        write!(
                            s,
                            "<small class='footnote'>{desc} · once per region pair per day</small>"
                        )
                        .unwrap()
                    }
                }
                if self.weekly {
                    write!(
                        s,
                        "<small class='footnote'>Full contract · {} units · {:+} gold</small>",
                        d.amount * 7,
                        net * 7
                    )
                    .unwrap()
                }
                s += &button(
                    &format!("exchange:{net}"),
                    "truck",
                    &format!(
                        "{} · {net:+} gold{}",
                        if self.weekly {
                            "Start route"
                        } else {
                            "Dispatch"
                        },
                        if self.weekly { " each" } else { "" }
                    ),
                    "primary",
                );
            }
            Err(msg) => {
                write!(s, "<p class='shortage'>{msg}.</p>").unwrap();
                if g.owns(dst)
                    && g.camps[dst].stores[k] + 5 * (d.amount + g.trade.incoming(dst)[k])
                        > MAX_STOCK * 5
                {
                    s += &button(
                        &format!("stockroom:{dst}:{k}"),
                        "bank",
                        "Manage stored goods",
                        "secondary",
                    );
                }
                if g.diplomacy.block(d.region, d.partner).is_some() {
                    s += &button(
                        &format!("council:{}", d.other),
                        "branch",
                        "Review relations",
                        "secondary",
                    );
                }
            }
        }
        s
    }
    pub fn routes(&self, all: bool, local: bool) -> String {
        let g = &self.g;
        let mut s = String::new();
        for r in &g.trade.routes {
            let d = r.deal;
            let ours = [d.region, d.partner].contains(&g.region);
            if !all && !ours {
                continue;
            }
            let (src, dst) = d.endpoints();
            if local && ![src, dst].contains(&self.selected) {
                continue;
            }
            let net = if d.partner == g.region && !d.domestic() {
                if d.import {
                    r.quote.value
                } else {
                    -r.quote.value
                }
            } else {
                r.quote.net(d)
            };
            write!(s,"<div class='policy'><div><b>{} → {}</b><small>{} {} · {net:+} gold each · {} left</small></div>",self.w.places[src].city(),self.w.places[dst].city(),d.amount,SUPPLIES[d.good],r.left).unwrap();
            if ours {
                write!(
                    s,
                    "<button class='tiny' data-action='endroute:{}'>Cancel</button>",
                    r.id
                )
                .unwrap()
            }
            s += "</div>"
        }
        if !s.is_empty() {
            s = format!(
                "<h3>Trade routes</h3><small class='footnote'>Next departure in {}. Cancellation stops future dispatches only.</small>{s}",
                duration(1440 - g.now % 1440)
            )
        }
        s
    }
}
