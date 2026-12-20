//! Goods are quoted in whole units, but camp stores preserve fifths through every trade.
use crate::{
    camp::{Camp, MAX_STOCK, SUPPLIES},
    diplomacy::FRIEND,
    game::{Game, MAX_FUNDS, Province},
    geo::{REGIONS, World, distance},
};
use serde::{Deserialize, Serialize};

pub const LOT: i64 = 50;
pub const MAX_LOTS: i64 = 10;
pub const DELIVERIES: u8 = 7;
pub const GOODWILL: i16 = 3;
pub const PROGRAMS: [&str; 3] = ["Community kitchens", "Workshop grants", "Road repairs"];
pub const SUPPLY_COST: i64 = 300;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Deal {
    pub region: usize,
    pub home: usize,
    pub other: usize,
    pub partner: usize,
    pub good: usize,
    pub amount: i64,
    pub import: bool,
}
impl Deal {
    pub fn endpoints(self) -> (usize, usize) {
        if self.import {
            (self.other, self.home)
        } else {
            (self.home, self.other)
        }
    }
    pub fn domestic(self) -> bool {
        self.region == self.partner
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Quote {
    pub value: i64,
    pub freight: i64,
    pub duty: i64,
}
impl Quote {
    pub fn net(self, d: Deal) -> i64 {
        (if d.import { -self.value } else { self.value }) - self.freight - self.duty
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Route {
    pub id: u32,
    pub deal: Deal,
    pub quote: Quote,
    pub left: u8,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Trade {
    pub routes: Vec<Route>,
    next_id: u32,
    pub today: [i64; 20],
    pub yesterday: [i64; 20],
    pub partners: [u32; 20],
}

impl Camp {
    pub fn hourly(&self, k: usize) -> i64 {
        12 * (self.assigned[k] + if k == 0 { 2 * self.fishing } else { 0 }) as i64
    }
}
impl Province {
    /// Each town has a different mix of households, workshops and building demand.
    pub fn needs(&self, id: usize) -> [i64; 3] {
        let scale = (self.population as i64 / 4000).min(360);
        let troops = (self.troops as i64 / 80).min(240);
        let specialty = id % 3;
        let mut demand = [
            565 + scale + troops,
            550 + self.jobs as i64 * 2,
            370 + self.wealth as i64,
        ];
        demand[specialty] += [220, 230, 165][specialty];
        demand
    }
}

impl Game {
    pub fn supply_check(&self, i: usize, k: usize) -> Result<(), String> {
        if !self.owns(i) || k >= 3 {
            return Err("Choose a local supply".into());
        }
        let p = &self.provinces[i];
        if p.civic.supplied[k] == Some(self.now / 1440) {
            return Err("Already funded today".into());
        }
        if [p.happiness, p.jobs, p.wealth][k] >= 100 {
            return Err("Already at 100%".into());
        }
        if self.camps[i].stores[k] < SUPPLY_COST * 5 {
            return Err(format!("Requires {SUPPLY_COST} {}", SUPPLIES[k]));
        }
        Ok(())
    }
    pub(crate) fn local_supply(&mut self, w: &World, i: usize, k: usize) -> Result<(), String> {
        self.supply_check(i, k)?;
        let p = &mut self.provinces[i];
        self.camps[i].stores[k] -= SUPPLY_COST * 5;
        p.civic.supplied[k] = Some(self.now / 1440);
        let value = match k {
            0 => &mut p.happiness,
            1 => &mut p.jobs,
            _ => &mut p.wealth,
        };
        *value = (*value + 6).min(100);
        self.record(
            "bank",
            format!(
                "{} in {} · {} {} used",
                PROGRAMS[k],
                w.places[i].city(),
                SUPPLY_COST,
                SUPPLIES[k]
            ),
            Some(i),
        );
        Ok(())
    }
    pub fn daily_balance(&self, i: usize, k: usize) -> i64 {
        self.camps[i].hourly(k) * 24 - self.provinces[i].needs(i)[k]
    }
    pub fn route_balance(&self, i: usize, k: usize) -> i64 {
        self.trade
            .routes
            .iter()
            .filter(|r| r.deal.good == k)
            .map(|r| {
                let (src, dst) = r.deal.endpoints();
                if src == i {
                    -r.deal.amount
                } else if dst == i {
                    r.deal.amount
                } else {
                    0
                }
            })
            .sum()
    }
    pub fn forecast_stock(&self, i: usize, k: usize) -> i64 {
        let c = &self.camps[i];
        let produced = c.hourly(k) * (1440 - self.now % 1440) / 12;
        ((c.stores[k] + produced) / 5).min(MAX_STOCK) + self.route_balance(i, k)
            - self.provinces[i].needs(i)[k]
    }
    pub(crate) fn province_day(&mut self) {
        for (i, (c, p)) in self.camps.iter_mut().zip(&mut self.provinces).enumerate() {
            // Use the demand shown for the closing day, before jobs and wealth change.
            let needs = p.needs(i);
            p.day();
            for (k, need) in needs.into_iter().enumerate() {
                c.stores[k] -= need * 5;
                if c.stores[k] < 0 {
                    c.stores[k] = 0;
                    match k {
                        0 => p.happiness = p.happiness.saturating_sub(3),
                        1 => p.jobs = p.jobs.saturating_sub(2),
                        _ => p.wealth = p.wealth.saturating_sub(2),
                    }
                }
            }
        }
    }
    pub fn route_net(&self, region: usize) -> i64 {
        self.trade
            .routes
            .iter()
            .map(|r| {
                let d = r.deal;
                if d.region == region {
                    r.quote.net(d)
                } else if d.partner == region {
                    if d.import {
                        r.quote.value
                    } else {
                        -r.quote.value
                    }
                } else {
                    0
                }
            })
            .sum()
    }
    fn check_deal(&self, d: Deal) -> Result<(), String> {
        if d.home == d.other
            || d.home >= self.provinces.len()
            || d.other >= self.provinces.len()
            || d.region >= 20
            || d.partner >= 20
            || d.good >= 3
        {
            return Err("Choose two different provinces and a good".into());
        }
        if self.provinces[d.home].owner != d.region || self.provinces[d.other].owner != d.partner {
            return Err("Control changed. Choose a new trading partner".into());
        }
        if d.amount < LOT || d.amount > LOT * MAX_LOTS || d.amount % LOT != 0 {
            return Err("Trade 50 to 500 units in lots of 50".into());
        }
        if let Some(reason) = self.diplomacy.block(d.region, d.partner) {
            return Err(reason.into());
        }
        Ok(())
    }
    /// Accepted contracts lock in prices, but still require goods and gold at every settlement.
    fn available(&self, d: Deal, q: Quote) -> Result<(), String> {
        let (src, dst) = d.endpoints();
        let k = d.good;
        let stock = self.camps[src].stores[k] / 5;
        let room = (MAX_STOCK * 5 - self.camps[dst].stores[k]) / 5;
        if stock < d.amount {
            return Err(format!("Only {stock} units available at origin"));
        }
        if room < d.amount {
            return Err(format!("Only {room} spaces left at destination"));
        }
        if !d.domestic() {
            let reserve = self.provinces[d.other].needs(d.other)[k];
            if d.import && stock - d.amount < reserve / 5 {
                return Err(format!("Seller keeps {} units in reserve", reserve / 5));
            }
            if !d.import && self.camps[dst].stores[k] / 5 + d.amount > 2 * reserve {
                return Err(
                    "Buyer already has two days of supplies or this sale exceeds that limit".into(),
                );
            }
            let partner = self.regions[d.partner].gold + if d.import { q.value } else { -q.value };
            if partner > MAX_FUNDS {
                return Err("Partner treasury full".into());
            }
            if !d.import && partner < 100 {
                return Err("Buyer needs to keep 100 gold in reserve".into());
            }
        }
        let treasury = self.regions[d.region].gold + q.net(d);
        if treasury < 0 {
            return Err("Not enough gold for this shipment".into());
        }
        if treasury > MAX_FUNDS {
            return Err("Your treasury is full".into());
        }
        Ok(())
    }
    pub fn quote(&self, w: &World, d: Deal) -> Result<Quote, String> {
        self.check_deal(d)?;
        let lots = d.amount / LOT;
        let km = distance(w.places[d.home].seat, w.places[d.other].seat).round() as i64;
        let halls = i64::from(self.provinces[d.home].civic.market)
            + i64::from(self.provinces[d.other].civic.market);
        let mut q = Quote {
            value: 0,
            freight: (2 + km / 140 - halls).max(1) * lots,
            duty: 0,
        };
        if !d.domestic() {
            let merchant = &self.provinces[d.other];
            let demand = merchant.needs(d.other)[d.good];
            let stock = self.camps[d.other].stores[d.good] / 5;
            // Price each lot at its midpoint so selling it back cannot exploit a price step.
            for lot in 0..lots {
                let step = LOT * lot + LOT / 2;
                let mid = stock + if d.import { -step } else { step };
                let scarcity = ((demand - mid) * 12 / demand).clamp(-12, 12);
                let base = [24, 30, 36][d.good] + merchant.wealth as i64 / 15 + scarcity;
                q.value += base + if d.import { 2 } else { -2 };
            }
            let ties = &self.diplomacy;
            let rate = if ties.pact(d.region, d.partner) {
                0
            } else if ties.mutual(d.region, d.partner) >= FRIEND {
                4
            } else if ties.mutual(d.region, d.partner) < 0 {
                20
            } else {
                10
            };
            q.duty = (q.value * rate + 99) / 100;
        }
        self.available(d, q)?;
        Ok(q)
    }
    pub fn goodwill_available(&self, d: Deal) -> bool {
        !d.domestic() && self.trade.partners[d.region] & (1 << d.partner) == 0
    }
    fn deliver(&mut self, w: &World, d: Deal, q: Quote) {
        let (from, to) = d.endpoints();
        self.camps[from].stores[d.good] -= 5 * d.amount;
        self.camps[to].stores[d.good] += 5 * d.amount;
        let n = q.net(d);
        self.regions[d.region].gold += n;
        self.trade.today[d.region] += n;
        let mut bonus = "";
        if !d.domestic() {
            let other = if d.import { q.value } else { -q.value };
            self.regions[d.partner].gold += other;
            self.trade.today[d.partner] += other;
            if self.goodwill_available(d) {
                for (a, b) in [(d.region, d.partner), (d.partner, d.region)] {
                    self.trade.partners[a] |= 1 << b;
                    self.diplomacy.adjust(a, b, GOODWILL);
                }
                bonus = " · goodwill +3";
            }
        }
        self.record(
            "coins",
            format!(
                "{} {} · {} → {} · {} {n:+} gold{bonus}",
                d.amount,
                SUPPLIES[d.good],
                w.places[from].city(),
                w.places[to].city(),
                REGIONS[d.region]
            ),
            Some(d.home),
        );
    }
    pub(crate) fn exchange(
        &mut self,
        w: &World,
        d: Deal,
        expected: i64,
        weekly: bool,
    ) -> Result<(), String> {
        if d.region != self.region {
            return Err("Command region changed".into());
        }
        let q = self.quote(w, d)?;
        if q.net(d) != expected {
            return Err("Price changed. Review the current quote".into());
        }
        if weekly {
            if self
                .trade
                .routes
                .iter()
                .any(|r| r.deal.good == d.good && r.deal.endpoints() == d.endpoints())
            {
                return Err("Already scheduled for this good and direction".into());
            }
            let id = self.trade.next_id;
            self.trade.next_id = id.checked_add(1).ok_or("Route limit reached")?;
            self.trade.routes.push(Route {
                id,
                deal: d,
                quote: q,
                left: DELIVERIES - 1,
            });
        }
        self.deliver(w, d, q);
        Ok(())
    }
    pub(crate) fn end_route(&mut self, id: u32) -> Result<(), String> {
        let i = self
            .trade
            .routes
            .iter()
            .position(|r| r.id == id && [r.deal.region, r.deal.partner].contains(&self.region))
            .ok_or("No such route under your control")?;
        let r = self.trade.routes.remove(i);
        self.record(
            "coins",
            format!(
                "{} cancelled a {} route",
                REGIONS[self.region], SUPPLIES[r.deal.good]
            ),
            Some(r.deal.home),
        );
        Ok(())
    }
    pub(crate) fn close_invalid_routes(&mut self) {
        for r in std::mem::take(&mut self.trade.routes) {
            if let Err(why) = self.check_deal(r.deal) {
                self.record(
                    "coins",
                    format!("{} route closed · {why}", SUPPLIES[r.deal.good]),
                    Some(r.deal.home),
                );
            } else {
                self.trade.routes.push(r)
            }
        }
    }
    pub(crate) fn settle_trade(&mut self, w: &World) {
        self.trade.yesterday = std::mem::take(&mut self.trade.today);
        self.trade.partners = [0; 20];
        for mut r in std::mem::take(&mut self.trade.routes) {
            let d = r.deal;
            if let Err(why) = self.check_deal(d).and_then(|_| self.available(d, r.quote)) {
                self.record(
                    "coins",
                    format!(
                        "{} route to {} ended · {why}",
                        SUPPLIES[d.good],
                        w.places[d.endpoints().1].city()
                    ),
                    Some(d.home),
                );
                continue;
            }
            self.deliver(w, d, r.quote);
            r.left -= 1;
            if r.left > 0 {
                self.trade.routes.push(r)
            } else {
                self.record(
                    "coins",
                    format!(
                        "{} contract fulfilled in {}",
                        SUPPLIES[d.good],
                        w.places[d.home].city()
                    ),
                    Some(d.home),
                )
            }
        }
    }
    pub(crate) fn check_trade(&self) -> Result<(), String> {
        for (i, r) in self.trade.routes.iter().enumerate() {
            self.check_deal(r.deal)?;
            let q = r.quote;
            if r.id >= self.trade.next_id
                || self.trade.routes[..i].iter().any(|a| a.id == r.id)
                || !(1..DELIVERIES).contains(&r.left)
                || !(0..=600).contains(&q.value)
                || !(1..=200).contains(&q.freight)
                || !(0..=120).contains(&q.duty)
                || (q.value == 0) != r.deal.domestic()
            {
                return Err("Invalid trade contract".into());
            }
        }
        Ok(())
    }
}
