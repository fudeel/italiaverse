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
                    let left = g.tonight(&self.w, i, k);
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
    /// Plan the trade on the desk with any town, where closed roads can ask for passage.
    pub fn plan_trade(&mut self) {
        let g = &self.g;
        let r = g.region;
        let i = self.selected;
        let import = self.side() == super::warehouse::BUY;
        let internal = self.side() == super::warehouse::SEND;
        let home = if g.owns(i) { i } else { g.home(&self.w) };
        // Prefer a town that can trade now, and reduce the amount if necessary.
        let mut candidates = (0..g.provinces.len())
            .filter(|&j| j != home && (g.owns(i) || j == i))
            .collect::<Vec<_>>();
        candidates.sort_by_cached_key(|&j| {
            let b = g.provinces[j].owner;
            (
                g.diplomacy.block(r, b).is_some(),
                (b == r) != internal,
                !g.diplomacy.pact(r, b),
                self.w.itinerary(home, j).crossings(&self.w),
                -g.diplomacy.mutual(r, b),
                distance(self.w.places[j].seat, self.w.places[home].seat) as i32,
            )
        });
        let Some(&first) = candidates.first() else {
            return;
        };
        let offer = |other: usize, amount| Deal {
            region: r,
            home,
            other,
            partner: g.provinces[other].owner,
            good: self.market_good.min(2),
            amount,
            import,
        };
        self.deal = Some(
            [self.trade_qty, LOT]
                .into_iter()
                .find_map(|qty| {
                    let mut deals = candidates.iter().map(|&j| offer(j, qty));
                    deals.find(|&d| g.quote(&self.w, d).is_ok())
                })
                .unwrap_or_else(|| offer(first, self.trade_qty)),
        );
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
            let price = match net {
                0 => "your trucks".into(),
                n => format!("{n:+} gold each"),
            };
            write!(s,"<div class='policy'>{}<div><b>{} → {}</b><small>{} {} · {price} · {} left</small></div>",icon(super::art::GOOD_ICONS[d.good]),self.w.places[src].city(),self.w.places[dst].city(),d.amount,SUPPLIES[d.good].to_lowercase(),r.left).unwrap();
            if ours {
                write!(
                    s,
                    "<button class='tiny' data-action='endroute:{}'>Stop</button>",
                    r.id
                )
                .unwrap()
            }
            s += "</div>"
        }
        if !s.is_empty() {
            s = format!(
                "<h3>Daily routes</h3><small class='footnote'>Next departure in {}</small>{s}",
                duration(1440 - g.now % 1440)
            )
        }
        s
    }
}
