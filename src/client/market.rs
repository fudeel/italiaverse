//! The lists behind the panel: the gold of the region, what it lacks tonight and its daily routes.
use super::{art::icon, ui::button, *};
use std::fmt::Write;

impl App {
    pub fn accounts(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::from("<div class='balance'>");
        for (key, n) in [
            (
                t!("market.taxes_less_upkeep"),
                g.income(r) - g.pact_income(r),
            ),
            (t!("market.trade_pacts_per_day"), g.pact_income(r)),
            (t!("market.trade_by_midnight"), g.route_net(r)),
            (
                t!("market.expected_at_midnight"),
                g.income(r) + g.route_net(r),
            ),
            (t!("market.trade_today"), g.trade.today[r]),
            (t!("market.trade_yesterday"), g.trade.yesterday[r]),
        ] {
            write!(
                s,
                "<div class='line'>{key}<b>{}</b></div>",
                t!("treaty.gold", format_args!("{:+}", n))
            )
            .unwrap()
        }
        s += "</div>";
        s += &button(
            "open:routes",
            "map",
            t!("market.manage_routes"),
            "secondary",
        );
        s + &self.shortages()
    }
    /// Provinces that run out of a good at midnight.
    pub fn shortages(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let mut risks = Vec::new();
        for i in 0..g.provinces.len() {
            if g.owns(i) {
                for k in 0..3 {
                    let name = good(k);
                    let left = g.forecast_stock(&self.w, i, k);
                    if left < 0 {
                        risks.push((left, i, k, name))
                    }
                }
            }
        }
        if !risks.is_empty() {
            risks.sort();
            s += &format!("<h3>{}</h3>", t!("market.shortages_tonight"));
            for (left, i, k, name) in risks {
                write!(s, "<button class='policy' data-action='stockroom:{i}:{k}'><div><b>{}</b><small>{name} · {}</small></div>{}</button>", self.w.places[i].city(), t!("market.short", -left), icon("right")).unwrap();
            }
        }
        s
    }
    pub fn routes(&self, all: bool, local: bool) -> String {
        let g = &self.g;
        let mut s = String::new();
        for r in &g.trade.routes {
            let d = r.deal;
            let ours = [d.region, d.partner].contains(&g.region);
            if !all && !ours {
                continue;
            }
            let (src, dst) = d.endpoints();
            if local && ![src, dst].contains(&self.selected) {
                continue;
            }
            let net = if d.partner == g.region && !d.domestic() {
                if d.import {
                    r.quote.value
                } else {
                    -r.quote.value
                }
            } else {
                r.quote.net(d)
            };
            let price = match net {
                0 => t!("market.trucks").into(),
                n => t!("market.gold_each", format_args!("{:+}", n)),
            };
            write!(s, "<div class='policy'>{}<div><b>{} → {}</b><small>{} {} · {price} · {}</small></div>", icon(super::art::GOOD_ICONS[d.good]), self.w.places[src].city(), self.w.places[dst].city(), d.amount, some_good(d.good), t!("time.left", r.left)).unwrap();
            if ours {
                write!(
                    s,
                    "<button class='tiny' data-action='endroute:{}'>{}</button>",
                    r.id,
                    t!("happiness.stop")
                )
                .unwrap()
            }
            s += "</div>"
        }
        if !s.is_empty() {
            s = format!(
                "<h3>{}</h3><small class='footnote'>{}</small>{s}",
                t!("market.daily_routes"),
                t!("market.next_departure", duration(1440 - g.now % 1440))
            )
        }
        s
    }
}
