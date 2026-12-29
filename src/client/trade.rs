//! The market, where the whole region buys and sells for gold. Whoever buys picks a good and
//! finds what others sell of it, the cheapest first. **Buy** opens a small window with a
//! quantity, what it costs and OK. The goods travel on their own.
use super::{
    art::{crest, icon},
    economy::{BARTER, MARKET, coin, strip, sum, trade_of},
    region::action,
    ui::button,
    warehouse::{BUY, SELL, order, segments},
    *,
};
use crate::{
    camp::MAX_STOCK,
    catalog::GOODS,
    economy::{Deal, LOT, MAX_LOTS, Quote},
    language::decimal,
    logistics::{Action as Trade, Audience, Listing, Payment},
};
use std::fmt::Write;

/// What the player is about to sell, and where bought goods go.
pub struct Bid {
    pub qty: i64,
    /// Gold for the whole offer, as far as it is written.
    pub price: i64,
    /// Where bought food, wood and stone go instead of the capital.
    pub town: Option<usize>,
    /// The newest own listing. The form is empty again after each.
    pub last: u32,
}
impl Default for Bid {
    fn default() -> Self {
        Self {
            qty: 100,
            price: 0,
            town: None,
            last: 0,
        }
    }
}
/// What the small window is about: an offer to pay in gold, an offer to pay in goods, or a good
/// that goes in or out of the warehouse.
#[derive(Clone, Copy, PartialEq)]
pub enum Counter {
    Buy(u32),
    Swap(u32),
    Shelf(usize),
}
/// The small window with one number.
pub struct Till {
    pub counter: Counter,
    pub qty: i64,
}
pub fn badge(n: usize) -> String {
    match n {
        0 => String::new(),
        n => format!("<b class='badge'>{n}</b>"),
    }
}
/// The price of one unit, with decimals only where it has some.
pub fn each(v: f64) -> String {
    if (v - v.round()).abs() < 0.005 && v >= 1. {
        number(v.round() as i64)
    } else {
        decimal(v.max(0.01), 2)
    }
}

