//! The heads-up display, after Civilization VI. A thin top bar shows the yields that matter
//! every minute. Round launch buttons open the government screens, a ribbon of crests opens
//! diplomacy with each rival, lenses recolor the map, notifications stack above one action
//! button that always shows the next thing to do.
use super::{
    art::{crest, icon},
    ui::{button, compact},
    *,
};
use crate::{diplomacy::ENEMY, treaty::Accord};
use serde::Deserialize;
use std::fmt::Write;

pub const LENSES: [(&str, &str); 4] = [
    ("globe", "Political"),
    ("chart", "Economy"),
    ("happy", "Happiness"),
    ("shield", "Army"),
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

impl App {
    /// Whether this seat controls the clock and the admin tools.
    pub fn host(&self) -> bool {
        self.g.players.is_empty() || self.g.player(self.g.region).is_some_and(|s| s.host)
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
            .sum();
        let influence = g.rules.influence_daily + g.mods(r).influence;
        let trust = g.diplomacy.trust[r];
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
        let loans = g.treasury.loans[r];
        for (action, k, class, title, value, rate) in [
            (
                "open:ledger",
                "coins",
                "gold",
                format!(
                    "Treasury · {net:+} gold at midnight{}",
                    if loans > 0 {
                        format!(" · {loans} loans")
                    } else {
                        String::new()
                    }
                ),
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
                "open:diplomacy",
                "scales",
                if trust >= 50 { "trust" } else { "trust low" },
                format!(
                    "Reputation · {} · surprise wars and broken treaties lower it",
                    if trust >= 50 { "Trusted" } else { "Distrusted" }
                ),
                trust.to_string(),
                None,
            ),
            (
                "open:nation",
                "flag",
                "land",
                "Provinces held · see all victory paths (V)".into(),
                format!("{land}<small>/{}</small>", g.provinces.len()),
                None,
            ),
            (
                "open:army",
                "shield",
                "troops",
                format!(
                    "Garrisoned troops · {workers} workers · army pay {}%",
                    g.treasury.maintenance[r]
                ),
                compact(troops),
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
        write!(
            s,
            "<button class='yield form' data-action='open:government' title='Government · {}'>{}<b>{}</b></button>",
            g.government(r).form.bonus(),
            icon("star"),
            g.government(r).form.title()
        )
        .unwrap();
        s += "</div><div class='control'>";
        let wars = g.diplomacy.enemies(r).count();
        if wars > 0 {
            write!(
                s,
                "<button class='yield war' data-action='open:diplomacy' title='Wars'>{}<b>{wars}</b></button>",
                icon("swords")
            )
            .unwrap()
        }
        write!(
            s,
            "<button class='calendar' data-action='open:time' title='Clock'><b id='date'>{}</b><small><span id='time'>{}</span> · {}</small></button>",
            date(g.now),
            time(g.now),
            if g.speed == 0 {
                "Paused".into()
            } else {
                format!("{}×", g.speed)
            }
        )
        .unwrap();
        s += &button("open:log", "scroll", "History (L)", "only history");
        s += &button("open:help", "keys", "Controls (?)", "only");
        if self.portal {
            write!(s,"<button class='wallet-link' data-portal='menu' title='Coins and campaign boosts'>{}<b id='coin-count'></b></button>",icon("coins")).unwrap();
        } else if self.host() {
            s += &button("open:admin", "settings", "Admin", "only")
        }
        s += "</div>";
        html("bar", &s)
    }
    /// Everything that floats over the map.
    pub fn tools(&self) {
        let g = &self.g;
        let local = self.layer == 3 && self.local;
        attr("stage", "data-local", if local { "true" } else { "false" });
        html("launch", &self.launch_bar());
        html("ribbon", &self.ribbon());
        html("lens", &self.lens_panel(local));
        html(
            "zoom",
            &if local {
                String::new()
            } else {
                format!(
                    "<button data-action='tilt' title='Switch between terrain and flat map' aria-label='3D terrain' aria-pressed='{}'>{}</button>",
                    self.inclined,
                    if self.inclined { "3D" } else { "2D" }
                ) + &format!(
                    "<button data-action='effects' title='Weather and effects' aria-label='Weather and effects' aria-pressed='{}'>{}</button>",
                    self.effects,
                    icon("cloud")
                ) + &button("out", "minus", "Zoom out (−)", "only")
                    + &button("fit", "map", "Fit Italy (F)", "only")
                    + &button("in", "plus", "Zoom in (+)", "only")
            },
        );
        html("action", &self.action());
        html("notes", &self.notes_view());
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
            && g.owns(self.selected);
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
    /// Round buttons for the screens a leader opens every few minutes.
    fn launch_bar(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let incoming = g
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.offer.to == r)
            .count();
        let freight = g.trade.shipments.iter().filter(|s| s.visible(r)).count();
        let mut s = String::new();
        for (action, k, label, badge) in [
            ("open:government", "crown", "Government", 0),
            ("open:diplomacy", "branch", "Diplomacy", incoming),
            ("open:ledger", "bank", "Ledger", 0),
            ("open:routes", "truck", "Trade and shipments", freight),
            ("open:army", "shield", "Forces", 0),
            ("open:victory", "trophy", "Victory paths (V)", 0),
            ("open:rankings", "podium", "World rankings", 0),
            ("open:orders", "clock", "Active orders", self.pending()),
            ("open:find", "search", "Find province", 0),
            ("home", "focus", "Home (H)", 0),
        ] {
            let open = action.strip_prefix("open:") == Some(self.dialog.as_str());
            write!(
                s,
                "<button class='launch{}' data-action='{action}' title='{label}' aria-label='{label}'>{}{}</button>",
                if open { " open" } else { "" },
                icon(k),
                if badge > 0 {
                    format!("<b class='badge{}'>{badge}</b>", if k == "branch" { " ask" } else { "" })
                } else {
                    String::new()
                }
            )
            .unwrap()
        }
        s
    }
    /// Rival governments, most pressing first: players, enemies, allies, then neighbors.
    fn ribbon(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let mut near = [false; 20];
        for (i, p) in self.w.places.iter().enumerate() {
            if g.owns(i) {
                for &j in &p.neighbors {
                    near[g.provinces[j].owner] = true
                }
            }
        }
        let mut ids: Vec<usize> = (0..20).filter(|&b| b != a && g.active_region(b)).collect();
        ids.sort_by_key(|&b| {
            let rank = if d.at_war(a, b) {
                0
            } else if g.human(b) {
                1
            } else if matches!(self.tie(b), 2..=4) {
                2
            } else if near[b] {
                3
            } else {
                4
            };
            (rank, -d.opinion[b][a].abs())
        });
        // The list runs right to left, so the narrowest screens keep the most pressing crests.
        let mut s = format!(
            "<button class='leader more' data-action='open:diplomacy' title='All governments · {}' aria-label='All governments'>{}<span class='tag'>All</span></button>",
            ids.len(),
            icon("globe")
        );
        for &b in ids.iter().take(12) {
            let (key, label, _) = TIES[self.tie(b)];
            let v = d.opinion[b][a];
            let asks = d.pending(b, a).is_some();
            let player = g.player(b);
            let mut title = format!(
                "{} · {} · {}",
                self.leader(b),
                crate::diplomacy::stance(v),
                label
            );
            for t in self.ties(b) {
                write!(title, " · {t}").unwrap()
            }
            write!(
                s,
                "<button class='leader {key}{}' data-action='peer:{b}' title='{title}' aria-label='{title}'>{}<span class='tag {}'>{}</span>{}{}</button>",
                if v <= ENEMY { " hostile" } else { "" },
                crest(b),
                if player.is_some() {
                    "name"
                } else {
                    super::council::tone(v)
                },
                player.map_or(format!("{v:+}"), |p| p.name.clone()),
                if asks {
                    "<i class='asks' aria-hidden='true'></i>"
                } else {
                    ""
                },
                match player {
                    Some(p) => format!("<i class='seat{}'></i>", if p.online { " on" } else { "" }),
                    None => String::new(),
                }
            )
            .unwrap()
        }
        s
    }
    /// Lenses, after the Civilization VI minimap: one per mode with its own filters and key.
    fn lens_panel(&self, local: bool) -> String {
        let g = &self.g;
        let mut s = String::from("<div class='options'>");
        match self.layer {
            0 => {
                for (j, label) in ["Opinion", "Treaties"].iter().enumerate() {
                    write!(
                        s,
                        "<button data-action='lens:{j}' aria-pressed='{}'>{label}</button>",
                        self.lens == j
                    )
                    .unwrap()
                }
                if self.lens == 0 {
                    s += "<span class='key political-key'><small>Hostile</small><i></i><small>Supportive</small></span>"
                } else {
                    s += "<span class='key ties'>";
                    for &(key, label, _) in &TIES[..7] {
                        write!(s, "<span><i class='{key}'></i>{label}</span>").unwrap()
                    }
                    s += "</span>"
                }
            }
            1 => {
                for (j, label) in [(3, "Wealth"), (0, "Food"), (1, "Timber"), (2, "Stone")] {
                    write!(
                        s,
                        "<button data-action='goods:{j}' aria-pressed='{}'>{label}</button>",
                        self.goods.unwrap_or(3) == j
                    )
                    .unwrap();
                }
            }
            2 => {
                s += "<span class='key'>Happiness <small>0</small><i></i><small>100%</small></span>"
            }
            _ => write!(
                s,
                "<button data-action='view:0' aria-pressed='{}'>Italy</button><button data-action='view:1' aria-pressed='{}' {}>Province</button>",
                !local,
                local,
                if g.owns(self.selected) { "" } else { "disabled" }
            )
            .unwrap(),
        }
        s += "</div><nav class='lenses' aria-label='Map lens'>";
        for (i, (key, label)) in LENSES.iter().enumerate() {
            write!(
                s,
                "<button data-action='mode:{i}' aria-pressed='{}' title='{label} lens ({})'>{}<span>{label}</span></button>",
                i == self.layer,
                i + 1,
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
        let r = g.region;
        let incoming = g
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.offer.to == r)
            .count();
        let (class, act, k, label, detail) = if g.victory.finished() {
            (
                "finish",
                "open:result",
                "trophy",
                "Campaign over".into(),
                "View result".into(),
            )
        } else if incoming > 0 {
            (
                "ask",
                "open:proposals",
                "deal",
                "Answer proposal".to_owned(),
                format!("{incoming} waiting"),
            )
        } else if !self.host() {
            (
                "watch",
                "open:time",
                "clock",
                if g.speed == 0 {
                    "Paused".into()
                } else {
                    format!("Running {}×", g.speed)
                },
                "The host runs the clock".into(),
            )
        } else if g.speed == 0 {
            (
                "run",
                "play",
                "play",
                "Play".into(),
                "Paused · Space".into(),
            )
        } else {
            (
                "pause",
                "play",
                "pause",
                "Pause".into(),
                format!("{}× · Space", g.speed),
            )
        };
        let mut s = format!(
            "<button class='act {class}' data-action='{act}' title='{label}'><span class='plate'><b>{label}</b><small>{detail}</small></span><span class='ring'>{}</span></button>",
            icon(k)
        );
        if self.host() && !g.victory.finished() {
            s += &button("next", "fast", "Next event (N)", "only next")
        }
        s
    }
    fn notes_view(&self) -> String {
        let mut s = String::new();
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
            let [infantry, armor, artillery] = START_ARMY;
            write!(s, "<p><b>Each region starts with {} level 1 troops and {START_WORKERS} workers.</b><br>{infantry} infantry · {armor} armor · {artillery} artillery, spread across its provinces.</p>",count(START_ARMY)).unwrap();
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
