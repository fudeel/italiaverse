use super::{
    art::{crest, icon},
    *,
};
use std::fmt::Write;
pub fn button(action: &str, symbol: &str, label: &str, class: &str) -> String {
    // An order for the game is JSON.
    let action = action.replace('"', "&quot;");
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
        crate::language::decimal(v as f64 / 1e6, 2) + "M"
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
        if self.yard {
            return html("panel", &self.yard_panel());
        }
        if let Some(a) = self.node {
            return html("panel", &self.junction_panel(a));
        }
        if self.layer == 1 && self.economy_tab == 1 && self.tracking.is_none() {
            return html("panel", &self.market_panel());
        }
        let building = map::settlement(place);
        let mut s = if let Some((id, _)) = self.tracking {
            let id = id + 1;
            format!(
                "<div class='scene fleet-scene'><div>{}<div><small>{} · {}</small><h1>{}</h1></div>{}</div></div>",
                crest(r),
                REGIONS[r],
                t!("ui.logistics"),
                t!("logistics.shipment", format_args!("{:03}", id)),
                button("deselect", "close", t!("ui.close_tracking"), "only")
            )
        } else {
            format!(
                "<div class='scene'>{}<div>{}<div><small>{} · {}</small><h1>{}</h1></div>{}</div></div>",
                barracks::model(building),
                crest(p.owner),
                REGIONS[p.owner],
                match (own, g.is_capital(i)) {
                    (true, true) => t!("ui.capital"),
                    (true, false) => t!("market.province"),
                    (false, true) => t!("ui.foreign_capital"),
                    (false, false) => t!("ui.foreign_province"),
                },
                place.city(),
                button(
                    &format!("go:{i}"),
                    "focus",
                    t!("ui.center_province"),
                    "only"
                )
            )
        };
        if self.layer == 1 {
            s += &format!(
                "<nav class='economy_tab' aria-label='{}'>",
                t!("word.economy")
            );
            for (j, key) in [
                (0, t!("word.goods")),
                (2, t!("ui.budget")),
                (LABOR, t!("word.workers")),
            ]
            .into_iter()
            .filter(|&(j, _)| own || j != LABOR)
            {
                write!(
                    s,
                    "<button data-action='economy_tab:{j}' aria-pressed='{}'>{key}</button>",
                    self.economy_tab == j
                )
                .unwrap();
            }
            s += "</nav>"
        }
        let mut body = String::new();
        // Everything on its way here that the player can look at or stop.
        for o in g.orders.iter().filter(|o| {
            self.layer == hud::view_of(o.kind)
                && (o.to == i || o.from == i && o.region == r)
                && (o.region == r || own)
        }) {
            body += &link(
                &format!("column:{}", o.id),
                o.kind.icon(),
                &if o.kind.armed() {
                    format!(
                        "{} · {}",
                        o.kind.title(),
                        t!("barracks.troops", number(o.men as i64))
                    )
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
            .filter(|s| s.province == i && self.layer == TROOPS)
        {
            let (title, detail) = self.siege_text(siege);
            body += &link(
                &format!("siege:{i}"),
                if siege.fighting { "swords" } else { "flag" },
                &title,
                &detail,
                &if siege.waiting() {
                    t!("treaties.waiting").into()
                } else {
                    duration(siege.until - g.now)
                },
            )
        }
        let offline = match self.layer {
            1 => Some(t!("ui.production_offline")),
            3 | TROOPS => Some(t!("ui.fortifications_offline")),
            _ => None,
        };
        if let Some(offline) = offline.filter(|_| g.camps[i].disrupted_until > g.now) {
            write!(
                body,
                "<p class='missing'>{offline} · {}</p>",
                t!("ui.repairs", duration(g.camps[i].disrupted_until - g.now))
            )
            .unwrap()
        }
        match self.layer {
            0 => body += &self.politics_panel(),
            1 if self.tracking.is_some() => body += &self.fleet_panel(),
            1 if self.economy_tab != 1 && !self.reads(i) => {
                body += &self.spy_lock();
                body += &self.trade_ties(p.owner)
            }
            1 if self.economy_tab == 0 => body += &self.goods_panel(),
            1 if self.economy_tab == LABOR && own => body += &self.labor(),
            1 => {
                for (k, v) in [
                    (t!("word.taxes"), g.province_taxes(i)),
                    (t!("ui.upkeep"), -g.province_upkeep(i)),
                    (t!("works.every_day"), g.province_income(i)),
                ] {
                    body += &pair(k, t!("treaty.gold", format_args!("{:+}", v)))
                }
                body += &gauge(t!("word.jobs"), p.jobs);
                body += &gauge(t!("word.wealth"), p.wealth);
                if own {
                    body += &pair(t!("happiness.tax_rate"), format!("{}%", p.taxes))
                }
            }
            4 => body += &self.skies(i),
            2 => body += &self.happiness_panel(),
            _ if own => {
                s += &self.army_tabs();
                body += &self.army_ui()
            }
            TROOPS => body += &self.rival_panel(),
            _ => body += &self.foreign_town(),
        }
        write!(
            s,
            "<section class='details' data-scroll id='detail-{}-{i}-{}-{}'>{body}</section>",
            self.layer,
            if matches!(self.layer, 3 | TROOPS) {
                self.tab
            } else {
                self.economy_tab
            },
            self.tracking.map_or(0, |t| t.0 + 1)
        )
        .unwrap();
        html("panel", &s);
    }
    /// A foreign town in the Region view: what stands there.
    fn foreign_town(&self) -> String {
        let i = self.selected;
        if !self.sight.lit(self.w.depot(i)) {
            return format!("<p class='tip'>{}</p>", t!("ui.buildings_out_sight"));
        }
        format!("<h3>{}</h3>", t!("barracks.buildings")) + &self.estate(i)
    }
    /// A foreign town among the troops: what defends it and who can take it.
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
                "<div class='line'><b>{}</b><span>{}</span></div>",
                t!("barracks.troops", number(p.troops as i64)),
                t!(
                    "barracks.defense",
                    number(g.defense_at(i, Army::default()) as i64)
                )
            )
            .unwrap();
            if p.troops > 0 {
                s += &self.roll(g.camps[i].army, p.owner)
            }
        } else {
            s += &format!(
                "<div class='line'><b>{}</b></div>",
                t!("ui.unknown_defenders")
            )
        }
        s += &self.outlook_note(i);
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
                s += &format!("<p class='missing'>{}</p>", t!("ui.you_have_no_army"))
            }
            let after = g.facing(r, &[p.owner]);
            for j in armies.into_iter().take(3) {
                let army = g.camps[j].army;
                let foot = crate::camp::humans(army) > 0;
                let (class, odds) = match seen.then(|| after.battle(r, i, army).won()) {
                    Some(true) if foot => ("positive", t!("ui.win")),
                    Some(true) => ("warning", t!("ui.win_not_take")),
                    Some(false) => ("negative", t!("ui.lose")),
                    None => ("", "?"),
                };
                write!(
                    s,
                    "<button class='row' data-action='with:{j}'>{}<div><b>{}</b><small>{}</small></div><strong class='{class}'>{odds}</strong>{}</button>",
                    icon("swords"),
                    t!("ui.attack_from", self.w.places[j].city()),
                    t!("barracks.troops", count(army)),
                    icon("right")
                )
                .unwrap()
            }
        }
        if self.sight.lit(hall) {
            s += &format!("<h3>{}</h3>", t!("barracks.buildings"));
            s += &self.estate(i)
        }
        s
    }
    /// Who lets the player look into a foreign province, or how to see more of it.
    fn outlook_note(&self, i: usize) -> String {
        use crate::sight::{SHOWS_TROOPS, View};
        let g = &self.g;
        let sight = self.sight.view(self.w.depot(i));
        let friends = g.insight(i, g.region);
        let near = sight > friends;
        let tip = match (sight, friends) {
            (View::Troops, _) if near => t!("ui.troops_or_buildings_nearby"),
            (View::Troops, _) if g.reputation(i, g.region) >= SHOWS_TROOPS => {
                t!("ui.people_here_help_you")
            }
            (View::Troops, _) => return String::new(),
            (View::Buildings, _) => t!("ui.people_here_help_you_2"),
            (View::Dark, _) => t!("ui.out_sight_bring_troops"),
        };
        format!("<p class='tip'>{tip}</p>")
    }
    /// The buildings of a foreign province in sight, and what is under way there.
    pub(super) fn estate(&self, i: usize) -> String {
        use crate::network::Site;
        let g = &self.g;
        let c = &g.camps[i];
        let civic = &g.provinces[i].civic;
        let peaceful = self.layer != TROOPS;
        let mut s: String = c
            .plots
            .iter()
            .flatten()
            .map(|b| {
                pair(
                    &format!("{} · {}", b.kind.name(), t!("camp.grade", b.level)),
                    barracks::purpose(b.kind, g.scale),
                )
            })
            .collect();
        let stores = g.network.nodes.values();
        for (built, site, effect) in [
            (civic.market, Site::Market, happiness::market()),
            (
                civic.water,
                Site::Fountains,
                t!("happiness.one_happiness", "+8"),
            ),
            (
                stores.clone().any(|n| n.province == i && n.warehouse),
                Site::Warehouse,
                t!("ui.stores_goods_runs_trucks").into(),
            ),
        ] {
            if built && peaceful {
                s += &pair(site.name(), &effect)
            }
        }
        if g.has_port(i) {
            let ready = !peaceful && g.raze_plan(&self.w, i).is_ok();
            write!(
                s,
                "<button class='row' data-action='building:port:{i}'>{}<div><b>{}</b><small>{}</small></div><strong>{}</strong>{}</button>",
                icon("anchor"),
                t!("works.port"),
                t!("ui.holds_off_landings"),
                if ready { t!("ui.tear_down") } else { "" },
                icon("right")
            )
            .unwrap()
        }
        for j in &c.queue {
            if peaceful && !j.task.construction() {
                continue;
            }
            s += &pair(&j.task.label(c, g.scale), t!("time.left", duration(j.left)))
        }
        if s.is_empty() {
            s += &format!("<p class='tip'>{}</p>", t!("ui.no_army_or_public"))
        }
        s
    }
}
