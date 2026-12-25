//! The market between governments. Whoever asks for goods sets the payment aside at once, and
//! whoever sells sets the goods aside. Anyone who takes the other side settles the trade with one
//! click, and the goods set out on their own.
use crate::{
    camp::MAX_STOCK,
    catalog::{GOODS, HOURS_48, PRICES, some_good},
    game::{Game, MAX_FUNDS, number},
    geo::{REGIONS, World},
    language::readable,
    network::Result,
    shipping::Trip,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Commerce {
    pub listings: Vec<Listing>,
    pub loads: Vec<Load>,
}
/// Gold of the treasury, or units of a good. Nobody trades tokens.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Payment {
    pub good: Option<usize>,
    pub amount: i64,
}
impl Payment {
    pub fn label(self) -> String {
        match self.good {
            Some(k) => t!("logistics.lot", number(self.amount), some_good(k)),
            None => t!("treaty.gold", number(self.amount)),
        }
    }
    fn valid(self) -> bool {
        let most = self.good.map_or(MAX_FUNDS, |_| MAX_STOCK);
        self.good.is_none_or(|k| k < GOODS) && (1..=most).contains(&self.amount)
    }
}
/// Who sees a listing and may take it.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum Audience {
    #[default]
    Market,
    Coalition,
    Player(usize),
}
/// Goods for sale, or goods that somebody asks for.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Listing {
    pub id: u32,
    #[serde(alias = "seller")]
    pub owner: usize,
    /// The owner asks for the goods and pays the price. Otherwise the goods are for sale.
    #[serde(default)]
    pub wanted: bool,
    /// Where the goods arrive or leave from.
    pub province: usize,
    pub good: usize,
    pub qty: i64,
    /// For all the goods together.
    #[serde(default)]
    pub price: Payment,
    #[serde(default)]
    pub audience: Audience,
    /// Computer governments renew their sales. A player withdraws a listing or leaves it open.
    pub until: i64,
    /// Older campaigns asked for gold by the unit.
    #[serde(default, skip_serializing)]
    unit: i64,
}
impl Listing {
    /// What its owner has set aside.
    pub fn gives(&self) -> Payment {
        if self.wanted { self.price } else { self.lot() }
    }
    /// What it takes to accept it.
    pub fn asks(&self) -> Payment {
        if self.wanted { self.lot() } else { self.price }
    }
    pub fn lot(&self) -> Payment {
        Payment {
            good: Some(self.good),
            amount: self.qty,
        }
    }
}
/// Goods on the road to whoever bought them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Load {
    pub id: u32,
    pub sender: usize,
    pub from: usize,
    pub terms: Terms,
    pub start: i64,
    pub end: i64,
    pub trip: Trip,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Terms {
    pub receiver: usize,
    pub province: usize,
    pub to: usize,
    pub good: usize,
    pub qty: i64,
    /// Older campaigns paid the sender on arrival.
    #[serde(default, skip_serializing)]
    pay: String,
    #[serde(default, skip_serializing)]
    reward: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    /// Ask for goods, or offer them. What the player gives is set aside at once.
    Post {
        province: usize,
        wanted: bool,
        good: usize,
        qty: i64,
        price: Payment,
        audience: Audience,
    },
    /// Buy what a listing sells or send what it asks for. Bought goods go to the province.
    Take {
        listing: u32,
        province: usize,
    },
    /// Withdraw an own listing, or decline one for this player alone.
    Close(u32),
    Claim(usize, usize),
    Store {
        area: usize,
        good: usize,
        qty: i64,
        withdraw: bool,
    },
}
impl Commerce {
    pub fn next(&self) -> Option<i64> {
        // Every midnight closes a step, so what ends then needs no stop of its own.
        self.listings
            .iter()
            .map(|l| l.until)
            .filter(|&t| t < i64::MAX && t % 1440 != 0)
            .chain(self.loads.iter().map(|l| l.end))
            .min()
    }
    /// What a player has to answer: the listings for this player alone.
    pub fn addressed(&self, r: usize) -> impl Iterator<Item = &Listing> {
        let own = move |l: &&Listing| l.audience == Audience::Player(r);
        self.listings.iter().filter(own)
    }
}
/// What a computer government keeps of a good before it sells any, and how much it offers.
const SURPLUS: i64 = 150;
const PARCEL: i64 = 50;
/// Listings that one government keeps open.
const LISTINGS: usize = 100;
fn amount(k: usize, n: i64) -> Result {
    if k >= GOODS || !(1..=MAX_STOCK).contains(&n) {
        return Err(t!("logistics.choose_resource_positive_quantity").into());
    }
    Ok(())
}
impl Game {
    /// Whether a government sees a listing of another one.
    pub fn sees_listing(&self, r: usize, l: &Listing) -> bool {
        match l.audience {
            Audience::Market => true,
            Audience::Coalition => self.partners(l.owner, r),
            Audience::Player(b) => b == r,
        }
    }
    /// All that a government can pay with: gold, or a good in its towns, its warehouses and
    /// the reserve of the region.
    pub fn funds(&self, r: usize, good: Option<usize>) -> i64 {
        let Some(k) = good else {
            return self.regions[r].gold.max(0);
        };
        let own = |i: usize| self.provinces[i].owner == r;
        let towns = self.camps.iter().enumerate().filter(|&(i, _)| own(i));
        let towns: i64 = match k {
            0..3 => towns.map(|(_, c)| c.stores[k] / 5).sum(),
            _ => 0,
        };
        let kept = self.network.nodes.values().filter(|n| own(n.province));
        self.network.regions[r].reserve[k] + towns + kept.map(|n| n.stock[k]).sum::<i64>()
    }
    /// Take a payment from a government and name the town that sends it. Warehouses give first,
    /// because nobody lives on what they keep, and then the towns that have most.
    fn charge(&mut self, r: usize, i: usize, p: Payment) -> usize {
        let Some(k) = p.good else {
            self.regions[r].gold -= p.amount;
            self.trade.today[r] -= p.amount;
            return i;
        };
        let mut left = p.amount;
        let mut from = None;
        let mut give = |town: usize, held: &mut i64, unit: i64| {
            let n = left.min(*held / unit);
            *held -= n * unit;
            left -= n;
            if n > 0 {
                from.get_or_insert(town);
            }
        };
        let own = |i: usize| self.provinces[i].owner == r;
        for n in self.network.nodes.values_mut() {
            if own(n.province) {
                give(n.province, &mut n.stock[k], 1)
            }
        }
        give(i, &mut self.network.regions[r].reserve[k], 1);
        if k < 3 {
            let mut towns: Vec<_> = self.camps.iter_mut().enumerate().collect();
            towns.retain(|&(j, _)| own(j));
            towns.sort_by_key(|(_, c)| std::cmp::Reverse(c.stores[k]));
            for (j, c) in towns {
                give(j, &mut c.stores[k], 5)
            }
        }
        from.unwrap_or(i)
    }
    /// Give a payment to a government. Food, wood and stone go to the town, then to any other
    /// with room, and the rest waits in the reserve of the region.
    fn credit(&mut self, r: usize, i: usize, p: Payment) {
        let Some(k) = p.good else {
            let v = &mut self.regions[r].gold;
            *v = (*v + p.amount).min(self.trade.gold_limit(r));
            self.trade.today[r] += p.amount;
            return;
        };
        let mut left = p.amount;
        if k < 3 {
            for j in std::iter::once(i).chain(0..self.camps.len()) {
                if self.provinces[j].owner == r {
                    let stock = &mut self.camps[j].stores[k];
                    let room = MAX_STOCK - self.trade.incoming(j)[k] - (*stock + 4) / 5;
                    let n = left.min(room.max(0));
                    *stock += 5 * n;
                    left -= n
                }
            }
        }
        self.network.regions[r].reserve[k] += left
    }
    /// The town of a listing, or the capital once that town is lost.
    fn branch(&self, l: &Listing) -> usize {
        if self.provinces[l.province].owner == l.owner {
            l.province
        } else {
            self.capital(l.owner)
        }
    }
    /// Give the owner back what a listing has set aside.
    fn refund(&mut self, l: &Listing) {
        self.credit(l.owner, l.province, l.gives())
    }
    /// The listings of a government that has lost its player or its last province, and those for
    /// it alone, go back to their owners.
    pub(crate) fn leave_market(&mut self, r: usize) {
        for l in std::mem::take(&mut self.network.commerce.listings) {
            if l.owner != r && l.audience != Audience::Player(r) {
                self.network.commerce.listings.push(l);
                continue;
            }
            self.refund(&l);
            if l.owner != r {
                let text = t!("logistics.came_back", l.gives().label());
                self.whisper("coins", text, None, &[l.owner])
            }
        }
    }
    /// Goods on their way to a province from the market.
    pub fn arriving(&self, i: usize, k: usize) -> i64 {
        let loads = self.network.commerce.loads.iter().map(|l| &l.terms);
        loads
            .filter(|o| o.province == i && o.good == k)
            .map(|o| o.qty)
            .sum()
    }
    pub fn storage_room(&self, a: usize) -> i64 {
        PRICES.warehouse_capacity - self.network.nodes[&a].stock.iter().sum::<i64>()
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
            Post {
                province,
                wanted,
                good,
                qty,
                price,
                audience,
            } => {
                amount(good, qty)?;
                if !self.owns(province) || !price.valid() || price.good == Some(good) {
                    return Err(t!("logistics.choose_price").into());
                }
                match audience {
                    Audience::Market => (),
                    Audience::Coalition => {
                        if !(0..REGIONS.len()).any(|b| self.partners(r, b)) {
                            return Err(t!("logistics.nobody_else_coalition").into());
                        }
                    }
                    Audience::Player(b) => {
                        if b == r || !self.human(b) || !self.active_region(b) {
                            return Err(t!("logistics.choose_another_player").into());
                        }
                        if let Some(why) = self.diplomacy.block(r, b) {
                            return Err(why.into());
                        }
                    }
                }
                let own = |l: &&Listing| l.owner == r;
                if self.network.commerce.listings.iter().filter(own).count() >= LISTINGS {
                    return Err(t!("logistics.close_one_first", LISTINGS));
                }
                let mut l = Listing {
                    id: 0,
                    owner: r,
                    wanted,
                    province,
                    good,
                    qty,
                    price,
                    audience,
                    until: i64::MAX,
                    unit: 0,
                };
                self.afford(l.gives())?;
                l.id = self.network.key();
                let from = self.charge(r, province, l.gives());
                if !wanted {
                    l.province = from
                }
                let (lot, price) = (l.lot().label(), l.price.label());
                self.network.commerce.listings.push(l);
                let text = if wanted {
                    t!("logistics.asked", lot, price)
                } else {
                    t!("logistics.offered", lot, price)
                };
                self.note("coins", text, Some(province));
                if let Audience::Player(b) = audience {
                    let text = if wanted {
                        t!("logistics.asks_you", REGIONS[r], lot, price)
                    } else {
                        t!("logistics.offers_you", REGIONS[r], lot, price)
                    };
                    self.whisper("coins", text, None, &[b])
                }
            }
            Take { listing, province } => {
                let c = &self.network.commerce;
                let at = c.listings.iter().position(|l| l.id == listing);
                let at = at.ok_or(t!("logistics.listing_unavailable"))?;
                self.take_check(&c.listings[at])?;
                if !self.owns(province) {
                    return Err(t!("game.select_province_you_control").into());
                }
                let l = self.network.commerce.listings.remove(at);
                let (b, there) = (l.owner, self.branch(&l));
                let paid = self.charge(r, province, l.asks());
                if l.wanted {
                    self.credit(r, province, l.price);
                    self.deliver(w, &l, (r, paid), (b, there))
                } else {
                    self.credit(b, there, l.price);
                    self.deliver(w, &l, (b, there), (r, province))
                }
            }
            Close(id) => {
                let c = &mut self.network.commerce;
                let mine = |l: &Listing| l.owner == r || l.audience == Audience::Player(r);
                let at = c.listings.iter().position(|l| l.id == id && mine(l));
                let at = at.ok_or(t!("logistics.listing_unavailable"))?;
                let l = c.listings.remove(at);
                self.refund(&l);
                let back = t!("logistics.came_back", l.gives().label());
                if l.owner == r {
                    self.note("coins", back, None)
                } else {
                    let text = format!("{} · {back}", t!("logistics.declined", REGIONS[r]));
                    self.whisper("coins", text, None, &[l.owner])
                }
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
        }
        Ok(())
    }
    /// Whether the commanding government has that much to give.
    fn afford(&self, p: Payment) -> Result {
        let amount = self.funds(self.region, p.good);
        if amount < p.amount {
            let held = Payment { amount, ..p };
            return Err(t!("logistics.you_have", held.label()));
        }
        Ok(())
    }
    /// Whether the commanding government can take a listing now. The screen shows the reason.
    pub fn take_check(&self, l: &Listing) -> Result {
        let r = self.region;
        if l.owner == r || !self.sees_listing(r, l) || l.until <= self.now {
            return Err(t!("logistics.listing_unavailable").into());
        }
        if let Some(why) = self.diplomacy.block(r, l.owner) {
            return Err(why.into());
        }
        self.afford(l.asks())?;
        let paid = if l.wanted { r } else { l.owner };
        if l.price.good.is_none()
            && self.regions[paid].gold + l.price.amount > self.trade.gold_limit(paid)
        {
            return Err(t!("logistics.treasury_full").into());
        }
        Ok(())
    }
    /// Send traded goods from the town of one government to the town of another. Merchants may
    /// use every road, so nothing holds them up.
    fn deliver(
        &mut self,
        w: &World,
        l: &Listing,
        (sender, from): (usize, usize),
        (receiver, to): (usize, usize),
    ) {
        let trip = w.itinerary(from, to);
        let id = self.network.key();
        self.network.commerce.loads.push(Load {
            id,
            sender,
            from: w.depot(from),
            terms: Terms {
                receiver,
                province: to,
                to: w.depot(to),
                good: l.good,
                qty: l.qty,
                pay: String::new(),
                reward: 0,
            },
            start: self.now,
            end: self.now + trip.duration(self.rules.travel_pct),
            trip,
        });
        self.whisper(
            "truck",
            t!(
                "logistics.traded",
                REGIONS[sender],
                l.lot().label(),
                REGIONS[receiver],
                l.price.label()
            ),
            Some(to),
            &[sender, receiver],
        )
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
                    || c.listings.iter().any(|l| l.owner == r && l.good == good)
                {
                    continue;
                }
                self.network.regions[r].reserve[good] -= PARCEL;
                let id = self.network.key();
                self.network.commerce.listings.push(Listing {
                    id,
                    owner: r,
                    wanted: false,
                    province,
                    good,
                    qty: PARCEL,
                    price: Payment {
                        good: None,
                        amount: PARCEL * (price * (200 - held.min(1000) / 10) / 100).max(1),
                    },
                    audience: Audience::Market,
                    until: self.now + HOURS_48,
                    unit: 0,
                })
            }
        }
    }
    pub(crate) fn finish_commerce(&mut self, w: &World) {
        for l in std::mem::take(&mut self.network.commerce.listings) {
            if l.until > self.now {
                self.network.commerce.listings.push(l);
                continue;
            }
            self.refund(&l);
            if self.human(l.owner) {
                let text = t!("logistics.came_back", l.gives().label());
                self.whisper("coins", text, None, &[l.owner])
            }
        }
        for load in std::mem::take(&mut self.network.commerce.loads) {
            if load.end > self.now {
                self.network.commerce.loads.push(load);
                continue;
            }
            let o = load.terms;
            let lot = Payment {
                good: Some(o.good),
                amount: o.qty,
            };
            self.credit(o.receiver, o.province, lot);
            self.victory.delivery(load.sender, o.receiver, o.qty as u64);
            self.whisper(
                "truck",
                t!(
                    "logistics.arrived",
                    lot.label(),
                    REGIONS[load.sender],
                    w.places[o.province].city()
                ),
                Some(o.province),
                &[o.receiver],
            )
        }
    }
    /// Older campaigns priced each unit in gold and paid for a delivery when it arrived. Their
    /// history also tells of agreements that no longer exist.
    pub(crate) fn upgrade_market(&mut self) {
        self.log.retain(|e| readable(&e.message));
        for l in &mut self.network.commerce.listings {
            l.price.amount += std::mem::take(&mut l.unit) * l.qty
        }
        for i in 0..self.network.commerce.loads.len() {
            let load = &mut self.network.commerce.loads[i];
            let (r, i) = (load.sender, load.terms.province);
            let amount = std::mem::take(&mut load.terms.reward);
            match std::mem::take(&mut load.terms.pay).as_str() {
                "Money" => self.credit(r, i, Payment { good: None, amount }),
                "Bullion" => self.network.regions[r].reserve[5] += amount,
                "Tokens" => self.network.regions[r].tokens += amount,
                _ => (),
            }
        }
    }
    pub fn check_commerce(&self, w: &World) -> Result {
        let c = &self.network.commerce;
        let place = |a: usize| w.junction(a) || w.town(a);
        if c.listings.iter().any(|l| {
            l.owner >= 20
                || l.province >= self.provinces.len()
                || l.until <= self.now
                || amount(l.good, l.qty).is_err()
                || !l.price.valid()
                || matches!(l.audience, Audience::Player(b) if b >= 20)
        }) || c.loads.iter().any(|l| {
            l.sender >= 20
                || l.terms.receiver >= 20
                || !place(l.from)
                || !place(l.terms.to)
                || l.terms.province != w.areas[l.terms.to].province
                || amount(l.terms.good, l.terms.qty).is_err()
                || l.end <= self.now
                || !w.valid_path(&l.trip, l.from, l.terms.to)
        }) {
            return Err("Invalid market orders".into());
        }
        Ok(())
    }
}
