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
fn regions(r: usize, label: &str) -> String {
    let mut s = format!("<label>{label}<select name='owner'>");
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
        let admin = matches!(
            self.dialog.as_str(),
            "admin" | "confirm" | "rules" | "edit" | "funds" | "objectives"
        );
        let title = match self.dialog.as_str() {
            _ if self.portal
                && ((admin && self.dialog != "objectives") || self.dialog == "regions") =>
            {
                s += "<a class='secondary' href='/game'>Back to campaigns</a>";
                "Campaign menu".into()
            }
            _ if admin && !self.host() => {
                s += "<p>Only the player at the host machine edits the world and the rules.</p>";
                "Admin controls".into()
            }
            "governments" | "diplomacy" => {
                s += &self.diplomacy_screen();
                "Diplomacy".into()
            }
            "relations" => {
                s += &self.relations();
                if self.peer == r || !g.active_region(self.peer) {
                    "Diplomacy".into()
                } else {
                    REGIONS[self.peer].into()
                }
            }
            "proposals" => {
                s += &self.proposals_view();
                "Proposals".into()
            }
            "messages" => {
                s += &self.messages_view();
                messages::TITLE.into()
            }
            "deal" => {
                s += &self.deal_view();
                format!("Deal with {}", REGIONS[self.draft.to])
            }
            "war" => {
                s += &self.war_view();
                format!("War on {}", REGIONS[self.peer])
            }
            "government" => {
                s += &self.government_view();
                "Government".into()
            }
            "espionage" => {
                s += &self.espionage_screen();
                format!("Espionage · {}", self.w.places[self.selected].city())
            }
            "research" => {
                s += &self.research_screen();
                "Research".into()
            }
            "coalitions" => {
                s += &self.coalition_screen(true);
                "Coalitions".into()
            }
            "cooperation" => {
                s += &self.cooperation_screen();
                "Warehouse cooperation".into()
            }
            "rankings" => {
                s += &btn("open:victory", "trophy", "Victory paths (V)");
                s += &self.rankings_view();
                "World rankings".into()
            }
            "victory" | "result" => {
                s += &self.victory_view();
                match &g.victory.result {
                    Some(_) if g.victory.free_play => "Campaign result · Free play",
                    Some(result) if result.won(r) => "Victory",
                    Some(_) => "Campaign over",
                    None => "Victory paths",
                }
                .into()
            }
            "objectives" => {
                if g.can_choose_victory() {
                    let mut options = String::from(
                        "<label>Campaign objective<select name='path'><option value='0'>All nine paths</option>",
                    );
                    for (i, path) in crate::victory::PATHS.iter().enumerate() {
                        write!(
                            options,
                            "<option value='{}' {}>{}</option>",
                            i + 1,
                            if g.victory.focus == Some(*path) {
                                "selected"
                            } else {
                                ""
                            },
                            path.title()
                        )
                        .unwrap();
                    }
                    options += "</select></label>";
                    s += "<p>Choose for all players before starting the clock. With one objective, only that path and full unification can win. The deadline applies only when World score is active.</p>";
                    s += &form("objectives", options, "Apply victory rules");
                } else {
                    s += "<p>Victory rules are locked once the campaign starts.</p>";
                }
                s += &btn("open:victory", "trophy", "View paths");
                "Victory rules".into()
            }
            "exchange" => {
                s += &self.exchange_ui();
                "Goods exchange".into()
            }
            "routes" => {
                s += &self.manifest(false);
                s += &self.routes(false, false);
                if s.is_empty() {
                    s += "<p class='tip'>No contracts yet · choose every day when you trade</p>"
                } else if self.host() {
                    s += &btn(
                        &format!("jump:{}", 1440 - g.now % 1440),
                        "fast",
                        "Advance to midnight",
                    )
                }
                s += &button(
                    &format!("trade:{}", self.market_good),
                    "coins",
                    "New trade",
                    "primary",
                );
                "Shipments &amp; contracts".into()
            }
            "regions" => {
                s += "<div class='choices seats'>";
                for (i, label) in REGIONS.iter().enumerate() {
                    let count = g.provinces.iter().filter(|p| p.owner == i).count();
                    let seat = g.player(i);
                    let taken = i == r || seat.is_some();
                    write!(s,r#"<button class="{}" data-action="switch:{i}" {}>{}<span>{label}<small>{}</small></span><b>{count}</b></button>"#,if i==r{"chosen"}else{""},if taken||count==0{"disabled"}else{""},crest(i),seat.map_or("AI".into(),|p|p.name.clone())).unwrap()
                }
                s += "</div><p class='tip'>Switching releases your current region. Claimed regions stay reserved while players are offline.</p>";
                "Choose your region".into()
            }
            "admin" => {
                s += "<a class='secondary manage-link' href='/admin/manage'>Manage accounts and campaigns</a>";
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
                    "Reputation, defense, travel and daily income",
                    "",
                );
                if g.can_choose_victory() {
                    s += &item(
                        "open:objectives",
                        "trophy",
                        "Victory rules",
                        "All paths or one objective",
                        "",
                    );
                }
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
                    "Under way",
                    "Travel, training and construction",
                    &self.under_way().len().to_string(),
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
                s += "<p class='shortage'>This replaces the current save and clears all player selections.</p>";
                s += &form(
                    "reset",
                    regions(r, "Starting region"),
                    "Reset and start again",
                );
                s += &btn("open:admin", "close", "Cancel");
                "Reset campaign?".into()
            }
            "rules" => {
                let rules = g.rules;
                s += "<p class='tip'>All regions · travel applies to new orders</p>";
                let fields = field("threshold", "Reputation to join %", rules.threshold, 1, 100)
                    + &field("defense", "Defense strength %", rules.defense_pct, 0, 500)
                    + &field("travel", "Travel time %", rules.travel_pct, 0, 1000)
                    + &field("revenue", "Tax revenue %", rules.revenue_pct, 0, 1000)
                    + &field("daily", "Daily influence", rules.influence_daily, 0, 10000);
                s += &form("rules", fields, "Apply rules");
                s += &btn("default-rules", "settings", "Restore default rules");
                "Campaign rules".into()
            }
            "edit" => {
                let mut fields = regions(p.owner, "Owner");
                fields += &field("men", "Garrison", p.troops, 0, MAX_MEN);
                fields += &field(
                    "pop",
                    "Population",
                    p.population,
                    1,
                    g.scale.population_limit(),
                );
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
                write!(
                    s,
                    "<p class='tip'>Campaign points add to the reputation of {}</p>",
                    REGIONS[r]
                )
                .unwrap();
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
            "time" if !self.host() => {
                write!(
                    s,
                    "<p>{} {} · {}</p><p class='tip'>The campaign host runs the shared clock. Everyone sees the same time.</p>",
                    date(g.now),
                    time(g.now),
                    if g.speed == 0 {
                        "Paused".into()
                    } else {
                        format!("Running at {}×", g.speed)
                    }
                )
                .unwrap();
                "Simulation clock".into()
            }
            "time" => {
                write!(
                    s,
                    "<p class='tip'>{} {} · 1× = 6 s per game hour</p><div class='quick'>",
                    date(g.now),
                    time(g.now)
                )
                .unwrap();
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
            "orders" => {
                let rows = self.under_way();
                if rows.is_empty() {
                    s +=
                        "<p class='tip'>Nothing under way. Train troops, build or send an army.</p>"
                }
                for (_, row) in rows {
                    s += &row
                }
                s += &self.routes(false, false);
                "Under way".into()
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
            "wellbeing" | "nation" | "economy" | "peace" | "find" => {
                let mode = self.dialog.as_str();
                let all = mode == "find";
                if all {
                    s += "<div class='fields'><label>Find a province<input id='search' type='search' autocomplete='off' placeholder='Name or code'></label></div><p id='noresult' hidden>No provinces match.</p>"
                }
                let peace = mode == "peace";
                let mut ids: Vec<usize> = (0..self.w.places.len())
                    .filter(|&i| all || g.owns(i) != peace)
                    .collect();
                match mode {
                    "wellbeing" => {
                        ids.sort_by_key(|&i| g.provinces[i].happiness);
                        s += "<p class='tip'>Lowest first</p>"
                    }
                    "nation" => write!(
                        s,
                        "<p class='tip'>{} of {} provinces · hold all for unification</p><button class='secondary' data-action='open:victory'>All victory paths (V)</button>",
                        ids.len(),
                        self.w.places.len()
                    )
                    .unwrap(),
                    "peace" => {
                        ids.sort_by_key(|&i| std::cmp::Reverse(g.reputation(i, r)));
                        write!(
                            s,
                            "<p class='tip'>Highest reputation first · at {threshold}% they join you</p>"
                        )
                        .unwrap()
                    }
                    "economy" => {
                        s += &self.accounts();
                        s += "<h3>Daily net · taxes − upkeep</h3>";
                        ids.sort_by_key(|&i| g.province_income(i))
                    }
                    _ => {
                        ids.sort_by_key(|&i| &self.w.places[i].name);
                        s += &btn("fit", "map", "Show all of Italy")
                    }
                }
                if ids.is_empty() {
                    s += "<p>No provinces in this list.</p>"
                }
                for i in ids {
                    let t = &g.provinces[i];
                    let label = match mode {
                        "wellbeing" => format!("{}%", t.happiness),
                        "peace" => format!("{}%", g.reputation(i, r)),
                        "nation" => council::score(g.approval(i, r)),
                        "economy" => format!("{:+} gold", g.province_income(i)),
                        _ => self.w.places[i].code.clone(),
                    };
                    s += &item(
                        &format!("go:{i}"),
                        if g.owns(i) { "shield" } else { "flag" },
                        &self.w.places[i].name,
                        REGIONS[t.owner],
                        &label,
                    )
                }
                match mode {
                    "wellbeing" => "Unhappiest provinces",
                    "peace" => "Who likes you most",
                    "economy" => "Economy",
                    "find" => "Province directory",
                    _ => REGIONS[r],
                }
                .into()
            }
            "help" => {
                if self.portal {
                    s += "<p>Time runs from creation, even offline. One game minute lasts one real second.</p>";
                }
                s += "<div class='keys'>";
                for (k, what) in [
                    ("Space", "Play or pause"),
                    ("N", "Skip to the next event"),
                    ("Click", "Select troops, then where they go"),
                    ("Right click", "Send the selected troops"),
                    ("Hold", "More orders on touch screens"),
                    ("S", "Stop the selected troops"),
                    ("Enter", "Confirm an attack"),
                    ("Esc", "Cancel or deselect"),
                    ("A", "Select all troops here"),
                    ("1–4", "Region, political, economy, happiness"),
                    ("H", "Your capital"),
                    ("F", "Fit Italy"),
                    ("Scroll", "Zoom"),
                    ("Shift + drag", "Turn and tilt the map"),
                    ("Q E R", "Turn the map, face north"),
                    ("G D B", "Government, diplomacy, research"),
                    ("C", "Messages to other players"),
                    ("M V W", "Trade, victory, rankings"),
                    ("L", "History"),
                ] {
                    if self.portal && matches!(k, "Space" | "N") {
                        continue;
                    }
                    write!(s, "<div><kbd>{k}</kbd><span>{what}</span></div>").unwrap()
                }
                s += "</div><h3>How to win</h3><p>Grow your towns, train an army and take the provinces around you. Watch happiness, because unhappy towns pay less and can leave you. Open Victory to choose a goal.</p>";
                s += "<p class='tip'>Saves automatically. Boundaries © ISTAT via geojson-italy, CC BY 4.0. Land from Natural Earth.</p>";
                "Help".into()
            }
            _ => {
                html("overlay", "");
                self.route_view();
                return;
            }
        };
        self.show_dialog(title, s)
    }
    /// Everything on its way that concerns the player, soonest first. Troops and sieges open
    /// their card on the map, where they can be stopped.
    pub fn under_way(&self) -> Vec<(i64, String)> {
        let g = &self.g;
        let r = g.region;
        let city = |i: usize| self.w.places[i].city();
        let mut rows = Vec::new();
        let mut add = |action: String, k: &str, title: &str, detail: &str, end: i64| {
            let left = end - g.now;
            rows.push((left, item(&action, k, title, detail, &duration(left))))
        };
        for o in &g.orders {
            let own = o.region == r;
            if own || o.kind.armed() && o.defender == Some(r) {
                let title = if o.kind.armed() {
                    format!("{} · {} troops", o.kind.title(), number(o.men as i64))
                } else {
                    o.kind.title().into()
                };
                let mut detail = self.order_route(o);
                if !own {
                    detail += &format!(" · {}", REGIONS[o.region])
                }
                add(
                    format!("column:{}", o.id),
                    o.kind.icon(),
                    &title,
                    &detail,
                    o.end,
                )
            }
        }
        for siege in &g.sieges {
            if [siege.region, siege.defender].contains(&r) {
                let (title, detail) = self.siege_text(siege);
                add(
                    format!("siege:{}", siege.province),
                    if siege.fighting { "swords" } else { "flag" },
                    &format!("{} · {title}", city(siege.province)),
                    &detail,
                    siege.until,
                )
            }
        }
        for (n, c) in g.camps.iter().enumerate().filter(|(n, _)| g.owns(*n)) {
            for (i, j) in c.queue.iter().enumerate() {
                add(
                    format!("campgo:{n}"),
                    "clock",
                    &j.task.label(c, g.scale),
                    city(n),
                    g.now + c.eta(i),
                )
            }
        }
        for m in &g.network.spies {
            if m.region == r && m.report.is_none() {
                add(
                    format!("spy-go:{}", m.target),
                    "search",
                    m.op.title(),
                    city(m.target),
                    m.end,
                )
            }
        }
        for (&a, n) in &g.network.nodes {
            if let Some(job) = &n.job
                && g.owns(n.province)
            {
                add(
                    self.site_link(a),
                    "clock",
                    &region::title_case(&job.id),
                    &self.w.areas[a].name,
                    job.end,
                )
            }
        }
        for p in g.parties.iter().filter(|p| p.region == r) {
            add(
                format!("go:{}", p.to),
                "people",
                &format!("{} workers", p.amount),
                city(p.to),
                p.end,
            )
        }
        for (n, p) in g.provinces.iter().enumerate().filter(|(n, _)| g.owns(*n)) {
            for (name, end) in [
                ("Market hall", p.civic.market_end),
                ("Public fountains", p.civic.water_end),
            ] {
                if let Some(end) = end {
                    add(format!("go:{n}"), "clock", name, city(n), end)
                }
            }
        }
        for load in &g.network.commerce.loads {
            let o = &load.terms;
            let a = if r == load.sender { load.from } else { o.to };
            add(
                self.site_link(a),
                "truck",
                &format!("{} {}", o.qty, crate::catalog::GOODS[o.good]),
                &format!(
                    "{} to {}",
                    self.w.areas[load.from].name, self.w.areas[o.to].name
                ),
                load.end,
            )
        }
        for cargo in g.trade.shipments.iter().filter(|s| s.visible(r)) {
            let (a, b) = cargo.deal.endpoints();
            add(
                format!("track:{}", cargo.id),
                "truck",
                &format!("{} {}", cargo.deal.amount, SUPPLIES[cargo.deal.good]),
                &format!("{} → {}", city(a), city(b)),
                cargo.end,
            )
        }
        rows.sort_by_key(|row| row.0);
        rows
    }
    /// Opens an intersection, or the warehouse of a town.
    pub fn site_link(&self, a: usize) -> String {
        if self.w.town(a) {
            format!("quick:stock:{}", self.w.areas[a].province)
        } else {
            format!("inspect-node:{a}")
        }
    }
    /// Mount a dialog. Route planners dock over the inspector so the whole road stays in view.
    fn show_dialog(&self, title: String, s: String) {
        html(
            "overlay",
            &format!(
                r#"<section class="frame dialog{}" role="dialog" aria-modal="true" aria-label="{title}"><div class="title"><h2>{title}</h2>{}</div><div class="content" data-scroll id="dialog-{}">{s}</div></section>"#,
                if self.planned().is_some() {
                    " planner"
                } else if matches!(
                    self.dialog.as_str(),
                    "government"
                        | "diplomacy"
                        | "governments"
                        | "relations"
                        | "deal"
                        | "coalitions"
                        | "research"
                        | "rankings"
                        | "victory"
                        | "result"
                        | "proposals"
                        | "messages"
                        | "war"
                ) {
                    " screen"
                } else {
                    ""
                },
                button("open:", "close", "Close (Esc)", "only"),
                self.dialog
            ),
        );
        self.route_view()
    }
}
