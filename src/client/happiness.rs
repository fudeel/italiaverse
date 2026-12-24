//! The Happiness view. Everything that changes the mood of a province is ordered here: taxes,
//! jobs, services, the welfare policy and the capital at home, and the reputation of the player
//! abroad.
use super::{
    art::icon,
    ui::{button, link, pair},
    *,
};
use crate::{
    capital, catalog,
    economy::{PROGRAMS, supply_cost},
    politics::Card,
    reputation::{resistance_pct, siege_pct},
    sight::{SHOWS_BUILDINGS, SHOWS_TROOPS},
};
use std::fmt::Write;

/// One order as a button: what it does, what it costs and why it cannot be given now.
struct Deed<'a> {
    action: String,
    icon: &'a str,
    title: &'a str,
    effect: String,
    cost: String,
    blocked: Option<String>,
}
impl Deed<'_> {
    fn draw(self) -> String {
        format!(
            "<button type='button' class='deed' data-action='{}' {}>{}<span><b>{}</b><small>{}</small>{}</span><strong>{}</strong></button>",
            self.action,
            if self.blocked.is_some() {
                "disabled"
            } else {
                ""
            },
            icon(self.icon),
            self.title,
            self.effect,
            self.blocked
                .map(|why| format!("<small class='missing'>{why}</small>"))
                .unwrap_or_default(),
            self.cost
        )
    }
}
/// Something already in place.
fn settled(symbol: &str, title: &str, effect: &str) -> String {
    format!(
        "<div class='deed settled'>{}<span><b>{title}</b><small>{effect}</small></span><strong>{}</strong></div>",
        icon(symbol),
        icon("star")
    )
}
/// "12% faster", "8% slower" or nothing at 100%.
fn shift(pct: i64, more: &str, less: &str) -> Option<String> {
    match pct - 100 {
        0 => None,
        d if d > 0 => Some(format!("{d}% {more}")),
        d => Some(format!("{}% {less}", -d)),
    }
}

