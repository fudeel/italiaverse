//! The market between governments. Whoever asks for goods sets the payment aside at once, and
//! whoever sells sets the goods aside. Buyers take as much of an offer as they like. Anyone who
//! takes the other side settles the trade with one click, and the goods set out on their own.
//! Everybody trades for gold. A region with a warehouse also trades one good for another.
use crate::{
    camp::MAX_STOCK,
    catalog::{GOODS, HOURS_48, PRICES, some_good},
    economy::LOT,
    game::{Game, MAX_FUNDS, number},
    geo::{REGIONS, World},
    language::readable,
    network::Result,
    shipping::Trip,
    warehouse::{MAX_TRUCKS, trucks_for},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Commerce {
    pub listings: Vec<Listing>,
    pub loads: Vec<Load>,
    /// The host has opened the market with the first goods of the computer governments.
    #[serde(default)]
    pub open: bool,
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
    /// How many units the offer had and what they cost, once somebody has bought a part of it.
    /// The rest keeps the price of a unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted: Option<(i64, i64)>,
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
    fn rate(&self) -> (i64, i64) {
        self.posted.unwrap_or((self.qty, self.price.amount))
    }
    /// The price of one unit.
    pub fn unit_price(&self) -> f64 {
        let (qty, amount) = self.rate();
        amount as f64 / qty as f64
    }
    /// A part of an offer, at the same price for a unit. A request takes everything or nothing.
    pub fn part(&self, qty: i64) -> Option<Self> {
        if qty == self.qty {
            return Some(self.clone());
        }
        if self.wanted || !(1..self.qty).contains(&qty) {
            return None;
        }
        let (all, amount) = self.rate();
        Some(Self {
            qty,
            price: Payment {
                amount: (amount * qty + all - 1) / all,
                ..self.price
            },
            posted: Some((all, amount)),
            ..self.clone()
        })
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
    /// The trucks of the warehouse that sends the goods, and its province. Without enough of them
    /// at home, carriers take the goods.
    #[serde(default)]
    pub trucks: u32,
    #[serde(default)]
    pub base: usize,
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
    /// Buy a part of what a listing sells.
    Buy {
        listing: u32,
        province: usize,
        qty: i64,
    },
    /// Pay a computer government for a part of its offer with a good instead of gold.
    Swap {
        listing: u32,
        province: usize,
        qty: i64,
        good: usize,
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
/// The most food, wood or stone that a computer government offers at once.
const BULK: i64 = 500;
/// Listings that one government keeps open.
const LISTINGS: usize = 100;
/// What a computer government counts a good for when somebody pays with it: gold for a number of
/// units. No computer government ever sells it for less, so nobody gains by going in circles.
fn worth(k: usize) -> Option<(i64, i64)> {
    let x = &PRICES.exchange;
    let (gold, units) = match k {
        0..3 => ([x.food_lot, x.wood_lot, x.stone_lot][k], LOT),
        _ => (*PRICES.surplus_price.get(k)?, 1),
    };
    (gold > 0).then_some((gold, units))
}
/// How much of one good, or of gold, is worth as much as an amount of another good. It is only a
/// suggestion. Players agree on what they like.
pub fn fair(n: i64, good: usize, other: Option<usize>) -> Option<i64> {
    let (gold, units) = worth(good)?;
    let (price, per) = other.map_or(Some((1, 1)), worth)?;
    Some((n * gold * per / (units * price)).max(1))
}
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
    /// Whether a government trades goods for goods. It takes a warehouse in any of its provinces.
    pub fn barters(&self, r: usize) -> bool {
        let mut depots = self.network.nodes.values().filter(|n| n.warehouse);
        depots.any(|n| self.provinces[n.province].owner == r)
    }
    /// An offer of a computer government with its price in a good instead of gold. Players name
    /// their price themselves.
    pub fn in_goods(&self, l: &Listing, k: usize) -> Option<Listing> {
        let (gold, units) = worth(k)?;
        if l.wanted || l.price.good.is_some() || l.good == k || self.human(l.owner) {
            return None;
        }
        Some(Listing {
            price: Payment {
                good: Some(k),
                amount: (l.price.amount * units + gold - 1) / gold,
            },
            posted: None,
            ..l.clone()
        })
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
    /// because nobody lives on what they keep. Then the towns that have most give, down to the
    /// same level, so that none of them is left with nothing while another is full.
    fn charge(&mut self, r: usize, i: usize, p: Payment) -> usize {
        let Some(k) = p.good else {
            self.regions[r].gold -= p.amount;
            self.trade.today[r] -= p.amount;
            return i;
        };
        let mut left = p.amount;
        let mut from = None;
        let mut give = |town: usize, held: &mut i64, unit: i64, keep: i64| {
            let n = left.min(*held / unit - keep).max(0);
            *held -= n * unit;
            left -= n;
            if n > 0 {
                from.get_or_insert(town);
            }
            left
        };
        let own = |i: usize| self.provinces[i].owner == r;
        for n in self.network.nodes.values_mut() {
            if own(n.province) {
                give(n.province, &mut n.stock[k], 1, 0);
            }
        }
        let rest = give(i, &mut self.network.regions[r].reserve[k], 1, 0);
        if k < 3 {
            let mut towns: Vec<_> = self.camps.iter_mut().enumerate().collect();
            towns.retain(|&(j, _)| own(j));
            towns.sort_by_key(|(_, c)| std::cmp::Reverse(c.stores[k]));
            let (mut keep, mut over) = (0, MAX_STOCK + 1);
            while over - keep > 1 {
                let level = (keep + over) / 2;
                let above = towns.iter().map(|(_, c)| (c.stores[k] / 5 - level).max(0));
                if above.sum::<i64>() >= rest {
                    keep = level
                } else {
                    over = level
                }
            }
            for (j, c) in towns {
                give(j, &mut c.stores[k], 5, keep);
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
                if price.good.is_some() && !self.barters(r) {
                    return Err(t!("logistics.needs_warehouse").into());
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
                    posted: None,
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
            Take { listing, province } => self.take(w, listing, province, None, None)?,
            Buy {
                listing,
                province,
                qty,
            } => self.take(w, listing, province, Some(qty), None)?,
            Swap {
                listing,
                province,
                qty,
                good,
            } => self.take(w, listing, province, Some(qty), Some(good))?,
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
    /// Settle a listing with the commanding government, all of it or a part of an offer, for its
    /// price or for a good instead of gold.
    fn take(
        &mut self,
        w: &World,
        listing: u32,
        province: usize,
        qty: Option<i64>,
        good: Option<usize>,
    ) -> Result {
        let r = self.region;
        let gone = t!("logistics.listing_unavailable");
        let listings = &self.network.commerce.listings;
        let at = listings.iter().position(|l| l.id == listing).ok_or(gone)?;
        let all = &listings[at];
        let l = all.part(qty.unwrap_or(all.qty)).ok_or(gone)?;
        let rest = all.part(all.qty - l.qty);
        let l = match good {
            Some(k) => self.in_goods(&l, k).ok_or(gone)?,
            None => l,
        };
        self.take_check(&l)?;
        if !self.owns(province) {
            return Err(t!("game.select_province_you_control").into());
        }
        let listings = &mut self.network.commerce.listings;
        match rest {
            Some(rest) => listings[at] = rest,
            None => _ = listings.remove(at),
        }
        let (b, there) = (l.owner, self.branch(&l));
        let paid = self.charge(r, province, l.asks());
        if l.wanted {
            self.credit(r, province, l.price);
            self.deliver(w, &l, (r, paid), (b, there))
        } else {
            self.credit(b, there, l.price);
            self.deliver(w, &l, (b, there), (r, province))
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
        if l.price.good.is_some() && !self.barters(r) {
            return Err(t!("logistics.needs_warehouse").into());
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
        let needed = trucks_for(l.qty);
        let trucks = if self.free_trucks(w, from) >= needed {
            needed
        } else {
            0
        };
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
            trucks,
            base: from,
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
    /// What a computer government can sell of a good: the province it comes from, how much of it
    /// and the price. The more there is, the less it costs.
    fn surplus(&self, w: &World, r: usize, k: usize, first: bool) -> Option<(usize, i64, i64)> {
        let cheaper = |price: i64, held: i64| price * (200 - held.min(1000) / 10) / 100;
        let mut own = (0..self.provinces.len()).filter(|&i| self.provinces[i].owner == r);
        if k >= 3 {
            let held = self.network.regions[r].reserve[k];
            let price = PRICES.surplus_price[k];
            let enough = price > 0 && held >= SURPLUS + PARCEL;
            let unit = cheaper(price, held).max(1);
            return own
                .next()
                .filter(|_| enough)
                .map(|i| (i, PARCEL, PARCEL * unit));
        }
        // Food, wood and stone come from the town that can spare most of them. At midnight it keeps
        // what its people use now and a day later, and a little more. For the first offers it only
        // keeps the little, or a young campaign would have none.
        let spare = |i: usize| {
            let used = self.used(i, k);
            let held = self.available_stock(r, i, k);
            let left = if first {
                held
            } else {
                held.min(self.forecast_stock(w, i, k)) - used
            };
            left - used / 5
        };
        let (most, i) = own.map(|i| (spare(i), i)).max()?;
        let lots = most.min(BULK) / PARCEL;
        let x = &PRICES.exchange;
        let base = [x.food_lot, x.wood_lot, x.stone_lot][k] + self.provinces[i].wealth as i64 / 15;
        let lot = cheaper(base, self.available_stock(r, i, k)).max(1);
        (lots > 0).then_some((i, lots * PARCEL, lots * lot))
    }
    /// The first goods for sale, before any midnight brings them. A campaign from before computer
    /// governments sold food, wood and stone gets them when it loads. A world straight from
    /// `Game::new` waits for midnight.
    pub fn open_market(&mut self, w: &World) {
        if !std::mem::replace(&mut self.network.commerce.open, true) {
            self.sell_surplus(w, true)
        }
    }
    /// Computer governments offer some of what they have plenty of, so every good is for sale.
    /// What buyers have left of an offer goes home first, and a full one takes its place.
    pub(crate) fn sell_surplus(&mut self, w: &World, first: bool) {
        for l in std::mem::take(&mut self.network.commerce.listings) {
            if l.posted.is_some() && l.owner != self.region && !self.human(l.owner) {
                self.refund(&l)
            } else {
                self.network.commerce.listings.push(l)
            }
        }
        for r in 0..20 {
            if r == self.region || self.human(r) {
                continue;
            }
            for good in 0..GOODS {
                let listings = &self.network.commerce.listings;
                if listings.iter().any(|l| l.owner == r && l.good == good) {
                    continue;
                }
                let Some((province, qty, amount)) = self.surplus(w, r, good, first) else {
                    continue;
                };
                self.take_stock(r, province, good, qty);
                let id = self.network.key();
                self.network.commerce.listings.push(Listing {
                    id,
                    owner: r,
                    wanted: false,
                    province,
                    good,
                    qty,
                    price: Payment { good: None, amount },
                    audience: Audience::Market,
                    // Two midnights later, also for the first ones, which come during a day.
                    until: self.now - self.now % 1440 + HOURS_48,
                    posted: None,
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
                || l.posted
                    .is_some_and(|(n, price)| n < l.qty || price < l.price.amount)
                || matches!(l.audience, Audience::Player(b) if b >= 20)
        }) || c.loads.iter().any(|l| {
            l.sender >= 20
                || l.terms.receiver >= 20
                || !place(l.from)
                || !place(l.terms.to)
                || l.terms.province != w.areas[l.terms.to].province
                || amount(l.terms.good, l.terms.qty).is_err()
                || l.end <= self.now
                || l.trucks > MAX_TRUCKS
                || l.base >= self.provinces.len()
                || !w.valid_path(&l.trip, l.from, l.terms.to)
        }) {
            return Err("Invalid market orders".into());
        }
        Ok(())
    }
}
