use super::{
    art::{crest, icon},
    *,
};
use std::fmt::Write;
pub fn button(action: &str, symbol: &str, label: &str, class: &str) -> String {
    format!(
        r#"<button type="button" class="{class}" data-action="{action}" title="{label}" aria-label="{label}">{}{}</button>"#,
        icon(symbol),
        if class.contains("only") {
            String::new()
        } else {
            format!("<span>{label}</span>")
        }
    )
}
pub fn compact(v: i64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1e6)
    } else {
        number(v)
    }
}
fn gauge(label: &str, n: u32) -> String {
    format!(
        "<div class='gauge'><span>{label}</span><div class='track'><i style='width:{n}%'></i></div><b>{n}%</b></div>"
    )
}
pub(super) fn pair(label: &str, v: impl std::fmt::Display) -> String {
    format!("<div class='datum'><span>{label}</span><b>{v}</b></div>")
}
pub(super) fn link(cmd: &str, k: &str, title: &str, detail: &str, tail: &str) -> String {
    format!(
        "<button class='row' data-action='{cmd}'>{}<div><b>{title}</b><small>{detail}</small></div><strong>{tail}</strong>{}</button>",
        icon(k),
        icon("right")
    )
}
impl App {
    pub fn panel(&self) {
        let g = &self.g;
        let i = self.selected;
        let r = g.region;
        let p = &g.provinces[i];
        let own = g.owns(i);
        let place = &self.w.places[i];
        let card = self.card();
        let visible = self.show || self.tracking.is_some() || card.is_some();
        attr(
            "stage",
            "data-building",
            &self.building.is_some().to_string(),
        );
        attr(
            "game",
            "data-inspector",
            if !visible {
                "closed"
            } else if card.is_some() {
                "units"
            } else {
                "open"
            },
        );
        if !visible {
            return html("panel", "");
        }
        if let Some(card) = card {
            return html("panel", &card);
        }
        if let Some(a) = self.node {
            return html("panel", &self.junction_panel(a));
        }
        let building = map::settlement(place);
        let mut s = if let Some((id, _)) = self.tracking {
            let id = id + 1;
            format!(
                "<div class='scene fleet-scene'><div>{}<div><small>{} · Logistics</small><h1>Shipment #{id:03}</h1></div>{}</div></div>",
                crest(r),
                REGIONS[r],
                button("deselect", "close", "Close tracking", "only")
            )
        } else {
            format!(
                "<div class='scene'>{}<div>{}<div><small>{} · {}</small><h1>{}</h1></div>{}</div></div>",
                barracks::model(building),
                crest(p.owner),
                REGIONS[p.owner],
                match (own, g.is_capital(i)) {
                    (true, true) => "★ Your capital",
                    (true, false) => "Your province",
                    (false, true) => "★ Foreign capital",
                    (false, false) => "Foreign province",
                },
                place.city(),
                button(&format!("go:{i}"), "focus", "Center on province", "only")
            )
        };
        if self.layer == 1 {
            let count = g
                .trade
                .shipments
                .iter()
                .filter(|s| {
                    let (a, b) = s.deal.endpoints();
                    s.visible(r) && [a, b].contains(&i)
                })
                .count();
            s += "<nav class='economy_tab' aria-label='Economy'>";
            for (j, key) in ["Goods", "Fleet", "Budget", "Market"].iter().enumerate() {
                write!(
                    s,
                    "<button data-action='economy_tab:{j}' aria-pressed='{}'>{key}{}</button>",
                    self.economy_tab == j,
                    if j == 1 {
                        format!("<b>{count}</b>")
                    } else {
                        String::new()
                    }
                )
                .unwrap();
            }
            s += "</nav>"
        }
        let mut body = String::new();
        if self.layer == 0 || self.layer == 1 && self.economy_tab == 0 {
            body += "<div class='line goods-head'><h3>Makes every day</h3></div>";
            body += &self.town_output(i)
        }
        // Everything on its way here that the player can look at or stop.
        for o in g.orders.iter().filter(|o| {
            matches!(self.layer, 0 | 3)
                && (o.to == i || o.from == i && o.region == r)
                && (o.region == r || own)
        }) {
            body += &link(
                &format!("column:{}", o.id),
                o.kind.icon(),
                &if o.kind.armed() {
                    format!("{} · {} troops", o.kind.title(), number(o.men as i64))
                } else {
                    o.kind.title().into()
                },
                &self.order_route(o),
                &duration(o.end - g.now),
            )
        }
        for siege in g
            .sieges
            .iter()
            .filter(|s| s.province == i && matches!(self.layer, 0 | 3))
        {
            let (title, detail) = self.siege_text(siege);
            body += &link(
                &format!("siege:{i}"),
                if siege.fighting { "swords" } else { "flag" },
                &title,
                &detail,
                &if siege.waiting() {
                    "Waiting".into()
                } else {
                    duration(siege.until - g.now)
                },
            )
        }
        if g.camps[i].disrupted_until > g.now {
            write!(
                body,
                "<p class='missing'>Production and fortifications offline · Repairs in {}</p>",
                duration(g.camps[i].disrupted_until - g.now)
            )
            .unwrap()
        }
        match self.layer {
            0 => body += &self.politics_panel(),
            1 if self.economy_tab == 0 => {
                if own {
                    body += &button("economy_tab:3", "coins", "Buy and sell", "primary");
                }
                body += &self.inventory()
            }
            1 if self.economy_tab == 3 => body += &self.marketplace(),
            1 if self.economy_tab == 1 => body += &self.fleet_panel(),
            1 => {
                for (k, v) in [
                    ("Taxes", g.province_taxes(i)),
                    ("Troops and buildings", -g.province_upkeep(i)),
                    ("Every day", g.province_income(i)),
                ] {
                    body += &pair(k, format!("{v:+} gold"))
                }
                body += &gauge("Jobs", p.jobs);
                body += &gauge("Wealth", p.wealth);
                if own {
                    body += &self.budget()
                }
            }
            4 => body += &self.skies(i),
            2 => body += &self.happiness_panel(),
            _ if own => {
                s += &self.army_tabs();
                body += &self.army_ui()
            }
            _ => body += &self.rival_panel(),
        }
        write!(
            s,
            "<section class='details' data-scroll id='detail-{}-{i}-{}-{}'>{body}</section>",
            self.layer,
            if self.layer == 3 {
                self.tab
            } else {
                self.economy_tab
            },
            self.tracking.map_or(0, |t| t.0 + 1)
        )
        .unwrap();
        html("panel", &s);
    }
    /// A foreign town: what defends it, who can take it and how to win it over.
    fn rival_panel(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let r = g.region;
        let p = &g.provinces[i];
        let hall = self.w.depot(i);
        let seen = self.sight.troops(hall);
        let mut s = String::new();
        if seen {
            write!(
                s,
                "<div class='line'><b>{} troops</b><span>{} defense</span></div>",
                number(p.troops as i64),
                number(g.defense_at(i, Army::default()) as i64)
            )
            .unwrap();
            if p.troops > 0 {
                s += &self.roll(g.camps[i].army, p.owner)
            }
        } else {
            s += "<div class='line'><b>Unknown defenders</b></div>"
        }
        s += &self.outlook(i);
        if let Err(why) = g.hostility_check(r, p.owner) {
            s += &format!("<p class='tip'>{why}</p>")
        } else {
            // The nearest armies, with the result each one can expect.
            let seat = self.w.places[i].seat;
            let mut armies: Vec<usize> = (0..self.w.places.len())
                .filter(|&j| g.owns(j) && g.provinces[j].troops > 0)
                .collect();
            armies.sort_by_cached_key(|&j| distance(self.w.places[j].seat, seat) as i64);
            if armies.is_empty() {
                s += "<p class='missing'>You have no army to attack with</p>"
            }
            for j in armies.into_iter().take(3) {
                let army = g.camps[j].army;
                let foot = crate::camp::humans(army) > 0;
                let (class, odds) = match seen.then(|| g.battle(r, i, army).won()) {
                    Some(true) if foot => ("positive", "Win"),
                    Some(true) => ("warning", "Win, not take"),
                    Some(false) => ("negative", "Lose"),
                    None => ("", "?"),
                };
                write!(
                    s,
                    "<button class='row' data-action='with:{j}'>{}<div><b>Attack from {}</b><small>{} troops</small></div><strong class='{class}'>{odds}</strong>{}</button>",
                    icon("swords"),
                    self.w.places[j].city(),
                    count(army),
                    icon("right")
                )
                .unwrap()
            }
        }
        if self.sight.lit(hall) {
            s += "<h3>Buildings</h3>";
            s += &self.estate(i)
        }
        s + "<h3>Win it over</h3>" + &self.politics_panel()
    }
    /// Who lets the player look into a foreign province, or how to see more of it.
    fn outlook(&self, i: usize) -> String {
        use crate::sight::{SHOWS_BUILDINGS, SHOWS_TROOPS, View};
        let g = &self.g;
        let sight = self.sight.view(self.w.depot(i));
        let friends = g.insight(i, g.region);
        let near = sight > friends;
        let tip = match (sight, friends) {
            (View::Troops, _) if near => {
                "Your troops or buildings nearby can see this town.".into()
            }
            (View::Troops, _) if g.reputation(i, g.region) >= SHOWS_TROOPS => {
                "The people here help you. They show you their buildings and troops.".into()
            }
            (View::Troops, _) => return String::new(),
            (View::Buildings, _) => format!(
                "The people here help you. They show you their buildings, and at {SHOWS_TROOPS}% reputation also the troops."
            ),
            (View::Dark, _) => format!(
                "Out of sight. Bring troops or a radar post closer, or send a spy. Above {SHOWS_BUILDINGS}% reputation the people show you their buildings, from {SHOWS_TROOPS}% also the troops."
            ),
        };
        format!("<p class='tip'>{tip}</p>")
    }
    /// The buildings of a foreign province in sight, and what is under way there.
    fn estate(&self, i: usize) -> String {
        use crate::network::Site;
        let g = &self.g;
        let c = &g.camps[i];
        let civic = &g.provinces[i].civic;
        let mut s: String = c
            .plots
            .iter()
            .flatten()
            .map(|b| {
                pair(
                    &format!("{} · Lv {}", b.kind.name(), b.level),
                    barracks::purpose(b.kind, g.scale),
                )
            })
            .collect();
        let stores = g.network.nodes.values();
        for (built, site, effect) in [
            (civic.market, Site::Market, "+18 jobs, +14 wealth"),
            (civic.water, Site::Fountains, "+8 happiness"),
            (
                stores.clone().any(|n| n.province == i && n.warehouse),
                Site::Warehouse,
                "Stores and ships goods",
            ),
        ] {
            if built {
                s += &pair(site.name(), effect)
            }
        }
        if g.has_port(i) {
            s += &pair("Port", "Holds off landings")
        }
        for j in &c.queue {
            s += &pair(
                &j.task.label(c, g.scale),
                format!("{} left", duration(j.left)),
            )
        }
        if s.is_empty() {
            s += "<p class='tip'>No army or public buildings</p>"
        }
        s
    }
}
