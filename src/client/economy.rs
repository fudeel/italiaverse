//! The panel of the Economy view. It has three pages, one for each thing that players do here:
//! the market, where everything costs gold, the exchange of goods, and what is made and used.
use super::{
    art::{GOOD_ICONS, crest, icon},
    ui::button,
    *,
};
use crate::{catalog::GOODS, logistics::Payment};
use std::fmt::Write;

/// The pages of the panel. The workers (`LABOR`) belong to the first one.
pub const PRODUCTION: usize = 0;
pub const MARKET: usize = 1;
pub const BARTER: usize = 2;

/// The icon of a good, or of gold.
pub fn coin(good: Option<usize>) -> String {
    icon(good.map_or("coins", |k| GOOD_ICONS[k]))
}
pub fn title(good_or_gold: Option<usize>) -> &'static str {
    good_or_gold.map_or(t!("word.gold"), good)
}
/// So much of a good or of gold, as a number with its icon.
pub fn sum(p: Payment) -> String {
    format!(
        "<span class='sum' title='{}'>{}{}</span>",
        title(p.good),
        number(p.amount),
        coin(p.good)
    )
}
/// A number that fits below a small picture.
pub fn short(v: i64) -> String {
    match v {
        ..10_000 => number(v),
        10_000..1_000_000 => language::decimal(v as f64 / 1e3, usize::from(v < 100_000)) + "k",
        _ => language::decimal(v as f64 / 1e6, 1) + "M",
    }
}
/// What goes away and what comes for it.
pub fn trade_of(gives: Payment, gets: Payment) -> String {
    format!(
        "<span class='pair'>{}{}{}</span>",
        sum(gives),
        icon("right"),
        sum(gets)
    )
}
/// Goods side by side to choose one, each with a number. The one after the last good is gold.
pub fn strip(
    cmd: &str,
    current: Option<usize>,
    goods: impl Iterator<Item = usize>,
    note: impl Fn(usize) -> (&'static str, String),
) -> String {
    let mut s = String::from("<div class='strip'>");
    for k in goods {
        let this = (k < GOODS).then_some(k);
        let (class, note) = note(k);
        write!(
            s,
            "<button type='button' data-action='{cmd}:{k}' aria-pressed='{}' title='{}'>{}<b class='{class}'>{note}</b></button>",
            current == Some(k),
            title(this),
            coin(this)
        )
        .unwrap()
    }
    s + "</div>"
}

impl App {
    pub fn economy_panel(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let page = self.economy_tab;
        // The market and the exchange belong to the region, the rest to a province.
        let (name, title, model, focus) = if matches!(page, MARKET | BARTER) {
            (
                t!("word.economy"),
                REGIONS[g.region],
                if page == MARKET { "hall" } else { "warehouse" },
                String::new(),
            )
        } else {
            (
                REGIONS[g.provinces[i].owner],
                self.w.places[i].city(),
                map::settlement(&self.w.places[i]),
                button(
                    &format!("go:{i}"),
                    "focus",
                    t!("ui.center_province"),
                    "only",
                ),
            )
        };
        let face = if matches!(page, MARKET | BARTER) {
            g.region
        } else {
            g.provinces[i].owner
        };
        let mut s = format!(
            "<div class='scene'>{}<div>{}<div><small>{name}</small><h1>{title}</h1></div>{focus}</div></div><nav class='economy_tab' aria-label='{}'>",
            barracks::model(model),
            crest(face),
            t!("word.economy")
        );
        for (n, symbol, label, badge) in [
            (MARKET, "market", t!("economy.market"), 0),
            (BARTER, "swap", t!("economy.exchange"), self.invitations()),
            (PRODUCTION, "chart", t!("economy.production"), 0),
        ] {
            write!(
                s,
                "<button data-action='economy_tab:{n}' aria-pressed='{}'>{}<span>{label}</span>{}</button>",
                page == n || page == LABOR && n == PRODUCTION,
                icon(symbol),
                trade::badge(badge)
            )
            .unwrap()
        }
        let (class, id, body) = match page {
            _ if matches!(page, MARKET | BARTER) && !g.active_region(g.region) => (
                "market",
                "none".into(),
                format!(
                    "<p class='tip'>{}</p>",
                    t!("warehouse.region_needs_province_first_2")
                ),
            ),
            MARKET => (
                "market",
                format!("market-{}", self.trade_side),
                self.market_page(),
            ),
            BARTER => ("market", "exchange".into(), self.barter_page()),
            LABOR if g.owns(i) => ("", format!("labor-{i}"), self.labor_page()),
            _ => ("", format!("production-{i}"), self.production_page()),
        };
        write!(
            s,
            "</nav><section class='details eco {class}' data-scroll id='eco-{id}'>{body}</section>"
        )
        .unwrap();
        s
    }
    /// The workers of a province, one step behind what it makes.
    fn labor_page(&self) -> String {
        format!(
            "<button class='back' data-action='economy_tab:{PRODUCTION}'>{}<span>{}</span></button>{}{}",
            icon("left"),
            t!("word.workers"),
            self.on_the_way(self.selected),
            self.labor()
        )
    }
    /// Show another page. What was half done on the page before is gone.
    pub fn turn_page(&mut self, page: usize) {
        self.till = None;
        self.swap.picking = None;
        if page == BARTER {
            self.suggest_swap()
        }
        self.economy_tab = page
    }
}
