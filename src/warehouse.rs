//! Warehouses stand in the main town of a province. Their trucks carry goods free of freight. A
//! truck is out until its cargo arrives, or for as long as its daily route runs.
use crate::{
    camp::MAX_STOCK,
    catalog::PRICES,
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
    /// Resource sites of a province that yield a good.
    pub fn deposits(&self, i: usize, k: usize) -> i64 {
        let sites = self.places[i].areas.iter();
        sites.filter(|&&a| self.deposit(a) == Some(k)).count() as i64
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
    /// Trucks of a province on the road or kept by its daily routes.
    pub fn trucks_out(&self, i: usize) -> u32 {
        let t = &self.trade;
        let sent = t.shipments.iter().map(|s| (s.deal.home, s.trucks));
        sent.chain(t.routes.iter().map(|r| (r.deal.home, r.trucks)))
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
    }
    /// What a province gains or loses of a good in a day: its workers and resource sites less
    /// what its people and troops use.
    pub fn daily_net(&self, w: &World, i: usize, k: usize) -> i64 {
        let town = if k < 3 { self.daily_balance(i, k) } else { 0 };
        town + w.deposits(i, k) * PRICES.deposit_per_day
    }
    /// The stock left after midnight, with the yield of the resource sites.
    pub fn tonight(&self, w: &World, i: usize, k: usize) -> i64 {
        self.forecast_stock(i, k) + w.deposits(i, k) * PRICES.deposit_per_day
    }
    /// Food, wood and stone go to the town beside the site. The region shares everything else.
    pub(crate) fn dig(&mut self, w: &World) {
        for a in 0..w.areas.len() {
            let Some(k) = w.deposit(a) else { continue };
            let i = w.areas[a].province;
            let rate = PRICES.deposit_per_day;
            if k < 3 {
                let room =
                    MAX_STOCK - self.trade.incoming(i)[k] - (self.camps[i].stores[k] + 4) / 5;
                self.camps[i].stores[k] += 5 * rate.min(room.max(0))
            } else {
                let v = &mut self.network.regions[self.provinces[i].owner].reserve[k];
                *v += rate.min((MAX_STOCK - *v).max(0))
            }
        }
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
            let c = &mut self.network.commerce;
            for o in c.offers.iter_mut().filter(|o| o.to == a) {
                o.to = town
            }
            for s in c.routes.iter_mut().filter(|s| s.from == a) {
                s.from = town
            }
        }
        // One open request for each good, and one schedule for each request.
        let c = &mut self.network.commerce;
        let mut seen = std::collections::BTreeSet::new();
        c.offers.retain(|o| seen.insert((o.to, o.good)));
        let mut seen = std::collections::BTreeSet::new();
        c.routes.retain(|s| seen.insert((s.from, s.offer)));
    }
}
