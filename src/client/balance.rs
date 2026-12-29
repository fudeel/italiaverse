//! Profit and loss in goods. The card in the corner of the Economy map adds up the whole region.
//! The Goods tab says what the selected province develops, then lists what it makes, uses and
//! keeps of every good.
use super::{
    art::{GOOD_ICONS, crest, icon},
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
    /// What a region gains or loses of every good in a day: the player's own, or the one of a
    /// selected province whose books are open. A good opens on the map, with the share of every
    /// province.
    pub fn region_balance(&self) -> String {
        let g = &self.g;
        let r = if self.show && self.reads(self.selected) {
            g.provinces[self.selected].owner
        } else {
            g.region
        };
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
    /// The one good that a province develops, and behind a button all it can turn to.
    pub fn development(&self, i: usize) -> String {
        let g = &self.g;
        let k = g.product(&self.w, i);
        let own = g.owns(i);
        let left = g.setup_left(i);
        let sites: Vec<_> = self.worksites[i]
            .1
            .iter()
            .map(|&j| self.w.comuni[j].name.as_str())
            .collect();
        let mut s = format!(
            "<section class='develops' data-waits='{}'><span class='emblem'>{}</span><div><small>{}</small><strong>{}</strong><small>{}</small></div><b>+{}<small>{}</small></b>",
            left > 0,
            icon(GOOD_ICONS[k]),
            t!("production.develops", self.w.places[i].city()),
            good(k),
            self.suitability(i, k),
            number(self.w.yields(i, k)),
            t!("balance.a_day")
        );
        if left > 0 {
            let done = 100 - (left * 100 / PRICES.production.setup_minutes.max(1)).min(100);
            write!(
                s,
                "<p>{}{}</p><div class='track'><i style='width:{done}%'></i></div>",
                icon("clock"),
                t!("production.sites_open", duration(left))
            )
            .unwrap()
        } else if !sites.is_empty() {
            write!(
                s,
                "<p>{}{}</p>",
                icon("map"),
                t!("production.sites", sites.join(", "))
            )
            .unwrap()
        }
        if own {
            let (symbol, label) = if self.choosing {
                ("close", t!("word.close"))
            } else {
                ("layers", t!("production.change"))
            };
            s += &button("choose-product", symbol, label, "secondary")
        }
        s += "</section>";
        if own && self.choosing {
            s += &self.choices(i)
        }
        s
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
        let mut s = String::new();
        for (label, goods) in [
            (t!("production.common"), COMMON),
            (t!("production.rare"), RARE),
        ] {
            write!(
                s,
                "<div class='lines-of'>{label}</div><div class='goods lines'>"
            )
            .unwrap();
            for k in goods {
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
            s += "</div>"
        }
        s + &format!(
            "<p class='tip'>{}</p>",
            t!(
                "production.setup",
                duration(PRICES.production.setup_minutes)
            )
        )
    }
    /// Every good of a province on one line. The one it develops stands out, and the selected one
    /// is explained below.
    pub fn balance_sheet(&self, i: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let product = g.product(&self.w, i);
        let mut s = format!(
            "<h3>{}</h3><div class='sheet'><div><small>{}</small><small>{}</small><small>{}</small><small>{}</small></div>",
            t!("balance.title"),
            t!("balance.made"),
            t!("balance.used"),
            t!("balance.net"),
            t!("balance.stock")
        );
        for (k, symbol) in GOOD_ICONS.iter().enumerate() {
            let (made, used) = (g.made(&self.w, i, k), g.used(i, k));
            let net = made - used;
            let (class, arrow) = trend(net);
            let some = |n: i64| if n == 0 { "–".into() } else { number(n) };
            // What a foreign region shares among its provinces is its own business.
            let held = (k < 3 || own).then(|| g.available_stock(g.region, i, k));
            let mut stock = held.map_or("?".into(), number);
            if let Some(n) = held.filter(|_| net < 0) {
                write!(stock, "<small>{}</small>", t!("balance.lasts", n / -net)).unwrap()
            }
            write!(
                s,
                "<button class='{}' data-action='goods:{k}' aria-pressed='{}' title='{}'>{}<strong>{}{}</strong><span>{}</span><span>{}</span><b class='{class}'>{}<i>{arrow}</i></b><span>{stock}</span></button>",
                match (k == product, made + used) {
                    (true, _) => "product",
                    (_, 0) => "idle",
                    _ => "",
                },
                k == self.market_good,
                t!("warehouse.day", good(k), signed(net)),
                icon(symbol),
                good(k),
                cover(made, used),
                some(made),
                some(used),
                signed(net)
            )
            .unwrap()
        }
        s += "</div>";
        s + &self.explained(i, self.market_good)
    }
    /// Where a good comes from, and what happens when it runs out.
    fn explained(&self, i: usize, k: usize) -> String {
        let g = &self.g;
        let own = g.owns(i);
        let sites = g.produced(&self.w, i, k);
        let incoming = if k < 3 { g.trade.incoming(i)[k] } else { 0 };
        let mut s = format!("<div class='ledger'><b>{}</b>", good(k));
        for (label, n) in [
            (t!("balance.town"), g.made(&self.w, i, k) - sites),
            (t!("warehouse.sites"), sites),
            (t!("warehouse.arriving"), incoming + g.arriving(i, k)),
        ] {
            if n > 0 {
                write!(s, "<span>{label}<b>+{}</b></span>", number(n)).unwrap()
            }
        }
        s += "</div>";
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
        } else if own && k >= 3 {
            write!(
                s,
                "<p class='tip'>{}</p>",
                t!("warehouse.all_provinces_share", some_good(k))
            )
            .unwrap()
        }
        s
    }
}
