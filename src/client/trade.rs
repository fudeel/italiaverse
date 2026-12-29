//! The market of the Economy view. It belongs to the region and not to a province. Whoever buys
//! picks a good and finds what others sell of it, the cheapest first, and only says how much.
//! Whoever sells picks a good, a quantity and a price. The goods travel on their own.
use super::{
    art::{GOOD_ICONS, crest, icon},
    region::action,
    ui::button,
    warehouse::{BUY, SELL, order, segments},
    *,
};
use crate::{
    camp::MAX_STOCK,
    catalog::GOODS,
    economy::{LOT, MAX_LOTS},
    language::decimal,
    logistics::{Action as Trade, Audience, Listing, Payment},
};
use std::fmt::Write;

/// What the player is about to buy or to sell, besides the good.
pub struct Bid {
    pub qty: i64,
    /// Gold for the whole offer, as far as it is written.
    pub price: i64,
    pub to: Audience,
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
            to: Audience::Market,
            town: None,
            last: 0,
        }
    }
}
/// An audience as the number of its option.
pub fn audience(n: usize) -> Audience {
    match n {
        0 => Audience::Market,
        1 => Audience::Coalition,
        n => Audience::Player(n - 2),
    }
}
fn option(value: usize, current: usize, label: &str, open: bool) -> String {
    format!(
        "<option value='{value}' {} {}>{label}</option>",
        if value == current { "selected" } else { "" },
        if open { "" } else { "disabled" }
    )
}
pub fn badge(n: usize) -> String {
    match n {
        0 => String::new(),
        n => format!("<b class='badge'>{n}</b>"),
    }
}
/// The price of one unit, with decimals only where it has some.
fn each(v: f64) -> String {
    if (v - v.round()).abs() < 0.005 && v >= 1. {
        number(v.round() as i64)
    } else {
        decimal(v.max(0.01), 2)
    }
}

