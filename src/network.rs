//! Road nodes use the existing area IDs. A military outpost can be occupied independently of its province.
use crate::{
    camp::{Army, MAX_STOCK, count, keep_foot, resize},
    catalog::{Development, Item, Stock, good, item},
    coalitions::Coalition,
    game::{Game, Mission, Order},
    geo::World,
    logistics::Commerce,
    warehouse::MAX_TRUCKS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub type Result<T = ()> = std::result::Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Network {
    pub regions: [Development; 20],
    pub nodes: BTreeMap<usize, Node>,
    pub coalitions: Vec<Coalition>,
    pub commerce: Commerce,
    #[serde(default)]
    pub spies: Vec<crate::espionage::Assignment>,
    pub serial: u32,
}
impl Network {
    pub fn key(&mut self) -> u32 {
        self.serial += 1;
        self.serial
    }
    pub fn next(&self) -> Option<i64> {
        self.spies
            .iter()
            .map(|m| m.end)
            .chain(
                self.nodes
                    .values()
                    .filter_map(|n| Some(n.job.as_ref()?.end)),
            )
            .chain(self.commerce.next())
            .min()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Node {
    pub province: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occupier: Option<usize>,
    #[serde(deserialize_with = "crate::camp::roll_call")]
    pub army: Army,
    pub barricade: bool,
    pub trap: bool,
    /// Only the main town of a province has one, with its trucks.
    pub warehouse: bool,
    #[serde(default)]
    pub trucks: u32,
    pub stock: Stock,
    pub job: Option<Construction>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Construction {
    pub key: u32,
    pub id: String,
    pub end: i64,
    pub start: i64,
    pub paid: Item,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Site {
    Plot(usize, crate::camp::Building),
    Warehouse,
    Barricade,
    Trap,
    Market,
    Fountains,
}
impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::Plot(_, b) => b.kind.name(),
            Self::Warehouse => t!("site.warehouse"),
            Self::Barricade => t!("site.barricade"),
            Self::Trap => t!("site.trap"),
            Self::Market => t!("site.market_hall"),
            Self::Fountains => t!("site.public_fountains"),
        }
    }
    pub fn model(self) -> &'static str {
        match self {
            Self::Plot(_, b) => b.kind.model(),
            Self::Warehouse => "warehouse",
            Self::Barricade => "barricade",
            Self::Trap => "trap",
            Self::Market => "bank",
            Self::Fountains => "fountain",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SiteAction {
    Train,
    /// Train the building's weather specialists.
    Special,
    Upgrade,
    Demolish,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RoadOrder {
    Manage {
        area: usize,
        site: Site,
        action: SiteAction,
    },
    Civic {
        area: usize,
        kind: crate::field::Project,
    },
    Build(usize, String),
    Place {
        area: usize,
        plot: usize,
        kind: crate::camp::Kind,
    },
    Cancel(usize, u32),
    Rush(usize, u32),
    March {
        from: usize,
        to: usize,
        #[serde(deserialize_with = "crate::camp::roll_call")]
        army: Army,
        attack: bool,
        /// Cross closed areas anyway. Their owners turn hostile at dispatch.
        #[serde(default)]
        trespass: bool,
    },
}
impl World {
    pub fn junction(&self, a: usize) -> bool {
        self.areas.get(a).is_some_and(|x| {
            x.ground == crate::areas::Ground::Land
                && a != self.depot(x.province)
                && x.roads.len() >= 2
        })
    }
    pub fn deposit(&self, a: usize) -> Option<usize> {
        if !self.junction(a) {
            return None;
        }
        [
            Some(3),
            Some(4),
            Some(5),
            None,
            Some(1),
            Some(6),
            Some(7),
            None,
        ][a % 8]
    }
}
impl Game {
    pub fn military_owner(&self, w: &World, a: usize) -> usize {
        self.network
            .nodes
            .get(&a)
            .and_then(|n| n.occupier)
            .unwrap_or_else(|| self.area_owner(w, a))
    }
    pub(crate) fn station(&mut self, w: &World, a: usize, r: usize, army: Army) {
        let i = w.areas[a].province;
        let node = self.network.nodes.entry(a).or_default();
        node.province = i;
        node.occupier = (self.provinces[i].owner != r).then_some(r);
        for (v, n) in node.army.iter_mut().zip(army) {
            *v += n
        }
    }
    pub fn at_node(&self, w: &World, a: usize) -> Army {
        if w.junction(a) {
            self.network
                .nodes
                .get(&a)
                .map_or(Army::default(), |n| n.army)
        } else {
            self.camps[w.areas[a].province].army
        }
    }
    pub fn controls_site(&self, w: &World, a: usize) -> bool {
        w.junction(a) && self.owns(w.areas[a].province) && self.military_owner(w, a) == self.region
    }
    pub fn sites_at(&self, w: &World, a: usize) -> Vec<Site> {
        let i = w.areas[a].province;
        let camp = &self.camps[i];
        let mut sites = Vec::new();
        for (slot, &area) in camp.sites.iter().enumerate() {
            if area == Some(a)
                && let Some(b) = camp.plots[slot]
            {
                sites.push(Site::Plot(slot, b))
            }
        }
        if let Some(n) = self.network.nodes.get(&a) {
            if n.warehouse {
                sites.push(Site::Warehouse)
            }
            if n.barricade {
                sites.push(Site::Barricade)
            }
            if n.trap {
                sites.push(Site::Trap)
            }
        }
        let c = &self.provinces[i].civic;
        if c.market && c.sites[0] == Some(a) {
            sites.push(Site::Market)
        }
        if c.water && c.sites[1] == Some(a) {
            sites.push(Site::Fountains)
        }
        sites
    }
    fn manage_site(&mut self, w: &World, a: usize, site: Site, action: SiteAction) -> Result {
        use crate::camp::Task;
        // The player can leave a wheel open while another order finishes.
        if !(self.controls_site(w, a) || self.holds_town(w, a))
            || !self.sites_at(w, a).contains(&site)
        {
            return Err(t!("network.structure_changed_select_again").into());
        }
        let i = w.areas[a].province;
        match (site, action) {
            (Site::Plot(slot, _), SiteAction::Train) => {
                return self.enqueue(w, i, Task::Train(slot));
            }
            (Site::Plot(slot, _), SiteAction::Special) => {
                return self.enqueue(w, i, Task::Special(slot));
            }
            (Site::Plot(slot, _), SiteAction::Upgrade) => {
                return self.enqueue(w, i, Task::Improve(slot));
            }
            (_, SiteAction::Demolish) => (),
            _ => return Err(t!("network.unavailable_structure").into()),
        }
        match site {
            Site::Plot(slot, _) => self.clear_plot(i, slot)?,
            Site::Market | Site::Fountains => {
                let c = &mut self.provinces[i].civic;
                if site == Site::Market {
                    c.market = false;
                    c.sites[0] = None;
                } else {
                    c.water = false;
                    c.sites[1] = None;
                }
            }
            Site::Trap | Site::Warehouse | Site::Barricade => {
                let out = self.trucks_out(i);
                let n = self.network.nodes.get_mut(&a).unwrap();
                match site {
                    Site::Warehouse => {
                        let c = &self.network.commerce;
                        let ours = |x: usize| w.areas[x].province == i;
                        if out > 0
                            || n.job.is_some()
                            || n.stock.iter().any(|&v| v > 0)
                            || c.loads.iter().any(|l| ours(l.from) || ours(l.terms.to))
                            || c.offers.iter().any(|o| o.to == a)
                            || c.routes.iter().any(|s| s.from == a)
                        {
                            return Err(t!("network.empty_warehouse_finish_all").into());
                        }
                        n.warehouse = false;
                        n.trucks = 0;
                    }
                    Site::Trap => n.trap = false,
                    _ => n.barricade = false,
                }
            }
        }
        self.note(
            "flag",
            t!("network.demolished_at", site.name(), w.areas[a].name, a),
            Some(i),
        );
        Ok(())
    }
    pub fn node_plan(&self, w: &World, a: usize, id: &str) -> Result<Item> {
        let stored = matches!(id, "warehouse" | "truck");
        if stored && !self.holds_town(w, a) {
            return Err(t!("network.warehouses_stand_only_capital").into());
        }
        if !stored && !self.controls_site(w, a) {
            return Err(t!("network.select_road_intersection_you").into());
        }
        let n = self.network.nodes.get(&a);
        if n.is_some_and(|n| n.job.is_some()) {
            return Err(t!("harbor.construction_progress").into());
        }
        let placed = match id {
            "warehouse" => n.is_some_and(|n| n.warehouse),
            "barricade" => n.is_some_and(|n| n.barricade),
            "trap" => n.is_some_and(|n| n.trap),
            "truck" => match n {
                Some(n) if n.warehouse && n.trucks >= MAX_TRUCKS => {
                    return Err(t!("network.warehouse_keeps_trucks_at", MAX_TRUCKS));
                }
                Some(n) if n.warehouse => false,
                _ => return Err(t!("network.build_warehouse_first").into()),
            },
            _ => return Err(t!("network.unknown_road_structure").into()),
        };
        if placed {
            return Err(t!("harbor.already_built").into());
        }
        self.network.regions[self.region].check(id)?;
        let p = item(id);
        self.check_materials(w.areas[a].province, p)?;
        Ok(p)
    }
    pub fn check_materials(&self, i: usize, p: Item) -> Result {
        let r = self.region;
        if self.regions[r].gold < p.gold {
            return Err(t!("network.not_enough_treasury_gold").into());
        }
        for (k, v) in p.materials().into_iter().enumerate() {
            if self.available_stock(r, i, k) < v {
                return Err(t!("camp.need_more", good(k)));
            }
        }
        Ok(())
    }
    pub fn available_stock(&self, r: usize, i: usize, k: usize) -> i64 {
        if k < 3 {
            self.camps[i].stores[k] / 5
        } else {
            self.network.regions[r].reserve[k]
        }
    }
    pub fn take_stock(&mut self, r: usize, i: usize, k: usize, v: i64) {
        if k < 3 {
            self.camps[i].stores[k] -= v * 5
        } else {
            self.network.regions[r].reserve[k] -= v
        }
    }
    // Surplus refunds wait in the regional reserve even if the original province was lost.
    pub fn return_stock(&mut self, r: usize, i: usize, k: usize, mut v: i64) {
        if k < 3 && self.provinces[i].owner == r {
            let room = MAX_STOCK - self.trade.incoming(i)[k] - (self.camps[i].stores[k] + 4) / 5;
            let local = v.min(room.max(0));
            self.camps[i].stores[k] += local * 5;
            v -= local;
        }
        self.network.regions[r].reserve[k] += v
    }
    pub fn road_order(&mut self, w: &World, order: RoadOrder) -> Result {
        let r = self.region;
        let a = match &order {
            RoadOrder::Manage { area, site, action } => {
                return self.manage_site(w, *area, *site, *action);
            }
            RoadOrder::Civic { area, kind } => {
                if !self.controls_site(w, *area) || *kind == crate::field::Project::Relief {
                    return Err(t!("network.select_road_intersection_you").into());
                }
                let i = w.areas[*area].province;
                self.project(w, i, *kind)?;
                self.provinces[i].civic.sites[*kind as usize] = Some(*area);
                return Ok(());
            }
            RoadOrder::Place { area, plot, kind } => {
                if !self.controls_site(w, *area) {
                    return Err(t!("network.select_road_intersection_you").into());
                }
                let i = w.areas[*area].province;
                self.enqueue(w, i, crate::camp::Task::Build(*plot, *kind))?;
                self.camps[i].sites[*plot] = Some(*area);
                return Ok(());
            }
            RoadOrder::Build(a, _) | RoadOrder::Cancel(a, _) | RoadOrder::Rush(a, _) => *a,
            RoadOrder::March {
                from,
                to,
                army,
                attack,
                trespass,
            } => return self.road_march(w, [*from, *to], *army, *attack, *trespass),
        };
        if !(w.junction(a) || w.town(a)) || self.area_owner(w, a) != r {
            return Err(t!("network.select_own_town_or").into());
        }
        let i = w.areas[a].province;
        if let RoadOrder::Build(_, id) = order {
            let p = self.node_plan(w, a, &id)?;
            self.pay((p.gold, 0))?;
            for (k, v) in p.materials().into_iter().enumerate() {
                self.take_stock(r, i, k, v)
            }
            let end = self.now + self.network.regions[r].minutes(p.minutes, true);
            let key = self.network.key();
            let n = self.network.nodes.entry(a).or_default();
            n.province = i;
            n.job = Some(Construction {
                key,
                id,
                start: self.now,
                end,
                paid: p,
            });
        } else {
            let job = self
                .network
                .nodes
                .get(&a)
                .and_then(|n| n.job.clone())
                .ok_or(t!("harbor.construction_finished"))?;
            match order {
                RoadOrder::Rush(_, key) if key == job.key => {
                    self.spend_tokens(job.paid.rush_tokens)?;
                    self.finish_site(w, a);
                }
                RoadOrder::Cancel(_, key) if key == job.key => {
                    self.network.nodes.get_mut(&a).unwrap().job = None;
                    self.regions[r].gold =
                        (self.regions[r].gold + job.paid.gold).min(self.trade.gold_limit(r));
                    for (k, v) in job.paid.materials().into_iter().enumerate() {
                        self.return_stock(r, i, k, v / 2)
                    }
                }
                _ => return Err(t!("network.job_has_changed").into()),
            }
        }
        Ok(())
    }
    fn finish_site(&mut self, w: &World, a: usize) {
        let n = self.network.nodes.get_mut(&a).unwrap();
        let j = n.job.take().unwrap();
        let ready = match j.id.as_str() {
            "warehouse" => {
                n.warehouse = true;
                t!("network.warehouse_ready")
            }
            "barricade" => {
                n.barricade = true;
                t!("network.barricade_ready")
            }
            "truck" => {
                n.trucks += 1;
                t!("network.truck_ready")
            }
            _ => {
                n.trap = true;
                t!("network.trap_ready")
            }
        };
        let i = n.province;
        self.whisper(
            "flag",
            format!("{} · {}", w.areas[a].name, ready),
            Some(i),
            &[self.provinces[i].owner],
        )
    }
    /// The hover line and the committed order use identical stops and border rules.
    pub fn road_route(&self, w: &World, a: usize, b: usize) -> (crate::shipping::Trip, Vec<usize>) {
        let to = w.areas[b].province;
        let attack = self.military_owner(w, b) != self.region;
        let mut open = self.open_way(w, self.region, b);
        open[a] = true;
        let (mut trip, mut closed) = w.path(a, b, &open);
        if attack && b == w.depot(to) {
            trip = if w.areas[a].province == to {
                trip.prefix(w, 2)
            } else {
                w.border(&trip, to)
            };
            closed.retain(|x| trip.stops.contains(x));
        }
        (trip, closed)
    }
    pub(crate) fn road_march(
        &mut self,
        w: &World,
        [a, b]: [usize; 2],
        army: Army,
        attack: bool,
        trespass: bool,
    ) -> Result {
        let r = self.region;
        for node in [a, b] {
            if w.areas
                .get(node)
                .is_none_or(|x| !w.junction(node) && node != w.depot(x.province))
            {
                return Err(t!("network.choose_road_intersection_or").into());
            }
        }
        let (from, to) = (w.areas[a].province, w.areas[b].province);
        let defender = self.military_owner(w, b);
        if a == b || self.military_owner(w, a) != r || (defender != r) != attack {
            return Err(t!("network.review_origin_destination").into());
        }
        let mut remain = self.at_node(w, a);
        for (v, n) in remain.iter_mut().zip(army) {
            *v = v.checked_sub(n).ok_or(t!("network.insufficient_troops"))?
        }
        if count(army) == 0 {
            return Err(t!("network.choose_troops").into());
        }
        let kind = if attack {
            Mission::Attack
        } else {
            Mission::Transfer
        };
        if attack {
            self.hostility_check(r, defender)?
        } else if !w.junction(b) && self.room(to) < count(army) {
            return Err(t!("camp.garrison_full").into());
        }
        let (trip, closed) = self.road_route(w, a, b);
        if let Some((_, why)) = self.harbor_block(w, r, &trip, &closed) {
            return Err(why);
        }
        if !trespass && !closed.is_empty() {
            return Err(format!(
                "{} · {}",
                t!("logistics.passage_needed"),
                self.closure(w, &closed)
            ));
        }
        self.pay(self.scale.mission_cost(kind, count(army)))?;
        if attack || !closed.is_empty() {
            self.aggression(w, r, attack.then_some(defender), &closed, to)
        }
        if w.junction(a) {
            let n = self.network.nodes.get_mut(&a).unwrap();
            n.army = remain;
            if count(remain) == 0 {
                n.occupier = None;
            }
        } else {
            self.set_army(from, remain)
        }
        self.dispatch(
            w,
            [from, to],
            kind,
            army,
            Some(trip),
            w.junction(b).then_some(b),
        );
        Ok(())
    }
    pub(crate) fn road_arrival(&mut self, w: &World, o: &mut Order) -> bool {
        let Some(t) = &o.trip else { return false };
        let a = *t.stops.last().unwrap();
        // Old transfers encoded their endpoint only in the itinerary.
        let point = o.junction.is_some() || (o.kind == Mission::Transfer && w.junction(a));
        let owner = if point {
            self.military_owner(w, a)
        } else {
            self.area_owner(w, a)
        };
        if point
            && owner != o.region
            && (o.kind != Mission::Attack
                || o.defender != Some(owner)
                || self.hostility_check(o.region, owner).is_err())
        {
            self.retreat(o.region, o.from, o.army);
            self.whisper(
                "flag",
                t!("network.control_changed_at_troops", w.areas[a].name, a),
                Some(o.to),
                &[o.region],
            );
            return true;
        }
        if o.kind == Mission::Attack && owner != o.region && self.turned_away(w, o) {
            return true;
        }
        if owner != o.region
            && o.kind == Mission::Attack
            && self.hostility_check(o.region, owner).is_ok()
        {
            // Only a city order fights beyond the clicked endpoint.
            let invasion = if point { Vec::new() } else { w.invasion(a) };
            let mut seen = std::collections::BTreeSet::new();
            for stop in t
                .stops
                .iter()
                .copied()
                .chain(invasion)
                .filter(|&s| w.areas[s].province == o.to && seen.insert(s))
            {
                let Some(n) = self.network.nodes.get(&stop) else {
                    continue;
                };
                if self.military_owner(w, stop) != owner {
                    continue;
                }
                let (attack, defense) = self.skirmish(w, o.region, o.army, stop, n, self.now);
                let n = self.network.nodes.get_mut(&stop).unwrap();
                let losses = if n.trap {
                    n.trap = false;
                    1
                } else {
                    0
                };
                if o.men <= losses || attack <= defense {
                    self.record_to(
                        "shield",
                        t!("network.attack_stopped_at", w.areas[stop].name),
                        Some(o.to),
                        &[owner, o.region],
                    );
                    return true;
                }
                n.army = Army::default();
                n.occupier = None;
                n.barricade = false;
                o.men = (o.men - losses).saturating_sub(
                    (u64::from(o.men - losses) * u64::from(defense) / u64::from(attack)) as u32,
                );
                o.army = keep_foot(o.army, resize(o.army, o.men));
            }
        }
        if point {
            self.station(w, a, o.region, o.army);
            self.whisper(
                "shield",
                t!("network.units_stationed_at", o.men, w.areas[a].name, a),
                Some(o.to),
                &[o.region, owner],
            );
            return true;
        }
        false
    }
    pub fn road_troops(&self, i: usize) -> u32 {
        self.network
            .nodes
            .values()
            .filter(|n| n.province == i && n.occupier.is_none())
            .map(|n| count(n.army))
            .sum()
    }
    pub(crate) fn lost_nodes(&mut self, i: usize, old: usize) {
        // Intelligence on the former government cannot reveal the new owner's forces.
        self.network.spies.retain(|m| m.target != i);
        self.lose_trucks(i);
        for n in self.network.nodes.values_mut().filter(|n| n.province == i) {
            if n.occupier != Some(self.provinces[i].owner) {
                n.army = Army::default();
            }
            n.occupier = None;
            n.job = None;
            n.trap = false;
        }
        self.network.commerce.offers.retain(|o| o.province != i);
        if !self.active_region(old) {
            self.remove_membership(old)
        }
    }
    pub(crate) fn finish_network(&mut self, w: &World) {
        self.finish_spies(w);
        let ready: Vec<_> = self
            .network
            .nodes
            .iter()
            .filter(|(_, n)| n.job.as_ref().is_some_and(|j| j.end <= self.now))
            .map(|(&a, _)| a)
            .collect();
        for a in ready {
            self.finish_site(w, a)
        }
        if self.now % 1440 == 0 {
            self.dig(w);
            self.sell_surplus()
        }
        self.finish_commerce(w)
    }
    pub(crate) fn check_network(&self, w: &World) -> Result {
        if self.network.spies.iter().any(|m| {
            m.region >= 20 || m.owner >= 20 || m.target >= self.provinces.len() || m.end <= self.now
        }) || self.camps.iter().enumerate().any(|(i, c)| {
            c.sites
                .iter()
                .chain(self.provinces[i].civic.sites.iter())
                .flatten()
                .any(|&a| !w.junction(a) || w.areas[a].province != i)
        }) || self.network.nodes.iter().any(|(&a, n)| {
            // The garrison of a town is in its camp, so only the warehouse is here.
            let town = w.town(a);
            !(w.junction(a) || town)
                || w.areas[a].province != n.province
                || town && (n.barricade || n.trap || n.occupier.is_some() || count(n.army) > 0)
                || !town && n.warehouse
                || n.trucks > if n.warehouse { MAX_TRUCKS } else { 0 }
                || n.occupier.is_some_and(|r| {
                    r >= 20 || r == self.provinces[n.province].owner || count(n.army) == 0
                })
                || n.stock.iter().any(|&v| v < 0)
                || n.job.as_ref().is_some_and(|j| {
                    j.start > self.now
                        || j.end <= self.now
                        || match j.id.as_str() {
                            "warehouse" => !town,
                            "truck" => !n.warehouse || n.trucks >= MAX_TRUCKS,
                            "barricade" | "trap" => town,
                            _ => true,
                        }
                })
        }) || self.network.regions.iter().any(|d| {
            d.tokens < 0
                || d.reserve.iter().any(|&v| v < 0)
                || d.invested < 0
                || d.funding.values().any(|&v| !(0..=1_000_000).contains(&v))
        }) || self.network.coalitions.iter().any(|c| {
            c.members.is_empty()
                || c.members.len() > 5
                || c.members
                    .iter()
                    .chain(&c.invites)
                    .chain(&c.applications)
                    .any(|&r| r >= 20)
        }) {
            return Err("Invalid road network or coalition".into());
        }
        self.check_commerce(w)
    }
}
