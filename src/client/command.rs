//! Army orders on the map. Selected troops show the road to the place under the pointer. One
//! click moves them. An attack or a trespass asks once, on the card of the same army, which also
//! lets them go there without a fight. Whether they attack is the player's choice. Columns
//! on the road stay selectable, so every order can still be stopped or changed. The next click
//! adds a step to the chain: the troops go there from the place where they will be by then.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::{
    camp::{Battle, FOOT, SCHOOL, humans},
    chain::{MAX_STEPS, Outlook, Step},
    network::RoadOrder,
    peace::SLOW_PCT,
    shipping::Trip,
    weather::Weather,
};
use std::fmt::Write;

/// Troops that wait for an order: a force at rest in a local area, or a column on the road.
#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Place(usize),
    Column(u32),
    /// The same column once it has done everything it was told to.
    Next(u32),
    /// The besiegers of a province once it is theirs.
    Siege(usize),
}
impl Source {
    /// The order joins a chain and waits for the others.
    pub fn waits(self) -> bool {
        matches!(self, Self::Next(_) | Self::Siege(_))
    }
}
/// An order that has not been given yet. It follows the rules the host applies.
pub struct Plan {
    pub source: Source,
    pub to: usize,
    pub attack: bool,
    /// Whom the attack declares war on, and everybody who fights back.
    pub victims: Vec<usize>,
    pub foes: Vec<usize>,
    /// The attack lays siege to a city.
    pub siege: bool,
    /// The player or friends hold the place, so troops come and go.
    pub friendly: bool,
    pub army: Army,
    pub trip: Trip,
    pub closed: Vec<usize>,
    /// The harbor in the way, by province, and why it is closed to these troops.
    pub barred: Option<(usize, String)>,
    pub minutes: i64,
    /// The minute the troops leave. A step of a chain waits for the ones before it.
    pub start: i64,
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
    /// Where the selected force stands.
    pub fn origin(&self) -> usize {
        self.node.unwrap_or_else(|| self.w.depot(self.selected))
    }
    pub fn marching(&self) -> Option<&Order> {
        self.column.and_then(|id| self.g.order(id))
    }
    /// The troops that a click on the map commands now.
    pub fn source(&self) -> Option<Source> {
        if self.layer != TROOPS || !self.dialog.is_empty() || self.group.is_some() {
            return None;
        }
        if let Some(o) = self.marching() {
            let mine = o.region == self.g.region && o.kind.armed() && o.trip.is_some();
            return mine.then_some(if self.steering {
                Source::Column(o.id)
            } else {
                Source::Next(o.id)
            });
        }
        if let Some(i) = self.siege {
            let mine = self.g.siege(i, self.g.region);
            return mine.map(|_| Source::Siege(i));
        }
        (count(self.force) > 0 && self.controls_source()).then(|| Source::Place(self.origin()))
    }
    /// The steps that wait behind the order of these troops.
    pub fn steps(&self, source: Source) -> &[Step] {
        match source {
            Source::Column(id) | Source::Next(id) => self.g.order(id).map(|o| &o.then),
            Source::Siege(i) => self.g.siege(i, self.g.region).map(|s| &s.then),
            Source::Place(_) => None,
        }
        .map_or(&[], |v| v)
    }
    /// Where these troops will be after all of their steps, and what the map looks like then.
    pub fn outlook(&self, source: Source) -> Option<Outlook> {
        match source {
            Source::Column(id) | Source::Next(id) => {
                let o = self.g.order(id)?;
                Some(self.g.after_order(&self.w, o))
            }
            Source::Siege(i) => {
                let s = self.g.siege(i, self.g.region)?;
                Some(self.g.after_siege(&self.w, s))
            }
            Source::Place(_) => None,
        }
    }
    /// Whether the player or friends hold a place.
    fn friendly(&self, g: &Game, to: usize) -> bool {
        let holder = g.military_owner(&self.w, to);
        holder == g.region || g.friends(holder, g.region)
    }
    /// What a click on a place means. Troops attack strangers. To their own people, to friends
    /// and to whoever a treaty protects, they only go.
    fn strikes(&self, g: &Game, to: usize) -> bool {
        let holder = g.military_owner(&self.w, to);
        !self.friendly(g, to) && g.hostility_check(g.region, holder).is_ok()
    }
    /// The next step of a chain, from the place where the last one ends.
    fn plan_step(&self, source: Source, to: usize, attack: Option<bool>) -> Option<Plan> {
        let r = self.g.region;
        let army = match source {
            Source::Siege(i) => self.g.siege(i, r)?.army,
            Source::Next(id) => self.g.order(id)?.army,
            _ => return None,
        };
        let ahead = self.outlook(source)?;
        if ahead.here == to {
            return None;
        }
        let g = &ahead.game;
        let attack = attack.unwrap_or_else(|| self.strikes(g, to));
        let victims = g.victims(&self.w, to, r);
        if attack && victims.is_empty() {
            return None;
        }
        let g = &*g.facing(r, if attack { &victims } else { &[] });
        let (trip, closed) = g.next_road(&self.w, ahead.here, to, attack);
        Some(Plan {
            source,
            to,
            attack,
            victims,
            foes: g.opponents(&self.w, to, r),
            siege: attack && g.besieges(&self.w, to, r),
            friendly: self.friendly(g, to),
            army,
            barred: g.harbor_block(&self.w, r, &trip, &closed),
            minutes: g.journey(&self.w, r, &trip, army, 0.),
            start: g.now,
            trip,
            closed,
        })
    }
    /// An order for these troops. Without a word about an attack it is what a click means.
    pub fn plan_from(&self, source: Source, to: usize, attack: Option<bool>) -> Option<Plan> {
        if !self.w.stop(to) {
            return None;
        }
        if source.waits() {
            return self.plan_step(source, to, attack);
        }
        let g = &self.g;
        // Only an order says to attack the place where the troops stand.
        if attack != Some(true) && source == Source::Place(to) {
            return None;
        }
        let attack = attack.unwrap_or_else(|| self.strikes(g, to));
        let victims = g.victims(&self.w, to, g.region);
        if attack && victims.is_empty() {
            return None;
        }
        let g = &*g.facing(g.region, if attack { &victims } else { &[] });
        let (army, trip, closed, minutes) = match source {
            Source::Column(id) => {
                let o = g.order(id)?;
                if o.target(&self.w) == to && (o.kind == Mission::Attack) == attack {
                    return None;
                }
                let c = g.redirection(&self.w, o, to, attack)?;
                (o.army, c.trip, c.closed, c.end - g.now)
            }
            Source::Next(_) | Source::Siege(_) => return None,
            Source::Place(a) => {
                let army = if self.source() == Some(source) {
                    self.force
                } else {
                    g.troops_of(&self.w, a, g.region)
                };
                let (trip, closed) = g.road_route(&self.w, a, to, attack);
                let time = if a == to {
                    0
                } else {
                    g.journey(&self.w, g.region, &trip, army, 0.)
                };
                (army, trip, closed, time)
            }
        };
        let barred = g.harbor_block(&self.w, g.region, &trip, &closed);
        // The attack itself opens the land of its victim.
        let mut closed = closed;
        closed.retain(|&a| !attack || !victims.contains(&g.area_owner(&self.w, a)));
        (count(army) > 0).then(|| Plan {
            source,
            to,
            attack,
            victims,
            foes: g.opponents(&self.w, to, g.region),
            siege: attack && g.besieges(&self.w, to, g.region),
            friendly: self.friendly(g, to),
            army,
            trip,
            closed,
            barred,
            minutes,
            start: g.now,
        })
    }
    /// The order in review, or the one under the pointer.
    pub fn plan(&self) -> Option<Plan> {
        if self.layer != TROOPS || !self.dialog.is_empty() {
            return None;
        }
        match (self.target, self.aim) {
            (Some((to, attack)), _) => self.plan_from(self.source()?, to, Some(attack)),
            (_, Some((source, to))) => self.plan_from(source, to, None),
            _ => None,
        }
    }
    /// An attack waits on the card for its confirmation.
    pub fn planning(&self) -> bool {
        self.target.is_some()
    }
    /// A click on a destination. Friendly roads need no second look.
    pub fn command(&mut self, to: usize) {
        self.order_to(to, None)
    }
    /// Send the selected troops to a place, to attack it or only to be there.
    pub fn order_to(&mut self, to: usize, attack: Option<bool>) {
        self.aim = None;
        let Some(plan) = self.source().and_then(|s| self.plan_from(s, to, attack)) else {
            return;
        };
        if plan.source.waits() && self.steps(plan.source).len() == MAX_STEPS {
            return notice(&t!("orders.no_more_steps", MAX_STEPS));
        }
        if plan.attack || plan.barred.is_some() || !plan.closed.is_empty() {
            self.target = Some((to, plan.attack));
            self.redraw()
        } else {
            self.target = None;
            self.give(plan, false)
        }
    }
    fn give(&mut self, p: Plan, trespass: bool) {
        let trespass = trespass || p.attack;
        self.launched = !p.source.waits();
        let mut steps = self.steps(p.source).to_vec();
        steps.push(Step {
            to: p.to,
            attack: p.attack,
            trespass,
        });
        send(match p.source {
            Source::Next(id) => Command::Then(id, steps),
            Source::Siege(i) => Command::ThenSiege(i, steps),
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
    /// Take a step out of the chain of the selected troops.
    pub fn unstep(&mut self, k: usize) {
        let Some(source) = self.source() else { return };
        let mut steps = self.steps(source).to_vec();
        if k >= steps.len() {
            return;
        }
        steps.remove(k);
        match source {
            Source::Column(id) | Source::Next(id) => send(Command::Then(id, steps)),
            Source::Siege(i) => send(Command::ThenSiege(i, steps)),
            Source::Place(_) => (),
        }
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
    pub fn refusal(&self, p: &Plan) -> Option<String> {
        let g = &self.g;
        if p.attack {
            let mut checks = p.victims.iter().map(|&b| g.hostility_check(g.region, b));
            if let Some(why) = checks.find_map(|c| c.err()) {
                return Some(why);
            }
        }
        if let Some((_, why)) = &p.barred {
            return Some(why.clone());
        }
        // Gold and room can still come before a step begins.
        if p.source.waits() {
            return None;
        }
        if !p.attack
            && g.holds_town(&self.w, p.to)
            && g.room(self.w.areas[p.to].province) < count(p.army)
        {
            return Some(t!("command.garrison_full").into());
        }
        (self.price(p) > g.regions[g.region].gold).then(|| t!("game.not_enough_gold").into())
    }
    pub fn price(&self, p: &Plan) -> i64 {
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
        p.start + p.minutes
    }
    /// The smallest part of the army at hand that wins the city of the plan in review.
    pub fn just_enough(&self, p: &Plan) -> Option<Army> {
        if !p.siege {
            return None;
        }
        let province = self.w.areas[p.to].province;
        let army = self.available_units();
        self.theatre(p)
            .enough(self.g.region, army, province, self.arrival(p))
    }
    /// The campaign as the troops of a plan meet it, with the penalty for a broken peace.
    fn theatre(&self, p: &Plan) -> std::borrow::Cow<'_, Game> {
        let victims: &[usize] = if p.attack { &p.victims } else { &[] };
        self.g.facing(self.g.region, victims)
    }
    /// The battle an attack leads to, if the player can judge it.
    pub fn battle(&self, p: &Plan) -> Option<Battle> {
        if !p.attack || !self.sight.troops(p.to) {
            return None;
        }
        let g = &*self.theatre(p);
        let province = self.w.areas[p.to].province;
        if p.siege {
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
        if !p.siege {
            return None;
        }
        let entry = *p.trip.stops.last()?;
        if self.w.areas[entry].province != self.w.areas[p.to].province {
            return None;
        }
        // How long it takes depends on the garrison, so somebody has to see it.
        let time = if self.sight.troops(p.to) {
            let (g, when) = (self.theatre(p), self.arrival(p));
            g.siege_estimate_at(&self.w, g.region, entry, p.army, when)
        } else {
            None
        };
        Some((self.w.invasion(entry), time))
    }
    pub fn select_column(&mut self, id: u32) {
        let Some(o) = self.g.order(id) else { return };
        let (to, view) = (o.to, hud::view_of(o.kind));
        self.open("");
        self.deselect();
        self.layer = view;
        self.selected = to;
        self.column = Some(id);
        self.redraw()
    }
    /// Troops stay selected when they are done with an order: the column as the siege it opened
    /// or as the force that rests where it arrived, and besiegers as the column that goes on.
    pub fn keep_command(&mut self, bound: Option<Order>, camp: Option<u32>) {
        let r = self.g.region;
        if let Some(o) = bound.filter(|o| o.region == r && o.kind.armed()) {
            if self.column != Some(o.id) || self.g.order(o.id).is_some() {
                return;
            }
            let to = o.target(&self.w);
            self.column = None;
            if self.g.siege(o.to, r).is_some() {
                self.siege = Some(o.to)
            } else if self.dialog.is_empty() {
                // They may stand on the land of others.
                let here = self.g.troops_of(&self.w, to, r);
                self.selected = o.to;
                self.node = self.w.junction(to).then_some(to);
                self.force = std::array::from_fn(|u| o.army[u].min(here[u]))
            }
        } else if let Some(id) = camp.filter(|&id| id != 0)
            && self.g.order(id).is_some()
        {
            self.siege = None;
            self.column = Some(id)
        }
    }
    pub fn select_siege(&mut self, province: usize) {
        if self.g.sieges.iter().any(|s| s.province == province) {
            self.open("");
            self.deselect();
            self.layer = TROOPS;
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
        (self.layer == TROOPS && count(self.force) > 0 && self.controls_source())
            .then(|| self.army_card())
    }
    fn army_card(&self) -> String {
        let army = self.available_units();
        let here = self.origin();
        // Troops on the land of others can turn against it where they stand.
        let strike = (self.plan_from(Source::Place(here), here, Some(true)))
            .filter(|p| self.refusal(p).is_none())
            .map(|_| {
                format!(
                    "<button data-action='attack-now:{here}'>{}</button>",
                    t!("command.attack")
                )
            });
        head(
            "shield",
            self.place(here),
            &format!(
                "<span id='chosen'>{}</span> {}",
                t!("word.of", count(self.force), count(army)),
                t!("command.troops")
            ),
        ) + &self.steppers()
            + &format!(
                "<div class='oprow'><small>{} · {}</small>",
                t!("command.choose_where_they_go"),
                t!("command.hold_for_more")
            )
            + &self.shares(false)
            + &strike.unwrap_or_default()
            + "</div>"
    }
    /// One column a branch: its model, and how many of them go.
    fn steppers(&self) -> String {
        let army = self.available_units();
        let mut s = String::from("<div class='unit-steps'>");
        for (u, n) in army.into_iter().enumerate().filter(|(_, n)| *n > 0) {
            let v = self.force[u];
            let name = unit(u);
            write!(s, "<div class='unit-step' title='{} · {}'>{}<label for='amount{u}'>{name}</label><button aria-label='{}' data-action='choose:{u}:{}'>−</button><input id='amount{u}' data-live='amount{u}' value='{v}' type='number' min='0' max='{n}'><button aria-label='{}' data-action='choose:{u}:{}'>+</button></div>", t!("camp.lv", name, self.g.levels[self.g.region][SCHOOL[u]]), t!("camp.ready", n), barracks::model(MODELS[u]), t!("command.remove", name), v.saturating_sub(1), t!("command.add", name), v+1).unwrap()
        }
        s + "</div>"
    }
    /// Shortcuts for the usual shares of the army at hand.
    fn shares(&self, suggest: bool) -> String {
        let all = count(self.available_units());
        let mut s = String::new();
        if suggest {
            s += &format!(
                "<button data-action='suggest'>{}</button>",
                t!("command.just_enough_win")
            )
        }
        if all > 1 && !self.planning() {
            s += &format!(
                "<button data-action='portion:50'>{}</button>",
                t!("command.half")
            )
        }
        if count(self.force) < all {
            s += &format!(
                "<button data-action='portion:100'>{}</button>",
                t!("command.all")
            )
        }
        s
    }
    /// One look before a conflict starts: the odds, the time, the price and who objects.
    fn order_card(&self, p: &Plan) -> String {
        let g = &self.g;
        let victim = p.victims.first().copied().filter(|_| p.attack);
        let verb = match (p.source.waits(), p.attack) {
            (false, true) => t!("command.attack"),
            (false, false) => t!("command.march"),
            (true, true) => t!("command.then_attack"),
            (true, false) => t!("command.then_march"),
        };
        let mut when = vec![];
        if p.trip.stops.len() > 1 {
            when.push(t!("command.there", duration(self.arrival(p) - g.now)))
        }
        if let Some((_, Some(m))) = self.conquest(p) {
            when.push(t!("command.falls_after", duration(m)))
        }
        let when = if when.is_empty() {
            String::new()
        } else {
            format!("{} {}", icon("clock"), when.join(" · "))
        };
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
                    t!("command.nobody_defends").into()
                } else if b.won() {
                    t!("command.you_win_lose", number((men - left) as i64), men)
                } else {
                    t!("command.you_lose_battle").into()
                }
            )
            .unwrap()
        } else if p.attack {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("command.unknown_defenders_bring_troops")
            )
        }
        s += &self.weather_note(p);
        let city = p.siege;
        if city && !lost && humans(p.army) == 0 {
            s += &format!(
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("command.vehicles_cannot_take_city"),
                t!("command.they_can_beat_its")
            )
        }
        if let Source::Place(_) = p.source {
            s += &self.steppers();
            let enough = (city && self.sight.troops(p.to)).then(|| self.just_enough(p));
            let shares = self.shares(matches!(enough, Some(Some(army)) if army != self.force));
            if lost && enough == Some(None) {
                s += &format!("<p class='tip'>{}</p>", t!("command.even_all_them_would"))
            } else if !shares.is_empty() {
                write!(s, "<div class='oprow'>{shares}</div>").unwrap()
            }
        }
        if p.attack {
            for &b in &p.victims {
                s += &self.war_note(b)
            }
            s += &self.beside_note(p);
            s += &self.peace_note(&p.victims)
        }
        s += &self.objections(victim, &p.closed);
        let refusal = self.refusal(p);
        if let Some(why) = &refusal {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        }
        let wall = g.neutral_wall(&self.w, g.region, &p.closed);
        if g.neutral_block(&self.w, &p.closed).is_some() {
            // Nothing opens the roads of a neutral country.
        } else if let Some((i, _)) = p.barred.as_ref().filter(|_| wall.is_none()) {
            write!(
                s,
                "<div class='oprow'>{}</div>",
                button(
                    &format!("building:port:{i}"),
                    "anchor",
                    &t!("harbor.port_of", self.w.places[*i].city()),
                    "secondary"
                )
            )
            .unwrap()
        } else if !p.closed.is_empty() {
            let offers = self.offers(&p.closed);
            if p.attack {
                write!(
                    s,
                    "<details class='stops'><summary>{}</summary>{offers}</details>",
                    t!("command.road_closed_ask_passage")
                )
                .unwrap()
            } else {
                s += &format!("<p class='tip'>{}</p>", t!("command.road_closed_you"));
                s += &offers
            }
        }
        let price = match self.price(p) {
            0 => String::new(),
            n => format!(" · {}", t!("treaty.gold", n)),
        };
        let (action, label) = if !p.closed.is_empty() {
            (
                "trespass",
                if p.attack {
                    format!("{}{price}", t!("command.attack_anyway"))
                } else {
                    t!("command.cross_anyway").into()
                },
            )
        } else if p.attack {
            ("launch", format!("{}{price}", t!("command.attack")))
        } else {
            ("launch", t!("command.march_2").into())
        };
        let label = if p.source.waits() && p.closed.is_empty() {
            format!("{}{price}", t!("command.add_step"))
        } else {
            label
        };
        write!(
            s,
            "<div class='duo'><button class='secondary' data-action='call-off'>{}</button><button class='danger' data-action='{action}' {}>{label}</button></div>",
            t!("word.cancel"),
            if refusal.is_some() { "disabled" } else { "" }
        )
        .unwrap();
        // The same place without a fight.
        if p.attack && p.source != Source::Place(p.to) {
            write!(
                s,
                "<button class='secondary peaceful' data-action='move-now:{}'>{}{}</button>",
                p.to,
                icon("flag"),
                t!("command.move_only")
            )
            .unwrap()
        }
        s
    }
    /// Who else defends the place of an attack, and goes to war over it.
    fn beside_note(&self, p: &Plan) -> String {
        let others = p.foes.iter().filter(|b| !p.victims.contains(b));
        let names: Vec<_> = others.map(|&b| REGIONS[b]).collect();
        if names.is_empty() {
            return String::new();
        }
        format!(
            "<p class='shortage'>{}</p>",
            t!("command.defended_by", names.join(", "))
        )
    }
    /// The weather on arrival and what it does to the march and the attack, if anything.
    fn weather_note(&self, p: &Plan) -> String {
        let g = &self.g;
        let sky = g.weather_on(&self.w, p.to, self.arrival(p));
        let mut effects = vec![];
        if let Source::Place(_) = p.source {
            let fair = g.march_time(g.region, g.rules.marching(&p.trip), p.army);
            let fair = self.theatre(p).delayed(g.region, g.now, fair, SLOW_PCT);
            match p.minutes - fair {
                0 => (),
                n if n > 0 => effects.push(t!("command.way_takes_longer", duration(n))),
                n => effects.push(t!("command.way_takes_less", duration(-n))),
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
                effects.push(t!("command.attack_2", super::sky::shift(change)))
            }
        }
        if effects.is_empty() {
            return String::new();
        }
        format!(
            "<p class='tip sky'>{}<span><b>{}</b> · {}</span></p>",
            icon(super::sky::ICONS[sky as usize]),
            t!("command.arrival", sky.name()),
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
            "<p class='shortage'><b>{}</b>",
            t!("command.declares_war", REGIONS[b])
        );
        if !allies.is_empty() {
            let names: Vec<_> = allies.iter().map(|&c| REGIONS[c]).collect();
            write!(s, " {}", t!("command.will_join_them", names.join(", "))).unwrap()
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
        let mut s = String::from(&format!(
            "<div class='chips' aria-label='{}'>",
            t!("command.relations_after_order")
        ));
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
            Mission::Attack => t!("command.attacking", to),
            _ if o.region == self.g.region && self.halted(o) => t!("command.halting_at", to),
            Mission::Transfer => t!("command.marching", to),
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
                format!("{} {}", icon("clock"), t!("time.left", left))
            } else {
                format!("{} · {}", REGIONS[o.region], t!("time.left", left))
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
            let (tip, label) = if self.steering {
                (t!("command.choose_new_target"), t!("word.cancel"))
            } else {
                (t!("command.choose_next_step"), t!("command.change_target"))
            };
            s += &self.chain_list(Source::Next(o.id), &self.errand(o));
            s += &format!("<p class='tip'>{tip}</p>");
            actions += &button("steer", "focus", label, "secondary")
        }
        if !halted {
            actions += &button(
                "halt",
                "stop",
                if o.undoable(g.now) {
                    t!("command.undo_order")
                } else if o.kind.armed() {
                    t!("command.stop")
                } else {
                    t!("command.call_back")
                },
                "danger",
            )
        }
        s + &format!("<div class='duo'>{actions}</div>")
    }
    /// What the troops do now and every step after it. A step can be taken out again.
    fn chain_list(&self, source: Source, now: &str) -> String {
        let steps = self.steps(source);
        let Some(ahead) = self.outlook(source).filter(|_| !steps.is_empty()) else {
            return String::new();
        };
        let mut s = format!("<ol class='chain'><li><i>1</i><b>{now}</b></li>");
        for (k, step) in steps.iter().enumerate() {
            let verb = if step.attack {
                t!("command.then_attack")
            } else {
                t!("command.then_march")
            };
            // The troops may be there already when their turn comes.
            let time = ahead.legs.iter().find(|l| l.index == k).map(|l| {
                let left = duration(l.end - self.g.now);
                format!("<small>{}</small>", t!("command.about", left))
            });
            write!(
                s,
                "<li class='{}'><i>{}</i><b>{verb} {}</b>{}{}</li>",
                if step.attack { "attack" } else { "" },
                k + 2,
                self.place(step.to),
                time.unwrap_or_default(),
                button(
                    &format!("unstep:{k}"),
                    "close",
                    t!("command.remove_step"),
                    "only"
                )
            )
            .unwrap()
        }
        s + "</ol>"
    }
    /// The icon, the title and the sides of a siege.
    pub fn siege_head(&self, s: &crate::siege::Siege) -> (&'static str, String, String) {
        let city = self.w.places[s.province].city();
        let sides = t!("command.against", REGIONS[s.region], REGIONS[s.defender]);
        if s.waiting() {
            let title = t!("command.vehicles_wait_outside", city);
            return (
                "shield",
                title,
                format!("{sides} · {}", t!("command.needs_troops_foot")),
            );
        }
        let (k, title) = if s.fighting {
            ("swords", t!("siege.battle", city))
        } else {
            let stage = t!("word.of", s.taken + 1, s.path.len());
            ("flag", format!("{} · {stage}", t!("command.taking", city)))
        };
        let left = duration(s.until - self.g.now);
        (k, title, format!("{sides} · {}", t!("time.left", left)))
    }
    fn siege_card(&self, i: usize) -> Option<String> {
        let g = &self.g;
        let s = g
            .siege(i, g.region)
            .or_else(|| g.sieges.iter().find(|s| s.province == i))?;
        let (k, title, detail) = self.siege_head(s);
        let mut out = head(k, &title, &detail);
        if s.waiting() {
            out += &format!(
                "<p class='tip'>{}</p>",
                t!("command.vehicles_cannot_take_city_2")
            )
        } else {
            out += &bar(s.progress(g.now))
        }
        out += &self.roll(s.army, s.region);
        if s.region == g.region {
            out += &self.chain_list(Source::Siege(i), &title);
            out += &format!(
                "<div class='oprow'><small>{}</small>{}</div>",
                t!("command.choose_next_step"),
                button("halt", "stop", t!("command.withdraw"), "danger")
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
                "<span title='{} · {}'>{}<b>{}</b></span>",
                t!("camp.lv", unit(u), self.g.levels[region][SCHOOL[u]]),
                if FOOT[u] {
                    t!("command.on_foot")
                } else {
                    t!("command.vehicle")
                },
                barracks::model(MODELS[u]),
                number(n as i64)
            )
            .unwrap()
        }
        s + "</div>"
    }
}
pub(super) fn head(k: &str, title: &str, detail: &str) -> String {
    let close = button("deselect", "close", t!("command.deselect_esc"), "only");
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
