//! Army orders on the map. Selected troops show the road to the place under the pointer. One
//! click moves them. An attack or a trespass asks once, on the card of the same army. Columns
//! on the road stay selectable, so every order can still be stopped or changed.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::{
    camp::{Battle, FOOT, SCHOOL, humans},
    network::RoadOrder,
    shipping::Trip,
    weather::Weather,
};
use std::fmt::Write;

/// Troops that wait for an order: a force at rest in a local area, or a column on the road.
#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Place(usize),
    Column(u32),
}
/// An order that has not been given yet. It follows the rules the host applies.
pub struct Plan {
    pub source: Source,
    pub to: usize,
    pub attack: bool,
    pub army: Army,
    pub trip: Trip,
    pub closed: Vec<usize>,
    /// The harbor in the way, by province, and why it is closed to these troops.
    pub barred: Option<(usize, String)>,
    pub minutes: i64,
}

impl App {
    /// The name players know a local area by.
    pub fn place(&self, a: usize) -> &str {
        let area = &self.w.areas[a];
        if a == self.w.depot(area.province) {
            self.w.places[area.province].city()
        } else {
            &area.name
        }
    }
    fn stop_exists(&self, a: usize) -> bool {
        self.w
            .areas
            .get(a)
            .is_some_and(|x| self.w.junction(a) || a == self.w.depot(x.province))
    }
    /// Where the selected force stands.
    pub fn origin(&self) -> usize {
        self.node.unwrap_or_else(|| self.w.depot(self.selected))
    }
    pub fn marching(&self) -> Option<&Order> {
        self.column.and_then(|id| self.g.order(id))
    }
    /// The troops that a click on the map commands now.
    pub fn source(&self) -> Option<Source> {
        if self.layer != 3 || !self.dialog.is_empty() || self.group.is_some() {
            return None;
        }
        if let Some(o) = self.marching() {
            return (self.steering
                && o.region == self.g.region
                && o.kind.armed()
                && o.trip.is_some())
            .then_some(Source::Column(o.id));
        }
        (count(self.force) > 0 && self.controls_source()).then(|| Source::Place(self.origin()))
    }
    pub fn plan_from(&self, source: Source, to: usize) -> Option<Plan> {
        if !self.stop_exists(to) {
            return None;
        }
        let g = &self.g;
        let attack = g.military_owner(&self.w, to) != g.region;
        let (army, trip, closed, minutes) = match source {
            Source::Column(id) => {
                let o = g.order(id)?;
                if o.target(&self.w) == to && (o.kind == Mission::Attack) == attack {
                    return None;
                }
                let c = g.redirection(&self.w, o, to)?;
                (o.army, c.trip, c.closed, c.end - g.now)
            }
            Source::Place(a) => {
                if a == to || g.military_owner(&self.w, a) != g.region {
                    return None;
                }
                let army = if self.source() == Some(source) {
                    self.force
                } else {
                    g.at_node(&self.w, a)
                };
                let (trip, closed) = g.road_route(&self.w, a, to);
                let time = g.journey(&self.w, g.region, &trip, army, 0.);
                (army, trip, closed, time)
            }
        };
        let barred = g.harbor_block(&self.w, g.region, &trip, &closed);
        // The attack itself opens the land of its victim.
        let victim = attack.then(|| g.military_owner(&self.w, to));
        let mut closed = closed;
        closed.retain(|&a| Some(g.area_owner(&self.w, a)) != victim);
        (count(army) > 0).then_some(Plan {
            source,
            to,
            attack,
            army,
            trip,
            closed,
            barred,
            minutes,
        })
    }
    /// The order in review, or the one under the pointer.
    pub fn plan(&self) -> Option<Plan> {
        if self.layer != 3 || !self.dialog.is_empty() {
            return None;
        }
        match (self.target, self.aim) {
            (Some(to), _) => self.plan_from(self.source()?, to),
            (_, Some((source, to))) => self.plan_from(source, to),
            _ => None,
        }
    }
    /// An attack waits on the card for its confirmation.
    pub fn planning(&self) -> bool {
        self.target.is_some()
    }
    /// A click on a destination. Friendly roads need no second look.
    pub fn command(&mut self, to: usize) {
        self.aim = None;
        let Some(plan) = self.source().and_then(|s| self.plan_from(s, to)) else {
            return;
        };
        if plan.attack || plan.barred.is_some() || !plan.closed.is_empty() {
            self.target = Some(to);
            self.redraw()
        } else {
            self.target = None;
            self.give(plan, false)
        }
    }
    fn give(&mut self, p: Plan, trespass: bool) {
        let trespass = trespass || p.attack;
        self.launched = true;
        send(match p.source {
            Source::Column(id) => Command::Redirect {
                id,
                to: p.to,
                attack: p.attack,
                trespass,
            },
            Source::Place(from) => Command::Junction(RoadOrder::March {
                from,
                to: p.to,
                army: p.army,
                attack: p.attack,
                trespass,
            }),
        })
    }
    /// Give the order in review. Crossing closed areas needs its own button.
    pub fn confirm(&mut self, trespass: bool) {
        if let Some(plan) = self.plan()
            && self.planning()
            && (trespass || plan.closed.is_empty())
            && self.refusal(&plan).is_none()
        {
            self.give(plan, trespass)
        }
    }
    /// Why the host would refuse an order, apart from closed roads.
    fn refusal(&self, p: &Plan) -> Option<String> {
        let g = &self.g;
        if let Some((_, why)) = &p.barred {
            return Some(why.clone());
        }
        if p.attack
            && let Err(why) = g.hostility_check(g.region, g.military_owner(&self.w, p.to))
        {
            return Some(why);
        }
        if !p.attack
            && !self.w.junction(p.to)
            && g.room(self.w.areas[p.to].province) < count(p.army)
        {
            return Some("The garrison is full".into());
        }
        (self.price(p) > g.regions[g.region].gold).then(|| "Not enough gold".into())
    }
    fn price(&self, p: &Plan) -> i64 {
        let supplied = matches!(p.source, Source::Column(id)
            if self.g.order(id).is_some_and(|o| o.kind == Mission::Attack));
        if p.attack && !supplied {
            let men = count(p.army);
            self.g.scale.mission_cost(Mission::Attack, men).0
        } else {
            0
        }
    }
    /// The minute a plan reaches its destination. Its battle is fought in the weather of then.
    fn arrival(&self, p: &Plan) -> i64 {
        self.g.now + p.minutes
    }
    /// The smallest part of the army at hand that wins the province of the plan in review.
    pub fn just_enough(&self, p: &Plan) -> Option<Army> {
        let province = self.w.areas[p.to].province;
        let army = self.available_units();
        self.g
            .enough(self.g.region, army, province, self.arrival(p))
    }
    /// The battle an attack leads to, if the player can judge it.
    pub fn battle(&self, p: &Plan) -> Option<Battle> {
        if !p.attack || !self.sight.troops(p.to) {
            return None;
        }
        let g = &self.g;
        let province = self.w.areas[p.to].province;
        if !self.w.junction(p.to) {
            return Some(g.battle_at(g.region, province, p.army, self.arrival(p)));
        }
        let node = g.network.nodes.get(&p.to);
        // Occupiers leave somebody behind. If nobody shows, the count is a secret.
        if node.is_some_and(|n| n.occupier.is_some() && count(n.army) == 0) {
            return None;
        }
        let empty = crate::network::Node {
            province,
            ..Default::default()
        };
        let node = node.unwrap_or(&empty);
        let when = self.arrival(p);
        let (attack, defense) = g.skirmish(&self.w, g.region, p.army, p.to, node, when);
        let men = count(p.army);
        let lost = (u64::from(men) * u64::from(defense) / u64::from(attack.max(1))) as u32;
        Some(Battle {
            attack,
            defense,
            survivors: resize(p.army, men.saturating_sub(lost)),
        })
    }
    /// The road an attack occupies from the border to the seat, and how long that takes.
    pub fn conquest(&self, p: &Plan) -> Option<(Vec<usize>, Option<i64>)> {
        if !p.attack || self.w.junction(p.to) {
            return None;
        }
        let entry = *p.trip.stops.last()?;
        if self.w.areas[entry].province != self.w.areas[p.to].province {
            return None;
        }
        // How long it takes depends on the garrison, so somebody has to see it.
        let time = if self.sight.troops(p.to) {
            let (g, when) = (&self.g, self.arrival(p));
            g.siege_estimate_at(&self.w, g.region, entry, p.army, when)
        } else {
            None
        };
        Some((self.w.invasion(entry), time))
    }
    pub fn select_column(&mut self, id: u32) {
        let Some(o) = self.g.order(id) else { return };
        let to = o.to;
        self.open("");
        self.deselect();
        self.layer = 3;
        self.selected = to;
        self.column = Some(id);
        self.steering = true;
        self.redraw()
    }
    pub fn select_siege(&mut self, province: usize) {
        if self.g.sieges.iter().any(|s| s.province == province) {
            self.open("");
            self.deselect();
            self.layer = 3;
            self.selected = province;
            self.siege = Some(province);
            self.redraw()
        }
    }
    /// Stop whatever is selected: a column, envoys or a siege.
    pub fn halt(&self) {
        let r = self.g.region;
        if let Some(o) = self.marching().filter(|o| o.region == r) {
            if !self.halted(o) {
                send(Command::Halt(o.id))
            }
        } else if let Some(i) = self.siege
            && self.g.siege(i, r).is_some()
        {
            send(Command::LiftSiege(i))
        }
    }
    /// Already on the way to the nearest place where it can stop.
    fn halted(&self, o: &Order) -> bool {
        o.kind == Mission::Transfer
            && self
                .g
                .halting(&self.w, o)
                .is_some_and(|c| Some(&c.trip) == o.trip.as_ref())
    }
    /// The small card at the bottom of the map for whatever marches, waits or fights.
    pub fn card(&self) -> Option<String> {
        if let Some(plan) = self.plan().filter(|_| self.planning()) {
            return Some(self.order_card(&plan));
        }
        if let Some(o) = self.marching() {
            return Some(self.column_card(o));
        }
        if let Some(i) = self.siege {
            return self.siege_card(i);
        }
        if let Some(b) = self.building {
            return self.building_card(b);
        }
        (self.layer == 3 && count(self.force) > 0 && self.controls_source())
            .then(|| self.army_card())
    }
    fn army_card(&self) -> String {
        let army = self.available_units();
        head(
            "shield",
            self.place(self.origin()),
            &format!(
                "<span id='chosen'>{} of {}</span> troops",
                count(self.force),
                count(army)
            ),
        ) + &self.steppers()
            + "<div class='oprow'><small>Choose where they go</small>"
            + &self.shares(false)
            + "</div>"
    }
    /// One column a branch: its model, and how many of them go.
    fn steppers(&self) -> String {
        let army = self.available_units();
        let mut s = String::from("<div class='unit-steps'>");
        for (u, n) in army.into_iter().enumerate().filter(|(_, n)| *n > 0) {
            let v = self.force[u];
            let name = UNITS[u];
            write!(s,"<div class='unit-step' title='{name} · Lv {} · {n} ready'>{}<label for='amount{u}'>{name}</label><button aria-label='Remove {name}' data-action='choose:{u}:{}'>−</button><input id='amount{u}' data-live='amount{u}' value='{v}' type='number' min='0' max='{n}'><button aria-label='Add {name}' data-action='choose:{u}:{}'>+</button></div>",self.g.levels[self.g.region][SCHOOL[u]],barracks::model(MODELS[u]),v.saturating_sub(1),v+1).unwrap()
        }
        s + "</div>"
    }
    /// Shortcuts for the usual shares of the army at hand.
    fn shares(&self, suggest: bool) -> String {
        let all = count(self.available_units());
        let mut s = String::new();
        if suggest {
            s += "<button data-action='suggest'>Just enough to win</button>"
        }
        if all > 1 && !self.planning() {
            s += "<button data-action='portion:50'>Half</button>"
        }
        if count(self.force) < all {
            s += "<button data-action='portion:100'>All</button>"
        }
        s
    }
    /// One look before a conflict starts: the odds, the time, the price and who objects.
    fn order_card(&self, p: &Plan) -> String {
        let g = &self.g;
        let victim = p.attack.then(|| g.military_owner(&self.w, p.to));
        let verb = if p.attack { "Attack" } else { "March to" };
        let mut when = format!("{} there in {}", icon("clock"), duration(p.minutes));
        if let Some((_, Some(m))) = self.conquest(p) {
            write!(when, " · falls after {}", duration(m)).unwrap()
        }
        let mut s = head(
            if p.attack { "swords" } else { "alert" },
            &format!("{verb} {}", self.place(p.to)),
            &when,
        );
        let mut lost = false;
        if let Some(b) = self.battle(p) {
            let men = count(p.army);
            let left = count(b.survivors);
            lost = !b.won();
            write!(
                s,
                "<div class='versus {}'><b>{}</b><div><i style='width:{}%'></i></div><b>{}</b><small>{}</small></div>",
                if b.won() { "win" } else { "lose" },
                number(b.attack as i64),
                u64::from(b.attack) * 100 / u64::from(b.attack + b.defense).max(1),
                number(b.defense as i64),
                if b.defense == 0 {
                    "Nobody defends it".into()
                } else if b.won() {
                    format!("You win and lose {} of {}", number((men - left) as i64), men)
                } else {
                    "You lose this battle".into()
                }
            )
            .unwrap()
        } else if p.attack {
            s += "<p class='tip'>Unknown defenders. Bring troops or a radar post closer, or send a spy to count them.</p>"
        }
        s += &self.weather_note(p);
        let city = p.attack && !self.w.junction(p.to);
        if city && !lost && humans(p.army) == 0 {
            s += "<p class='shortage'><b>Vehicles cannot take a city.</b> They can beat its defenders, then they wait for infantry or rangers.</p>"
        }
        if let Source::Place(_) = p.source {
            s += &self.steppers();
            let enough = (city && self.sight.troops(p.to)).then(|| self.just_enough(p));
            let shares = self.shares(matches!(enough, Some(Some(army)) if army != self.force));
            if lost && enough == Some(None) {
                s += "<p class='tip'>Even all of them would lose. Gather more troops first.</p>"
            } else if !shares.is_empty() {
                write!(s, "<div class='oprow'>{shares}</div>").unwrap()
            }
        }
        if let Some(b) = victim {
            s += &self.war_note(b)
        }
        s += &self.objections(victim, &p.closed);
        let refusal = self.refusal(p);
        if let Some(why) = &refusal {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        }
        if let Some((i, _)) = &p.barred {
            write!(
                s,
                "<div class='oprow'>{}</div>",
                button(
                    &format!("building:port:{i}"),
                    "anchor",
                    &format!("Port of {}", self.w.places[*i].city()),
                    "secondary"
                )
            )
            .unwrap()
        } else if !p.closed.is_empty() {
            let offers = self.offers(&p.closed);
            if p.attack {
                write!(
                    s,
                    "<details class='stops'><summary>The road is closed. Ask for passage</summary>{offers}</details>"
                )
                .unwrap()
            } else {
                s += "<p class='tip'>This road is closed to you.</p>";
                s += &offers
            }
        }
        let price = match self.price(p) {
            0 => String::new(),
            n => format!(" · {n} gold"),
        };
        let (action, label) = if !p.closed.is_empty() {
            (
                "trespass",
                if p.attack {
                    format!("Attack anyway{price}")
                } else {
                    "Cross anyway".into()
                },
            )
        } else if p.attack {
            ("launch", format!("Attack{price}"))
        } else {
            ("launch", "March".into())
        };
        write!(
            s,
            "<div class='duo'><button class='secondary' data-action='call-off'>Cancel</button><button class='danger' data-action='{action}' {}>{label}</button></div>",
            if refusal.is_some() { "disabled" } else { "" }
        )
        .unwrap();
        s
    }
    /// The weather on arrival and what it does to the march and the attack, if anything.
    fn weather_note(&self, p: &Plan) -> String {
        let g = &self.g;
        let sky = g.weather_on(&self.w, p.to, self.arrival(p));
        let mut effects = vec![];
        if let Source::Place(_) = p.source {
            let fair = g.march_time(g.region, g.rules.marching(&p.trip), p.army);
            match p.minutes - fair {
                0 => (),
                n if n > 0 => effects.push(format!("the way takes {} longer", duration(n))),
                n => effects.push(format!("the way takes {} less", duration(-n))),
            }
        }
        if p.attack {
            let points = |sky: Weather| -> u64 {
                p.army
                    .into_iter()
                    .zip(crate::camp::POWER)
                    .zip(sky.strength())
                    .map(|((n, power), pct)| u64::from(n) * power * pct)
                    .sum()
            };
            let fair = points(Weather::Clear).max(1);
            let change = (points(sky) * 100 / fair) as i64 - 100;
            if change != 0 {
                effects.push(format!("your attack is {}", super::sky::shift(change)))
            }
        }
        if effects.is_empty() {
            return String::new();
        }
        format!(
            "<p class='tip sky'>{}<span><b>{} on arrival</b> · {}</span></p>",
            icon(super::sky::ICONS[sky as usize]),
            sky.name(),
            effects.join(", ")
        )
    }
    /// The war an attack declares, in one line.
    pub(super) fn war_note(&self, b: usize) -> String {
        let g = &self.g;
        if g.diplomacy.at_war(g.region, b) || g.hostility_check(g.region, b).is_err() {
            return String::new();
        }
        let allies = g.war_allies(g.region, b);
        let mut s = format!(
            "<p class='shortage'><b>This declares war on {}.</b>",
            REGIONS[b]
        );
        if !allies.is_empty() {
            let names: Vec<_> = allies.iter().map(|&c| REGIONS[c]).collect();
            write!(s, " {} will join them.", names.join(", ")).unwrap()
        }
        s + "</p>"
    }
    /// Governments that think worse of the player afterwards.
    fn objections(&self, victim: Option<usize>, closed: &[usize]) -> String {
        let g = &self.g;
        let list = g.provocations(&self.w, g.region, victim, closed);
        if list.is_empty() {
            return String::new();
        }
        let mut s = String::from("<div class='chips' aria-label='Relations after this order'>");
        for (c, v, cause) in list {
            let old = g.diplomacy.opinion[c][g.region];
            write!(
                s,
                "<span title='{} · {} · {old:+} → {v:+}'>{}<b class='{}'>{:+}</b></span>",
                REGIONS[c],
                cause.label(),
                crest(c),
                if v < old { "negative" } else { "positive" },
                v - old
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// What a column or envoys are up to, and where.
    pub fn errand(&self, o: &Order) -> String {
        let to = self.place(o.target(&self.w));
        match o.kind {
            Mission::Attack => format!("Attacking {to}"),
            _ if o.region == self.g.region && self.halted(o) => format!("Halting at {to}"),
            Mission::Transfer => format!("Marching to {to}"),
            k => format!("{} · {to}", k.title()),
        }
    }
    fn column_card(&self, o: &Order) -> String {
        let g = &self.g;
        let own = o.region == g.region;
        let left = duration(o.end - g.now);
        let halted = own && self.halted(o);
        let mut s = head(
            o.kind.icon(),
            &self.errand(o),
            &if own {
                format!("{} {left} left", icon("clock"))
            } else {
                format!("{} · {left} left", REGIONS[o.region])
            },
        );
        s += &bar(o.progress(g.now));
        if o.kind.armed() {
            s += &self.roll(o.army, o.region)
        }
        if !own {
            return s;
        }
        let mut actions = String::new();
        if o.kind.armed() && o.trip.is_some() {
            if self.steering {
                actions += "<small>Choose where they go</small>"
            } else {
                actions += &button("steer", "focus", "Change target", "secondary")
            }
        }
        if !halted {
            actions += &button(
                "halt",
                "stop",
                if o.undoable(g.now) {
                    "Undo"
                } else if o.kind.armed() {
                    "Stop"
                } else {
                    "Call back"
                },
                "danger",
            )
        }
        let row = if self.steering { "oprow" } else { "duo" };
        s + &format!("<div class='{row}'>{actions}</div>")
    }
    /// The icon, the title and the sides of a siege.
    pub fn siege_head(&self, s: &crate::siege::Siege) -> (&'static str, String, String) {
        let city = self.w.places[s.province].city();
        let sides = format!("{} against {}", REGIONS[s.region], REGIONS[s.defender]);
        if s.waiting() {
            let title = format!("Vehicles wait outside {city}");
            return ("shield", title, format!("{sides} · needs troops on foot"));
        }
        let (k, title) = if s.fighting {
            ("swords", format!("Battle for {city}"))
        } else {
            let stage = format!("{} of {}", s.taken + 1, s.path.len());
            ("flag", format!("Taking {city} · {stage}"))
        };
        let left = duration(s.until - self.g.now);
        (k, title, format!("{sides} · {left} left"))
    }
    fn siege_card(&self, i: usize) -> Option<String> {
        let g = &self.g;
        let s = g
            .siege(i, g.region)
            .or_else(|| g.sieges.iter().find(|s| s.province == i))?;
        let (k, title, detail) = self.siege_head(s);
        let mut out = head(k, &title, &detail);
        if s.waiting() {
            out += "<p class='tip'>Vehicles cannot take a city. Send infantry or rangers here to occupy it.</p>"
        } else {
            out += &bar(s.progress(g.now))
        }
        out += &self.roll(s.army, s.region);
        if s.region == g.region {
            out += &format!(
                "<div class='oprow'><small></small>{}</div>",
                button("halt", "stop", "Withdraw", "danger")
            )
        }
        Some(out)
    }
    /// The branches of an army with their numbers.
    pub fn roll(&self, army: Army, region: usize) -> String {
        let mut s = String::from("<div class='roll'>");
        for (u, &n) in army.iter().enumerate().filter(|(_, n)| **n > 0) {
            write!(
                s,
                "<span title='{} · Lv {} · {}'>{}<b>{}</b></span>",
                UNITS[u],
                self.g.levels[region][SCHOOL[u]],
                if FOOT[u] { "on foot" } else { "vehicle" },
                barracks::model(MODELS[u]),
                number(n as i64)
            )
            .unwrap()
        }
        s + "</div>"
    }
}
pub(super) fn head(k: &str, title: &str, detail: &str) -> String {
    let close = button("deselect", "close", "Deselect (Esc)", "only");
    caption(k, title, detail, &close)
}
pub(super) fn caption(k: &str, title: &str, detail: &str, tail: &str) -> String {
    format!(
        "<header>{}<div><b>{title}</b><small>{detail}</small></div>{tail}</header>",
        icon(k)
    )
}
fn bar(progress: f32) -> String {
    format!(
        "<div class='track'><i style='width:{}%'></i></div>",
        (progress * 100.) as u32
    )
}
