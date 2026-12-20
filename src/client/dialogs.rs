use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use std::fmt::Write;
fn btn(a: &str, key: &str, name: &str) -> String {
    button(a, key, name, "secondary")
}
fn field(name: &str, title: &str, v: impl std::fmt::Display, min: u32, max: u32) -> String {
    format!(
        r#"<label>{title}<input required type="number" name="{name}" min="{min}" max="{max}" value="{v}"></label>"#
    )
}
fn form(key: &str, fields: String, submit: &str) -> String {
    format!(
        r#"<form><input type="hidden" name="form" value="{key}"><div class="fields">{fields}</div><button class="primary" type="submit">{submit}</button></form>"#
    )
}
fn regions(r: usize) -> String {
    let mut s = String::from("<label>Owner<select name='owner'>");
    for (i, name) in REGIONS.iter().enumerate() {
        write!(
            s,
            "<option value='{i}' {}>{name}</option>",
            if i == r { "selected" } else { "" }
        )
        .unwrap()
    }
    s += "</select></label>";
    s
}
fn item(action: &str, k: &str, title: &str, desc: &str, tail: &str) -> String {
    format!(
        r#"<button type="button" class="row" data-action="{action}">{}<div><b>{title}</b><small>{desc}</small></div><strong>{tail}</strong>{}</button>"#,
        icon(k),
        icon("right")
    )
}
impl App {
    pub fn dialog_view(&self) {
        let g = &self.g;
        let id = self.selected;
        let r = g.region;
        let p = &g.provinces[id];
        let name = &self.w.places[id].name;
        let mut s = String::new();
        let threshold = g.rules.threshold;
        let title = match self.dialog.as_str() {
            "governments" => {
                s += &self.governments();
                "Foreign relations".into()
            }
            "relations" => {
                s += &self.relations();
                "Diplomacy".into()
            }
            "exchange" => {
                s += &self.exchange_ui();
                "Goods exchange".into()
            }
            "routes" => {
                s += &self.manifest();
                s += &self.routes(false);
                if s.is_empty() {
                    s += "<p>No standing contracts. Choose seven deliveries in the exchange to schedule a route.</p>"
                } else {
                    s += &btn(
                        &format!("jump:{}", 1440 - g.now % 1440),
                        "fast",
                        "Advance to midnight",
                    )
                }
                s += &button(
                    &format!("trade:{}", self.goods.unwrap_or(0)),
                    "coins",
                    "New exchange",
                    "primary",
                );
                "Shipments &amp; contracts".into()
            }
            "regions" => {
                s += "<p>Take command of a region in this campaign. The current map, resources and orders carry over.</p><div class='choices'>";
                for (i, label) in REGIONS.iter().enumerate() {
                    let count = g.provinces.iter().filter(|p| p.owner == i).count();
                    write!(s,r#"<button class="{}" data-action="switch:{i}">{}<span>{label}</span><b>{count}</b></button>"#,if i==r{"chosen"}else{""},crest(i)).unwrap()
                }
                s += "</div><p>Numbers show provinces controlled. To start over, use Admin and reset the campaign.</p>";
                "Choose your region".into()
            }
            "admin" => {
                s += &item(
                    "open:time",
                    "clock",
                    "Simulation clock",
                    "Pause, set speed or jump ahead",
                    &time(g.now),
                );
                s += &item(
                    "open:edit",
                    "settings",
                    "Province editor",
                    "Edit ownership, conditions and regional economy",
                    name,
                );
                s += &item(
                    "open:funds",
                    "coins",
                    "Regional reserves",
                    "Edit gold and influence",
                    REGIONS[r],
                );
                s += &item(
                    "open:rules",
                    "shield",
                    "Campaign rules",
                    "Support, defense, travel and daily income",
                    "",
                );
                s += &item(
                    "open:regions",
                    "flag",
                    "Change region",
                    "Play any side in this game",
                    REGIONS[r],
                );
                s += &item(
                    "open:orders",
                    "scroll",
                    "Active orders",
                    "Travel, training and construction",
                    &self.pending().to_string(),
                );
                s += &item(
                    "open:log",
                    "book",
                    "Event log",
                    "Review recent battles, missions and admin edits",
                    "",
                );
                s += &item(
                    "open:help",
                    "book",
                    "Campaign guide",
                    "Map, combat and peaceful expansion",
                    "",
                );
                s += &button("open:confirm", "flag", "Reset campaign", "danger");
                "Admin controls".into()
            }
            "confirm" => {
                write!(s,"<p>Reset the entire campaign and start as {}? All progress, orders and admin edits in this save will be lost.</p>",REGIONS[r]).unwrap();
                s += &button("reset", "flag", "Reset and start again", "danger");
                s += &btn("open:admin", "close", "Cancel");
                "Reset campaign?".into()
            }
            "rules" => {
                let rules = g.rules;
                s += "<p>These settings affect all regions. Travel changes apply to new orders. Defense and support are checked on arrival.</p>";
                let fields = field("threshold", "Support needed %", rules.threshold, 1, 100)
                    + &field("defense", "Defense strength %", rules.defense_pct, 0, 500)
                    + &field("travel", "Travel time %", rules.travel_pct, 0, 1000)
                    + &field("revenue", "Tax revenue %", rules.revenue_pct, 0, 1000)
                    + &field("daily", "Daily influence", rules.influence_daily, 0, 10000);
                s += &form("rules", fields, "Apply rules");
                s += &btn("default-rules", "settings", "Restore default rules");
                "Campaign rules".into()
            }
            "edit" => {
                let mut fields = regions(p.owner);
                fields += &field("men", "Garrison", p.troops, 0, MAX_MEN);
                fields += &field("pop", "Population", p.population, 1, 100_000_000);
                fields += &field("support", "Campaign points", p.influence[r], 0, 100);
                for (key, label, v) in [
                    ("happy", "Happiness %", p.happiness),
                    ("jobs", "Employment %", p.jobs),
                    ("tax", "Tax rate %", p.taxes),
                    ("wealth", "Prosperity %", p.wealth),
                ] {
                    fields += &field(key, label, v, 0, 100)
                }
                write!(fields,"<label class='wide'><input type='checkbox' name='whole'> Apply the last four values across {}</label>",REGIONS[self.w.places[id].region]).unwrap();
                write!(s,"<p>Campaign points add to local support for {}. Changing owner clears past campaigns. Regional edits use geographic borders.</p>",REGIONS[r]).unwrap();
                s += &form("edit", fields, "Apply changes");
                format!("Edit {name}")
            }
            "funds" => {
                let bank = &g.regions[r];
                s += &form(
                    "funds",
                    format!("<input type='hidden' name='region' value='{r}'>")
                        + &field("gold", "Treasury", bank.gold, 0, MAX_FUNDS as u32)
                        + &field("power", "Influence", bank.power, 0, MAX_FUNDS as u32),
                    "Update reserves",
                );
                format!("{} reserves", REGIONS[r])
            }
            "time" => {
                write!(s,"<p>{} at {} · {}× speed. At 1×, six seconds pass per game hour.</p><div class='quick'>",date(g.now),time(g.now),g.speed).unwrap();
                for v in [0, 1, 5, 20, 100] {
                    write!(
                        s,
                        "<button class='{}' data-action='speed:{v}'>{}</button>",
                        if g.speed == v { "chosen" } else { "" },
                        if v == 0 {
                            "Pause".into()
                        } else {
                            format!("{v}×")
                        }
                    )
                    .unwrap()
                }
                s += "</div>";
                s += &form(
                    "rate",
                    field("rate", "Custom speed ×", self.speed, 1, 10000),
                    "Set speed",
                );
                s += "<h3>Advance instantly</h3><div class='quick'><button data-action='jump:60'>+1 hour</button><button data-action='jump:1440'>+1 day</button><button data-action='jump:10080'>+7 days</button></div>";
                s += &form(
                    "jump",
                    field("hours", "Game hours", 12, 1, 8760),
                    "Advance time",
                );
                if g.next_event().is_some() {
                    s += &btn("next", "fast", "Skip to next event")
                }
                "Simulation clock".into()
            }
            "orders" | "active" => {
                let all = self.dialog == "orders";
                if g.next_event().is_none() {
                    s += "<p>No current orders.</p>"
                } else {
                    let mut rows = Vec::new();
                    for (n, c) in g.camps.iter().enumerate() {
                        if !all && (self.layer != 3 || !g.owns(n)) {
                            continue;
                        }
                        for (i, j) in c.queue.iter().enumerate() {
                            let act = if g.owns(n) { "campgo" } else { "go" };
                            let eta = c.eta(i);
                            let mut detail = self.w.places[n].city().to_owned();
                            if matches!(j.task, Task::Train(_))
                                && let Some(to) = c.rally
                            {
                                write!(detail, " · Rally in {}", self.w.places[to].city()).unwrap()
                            }
                            rows.push((
                                eta,
                                item(
                                    &format!("{act}:{n}"),
                                    "clock",
                                    &j.task.label(c),
                                    &detail,
                                    &duration(eta),
                                ),
                            ))
                        }
                    }
                    for o in &g.orders {
                        if !all
                            && (!matches!(self.layer, 0 | 3)
                                || o.kind.armed() != (self.layer == 3)
                                || !(o.region == r || g.owns(o.to)))
                        {
                            continue;
                        }
                        let route = format!(
                            "{} → {} · {}",
                            self.w.places[o.from].city(),
                            self.w.places[o.to].city(),
                            REGIONS[o.region]
                        );
                        let detail = if o.kind.armed() {
                            format!("{route}<br>{}", roster(o.army, g.levels[o.region]))
                        } else {
                            route
                        };
                        rows.push((
                            o.end - g.now,
                            item(
                                &format!("go:{}", o.to),
                                o.kind.icon(),
                                &if o.kind.armed() {
                                    format!("{} · {} troops", o.kind.title(), number(o.men as i64))
                                } else {
                                    o.kind.title().into()
                                },
                                &detail,
                                &duration(o.end - g.now),
                            ),
                        ))
                    }
                    for a in &g.parties {
                        if !all && (self.layer != 3 || a.region != r) {
                            continue;
                        }
                        rows.push((
                            a.end - g.now,
                            item(
                                &format!("go:{}", a.to),
                                "people",
                                &format!("{} workers", a.amount),
                                self.w.places[a.to].city(),
                                &duration(a.end - g.now),
                            ),
                        ))
                    }
                    for (n, p) in g.provinces.iter().enumerate() {
                        for (mode, k, t) in [
                            (1, "Market hall", p.civic.market_end),
                            (2, "Public fountains", p.civic.water_end),
                        ] {
                            if let Some(t) = t
                                && (all || self.layer == mode && g.owns(n))
                            {
                                rows.push((
                                    t - g.now,
                                    item(
                                        &format!("go:{n}"),
                                        "clock",
                                        k,
                                        self.w.places[n].city(),
                                        &duration(t - g.now),
                                    ),
                                ))
                            }
                        }
                    }
                    if all || self.layer == 1 {
                        for cargo in g.trade.shipments.iter().filter(|a| a.visible(g.region)) {
                            let (a, b) = cargo.deal.endpoints();
                            let left = cargo.end - g.now;
                            rows.push((
                                left,
                                item(
                                    &format!("track:{}", cargo.id),
                                    "truck",
                                    &format!("{} {}", cargo.deal.amount, SUPPLIES[cargo.deal.good]),
                                    &format!(
                                        "{} → {}",
                                        self.w.places[a].city(),
                                        self.w.places[b].city()
                                    ),
                                    &duration(left),
                                ),
                            ))
                        }
                        let routes = self.routes(all);
                        if !routes.is_empty() {
                            rows.push((1440 - g.now % 1440, routes))
                        }
                    }
                    rows.sort_by_key(|row| row.0);
                    if let Some((dt, _)) = rows.first() {
                        s += &button(
                            &format!("jump:{dt}"),
                            "fast",
                            "Skip to next event",
                            "primary",
                        )
                    } else {
                        s += "<p>No current orders in this view.</p>"
                    }
                    for (_, row) in rows {
                        s += &row;
                    }
                }
                if all {
                    "Active orders"
                } else {
                    [
                        "Political missions",
                        "Economic projects",
                        "Local services",
                        "Army orders",
                    ][self.layer]
                }
                .into()
            }
            "log" => {
                for e in &g.log {
                    s += &item(
                        &e.place.map_or("open:".into(), |i| format!("go:{i}")),
                        &e.icon,
                        &e.message,
                        &date(e.at),
                        &time(e.at),
                    )
                }
                "Event log".into()
            }
            "transfer" => {
                let to = self.source;
                let room = g.worker_room(to);
                write!(s,"<p>{} workers from <b>{}</b> to <b>{}</b>.</p><p>{} travel · {room} places available. Workers leave their jobs now and arrive at the town hall ready for assignment.</p>",self.qty,self.w.places[id].city(),self.w.places[to].city(),duration(g.rules.travel(Mission::Transfer,&self.w,id,to))).unwrap();
                if room >= self.qty && self.qty > 0 && g.owns(to) {
                    s += &button("relocate", "people", "Send workers", "primary")
                } else {
                    s += "<p>Choose fewer workers or another friendly town.</p>"
                }
                "Move workers".into()
            }
            "send" => {
                let k = self.mission;
                let ids = self.origins();
                if ids.is_empty() {
                    s += "<p>No eligible origin. Armies march by road from another province you control. Civilian missions can reach any province from any territory you control.</p>";
                    s += &btn("open:", "map", "Return to map")
                } else if k.armed() {
                    s += &self.dispatch(ids)
                } else {
                    let origin = self.source;

                    let mut fields = String::from("<label>Origin<select data-change='origin'>");
                    for i in ids {
                        write!(
                            fields,
                            "<option value='{i}' {}>{}</option>",
                            if i == origin { "selected" } else { "" },
                            self.w.places[i].city()
                        )
                        .unwrap()
                    }
                    fields += "</select></label>";
                    let cost = k.cost(0);
                    write!(
                        s,
                        "<p>Destination <b>{name}</b> · Travel time <b>{}</b></p>",
                        duration(g.rules.travel(k, &self.w, origin, id))
                    )
                    .unwrap();
                    {
                        let gain = g.mission_gain(id, r, k);
                        write!(s,"<p>Projected support <b>{}% → {}%</b> · {}% needed. Local conditions are checked again on arrival.</p><p>Base +{} · government opinion modifier {:+}<br>{} opinion of {} on arrival <b>{:+}</b></p><p>Cost <b>{} gold · {} influence</b></p>",p.support(r).min(100),(p.support(r)+gain).min(100),threshold,k.gain(p),gain as i32-k.gain(p) as i32,REGIONS[p.owner],REGIONS[r],k.goodwill(),cost.0,cost.1).unwrap()
                    }
                    s += &form("send", fields, "Send mission");
                    if g.speed == 0 {
                        s += "<p>The clock is paused. Play or fast-forward to resolve this order.</p>"
                    }
                }
                k.title().into()
            }
            "wellbeing" | "nation" | "army" | "economy" | "peace" | "find" => {
                let mode = self.dialog.as_str();
                let all = mode == "find";
                if all {
                    s += "<div class='fields'><label>Find a province<input id='search' type='search' autocomplete='off' placeholder='Name or code'></label></div><p id='noresult' hidden>No provinces match.</p>"
                }
                let peace = mode == "peace";
                let mut ids: Vec<usize> = (0..self.w.places.len())
                    .filter(|&i| all || g.owns(i) != peace)
                    .collect();
                match mode{
 "wellbeing"=>{ids.sort_by_key(|&i|g.provinces[i].happiness);s+="<p>Lowest happiness first. Select a province to review services.</p>"},
 "nation"=>{write!(s,"<p>{} of {} provinces controlled. Unite every province under one government to win.</p>",ids.len(),self.w.places.len()).unwrap()},
 "peace"=>{ids.sort_by_key(|&i|std::cmp::Reverse(g.provinces[i].support(r)));s+="<p>Foreign provinces by support for your rule. Send a peaceful mission and reach the campaign threshold to win a province.</p>"},
 "army"=>{s+="<p>Select a province to manage workers, build defenses, train or march.</p>";s+=&btn("open:active","scroll","View army orders")},
 "economy"=>{s+=&self.accounts();s+="<h3>Province budgets</h3><p>Tax revenue less daily garrison upkeep of 1 gold per 500 troops.</p>";ids.sort_by_key(|&i|g.rules.income(&g.provinces[i]))},
 _=>{ids.sort_by_key(|&i|&self.w.places[i].name);s+=&btn("fit","map","Show all of Italy")}
 }
                if ids.is_empty() {
                    s += "<p>No provinces in this list.</p>"
                }
                for i in ids {
                    let t = &g.provinces[i];
                    let label = match mode {
                        "wellbeing" => format!("{}%", t.happiness),
                        "army" => format!("{} troops", number(t.troops as i64)),
                        "peace" => format!("{}%", t.support(r).min(100)),
                        "nation" => council::score(g.approval(i, r)),
                        "economy" => format!("{:+} gold", g.rules.income(t)),
                        _ => self.w.places[i].code.clone(),
                    };
                    s += &item(
                        &format!("go:{i}"),
                        if g.owns(i) { "shield" } else { "flag" },
                        &self.w.places[i].name,
                        &if mode == "army" {
                            let c = &g.camps[i];
                            let mut info = roster(c.army, g.levels[t.owner]);
                            if info.is_empty() {
                                info = "Empty garrison".into()
                            }
                            write!(info, "<br>{} workers · {} idle", c.workers, c.idle()).unwrap();
                            if !c.queue.is_empty() {
                                write!(info, "<br>{} orders in camp", c.queue.len()).unwrap()
                            }
                            info
                        } else {
                            REGIONS[t.owner].into()
                        },
                        &label,
                    )
                }
                match mode {
                    "wellbeing" => "Happiness",
                    "army" => "Forces",
                    "peace" => "Diplomacy",
                    "economy" => "Economy",
                    "find" => "Province directory",
                    _ => REGIONS[r],
                }
                .into()
            }
            "help" => {
                s += match self.layer {
                    0 => {
                        "<h3>Political</h3><p>Green provinces welcome your rule. Red provinces oppose it. At home the score reflects happiness, employment, wealth and taxes. Abroad it blends the government's opinion with local support for joining you. Support is checked when a mission arrives.</p><p>Relations shows each government's opinion of you. Friends of your target condemn an attack at dispatch. State visits, aid and trade can mend ties. At +30 on both sides you can sign a trade pact. Negative opinion breaks the pact. At −50 either way, trade closes.</p><p>Each province splits into local areas joined by roads. Your troops and cargo may cross another government's areas only with its passage. It weighs its opinion of you, a pact and how many areas you ask for. A grant lasts seven days, a refusal waits a day, and hostility or a revocation closes the roads.</p>"
                    }
                    1 => {
                        "<h3>Economy</h3><p>Choose Food, Timber or Stone to map daily production less demand. Workers in Army supply the same stores. A shortage at midnight costs 3 happiness, 2 employment or 2 wealth respectively.</p><p>Choose Dispatch to arrange imports, exports or internal transfers. Cargo leaves immediately and reserves space in the receiving warehouse. Foreign buyers pay at dispatch. Sellers collect on arrival. Use Fleet to track a truck or its armored payment. Press Play to move, or skip to arrival. Cargo follows roads between local areas and ferry links. Your own areas and your partner's are always open. Areas of any other government need its passage. Best offer finds the best foreign price including freight and duty. A market hall cuts freight. Pacts eliminate duty and pay both parties 12 gold daily. Contracts lock today's price for seven shipments and end if either side cannot deliver.</p><p>Budget sets local taxes. Accounts shows regional totals. Taxes below 20% raise employment, above 55% they reduce it.</p>"
                    }
                    2 => {
                        "<h3>Happiness</h3><p>Happiness moves one point toward its target at midnight. Food relief helps today. Fountains raise the target permanently.</p>"
                    }
                    _ => {
                        "<h3>Army</h3><p>Drag a soldier to any highlighted province to march. The best road through local areas appears while you drag. Or choose exact numbers and click a destination. Review the forecast and dispatch.</p><p>Troops cross your own areas freely. An attack may enter its target. Every other government's areas are impassable until it grants passage. Ask from the march dialog or the province panel.</p><p>Open Province for buildings and workers. Drag a worker group to a site, or choose a group, adjust its size and assign it. Switch to Italy to send it to a friendly town. Drag a box around soldier types, then click open ground to position them.</p>"
                    }
                };
                s += "<p>1–4 change modes. Escape clears a selection. Space toggles time. Home centers the capital. Drag to pan and scroll to zoom. Click the date to change speed. The game saves automatically.</p><p>Fictional modern Italian campaign starting in 2026. Italian boundaries © ISTAT via geojson-italy, CC BY 4.0, adapted for play. Surrounding land from Natural Earth.</p>";
                "Campaign guide".into()
            }
            _ => {
                html("overlay", "");
                self.route_view();
                return;
            }
        };
        html(
            "overlay",
            &format!(
                r#"<section class="frame dialog{}" role="dialog" aria-modal="true" aria-label="{title}"><div class="title"><h2>{title}</h2>{}</div><div class="content" data-scroll id="dialog-{}">{s}</div></section>"#,
                // Route planners leave the map visible beside the dialog.
                if self.planned().is_some() {
                    " planner"
                } else {
                    ""
                },
                button("open:", "close", "Close", "only"),
                self.dialog
            ),
        );
        self.route_view()
    }
}
