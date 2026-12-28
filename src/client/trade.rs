//! The Trade tab of the Economy panel. A player asks for goods or offers them to everybody, to
//! the coalition or to one player, and takes what others offer or ask for with one click.
use super::{
    art::{GOOD_ICONS, icon},
    region::action,
    ui::button,
    warehouse::{BUY, SELL, order, segments},
    *,
};
use crate::{
    camp::MAX_STOCK,
    catalog::GOODS,
    economy::{LOT, MAX_LOTS},
    logistics::{Action as Trade, Audience, Listing, Payment},
};
use std::fmt::Write;

/// What the form asks for or offers, besides the good and the price.
pub struct Bid {
    pub qty: i64,
    /// The good that pays, or gold.
    pub coin: Option<usize>,
    pub to: Audience,
    /// The newest own listing. The form is empty again after each.
    pub last: u32,
}
impl Default for Bid {
    fn default() -> Self {
        Self {
            qty: 100,
            coin: None,
            to: Audience::Market,
            last: 0,
        }
    }
}
/// Payments and audiences as the numbers of their options.
pub fn coin(n: usize) -> Option<usize> {
    n.checked_sub(1).filter(|&k| k < GOODS)
}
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

impl App {
    /// The own town that trades: the selected one, or the capital beside a foreign one.
    fn stall(&self) -> usize {
        if self.g.owns(self.selected) {
            self.selected
        } else {
            self.g.home(&self.w)
        }
    }
    /// Listings for this player alone that wait for an answer, on both sides or on one.
    pub fn invitations(&self, side: Option<usize>) -> usize {
        let c = &self.g.network.commerce;
        c.addressed(self.g.region)
            .filter(|l| side.is_none_or(|side| l.wanted == (side == SELL)))
            .count()
    }
    /// Show the Trade tab, on the side that waits for an answer if there is one.
    pub fn open_trade(&mut self) {
        self.economy_tab = 1;
        for side in [BUY, SELL] {
            if self.invitations(Some(side)) > 0 {
                self.trade_side = side
            }
        }
    }
    pub fn trade_panel(&self) -> String {
        if !self.g.active_region(self.g.region) {
            return format!(
                "<p class='tip'>{}</p>",
                t!("warehouse.region_needs_province_first_2")
            );
        }
        let names =
            [(BUY, t!("warehouse.buy")), (SELL, t!("warehouse.sell"))].map(|(side, name)| {
                (
                    side,
                    format!("{name}{}", badge(self.invitations(Some(side)))),
                )
            });
        let mut s = segments(
            "trade-side",
            self.trade_side as i64,
            names.iter().map(|(n, name)| (*n as i64, name.as_str())),
        );
        if self.trade_side == BUY {
            s += &self.post_form();
            s += &self.own_trades();
            write!(s, "<h3>{}</h3>", t!("trade.for_sale")).unwrap();
            // What the towns nearby sell stands between the offers for this player and the rest.
            let (first, rest): (Vec<_>, Vec<_>) = self
                .market()
                .into_iter()
                .partition(|l| l.audience != Audience::Market);
            s += &self.listing_rows(&first);
            let towns = self.town_trades();
            if towns.is_empty() && first.is_empty() && rest.is_empty() {
                write!(s, "<p class='tip'>{}</p>", t!("trade.nothing_for_sale")).unwrap()
            }
            write!(s, "<div id='town-trades'>{towns}</div>").unwrap();
            s + &self.listing_rows(&rest)
        } else {
            write!(s, "<h3>{}</h3>", t!("trade.requests")).unwrap();
            let list = self.market();
            if list.is_empty() {
                write!(s, "<p class='tip'>{}</p>", t!("trade.no_requests")).unwrap()
            }
            s += &self.listing_rows(&list);
            s += &self.post_form();
            s += &self.own_trades();
            write!(s, "<div id='town-trades'>{}</div>", self.town_trades()).unwrap();
            s
        }
    }
    /// What other governments sell or ask for: first what is for this player alone, then for the
    /// coalition, then the chosen good.
    fn market(&self) -> Vec<&Listing> {
        let g = &self.g;
        let wanted = self.trade_side == SELL;
        let all = g.network.commerce.listings.iter();
        let mut list: Vec<_> = all
            .filter(|l| l.wanted == wanted && l.owner != g.region)
            .collect();
        list.sort_by_key(|l| {
            let near = match l.audience {
                Audience::Player(_) => 0,
                Audience::Coalition => 1,
                Audience::Market => 2,
            };
            let unit = l.price.amount * 1000 / l.qty.max(1);
            let unit = if wanted { -unit } else { unit };
            let good = (l.good != self.market_good, l.good);
            (near, good, l.price.good, unit, l.id)
        });
        list
    }
    fn listing_rows(&self, list: &[&Listing]) -> String {
        let mut s = String::new();
        for l in list {
            let take = Command::Trade(Trade::Take {
                listing: l.id,
                province: self.stall(),
            });
            let tag = match l.audience {
                Audience::Market => String::new(),
                Audience::Coalition => {
                    format!(" <i class='tag'>{}</i>", t!("trade.coalition_only"))
                }
                Audience::Player(_) => {
                    format!(" <i class='tag you'>{}</i>", t!("trade.for_you"))
                }
            };
            let label = if l.wanted {
                t!("treaties.accept")
            } else {
                t!("warehouse.buy")
            };
            let mut note = self.leader(l.owner) + &tag;
            if matches!(l.audience, Audience::Player(_)) {
                let no = Command::Trade(Trade::Close(l.id));
                note += &format!(
                    " <button type='button' class='decline' data-action='{}'>{}</button>",
                    order(&no),
                    t!("region.decline")
                )
            }
            s += &self.trade_row(
                l.lot(),
                &note,
                &format!(
                    "<strong class='{}'>{}</strong>",
                    if l.wanted { "positive" } else { "" },
                    l.price.label()
                ),
                &order(&take),
                label,
                self.g.take_check(l).err(),
            )
        }
        s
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
    /// The good, how much of it, the price and who sees it.
    fn post_form(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let k = self.market_good;
        let buying = self.trade_side == BUY;
        let mut s = format!(
            "<h3>{}</h3><div class='goods wares'>",
            if buying {
                t!("trade.what_you_need")
            } else {
                t!("trade.what_you_sell")
            }
        );
        for (j, symbol) in GOOD_ICONS.iter().enumerate() {
            let name = good(j);
            write!(
                s,
                "<button data-action='goods:{j}' aria-pressed='{}' title='{name}'>{}<b>{}</b><small>{name}</small></button>",
                j == k,
                icon(symbol),
                number(g.funds(r, Some(j)))
            )
            .unwrap()
        }
        let coin = self.bid.coin.filter(|&c| c != k);
        let mut coins = String::new();
        for c in (0..=GOODS).map(self::coin).filter(|&c| c != Some(k)) {
            let name = c.map_or(t!("word.gold"), good);
            let held = g.funds(r, c);
            let value = c.map_or(0, |c| c + 1);
            coins += &option(
                value,
                coin.map_or(0, |c| c + 1),
                &if buying {
                    format!("{name} · {}", number(held))
                } else {
                    name.into()
                },
                !buying || held > 0 || c.is_none(),
            )
        }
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
        // The player can only give what there is.
        let most = coin.map_or(crate::game::MAX_FUNDS, |_| MAX_STOCK);
        let (qty, price) = if buying {
            (MAX_STOCK, most.min(g.funds(r, coin)))
        } else {
            (MAX_STOCK.min(g.funds(r, Some(k))), most)
        };
        write!(
            s,
            "</div><form class='operations post' id='post-{}-{}-{k}'><input type='hidden' name='form' value='post'><input type='hidden' name='wanted' value='{}'><input type='hidden' name='good' value='{k}'><label>{}<input required type='number' name='qty' min='1' max='{qty}' value='{}' data-live='bid-qty'></label><label>{}<input required type='number' name='price' min='1' max='{price}' data-exact></label><label>{}<select name='coin' data-change='bid-coin'>{coins}</select></label><label>{}<select name='to' data-change='bid-to'>{readers}</select></label><button class='primary' {}>{}</button></form><p class='tip'>{}</p>",
            self.trade_side,
            self.bid.last,
            u8::from(buying),
            t!("trade.quantity"),
            self.bid.qty.min(qty.max(1)),
            if buying {
                t!("trade.you_pay")
            } else {
                t!("trade.you_want")
            },
            t!("trade.paid_in"),
            t!("trade.who_sees"),
            if qty.min(price) > 0 { "" } else { "disabled" },
            if buying {
                t!("trade.post_request")
            } else {
                t!("trade.post_offer")
            },
            if buying {
                t!("trade.payment_set_aside", self.w.places[self.stall()].city())
            } else {
                t!("trade.goods_set_aside").into()
            }
        )
        .unwrap();
        s
    }
    /// What this player has asked for or offered, and what is on the road because of it.
    fn own_trades(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let buying = self.trade_side == BUY;
        let c = &g.network.commerce;
        let mut s = String::new();
        for l in &c.listings {
            if l.owner != r || l.wanted != buying {
                continue;
            }
            let to = match l.audience {
                Audience::Market => t!("trade.everyone").into(),
                Audience::Coalition => t!("trade.my_coalition").into(),
                Audience::Player(b) => t!("trade.only", self.leader(b)),
            };
            write!(
                s,
                "<div class='oprow'><span><b>{} · {}</b><small>{to}</small></span>{}</div>",
                l.lot().label(),
                l.price.label(),
                action(Command::Trade(Trade::Close(l.id)), t!("command.withdraw"))
            )
            .unwrap()
        }
        if !s.is_empty() {
            let title = if buying {
                t!("trade.your_requests")
            } else {
                t!("trade.your_offers")
            };
            s.insert_str(0, &format!("<h3>{title}</h3>"))
        }
        let mut road = String::new();
        for l in &c.loads {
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
                road,
                "<div class='oprow'><span><b>{}</b><small>{} · {}</small></span><span>{}</span></div>",
                lot.label(),
                if buying {
                    t!("warehouse.from", REGIONS[other])
                } else {
                    t!("warehouse.to", REGIONS[other])
                },
                self.w.places[o.province].city(),
                t!("time.left", duration(l.end - g.now))
            )
            .unwrap()
        }
        if !road.is_empty() {
            write!(s, "<h3>{}</h3>{road}", t!("fleet.road")).unwrap()
        }
        s
    }
    /// Food, wood and stone also trade with the towns nearby, in whole lots.
    fn town_trades(&self) -> String {
        let k = self.market_good;
        if k >= 3 {
            return String::new();
        }
        let side = self.trade_side;
        let lots = (self.bid.qty + LOT - 1) / LOT;
        let mut s = String::new();
        if side == SELL {
            write!(s, "<h3>{}</h3>", t!("trade.towns_buy", some_good(k))).unwrap()
        }
        match self.deals(self.selected, side, lots.clamp(1, MAX_LOTS) * LOT, false) {
            Ok(list) => {
                for (d, q) in list {
                    s += &self.deal_row(d, q, side, false)
                }
            }
            Err(why) => {
                let why = why.trim_end_matches('.');
                write!(s, "<p class='tip'>{} · {why}.</p>", good(k)).unwrap()
            }
        }
        s + &button(
            &format!("plan-trade:{side}"),
            "right",
            t!("warehouse.choose_another_town"),
            "textlink",
        )
    }
    /// Change one part of the form.
    pub fn edit_bid(&mut self, cmd: &str, n: usize) {
        match cmd {
            "bid-qty" => {
                self.bid.qty = (n as i64).clamp(1, MAX_STOCK);
                return html("town-trades", &self.town_trades());
            }
            "bid-coin" => self.bid.coin = coin(n),
            _ => self.bid.to = audience(n),
        }
        self.panel()
    }
    /// Show the market with a good on it, ready to buy.
    pub fn start_trade(&mut self, good: usize) {
        if !self.g.active_region(self.g.region) {
            notice(t!("warehouse.region_needs_province_first_2"));
            return;
        }
        self.open("");
        if self.layer != 1 || self.tracking.is_some() {
            self.mode(1)
        }
        self.reset_selection();
        self.node = None;
        self.economy_tab = 1;
        self.market_good = good.min(GOODS - 1);
        self.trade_side = BUY;
        self.show = true;
        self.redraw()
    }
}