impl App {
    /// Where bought goods go: the town that the player chose, or the capital.
    pub fn stall(&self) -> usize {
        let chosen = self.bid.town.filter(|&i| self.g.owns(i));
        chosen.unwrap_or_else(|| self.g.home(&self.w))
    }
    /// The own town with most of a good. It sells to the towns of others.
    pub fn fullest(&self, k: usize) -> usize {
        let g = &self.g;
        let own = (0..g.provinces.len()).filter(|&i| g.owns(i));
        own.max_by_key(|&i| g.available_stock(g.region, i, k))
            .unwrap_or(self.selected)
    }
    /// Listings for this player alone that wait for an answer.
    pub fn invitations(&self) -> usize {
        let c = &self.g.network.commerce;
        c.addressed(self.g.region).count()
    }
    /// The page that the market button opens: the exchange when somebody waits for an answer.
    pub fn market_door(&self) -> usize {
        if self.invitations() > 0 {
            BARTER
        } else {
            MARKET
        }
    }
    pub fn open_market(&mut self) {
        self.mode(1);
        self.turn_page(self.market_door());
        self.show = true;
        self.redraw()
    }
    /// Show the market with a good on it, ready to buy. It goes to the town if there is one.
    pub fn start_trade(&mut self, good: usize, town: Option<usize>) {
        if !self.g.active_region(self.g.region) {
            notice(t!("warehouse.region_needs_province_first_2"));
            return;
        }
        self.mode(1);
        self.turn_page(MARKET);
        self.show = true;
        self.market_good = good.min(GOODS - 1);
        self.trade_side = BUY;
        self.bid.town = town.or(self.bid.town);
        self.redraw()
    }
    pub fn market_page(&self) -> String {
        let g = &self.g;
        let k = self.market_good;
        let buying = self.trade_side == BUY;
        let mut s = segments(
            "trade-side",
            self.trade_side as i64,
            [
                (BUY as i64, t!("warehouse.buy")),
                (SELL as i64, t!("warehouse.sell")),
            ]
            .into_iter(),
        );
        s += &strip("goods", Some(k), 0..GOODS, |k| {
            if !buying {
                return ("", economy::short(g.funds(g.region, Some(k))));
            }
            match self.lowest(k) {
                Some(v) => ("price", each(v)),
                None => ("still", "–".into()),
            }
        });
        write!(
            s,
            "<div class='ware'><b>{}</b><span>{}</span></div>",
            good(k),
            t!("trade.held", number(g.funds(g.region, Some(k))))
        )
        .unwrap();
        if buying {
            s += &self.offer_list()
        } else {
            s += &self.sell_form();
            write!(s, "<div id='town-trades'>{}</div>", self.town_trades()).unwrap()
        }
        s += &self.own_listings(true);
        s + &self.on_the_road()
    }
    /// What others sell of a good to everybody for gold, from the lowest price to the highest.
    /// Governments that do not trade with the player come last.
    pub fn for_sale(&self, k: usize) -> Vec<&Listing> {
        let g = &self.g;
        let closed = |l: &Listing| g.diplomacy.block(g.region, l.owner).is_some();
        let open = |l: &&Listing| !l.wanted && l.price.good.is_none();
        let all = g.network.commerce.listings.iter().filter(open);
        let mut list: Vec<_> = all
            .filter(|l| l.good == k && l.owner != g.region && l.audience == Audience::Market)
            .collect();
        list.sort_by(|a, b| {
            let price = a.unit_price().total_cmp(&b.unit_price());
            closed(a).cmp(&closed(b)).then(price).then(a.id.cmp(&b.id))
        });
        list
    }
    /// What a unit of a good costs at least now, in gold.
    pub fn lowest(&self, k: usize) -> Option<f64> {
        let g = &self.g;
        let first = self.for_sale(k).into_iter().next()?;
        let open = g.diplomacy.block(g.region, first.owner).is_none();
        open.then(|| first.unit_price())
    }
    fn offer_list(&self) -> String {
        let list = self.for_sale(self.market_good);
        if list.is_empty() {
            return format!("<p class='tip'>{}</p>", t!("trade.nobody_sells"));
        }
        let rows = list
            .into_iter()
            .map(|l| self.offer_row(l, l.unit_price(), Counter::Buy(l.id), t!("warehouse.buy")));
        rows.collect()
    }
    /// Who sells, how much, the price of one, and the button that opens the small window.
    pub fn offer_row(&self, l: &Listing, unit: f64, counter: Counter, label: &str) -> String {
        let (key, price) = match counter {
            Counter::Swap(_) => ("swap", Some(self.swap.give)),
            _ => ("buy", None),
        };
        let open = self.till.as_ref().is_some_and(|t| t.counter == counter);
        // Without a warehouse the page says once what is missing.
        let why = match counter {
            Counter::Swap(_) if !self.g.barters(self.g.region) => Some(String::new()),
            _ => self
                .g
                .diplomacy
                .block(self.g.region, l.owner)
                .map(Into::into),
        };
        let mut s = format!(
            "<div class='sale' data-open='{open}'>{}<div><b>{}</b><small>{}{}</small></div><strong>{}{}</strong><button type='button' class='tiny fill' data-action='till:{key}:{}' aria-expanded='{open}' {}>{label}</button></div>",
            crest(l.owner),
            self.leader(l.owner),
            sum(l.lot()),
            why.as_ref()
                .filter(|why| !why.is_empty())
                .map_or(String::new(), |why| format!(
                    "<em class='missing'>{why}</em>"
                )),
            each(unit),
            coin(price),
            l.id,
            if why.is_some() { "disabled" } else { "" }
        );
        if open {
            s += &self.till_view()
        }
        s
    }
    /// The listing of the small window at its quantity, in what the player pays with.
    fn picked(&self, counter: Counter, qty: i64) -> Option<Listing> {
        let (Counter::Buy(id) | Counter::Swap(id)) = counter else {
            return None;
        };
        let mut all = self.g.network.commerce.listings.iter();
        let l = all.find(|l| l.id == id)?.part(qty)?;
        match counter {
            Counter::Swap(_) => self.g.in_goods(&l, self.swap.give),
            _ => Some(l),
        }
    }
    /// The most that the small window takes, and how much of it the player can pay.
    fn reach(&self, counter: Counter) -> (i64, i64) {
        let g = &self.g;
        let (Counter::Buy(id) | Counter::Swap(id)) = counter else {
            let Counter::Shelf(k) = counter else {
                return (0, 0);
            };
            let (into, out) = self.shelf_room(k);
            return (into.max(out), if into > 0 { into } else { out });
        };
        let listings = &g.network.commerce.listings;
        let Some(all) = listings.iter().find(|l| l.id == id).map(|l| l.qty) else {
            return (0, 0);
        };
        let Some(whole) = self.picked(counter, all) else {
            return (0, 0);
        };
        let held = g.funds(g.region, whole.price.good);
        let mut n = all.min((held as f64 / whole.unit_price()) as i64);
        while n > 1
            && self
                .picked(counter, n)
                .is_some_and(|l| l.price.amount > held)
        {
            n -= 1
        }
        (all, n.clamp(1, all))
    }
    /// Open the small window, or close it when it is already there.
    pub fn open_till(&mut self, data: &str) {
        let Some((key, Ok(id))) = data.split_once(':').map(|(k, n)| (k, n.parse::<u32>())) else {
            return;
        };
        let counter = match key {
            "buy" => Counter::Buy(id),
            "swap" => Counter::Swap(id),
            _ if (id as usize) < GOODS => Counter::Shelf(id as usize),
            _ => return,
        };
        let open = self.till.as_ref().is_some_and(|t| t.counter == counter);
        self.till = (!open).then(|| Till {
            counter,
            qty: self.reach(counter).1,
        });
        self.panel()
    }
    pub fn till_view(&self) -> String {
        let Some(t) = &self.till else {
            return String::new();
        };
        let (most, _) = self.reach(t.counter);
        let (key, id, k) = match t.counter {
            Counter::Buy(id) => ("buy", id, self.market_good),
            Counter::Swap(id) => ("swap", id, self.swap.get.unwrap_or(0)),
            Counter::Shelf(k) => ("shelf", k as u32, k),
        };
        let mut s = format!(
            "<form class='operations till' id='till-{key}-{id}'><input type='hidden' name='form' value='till'><label class='amount'>{}<input required type='number' inputmode='numeric' name='qty' min='1' max='{most}' value='{}' data-live='till-qty' aria-label='{}'><small>/ {}</small></label>",
            coin(Some(k)),
            t.qty.clamp(1, most.max(1)),
            t!("trade.quantity"),
            number(most)
        );
        let own: Vec<_> = (0..self.g.provinces.len())
            .filter(|&i| self.g.owns(i))
            .collect();
        if k < 3 && key != "shelf" && own.len() > 1 {
            write!(
                s,
                "<label class='amount'>{}<select name='town' data-change='bid-town' aria-label='{}'>",
                icon("truck"),
                t!("trade.delivered_to")
            )
            .unwrap();
            for i in own {
                s += &self.town_option(i, self.stall())
            }
            s += "</select></label>"
        }
        write!(s, "<div id='till-out'>{}</div></form>", self.till_out()).unwrap();
        s
    }
    pub fn town_option(&self, i: usize, current: usize) -> String {
        format!(
            "<option value='{i}' {}>{}</option>",
            if i == current { "selected" } else { "" },
            self.w.places[i].city()
        )
    }
    /// The order of the small window at its quantity.
    pub fn till_order(&self) -> Option<Command> {
        let t = self.till.as_ref()?;
        let l = self.picked(t.counter, t.qty)?;
        let (listing, province, qty) = (l.id, self.stall(), l.qty);
        Some(Command::Trade(match t.counter {
            Counter::Swap(_) => Trade::Swap {
                listing,
                province,
                qty,
                good: self.swap.give,
            },
            _ if qty == self.reach(t.counter).0 => Trade::Take { listing, province },
            _ => Trade::Buy {
                listing,
                province,
                qty,
            },
        }))
    }
    /// What it costs, and OK. This part follows the number while the player writes it.
    pub fn till_out(&self) -> String {
        let Some(t) = &self.till else {
            return String::new();
        };
        if let Counter::Shelf(k) = t.counter {
            return self.shelf_out(k, t.qty);
        }
        let (Some(l), Some(cmd)) = (self.picked(t.counter, t.qty), self.till_order()) else {
            return String::new();
        };
        let why = self.g.take_check(&l).err();
        format!(
            "<strong class='{}'>{}</strong><button type='button' class='primary' data-action='{}' {}>OK</button>{}",
            if why.is_some() { "missing" } else { "" },
            sum(l.price),
            order(&cmd),
            if why.is_some() { "disabled" } else { "" },
            why.map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            ))
        )
    }
    /// The quantity and the price of what the player puts up for sale.
    fn sell_form(&self) -> String {
        let g = &self.g;
        let k = self.market_good;
        let held = g.funds(g.region, Some(k)).min(MAX_STOCK);
        let price = if self.bid.price > 0 {
            self.bid.price.to_string()
        } else {
            String::new()
        };
        let qty = self.bid.qty.min(held.max(1));
        let hint = self
            .lowest(k)
            .map_or(String::new(), |v| ((v * qty as f64) as i64).to_string());
        format!(
            "<form class='operations post' id='post-{}-{k}'><input type='hidden' name='form' value='post'><input type='hidden' name='good' value='{k}'><label class='amount'>{}<input required type='number' inputmode='numeric' name='qty' min='1' max='{}' value='{qty}' data-live='bid-qty' aria-label='{}'></label><label class='amount'>{}<input required type='number' inputmode='numeric' name='price' min='1' max='{}' value='{price}' placeholder='{hint}' data-live='bid-price' data-exact aria-label='{}'></label><button class='primary' {}>{}</button><small id='bid-unit'>{}</small></form>",
            self.bid.last,
            coin(Some(k)),
            held.max(1),
            t!("trade.quantity"),
            coin(None),
            crate::game::MAX_FUNDS,
            t!("trade.price"),
            if held > 0 { "" } else { "disabled" },
            t!("trade.post_offer"),
            self.unit_hint()
        )
    }
    /// What a unit costs at the price in the form, beside the cheapest one on the market.
    fn unit_hint(&self) -> String {
        let k = self.market_good;
        let held = self.g.funds(self.g.region, Some(k));
        let one = |v: f64| format!("1{} = {}{}", coin(Some(k)), each(v), coin(None));
        let mut s = String::new();
        if self.bid.price > 0 && held > 0 {
            let qty = self.bid.qty.min(held).max(1);
            s = format!("<span>{}</span>", one(self.bid.price as f64 / qty as f64))
        }
        if let Some(v) = self.lowest(k) {
            write!(
                s,
                "<span>{} {}{}</span>",
                t!("trade.others"),
                each(v),
                coin(None)
            )
            .unwrap()
        }
        s
    }
    /// What this player has on the market for everybody, or offers to some of them.
    pub fn own_listings(&self, market: bool) -> String {
        let g = &self.g;
        let mut s = String::new();
        for l in &g.network.commerce.listings {
            let open = l.audience == Audience::Market && l.price.good.is_none() && !l.wanted;
            if l.owner != g.region || open != market {
                continue;
            }
            let to = match l.audience {
                Audience::Market => String::new(),
                Audience::Coalition => icon("people"),
                Audience::Player(b) => crest(b),
            };
            let back = action(Command::Trade(Trade::Close(l.id)), &icon("close"));
            write!(
                s,
                "<div class='ours'>{to}{}{}</div>",
                trade_of(l.gives(), l.asks()),
                back.replacen(
                    "class='tiny'",
                    &format!(
                        "class='only' title='{0}' aria-label='{0}'",
                        t!("trade.withdraw")
                    ),
                    1
                )
            )
            .unwrap()
        }
        if !s.is_empty() {
            s.insert_str(0, &format!("<h3>{}</h3>", t!("trade.your_offers")))
        }
        s
    }
    /// Everything on the road that this region sends or gets, and what still leaves every day.
    pub fn on_the_road(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let mut list = Vec::new();
        for l in &g.network.commerce.loads {
            let o = &l.terms;
            if ![l.sender, o.receiver].contains(&r) {
                continue;
            }
            let lot = Payment {
                good: Some(o.good),
                amount: o.qty,
            };
            let to = self.w.places[o.province].city();
            let way = if o.receiver == r {
                format!("{}{}{to}", crest(l.sender), icon("right"))
            } else {
                format!("{}{}{to}", icon("right"), crest(o.receiver))
            };
            let done = 100 * (g.now - l.start) / (l.end - l.start).max(1);
            list.push((l.end, "div", String::new(), lot, way, done))
        }
        for x in g.trade.shipments.iter().filter(|x| x.visible(r)) {
            let (a, b) = x.deal.endpoints();
            let lot = Payment {
                good: Some(x.deal.good),
                amount: x.deal.amount,
            };
            let city = |i: usize| self.w.places[i].city();
            list.push((
                x.end,
                "button",
                format!("data-action='track:{}'", x.id),
                lot,
                format!("{}{}{}", city(a), icon("right"), city(b)),
                (100. * x.progress(g.now)) as i64,
            ))
        }
        list.sort_by_key(|x| x.0);
        let mut s = String::new();
        for (end, tag, act, lot, way, done) in list {
            write!(
                s,
                "<{tag} class='haul' {act}>{}<span>{way}</span><small>{}</small><i class='track'><i style='width:{done}%'></i></i></{tag}>",
                sum(lot),
                duration(end - g.now)
            )
            .unwrap()
        }
        let ours = |x: &&crate::economy::Route| [x.deal.region, x.deal.partner].contains(&r);
        for x in g.trade.routes.iter().filter(ours) {
            let (a, b) = x.deal.endpoints();
            let lot = Payment {
                good: Some(x.deal.good),
                amount: x.deal.amount,
            };
            write!(
                s,
                "<div class='haul daily'>{}<span>{}{}{}</span><small>{}{}</small>{}</div>",
                sum(lot),
                self.w.places[a].city(),
                icon("right"),
                self.w.places[b].city(),
                icon("repeat"),
                x.left,
                button(
                    &format!("endroute:{}", x.id),
                    "close",
                    t!("happiness.stop"),
                    "only"
                )
            )
            .unwrap()
        }
        if !s.is_empty() {
            s.insert_str(0, &format!("<h3>{}</h3>", t!("trade.on_the_way")))
        }
        s
    }
    /// Towns nearby buy food, wood and stone at once, in whole lots.
    fn town_trades(&self) -> String {
        let k = self.market_good;
        if k >= 3 {
            return String::new();
        }
        let lots = (self.bid.qty + LOT - 1) / LOT;
        let mut s = format!("<h3>{}{}</h3>", t!("trade.sell_now"), self.daily_switch());
        let amount = lots.clamp(1, MAX_LOTS) * LOT;
        match self.deals(self.fullest(k), amount, self.weekly) {
            Ok(list) => {
                for (d, q) in list {
                    s += &self.town_row(d, q)
                }
            }
            Err(why) => {
                let why = why.trim_end_matches('.');
                write!(s, "<p class='tip'>{why}.</p>").unwrap()
            }
        }
        s
    }
    /// The same trade again on the next six midnights.
    pub fn daily_switch(&self) -> String {
        format!(
            "<button type='button' class='daily' data-action='trade-daily:{}' aria-pressed='{}' title='{}'>{}{}</button>",
            u8::from(!self.weekly),
            self.weekly,
            t!("trade.daily_note"),
            icon("repeat"),
            t!("trade.daily")
        )
    }
    fn town_row(&self, d: Deal, q: Quote) -> String {
        let g = &self.g;
        let net = q.net(d);
        let time = g
            .cargo_route(&self.w, d)
            .map_or(0, |trip| trip.duration(g.rules.travel_pct));
        let lot = Payment {
            good: Some(d.good),
            amount: d.amount,
        };
        format!(
            "<div class='sale'>{}<div><b>{}</b><small>{}<em>{}</em></small></div><strong class='positive'>+{}{}</strong><button type='button' class='tiny fill' data-action='{}'>{}</button></div>",
            crest(d.partner),
            self.w.places[d.other].city(),
            sum(lot),
            duration(time),
            number(net),
            coin(None),
            order(&Command::Exchange(d, net, self.weekly)),
            t!("warehouse.sell")
        )
    }
    /// Change one number or one choice. What depends on it is drawn again, but not the field.
    pub fn edit_bid(&mut self, cmd: &str, n: usize) {
        match cmd {
            "till-qty" => {
                let Some(counter) = self.till.as_ref().map(|t| t.counter) else {
                    return;
                };
                let most = self.reach(counter).0.max(1);
                if let Some(t) = &mut self.till {
                    t.qty = (n as i64).clamp(1, most)
                }
                html("till-out", &self.till_out())
            }
            "bid-qty" => {
                self.bid.qty = (n as i64).clamp(1, MAX_STOCK);
                html("bid-unit", &self.unit_hint());
                html("town-trades", &self.town_trades())
            }
            "bid-price" => {
                self.bid.price = (n as i64).min(crate::game::MAX_FUNDS);
                html("bid-unit", &self.unit_hint())
            }
            _ => {
                self.bid.town = Some(n);
                self.panel()
            }
        }
    }
}