impl App {
    /// Where bought goods go: the town that the player chose, or the capital.
    fn stall(&self) -> usize {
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
    /// Listings for this player alone that wait for an answer, on both sides or on one.
    pub fn invitations(&self, side: Option<usize>) -> usize {
        let c = &self.g.network.commerce;
        c.addressed(self.g.region)
            .filter(|l| side.is_none_or(|side| l.wanted == (side == SELL)))
            .count()
    }
    /// Open the market, on the side that waits for an answer if there is one.
    pub fn open_market(&mut self) {
        self.mode(1);
        self.economy_tab = 1;
        self.show = true;
        for side in [BUY, SELL] {
            if self.invitations(Some(side)) > 0 {
                self.trade_side = side
            }
        }
        self.redraw()
    }
    /// Show the market with a good on it, ready to buy. It goes to the town if there is one.
    pub fn start_trade(&mut self, good: usize, town: Option<usize>) {
        if !self.g.active_region(self.g.region) {
            notice(t!("warehouse.region_needs_province_first_2"));
            return;
        }
        self.mode(1);
        self.economy_tab = 1;
        self.show = true;
        self.market_good = good.min(GOODS - 1);
        self.trade_side = BUY;
        self.bid.town = town.or(self.bid.town);
        self.redraw()
    }
    pub fn market_panel(&self) -> String {
        let g = &self.g;
        let mut s = format!(
            "<div class='scene'>{}<div>{}<div><small>{}</small><h1>{}</h1></div></div></div><section class='details market' data-scroll id='market-{}'>",
            barracks::model("warehouse"),
            crest(g.region),
            REGIONS[g.region],
            t!("word.trade"),
            self.trade_side
        );
        if !g.active_region(g.region) {
            write!(
                s,
                "<p class='tip'>{}</p></section>",
                t!("warehouse.region_needs_province_first_2")
            )
            .unwrap();
            return s;
        }
        let names =
            [(BUY, t!("warehouse.buy")), (SELL, t!("warehouse.sell"))].map(|(side, name)| {
                (
                    side,
                    format!("{name}{}", badge(self.invitations(Some(side)))),
                )
            });
        s += &segments(
            "trade-side",
            self.trade_side as i64,
            names.iter().map(|(n, name)| (*n as i64, name.as_str())),
        );
        s += &self.wares();
        if self.trade_side == BUY {
            s += &self.buy_form();
            write!(s, "<div id='offers'>{}</div>", self.offer_list()).unwrap()
        } else {
            s += &self.sell_form();
            s += &self.own_listings(false);
            s += &self.requests();
            write!(s, "<div id='town-trades'>{}</div>", self.town_trades()).unwrap()
        }
        s += &self.on_the_road();
        if self.trade_side == BUY {
            s += &self.own_listings(true)
        }
        s + "</section>"
    }
    /// The eight goods, with the lowest price of each or with how much of it there is to sell.
    fn wares(&self) -> String {
        let mut s = format!(
            "<h3>{}</h3><div class='goods wares'>",
            t!("trade.choose_good")
        );
        for (k, symbol) in GOOD_ICONS.iter().enumerate() {
            let name = good(k);
            let (class, note) = if self.trade_side == SELL {
                ("", number(self.g.funds(self.g.region, Some(k))))
            } else {
                match self.lowest(k) {
                    Some(v) => ("price", each(v) + &icon("coins")),
                    None => ("still", "–".into()),
                }
            };
            write!(
                s,
                "<button data-action='goods:{k}' aria-pressed='{}' title='{name}'>{}<b class='{class}'>{note}</b><small>{name}</small></button>",
                k == self.market_good,
                icon(symbol),
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// What others sell of a good, from the lowest price to the highest. Prices in other goods
    /// and governments that do not trade with the player come last.
    fn for_sale(&self, k: usize) -> Vec<&Listing> {
        let g = &self.g;
        let closed = |l: &Listing| g.diplomacy.block(g.region, l.owner).is_some();
        let all = g.network.commerce.listings.iter();
        let mut list: Vec<_> = all
            .filter(|l| !l.wanted && l.good == k && l.owner != g.region)
            .collect();
        list.sort_by(|a, b| {
            let rank = |l: &Listing| (closed(l), l.price.good.map(|k| k + 1));
            let price = a.unit_price().total_cmp(&b.unit_price());
            rank(a).cmp(&rank(b)).then(price).then(a.id.cmp(&b.id))
        });
        list
    }
    /// What a unit of a good costs at least now, in gold.
    fn lowest(&self, k: usize) -> Option<f64> {
        let g = &self.g;
        let first = self.for_sale(k).into_iter().next()?;
        let open = first.price.good.is_none() && g.diplomacy.block(g.region, first.owner).is_none();
        open.then(|| first.unit_price())
    }
    /// How much to buy, and for food, wood and stone where it goes.
    fn buy_form(&self) -> String {
        let g = &self.g;
        let mut s = format!(
            "<form class='operations buying' id='buying-{}'><input type='hidden' name='form' value='quantity'><label>{}<input required type='number' inputmode='numeric' name='qty' min='1' max='{MAX_STOCK}' value='{}' data-live='bid-qty'></label>",
            self.market_good,
            t!("trade.quantity"),
            self.bid.qty
        );
        let own: Vec<_> = (0..g.provinces.len()).filter(|&i| g.owns(i)).collect();
        if self.market_good < 3 && own.len() > 1 {
            let to = self.stall();
            write!(
                s,
                "<label>{}<select name='town' data-change='bid-town'>",
                t!("trade.delivered_to")
            )
            .unwrap();
            for i in own {
                s += &option(i, to, self.w.places[i].city(), true)
            }
            s += "</select></label>"
        }
        s + "</form>"
    }
    /// The offers of the chosen good, each with the button that buys the quantity above or, when
    /// there is less, all of it.
    fn offer_list(&self) -> String {
        let g = &self.g;
        let k = self.market_good;
        let list = self.for_sale(k);
        if list.is_empty() {
            return format!(
                "<p class='tip'>{}</p>",
                t!("trade.nobody_sells", some_good(k))
            );
        }
        let province = self.stall();
        let mut s = format!("<h3>{}</h3>", t!("trade.cheapest_first"));
        for l in list {
            let qty = self.bid.qty.min(l.qty);
            let Some(part) = l.part(qty) else { continue };
            let buy = Command::Trade(if qty == l.qty {
                Trade::Take {
                    listing: l.id,
                    province,
                }
            } else {
                Trade::Buy {
                    listing: l.id,
                    province,
                    qty,
                }
            });
            let why = g.take_check(&part).err();
            let coin = match l.price.good {
                Some(k) => icon(GOOD_ICONS[k]),
                None => icon("coins"),
            };
            write!(
                s,
                "<div class='row deal offer'>{}<div><b>{}{}</b><small>{}{}</small>{}</div><strong title='{}'>{}{coin}<small>{}</small></strong><button type='button' class='tiny fill' data-action='{}' {}>{}<small>{}</small></button></div>",
                crest(l.owner),
                self.leader(l.owner),
                self.tag(l),
                t!("trade.available", number(l.qty)),
                self.decline(l),
                why.as_ref().map_or(String::new(), |why| format!(
                    "<small class='missing'>{why}</small>"
                )),
                l.price.good.map_or(t!("word.gold"), good),
                each(l.unit_price()),
                t!("trade.each"),
                order(&buy),
                if why.is_some() { "disabled" } else { "" },
                t!("trade.buy_some", number(qty)),
                part.price.label()
            )
            .unwrap()
        }
        s
    }
    /// Who else sees a listing, when not everybody does.
    fn tag(&self, l: &Listing) -> String {
        let (class, text) = match l.audience {
            Audience::Market => return String::new(),
            Audience::Coalition => ("tag", t!("trade.coalition_only")),
            Audience::Player(_) => ("tag you", t!("trade.for_you")),
        };
        format!(" <i class='{class}'>{text}</i>")
    }
    fn decline(&self, l: &Listing) -> String {
        if !matches!(l.audience, Audience::Player(_)) {
            return String::new();
        }
        format!(
            " <button type='button' class='decline' data-action='{}'>{}</button>",
            order(&Command::Trade(Trade::Close(l.id))),
            t!("region.decline")
        )
    }
    /// Goods, who trades them, the price and the button that settles it, or why it cannot.
    pub fn trade_row(
        &self,
        lot: Payment,
        note: &str,
        price: &str,
        act: &str,
        label: &str,
        why: Option<String>,
    ) -> String {
        format!(
            "<div class='row deal'>{}<div><b>{}</b><small>{note}</small>{}</div>{price}<button type='button' class='tiny fill' data-action='{act}' {}>{label}</button></div>",
            icon(lot.good.map_or("coins", |k| GOOD_ICONS[k])),
            lot.label(),
            why.as_ref().map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            )),
            if why.is_some() { "disabled" } else { "" },
        )
    }
    /// The quantity and the price of what the player puts up for sale.
    fn sell_form(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let k = self.market_good;
        let held = g.funds(r, Some(k)).min(MAX_STOCK);
        let to = match self.bid.to {
            Audience::Market => 0,
            Audience::Coalition => 1,
            Audience::Player(b) => b + 2,
        };
        let team = (0..REGIONS.len()).any(|b| g.partners(r, b));
        let mut readers = option(0, to, t!("trade.everyone"), true);
        readers += &option(
            1,
            to,
            if team {
                t!("trade.my_coalition")
            } else {
                t!("trade.no_coalition")
            },
            team,
        );
        for b in (0..REGIONS.len()).filter(|&b| b != r && g.human(b) && g.active_region(b)) {
            readers += &option(b + 2, to, &t!("trade.only", self.leader(b)), true)
        }
        let price = if self.bid.price > 0 {
            self.bid.price.to_string()
        } else {
            String::new()
        };
        format!(
            "<form class='operations post' id='post-{}-{k}'><input type='hidden' name='form' value='post'><input type='hidden' name='good' value='{k}'><label>{}<input required type='number' inputmode='numeric' name='qty' min='1' max='{}' value='{}' data-live='bid-qty'></label><label>{}<input required type='number' inputmode='numeric' name='price' min='1' max='{}' value='{price}' data-live='bid-price' data-exact></label><p class='tip' id='bid-unit'>{}</p><button class='primary' {}>{}</button><details class='roads'><summary>{}</summary><select name='to' aria-label='{}' data-change='bid-to'>{readers}</select></details></form><p class='tip'>{}</p>",
            self.bid.last,
            t!("trade.quantity"),
            held.max(1),
            self.bid.qty.min(held.max(1)),
            t!("trade.price"),
            crate::game::MAX_FUNDS,
            self.unit_hint(),
            if held > 0 { "" } else { "disabled" },
            t!("trade.post_offer"),
            t!("trade.who_can_buy"),
            t!("trade.who_can_buy"),
            t!("trade.goods_set_aside")
        )
    }
    /// What a unit costs at the price in the form, beside the cheapest one on the market.
    fn unit_hint(&self) -> String {
        let k = self.market_good;
        let held = self.g.funds(self.g.region, Some(k));
        let mut s = Vec::new();
        if self.bid.price > 0 && held > 0 {
            let qty = self.bid.qty.min(held).max(1);
            s.push(t!(
                "trade.works_out",
                each(self.bid.price as f64 / qty as f64)
            ))
        }
        if let Some(v) = self.lowest(k) {
            s.push(t!("trade.cheapest_now", each(v)))
        }
        s.join(" ")
    }
    /// What this player has for sale, or has asked for before requests were given up.
    fn own_listings(&self, wanted: bool) -> String {
        let g = &self.g;
        let mut s = String::new();
        for l in &g.network.commerce.listings {
            if l.owner != g.region || l.wanted != wanted {
                continue;
            }
            let mut note = match l.audience {
                Audience::Market => t!("trade.everyone").into(),
                Audience::Coalition => t!("trade.my_coalition").into(),
                Audience::Player(b) => t!("trade.only", self.leader(b)),
            };
            if let Some((all, _)) = l.posted {
                let left = t!("trade.left", number(l.qty), number(all));
                note = format!("{left} · {note}")
            }
            write!(
                s,
                "<div class='oprow'><span><b>{} · {}</b><small>{note}</small></span>{}</div>",
                l.lot().label(),
                l.price.label(),
                action(Command::Trade(Trade::Close(l.id)), t!("trade.withdraw"))
            )
            .unwrap()
        }
        if !s.is_empty() {
            let title = if wanted {
                t!("trade.your_requests")
            } else {
                t!("trade.your_offers")
            };
            s.insert_str(0, &format!("<h3>{title}</h3>"))
        }
        s
    }
    /// Players could ask for goods before. What they set aside for it waits for somebody who
    /// accepts, whatever good is chosen above.
    fn requests(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        for l in &g.network.commerce.listings {
            if !l.wanted || l.owner == g.region {
                continue;
            }
            let take = Command::Trade(Trade::Take {
                listing: l.id,
                province: g.home(&self.w),
            });
            s += &self.trade_row(
                l.lot(),
                &(self.leader(l.owner) + &self.tag(l) + &self.decline(l)),
                &format!("<strong class='positive'>{}</strong>", l.price.label()),
                &order(&take),
                t!("treaties.accept"),
                g.take_check(l).err(),
            )
        }
        if !s.is_empty() {
            s.insert_str(0, &format!("<h3>{}</h3>", t!("trade.requests")))
        }
        s
    }
    /// What travels because of this market: to the player on the one side, from them on the other.
    fn on_the_road(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let buying = self.trade_side == BUY;
        let mut s = String::new();
        for l in &g.network.commerce.loads {
            let o = &l.terms;
            let (mine, other) = if buying {
                (o.receiver, l.sender)
            } else {
                (l.sender, o.receiver)
            };
            if mine != r {
                continue;
            }
            let lot = Payment {
                good: Some(o.good),
                amount: o.qty,
            };
            write!(
                s,
                "<div class='oprow'>{}<span><b>{}</b><small>{} · {}{}</small></span><span>{}</span></div>",
                icon("truck"),
                lot.label(),
                if buying {
                    t!("warehouse.from", REGIONS[other])
                } else {
                    t!("warehouse.to", REGIONS[other])
                },
                self.w.places[o.province].city(),
                if l.trucks > 0 {
                    format!(" · {}", t!("market.trucks"))
                } else {
                    String::new()
                },
                t!("time.left", duration(l.end - g.now))
            )
            .unwrap()
        }
        if !s.is_empty() {
            s.insert_str(0, &format!("<h3>{}</h3>", t!("fleet.road")))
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
        let mut s = format!("<h3>{}</h3>", t!("trade.towns_buy", some_good(k)));
        match self.deals(self.fullest(k), SELL, lots.clamp(1, MAX_LOTS) * LOT, false) {
            Ok(list) => {
                for (d, q) in list {
                    s += &self.deal_row(d, q, SELL, false)
                }
            }
            Err(why) => {
                let why = why.trim_end_matches('.');
                write!(s, "<p class='tip'>{} · {why}.</p>", good(k)).unwrap()
            }
        }
        s + &button(
            &format!("plan-trade:{SELL}"),
            "right",
            t!("warehouse.choose_another_town"),
            "textlink",
        )
    }
    /// Change one part of the form. What depends on it is drawn again, but not the field itself.
    pub fn edit_bid(&mut self, cmd: &str, n: usize) {
        match cmd {
            "bid-qty" => self.bid.qty = (n as i64).clamp(1, MAX_STOCK),
            "bid-price" => {
                self.bid.price = (n as i64).min(crate::game::MAX_FUNDS);
                return html("bid-unit", &self.unit_hint());
            }
            "bid-town" => {
                self.bid.town = Some(n);
                return self.panel();
            }
            _ => {
                self.bid.to = audience(n);
                return self.panel();
            }
        }
        if self.trade_side == BUY {
            html("offers", &self.offer_list())
        } else {
            html("bid-unit", &self.unit_hint());
            html("town-trades", &self.town_trades())
        }
    }
}
