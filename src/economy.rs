//! Goods are quoted in whole units, but camp stores preserve fifths through every trade.
use crate::{
    camp::{Camp, MAX_STOCK},
    catalog::{good, some_good},
    diplomacy::FRIEND,
    game::{Game, Province, Scale},
    geo::{REGIONS, World},
    passage::Travel,
    shipping::Trip,
    warehouse::MAX_TRUCKS,
};
use serde::{Deserialize, Serialize};

pub const LOT: i64 = 50;
pub const MAX_LOTS: i64 = 10;
pub const DELIVERIES: u8 = 7;
pub const GOODWILL: i16 = 3;
/// What a town does with its food, wood or stone.
pub fn program(k: usize) -> &'static str {
    [
        t!("economy.program_food"),
        t!("economy.program_wood"),
        t!("economy.program_stone"),
    ][k]
}
pub fn supply_cost(k: usize) -> i64 {
    crate::catalog::item(["food_program", "wood_program", "stone_program"][k]).materials()[k]
}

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
    /// Towns abroad trade whole lots. Between own towns any number of units travels.
    fn sized(self) -> bool {
        let step = if self.domestic() { 1 } else { LOT };
        (step..=LOT * MAX_LOTS).contains(&self.amount) && self.amount % step == 0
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
    /// Own trucks that serve this route until it ends.
    #[serde(default)]
    pub trucks: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Trade {
    pub routes: Vec<Route>,
    #[serde(default)]
    pub shipments: Vec<crate::shipping::Shipment>,
    #[serde(default)]
    pub(crate) next_shipment: u32,
    next_id: u32,
    pub today: [i64; 20],
    pub yesterday: [i64; 20],
    pub partners: [u32; 20],
}

impl Camp {
    pub fn hourly(&self, k: usize, scale: Scale) -> i64 {
        if self.disrupted_until != 0 {
            return 0;
        }
        // Local industry keeps small towns supplied. Assignable crews add to it.
        let base = if scale == Scale::Units {
            [36, 36, 24][k]
        } else {
            0
        };
        base + 12 * (self.assigned[k] + if k == 0 { 2 * self.fishing } else { 0 }) as i64
    }
}
impl Province {
    /// Each town has a different mix of households, workshops and building demand.
    pub fn needs(&self, id: usize, scale: Scale) -> [i64; 3] {
        if let Some(v) = &self.veil {
            return v.needs;
        }
        let (people, troops) = (self.population as i64, self.troops as i64);
        let (people, troops) = match scale {
            Scale::Units => (people * 25, troops * 8),
            Scale::Legacy => (people / 4000, troops / 80),
        };
        let specialty = id % 3;
        let mut demand = [
            565 + people.min(360) + troops.min(240),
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
            return Err(t!("economy.choose_local_supply").into());
        }
        let p = &self.provinces[i];
        if p.civic.supplied[k] == Some(self.now / 1440) {
            return Err(t!("economy.already_funded_today").into());
        }
        if [p.happiness, p.jobs, p.wealth][k] >= 100 {
            return Err(t!("economy.already_at_100").into());
        }
        if self.camps[i].stores[k] < supply_cost(k) * 5 {
            return Err(t!("economy.requires", supply_cost(k), some_good(k)));
        }
        Ok(())
    }
    pub(crate) fn local_supply(&mut self, w: &World, i: usize, k: usize) -> Result<(), String> {
        self.supply_check(i, k)?;
        let p = &mut self.provinces[i];
        self.camps[i].stores[k] -= supply_cost(k) * 5;
        p.civic.supplied[k] = Some(self.now / 1440);
        let value = match k {
            0 => &mut p.happiness,
            1 => &mut p.jobs,
            _ => &mut p.wealth,
        };
        *value = (*value + 6).min(100);
        self.note(
            "bank",
            format!(
                "{} · {}",
                t!("economy.in", program(k), w.places[i].city()),
                t!("economy.used", supply_cost(k), some_good(k))
            ),
            Some(i),
        );
        Ok(())
    }
    pub fn route_balance(&self, i: usize, k: usize) -> i64 {
        // Only cargo already arriving by midnight can cover that day's consumption.
        let midnight = self.now + 1440 - self.now % 1440;
        let incoming: i64 = self
            .trade
            .shipments
            .iter()
            .filter(|s| s.end <= midnight && s.deal.good == k && s.deal.endpoints().1 == i)
            .map(|s| s.deal.amount)
            .sum();
        incoming
            - self
                .trade
                .routes
                .iter()
                .filter(|r| r.deal.good == k && r.deal.endpoints().0 == i)
                .map(|r| r.deal.amount)
                .sum::<i64>()
    }
    /// The stock left after midnight.
    pub fn forecast_stock(&self, w: &World, i: usize, k: usize) -> i64 {
        let c = &self.camps[i];
        let midnight = self.now + 1440 - self.now % 1440;
        let produced = self.harvest(w, i, self.now, midnight)[k];
        ((c.stores[k] + produced) / 5).min(MAX_STOCK - self.trade.incoming(i)[k])
            + self.route_balance(i, k)
            - self.used(i, k)
    }
    pub(crate) fn province_day(&mut self) {
        let bonus: Vec<u32> = (0..self.provinces.len())
            .map(|i| self.morale_bonus(i))
            .collect();
        // Use the demand shown for the closing day, before jobs and wealth change.
        let demand: Vec<_> = (0..self.provinces.len())
            .map(|i| [0, 1, 2].map(|k| self.used(i, k)))
            .collect();
        for (i, (c, p)) in self.camps.iter_mut().zip(&mut self.provinces).enumerate() {
            let needs = demand[i];
            p.day(bonus[i]);
            p.forget();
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
        let night = self.now + 1440 - self.now % 1440;
        let income: i64 = self
            .trade
            .shipments
            .iter()
            .filter(|s| s.end <= night && s.deal.seller() == region)
            .map(|s| s.quote.proceeds(s.deal))
            .sum();
        income
            - self
                .trade
                .routes
                .iter()
                .filter(|r| r.deal.buyer() == region)
                .map(|r| r.quote.payment(r.deal))
                .sum::<i64>()
    }
    fn check_deal(&self, d: Deal) -> Result<(), String> {
        if d.home == d.other
            || d.home >= self.provinces.len()
            || d.other >= self.provinces.len()
            || d.region >= 20
            || d.partner >= 20
            || d.good >= 3
        {
            return Err(t!("economy.choose_two_different_provinces").into());
        }
        if self.provinces[d.home].owner != d.region || self.provinces[d.other].owner != d.partner {
            return Err(t!("economy.control_changed_choose_new").into());
        }
        if !d.sized() {
            return Err(t!("economy.trade_50_500_units").into());
        }
        if d.partner != d.region
            && self.human(d.partner)
            && !self.diplomacy.pact(d.region, d.partner)
        {
            return Err(t!("economy.negotiate_trade_pact_player").into());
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
        let inbound = self.trade.incoming(dst)[k];
        let room = (MAX_STOCK * 5 - self.camps[dst].stores[k]) / 5 - inbound;
        if self.trade.next_shipment == u32::MAX {
            return Err(t!("economy.shipment_limit_reached").into());
        }
        if stock < d.amount {
            return Err(t!("economy.only_units_available_at", stock));
        }
        if room < d.amount {
            return Err(t!("economy.only_spaces_left_at", room));
        }
        if !d.domestic() {
            let reserve = self.provinces[d.other].needs(d.other, self.scale)[k];
            if d.import && stock - d.amount < reserve / 5 {
                return Err(t!("economy.seller_keeps_units_reserve", reserve / 5));
            }
            if !d.import && self.camps[dst].stores[k] / 5 + inbound + d.amount > 2 * reserve {
                return Err(t!("economy.buyer_already_has_two").into());
            }
            let partner = self.regions[d.partner].gold + if d.import { q.value } else { -q.value };
            if partner > self.trade.gold_limit(d.partner) {
                return Err(t!("economy.partner_treasury_full").into());
            }
            if !d.import && partner < 100 {
                return Err(t!("economy.buyer_needs_keep_100").into());
            }
        }
        if !d.domestic() && q.proceeds(d) <= 0 {
            return Err(t!("economy.freight_exceeds_sale_price").into());
        }
        let treasury = self.regions[d.region].gold + q.net(d);
        if treasury < 0 {
            return Err(t!("economy.not_enough_gold_shipment").into());
        }
        if treasury > self.trade.gold_limit(d.region) {
            return Err(t!("economy.treasury_full").into());
        }
        Ok(())
    }
    /// Cargo may cross the areas of both partners and passage either one holds.
    pub fn cargo_route(&self, w: &World, d: Deal) -> Result<Trip, String> {
        let (src, dst) = d.endpoints();
        let travel = Travel::Cargo {
            region: d.region,
            partner: d.partner,
        };
        self.passable(w, src, dst, travel)
    }
    pub fn quote(&self, w: &World, d: Deal) -> Result<Quote, String> {
        self.check_deal(d)?;
        let lots = (d.amount + LOT - 1) / LOT;
        let trip = self.cargo_route(w, d)?;
        let x = &crate::catalog::PRICES.exchange;
        let distance_fee = i64::from(trip.km) / x.km_per_gold + trip.crossings(w) as i64;
        let halls = i64::from(self.provinces[d.home].civic.market)
            + i64::from(self.provinces[d.other].civic.market);
        let m = self.mods(d.region);
        let mut q = Quote {
            value: 0,
            freight: if self.crew(w, d) > 0 {
                0
            } else {
                (x.base_freight + distance_fee - halls - m.freight).max(1) * lots
            },
            duty: 0,
        };
        if !d.domestic() {
            let merchant = &self.provinces[d.other];
            let demand = merchant.needs(d.other, self.scale)[d.good];
            let stock =
                self.camps[d.other].stores[d.good] / 5 + self.trade.incoming(d.other)[d.good];
            // Price each lot at its midpoint so selling it back cannot exploit a price step.
            for lot in 0..lots {
                let step = LOT * lot + LOT / 2;
                let mid = stock + if d.import { -step } else { step };
                let scarcity = ((demand - mid) * 12 / demand).clamp(-12, 12);
                let base =
                    [x.food_lot, x.wood_lot, x.stone_lot][d.good] + merchant.purse() + scarcity;
                q.value += (base + if d.import { x.spread } else { -x.spread }).max(1);
            }
            let ties = &self.diplomacy;
            let rate = if ties.pact(d.region, d.partner) {
                0
            } else if ties.mutual(d.region, d.partner) >= FRIEND {
                x.friendly_duty_pct
            } else if ties.mutual(d.region, d.partner) < 0 {
                x.hostile_duty_pct
            } else {
                x.neutral_duty_pct
            };
            let rate = if m.duty_half { rate / 2 } else { rate };
            q.duty = (q.value * rate + 99) / 100;
        }
        self.available(d, q)?;
        Ok(q)
    }
    pub fn goodwill_available(&self, d: Deal) -> bool {
        !d.domestic() && self.trade.partners[d.region] & (1 << d.partner) == 0
    }
    pub(crate) fn exchange(
        &mut self,
        w: &World,
        d: Deal,
        expected: i64,
        weekly: bool,
    ) -> Result<(), String> {
        if d.region != self.region {
            return Err(t!("economy.command_region_changed").into());
        }
        let q = self.quote(w, d)?;
        if q.net(d) != expected {
            return Err(t!("economy.price_changed_review_current").into());
        }
        let trip = self.cargo_route(w, d)?;
        let trucks = self.crew(w, d);
        if weekly {
            if self
                .trade
                .routes
                .iter()
                .any(|r| r.deal.good == d.good && r.deal.endpoints() == d.endpoints())
            {
                return Err(t!("economy.already_scheduled_good_direction").into());
            }
            let id = self.trade.next_id;
            self.trade.next_id = id.checked_add(1).ok_or(t!("economy.route_limit_reached"))?;
            self.trade.routes.push(Route {
                id,
                deal: d,
                quote: q,
                left: DELIVERIES - 1,
                trucks,
            });
        }
        self.launch(w, d, q, trip, if weekly { 0 } else { trucks });
        Ok(())
    }
    pub(crate) fn end_route(&mut self, id: u32) -> Result<(), String> {
        let i = self
            .trade
            .routes
            .iter()
            .position(|r| r.id == id && [r.deal.region, r.deal.partner].contains(&self.region))
            .ok_or(t!("economy.no_such_route_under"))?;
        let r = self.trade.routes.remove(i);
        self.park(&r);
        self.whisper(
            "coins",
            t!(
                "economy.cancelled_route",
                REGIONS[self.region],
                some_good(r.deal.good)
            ),
            Some(r.deal.home),
            &[r.deal.region, r.deal.partner],
        );
        Ok(())
    }
    pub(crate) fn close_invalid_routes(&mut self) {
        for r in std::mem::take(&mut self.trade.routes) {
            if let Err(why) = self.check_deal(r.deal) {
                self.park(&r);
                self.record(
                    "coins",
                    format!("{} · {why}", t!("economy.route_closed", good(r.deal.good))),
                    Some(r.deal.home),
                );
            } else {
                self.trade.routes.push(r)
            }
        }
    }
    pub(crate) fn settle_trade(&mut self, w: &World) {
        for mut r in std::mem::take(&mut self.trade.routes) {
            let d = r.deal;
            let trip = self
                .check_deal(d)
                .and_then(|_| self.available(d, r.quote))
                .and_then(|_| self.cargo_route(w, d));
            let trip = match trip {
                Ok(trip) => trip,
                Err(why) => {
                    self.park(&r);
                    self.record(
                        "coins",
                        format!(
                            "{} · {why}",
                            t!(
                                "economy.route_ended",
                                good(d.good),
                                w.places[d.endpoints().1].city()
                            )
                        ),
                        Some(d.home),
                    );
                    continue;
                }
            };
            r.left -= 1;
            let trucks = if r.left == 0 { r.trucks } else { 0 };
            self.launch(w, d, r.quote, trip, trucks);
            if r.left > 0 {
                self.trade.routes.push(r)
            } else {
                self.record(
                    "coins",
                    t!(
                        "economy.contract_fully_dispatched",
                        good(d.good),
                        w.places[d.home].city()
                    ),
                    Some(d.home),
                )
            }
        }
    }
    pub(crate) fn check_trade(&self, w: &World) -> Result<(), String> {
        let mut last = None;
        for s in &self.trade.shipments {
            let d = s.deal;
            let (src, dst) = d.endpoints();
            let q = s.quote;
            if src == dst
                || src >= self.camps.len()
                || dst >= self.camps.len()
                || d.region >= 20
                || d.partner >= 20
                || d.good >= 3
                || !d.sized()
                || s.id >= self.trade.next_shipment
                || last.is_some_and(|id| id >= s.id)
                || s.start < 0
                || s.start > self.now
                || s.end <= self.now
                || s.end - s.start > 100_000
                || !(0..=600).contains(&q.value)
                || !(0..=200).contains(&q.freight)
                || s.trucks > MAX_TRUCKS
                || !(0..=120).contains(&q.duty)
                || (q.value == 0) != d.domestic()
                || q.proceeds(d) < 0
                || !w.valid_trip(&s.trip, src, dst)
            {
                return Err("Invalid shipment".into());
            }
            last = Some(s.id);
        }
        for (i, c) in self.camps.iter().enumerate() {
            if self
                .trade
                .incoming(i)
                .iter()
                .zip(c.stores)
                .any(|(n, v)| n * 5 + v > MAX_STOCK * 5)
            {
                return Err("Inbound freight exceeds capacity".into());
            }
        }
        if self
            .regions
            .iter()
            .enumerate()
            .any(|(r, b)| b.gold > self.trade.gold_limit(r))
        {
            return Err("Incoming payments exceed treasury capacity".into());
        }
        for (i, r) in self.trade.routes.iter().enumerate() {
            self.check_deal(r.deal)?;
            let q = r.quote;
            if r.id >= self.trade.next_id
                || self.trade.routes[..i].iter().any(|a| a.id == r.id)
                || !(1..DELIVERIES).contains(&r.left)
                || !(0..=600).contains(&q.value)
                || !(0..=200).contains(&q.freight)
                || r.trucks > MAX_TRUCKS
                || !(0..=120).contains(&q.duty)
                || (q.value == 0) != r.deal.domestic()
            {
                return Err("Invalid trade contract".into());
            }
        }
        Ok(())
    }
}
