//! Profit and loss in goods. The card in the corner of the Economy map adds up the whole region.
//! The Production page of the panel says what the selected province develops, then lists the gold
//! and the goods that it makes, uses and keeps, and leads to its workers.
use super::{
    art::{GOOD_ICONS, crest, icon},
    field::LABOR,
    ui::button,
    warehouse::{order, trend},
    *,
};
use crate::{
    catalog::{GOODS, PRICES},
    production::{COMMON, RARE},
};
use std::fmt::Write;

pub(super) fn signed(n: i64) -> String {
    match n.signum() {
        1 => format!("+{}", number(n)),
        -1 => format!("−{}", number(-n)),
        _ => "0".into(),
    }
}
/// What is made against what is used, in one bar. The end shows what is left over or missing.
fn cover(made: i64, used: i64) -> String {
    let (class, both) = match made.max(used) {
        0 => ("still", 0),
        most if used > made => ("short", made * 100 / most),
        most => ("spare", used * 100 / most),
    };
    format!("<span class='cover {class}'><i style='width:{both}%'></i></span>")
}

impl App {
    /// What the region gains or loses of every good in a day. A good opens on the map, with the
    /// share of every province.
    pub fn region_balance(&self) -> String {
        let g = &self.g;
        let r = g.region;
        if self.layer != 1 {
            return String::new();
        }
        let mut s = format!(
            "<button class='heading' data-action='fold-balance' aria-expanded='{}'>{}<span><b>{}</b><small>{}</small></span>{}</button>",
            !self.folded,
            crest(r),
            REGIONS[r],
            t!("balance.title"),
            icon("chev")
        );
        if self.folded {
            return s;
        }
        s += "<div class='tiles'>";
        for (k, symbol) in GOOD_ICONS.iter().enumerate() {
            let (made, used) = g.balance(&self.w, r, k);
            let net = made - used;
            let (class, arrow) = trend(net);
            let shown = self.goods == Some(k);
            write!(
                s,
                "<button data-action='lens-goods:{}' aria-pressed='{shown}' title='{}'>{}<strong>{}</strong><b class='{class}'>{}<i>{arrow}</i></b>{}<small>{} <em>{}</em></small><small>{} <em>{}</em></small></button>",
                if shown { GOODS } else { k },
                format_args!(
                    "{} · {} {} · {} {}",
                    t!("warehouse.day", good(k), signed(net)),
                    t!("balance.made"),
                    number(made),
                    t!("balance.used"),
                    number(used)
                ),
                icon(symbol),
                good(k),
                signed(net),
                cover(made, used),
                t!("balance.made"),
                number(made),
                t!("balance.used"),
                number(used)
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// What a province makes and uses. Whoever may not look into its books sees a lock instead.
    pub fn production_page(&self) -> String {
        let i = self.selected;
        let own = self.g.owns(i);
        let mut s = self.on_the_way(i);
        s += &self.development(i);
        if own && self.choosing {
            s += &self.choices(i)
        }
        if !self.reads(i) {
            return s + &self.spy_lock() + &self.trade_ties(self.g.provinces[i].owner);
        }
        s += &self.balance_sheet(i);
        s += &self.figures(i);
        if !own {
            s += &self.trade_ties(self.g.provinces[i].owner)
        }
        s
    }
    /// The one good that a province develops, with the button to change it.
    fn development(&self, i: usize) -> String {
        let g = &self.g;
        let k = g.product(&self.w, i);
        let left = g.setup_left(i);
        let mut s = format!(
            "<section class='develops' data-waits='{}'><span class='emblem'>{}</span><strong>{}</strong><b>+{}<small>{}</small></b>",
            left > 0,
            icon(GOOD_ICONS[k]),
            good(k),
            number(self.w.yields(i, k)),
            t!("balance.a_day")
        );
        if g.owns(i) {
            write!(
                s,
                "<button type='button' class='tiny' data-action='choose-product' aria-expanded='{}'>{}</button>",
                self.choosing,
                t!("production.change")
            )
            .unwrap()
        }
        if left > 0 {
            let done = 100 - (left * 100 / PRICES.production.setup_minutes.max(1)).min(100);
            write!(
                s,
                "<p>{}{}</p><div class='track'><i style='width:{done}%'></i></div>",
                icon("clock"),
                duration(left)
            )
            .unwrap()
        }
        s + "</section>"
    }
    /// What the land of a province is worth for a good.
    fn suitability(&self, i: usize, k: usize) -> &'static str {
        match (self.w.yields(i, k), k) {
            (0, _) => t!("production.locked"),
            (_, 3 | 5..) => t!("production.deposit"),
            _ if self.w.suits(i, k) => t!("production.rich"),
            _ => t!("production.basic"),
        }
    }
    /// Everything the province can turn to. A rare good without a deposit stays locked.
    fn choices(&self, i: usize) -> String {
        let g = &self.g;
        let current = g.product(&self.w, i);
        let mut s = String::from("<div class='goods lines'>");
        for k in COMMON.into_iter().chain(RARE) {
            let (class, rate) = match self.w.yields(i, k) {
                0 => ("locked", icon("lock")),
                n if self.w.suits(i, k) => ("rich", format!("+{}", number(n))),
                n => ("", format!("+{}", number(n))),
            };
            let hint = match g.production_check(&self.w, i, k) {
                Err(why) => why,
                Ok(()) => t!("production.make", some_good(k)),
            };
            let (action, note) = if k == current {
                (String::new(), t!("production.now"))
            } else {
                let turn = order(&Command::Produce(i, k));
                (format!("data-action='{turn}'"), self.suitability(i, k))
            };
            write!(
                s,
                "<button class='{class}' {action} aria-pressed='{}' title='{hint}' {}>{}<strong>{}</strong><b>{rate}</b><small>{note}</small></button>",
                k == current,
                if class == "locked" { "disabled" } else { "" },
                icon(GOOD_ICONS[k]),
                good(k)
            )
            .unwrap()
        }
        s + &format!(
            "<p>{}{}</p></div>",
            icon("clock"),
            duration(PRICES.production.setup_minutes)
        )
    }
    /// The gold and every good of a province on one line each. The good it develops stands out,
    /// and the one the player opens says where it comes from and how to get more.
    fn balance_sheet(&self, i: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let product = g.product(&self.w, i);
        let some = |n: i64| if n == 0 { "–".into() } else { number(n) };
        let mut s = format!(
            "<h3>{}</h3><div class='sheet'><div><small>{}</small><small>{}</small><small>{}</small><small>{}</small></div>",
            t!("balance.title"),
            t!("balance.made"),
            t!("balance.used"),
            t!("balance.net"),
            t!("balance.stock")
        );
        let (taxes, upkeep) = (g.province_taxes(i), g.province_upkeep(i));
        let net = g.province_income(i);
        let (class, arrow) = trend(net);
        write!(
            s,
            "<div class='money'>{}<strong>{}{}</strong><span>{}</span><span>{}</span><b class='{class}'>{}<i>{arrow}</i></b><span>{}</span></div>",
            icon("coins"),
            t!("word.gold"),
            cover(taxes, upkeep),
            some(taxes),
            some(upkeep),
            signed(net),
            if own {
                number(g.regions[g.region].gold)
            } else {
                "?".into()
            }
        )
        .unwrap();
        for (k, symbol) in GOOD_ICONS.iter().enumerate() {
            let (made, used) = (g.made(&self.w, i, k), g.used(i, k));
            let net = made - used;
            let (class, arrow) = trend(net);
            let open = self.goods == Some(k);
            // What a foreign region shares among its provinces is its own business.
            let held = (k < 3 || own).then(|| g.available_stock(g.region, i, k));
            let mut stock = held.map_or("?".into(), number);
            if let Some(n) = held.filter(|_| net < 0) {
                write!(stock, "<small>{}</small>", t!("balance.lasts", n / -net)).unwrap()
            }
            write!(
                s,
                "<button class='{}' data-action='lens-goods:{}' aria-expanded='{open}' title='{}'>{}<strong>{}{}</strong><span>{}</span><span>{}</span><b class='{class}'>{}<i>{arrow}</i></b><span>{stock}</span></button>",
                match (k == product, made + used) {
                    (true, _) => "product",
                    (_, 0) => "idle",
                    _ => "",
                },
                if open { GOODS } else { k },
                t!("warehouse.day", good(k), signed(net)),
                icon(symbol),
                good(k),
                cover(made, used),
                some(made),
                some(used),
                signed(net)
            )
            .unwrap();
            if open {
                s += &self.explained(i, k)
            }
        }
        s + "</div>"
    }
    /// Where a good comes from, what happens when it runs out, and how to get more or sell some.
    fn explained(&self, i: usize, k: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let sites = g.produced(&self.w, i, k);
        let incoming = if k < 3 { g.trade.incoming(i)[k] } else { 0 };
        let mut s = String::from("<div class='ledger'>");
        for (label, n) in [
            (t!("balance.town"), g.made(&self.w, i, k) - sites),
            (t!("warehouse.sites"), sites),
            (t!("warehouse.arriving"), incoming + g.arriving(i, k)),
        ] {
            if n > 0 {
                write!(s, "<span>{label}<b>+{}</b></span>", number(n)).unwrap()
            }
        }
        if own && k < 3 && g.forecast_stock(&self.w, i, k) < 0 {
            write!(
                s,
                "<p class='shortage'>{}</p>",
                t!(
                    "warehouse.runs_out_tonight",
                    good(k),
                    [
                        t!("warehouse.happiness_falls_by_3"),
                        t!("warehouse.jobs_fall_by_2"),
                        t!("warehouse.wealth_falls_by_2")
                    ][k]
                )
            )
            .unwrap()
        }
        if own {
            s += "<div>";
            s += &button(
                &format!("trade:{k}"),
                "market",
                t!("warehouse.buy"),
                "secondary",
            );
            s += &button(
                &format!("sell:{k}"),
                "coins",
                t!("warehouse.sell"),
                "secondary",
            );
            if k < 3 && (0..g.provinces.len()).any(|j| j != i && g.owns(j)) {
                s += &button(
                    &format!("bring:{i}:{k}"),
                    "truck",
                    t!("balance.bring"),
                    "secondary",
                )
            }
            s += "</div>"
        }
        s + "</div>"
    }
    /// The workers, one step away, then jobs, wealth and the tax of the province.
    fn figures(&self, i: usize) -> String {
        let g = &self.g;
        let p = &g.provinces[i];
        let mut s = String::new();
        if g.owns(i) {
            let c = &g.camps[i];
            write!(
                s,
                "<button class='row' data-action='economy_tab:{LABOR}'>{}<div><b>{}</b></div><strong class='{}'>{}<small>/ {}</small></strong>{}</button>",
                icon("people"),
                t!("word.workers"),
                if c.idle() > 0 { "warning" } else { "" },
                c.workers - c.idle(),
                c.workers,
                icon("right")
            )
            .unwrap()
        }
        s += "<div class='figures'>";
        for (label, n) in [
            (t!("word.jobs"), p.jobs),
            (t!("word.wealth"), p.wealth),
            (t!("word.taxes"), p.taxes),
        ] {
            write!(
                s,
                "<div><small>{label}</small><b>{n}%</b><div class='track'><i style='width:{n}%'></i></div></div>"
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// The government of a foreign province, and whether goods pass between it and the player.
    fn trade_ties(&self, b: usize) -> String {
        let g = &self.g;
        let (class, note) = match g.diplomacy.block(g.region, b) {
            Some(why) => ("missing", why),
            None if g.diplomacy.pact(g.region, b) => {
                ("positive", t!("warehouse.trade_without_duty"))
            }
            None if g.human(b) => ("missing", t!("warehouse.needs_trade_pact")),
            None => ("", t!("warehouse.open_trade")),
        };
        format!(
            "<button class='diplomat' data-action='peer:{b}'>{}<span><b>{}</b><small class='{class}'>{note}</small></span><strong>{}</strong>{}</button>",
            crest(b),
            self.leader(b),
            council::score(g.diplomacy.opinion[b][g.region]),
            icon("right")
        )
    }
    /// Whether the player may read the accounts of a province.
    pub fn reads(&self, _: usize) -> bool {
        true
    }
    pub fn spy_lock(&self) -> String {
        String::new()
    }
}
