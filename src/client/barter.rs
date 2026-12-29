//! The exchange: goods for goods with other regions, the coalition or one player, and goods from
//! one own province to another. The warehouse stands on top, because it makes all of this work:
//! only with one does a region pay in goods, and its trucks drive for nothing.
use super::{
    art::{crest, icon},
    economy::{BARTER, coin, strip, sum, title, trade_of},
    trade::Counter,
    ui::button,
    warehouse::order,
    *,
};
use crate::{
    camp::MAX_STOCK,
    catalog::GOODS,
    economy::{Deal, LOT, MAX_LOTS},
    logistics::{Action as Trade, Audience, Listing, Payment},
    passage::Travel,
};
use std::fmt::Write;

/// The most that travels at once between two own provinces.
const LOAD: i64 = LOT * MAX_LOTS;

/// Who is on the other side.
#[derive(Clone, Copy, PartialEq)]
pub enum Partner {
    /// Another province of the player.
    Own,
    /// Every region: computer governments at once, other players when they accept.
    Regions,
    Team,
    Player(usize),
}
impl Partner {
    /// The number in the action that chooses it.
    fn code(self) -> usize {
        match self {
            Self::Own => 0,
            Self::Regions => 1,
            Self::Team => 2,
            Self::Player(b) => b + 3,
        }
    }
    fn of(n: usize) -> Self {
        match n {
            0 => Self::Own,
            1 => Self::Regions,
            2 => Self::Team,
            n => Self::Player(n - 3),
        }
    }
}
/// What the player is about to exchange or to move.
pub struct Swap {
    pub with: Partner,
    pub give: usize,
    /// A good, or gold.
    pub get: Option<usize>,
    /// The player chose the goods. Until then the page proposes some.
    pub chosen: bool,
    /// The side whose goods are open to choose from.
    pub picking: Option<usize>,
    /// Between own provinces: food, wood or stone, how much and where to.
    pub load: usize,
    pub qty: i64,
    pub to: Option<usize>,
}
impl Default for Swap {
    fn default() -> Self {
        Self {
            with: Partner::Regions,
            give: 0,
            get: Some(4),
            chosen: false,
            picking: None,
            load: 0,
            qty: 100,
            to: None,
        }
    }
}