impl App {
    pub fn happiness_panel(&self) -> String {
        let mut s = self.mood() + &self.reasons();
        if self.g.owns(self.selected) {
            s += &self.tax_form();
            s += "<h3>Help this province</h3><div class='deeds'>";
            s += &self.services();
            s += "</div><h3>All your provinces</h3><div class='deeds'>";
            s += &self.welfare();
            s += &self.throne();
            s += "</div>";
            s += &button(
                "open:wellbeing",
                "happy",
                "Unhappiest provinces",
                "secondary",
            )
        } else {
            s += &self.courtship()
        }
        s
    }
    fn mood(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        let target = g.target(i);
        let mut s = format!(
            "<div class='mood' style='--pct:{0}%'><strong>{0}%</strong><div><b>{1}</b><small>{2}</small></div></div>",
            p.happiness,
            match target.cmp(&p.happiness) {
                std::cmp::Ordering::Greater => "Getting happier",
                std::cmp::Ordering::Less => "Getting unhappier",
                _ => "Content",
            },
            if target == p.happiness {
                "No change expected".into()
            } else {
                format!("Heading to {target}%, one point a day")
            }
        );
        if g.owns(i) && g.forecast_stock(i, 0) < 0 {
            s += "<p class='shortage'>Food runs out tonight. Happiness will drop.</p>";
            s += &button("trade:0", "food", "Get food", "secondary")
        }
        s
    }
    /// What the happiness target is made of, one chip each.
    fn reasons(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        let mut s = String::from("<div class='reasons'>");
        for (k, v) in [
            ("basics", 30),
            ("jobs", (p.jobs / 2) as i32),
            ("wealth", (p.wealth / 3) as i32),
            ("taxes", -(p.taxes as i32)),
            ("fountains", if p.civic.water { 8 } else { 0 }),
            ("welfare", g.mods(p.owner).happiness as i32),
            (
                "capital",
                if g.is_capital(i) {
                    capital::HAPPINESS as i32
                } else {
                    0
                },
            ),
        ] {
            if v != 0 {
                write!(
                    s,
                    "<span class='{}'><b>{v:+}</b> {k}</span>",
                    if v < 0 { "negative" } else { "positive" }
                )
                .unwrap()
            }
        }
        s + "</div>"
    }
    fn tax_form(&self) -> String {
        let tax = self
            .tax_draft
            .unwrap_or(self.g.provinces[self.selected].taxes);
        format!(
            "<form class='taxform'><input type='hidden' name='form' value='tax'><label>Taxes <output id='taxvalue'>{tax}%</output></label><input aria-label='Tax rate' data-live='taxpreview' type='range' min='0' max='100' value='{tax}' name='tax'><div id='taxpreview'>{}</div><div class='duo'><button class='primary'>Set here</button><button type='button' class='secondary' data-action='tax-all'>Set everywhere</button></div></form>",
            self.tax_preview(tax)
        )
    }
    pub fn tax_preview(&self, tax: u32) -> String {
        let i = self.selected;
        let now = self.g.provinces[i].taxes;
        let mood = now as i32 - tax as i32;
        format!(
            "<b>{:+} gold a day</b>{}{}",
            self.g.taxes_at(i, tax) - self.g.province_upkeep(i),
            if mood == 0 {
                String::new()
            } else {
                format!(" · {mood:+} happiness")
            },
            if tax > 55 {
                " · jobs shrink"
            } else if tax < 20 {
                " · jobs grow"
            } else {
                ""
            }
        )
    }
    /// Orders with an effect today, then the two buildings that stay.
    fn services(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        let mut s = self.civic(Project::Relief, "+8 happiness", "heart");
        for (k, effect) in ["+6 happiness", "+6 jobs", "+6 wealth"].iter().enumerate() {
            s += &Deed {
                action: format!("supply:{k}"),
                icon: art::GOOD_ICONS[k],
                title: PROGRAMS[k],
                effect: format!("{effect}, once a day"),
                cost: format!(
                    "{} {}",
                    supply_cost(k),
                    crate::camp::SUPPLIES[k].to_lowercase()
                ),
                blocked: g.supply_check(i, k).err(),
            }
            .draw()
        }
        let gold = g.invest_cost(g.region);
        s += &Deed {
            action: "invest".into(),
            icon: "jobs",
            title: "Create jobs",
            effect: "+12 jobs, +8 wealth, +5 happiness".into(),
            cost: format!("{gold} gold"),
            blocked: if p.jobs == 100 && p.wealth == 100 && p.happiness == 100 {
                Some("Fully developed".into())
            } else if g.regions[g.region].gold < gold {
                Some("Not enough gold".into())
            } else {
                None
            },
        }
        .draw();
        s + &self.civic(Project::Water, "+8 happiness for good", "happy")
            + &self.civic(Project::Market, "+18 jobs, +14 wealth", "bank")
    }
    fn civic(&self, k: Project, effect: &str, symbol: &str) -> String {
        let g = &self.g;
        let i = self.selected;
        let c = &g.provinces[i].civic;
        let (action, built, end) = match k {
            Project::Market => ("market", c.market, c.market_end),
            Project::Water => ("water", c.water, c.water_end),
            Project::Relief => ("relief", false, None),
        };
        if let Some(t) = end {
            let price = c.payments[k as usize].unwrap_or_else(|| catalog::item(k.id()));
            return format!(
                "<div class='deed'>{}<span><b>{}</b><small>{} left</small></span>{}{}</div>",
                icon(symbol),
                k.name(),
                duration(t - g.now),
                region::action(
                    Command::ChangeCivic(i, k, t, true),
                    &format!("Finish · {} {}", price.rush_tokens, icon("token")),
                ),
                region::action(Command::ChangeCivic(i, k, t, false), "Cancel")
            );
        }
        if built {
            return settled(symbol, k.name(), effect);
        }
        let minutes = catalog::item(k.id()).minutes;
        Deed {
            action: action.into(),
            icon: symbol,
            title: k.name(),
            effect: if k == Project::Relief {
                format!("{effect}, once a day")
            } else {
                let time = g.network.regions[g.region].minutes(minutes, true);
                format!("{effect} · {}", duration(time))
            },
            cost: format!("{} gold", k.price()),
            blocked: g.project_check(i, k).err(),
        }
        .draw()
    }
    /// The welfare policy acts on every province, so it is one switch.
    fn welfare(&self) -> String {
        let (cards, on) = self.welfare_cards();
        let form = self.g.government(self.g.region).form;
        let check = self.g.reform_check(form, &cards);
        let effect = Card::Welfare.effect();
        if on {
            return Deed {
                action: "welfare".into(),
                icon: "heart",
                title: Card::Welfare.title(),
                effect: format!("Active · {effect}"),
                cost: "Stop".into(),
                blocked: check.err(),
            }
            .draw();
        }
        let price = self.g.reform_cost(self.g.region, form, &cards);
        let full = !crate::politics::fits(form, &cards);
        let s = Deed {
            action: "welfare".into(),
            icon: "heart",
            title: Card::Welfare.title(),
            effect: effect.into(),
            cost: format!("{price} influence"),
            blocked: check.err().map(|why| {
                if full {
                    "No free economic policy slot".into()
                } else {
                    why
                }
            }),
        }
        .draw();
        if full {
            s + &link(
                "open:government",
                "crown",
                "Free a policy slot",
                "In your government",
                "",
            )
        } else {
            s
        }
    }
    /// The policy cards with the welfare state switched, and whether it is on now.
    pub fn welfare_cards(&self) -> (Vec<Card>, bool) {
        let mut cards = self.g.government(self.g.region).cards.clone();
        let on = cards.contains(&Card::Welfare);
        if on {
            cards.retain(|&c| c != Card::Welfare)
        } else {
            cards.push(Card::Welfare)
        }
        (cards, on)
    }
    /// The capital, or the button that brings it here.
    fn throne(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let effect = format!(
            "+{} happiness, twice as long to conquer, half the enemy propaganda",
            capital::HAPPINESS
        );
        if g.is_capital(i) {
            return settled("crown", "Your capital", &effect);
        }
        let old = self.w.places[g.capital(g.region)].city();
        Deed {
            action: format!(
                "act:{}",
                serde_json::to_string(&Command::Capital(i)).unwrap()
            ),
            icon: "crown",
            title: "Make this your capital",
            effect: format!("{effect}. {old} loses this."),
            cost: "Free".into(),
            blocked: g.capital_check(i).err(),
        }
        .draw()
    }
    /// What the people of a foreign province think of the player, and how to change it.
    fn courtship(&self) -> String {
        let g = &self.g;
        let (i, r) = (self.selected, g.region);
        let owner = g.provinces[i].owner;
        let value = g.reputation(i, r);
        let joins = g.rules.threshold;
        let mut steps = vec![
            (SHOWS_BUILDINGS + 1, "Shows you its buildings", "eye"),
            (SHOWS_TROOPS, "Shows you its troops", "swords"),
        ];
        steps.retain(|s| s.0 < joins);
        steps.push((joins, "Joins you without a war", "flag"));
        let mut s = format!(
            "<h3>Your reputation here</h3><section class='esteem'><div class='line'><b>{}</b><strong>{value}%</strong></div><div class='ladder'><i style='width:{value}%'></i>",
            match value {
                0..15 => "They distrust you",
                15..40 => "They barely know you",
                40..70 => "They like you",
                _ => "They love you",
            }
        );
        for (at, ..) in &steps {
            write!(s, "<u style='left:{at}%'></u>").unwrap()
        }
        s += "</div><div class='steps'>";
        for (at, what, symbol) in &steps {
            write!(
                s,
                "<span class='{}'>{}<b>{at}%</b> {what}</span>",
                if value >= *at { "reached" } else { "" },
                icon(symbol)
            )
            .unwrap()
        }
        s += "</div>";
        // The same percentages the battle and the siege use.
        let effects: Vec<String> = [
            shift(siege_pct(value), "slower to conquer", "faster to conquer"),
            shift(resistance_pct(value), "stronger defense", "weaker defense"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !effects.is_empty() {
            write!(s, "<small>Now {}</small>", effects.join(" · ")).unwrap()
        }
        s += "</section><h3>Win them over</h3><div class='deeds'>";
        for (key, k) in [
            ("talk", Mission::Diplomacy),
            ("ad", Mission::Propaganda),
            ("aid", Mission::Aid),
        ] {
            let (gold, power) = k.cost(0);
            let purse = &g.regions[r];
            s += &Deed {
                action: format!("order:{key}"),
                icon: k.icon(),
                title: k.title(),
                effect: format!(
                    "{gold} gold{}",
                    if power > 0 {
                        format!(" · {power} influence")
                    } else {
                        String::new()
                    }
                ),
                cost: format!("+{}%", g.mission_gain(i, r, k)),
                blocked: (purse.gold < gold || purse.power < power)
                    .then(|| "Not enough gold or influence".into()),
            }
            .draw()
        }
        s += "</div>";
        let heard = g.propaganda_pct(i);
        if heard < 100 {
            write!(
                s,
                "<p class='tip'>{} {}% weaker here.</p>",
                if g.is_capital(i) {
                    "This is their capital. A siege takes twice as long and propaganda is"
                } else {
                    "A happy capital protects this region. Propaganda is"
                },
                100 - heard
            )
            .unwrap()
        }
        if !g.partners(r, owner) {
            s += &button("open:espionage", "search", "Send spy", "secondary");
            s += &self.spy_reports()
        }
        s + &button("open:peace", "flag", "Who likes you most", "secondary")
    }
    /// The way from the other views to the orders in this one.
    pub fn mood_link(&self, title: &str, detail: &str, tail: &str) -> String {
        link(
            &format!("services:{}", self.selected),
            "happy",
            title,
            detail,
            tail,
        )
    }
    /// The numbers of the Budget tab. The orders behind them are in the Happiness view.
    pub fn budget(&self) -> String {
        let p = &self.g.provinces[self.selected];
        pair("Tax rate", format!("{}%", p.taxes))
            + &self.mood_link("Taxes, jobs and services", "In the Happiness view", "")
    }
}
