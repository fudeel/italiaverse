//! Immediate public sales and private, routed warehouse deliveries.
use crate::{
    camp::MAX_STOCK,
    catalog::{GOODS, HOURS_48, PRICES, some_good},
    game::Game,
    geo::{REGIONS, World},
    network::Result,
    passage::Travel,
    shipping::Trip,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Commerce {
    pub listings: Vec<Listing>,
    pub links: Vec<[usize; 2]>,
    pub pending: Vec<[usize; 2]>,
    pub offers: Vec<Offer>,
    pub routes: Vec<Schedule>,
    pub loads: Vec<Load>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Listing {
    pub id: u32,
    pub seller: usize,
    pub province: usize,
    pub good: usize,
    pub qty: i64,
    pub unit: i64,
    pub until: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Currency {
    Money,
    Bullion,
    Tokens,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Offer {
    pub id: u32,
    pub receiver: usize,
    pub province: usize,
    pub to: usize,
    pub good: usize,
    pub qty: i64,
    pub pay: Currency,
    pub reward: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Frequency {
    Once,
    Daily,
    Weekly,
}
impl Frequency {
    pub fn interval(self) -> i64 {
        match self {
            Self::Once => 0,
            Self::Daily => 1440,
            Self::Weekly => 10080,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Schedule {
    pub id: u32,
    pub sender: usize,
    pub from: usize,
    pub offer: u32,
    pub frequency: Frequency,
    pub next: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Load {
    pub id: u32,
    pub sender: usize,
    pub from: usize,
    pub terms: Offer,
    pub start: i64,
    pub end: i64,
    pub trip: Trip,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Sell {
        province: usize,
        good: usize,
        qty: i64,
        unit: i64,
    },
    Buy {
        province: usize,
        listing: u32,
        qty: i64,
    },
    Claim(usize, usize),
    Store {
        area: usize,
        good: usize,
        qty: i64,
        withdraw: bool,
    },
    Apply(usize),
    Reply(usize, bool),
    End(usize),
    Request {
        to: usize,
        good: usize,
        qty: i64,
        pay: Currency,
        reward: i64,
    },
    Close(u32),
    Ship {
        from: usize,
        offer: u32,
        frequency: Frequency,
    },
    Stop(u32),
}
impl Commerce {
    pub fn next(&self) -> Option<i64> {
        // Every midnight closes a step, so what ends then needs no stop of its own.
        self.listings
            .iter()
            .map(|l| l.until)
            .filter(|t| t % 1440 != 0)
            .chain(self.routes.iter().map(|r| r.next))
            .chain(self.loads.iter().map(|l| l.end))
            .min()
    }
    pub fn linked(&self, a: usize, b: usize) -> bool {
        self.links
            .iter()
            .any(|pair| pair.contains(&a) && pair.contains(&b) && a != b)
    }
    /// Goods on the road to the warehouse of a province.
    pub fn reserved(&self, i: usize) -> i64 {
        self.loads
            .iter()
            .filter(|l| l.terms.province == i)
            .map(|l| l.terms.qty)
            .sum()
    }
}
/// What a computer government keeps of a good before it sells any, and how much it offers.
const SURPLUS: i64 = 150;
const PARCEL: i64 = 50;
fn amount(k: usize, n: i64) -> Result {
    if k >= GOODS || !(1..=MAX_STOCK).contains(&n) {
        return Err(t!("logistics.choose_resource_positive_quantity").into());
    }
    Ok(())
}
impl Game {
    pub fn cooperating(&self, r: usize, b: usize) -> bool {
        r != b
            && self.active_region(r)
            && self.active_region(b)
            && self.human(r)
            && self.human(b)
            && self.diplomacy.block(r, b).is_none()
            && (self.network.commerce.linked(r, b) || self.partners(r, b))
    }
    pub fn storage_room(&self, a: usize) -> i64 {
        let n = &self.network.nodes[&a];
        PRICES.warehouse_capacity
            - n.stock.iter().sum::<i64>()
            - self.network.commerce.reserved(n.province)
    }
    fn depot_check(&self, w: &World, a: usize, r: usize) -> Result<usize> {
        if !self.network.nodes.get(&a).is_some_and(|n| n.warehouse) || self.area_owner(w, a) != r {
            return Err(t!("logistics.select_completed_warehouse_you").into());
        }
        Ok(w.areas[a].province)
    }
    fn check_room(&self, i: usize, k: usize, n: i64) -> Result {
        if k < 3 && (self.camps[i].stores[k] + 4) / 5 + self.trade.incoming(i)[k] + n > MAX_STOCK
            || k >= 3 && self.network.regions[self.region].reserve[k] + n > MAX_STOCK
        {
            return Err(t!("logistics.insufficient_space_move_stock").into());
        }
        Ok(())
    }
    pub fn trade_order(&mut self, w: &World, order: Action) -> Result {
        use Action::*;
        let r = self.region;
        match order {
            Sell {
                province: i,
                good: k,
                qty,
                unit,
            } => {
                amount(k, qty)?;
                if !self.owns(i)
                    || !(1..=100_000).contains(&unit)
                    || self.available_stock(r, i, k) < qty
                {
                    return Err(t!("logistics.check_ownership_quantity_unit").into());
                }
                if self
                    .network
                    .commerce
                    .listings
                    .iter()
                    .filter(|l| l.seller == r)
                    .count()
                    >= 100
                {
                    return Err(t!("logistics.100_active_listings").into());
                }
                self.take_stock(r, i, k, qty);
                let id = self.network.key();
                let listings = &mut self.network.commerce.listings;
                listings.push(Listing {
                    id,
                    seller: r,
                    province: i,
                    good: k,
                    qty,
                    unit,
                    until: self.now + HOURS_48,
                });
                listings.sort_by_key(|l| (l.unit, l.id));
                self.note(
                    "coins",
                    t!("logistics.listed_48h", qty, some_good(k)),
                    Some(i),
                )
            }
            Buy {
                province: i,
                listing,
                qty,
            } => {
                let idx = self
                    .network
                    .commerce
                    .listings
                    .iter()
                    .position(|l| l.id == listing)
                    .ok_or(t!("logistics.listing_unavailable"))?;
                let l = &self.network.commerce.listings[idx];
                let (k, b) = (l.good, l.seller);
                amount(k, qty)?;
                if !self.owns(i) || b == r || l.until <= self.now || qty > l.qty {
                    return Err(t!("logistics.choose_available_quantity_from").into());
                }
                self.check_room(i, k, qty)?;
                let total = l.unit * qty;
                if self.regions[b].gold + total > self.trade.gold_limit(b) {
                    return Err(t!("logistics.seller_treasury_full").into());
                }
                self.pay((total, 0))?;
                self.regions[b].gold += total;
                self.return_stock(r, i, k, qty);
                let listings = &mut self.network.commerce.listings;
                listings[idx].qty -= qty;
                if listings[idx].qty == 0 {
                    listings.remove(idx);
                }
                self.whisper(
                    "coins",
                    t!(
                        "logistics.bought_from_gold",
                        REGIONS[r],
                        qty,
                        some_good(k),
                        REGIONS[b],
                        total
                    ),
                    Some(i),
                    &[b, r],
                )
            }
            Claim(i, k) => {
                if !self.owns(i) || k >= 3 {
                    return Err(t!("logistics.choose_local_reserve").into());
                }
                let qty = self.network.regions[r].reserve[k];
                self.network.regions[r].reserve[k] = 0;
                self.return_stock(r, i, k, qty)
            }
            Store {
                area: a,
                good: k,
                qty,
                withdraw,
            } => {
                amount(k, qty)?;
                let i = self.depot_check(w, a, r)?;
                if withdraw {
                    if self.network.nodes[&a].stock[k] < qty {
                        return Err(t!("logistics.insufficient_warehouse_stock").into());
                    }
                    self.check_room(i, k, qty)?;
                    self.network.nodes.get_mut(&a).unwrap().stock[k] -= qty;
                    self.return_stock(r, i, k, qty)
                } else {
                    if self.available_stock(r, i, k) < qty || self.storage_room(a) < qty {
                        return Err(t!("logistics.check_stock_available_warehouse").into());
                    }
                    self.take_stock(r, i, k, qty);
                    self.network.nodes.get_mut(&a).unwrap().stock[k] += qty;
                }
            }
            Apply(b) | Reply(b, _) | End(b) => {
                if b >= 20 || r == b || !self.human(r) || !self.human(b) {
                    return Err(t!("logistics.choose_another_player").into());
                }
                let c = &mut self.network.commerce;
                let text = match order {
                    Apply(_)
                        if !c.linked(r, b)
                            && !c.pending.contains(&[r, b])
                            && !c.pending.contains(&[b, r]) =>
                    {
                        c.pending.push([r, b]);
                        t!("logistics.cooperation_asked", REGIONS[r], REGIONS[b])
                    }
                    Reply(_, yes) if c.pending.contains(&[b, r]) => {
                        c.pending.retain(|p| *p != [b, r]);
                        if yes {
                            c.links.push([b, r]);
                            t!("logistics.cooperation_accepted", REGIONS[r], REGIONS[b])
                        } else {
                            t!("logistics.cooperation_declined", REGIONS[r], REGIONS[b])
                        }
                    }
                    End(_) if c.linked(r, b) || c.pending.contains(&[r, b]) => {
                        c.links.retain(|p| !p.contains(&b) || !p.contains(&r));
                        c.pending.retain(|p| *p != [r, b]);
                        t!("logistics.cooperation_ended", REGIONS[r], REGIONS[b])
                    }
                    _ => return Err(t!("logistics.cooperation_status_changed").into()),
                };
                self.whisper("branch", text, None, &[b, r])
            }
            Request {
                to,
                good,
                qty,
                pay,
                reward,
            } => {
                amount(good, qty)?;
                let province = self.depot_check(w, to, r)?;
                if !(0..=1_000_000).contains(&reward) || qty > self.storage_room(to) {
                    return Err(t!("logistics.check_reward_available_storage").into());
                }
                if self
                    .network
                    .commerce
                    .offers
                    .iter()
                    .any(|o| o.to == to && o.good == good)
                {
                    return Err(t!("logistics.close_previous_request_resource").into());
                }
                let id = self.network.key();
                self.network.commerce.offers.push(Offer {
                    id,
                    receiver: r,
                    province,
                    to,
                    good,
                    qty,
                    pay,
                    reward,
                });
            }
            Close(id) => {
                let c = &mut self.network.commerce;
                if !c.offers.iter().any(|o| o.id == id && o.receiver == r) {
                    return Err(t!("logistics.unknown_warehouse_request").into());
                }
                c.offers.retain(|o| o.id != id);
                c.routes.retain(|s| s.offer != id);
            }
            Ship {
                from,
                offer,
                frequency,
            } => {
                if frequency != Frequency::Once
                    && self
                        .network
                        .commerce
                        .routes
                        .iter()
                        .any(|s| s.offer == offer && s.from == from)
                {
                    return Err(t!("logistics.already_scheduled").into());
                }
                self.ship(w, r, from, offer)?;
                if frequency != Frequency::Once {
                    let id = self.network.key();
                    self.network.commerce.routes.push(Schedule {
                        id,
                        sender: r,
                        from,
                        offer,
                        frequency,
                        next: self.now + frequency.interval(),
                    });
                }
            }
            Stop(id) => {
                let c = &mut self.network.commerce;
                if !c.routes.iter().any(|s| s.id == id && s.sender == r) {
                    return Err(t!("logistics.unknown_schedule").into());
                }
                c.routes.retain(|s| s.id != id);
            }
        }
        Ok(())
    }
    /// Computer governments offer some of what they have plenty of, so every good is for sale.
    /// The more they have, the less they ask.
    pub(crate) fn sell_surplus(&mut self) {
        for r in 0..20 {
            if r == self.region || self.human(r) {
                continue;
            }
            let Some(province) = self.provinces.iter().position(|p| p.owner == r) else {
                continue;
            };
            for (good, price) in PRICES.surplus_price.into_iter().enumerate().skip(3) {
                let held = self.network.regions[r].reserve[good];
                let c = &self.network.commerce;
                if price == 0
                    || held < SURPLUS + PARCEL
                    || c.listings.iter().any(|l| l.seller == r && l.good == good)
                {
                    continue;
                }
                self.network.regions[r].reserve[good] -= PARCEL;
                let id = self.network.key();
                self.network.commerce.listings.push(Listing {
                    id,
                    seller: r,
                    province,
                    good,
                    qty: PARCEL,
                    unit: (price * (200 - held.min(1000) / 10) / 100).max(1),
                    until: self.now + HOURS_48,
                })
            }
        }
        self.network
            .commerce
            .listings
            .sort_by_key(|l| (l.unit, l.id))
    }
    fn wallet(&mut self, r: usize, pay: Currency) -> &mut i64 {
        match pay {
            Currency::Money => &mut self.regions[r].gold,
            Currency::Bullion => &mut self.network.regions[r].reserve[5],
            Currency::Tokens => &mut self.network.regions[r].tokens,
        }
    }
    fn ship(&mut self, w: &World, r: usize, from: usize, offer: u32) -> Result {
        let o = self
            .network
            .commerce
            .offers
            .iter()
            .find(|o| o.id == offer)
            .cloned()
            .ok_or(t!("logistics.request_closed"))?;
        let b = o.receiver;
        self.depot_check(w, from, r)?;
        self.depot_check(w, o.to, b)?;
        if !self.cooperating(r, b) {
            return Err(t!("logistics.cooperation_required").into());
        }
        if self.network.nodes[&from].stock[o.good] < o.qty {
            return Err(t!("logistics.deposit_requested_goods_warehouse").into());
        }
        if self.storage_room(o.to) < o.qty {
            return Err(t!("logistics.receiving_warehouse_full").into());
        }
        let (trip, blocked) = w.path(
            from,
            o.to,
            &self.open_areas(
                w,
                Travel::Cargo {
                    region: r,
                    partner: b,
                },
            ),
        );
        if !blocked.is_empty() {
            return Err(format!(
                "{} · {}",
                t!("logistics.passage_needed"),
                self.closure(w, &blocked)
            ));
        }
        let funds = self.wallet(b, o.pay);
        if *funds < o.reward {
            return Err(t!("logistics.receiver_cannot_fund_shipment").into());
        }
        *funds -= o.reward;
        self.network.nodes.get_mut(&from).unwrap().stock[o.good] -= o.qty;
        let id = self.network.key();
        self.network.commerce.loads.push(Load {
            id,
            sender: r,
            from,
            terms: o,
            start: self.now,
            end: self.now + trip.duration(self.rules.travel_pct),
            trip,
        });
        self.whisper(
            "truck",
            format!(
                "{} · {}",
                t!("logistics.shipment_dispatched", id),
                t!("logistics.payment_reserved")
            ),
            Some(w.areas[from].province),
            &[r, b],
        );
        Ok(())
    }
    pub(crate) fn finish_commerce(&mut self, w: &World) {
        for l in std::mem::take(&mut self.network.commerce.listings) {
            if l.until <= self.now {
                self.return_stock(l.seller, l.province, l.good, l.qty);
                if !self.human(l.seller) {
                    continue;
                }
                self.whisper(
                    "coins",
                    format!(
                        "{} · {}",
                        t!("logistics.sale_expired"),
                        t!("logistics.returned", l.qty, some_good(l.good))
                    ),
                    None,
                    &[l.seller],
                )
            } else {
                self.network.commerce.listings.push(l)
            }
        }
        for load in std::mem::take(&mut self.network.commerce.loads) {
            if load.end > self.now {
                self.network.commerce.loads.push(load);
                continue;
            }
            let o = load.terms;
            let (r, b) = (load.sender, o.receiver);
            // Older deliveries left from and headed for a warehouse beside the road.
            let from = w.depot(w.areas[load.from].province);
            let to = w.depot(o.province);
            let ok = self.depot_check(w, to, b).is_ok()
                && (!matches!(o.pay, Currency::Money)
                    || self.regions[r].gold + o.reward <= self.trade.gold_limit(r));
            if ok {
                self.network.nodes.get_mut(&to).unwrap().stock[o.good] += o.qty;
                *self.wallet(r, o.pay) += o.reward;
                for (a, peer) in [(r, b), (b, r)] {
                    let p = &mut self.victory.progress[a];
                    p.goods += o.qty as u64;
                    p.partners |= 1 << peer;
                }
            } else {
                *self.wallet(b, o.pay) += o.reward;
                if self.depot_check(w, from, r).is_ok() && self.storage_room(from) >= o.qty {
                    self.network.nodes.get_mut(&from).unwrap().stock[o.good] += o.qty;
                } else {
                    self.return_stock(r, w.areas[load.from].province, o.good, o.qty)
                }
            }
            self.whisper(
                "truck",
                format!(
                    "{} · {} {} · {}",
                    t!("logistics.shipment", load.id),
                    o.qty,
                    some_good(o.good),
                    if ok {
                        t!("logistics.delivered_paid")
                    } else {
                        t!("logistics.returned_refunded")
                    }
                ),
                Some(o.province),
                &[r, b],
            )
        }
        for mut s in std::mem::take(&mut self.network.commerce.routes) {
            if s.next <= self.now {
                if let Err(why) = self.ship(w, s.sender, s.from, s.offer) {
                    self.whisper(
                        "truck",
                        format!("{} · {why}", t!("logistics.schedule_stopped", s.id)),
                        None,
                        &[s.sender],
                    );
                    continue;
                }
                s.next += s.frequency.interval()
            }
            self.network.commerce.routes.push(s)
        }
    }
    pub fn check_commerce(&self, w: &World) -> Result {
        let c = &self.network.commerce;
        let place = |a: usize| w.junction(a) || w.town(a);
        let invalid = |o: &Offer| {
            o.receiver >= 20
                || !place(o.to)
                || o.province != w.areas[o.to].province
                || amount(o.good, o.qty).is_err()
                || !(0..=1_000_000).contains(&o.reward)
        };
        if c.listings.iter().any(|l| {
            l.seller >= 20
                || l.province >= self.provinces.len()
                || l.until <= self.now
                || amount(l.good, l.qty).is_err()
                || !(1..=100_000).contains(&l.unit)
        }) || c.offers.iter().any(|o| invalid(o) || !w.town(o.to))
            || c.loads.iter().any(|l| {
                l.sender >= 20
                    || invalid(&l.terms)
                    || !place(l.from)
                    || l.end <= self.now
                    || !w.valid_path(&l.trip, l.from, l.terms.to)
            })
            || c.routes.iter().any(|s| {
                s.sender >= 20
                    || !w.town(s.from)
                    || s.frequency == Frequency::Once
                    || s.next <= self.now
            })
            || c.links.iter().chain(&c.pending).flatten().any(|&r| r >= 20)
        {
            return Err("Invalid market or warehouse orders".into());
        }
        Ok(())
    }
}
