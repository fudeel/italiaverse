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
/// A number that nobody has to write.
fn blank(name: &str, title: &str, max: u32) -> String {
    format!(
        r#"<label>{title}<input type="number" name="{name}" min="0" max="{max}" placeholder="?"></label>"#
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
                s += &format!(
                    "<a class='secondary' href='/game'>{}</a>",
                    t!("dialogs.back_campaigns")
                );
                t!("play.game").into()
            }
            "governments" | "diplomacy" => {
                s += &self.diplomacy_screen();
                t!("word.diplomacy").into()
            }
            "relations" => {
                s += &self.relations();
                if self.peer == r || !g.active_region(self.peer) {
                    t!("word.diplomacy").into()
                } else {
                    REGIONS[self.peer].into()
                }
            }
            "proposals" => {
                s += &self.proposals_view();
                t!("dialogs.proposals").into()
            }
            "messages" => {
                s += &self.messages_view();
                t!("word.messages").into()
            }
            "deal" => {
                s += &self.deal_view();
                t!("dialogs.deal", REGIONS[self.draft.to])
            }
            "war" => {
                s += &self.war_view();
                t!("dialogs.war", REGIONS[self.peer])
            }
            "government" => {
                s += &self.government_view();
                t!("word.government").into()
            }
            "neutrality" => {
                s += &self.neutrality_view();
                t!("neutrality.neutrality").into()
            }
            "vow" => {
                s += &self.vow_view();
                t!("neutrality.lose_it").into()
            }
            "opening" => {
                s += &self.peace_view();
                t!("peace.opening_peace").into()
            }
            "espionage" => {
                s += &self.espionage_screen();
                if self.spy_target() {
                    let city = self.w.places[self.selected].city();
                    format!("{} · {city}", t!("dialogs.espionage"))
                } else {
                    t!("dialogs.espionage").into()
                }
            }
            "research" => {
                s += &self.research_screen();
                t!("word.research").into()
            }
            "coalitions" => {
                s += &self.coalition_screen(true);
                t!("dialogs.coalitions").into()
            }
            "rankings" => {
                s += &btn("open:victory", "trophy", t!("dialogs.victory_paths_v"));
                s += &self.rankings_view();
                t!("dialogs.world_rankings").into()
            }
            "victory" | "result" => {
                s += &self.victory_view();
                match &g.victory.result {
                    Some(_) if g.victory.free_play => t!("dialogs.campaign_result_free_play"),
                    Some(result) if result.won(r) => t!("word.victory"),
                    Some(_) => t!("dialogs.campaign_over"),
                    None => t!("dialogs.victory_paths"),
                }
                .into()
            }
            "objectives" => {
                if g.can_choose_victory() {
                    let mut options = String::from(&format!(
                        "<label>{}<select name='path'><option value='0'>{}</option>",
                        t!("game.campaign_objective"),
                        t!("dialogs.all_nine_paths")
                    ));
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
                    s += &format!("<p>{}</p>", t!("dialogs.choose_all_players_before"));
                    s += &form("objectives", options, t!("dialogs.apply_victory_rules"));
                } else {
                    s += &format!("<p>{}</p>", t!("dialogs.victory_rules_locked_once"));
                }
                s += &btn("open:victory", "trophy", t!("dialogs.view_paths"));
                t!("dialogs.victory_rules").into()
            }
            "routes" => {
                s += &self.manifest(false);
                s += &self.routes(false, false);
                if s.is_empty() {
                    s += &format!(
                        "<p class='tip'>{} · {}</p>",
                        t!("dialogs.no_contracts_yet"),
                        t!("dialogs.choose_every_day_when")
                    )
                } else if self.host() {
                    s += &btn(
                        &format!("jump:{}", 1440 - g.now % 1440),
                        "fast",
                        t!("dialogs.advance_midnight"),
                    )
                }
                s += &button(
                    &format!("trade:{}", self.market_good),
                    "coins",
                    t!("dialogs.new_trade"),
                    "primary",
                );
                t!("dialogs.shipments_contracts").into()
            }
            "regions" => {
                s += "<div class='choices seats'>";
                for (i, label) in REGIONS.iter().enumerate() {
                    let count = g.provinces.iter().filter(|p| p.owner == i).count();
                    let seat = g.player(i);
                    let taken = i == r || seat.is_some_and(|s| s.online);
                    write!(s, r#"<button class="{}" data-action="switch:{i}" {}>{}<span>{label}<small>{}</small></span><b>{count}</b></button>"#, if i==r{"chosen"}else{""}, if taken||count==0{"disabled"}else{""}, crest(i), seat.map_or(t!("dialogs.ai").into(),|p|p.name.clone())).unwrap()
                }
                s += &format!(
                    "</div><p class='tip'>{}</p>",
                    t!("dialogs.switching_releases_current_region")
                );
                t!("dialogs.choose_region").into()
            }
            "admin" => {
                s += &format!(
                    "<a class='secondary manage-link' href='/admin'>{}</a>",
                    t!("dialogs.back_administration")
                );
                s += &item(
                    "open:time",
                    "clock",
                    t!("dialogs.simulation_clock"),
                    t!("dialogs.pause_set_speed_or"),
                    &time(g, g.now),
                );
                s += &item(
                    "open:edit",
                    "settings",
                    t!("dialogs.province_editor"),
                    t!("dialogs.edit_ownership_conditions_regional"),
                    name,
                );
                s += &item(
                    "open:funds",
                    "coins",
                    t!("dialogs.regional_reserves"),
                    t!("dialogs.edit_gold_influence"),
                    REGIONS[r],
                );
                s += &item(
                    "open:rules",
                    "shield",
                    t!("dialogs.campaign_rules"),
                    t!("dialogs.reputation_defense_travel_daily"),
                    "",
                );
                if g.can_choose_victory() {
                    s += &item(
                        "open:objectives",
                        "trophy",
                        t!("dialogs.victory_rules"),
                        t!("dialogs.all_paths_or_one"),
                        "",
                    );
                }
                s += &item(
                    "open:regions",
                    "flag",
                    t!("hud.change_region"),
                    t!("dialogs.play_any_side_game"),
                    REGIONS[r],
                );
                s += &item(
                    "open:orders",
                    "scroll",
                    t!("dialogs.under_way"),
                    t!("dialogs.travel_training_construction"),
                    &self.under_way().len().to_string(),
                );
                s += &item(
                    "open:log",
                    "book",
                    t!("dialogs.event_log"),
                    t!("dialogs.review_recent_battles_missions"),
                    "",
                );
                s += &item(
                    "open:help",
                    "book",
                    t!("dialogs.campaign_guide"),
                    t!("dialogs.map_combat_peaceful_expansion"),
                    "",
                );
                s += &button(
                    "open:confirm",
                    "flag",
                    t!("dialogs.reset_campaign"),
                    "danger",
                );
                t!("dialogs.admin_controls").into()
            }
            "confirm" => {
                s += &format!(
                    "<p class='shortage'>{}</p>",
                    t!("dialogs.replaces_current_save_clears")
                );
                s += &form(
                    "reset",
                    regions(r, t!("dialogs.starting_region")),
                    t!("dialogs.reset_start_again"),
                );
                s += &btn("open:admin", "close", t!("word.cancel"));
                t!("dialogs.reset_campaign_2").into()
            }
            "rules" => {
                let rules = g.rules;
                s += &format!(
                    "<p class='tip'>{} · {}</p>",
                    t!("dialogs.all_regions"),
                    t!("dialogs.travel_applies_new_orders")
                );
                let fields = field(
                    "threshold",
                    t!("dialogs.reputation_join"),
                    rules.threshold,
                    1,
                    100,
                ) + &field(
                    "defense",
                    t!("dialogs.defense_strength"),
                    rules.defense_pct,
                    0,
                    500,
                ) + &field(
                    "travel",
                    t!("dialogs.travel_time"),
                    rules.travel_pct,
                    0,
                    1000,
                ) + &field(
                    "revenue",
                    t!("dialogs.tax_revenue"),
                    rules.revenue_pct,
                    0,
                    1000,
                ) + &field(
                    "daily",
                    t!("dialogs.daily_influence"),
                    rules.influence_daily,
                    0,
                    10000,
                );
                s += &form("rules", fields, t!("dialogs.apply_rules"));
                s += &btn(
                    "default-rules",
                    "settings",
                    t!("dialogs.restore_default_rules"),
                );
                t!("dialogs.campaign_rules").into()
            }
            "edit" => {
                let mut fields = regions(p.owner, t!("dialogs.owner"));
                fields += &field("men", t!("dialogs.garrison"), p.troops, 0, MAX_MEN);
                fields += &field(
                    "pop",
                    t!("dialogs.population"),
                    p.population,
                    1,
                    g.scale.population_limit(),
                );
                fields += &field(
                    "support",
                    t!("dialogs.campaign_points"),
                    p.influence[r],
                    0,
                    100,
                );
                for (key, label, v) in [
                    ("happy", t!("dialogs.happiness"), p.happiness),
                    ("jobs", t!("dialogs.employment"), p.jobs),
                    ("tax", t!("dialogs.tax_rate"), p.taxes),
                    ("wealth", t!("dialogs.prosperity"), p.wealth),
                ] {
                    // What the player may not read stays as it is, unless a number is written.
                    fields += &if p.veil.is_some() {
                        blank(key, label, 100)
                    } else {
                        field(key, label, v, 0, 100)
                    }
                }
                write!(
                    fields,
                    "<label class='wide'><input type='checkbox' name='whole'> {}</label>",
                    t!(
                        "dialogs.apply_last_four_values",
                        REGIONS[self.w.places[id].region]
                    )
                )
                .unwrap();
                write!(
                    s,
                    "<p class='tip'>{}</p>",
                    t!("dialogs.campaign_points_add_reputation", REGIONS[r])
                )
                .unwrap();
                s += &form("edit", fields, t!("dialogs.apply_changes"));
                t!("dialogs.edit", name)
            }
            "funds" => {
                let bank = &g.regions[r];
                s += &form(
                    "funds",
                    format!("<input type='hidden' name='region' value='{r}'>")
                        + &field(
                            "gold",
                            t!("dialogs.treasury"),
                            bank.gold,
                            0,
                            MAX_FUNDS as u32,
                        )
                        + &field(
                            "power",
                            t!("word.influence"),
                            bank.power,
                            0,
                            MAX_FUNDS as u32,
                        ),
                    t!("dialogs.update_reserves"),
                );
                t!("dialogs.reserves", REGIONS[r])
            }
            "time" => {
                write!(
                    s,
                    "<p class='tip'>{} {} · {}</p><div class='quick'>",
                    date(g, g.now),
                    time(g, g.now),
                    t!("dialogs.1_6_s_per")
                )
                .unwrap();
                for v in [0, 1, 5, 20, 100] {
                    write!(
                        s,
                        "<button class='{}' data-action='speed:{v}'>{}</button>",
                        if g.speed == v { "chosen" } else { "" },
                        if v == 0 {
                            t!("word.pause").into()
                        } else {
                            format!("{v}×")
                        }
                    )
                    .unwrap()
                }
                s += "</div>";
                s += &form(
                    "rate",
                    field("rate", t!("dialogs.custom_speed"), self.speed, 1, 10000),
                    t!("dialogs.set_speed"),
                );
                s += &format!(
                    "<h3>{}</h3><div class='quick'><button data-action='jump:60'>{}</button><button data-action='jump:1440'>{}</button><button data-action='jump:10080'>{}</button></div>",
                    t!("dialogs.advance_instantly"),
                    t!("dialogs.1_hour"),
                    t!("dialogs.1_day"),
                    t!("dialogs.7_days")
                );
                s += &form(
                    "jump",
                    field("hours", t!("dialogs.game_hours"), 12, 1, 8760),
                    t!("dialogs.advance_time"),
                );
                if g.next_event().is_some() {
                    s += &btn("next", "fast", t!("dialogs.skip_next_event"))
                }
                t!("dialogs.simulation_clock").into()
            }
            "orders" => {
                let rows = self.under_way();
                if rows.is_empty() {
                    s += &format!(
                        "<p class='tip'>{}</p>",
                        t!("dialogs.nothing_under_way_train")
                    )
                }
                for (_, row) in rows {
                    s += &row
                }
                s += &self.routes(false, false);
                t!("dialogs.under_way").into()
            }
            "log" => {
                for e in &g.log {
                    s += &item(
                        &e.place.map_or("open:".into(), |i| format!("go:{i}")),
                        &e.icon,
                        &e.message,
                        &date(g, e.at),
                        &time(g, e.at),
                    )
                }
                t!("dialogs.event_log").into()
            }
            "wellbeing" | "nation" | "economy" | "peace" | "find" => {
                let mode = self.dialog.as_str();
                let all = mode == "find";
                if all {
                    s += &format!(
                        "<div class='fields'><label>{}<input id='search' type='search' autocomplete='off' placeholder='{}'></label></div><p id='noresult' hidden>{}</p>",
                        t!("dialogs.find_province"),
                        t!("dialogs.name_or_code"),
                        t!("dialogs.no_provinces_match")
                    )
                }
                let peace = mode == "peace";
                let mut ids: Vec<usize> = (0..self.w.places.len())
                    .filter(|&i| all || g.owns(i) != peace)
                    .collect();
                match mode {
                    "wellbeing" => {
                        ids.sort_by_key(|&i| g.provinces[i].happiness);
                        s += &format!("<p class='tip'>{}</p>", t!("dialogs.lowest_first"))
                    }
                    "nation" => write!(
                        s,
                        "<p class='tip'>{} · {}</p><button class='secondary' data-action='open:victory'>{}</button>",
                        t!("dialogs.provinces", ids.len(), self.w.places.len()),
                        t!("dialogs.hold_all_unification"),
                        t!("dialogs.all_victory_paths_v")
                    )
                    .unwrap(),
                    "peace" => {
                        ids.sort_by_key(|&i| std::cmp::Reverse(g.reputation(i, r)));
                        write!(
                            s,
                            "<p class='tip'>{} · {}</p>",
                            t!("dialogs.highest_reputation_first"),
                            t!("dialogs.at_they_join_you", threshold)
                        )
                        .unwrap()
                    }
                    "economy" => {
                        s += &self.accounts();
                        s += &format!(
                            "<h3>{} · {}</h3>",
                            t!("dialogs.daily_net"),
                            t!("dialogs.taxes_upkeep")
                        );
                        ids.sort_by_key(|&i| g.province_income(i))
                    }
                    _ => {
                        ids.sort_by_key(|&i| &self.w.places[i].name);
                        s += &btn("fit", "map", t!("dialogs.show_all_italy"))
                    }
                }
                if ids.is_empty() {
                    s += &format!("<p>{}</p>", t!("dialogs.no_provinces_list"))
                }
                for i in ids {
                    let t = &g.provinces[i];
                    let label = match mode {
                        "wellbeing" => format!("{}%", t.happiness),
                        "peace" => format!("{}%", g.reputation(i, r)),
                        "nation" => council::score(g.approval(i, r)),
                        "economy" => t!("treaty.gold", format_args!("{:+}", g.province_income(i))),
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
                    "wellbeing" => t!("dialogs.unhappiest_provinces"),
                    "peace" => t!("dialogs.who_likes_you_most"),
                    "economy" => t!("word.economy"),
                    "find" => t!("dialogs.province_directory"),
                    _ => REGIONS[r],
                }
                .into()
            }
            "help" => {
                if self.portal {
                    s += &format!("<p>{}</p>", t!("dialogs.time_runs_from_creation"));
                }
                s += "<div class='keys'>";
                let clock = [
                    (t!("dialogs.space"), t!("dialogs.play_or_pause")),
                    ("N", t!("dialogs.skip_next_event_2")),
                ];
                let keys = [
                    (t!("dialogs.key_hold"), t!("dialogs.hold_selects")),
                    (t!("dialogs.right_click"), t!("dialogs.right_click_lets_go")),
                    (t!("dialogs.click"), t!("dialogs.click_shows")),
                    ("S", t!("dialogs.stop_selected_troops")),
                    (t!("dialogs.enter"), t!("dialogs.confirm_attack")),
                    (t!("dialogs.esc"), t!("dialogs.cancel_or_deselect")),
                    ("A", t!("dialogs.select_all_troops_here")),
                    ("1–6", t!("dialogs.six_views")),
                    ("H", t!("dialogs.capital")),
                    ("F", t!("dialogs.fit_italy")),
                    (t!("dialogs.scroll"), t!("dialogs.zoom")),
                    (t!("dialogs.shift_drag"), t!("dialogs.turn_tilt_map")),
                    ("Q E R", t!("dialogs.turn_map_face_north")),
                    ("G D B", t!("dialogs.government_diplomacy_research")),
                    ("C", t!("dialogs.messages_other_players")),
                    ("M V W", t!("dialogs.trade_victory_rankings")),
                    ("L", t!("dialogs.history")),
                ];
                // Players have no clock to steer.
                let clock = clock.into_iter().filter(|_| !self.portal);
                // The flat map does not turn.
                let turns = [t!("dialogs.shift_drag"), "Q E R"];
                let keys = keys.into_iter();
                let keys = keys.filter(|(k, _)| self.solid || !turns.contains(k));
                for (k, what) in clock.chain(keys) {
                    write!(s, "<div><kbd>{k}</kbd><span>{what}</span></div>").unwrap()
                }
                s += &format!(
                    "</div><h3>{}</h3><p>{}</p>",
                    t!("dialogs.how_win"),
                    t!("dialogs.grow_towns_train_army")
                );
                s += &format!(
                    "<p class='tip'>{}</p>",
                    t!("dialogs.saves_automatically_boundaries_istat")
                );
                s += "<div class='languages' data-language></div>";
                t!("dialogs.help").into()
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
                    format!(
                        "{} · {}",
                        o.kind.title(),
                        t!("barracks.troops", number(o.men as i64))
                    )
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
        for a in &g.network.agents {
            if a.region == r && a.since > g.now {
                add(
                    format!("quick:spy:{}", a.target),
                    "search",
                    a.focus.title(),
                    city(a.target),
                    a.since,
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
                    region::project(&job.id),
                    &self.w.areas[a].name,
                    job.end,
                )
            }
        }
        for p in g.parties.iter().filter(|p| p.region == r) {
            add(
                format!("go:{}", p.to),
                "people",
                &t!("count.workers", p.amount),
                city(p.to),
                p.end,
            )
        }
        for (n, p) in g.provinces.iter().enumerate().filter(|(n, _)| g.owns(*n)) {
            for (name, end) in [
                (t!("site.market_hall"), p.civic.market_end),
                (t!("site.public_fountains"), p.civic.water_end),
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
                &format!("{} {}", o.qty, good(o.good)),
                &t!(
                    "dialogs.to",
                    self.w.areas[load.from].name,
                    self.w.areas[o.to].name
                ),
                load.end,
            )
        }
        for cargo in g.trade.shipments.iter().filter(|s| s.visible(r)) {
            let (a, b) = cargo.deal.endpoints();
            add(
                format!("track:{}", cargo.id),
                "truck",
                &format!("{} {}", cargo.deal.amount, good(cargo.deal.good)),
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
    /// Mount a dialog.
    fn show_dialog(&self, title: String, s: String) {
        html(
            "overlay",
            &format!(
                r#"<section class="frame dialog{}" role="dialog" aria-modal="true" aria-label="{title}"><div class="title"><h2>{title}</h2>{}</div><div class="content" data-scroll id="dialog-{}">{s}</div></section>"#,
                if matches!(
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
                button("open:", "close", t!("dialogs.close_esc"), "only"),
                self.dialog
            ),
        );
        self.route_view()
    }
}
