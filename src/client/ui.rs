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
const MODES: [(&str, &str); 4] = [
    ("globe", "Political"),
    ("chart", "Economy"),
    ("happy", "Happiness"),
    ("shield", "Army"),
];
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
    pub fn header(&self) {
        let g = &self.g;
        attr("game", "data-mode", &self.layer.to_string());
        let mut s = format!(
            "<button class='realm' data-action='open:regions' title='Change command'><span class='shield'>{}</span><div><small>ItaliaVersalis</small><strong>{}</strong></div>{}</button><nav aria-label='Mode'>",
            crest(g.region),
            REGIONS[g.region],
            icon("chev")
        );
        for (i, (key, label)) in MODES.iter().enumerate() {
            write!(s,"<button data-action='mode:{i}' aria-pressed='{}' title='{label} ({})'>{}<span>{label}</span></button>",i==self.layer,i+1,icon(key)).unwrap()
        }
        write!(s,"</nav><div class='control'><button class='calendar' data-action='open:time'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></button>{}{}{}{}{}",date(g.now),time(g.now),if g.speed==0{"Paused".into()}else{format!("{}×",g.speed)},button("play",if g.speed==0{"play"}else{"pause"},if g.speed==0{"Play (Space)"}else{"Pause (Space)"},"only run"),button("next","fast","Next event (N)","only next"),button("open:log","scroll","History (L)","only history"),button("open:help","keys","Controls (?)","only"),button("open:admin","settings","Admin","only")).unwrap();
        s += "</div>";
        html("bar", &s)
    }
    pub fn tools(&self) {
        let g = &self.g;
        let r = g.region;
        let own: Vec<_> = g
            .provinces
            .iter()
            .enumerate()
            .filter(|(i, _)| g.owns(*i))
            .collect();
        let n = own.len();
        let cash = compact(g.regions[r].gold);
        let stats = match self.layer {
            0 => [
                ("Provinces", format!("{n} / {}", g.provinces.len())),
                ("Influence", number(g.regions[r].power)),
                ("Treasury", cash),
            ],
            1 => [
                ("Treasury", cash),
                ("Midnight", format!("{:+}", g.income(r) + g.route_net(r))),
                (
                    "In transit",
                    g.trade
                        .shipments
                        .iter()
                        .filter(|s| s.visible(r))
                        .count()
                        .to_string(),
                ),
            ],
            2 => [
                (
                    "Average",
                    format!(
                        "{}%",
                        own.iter().map(|(_, p)| p.happiness).sum::<u32>() / n.max(1) as u32
                    ),
                ),
                (
                    "Below 50%",
                    own.iter()
                        .filter(|(_, p)| p.happiness < 50)
                        .count()
                        .to_string(),
                ),
                ("Treasury", cash),
            ],
            _ => [
                (
                    "Troops",
                    compact(own.iter().map(|(_, p)| p.troops as i64).sum()),
                ),
                (
                    "Workers",
                    own.iter()
                        .map(|(i, _)| g.camps[*i].workers)
                        .sum::<u32>()
                        .to_string(),
                ),
                (
                    "Idle",
                    own.iter()
                        .map(|(i, _)| g.camps[*i].idle())
                        .sum::<u32>()
                        .to_string(),
                ),
            ],
        };
        let mut s = String::new();
        for (k, v) in stats {
            write!(s, "<div><small>{k}</small><b>{v}</b></div>").unwrap()
        }
        html("stats", &s);
        let key = ["nation", "economy", "wellbeing", "army"][self.layer];
        s = button(
            &format!("open:{key}"),
            "layers",
            ["Territories", "Accounts", "Wellbeing", "Forces"][self.layer],
            "index",
        );
        s += &button(
            "open:active",
            "clock",
            [
                "Political missions",
                "Shipments and projects",
                "Local services",
                "Army orders",
            ][self.layer],
            "only",
        );
        s += &button("open:find", "search", "Find province", "only");
        s += &button("home", "focus", "Home (H)", "only");
        html("tools", &s);
        let local = self.layer == 3 && self.local;
        attr("stage", "data-local", if local { "true" } else { "false" });
        let mut nav = String::new();
        if self.layer == 3 {
            write!(nav,"<button data-action='view:0' aria-pressed='{}'>Italy</button><button data-action='view:1' aria-pressed='{}' {}>Province</button>",!local,local,if g.owns(self.selected){""}else{"disabled"}).unwrap()
        } else if self.layer == 0 {
            nav += "<span class='key political-key'><small>Hostile</small><i></i><small>Supportive</small></span>";
            nav += &button("open:governments", "branch", "Relations", "directory")
        } else if self.layer == 1 {
            for (j, label) in [(3, "Wealth"), (0, "Food"), (1, "Timber"), (2, "Stone")] {
                write!(
                    nav,
                    "<button data-action='goods:{j}' aria-pressed='{}'>{label}</button>",
                    self.goods.unwrap_or(3) == j
                )
                .unwrap();
            }
        } else {
            nav += "<span class='key'>Happiness <small>0</small><i></i><small>100%</small></span>"
        }
        html("layers", &nav);
        html(
            "zoom",
            &if local {
                String::new()
            } else {
                (if self.layer <= 1 {
                    format!(
                        "<button data-action='tilt' title='Tilt map' aria-pressed='{}'>{}</button>",
                        self.inclined,
                        if self.inclined { "3D" } else { "2D" }
                    )
                } else {
                    String::new()
                }) + &format!(
                    "<button data-action='effects' title='Weather and effects' aria-pressed='{}'>{}</button>",
                    self.effects,
                    icon("cloud")
                ) + &button("out", "minus", "Zoom out (−)", "only")
                    + &button("fit", "map", "Fit Italy (F)", "only")
                    + &button("in", "plus", "Zoom in (+)", "only")
            },
        );
        // One short line on what a click does now. Empty when the map speaks for itself.
        let hint = match self.layer {
            1 if self.tracking.is_some() => "A departure · B arrival",
            1 if self.goods.is_some() => "Daily surplus · deficit in red",
            _ if self.planning() => "Click the map to change target · Esc to cancel",
            3 if self.group.is_some() => {
                if local {
                    "Click a work site · Esc to cancel"
                } else {
                    "Click a town of yours · Esc to cancel"
                }
            }
            3 if count(self.force) > 0 => {
                if local {
                    "Click ground to post troops · Esc to cancel"
                } else {
                    "Click a province to move or attack · Esc to deselect"
                }
            }
            3 if local => "Drag workers to a site",
            3 => "Click an army to select it",
            _ => "",
        };
        html("hint", hint);
        // A selected army previews its road to the province under the pointer.
        let armed = self.layer == 3
            && self.dialog.is_empty()
            && !local
            && self.group.is_none()
            && count(self.force) > 0
            && self.g.owns(self.selected);
        attr(
            "game",
            "data-armed",
            &if armed {
                format!("soldiers:{}", self.selected)
            } else {
                String::new()
            },
        );
    }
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
                    body += &pair("Population", number(p.population as i64));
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
                    format!("{} gold", number(g.rules.income(p) + p.troops as i64 / 500)),
                );
                body += &pair("Garrison upkeep", format!("−{} gold", p.troops / 500));
                body += &pair("Net income", format!("{:+} gold", g.rules.income(p)));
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
                let target = p.target();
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
                    body += "<h3>Garrison</h3>";
                    body += &pair("Defense", number(g.defense_at(i, [0; 3]) as i64));
                    body += &pair("Fortifications", format!("+{}", g.camps[i].fort()));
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
        let mut p = self.g.provinces[self.selected].clone();
        p.taxes = tax;
        format!(
            "<b>{:+} gold / day</b> · {}<br>Local opinion {:+} → {:+}",
            self.g.rules.income(&p),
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
