//! The orders of a place. A long press on the map opens them once its ring is full: what the
//! selected troops can do there, now or after what they are at, or what can be done with the
//! troops and the buildings that stand there.
use super::{
    art::icon,
    command::{Plan, Source},
    *,
};
use crate::network::{RoadOrder, Site, SiteAction};
use std::fmt::Write;

/// One order in the list: its icon, what it does and what to know before.
fn row(k: &str, cmd: &str, label: &str, detail: &str, class: &str, enabled: bool) -> String {
    picture_row(&icon(k), cmd, label, detail, class, enabled)
}
fn picture_row(
    picture: &str,
    cmd: &str,
    label: &str,
    detail: &str,
    class: &str,
    enabled: bool,
) -> String {
    format!(
        "<button class='{class}' data-action='{cmd}' {}>{picture}<span><b>{label}</b><small>{detail}</small></span></button>",
        if enabled { "" } else { "disabled" }
    )
}

impl App {
    /// A long press selects the intersection as well, so the player sees which one it was.
    pub fn mark_place(&mut self, data: &str) {
        let mut key = data.split(':');
        let node = matches!(key.next(), Some("node" | "site"));
        let a = key.next().and_then(|a| a.parse::<usize>().ok());
        if let Some(a) = a.filter(|&a| node && self.layer == 3 && self.w.junction(a)) {
            self.open("");
            self.deselect();
            self.selected = self.w.areas[a].province;
            self.node = Some(a);
            self.redraw()
        }
    }
    /// The orders of `pick:7`, a town, or `node:42`, an intersection, with one of its buildings
    /// behind another colon. `site:42:0` is that building by its number, and `confirm:` asks
    /// before it goes. `column:9` and `siege:7` are the selected troops themselves.
    pub fn order_menu(&self, data: &str) -> String {
        let (kind, key) = data.split_once(':').unwrap_or(("pick", data));
        if matches!(kind, "column" | "siege") {
            return self.own_orders();
        }
        let (id, extra) = key.split_once(':').unwrap_or((key, ""));
        let Ok(id) = id.parse::<usize>() else {
            return String::new();
        };
        if kind == "site" {
            if !self.w.junction(id) {
                return String::new();
            }
            let site = extra.parse::<usize>().ok();
            let site = site.and_then(|n| self.g.sites_at(&self.w, id).get(n).copied());
            let key = site.map_or(String::new(), |s| serde_json::to_string(&s).unwrap());
            return self.order_menu(&format!("node:{id}:{key}"));
        }
        let node = matches!(kind, "node" | "confirm");
        let a = if node && self.w.junction(id) {
            id
        } else if kind == "pick" && id < self.w.places.len() {
            self.w.depot(id)
        } else {
            return String::new();
        };
        if kind == "confirm" {
            return self.confirm_demolition(a, extra);
        }
        let owner = self.g.military_owner(&self.w, a);
        let place = if node {
            t!("region.intersection")
        } else {
            t!("selection.city")
        };
        let mut title = self.place(a).to_owned();
        let mut detail = format!("{place} · {}", REGIONS[owner]);
        let rows = if let Some(source) = self.source() {
            self.troop_orders(source, a)
        } else {
            let mut rows = String::new();
            if self.layer == TROOPS {
                rows += &self.muster_orders(a)
            }
            if node && self.g.controls_site(&self.w, a) {
                let (site, more) = self.site_orders(a, extra);
                if let Some(name) = site {
                    detail = format!("{title} · {}", t!("selection.junction", a));
                    title = name
                }
                rows += &more
            }
            if node && self.layer == 3 {
                rows += &self.build_order(a)
            }
            if !rows.is_empty() && self.layer == TROOPS {
                rows += &self.look_at(a)
            }
            rows
        };
        if rows.is_empty() {
            return rows;
        }
        let symbol = if node { "map" } else { "bank" };
        sheet(symbol, &title, &detail, &rows)
    }
    /// A row that opens the panel of a place.
    fn look_at(&self, a: usize) -> String {
        let i = self.w.areas[a].province;
        let (cmd, label) = if self.w.junction(a) {
            (format!("inspect-node:{a}"), t!("menu.look_crossing"))
        } else {
            (format!("quick:inspect:{i}"), t!("menu.look_city"))
        };
        row("search", &cmd, label, t!("menu.look_note"), "", true)
    }
    /// Why an order cannot be given, or what it takes and how it ends.
    fn forecast(&self, p: &Plan) -> String {
        if let Some(why) = self.refusal(p) {
            return why;
        }
        let time = duration(p.start + p.minutes - self.g.now);
        let mut s = if p.source.waits() {
            t!("command.about", time)
        } else if p.trip.stops.len() < 2 {
            self.place(p.to).to_owned()
        } else {
            t!("command.there", time)
        };
        if !p.closed.is_empty() {
            write!(s, " · {}", t!("roads.no_passage")).unwrap()
        } else if let Some(b) = self.battle(p) {
            let odds = if b.won() {
                t!("roads.win", count(b.survivors))
            } else {
                t!("roads.defeat").into()
            };
            write!(s, " · {odds}").unwrap()
        }
        match self.price(p) {
            0 => s,
            n => format!("{s} · {}", t!("treaty.gold", n)),
        }
    }
    /// The card of an order explains a port in the way and leads to it.
    fn possible(&self, p: &Plan) -> bool {
        p.barred.is_some() || self.refusal(p).is_none()
    }
    fn plan_row(&self, p: &Plan, k: &str, cmd: &str, label: &str, class: &str) -> String {
        row(k, cmd, label, &self.forecast(p), class, self.possible(p))
    }
    /// What the selected troops can do with a place: attack whoever defends it, or only go there.
    /// Friends have nothing to fear, so they offer nothing but the move.
    fn troop_orders(&self, source: Source, a: usize) -> String {
        let mut s = String::new();
        let steps = self.steps(source);
        if let Some(p) = self.plan_from(source, a, Some(true)) {
            let label = if source.waits() {
                t!("menu.then_attack")
            } else {
                t!("menu.attack")
            };
            let cmd = format!("attack-now:{a}");
            s += &self.plan_row(&p, "swords", &cmd, label, "attack");
            if let Source::Place(_) = source
                && let Some(army) = self.just_enough(&p).filter(|_| self.sight.troops(a))
                && count(army) < count(p.army)
            {
                let men = t!("barracks.troops", count(army));
                let cmd = format!("enough-now:{a}");
                s += &row("shield", &cmd, t!("menu.just_enough"), &men, "", true)
            }
        }
        let mover = self.plan_from(source, a, Some(false));
        if let Some(p) = &mover {
            let label = match (source.waits(), p.friendly) {
                (false, true) => t!("menu.move"),
                (false, false) => t!("menu.move_only"),
                (true, true) => t!("menu.then_move"),
                (true, false) => t!("menu.then_move_only"),
            };
            s += &self.plan_row(p, "flag", &format!("move-now:{a}"), label, "move");
            let men = count(p.army);
            if let Source::Place(_) = source
                && men > 1
            {
                let note = t!("barracks.troops", men.div_ceil(2));
                let cmd = format!("half-now:{a}");
                s += &row(
                    "people",
                    &cmd,
                    t!("menu.move_half"),
                    &note,
                    "",
                    self.possible(p),
                )
            }
        }
        // A column can also leave its road for this place at once.
        if let Source::Next(id) = source {
            for attack in [true, false] {
                let Some(p) = self.plan_from(Source::Column(id), a, Some(attack)) else {
                    continue;
                };
                let (how, label) = match (attack, p.friendly) {
                    (true, _) => ("attack", t!("menu.attack_now")),
                    (_, true) => ("move", t!("menu.move_now")),
                    (_, false) => ("move", t!("menu.move_only_now")),
                };
                let mut note = self.forecast(&p);
                if !steps.is_empty() {
                    write!(note, " · {}", t!("menu.ends_chain")).unwrap()
                }
                let cmd = format!("divert:{a}:{how}");
                s += &row("right", &cmd, label, &note, "", self.possible(&p))
            }
        }
        if let (Source::Place(_), true) =
            (source, self.g.military_owner(&self.w, a) == self.g.region)
        {
            s += &self.gather_here(a)
        }
        // Other troops of the player who wait there can take over.
        if source != Source::Place(a) {
            s += &self.select_here(a)
        }
        s += &self.stop_orders(source);
        s += &self.look_at(a);
        s + &self.let_go()
    }
    /// The list for selected troops on the road or in a siege, from a long press on themselves.
    fn own_orders(&self) -> String {
        let (Some(source), Some(card)) = (self.source(), self.source_head()) else {
            return String::new();
        };
        let mut rows = String::new();
        if matches!(source, Source::Column(_) | Source::Next(_)) {
            let (label, note) = if self.steering {
                (t!("word.cancel"), t!("command.choose_new_target"))
            } else {
                (t!("command.change_target"), t!("menu.change_target_note"))
            };
            rows += &row("focus", "steer", label, note, "move", true)
        }
        rows += &self.stop_orders(source);
        rows += &self.let_go();
        let (symbol, title, detail) = card;
        sheet(symbol, &title, &detail, &rows)
    }
    fn source_head(&self) -> Option<(&'static str, String, String)> {
        if let Some(o) = self.marching() {
            let left = t!("time.left", duration(o.end - self.g.now));
            return Some((o.kind.icon(), self.errand(o), left));
        }
        let siege = self.g.siege(self.siege?, self.g.region)?;
        Some(self.siege_head(siege))
    }
    /// Give up the last step, or the whole way.
    fn stop_orders(&self, source: Source) -> String {
        let steps = self.steps(source);
        let mut s = String::new();
        if let Some(last) = steps.last() {
            let cmd = format!("unstep:{}", steps.len() - 1);
            let note = self.place(last.to);
            s += &row("close", &cmd, t!("menu.drop_last_step"), note, "", true)
        }
        match source {
            Source::Column(_) | Source::Next(_) => {
                let undo = self.marching().is_some_and(|o| o.undoable(self.g.now));
                let note = if undo {
                    t!("menu.undo_note")
                } else {
                    t!("menu.stop_note")
                };
                s += &row("stop", "halt", t!("menu.stop"), note, "attack", true)
            }
            Source::Siege(_) => {
                let note = t!("menu.withdraw_note");
                s += &row("stop", "halt", t!("command.withdraw"), note, "attack", true)
            }
            Source::Place(_) => (),
        }
        s
    }
    fn let_go(&self) -> String {
        row(
            "close",
            "deselect",
            t!("menu.let_go"),
            t!("menu.let_go_note"),
            "",
            true,
        )
    }
    fn gather_here(&self, a: usize) -> String {
        let label = t!("barracks.call_all_here");
        let cmd = format!("muster:{a}");
        row("flag", &cmd, label, t!("menu.gather_note"), "", true)
    }
    /// A row that selects the player's troops at a place, if there are any.
    fn select_here(&self, a: usize) -> String {
        let men = count(self.g.troops_of(&self.w, a, self.g.region));
        if men == 0 {
            return String::new();
        }
        let cmd = if self.w.junction(a) {
            format!("station:{a}")
        } else {
            format!("soldiers:{}", self.w.areas[a].province)
        };
        let note = t!("barracks.troops", men);
        row("swords", &cmd, t!("menu.select"), &note, "", true)
    }
    /// What the player can do with the troops of a place while none are selected.
    fn muster_orders(&self, a: usize) -> String {
        let g = &self.g;
        let i = self.w.areas[a].province;
        let city = !self.w.junction(a);
        let mut s = String::new();
        s += &self.select_here(a);
        if g.military_owner(&self.w, a) == g.region {
            s += &self.gather_here(a);
            if city {
                let cmd = format!("quick:train:{i}");
                let note = t!("menu.train_note");
                s += &row("shield", &cmd, t!("menu.train"), note, "", true)
            }
            return s;
        }
        let victim = g.military_owner(&self.w, a);
        if g.friends(victim, g.region) {
            // Nobody attacks friends. Their places are there to go to.
            if let Some(j) = self.nearest_garrison(a) {
                let label = t!("menu.move_from", self.w.places[j].city());
                let note = t!("barracks.troops", count(g.camps[j].army));
                let cmd = format!("sortie:{j}:{a}");
                s += &row("flag", &cmd, &label, &note, "move", true)
            }
        } else if let Err(why) = g.hostility_check(g.region, victim) {
            s += &row("swords", "", t!("menu.attack"), &why, "attack", false)
        } else if let Some(j) = self.nearest_garrison(a) {
            let label = t!("ui.attack_from", self.w.places[j].city());
            let note = t!("barracks.troops", count(g.camps[j].army));
            let cmd = format!("sortie:{j}:{a}");
            s += &row("swords", &cmd, &label, &note, "attack", true)
        }
        s
    }
    fn nearest_garrison(&self, a: usize) -> Option<usize> {
        let spot = self.spot(a);
        (0..self.w.places.len())
            .filter(|&j| self.g.owns(j) && self.g.provinces[j].troops > 0)
            .min_by_key(|&j| (distance(self.at(j), spot) * 100.) as i64)
    }
    /// The way to the list of what can be built at a free intersection, or to the work that goes
    /// on there. One that is taken only offers what stands there. Others keep theirs to
    /// themselves, but the player may look at it.
    fn build_order(&self, a: usize) -> String {
        let label = t!("barracks.build");
        if self.g.controls_site(&self.w, a) {
            if !self.g.sites_at(&self.w, a).is_empty() {
                return String::new();
            }
            if self.g.busy(&self.w, a) {
                let (cmd, label) = (format!("inspect-node:{a}"), t!("region.under_construction"));
                return row("clock", &cmd, label, t!("menu.look_note"), "", true);
            }
            let note = match self.openings(a) {
                0 => t!("yard.nothing_now").into(),
                n => t!("yard.possible_now", n),
            };
            return row(
                "hammer",
                &format!("inspect-node:{a}"),
                label,
                &note,
                "move",
                true,
            );
        }
        let mut s = String::new();
        for (n, site) in self.g.sites_at(&self.w, a).into_iter().enumerate() {
            let cmd = format!("building:site:{a}:{n}");
            s += &row(
                "search",
                &cmd,
                site.name(),
                t!("selection.details"),
                "",
                true,
            )
        }
        let why = if self.g.owns(self.w.areas[a].province) {
            t!("region.enemies_hold_retake_use").to_owned()
        } else {
            t!("yard.held_by", REGIONS[self.g.military_owner(&self.w, a)])
        };
        s + &row("hammer", "", label, &why, "", false)
    }
    /// The buildings of an intersection that the view of now is about.
    pub fn sites_here(&self, a: usize) -> Vec<Site> {
        let mut sites = self.g.sites_at(&self.w, a);
        sites.retain(|&s| self.concerns(s));
        sites
    }
    pub(super) fn manage(&self, area: usize, site: Site, action: SiteAction) -> String {
        let order = Command::Junction(RoadOrder::Manage { area, site, action });
        format!("act:{}", serde_json::to_string(&order).unwrap())
    }
    /// The name of a building of the player and what can be done with it.
    fn site_orders(&self, a: usize, extra: &str) -> (Option<String>, String) {
        let sites = self.sites_here(a);
        let index = if extra.is_empty() {
            0
        } else {
            let site = serde_json::from_str::<Site>(extra).ok();
            match sites.iter().position(|v| Some(*v) == site) {
                Some(k) => k,
                None => return (None, String::new()),
            }
        };
        let Some(&site) = sites.get(index) else {
            return (None, String::new());
        };
        let i = self.w.areas[a].province;
        let mut name = site.name().to_owned();
        let mut s = String::new();
        let mut removable = true;
        match site {
            Site::Plot(slot, b) => {
                name = format!("{name} · {}", t!("camp.grade", b.level));
                let details = format!("site-details:{a}:{slot}");
                let offer = |picture: &str, action, task, label: &str, class: &str| {
                    let err = self.g.plan(i, task).err();
                    let ready = err.is_none();
                    let note = err.unwrap_or_else(|| self.quote_label(i, task));
                    let cmd = self.manage(a, site, action);
                    picture_row(picture, &cmd, label, &note, class, ready)
                };
                let camp = &self.g.camps[i];
                let mut jobs = (0..camp.queue.len())
                    .filter(|&k| camp.queue[k].task.site() == Some(slot))
                    .peekable();
                removable = jobs.peek().is_none();
                // The page of the building can finish or cancel them.
                for k in jobs {
                    let label = camp.queue[k].task.label(camp, self.g.scale);
                    let left = t!("time.left", duration(camp.eta(k)));
                    s += &row("clock", &details, &label, &left, "", true)
                }
                if let Some(u) = b.kind.unit() {
                    let train = |u: usize, action, task| {
                        let label = t!("camp.train", unit(u));
                        offer(&barracks::model(MODELS[u]), action, task, &label, "recruit")
                    };
                    write!(s, "<h3>{}</h3>", t!("barracks.new_units")).unwrap();
                    s += &train(u, SiteAction::Train, Task::Train(slot));
                    if let Some(u) = b.kind.specialist()
                        && self.trains(self.g.region, u)
                    {
                        s += &train(u, SiteAction::Special, Task::Special(slot))
                    }
                    write!(s, "<h3>{}</h3>", t!("barracks.better_building")).unwrap()
                }
                let label = t!("barracks.upgrade");
                s += &offer(
                    &icon("star"),
                    SiteAction::Upgrade,
                    Task::Improve(slot),
                    label,
                    "",
                );
                let note = barracks::purpose(b.kind, self.g.scale);
                s += &row("search", &details, t!("selection.details"), &note, "", true);
            }
            // Region leads there with its button to build.
            _ if self.layer == TROOPS => {
                let cmd = format!("inspect-node:{a}");
                s += &row("shield", &cmd, t!("selection.defenses"), "", "", true)
            }
            _ => (),
        }
        let key = serde_json::to_string(&site).unwrap();
        s += &row(
            "close",
            &format!("orders:confirm:{a}:{key}"),
            t!("barracks.demolish"),
            t!("selection.no_refund"),
            "attack",
            removable,
        );
        if sites.len() > 1 {
            let next = sites[(index + 1) % sites.len()];
            let cmd = format!("orders:node:{a}:{}", serde_json::to_string(&next).unwrap());
            let count = t!("word.of", index + 1, sites.len());
            let label = format!("{} · {}", t!("selection.next"), next.name());
            s += &row("right", &cmd, &label, &count, "", true)
        }
        (Some(name), s)
    }
    fn confirm_demolition(&self, a: usize, extra: &str) -> String {
        let site = serde_json::from_str::<Site>(extra).ok();
        let Some(site) = site.filter(|s| self.g.sites_at(&self.w, a).contains(s)) else {
            return String::new();
        };
        let keep = format!("orders:node:{a}:{extra}");
        let rows = row(
            "close",
            &self.manage(a, site, SiteAction::Demolish),
            t!("barracks.demolish"),
            t!("selection.no_refund"),
            "attack",
            true,
        ) + &row("shield", &keep, t!("barracks.keep"), "", "", true);
        let title = t!("selection.demolish", site.name());
        sheet("alert", &title, &t!("selection.junction", a), &rows)
    }
    /// The orders of the list that no click on the map gives.
    pub fn menu_order(&mut self, cmd: &str, data: &str) {
        let mut ids = data.split(':').map(|n| n.parse::<usize>());
        let Some(Ok(to)) = ids.next() else { return };
        match cmd {
            "sortie" => {
                if let Some(Ok(a)) = ids.next()
                    && self.w.stop(a)
                    && self.g.owns(to)
                {
                    self.sortie(to, a)
                }
            }
            "attack-now" => self.order_to(to, Some(true)),
            "move-now" => self.order_to(to, Some(false)),
            "divert" => {
                self.steering = true;
                self.order_to(to, Some(data.ends_with(":attack")))
            }
            "half-now" => {
                let men = count(self.force).div_ceil(2);
                self.force = resize(self.force, men);
                self.order_to(to, Some(false))
            }
            "enough-now" => {
                let attack = Some(true);
                let plan = self.source().and_then(|s| self.plan_from(s, to, attack));
                if let Some(army) = plan.and_then(|p| self.just_enough(&p)) {
                    self.force = army
                }
                self.order_to(to, attack)
            }
            _ => (),
        }
    }
}
/// The dialog around a list of orders.
fn sheet(k: &str, title: &str, detail: &str, rows: &str) -> String {
    let cancel = t!("word.cancel");
    let close = format!(
        "<button class='only' data-close-orders title='{cancel}' aria-label='{cancel}'>{}</button>",
        icon("close")
    );
    super::command::caption(k, title, detail, &close)
        + &format!(
            "<div class='orders'>{rows}</div><button class='secondary' data-close-orders>{cancel}</button>"
        )
}
