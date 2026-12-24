//! The heads-up display. A thin top bar shows what the player owns. A rail of five buttons
//! opens the big screens, a ribbon shows the governments that matter now, lenses recolor the
//! map, notifications stack above one action button with the clock speeds beside it.
use super::{
    art::{crest, icon},
    command::Source,
    ui::{button, compact},
    *,
};
use crate::{diplomacy::ENEMY, treaty::Accord};
use serde::Deserialize;
use std::fmt::Write;

/// The map with armies and buildings, then the lenses that color it by one subject. The
/// number is the layer.
pub const LENSES: [(usize, &str, &str); 5] = [
    (3, "map", "Region"),
    (0, "globe", "Political"),
    (1, "chart", "Economy"),
    (2, "happy", "Happiness"),
    (4, "cloud", "Weather"),
];
/// How another government stands with the player, for the ribbon and the Treaties lens.
pub const TIES: [(&str, &str, &str); 8] = [
    ("own", "You", "#f1cd79"),
    ("war", "War", "#d8364f"),
    ("ally", "Alliance", "#1fae82"),
    ("treaty", "Treaty", "#79d3c1"),
    ("pact", "Trade pact", "#a9d68b"),
    ("truce", "Truce", "#efa45c"),
    ("embargo", "Embargo", "#a9638a"),
    ("neutral", "No treaty", "#a8b6c4"),
];
/// Regions on the join screen, as the host lists them.
#[derive(Deserialize)]
pub struct Lobby {
    pub units: bool,
    pub result: Option<crate::victory::ResultCard>,
    #[serde(default)]
    pub admin: bool,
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
        0 => "Paused".into(),
        1 => normal.into(),
        n => format!("{n}×"),
    }
}
impl App {
    /// Whether this seat controls the clock and the admin tools.
    pub fn host(&self) -> bool {
        !self.portal
            && (self.g.players.is_empty() || self.g.player(self.g.region).is_some_and(|s| s.host))
    }
    /// The tie between the player and government `b`, an index into TIES.
    pub fn tie(&self, b: usize) -> usize {
        let a = self.g.region;
        let d = &self.g.diplomacy;
        if a == b {
            0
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
            7
        }
    }
    /// Every treaty in force between the player and `b`, for tooltips and the ribbon.
    pub fn ties(&self, b: usize) -> Vec<String> {
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let mut list = vec![];
        if let Some(w) = d.war(a, b) {
            list.push(format!("At war · score {:+}", w.score_for(a)))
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
            list.push("Trade pact".into())
        }
        if let Some(until) = d.truce(a, b) {
            list.push(format!("Truce · {}", duration(until - g.now)))
        }
        if d.barred(a, b) {
            list.push("Our embargo".into())
        }
        if d.barred(b, a) {
            list.push("Their embargo".into())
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
        let net = g.income(r) + g.route_net(r);
        let land = g.provinces.iter().filter(|p| p.owner == r).count();
        let workers: u32 = g
            .provinces
            .iter()
            .zip(&g.camps)
            .filter(|(p, _)| p.owner == r)
            .map(|(_, c)| c.workers)
            .sum();
        let troops: i64 = g
            .provinces
            .iter()
            .filter(|p| p.owner == r)
            .map(|p| p.troops as i64)
            .chain(
                g.network
                    .nodes
                    .values()
                    .filter(|n| g.owns(n.province))
                    .map(|n| count(n.army) as i64),
            )
            .sum();
        let influence = g.rules.influence_daily + g.mods(r).influence;
        let who = g
            .player(r)
            .map_or(String::new(), |s| format!("<small>{}</small>", s.name));
        let menu = if self.portal {
            "data-portal='menu' title='Campaign menu'"
        } else {
            "data-action='open:regions' title='Change region'"
        };
        let mut s = format!(
            "<button class='realm' {menu}><span class='shield'>{}</span><div><strong>{}</strong>{who}</div>{}</button><div class='yields'>",
            crest(r),
            REGIONS[r],
            icon("chev")
        );
        let tokens = g.network.regions[r].tokens;
        for (action, k, class, title, value, rate) in [
            (
                "open:economy",
                "coins",
                "gold",
                format!("Gold · {net:+} every midnight"),
                compact(g.regions[r].gold),
                Some(net),
            ),
            (
                "open:government",
                "crown",
                "influence",
                format!("Influence · {influence:+} a day"),
                number(g.regions[r].power),
                Some(influence),
            ),
            (
                "open:nation",
                "flag",
                "land",
                "Provinces you hold".into(),
                format!("{land}<small>/{}</small>", g.provinces.len()),
                None,
            ),
            (
                "open:orders",
                "shield",
                "troops",
                format!("{troops} troops and {workers} workers · see what they do"),
                compact(troops),
                None,
            ),
            (
                "open:research",
                "token",
                "tokens",
                "Tokens finish buildings at once".into(),
                number(tokens),
                None,
            ),
        ] {
            write!(
                s,
                "<button class='yield {class}' data-action='{action}' title='{title}'>{}<b>{value}</b>{}</button>",
                icon(k),
                rate.map_or(String::new(), |n: i64| format!(
                    "<small class='{}'>{n:+}</small>",
                    if n < 0 { "loss" } else { "gain" }
                ))
            )
            .unwrap()
        }
        s += "</div><div class='control'>";
        if let Some(enemy) = g.diplomacy.enemies(r).next() {
            let wars = g.diplomacy.enemies(r).count();
            write!(
                s,
                "<button class='yield war' data-action='peer:{enemy}' title='At war with {}'>{}<b>{wars}</b></button>",
                REGIONS[enemy],
                icon("swords")
            )
            .unwrap()
        }
        if self.portal {
            write!(s,"<div class='calendar live'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></div>",date(g.now),time(g.now),if g.victory.finished(){"Final".into()}else{pace(g.speed,"Live")}).unwrap();
        } else {
            write!(
            s,
            "<button class='calendar' data-action='open:time' title='Clock'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></button>",
            date(g.now),
            time(g.now),
            pace(g.speed, "1×")
        )
        .unwrap();
        }
        if self.portal {
            write!(s,"<button class='wallet-link' data-portal='menu' title='Your tokens and this game'>{}<b id='coin-count'></b></button>",icon("token")).unwrap();
        } else if self.host() {
            s += &button("open:admin", "settings", "Host tools", "only")
        }
        s += "</div>";
        html("bar", &s)
    }
    /// Everything that floats over the map.
    pub fn tools(&self) {
        attr(
            "game",
            "data-placement",
            self.placing.as_deref().unwrap_or(""),
        );
        html("launch", &self.launch_bar());
        html("ribbon", &self.ribbon());
        html("lens", &self.lens_panel());
        html("zoom", &{
            format!(
                "<button data-action='tilt' title='Flat or tilted map' aria-label='Tilted map' aria-pressed='{}'>{}</button>",
                self.inclined,
                if self.inclined { "3D" } else { "2D" }
            ) + &format!(
                "<button data-action='effects' title='All effects and animation' aria-label='All effects and animation' aria-pressed='{}'>{}</button>",
                self.effects,
                icon("layers")
            ) + &button("out", "minus", "Zoom out (−)", "only")
                + &button("fit", "map", "Fit Italy (F)", "only")
                + &button("in", "plus", "Zoom in (+)", "only")
        });
        html("action", &self.action());
        html("notes", &self.notes_view());
        // One short line, only when a click does something unusual.
        let hint = match self.layer {
            _ if self.planning() => "Choose another place to change the target",
            1 if self.goods.is_some() => "What each province gains or loses every day",
            3 if self.group.is_some() => "Choose one of your towns",
            _ => "",
        };
        html("hint", hint);
        // Selected troops preview their road to the place under the pointer.
        let armed = match self.source() {
            Some(Source::Column(id)) => format!("column:{id}"),
            Some(Source::Place(a)) => self.node.map_or_else(
                || format!("soldiers:{}", self.selected),
                |_| format!("station:{a}"),
            ),
            None => String::new(),
        };
        attr("game", "data-armed", &armed);
    }
    /// Deals and requests that wait for the player's answer.
    fn asked(&self) -> usize {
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
        let freight = g
            .trade
            .shipments
            .iter()
            .filter(|s| s.visible(g.region))
            .count();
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
            ("open:government", "crown", "Government", "G", 0),
            ("open:diplomacy", "deal", "Diplomacy", "D", self.asked()),
            (
                "open:messages",
                "mail",
                messages::TITLE,
                "C",
                g.unread(g.region, None),
            ),
            ("open:research", "star", "Research", "B", 0),
            ("marketplace", "truck", "Trade", "M", freight),
            ("open:victory", "trophy", "Victory", "V", 0),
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
            ("open:orders", "clock", "Under way", self.under_way().len()),
            ("open:rankings", "podium", "World rankings", 0),
            ("open:find", "search", "Find a town", 0),
            ("open:log", "scroll", "History", 0),
            ("open:help", "keys", "Help", 0),
        ] {
            put("launch extra", action, k, label, label, badge)
        }
        if self.host() {
            s += "<a class='launch extra manage-link' href='/admin/manage'>Administration</a>";
        }
        s
    }
    /// The governments that matter now: at war, bound by a treaty, asking for something, run by
    /// a person or hostile. The diplomacy screen lists all of them.
    fn ribbon(&self) -> String {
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
                } else if self.tie(b) != 7 {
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
            let (key, label, _) = TIES[self.tie(b)];
            let v = d.opinion[b][a];
            let asks = d.pending(b, a).is_some();
            let mut title = format!("{} · {}", self.leader(b), crate::diplomacy::stance(v));
            if self.tie(b) != 7 {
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
                for (j, label) in ["Opinion", "Treaties"].iter().enumerate() {
                    write!(
                        choices,
                        "<button data-action='lens:{j}' aria-pressed='{}'>{label}</button>",
                        self.lens == j
                    )
                    .unwrap()
                }
                if self.lens == 0 {
                    choices += "<span class='key political-key'><small>Hostile</small><i></i><small>Friendly</small></span>"
                } else {
                    choices += "<span class='key ties'>";
                    for &(key, label, _) in &TIES[..7] {
                        write!(choices, "<span><i class='{key}'></i>{label}</span>").unwrap()
                    }
                    choices += "</span>"
                }
            }
            1 => {
                let goods = crate::catalog::GOODS;
                write!(
                    choices,
                    "<button data-action='lens-goods:{}' aria-pressed='{}'>Wealth</button>",
                    goods.len(),
                    self.goods.is_none()
                )
                .unwrap();
                for (j, name) in goods.iter().enumerate() {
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
                choices +=
                    "<span class='key'><small>Unhappy</small><i></i><small>Happy</small></span>"
            }
            4 => choices += &super::sky::legend(),
            _ => {}
        }
        if !choices.is_empty() {
            write!(s, "<div class='options'>{choices}</div>").unwrap()
        }
        s += "<nav class='lenses' aria-label='Map lens'>";
        for (k, (layer, key, label)) in LENSES.iter().enumerate() {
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
    /// The one button for what needs doing next: answer a deal, or run the clock.
    fn action(&self) -> String {
        let g = &self.g;
        let (class, act, k, label) = if g.victory.finished() {
            ("finish", "open:result", "trophy", "See the result".into())
        } else if self.asked() > 0 {
            ("ask", "open:proposals", "deal", "Answer a proposal".into())
        } else if self.portal {
            return String::new();
        } else if !self.host() {
            (
                "watch",
                "open:time",
                "clock",
                if g.speed == 0 {
                    "Paused by the host".into()
                } else {
                    format!("Running at {}×", g.speed)
                },
            )
        } else if g.speed == 0 {
            ("run", "play", "play", "Play".to_owned())
        } else {
            ("pause", "play", "pause", "Pause".into())
        };
        let mut s = String::new();
        if self.host() && !g.victory.finished() {
            s += "<div class='speeds' role='group' aria-label='Speed'>";
            for v in [1, 5, 20, 100] {
                write!(
                    s,
                    "<button data-action='speed:{v}' aria-pressed='{}' title='{}'>{v}×</button>",
                    g.speed == v,
                    if v == 1 {
                        "One game hour in 6 seconds".into()
                    } else {
                        format!("{v} times as fast")
                    }
                )
                .unwrap()
            }
            s += &button("next", "fast", "Skip to the next event (N)", "only next");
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
    /// What the player may have overlooked, then the news.
    fn notes_view(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let own = || (0..self.w.places.len()).filter(|&i| g.owns(i));
        if let Some(i) = own().find(|&i| g.forecast_stock(i, 0) < 0) {
            write!(
                s,
                "<button class='todo ask' data-action='trade-food:{i}'>{}{} needs food</button>",
                icon("food"),
                self.w.places[i].city()
            )
            .unwrap()
        }
        let idle: u32 = own().map(|i| g.camps[i].idle()).sum();
        if idle > 0 {
            write!(
                s,
                "<button class='todo' data-action='idle'>{}{idle} idle worker{}</button>",
                icon("people"),
                if idle == 1 { "" } else { "s" }
            )
            .unwrap()
        }
        for (k, e) in self.notes.iter().enumerate().take(4) {
            write!(
                s,
                "<div class='note'><button class='go' data-action='note:{k}'>{}<span><b>{}</b><small>{} · {}</small></span></button>{}</div>",
                icon(&e.icon),
                e.message,
                date(e.at),
                time(e.at),
                button(&format!("dismiss:{k}"), "close", "Dismiss", "only")
            )
            .unwrap()
        }
        if self.notes.len() > 4 {
            write!(
                s,
                "<button class='more' data-action='dismiss:all'>{} more · clear all</button>",
                self.notes.len() - 4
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
        } else if self.g.diplomacy.proposals.iter().any(|p| p.offer.to == r) && e.icon == "branch" {
            self.open("proposals")
        } else if let Some(i) = e.place {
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
                "<p class='finish-line'><b>Campaign result</b> · {}</p>",
                result.summary()
            )
            .unwrap();
        }
        if lobby.units {
            write!(s, "<p><b>Each region starts with {} level 1 troops and {START_WORKERS} workers.</b><br>{}, spread across its provinces.</p>",count(START_ARMY),crate::camp::inventory(START_ARMY)).unwrap();
        }
        s += &format!(
            "<p>Choose an available region. The number beside each name shows how many provinces it holds.</p><div class='fields'><label>Your name<input data-live='name' maxlength='{}' value='{}' autocomplete='nickname'></label></div><div class='choices seats'>",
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
                Some(n) => format!("Taken · {n}"),
                None => "Available".into(),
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
        s += "</div><p class='tip'>Your region stays reserved when you leave. Return in this browser to resume.</p>";
        s += "<a class='secondary manage-link' href='/admin/manage'>Manage accounts and campaigns</a>";
        if lobby.admin {
            s += "<p class='tip'>As host, you control the clock and the admin tools.</p>"
        }
        html(
            "overlay",
            &format!(
                r#"<section class="frame dialog lobby" role="dialog" aria-modal="true" aria-label="Join the campaign"><div class="title"><h2>Join the campaign</h2></div><div class="content" data-scroll id="dialog-lobby">{s}</div></section>"#
            ),
        );
    }
}
