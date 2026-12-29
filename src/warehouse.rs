//! Warehouses stand in the main town of a province. Their trucks carry goods free of freight. A
//! truck is out until its cargo arrives, or for as long as its daily route runs.
use crate::{
    economy::{Deal, Route},
    game::Game,
    geo::World,
    network::Node,
};

/// Units one truck carries.
pub const TRUCK_LOAD: i64 = 100;
/// The most trucks a warehouse keeps.
pub const MAX_TRUCKS: u32 = 10;

pub fn trucks_for(amount: i64) -> u32 {
    ((amount + TRUCK_LOAD - 1) / TRUCK_LOAD) as u32
}

impl World {
    /// The main town of a province, where its garrison and its warehouse are.
    pub fn town(&self, a: usize) -> bool {
        self.areas
            .get(a)
            .is_some_and(|x| a == self.depot(x.province))
    }
}
impl Game {
    pub fn holds_town(&self, w: &World, a: usize) -> bool {
        w.town(a) && self.owns(w.areas[a].province)
    }
    pub fn warehouse(&self, w: &World, i: usize) -> Option<&Node> {
        let n = self.network.nodes.get(&w.depot(i))?;
        n.warehouse.then_some(n)
    }
    /// Trucks of a province on the road, also with goods from the market, or kept by its daily
    /// routes.
    pub fn trucks_out(&self, i: usize) -> u32 {
        let t = &self.trade;
        let sent = t.shipments.iter().map(|s| (s.deal.home, s.trucks));
        let sold = self.network.commerce.loads.iter();
        sent.chain(t.routes.iter().map(|r| (r.deal.home, r.trucks)))
            .chain(sold.map(|l| (l.base, l.trucks)))
            .filter(|&(home, _)| home == i)
            .map(|(_, n)| n)
            .sum()
    }
    pub fn free_trucks(&self, w: &World, i: usize) -> u32 {
        self.warehouse(w, i)
            .map_or(0, |n| n.trucks.saturating_sub(self.trucks_out(i)))
    }
    /// The own trucks that take a deal. With too few of them, carriers do it for their freight.
    pub fn crew(&self, w: &World, d: Deal) -> u32 {
        let n = trucks_for(d.amount);
        if self.free_trucks(w, d.home) >= n {
            n
        } else {
            0
        }
    }
    /// A route that ends keeps its trucks until its last cargo arrives.
    pub(crate) fn park(&mut self, r: &Route) {
        let last = self.trade.shipments.iter_mut().rev();
        if let Some(s) = last
            .into_iter()
            .find(|s| s.deal == r.deal && s.quote == r.quote && s.trucks == 0)
        {
            s.trucks = r.trucks
        }
    }
    /// The trucks at home fall with the town. Those on the road never return.
    pub(crate) fn lose_trucks(&mut self, i: usize) {
        let out = self.trucks_out(i);
        for n in self.network.nodes.values_mut().filter(|n| n.province == i) {
            n.trucks = n.trucks.saturating_sub(out)
        }
        let t = &mut self.trade;
        for s in t.shipments.iter_mut().filter(|s| s.deal.home == i) {
            s.trucks = 0
        }
        for r in t.routes.iter_mut().filter(|r| r.deal.home == i) {
            r.trucks = 0
        }
        let loads = self.network.commerce.loads.iter_mut();
        for l in loads.filter(|l| l.base == i) {
            l.trucks = 0
        }
    }
    /// What a province makes of a good in a full day: its workers and its production sites.
    pub fn made(&self, w: &World, i: usize, k: usize) -> i64 {
        if let Some(page) = self.books.provinces.get(&i) {
            return page.made[k];
        }
        let town = if k < 3 { self.crafted(i, k) * 24 } else { 0 };
        town + self.produced(w, i, k)
    }
    /// What its people and troops use of a good at midnight.
    pub fn used(&self, i: usize, k: usize) -> i64 {
        if let Some(page) = self.books.provinces.get(&i) {
            return page.used[k];
        }
        let p = &self.provinces[i];
        let needs = p.needs(i, self.scale);
        needs.get(k).copied().unwrap_or(0) * self.appetite(p.owner) / 100
    }
    /// What a province gains or loses of a good in a full day.
    pub fn daily_net(&self, w: &World, i: usize, k: usize) -> i64 {
        self.made(w, i, k) - self.used(i, k)
    }
    /// What all provinces of a region make and use of a good in a full day.
    pub fn balance(&self, w: &World, r: usize, k: usize) -> (i64, i64) {
        (0..self.provinces.len())
            .filter(|&i| self.provinces[i].owner == r)
            .fold((0, 0), |(made, used), i| {
                (made + self.made(w, i, k), used + self.used(i, k))
            })
    }
    /// Older campaigns built warehouses at road intersections. They move to the main town of
    /// their province with everything in them, and share one roof if there were several.
    pub(crate) fn move_warehouses(&mut self, w: &World) {
        let stray = |a: usize, n: &Node| {
            a < w.areas.len()
                && !w.town(a)
                && (n.warehouse || n.job.as_ref().is_some_and(|j| j.id == "warehouse"))
        };
        let nodes = self.network.nodes.iter();
        let old: Vec<usize> = nodes
            .filter(|&(&a, n)| stray(a, n))
            .map(|(&a, _)| a)
            .collect();
        for a in old {
            let i = w.areas[a].province;
            let town = w.depot(i);
            let n = self.network.nodes.get_mut(&a).unwrap();
            let built = std::mem::take(&mut n.warehouse);
            let stock = std::mem::take(&mut n.stock);
            let job = n.job.take_if(|j| j.id == "warehouse");
            let n = self.network.nodes.entry(town).or_default();
            n.province = i;
            n.warehouse |= built;
            for (v, more) in n.stock.iter_mut().zip(stock) {
                *v += more
            }
            if n.warehouse {
                n.job.take_if(|j| j.id == "warehouse");
            }
            if let Some(job) = job {
                if !n.warehouse && n.job.is_none() {
                    n.job = Some(job)
                } else {
                    let r = self.provinces[i].owner;
                    self.regions[r].gold =
                        (self.regions[r].gold + job.paid.gold).min(self.trade.gold_limit(r))
                }
            }
        }
    }
}