impl App {
    /// The own province that the page is about.
    pub fn yard_town(&self) -> usize {
        if self.g.owns(self.selected) {
            self.selected
        } else {
            self.g.home(&self.w)
        }
    }
    /// Other people who play, and could answer an offer.
    fn rivals(&self) -> impl Iterator<Item = usize> + '_ {
        let g = &self.g;
        (0..REGIONS.len()).filter(|&b| b != g.region && g.human(b) && g.active_region(b))
    }
    fn team(&self) -> bool {
        (0..REGIONS.len()).any(|b| self.g.partners(self.g.region, b))
    }
    pub fn barter_page(&self) -> String {
        let mut s = self.depot_card(self.yard_town());
        s += &self.proposals();
        s += &self.partners();
        s += &match self.swap.with {
            Partner::Own => self.move_form(),
            _ => self.swap_form(),
        };
        if self.swap.with == Partner::Regions {
            s += &self.swap_offers()
        }
        s += &self.own_listings(false);
        s + &self.on_the_road()
    }
    /// Begin with what the region has most of, for what it has least of among all that is on sale.
    pub fn suggest_swap(&mut self) {
        if self.swap.chosen {
            return;
        }
        let held = |k: &usize| self.g.funds(self.g.region, Some(*k));
        let give = (0..GOODS).max_by_key(held).unwrap_or(0);
        let on_sale = (0..GOODS).filter(|&k| k != give && self.lowest(k).is_some());
        let get = on_sale.min_by_key(held).unwrap_or(usize::from(give == 0));
        self.swap.give = give;
        self.swap.get = Some(get)
    }
    /// Everybody whom the player can exchange goods with, as pictures.
    fn partners(&self) -> String {
        let mut s = String::from("<div class='partners'>");
        let mut put = |with: Partner, face: String, name: &str, open: bool| {
            write!(
                s,
                "<button data-action='{}' aria-pressed='{}' title='{name}' {}>{face}<small>{name}</small></button>",
                match with {
                    // Whoever has no coalition finds one there.
                    Partner::Team if !open => "open:coalitions".into(),
                    _ => format!("partner:{}", with.code()),
                },
                self.swap.with == with,
                match with {
                    _ if open => "",
                    Partner::Team => "class='off'",
                    _ => "disabled",
                }
            )
            .unwrap()
        };
        put(Partner::Regions, icon("globe"), t!("word.regions"), true);
        put(Partner::Own, icon("map"), t!("trade.my_provinces"), true);
        put(Partner::Team, icon("people"), t!("trade.team"), self.team());
        for b in self.rivals() {
            let name = self.g.player(b).map_or(REGIONS[b], |p| &p.name);
            let open = self.g.diplomacy.block(self.g.region, b).is_none();
            put(Partner::Player(b), crest(b), name, open)
        }
        s + "</div>"
    }
    /// Offers for this player or its coalition, and those of other players for goods. One press
    /// settles them.
    fn proposals(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let mut all: Vec<&Listing> = g.network.commerce.listings.iter().collect();
        all.retain(|l| {
            let market = l.audience == Audience::Market && l.price.good.is_none() && !l.wanted;
            l.owner != g.region && !market
        });
        all.sort_by_key(|l| (!matches!(l.audience, Audience::Player(_)), l.id));
        for l in all {
            let why = g.take_check(l).err();
            let yes = t!("treaties.accept");
            let take = Command::Trade(Trade::Take {
                listing: l.id,
                province: g.home(&self.w),
            });
            let close = order(&Command::Trade(Trade::Close(l.id)));
            write!(
                s,
                "<div class='bid'>{}<div><b>{}{}</b>{}{}</div><button type='button' class='only yes' data-action='{}' title='{yes}' aria-label='{yes}' {}>{}</button>{}</div>",
                crest(l.owner),
                self.leader(l.owner),
                match l.audience {
                    Audience::Player(_) => format!(" <i class='tag you'>{}</i>", t!("trade.for_you")),
                    Audience::Coalition => icon("people"),
                    Audience::Market => String::new(),
                },
                trade_of(l.asks(), l.gives()),
                why.as_ref().map_or(String::new(), |why| format!(
                    "<small class='missing'>{why}</small>"
                )),
                order(&take),
                if why.is_some() { "disabled" } else { "" },
                icon("check"),
                if matches!(l.audience, Audience::Player(_)) {
                    button(&close, "close", t!("region.decline"), "only")
                } else {
                    String::new()
                }
            )
            .unwrap()
        }
        if !s.is_empty() {
            s.insert_str(0, &format!("<h3>{}</h3>", t!("trade.proposals")))
        }
        s
    }
    /// What the player gives, what comes for it, and the button that proposes it. Without other
    /// players there is nobody to propose anything to, and the offers below do it all.
    fn swap_form(&self) -> String {
        let g = &self.g;
        let x = &self.swap;
        let ask = x.with != Partner::Regions || self.rivals().next().is_some();
        let held = g.funds(g.region, Some(x.give));
        let locked = x.get.is_some() && !g.barters(g.region);
        let slot = |side: usize, label: &str, k: Option<usize>, field: String| {
            format!(
                "<div class='slot'><small>{label}</small><button type='button' class='pick' data-action='pick-good:{side}' aria-expanded='{}' title='{}'>{}{}</button>{field}</div>",
                x.picking == Some(side),
                title(k),
                coin(k),
                icon("chev")
            )
        };
        let field = |name: &str, most: i64, value: String, hint: String| {
            if ask {
                format!(
                    "<input required type='number' inputmode='numeric' name='{name}' min='1' max='{most}' value='{value}' placeholder='{hint}' data-exact aria-label='{}'>",
                    t!("trade.quantity")
                )
            } else {
                String::new()
            }
        };
        let most = held.clamp(1, MAX_STOCK);
        let fair = crate::logistics::fair(most.min(100), x.give, x.get);
        let limit = x.get.map_or(crate::game::MAX_FUNDS, |_| MAX_STOCK);
        let mut s = format!(
            "<form class='operations swap' id='swap-{}-{}-{}-{}' data-locked='{locked}'><input type='hidden' name='form' value='swap'>{}<span class='turn'>{}</span>{}",
            x.with.code(),
            x.give,
            x.get.unwrap_or(GOODS),
            self.bid.last,
            slot(
                0,
                t!("trade.give"),
                Some(x.give),
                field("qty", most, most.min(100).to_string(), String::new())
            ),
            icon("swap"),
            slot(
                1,
                t!("trade.get"),
                x.get,
                field(
                    "amount",
                    limit,
                    String::new(),
                    fair.map_or(String::new(), |n| n.to_string())
                )
            )
        );
        if let Some(side) = x.picking {
            // Whoever sells for gold to everybody does it on the market.
            let gold = side == 1 && x.with != Partner::Regions;
            let other = if side == 0 { x.get } else { Some(x.give) };
            let current = if side == 0 { Some(x.give) } else { x.get };
            let goods = (0..GOODS).filter(|&k| Some(k) != other);
            s += &strip(
                "swap-good",
                current.or(Some(GOODS)),
                goods.chain(gold.then_some(GOODS)),
                |k| {
                    let kind = (k < GOODS).then_some(k);
                    ("", economy::short(g.funds(g.region, kind)))
                },
            )
        }
        if locked {
            write!(
                s,
                "<p class='lockout'>{}{}</p>",
                icon("lock"),
                t!("logistics.needs_warehouse")
            )
            .unwrap()
        } else if ask {
            write!(
                s,
                "<button class='primary' {}>{}</button>",
                if held > 0 { "" } else { "disabled" },
                t!("trade.propose")
            )
            .unwrap()
        }
        s + "</form>"
    }
    /// The offer in the form, for whoever is chosen above.
    pub fn swap_order(&self, qty: i64, amount: i64) -> Command {
        let x = &self.swap;
        Command::Trade(Trade::Post {
            province: self.g.home(&self.w),
            wanted: false,
            good: x.give,
            qty,
            price: Payment {
                good: x.get,
                amount,
            },
            audience: match x.with {
                Partner::Team => Audience::Coalition,
                Partner::Player(b) => Audience::Player(b),
                _ => Audience::Market,
            },
        })
    }
    /// Computer governments that sell the wanted good and take the other one for it at once.
    fn swap_offers(&self) -> String {
        let g = &self.g;
        let Some(k) = self.swap.get else {
            return String::new();
        };
        let list = self.for_sale(k);
        let rows: String = list
            .into_iter()
            .filter_map(|l| Some((l, g.in_goods(l, self.swap.give)?.unit_price())))
            .map(|(l, unit)| self.offer_row(l, unit, Counter::Swap(l.id), t!("trade.swap")))
            .collect();
        if rows.is_empty() {
            return format!("<p class='tip'>{}</p>", t!("trade.nobody_sells"));
        }
        rows
    }
    /// Where goods come from between own provinces, and where they go: the town that the player
    /// chose, or the one that needs them most.
    pub fn leg(&self) -> Option<(usize, usize)> {
        let g = &self.g;
        let from = self.yard_town();
        let other = |&i: &usize| i != from && g.owns(i);
        let to = self.swap.to.filter(other).or_else(|| {
            let all = (0..g.provinces.len()).filter(other);
            all.min_by_key(|&i| g.forecast_stock(&self.w, i, self.swap.load))
        })?;
        Some((from, to))
    }
    /// From one own province to another. Below each stands what it has and what it gains a day.
    fn move_form(&self) -> String {
        let g = &self.g;
        let k = self.swap.load;
        let Some((from, to)) = self.leg() else {
            return format!("<p class='tip'>{}</p>", t!("warehouse.you_have_no_other"));
        };
        let end = |cmd: &str, label: &str, here: usize, but: Option<usize>| {
            let net = g.daily_net(&self.w, here, k);
            let own = (0..g.provinces.len()).filter(|&i| g.owns(i) && Some(i) != but);
            let options: String = own.map(|i| self.town_option(i, here)).collect();
            format!(
                "<div class='slot'><small>{label}</small><select data-change='{cmd}' aria-label='{label}'>{options}</select><span>{}{}<b class='{}'>{}</b></span></div>",
                coin(Some(k)),
                number(g.available_stock(g.region, here, k)),
                warehouse::trend(net).0,
                balance::signed(net)
            )
        };
        let most = g.available_stock(g.region, from, k).clamp(1, LOAD);
        format!(
            "<form class='operations swap own' id='move-{from}-{to}-{k}'><input type='hidden' name='form' value='move'>{}<span class='turn'>{}</span>{}{}<label class='amount'>{}<input required type='number' inputmode='numeric' name='qty' min='1' max='{most}' value='{}' data-live='move-qty' aria-label='{}'><small>/ {}</small></label>{}<div id='move-out'>{}</div></form>",
            end("move-from", t!("trade.from"), from, None),
            icon("truck"),
            end("move-to", t!("trade.to"), to, Some(from)),
            strip("move-good", Some(k), 0..3, |k| {
                let net = g.daily_net(&self.w, to, k);
                (warehouse::trend(net).0, balance::signed(net))
            }),
            coin(Some(k)),
            self.swap.qty.min(most),
            t!("trade.quantity"),
            number(most),
            self.daily_switch(),
            self.move_out()
        )
    }
    pub fn move_order(&self) -> Option<Result<(Deal, i64), String>> {
        let g = &self.g;
        let (home, other) = self.leg()?;
        let held = g.available_stock(g.region, home, self.swap.load);
        let d = Deal {
            region: g.region,
            home,
            other,
            partner: g.region,
            good: self.swap.load,
            amount: self.swap.qty.min(held.clamp(1, LOAD)),
            import: false,
        };
        Some(g.quote(&self.w, d).map(|q| (d, q.net(d))))
    }
    /// The time, the freight and the button that sends the goods, or what is in the way.
    pub fn move_out(&self) -> String {
        let g = &self.g;
        let Some(quote) = self.move_order() else {
            return String::new();
        };
        let (d, net) = match quote {
            Ok(x) => x,
            Err(why) => {
                let (from, to) = self.leg().unwrap_or_default();
                let travel = Travel::Cargo {
                    region: g.region,
                    partner: g.region,
                };
                let (_, closed) = g.route(&self.w, from, to, travel);
                return format!(
                    "<small class='missing'>{why}</small>{}",
                    self.offers(&closed)
                );
            }
        };
        let trip = g.cargo_route(&self.w, d);
        let time = trip.map_or(0, |trip| trip.duration(g.rules.travel_pct));
        let price = if net == 0 {
            format!("<span class='positive'>{}</span>", t!("happiness.free"))
        } else {
            sum(Payment {
                good: None,
                amount: -net,
            })
        };
        format!(
            "<strong>{price}</strong><small>{}{}</small><button type='button' class='primary' data-action='{}'>{}</button>",
            icon("clock"),
            duration(time),
            order(&Command::Exchange(d, net, self.weekly)),
            t!("word.send")
        )
    }
    /// Choose with whom, what and how much on this page.
    pub fn edit_swap(&mut self, cmd: &str, n: usize) {
        self.till = None;
        match cmd {
            "partner" => {
                self.swap.with = Partner::of(n);
                self.swap.picking = None;
                if self.swap.with == Partner::Regions && self.swap.get.is_none() {
                    self.swap.get = (0..GOODS).find(|&k| k != self.swap.give)
                }
                self.frame_route()
            }
            "pick-good" => {
                self.swap.picking = Some(n).filter(|&side| self.swap.picking != Some(side))
            }
            "swap-good" => {
                self.swap.chosen = true;
                match self.swap.picking.take() {
                    Some(0) if n < GOODS => self.swap.give = n,
                    Some(1) => self.swap.get = (n < GOODS).then_some(n),
                    _ => (),
                }
            }
            "move-good" => {
                self.swap.load = n.min(2);
                self.swap.to = self.leg().map(|(_, to)| to)
            }
            "move-to" => {
                self.swap.to = Some(n);
                self.frame_route()
            }
            "move-from" if self.g.owns(n) => {
                let was = self.yard_town();
                if self.swap.to == Some(n) {
                    self.swap.to = Some(was)
                }
                self.selected = n;
                self.frame_route();
                return self.redraw();
            }
            "move-qty" => {
                self.swap.qty = (n as i64).clamp(1, LOAD);
                return html("move-out", &self.move_out());
            }
            _ => return,
        }
        self.panel();
        self.route_view()
    }
    /// Bring a good to an own province from the one that has most of it.
    pub fn bring(&mut self, to: usize, k: usize) {
        if !self.g.owns(to) || k >= 3 {
            return;
        }
        let g = &self.g;
        let own = (0..g.provinces.len()).filter(|&i| i != to && g.owns(i));
        let Some(from) = own.max_by_key(|&i| g.available_stock(g.region, i, k)) else {
            return self.start_trade(k, Some(to));
        };
        self.mode(1);
        self.selected = from;
        self.swap.with = Partner::Own;
        self.swap.load = k;
        self.swap.to = Some(to);
        self.turn_page(BARTER);
        self.show = true;
        self.frame_route();
        self.redraw()
    }
    /// The quickest help for a province without food: what another one can spare, or the market.
    pub fn feed(&mut self, i: usize) {
        let g = &self.g;
        let spare = |j: usize| g.forecast_stock(&self.w, j, 0) >= LOT * 2;
        if (0..g.provinces.len()).any(|j| j != i && g.owns(j) && spare(j)) {
            self.bring(i, 0)
        } else {
            self.start_trade(0, Some(i))
        }
    }
}
