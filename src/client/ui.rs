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
fn pair(label: &str, v: impl std::fmt::Display) -> String {
    format!("<div class='datum'><span>{label}</span><b>{v}</b></div>")
}
fn link(cmd: &str, k: &str, title: &str, detail: &str, tail: &str) -> String {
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
        let building = if self.layer == 1 {
            "warehouse"
        } else if place.capital() {
            "rome"
        } else {
            "town"
        };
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
                if own {
                    "Your province"
                } else {
                    "Foreign province"
                },
                place.city(),
                button(&format!("go:{i}"), "focus", "Center on province", "only")
            )
        };
        if self.layer == 1 {
            let count = g.trade.shipments.iter().filter(|s| s.visible(r)).count();
            s += "<nav class='ledger' aria-label='Economy'>";
            for (j, key) in ["Goods", "Fleet", "Budget"].iter().enumerate() {
                write!(
                    s,
                    "<button data-action='ledger:{j}' aria-pressed='{}'>{key}{}</button>",
                    self.ledger == j,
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
        for o in g
            .orders
            .iter()
            .filter(|o| o.to == i || o.from == i)
            .filter(|o| matches!(self.layer, 0 | 3) && o.kind.armed() == (self.layer == 3))
        {
            body += &link(
                "open:active",
                o.kind.icon(),
                o.kind.title(),
                &format!(
                    "{} → {}",
                    self.w.places[o.from].city(),
                    self.w.places[o.to].city()
                ),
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
                "open:active",
                if siege.fighting { "swords" } else { "flag" },
                &title,
                &detail,
                &duration(siege.until - g.now),
            );
            body += &gauge(
                if siege.fighting {
                    "Battle"
                } else {
                    "Occupation"
                },
                (siege.progress(g.now) * 100.) as u32,
            )
        }
        match self.layer {
            0 => {
                body += &self.opinion_card();
                if own {
                    body += &pair("Geographic region", REGIONS[place.region]);
                    body += &pair(
                        "Population",
                        if g.scale == Scale::Units {
                            format!("{} / {MAX_POPULATION}", p.population)
                        } else {
                            number(p.population as i64)
                        },
                    );
                    body += "<h3>Neighbors</h3>";
                    let mut ids = place.neighbors.clone();
                    ids.sort_by_key(|&j| (g.owns(j), -g.approval(j, r)));
                    for j in ids {
                        let q = &g.provinces[j];
                        body += &link(
                            &format!("go:{j}"),
                            if g.owns(j) { "flag" } else { "branch" },
                            self.w.places[j].city(),
                            REGIONS[q.owner],
                            &council::score(g.approval(j, r)),
                        )
                    }
                    body += &self.area_rights(i);
                } else {
                    body += "<h3>Win peacefully</h3>";
                    body += &gauge("Support", p.support(r).min(100));
                    write!(
                        body,
                        "<p class='tip'>{}% when a mission arrives wins it</p>",
                        g.rules.threshold
                    )
                    .unwrap();
                    for (key, k) in [
                        ("talk", Mission::Diplomacy),
                        ("ad", Mission::Propaganda),
                        ("aid", Mission::Aid),
                    ] {
                        let (a, b) = k.cost(0);
                        body += &link(
                            &format!("order:{key}"),
                            k.icon(),
                            k.title(),
                            &format!("{a} gold · {b} influence"),
                            &format!("+{} pts", g.mission_gain(i, r, k)),
                        )
                    }
                    body += &button("trade:0", "coins", "Exchange goods", "secondary");
                    body += &self.fallout(p.owner);
                    body += &self.area_rights(i);
                }
            }
            1 if self.ledger == 0 => body += &self.inventory(),
            1 if self.ledger == 1 => body += &self.fleet_panel(),
            1 => {
                body += "<h3>Daily accounts</h3>";
                body += &pair(
                    "Tax revenue",
                    format!("{} gold", number(g.province_taxes(i))),
                );
                body += &pair(
                    "Garrison upkeep",
                    format!(
                        "−{} gold · pay {}%",
                        g.province_upkeep(i),
                        g.treasury.maintenance[p.owner]
                    ),
                );
                body += &pair("Net income", format!("{:+} gold", g.province_income(i)));
                body += &gauge("Employment", p.jobs);
                body += &gauge("Wealth", p.wealth);
                if own {
                    let tax = self.tax_draft.unwrap_or(p.taxes);
                    write!(body,"<form class='taxform'><input type='hidden' name='form' value='tax'><label>Tax rate <output id='taxvalue'>{}%</output></label><input aria-label='Tax rate' data-live='taxpreview' type='range' min='0' max='100' value='{}' name='tax'><div id='taxpreview'>{}</div><button class='secondary'>Apply tax rate</button></form>",tax,tax,self.tax_preview(tax)).unwrap();
                    body += "<h3>Development</h3>";
                    body += &link(
                        "invest",
                        "jobs",
                        "Fund local jobs",
                        "+12 jobs · +8 wealth · +5 happiness",
                        "200 gold",
                    );
                    body += &self.civic(
                        Project::Market,
                        "12h · +18 jobs, +14 wealth and lower freight",
                    )
                } else {
                    body += &pair("Tax rate", format!("{}%", p.taxes));
                }
            }
            2 => {
                let target = g.target(i);
                write!(body,"<div class='mood' style='--pct:{}%'><strong>{}%</strong><div><b>{}</b><small>Long-term target · {target}%</small></div></div>",p.happiness,p.happiness,if target>p.happiness{"Rising · +1 base"}else if target<p.happiness{"Falling · -1 base"}else{"Stable"}).unwrap();
                if g.forecast_stock(i, 0) < 0 {
                    body +=
                        "<p class='shortage'>Food shortage expected at midnight · −3 happiness</p>";
                    body += &button("trade:0", "coins", "Arrange food deliveries", "secondary");
                }
                body += "<h3>What shapes the target</h3>";
                for (k, v) in [
                    ("Base quality of life", 30),
                    ("Employment", (p.jobs / 2) as i32),
                    ("Wealth", (p.wealth / 3) as i32),
                    ("Tax burden", -(p.taxes as i32)),
                    ("Public fountains", if p.civic.water { 8 } else { 0 }),
                    ("Welfare policy", g.mods(p.owner).happiness as i32),
                ] {
                    body += &pair(k, format!("{v:+}"))
                }
                if own {
                    body += "<h3>Local services</h3>";
                    body += &self.civic(Project::Relief, "+8 happiness now · once per day");
                    body += &self.civic(Project::Water, "8h · permanent +8 to target");
                    body += &button("open:wellbeing", "heart", "Lowest happiness", "secondary")
                }
            }
            _ => {
                if own {
                    s += &self.army_tabs();
                    body += &self.army_ui()
                } else {
                    body += &self.war_line(p.owner);
                    body += "<h3>Garrison</h3>";
                    body += &pair("Defense", number(g.defense_at(i, [0; 3]) as i64));
                    body += &pair("Fortifications", format!("+{}", g.camps[i].fort(g.scale)));
                    body += &format!("<p>{}</p>", roster(g.camps[i].army, g.levels[p.owner]));
                    // The player picks the army that attacks, nearest first.
                    let seat = self.w.places[i].seat;
                    let mut armies: Vec<usize> = (0..self.w.places.len())
                        .filter(|&j| g.owns(j) && g.provinces[j].troops > 0)
                        .collect();
                    armies.sort_by_cached_key(|&j| distance(self.w.places[j].seat, seat) as i64);
                    if armies.is_empty() {
                        body += "<p class='missing'>You have no army to attack with</p>"
                    } else {
                        body += "<h3>Attack with</h3>";
                        for j in armies.into_iter().take(4) {
                            body += &link(
                                &format!("with:{j}"),
                                "swords",
                                self.w.places[j].city(),
                                &roster(g.camps[j].army, g.levels[r]),
                                "",
                            )
                        }
                        body += "<p class='tip'>Or click any army of yours, then this province</p>"
                    }
                    body += &button("open:army", "shield", "All your armies", "secondary")
                }
            }
        }
        write!(
            s,
            "<section class='details' data-scroll id='detail-{}-{i}-{}-{}'>{body}</section>",
            self.layer,
            if self.layer == 3 {
                self.tab
            } else {
                self.ledger
            },
            self.tracking.map_or(0, |t| t.0 + 1)
        )
        .unwrap();
        html("panel", &s);
        self.field()
    }
    pub fn tax_preview(&self, tax: u32) -> String {
        let i = self.selected;
        format!(
            "<b>{:+} gold / day</b> · {}<br>Local opinion {:+} → {:+}",
            self.g.taxes_at(i, tax) - self.g.province_upkeep(i),
            if tax > 55 {
                "−1 job point daily"
            } else if tax < 20 {
                "+1 job point daily"
            } else {
                "Stable employment"
            },
            self.g.approval(self.selected, self.g.region),
            (self.g.sentiment(self.selected, self.g.region).1
                + self.g.provinces[self.selected].taxes as i16
                - tax as i16)
                .clamp(-100, 100)
        )
    }
    fn civic(&self, k: Project, desc: &str) -> String {
        let g = &self.g;
        let p = &g.provinces[self.selected];
        let c = &p.civic;
        let (cmd, done, end) = match k {
            Project::Market => ("market", c.market, c.market_end),
            Project::Water => ("water", c.water, c.water_end),
            Project::Relief => (
                "relief",
                c.relief_day == Some(g.now / 1440) || p.happiness == 100,
                None,
            ),
        };
        if let Some(t) = end {
            return link(
                &format!("jump:{}", t - g.now),
                "clock",
                k.name(),
                "Skip to completion",
                &duration(t - g.now),
            );
        }
        if done {
            return pair(
                k.name(),
                if k == Project::Relief {
                    "Covered today"
                } else {
                    "Complete"
                },
            );
        }
        link(
            cmd,
            if k == Project::Market {
                "bank"
            } else {
                "heart"
            },
            k.name(),
            desc,
            &format!("{} gold", k.price()),
        )
    }
}
