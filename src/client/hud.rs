//! The heads-up display. A thin top bar shows what the view on the map is about. A rail of
//! buttons opens the big screens, the buttons of the views change the map, notifications stack
//! above one action button with the clock speeds beside it. The Political view adds a ribbon
//! with the governments that matter now. Nothing here speaks of the subject of another view.
use super::{
    art::{crest, icon},
    command::Source,
    ui::{button, compact},
    *,
};
use crate::{catalog::GOODS, diplomacy::ENEMY, treaty::Accord};
use serde::Deserialize;
use std::fmt::Write;

/// The view of the troops and of everything that attacks or defends.
pub const TROOPS: usize = 5;
/// The map with cities and buildings, the one with the troops, then the lenses that color it
/// by one subject. The number is the layer.
pub fn lenses() -> [(usize, &'static str, &'static str); 6] {
    [
        (3, "map", t!("word.region")),
        (TROOPS, "swords", t!("word.troops")),
        (0, "globe", t!("hud.political")),
        (1, "chart", t!("word.economy")),
        (2, "happy", t!("word.happiness")),
        (4, "cloud", t!("hud.weather")),
    ]
}
/// The view of an order on its way. Troops have their own, envoys are politics.
pub fn view_of(kind: Mission) -> usize {
    if kind.armed() { TROOPS } else { 0 }
}
/// How another government stands with the player, for the ribbon and the Treaties lens.
pub fn all_ties() -> [(&'static str, &'static str, &'static str); 9] {
    [
        ("own", t!("hud.you"), "#f1cd79"),
        ("war", t!("hud.war"), "#d8364f"),
        ("ally", t!("hud.alliance"), "#1fae82"),
        ("treaty", t!("hud.treaty"), "#79d3c1"),
        ("pact", t!("treaty.trade_pact"), "#a9d68b"),
        ("truce", t!("hud.truce"), "#efa45c"),
        ("embargo", t!("council.embargo"), "#a9638a"),
        ("impartial", t!("neutrality.neutral_country"), "#b8a0f5"),
        ("neutral", t!("hud.no_treaty"), "#a8b6c4"),
    ]
}
/// The last of them: no treaty, no war, no quarrel.
pub const UNTIED: usize = 8;
/// The legend of those colors, without the plain land of everybody else.
fn ties_key(shown: impl Fn(usize) -> bool) -> String {
    let mut s = String::from("<span class='key ties'>");
    for (k, (key, label, _)) in all_ties().into_iter().enumerate().take(UNTIED) {
        if shown(k) {
            write!(s, "<span><i class='{key}'></i>{label}</span>").unwrap()
        }
    }
    s + "</span>"
}
/// Regions on the join screen, as the host lists them.
#[derive(Deserialize)]
pub struct Lobby {
    pub units: bool,
    pub result: Option<crate::victory::ResultCard>,
    pub regions: Vec<Spot>,
}
#[derive(Deserialize)]
pub struct Spot {
    pub provinces: usize,
    pub player: Option<String>,
    pub free: bool,
}
/// Notifications kept for the stack.
const NOTES: usize = 12;

/// The clock in words. `normal` stands for one game minute a second.
fn pace(speed: u32, normal: &str) -> String {
    match speed {
        0 => t!("word.paused").into(),
        1 => normal.into(),
        n => format!("{n}×"),
    }
}
impl App {
    /// Whether this page controls the clock and the admin tools. Everybody in the test
    /// simulation is an administrator. In the games of players the clock has its own page.
    pub fn host(&self) -> bool {
        !self.portal
    }
    /// The tie between the player and government `b`, an index into `all_ties`.
    pub fn tie(&self, b: usize) -> usize {
        let a = self.g.region;
        let d = &self.g.diplomacy;
        if a == b {
            0
        } else if self.g.neutral(b).is_some() {
            7
        } else if d.at_war(a, b) {
            1
        } else if d.allied(a, b) {
            2
        } else if d.bond(a, b, Accord::NonAggression).is_some()
            || d.bond(a, b, Accord::Access).is_some()
        {
            3
        } else if d.pact(a, b) {
            4
        } else if d.truce(a, b).is_some() {
            5
        } else if d.barred(a, b) || d.barred(b, a) {
            6
        } else {
            UNTIED
        }
    }
    /// The same for the Troops view, where trade says nothing about friend and foe.
    pub fn footing(&self, b: usize) -> usize {
        match self.tie(b) {
            4 | 6 => UNTIED,
            tie => tie,
        }
    }
    /// Every treaty in force between the player and `b`, for tooltips and the ribbon.
    pub fn ties(&self, b: usize) -> Vec<String> {
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let mut list = vec![];
        if let Some(n) = g.neutral(b) {
            list.push(format!(
                "{} · {}",
                t!("neutrality.neutral_country"),
                crate::neutrality::roads(n.open)
            ))
        }
        if let Some(w) = d.war(a, b) {
            list.push(format!(
                "{} · {}",
                t!("hud.at_war"),
                t!("hud.score", format_args!("{:+}", w.score_for(a)))
            ))
        }
        for k in [Accord::Alliance, Accord::NonAggression, Accord::Access] {
            if let Some(bond) = d.bond(a, b, k) {
                list.push(if bond.until == i64::MAX {
                    k.title().to_owned()
                } else {
                    format!("{} · {}", k.title(), duration(bond.until - g.now))
                })
            }
        }
        if d.pact(a, b) {
            list.push(t!("treaty.trade_pact").into())
        }
        if let Some(until) = d.truce(a, b) {
            list.push(format!("{} · {}", t!("hud.truce"), duration(until - g.now)))
        }
        if d.barred(a, b) {
            list.push(t!("hud.our_embargo").into())
        }
        if d.barred(b, a) {
            list.push(t!("hud.their_embargo").into())
        }
        list
    }
    /// A government's name with its player, if a person commands it.
    pub fn leader(&self, b: usize) -> String {
        match self.g.player(b) {
            Some(s) => format!("{} · {}", REGIONS[b], s.name),
            None => REGIONS[b].into(),
        }
    }
    pub fn header(&self) {
        let g = &self.g;
        let r = g.region;
        attr("game", "data-mode", &self.layer.to_string());
        let who = g
            .player(r)
            .map_or(String::new(), |s| format!("<small>{}</small>", s.name));
        let menu = if self.portal {
            format!("data-portal='menu' title='{}'", t!("hud.campaign_menu"))
        } else {
            format!(
                "data-action='open:regions' title='{}'",
                t!("hud.change_region")
            )
        };
        let mut s = format!(
            "<button class='realm' {menu}><span class='shield'>{}</span><div><strong>{}</strong>{who}</div>{}</button><div class='yields'>",
            crest(r),
            REGIONS[r],
            icon("chev")
        );
        s += &self.yields();
        s += "</div><div class='control'>";
        // Wars and the opening peace belong to the Political view.
        if self.layer == 0
            && let Some(enemy) = g.diplomacy.enemies(r).next()
        {
            let wars = g.diplomacy.enemies(r).count();
            write!(
                s,
                "<button class='yield war' data-action='peer:{enemy}' title='{}'>{}<b>{wars}</b></button>",
                t!("hud.at_war_2", REGIONS[enemy]),
                icon("swords")
            )
            .unwrap()
        }
        if self.layer == 0 {
            s += &self.peace_chip()
        }
        if self.portal {
            write!(s, "<div class='calendar live'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></div>", date(g, g.now), time(g, g.now), if g.victory.finished(){t!("hud.final").into()}else{pace(g.speed,t!("hud.live"))}).unwrap();
        } else {
            write!(
                s,
                "<button class='calendar' data-action='open:time' title='{}'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></button>",
                t!("hud.clock"),
                date(g, g.now),
                time(g, g.now),
                pace(g.speed, "1×")
            )
        .unwrap();
        }
        if self.portal {
            write!(s, "<button class='wallet-link' data-portal='menu' title='{}'>{}<b id='coin-count'></b></button>", t!("hud.tokens_game"), icon("token")).unwrap();
        } else if self.host() {
            s += &button("open:admin", "settings", t!("hud.admin_tools"), "only")
        }
        s += "</div>";
        html("bar", &s)
    }
    /// What the player has of what the view is about: land and tokens to build with in Region,
    /// soldiers in Troops, influence, gold or the average happiness. The sky belongs to nobody.
    fn yields(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let own = || g.provinces.iter().filter(|p| p.owner == r);
        // The rate is what every day adds or takes.
        let figure = |action, k, class, title: &str, value: &str, rate: Option<i64>| {
            format!(
                "<button class='yield {class}' data-action='{action}' title='{title}'>{}<b>{value}</b>{}</button>",
                icon(k),
                rate.map_or(String::new(), |n| format!(
                    "<small class='{}'>{n:+}</small>",
                    if n < 0 { "loss" } else { "gain" }
                ))
            )
        };
        match self.layer {
            3 => {
                let land = format!("{}<small>/{}</small>", own().count(), g.provinces.len());
                let title = t!("hud.provinces_you_hold");
                let s = figure("open:nation", "flag", "land", title, &land, None);
                let tokens = number(g.network.regions[r].tokens);
                let title = t!("hud.tokens_finish_buildings_at");
                s + &figure("open:research", "token", "tokens", title, &tokens, None)
            }
            TROOPS => {
                let posted = g.network.nodes.values().filter(|n| g.owns(n.province));
                let guests = g.network.guests.iter().filter(|v| v.region == r);
                let troops = own().map(|p| p.troops as i64).sum::<i64>()
                    + posted.map(|n| count(n.army) as i64).sum::<i64>()
                    + guests.map(|v| count(v.army) as i64).sum::<i64>();
                let all = t!("barracks.troops", number(troops));
                let title = format!("{all} · {}", t!("hud.see_what_they_do"));
                let men = compact(troops);
                figure("open:orders", "shield", "troops", &title, &men, None)
            }
            0 => {
                let rate = g.influence_income(r);
                let day = t!("hud.day", format_args!("{rate:+}"));
                let title = format!("{} · {day}", t!("word.influence"));
                let power = number(g.regions[r].power);
                let k = "influence";
                figure("open:government", "crown", k, &title, &power, Some(rate))
            }
            1 => {
                let net = g.income(r) + g.route_net(r);
                let night = t!("hud.every_midnight", format_args!("{net:+}"));
                let title = format!("{} · {night}", t!("word.gold"));
                let gold = compact(g.regions[r].gold);
                figure("open:economy", "coins", "gold", &title, &gold, Some(net))
            }
            2 => {
                let mood = own().map(|p| p.happiness).sum::<u32>() / own().count().max(1) as u32;
                let title = t!("hud.average_happiness");
                let mood = format!("{mood}%");
                figure("open:wellbeing", "happy", "mind", title, &mood, None)
            }
            _ => String::new(),
        }
    }
    /// Everything that floats over the map.
    pub fn tools(&self) {
        attr(
            "game",
            "data-placement",
            self.placing.as_deref().unwrap_or(""),
        );
        // The flat signs of troops wear the color of the player wherever nothing else is said.
        let hue = super::map::PALETTE[self.g.region];
        attr("game", "style", &format!("--hue:{hue}"));
        html("launch", &self.launch_bar());
        html("ribbon", &self.ribbon());
        html("lens", &self.lens_panel());
        html("zoom", &{
            format!(
                "<button data-action='effects' title='{0}' aria-label='{0}' aria-pressed='{1}'>{2}</button>",
                t!("hud.all_effects_animation"),
                self.effects,
                icon("layers")
            ) + &button("out", "minus", t!("hud.zoom_out"), "only")
                + &button("fit", "map", t!("hud.fit_italy_f"), "only")
                + &button("in", "plus", t!("hud.zoom"), "only")
        });
        html("action", &self.action());
        html("notes", &self.notes_view());
        html("balance", &self.region_balance());
        // One short line, only when a click does something unusual.
        let hint = match self.layer {
            _ if self.planning() => t!("hud.choose_another_place_change"),
            1 if self.group.is_some() => t!("hud.choose_one_towns"),
            1 if self.goods.is_some() => t!("hud.what_each_province_gains"),
            _ => "",
        };
        html("hint", hint);
        // Selected troops preview their road to the place under the pointer.
        let armed = match self.source() {
            Some(Source::Column(id)) => format!("column:{id}"),
            Some(Source::Next(id)) => format!("next:{id}"),
            Some(Source::Siege(i)) => format!("siege:{i}"),
            Some(Source::Place(a)) => self.node.map_or_else(
                || format!("soldiers:{}", self.selected),
                |_| format!("station:{a}"),
            ),
            None => String::new(),
        };
        attr("game", "data-armed", &armed);
    }
    /// Deals and requests that wait for the player's answer.
    pub fn asked(&self) -> usize {
        let r = self.g.region;
        self.g
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.offer.to == r)
            .count()
    }
    /// The six big screens, then the rest behind one button.
    fn launch_bar(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let mut put = |class: &str, action: &str, k: &str, label: &str, title: &str, badge| {
            let open = action.strip_prefix("open:") == Some(self.dialog.as_str());
            write!(
                s,
                "<button class='{class}{}' data-action='{action}' title='{title}' aria-label='{title}'>{}<span>{label}</span>{}</button>",
                if open { " open" } else { "" },
                icon(k),
                if badge > 0 {
                    format!("<b class='badge'>{badge}</b>")
                } else {
                    String::new()
                }
            )
            .unwrap()
        };
        for (action, k, label, key, badge) in [
            (
                "open:government",
                "crown",
                t!("word.government"),
                "G",
                g.free_points(g.region),
            ),
            (
                "open:diplomacy",
                "deal",
                t!("word.diplomacy"),
                "D",
                self.asked(),
            ),
            (
                "open:messages",
                "mail",
                t!("word.messages"),
                "C",
                g.unread(g.region, None),
            ),
            ("open:research", "star", t!("word.research"), "B", 0),
            (
                "marketplace",
                "truck",
                t!("word.trade"),
                "M",
                self.invitations(None),
            ),
            ("open:victory", "trophy", t!("word.victory"), "V", 0),
        ] {
            put(
                "launch",
                action,
                k,
                label,
                &format!("{label} ({key})"),
                badge,
            )
        }
        for (action, k, label, badge) in [
            (
                "open:orders",
                "clock",
                t!("dialogs.under_way"),
                self.under_way().len(),
            ),
            (
                "open:espionage",
                "eye",
                t!("dialogs.espionage"),
                g.free_spies(g.region) as usize,
            ),
            ("open:rankings", "podium", t!("dialogs.world_rankings"), 0),
            ("open:find", "search", t!("hud.find_town"), 0),
            ("open:log", "scroll", t!("dialogs.history"), 0),
            ("open:help", "keys", t!("dialogs.help"), 0),
        ] {
            put("launch extra", action, k, label, label, badge)
        }
        if self.host() {
            s += &format!(
                "<a class='launch extra manage-link' href='/admin'>{}</a>",
                t!("word.administration")
            );
        }
        s
    }
    /// The governments that matter now: at war, bound by a treaty, asking for something, run by
    /// a person or hostile. The diplomacy screen lists all of them.
    fn ribbon(&self) -> String {
        if self.layer != 0 {
            return String::new();
        }
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let mut ids: Vec<(usize, usize)> = (0..20)
            .filter(|&b| b != a && g.active_region(b))
            .filter_map(|b| {
                let rank = if d.at_war(a, b) {
                    0
                } else if d.pending(b, a).is_some() {
                    1
                } else if g.human(b) {
                    2
                } else if self.tie(b) != UNTIED {
                    3
                } else if d.opinion[b][a] <= ENEMY {
                    4
                } else {
                    return None;
                };
                Some((rank, b))
            })
            .collect();
        ids.sort_by_key(|&(rank, b)| (rank, -d.opinion[b][a].abs()));
        let mut s = String::new();
        for (_, b) in ids.into_iter().take(8) {
            let (key, label, _) = all_ties()[self.tie(b)];
            let v = d.opinion[b][a];
            let asks = d.pending(b, a).is_some();
            let mut title = format!("{} · {}", self.leader(b), crate::diplomacy::stance(v));
            if self.tie(b) != UNTIED {
                write!(title, " · {label}").unwrap()
            }
            write!(
                s,
                "<button class='leader {key}{}' data-action='peer:{b}' title='{title}' aria-label='{title}'>{}{}{}</button>",
                if v <= ENEMY { " hostile" } else { "" },
                crest(b),
                if asks {
                    "<i class='asks' aria-hidden='true'></i>"
                } else {
                    ""
                },
                match g.player(b) {
                    Some(p) => format!("<i class='seat{}'></i>", if p.online { " on" } else { "" }),
                    None => String::new(),
                }
            )
            .unwrap()
        }
        s
    }
    /// The map and its lenses. A lens shows its key only while it is on.
    fn lens_panel(&self) -> String {
        let mut s = String::new();
        let mut choices = String::new();
        match self.layer {
            0 => {
                for (j, label) in [t!("hud.opinion"), t!("hud.treaties")].iter().enumerate() {
                    write!(
                        choices,
                        "<button data-action='lens:{j}' aria-pressed='{}'>{label}</button>",
                        self.lens == j
                    )
                    .unwrap()
                }
                if self.lens == 0 {
                    choices += &format!(
                        "<span class='key political-key'><small>{}</small><i></i><small>{}</small></span>",
                        t!("stance.hostile"),
                        t!("stance.friendly")
                    )
                } else {
                    choices += &ties_key(|_| true)
                }
            }
            // Only the ties that some land on the map has.
            TROOPS => {
                let owners = self.g.provinces.iter().map(|p| p.owner);
                let held: Vec<usize> = owners.map(|b| self.footing(b)).collect();
                choices += &ties_key(|k| held.contains(&k))
            }
            1 => {
                write!(
                    choices,
                    "<button data-action='lens-goods:{}' aria-pressed='{}'>{}</button>",
                    GOODS,
                    self.goods.is_none(),
                    t!("word.wealth")
                )
                .unwrap();
                for j in 0..GOODS {
                    let name = good(j);
                    write!(
                        choices,
                        "<button class='good' data-action='lens-goods:{j}' aria-pressed='{}' title='{name}' aria-label='{name}'>{}</button>",
                        self.goods == Some(j),
                        icon(super::art::GOOD_ICONS[j])
                    )
                    .unwrap();
                }
            }
            2 => {
                choices += &format!(
                    "<span class='key'><small>{}</small><i></i><small>{}</small></span>",
                    t!("hud.unhappy"),
                    t!("hud.happy")
                )
            }
            3 => write!(
                choices,
                "<button class='build' data-action='yard' aria-pressed='{}'>{}{}</button>",
                self.yard || self.show && self.node.is_some(),
                icon("hammer"),
                t!("barracks.build")
            )
            .unwrap(),
            4 => choices += &super::sky::legend(self.g.report.is_some()),
            _ => {}
        }
        if !choices.is_empty() {
            write!(s, "<div class='options'>{choices}</div>").unwrap()
        }
        s += &format!("<nav class='lenses' aria-label='{}'>", t!("hud.map_lens"));
        for (k, (layer, key, label)) in lenses().iter().enumerate() {
            write!(
                s,
                "<button data-action='mode:{layer}' aria-pressed='{}' title='{label} ({})'>{}<span>{label}</span></button>",
                *layer == self.layer,
                k + 1,
                icon(key)
            )
            .unwrap()
        }
        s += "</nav>";
        s
    }
    /// The one button for what needs doing next: run the clock, or answer a deal in the
    /// Political view.
    fn action(&self) -> String {
        let g = &self.g;
        let (class, act, k, label) = if g.victory.finished() {
            (
                "finish",
                "open:result",
                "trophy",
                t!("hud.see_result").into(),
            )
        } else if self.layer == 0 && self.asked() > 0 {
            (
                "ask",
                "open:proposals",
                "deal",
                t!("hud.answer_proposal").into(),
            )
        } else if self.portal {
            return String::new();
        } else if g.speed == 0 {
            ("run", "play", "play", t!("hud.clock_play").to_owned())
        } else {
            ("pause", "play", "pause", t!("word.pause").into())
        };
        let mut s = String::new();
        if self.host() && !g.victory.finished() {
            s += &format!(
                "<div class='speeds' role='group' aria-label='{}'>",
                t!("hud.speed")
            );
            for v in [1, 5, 20, 100] {
                write!(
                    s,
                    "<button data-action='speed:{v}' aria-pressed='{}' title='{}'>{v}×</button>",
                    g.speed == v,
                    if v == 1 {
                        t!("hud.one_game_hour_6").into()
                    } else {
                        t!("hud.times_as_fast", v)
                    }
                )
                .unwrap()
            }
            s += &button("next", "fast", t!("hud.skip_next_event_n"), "only next");
            s += "</div>"
        }
        write!(
            s,
            "<button class='act {class}' data-action='{act}' title='{label}{}' aria-label='{label}'><span class='plate'>{label}</span><span class='ring'>{}</span></button>",
            if act == "play" { " (Space)" } else { "" },
            icon(k)
        )
        .unwrap();
        s
    }
    /// The next own town whose workers have nothing to do.
    pub fn idle_town(&self) -> Option<usize> {
        let n = self.w.places.len();
        (1..=n)
            .map(|k| (self.selected + k) % n)
            .find(|&i| self.g.owns(i) && self.g.camps[i].idle() > 0)
    }
    /// What the player may have overlooked in the economy, then the news.
    fn notes_view(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let own = || (0..self.w.places.len()).filter(|&i| self.layer == 1 && g.owns(i));
        if let Some(i) = own().find(|&i| g.forecast_stock(&self.w, i, 0) < 0) {
            write!(
                s,
                "<button class='todo ask' data-action='trade-food:{i}'>{}{}</button>",
                icon("food"),
                t!("hud.needs_food", self.w.places[i].city())
            )
            .unwrap()
        }
        let idle: u32 = own().map(|i| g.camps[i].idle()).sum();
        if idle > 0 {
            write!(
                s,
                "<button class='todo' data-action='idle'>{}{}</button>",
                icon("people"),
                t!("hud.idle_workers", idle)
            )
            .unwrap()
        }
        for (k, e) in self.notes.iter().enumerate().take(4) {
            write!(
                s,
                "<div class='note'><button class='go' data-action='note:{k}'>{}<span><b>{}</b><small>{} · {}</small></span></button>{}</div>",
                icon(&e.icon),
                e.message,
                date(g, e.at),
                time(g, e.at),
                button(&format!("dismiss:{k}"), "close", t!("hud.dismiss"), "only")
            )
            .unwrap()
        }
        if self.notes.len() > 4 {
            write!(
                s,
                "<button class='more' data-action='dismiss:all'>{} · {}</button>",
                t!("hud.more", self.notes.len() - 4),
                t!("hud.clear_all")
            )
            .unwrap()
        }
        s
    }
    /// Keep the events addressed to this seat that arrived since the last update.
    pub fn collect_notes(&mut self, old: &[Event], g: &Game) {
        let last = old.first();
        let fresh: Vec<Event> = g
            .log
            .iter()
            .take_while(|e| Some(*e) != last)
            .filter(|e| e.notifies(g.region))
            .cloned()
            .collect();
        if let Some(e) = fresh.first() {
            notice(&e.message)
        }
        for e in fresh.into_iter().rev() {
            // The same news again replaces the older note.
            self.notes.retain(|n| n.message != e.message);
            self.notes.insert(0, e)
        }
        self.notes.truncate(NOTES);
    }
    pub fn open_note(&mut self, k: usize) {
        if k >= self.notes.len() {
            return;
        }
        let e = self.notes.remove(k);
        let r = self.g.region;
        if e.icon == "trophy" {
            self.open("victory")
        } else if e.icon == "mail" {
            self.open_messages(None)
        } else if self.g.diplomacy.proposals.iter().any(|p| p.offer.to == r)
            && matches!(e.icon.as_str(), "branch" | "scroll")
        {
            self.open("proposals")
        } else if e.icon == "coins" && self.invitations(None) > 0 {
            self.handle("marketplace", 0., 0., 0.)
        } else if let Some(i) = e.place {
            // News of a battle lead to the troops.
            if self.layer != TROOPS && matches!(e.icon.as_str(), "swords" | "shield") {
                self.mode(TROOPS)
            }
            self.pick(i, true)
        } else {
            self.open("diplomacy")
        }
        self.tools()
    }
    /// The join screen of an online game, before the browser commands a region.
    pub fn lobby_view(&self, lobby: &Lobby) {
        let mut s = String::new();
        if let Some(result) = &lobby.result {
            write!(
                s,
                "<p class='finish-line'><b>{}</b> · {}</p>",
                t!("hud.campaign_result"),
                result.summary()
            )
            .unwrap();
        }
        if lobby.units {
            write!(
                s,
                "<p><b>{}</b><br>{}</p>",
                t!(
                    "hud.each_region_starts_level",
                    count(START_ARMY),
                    START_WORKERS
                ),
                t!(
                    "hud.spread_across_its_provinces",
                    crate::camp::inventory(START_ARMY)
                )
            )
            .unwrap();
        }
        s += &format!(
            "<p>{}</p><div class='fields'><label>{}<input data-live='name' maxlength='{}' value='{}' autocomplete='nickname'></label></div><div class='choices seats'>",
            t!("hud.choose_available_region_number"),
            t!("hud.name"),
            crate::lobby::MAX_NAME,
            if crate::lobby::valid_name(&self.name) {
                &self.name
            } else {
                ""
            }
        );
        for (r, spot) in lobby.regions.iter().enumerate().take(20) {
            if spot.provinces == 0 {
                continue;
            }
            let who = match &spot.player {
                Some(n) if spot.free => t!("hud.continue_as", n),
                Some(n) => format!("{} · {n}", t!("hud.taken")),
                None => t!("hud.available").into(),
            };
            write!(
                s,
                "<button data-action='join:{r}' {}>{}<span>{}<small>{who}</small></span><b>{}</b></button>",
                if spot.free { "" } else { "disabled" },
                crest(r),
                REGIONS[r],
                spot.provinces
            )
            .unwrap()
        }
        s += &format!(
            "</div><p class='tip'>{}</p>",
            t!("hud.test_simulation_administrators_control")
        );
        s += &format!(
            "<a class='secondary manage-link' href='/admin'>{}</a>",
            t!("dialogs.back_administration")
        );
        html(
            "overlay",
            &format!(
                r#"<section class="frame dialog lobby" role="dialog" aria-modal="true" aria-label="{0}"><div class="title"><h2>{0}</h2></div><div class="content" data-scroll id="dialog-lobby">{s}</div></section>"#,
                t!("hud.game_simulation")
            ),
        );
    }
}
