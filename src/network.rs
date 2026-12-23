//! Road nodes use the existing area IDs. Control always follows the province.
use crate::{
    camp::{Army, MAX_STOCK, count, resize, strength},
    catalog::{Development, GOODS, Item, PRICES, Stock, item},
    coalitions::Coalition,
    game::{Game, Mission, Order},
    geo::World,
    logistics::Commerce,
    passage::Travel,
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
    pub army: Army,
    pub barricade: bool,
    pub trap: bool,
    pub warehouse: bool,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RoadOrder {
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
        army: Army,
        attack: bool,
    },
}
impl World {
    pub fn junction(&self, a: usize) -> bool {
        self.areas
            .get(a)
            .is_some_and(|x| a != self.depot(x.province) && x.roads.len() >= 2)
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
    pub fn at_node(&self, w: &World, a: usize) -> Army {
        if w.junction(a) {
            self.network.nodes.get(&a).map_or([0; 3], |n| n.army)
        } else {
            self.camps[w.areas[a].province].army
        }
    }
    pub fn node_plan(&self, w: &World, a: usize, id: &str) -> Result<Item> {
        if !w.junction(a) || self.area_owner(w, a) != self.region {
            return Err("Select a road intersection you control".into());
        }
        let n = self.network.nodes.get(&a);
        if n.is_some_and(|n| n.job.is_some()) {
            return Err("Construction in progress".into());
        }
        let placed = match id {
            "warehouse" => n.is_some_and(|n| n.warehouse),
            "barricade" => n.is_some_and(|n| n.barricade),
            "trap" => n.is_some_and(|n| n.trap),
            _ => return Err("Unknown road structure".into()),
        };
        if placed {
            return Err("Already built".into());
        }
        self.network.regions[self.region].check(id)?;
        let p = item(id);
        self.check_materials(w.areas[a].province, p)?;
        Ok(p)
    }
    pub fn check_materials(&self, i: usize, p: Item) -> Result {
        let r = self.region;
        if self.regions[r].gold < p.gold {
            return Err("Not enough treasury gold".into());
        }
        for (k, v) in p.materials().into_iter().enumerate() {
            if self.available_stock(r, i, k) < v {
                return Err(format!("Need more {}", GOODS[k]));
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
            RoadOrder::Civic { area, kind } => {
                if !w.junction(*area)
                    || self.area_owner(w, *area) != r
                    || *kind == crate::field::Project::Relief
                {
                    return Err("Select a road intersection you control".into());
                }
                let i = w.areas[*area].province;
                self.project(w, i, *kind)?;
                self.provinces[i].civic.sites[*kind as usize] = Some(*area);
                return Ok(());
            }
            RoadOrder::Place { area, plot, kind } => {
                if !w.junction(*area) || self.area_owner(w, *area) != r {
                    return Err("Select a road intersection you control".into());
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
            } => return self.road_march(w, *from, *to, *army, *attack),
        };
        if !w.junction(a) || self.area_owner(w, a) != r {
            return Err("Select your own road intersection".into());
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
                .ok_or("Construction finished")?;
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
                _ => return Err("This job has changed".into()),
            }
        }
        Ok(())
    }
    fn finish_site(&mut self, w: &World, a: usize) {
        let n = self.network.nodes.get_mut(&a).unwrap();
        let j = n.job.take().unwrap();
        match j.id.as_str() {
            "warehouse" => n.warehouse = true,
            "barricade" => n.barricade = true,
            _ => n.trap = true,
        }
        let i = n.province;
        self.whisper(
            "flag",
            format!("{} · {} ready", w.areas[a].name, j.id),
            Some(i),
            &[self.provinces[i].owner],
        )
    }
    /// The hover line and the committed order use identical stops and border rules.
    pub fn road_route(&self, w: &World, a: usize, b: usize) -> (crate::shipping::Trip, Vec<usize>) {
        let to = w.areas[b].province;
        let attack = !self.owns(to);
        let open = self.open_areas(
            w,
            Travel::Troops {
                region: self.region,
                target: attack.then_some(to),
            },
        );
        let (mut trip, mut closed) = w.path(a, b, &open);
        if attack && b == w.depot(to) {
            trip = w.border(&trip, to);
            closed.retain(|x| trip.stops.contains(x));
        }
        (trip, closed)
    }
    fn road_march(&mut self, w: &World, a: usize, b: usize, army: Army, attack: bool) -> Result {
        let r = self.region;
        for node in [a, b] {
            if w.areas
                .get(node)
                .is_none_or(|x| !w.junction(node) && node != w.depot(x.province))
            {
                return Err("Choose a road intersection or city".into());
            }
        }
        let (from, to) = (w.areas[a].province, w.areas[b].province);
        if a == b || !self.owns(from) || self.owns(to) == attack {
            return Err("Review the origin and destination".into());
        }
        let mut remain = self.at_node(w, a);
        for (v, n) in remain.iter_mut().zip(army) {
            *v = v.checked_sub(n).ok_or("Insufficient troops")?
        }
        if count(army) == 0 {
            return Err("Choose troops".into());
        }
        let kind = if attack {
            Mission::Attack
        } else {
            Mission::Transfer
        };
        if attack {
            self.hostility_check(r, self.provinces[to].owner)?
        } else if self.room(to) < count(army) {
            return Err("Garrison full".into());
        }
        let (trip, closed) = self.road_route(w, a, b);
        if !closed.is_empty() {
            return Err(format!("Passage needed · {}", self.closure(w, &closed)));
        }
        self.pay(self.scale.mission_cost(kind, count(army)))?;
        if attack {
            self.aggression(w, r, Some(self.provinces[to].owner), &[], to)
        }
        if w.junction(a) {
            self.network.nodes.get_mut(&a).unwrap().army = remain
        } else {
            self.set_army(from, remain)
        }
        self.dispatch(w, from, to, kind, army, Some(trip));
        Ok(())
    }
    pub(crate) fn road_arrival(&mut self, w: &World, o: &mut Order) -> bool {
        let Some(t) = &o.trip else { return false };
        let a = *t.stops.last().unwrap();
        let owner = self.area_owner(w, a);
        if owner == o.region && w.junction(a) && o.kind == Mission::Transfer {
            let node = self.network.nodes.entry(a).or_default();
            node.province = o.to;
            for (v, n) in node.army.iter_mut().zip(o.army) {
                *v += n
            }
            self.whisper(
                "shield",
                format!("{} units stationed at {}", o.men, w.areas[a].name),
                Some(o.to),
                &[owner],
            );
            return true;
        }
        if owner != o.region
            && o.kind == Mission::Attack
            && self.hostility_check(o.region, owner).is_ok()
        {
            // Resolve outposts along the invasion road before the city siege.
            let mut seen = std::collections::BTreeSet::new();
            for stop in t
                .stops
                .iter()
                .copied()
                .chain(w.invasion(a))
                .filter(|&s| w.areas[s].province == o.to && seen.insert(s))
            {
                let Some(n) = self.network.nodes.get(&stop) else {
                    continue;
                };
                let defense =
                    strength(n.army, self.levels[owner], self.scale) + u32::from(n.barricade) * 15;
                let attack = self.attack_strength(o.region, o.army);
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
                        format!("Attack stopped at {}", w.areas[stop].name),
                        Some(o.to),
                        &[owner, o.region],
                    );
                    return true;
                }
                n.army = [0; 3];
                n.barricade = false;
                o.men = (o.men - losses).saturating_sub(
                    (u64::from(o.men - losses) * u64::from(defense) / u64::from(attack)) as u32,
                );
                o.army = resize(o.army, o.men);
            }
        }
        false
    }
    pub fn road_troops(&self, i: usize) -> u32 {
        self.network
            .nodes
            .values()
            .filter(|n| n.province == i)
            .map(|n| count(n.army))
            .sum()
    }
    pub(crate) fn lost_nodes(&mut self, i: usize, old: usize) {
        // Intelligence on the former government cannot reveal the new owner's forces.
        self.network.spies.retain(|m| m.target != i);
        for n in self.network.nodes.values_mut().filter(|n| n.province == i) {
            n.army = [0; 3];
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
            for a in 0..w.areas.len() {
                if let Some(k) = w.deposit(a) {
                    let i = w.areas[a].province;
                    let r = self.provinces[i].owner;
                    let rate = PRICES.deposit_per_day;
                    {
                        let v = &mut self.network.regions[r].reserve[k];
                        *v += rate.min((MAX_STOCK - *v).max(0))
                    }
                }
            }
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
            !w.junction(a)
                || w.areas[a].province != n.province
                || n.stock.iter().any(|&v| v < 0)
                || n.job.as_ref().is_some_and(|j| {
                    j.start > self.now
                        || j.end <= self.now
                        || !matches!(j.id.as_str(), "warehouse" | "barricade" | "trap")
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
