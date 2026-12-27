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
    economy::{program, supply_cost},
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
/// What a market changes in its province.
pub fn market() -> String {
    format!(
        "{}, {}",
        t!("happiness.jobs", "+18"),
        t!("happiness.wealth", "+14")
    )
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
            s += &format!(
                "<h3>{}</h3><div class='deeds'>",
                t!("happiness.help_province")
            );
            s += &self.services();
            s += &format!(
                "</div><h3>{}</h3><div class='deeds'>",
                t!("happiness.all_provinces")
            );
            s += &self.welfare();
            s += &self.throne();
            s += "</div>";
            s += &button(
                "open:wellbeing",
                "happy",
                t!("dialogs.unhappiest_provinces"),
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
                std::cmp::Ordering::Greater => t!("happiness.getting_happier"),
                std::cmp::Ordering::Less => t!("happiness.getting_unhappier"),
                _ => t!("happiness.content"),
            },
            if target == p.happiness {
                t!("happiness.no_change_expected").into()
            } else {
                t!("happiness.heading_one_point_day", target)
            }
        );
        if g.owns(i) && g.forecast_stock(&self.w, i, 0) < 0 {
            s += &format!(
                "<p class='shortage'>{}</p>",
                t!("happiness.food_runs_out_tonight")
            );
            s += &button("trade:0", "food", t!("happiness.get_food"), "secondary")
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
            (t!("happiness.basics"), 30),
            (t!("happiness.jobs"), (p.jobs / 2) as i32),
            (t!("happiness.wealth"), (p.wealth / 3) as i32),
            (t!("happiness.taxes"), -(p.taxes as i32)),
            (t!("happiness.fountains"), if p.civic.water { 8 } else { 0 }),
            (t!("happiness.welfare"), g.mods(p.owner).happiness as i32),
            (
                t!("happiness.capital"),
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
            "<form class='taxform'><input type='hidden' name='form' value='tax'><label>{} <output id='taxvalue'>{tax}%</output></label><input aria-label='{}' data-live='taxpreview' type='range' min='0' max='100' value='{tax}' name='tax'><div id='taxpreview'>{}</div><div class='duo'><button class='primary'>{}</button><button type='button' class='secondary' data-action='tax-all'>{}</button></div></form>",
            t!("word.taxes"),
            t!("happiness.tax_rate"),
            self.tax_preview(tax),
            t!("happiness.set_here"),
            t!("happiness.set_everywhere")
        )
    }
    pub fn tax_preview(&self, tax: u32) -> String {
        let i = self.selected;
        let now = self.g.provinces[i].taxes;
        let mood = now as i32 - tax as i32;
        format!(
            "<b>{}</b>{}{}",
            t!(
                "happiness.gold_day",
                format_args!("{:+}", self.g.taxes_at(i, tax) - self.g.province_upkeep(i))
            ),
            if mood == 0 {
                String::new()
            } else {
                format!(
                    " · {}",
                    t!("happiness.one_happiness", format_args!("{:+}", mood))
                )
            },
            if tax > 55 {
                format!(" · {}", t!("happiness.jobs_shrink"))
            } else if tax < 20 {
                format!(" · {}", t!("happiness.jobs_grow"))
            } else {
                String::new()
            }
        )
    }
    /// Orders with an effect today, then the two buildings that stay.
    fn services(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        let mut s = self.civic(
            Project::Relief,
            &t!("happiness.one_happiness", "+8"),
            "heart",
        );
        for (k, effect) in [
            t!("happiness.one_happiness", "+6"),
            t!("happiness.jobs", "+6"),
            t!("happiness.wealth", "+6"),
        ]
        .iter()
        .enumerate()
        {
            s += &Deed {
                action: format!("supply:{k}"),
                icon: art::GOOD_ICONS[k],
                title: program(k),
                effect: t!("happiness.once_day", effect),
                cost: format!("{} {}", supply_cost(k), some_good(k)),
                blocked: g.supply_check(i, k).err(),
            }
            .draw()
        }
        let gold = g.invest_cost(g.region);
        s += &Deed {
            action: "invest".into(),
            icon: "jobs",
            title: t!("happiness.create_jobs"),
            effect: [
                t!("happiness.jobs", "+12"),
                t!("happiness.wealth", "+8"),
                t!("happiness.one_happiness", "+5"),
            ]
            .join(", "),
            cost: t!("treaty.gold", gold),
            blocked: if p.jobs == 100 && p.wealth == 100 && p.happiness == 100 {
                Some(t!("game.fully_developed").into())
            } else if g.regions[g.region].gold < gold {
                Some(t!("game.not_enough_gold").into())
            } else {
                None
            },
        }
        .draw();
        s + &self.civic(Project::Water, t!("happiness.8_happiness_good"), "happy")
            + &self.civic(Project::Market, &market(), "bank")
    }
    /// A project under construction, with the time left and the ways to end it sooner.
    pub fn civic_job(&self, k: Project, symbol: &str) -> Option<String> {
        let g = &self.g;
        let i = self.selected;
        let c = &g.provinces[i].civic;
        let end = match k {
            Project::Market => c.market_end,
            Project::Water => c.water_end,
            Project::Relief => None,
        }?;
        let price = c.payments[k as usize].unwrap_or_else(|| catalog::item(k.id()));
        let finish = format!(
            "{} · {} {}",
            t!("word.finish"),
            price.rush_tokens,
            icon("token")
        );
        Some(format!(
            "<div class='deed'>{}<span><b>{}</b><small>{}</small></span>{}{}</div>",
            icon(symbol),
            k.name(),
            t!("time.left", duration(end - g.now)),
            region::action(Command::ChangeCivic(i, k, end, true), &finish),
            region::action(Command::ChangeCivic(i, k, end, false), t!("word.cancel"))
        ))
    }
    fn civic(&self, k: Project, effect: &str, symbol: &str) -> String {
        let g = &self.g;
        let i = self.selected;
        let c = &g.provinces[i].civic;
        let (action, built) = match k {
            Project::Market => ("market", c.market),
            Project::Water => ("water", c.water),
            Project::Relief => ("relief", false),
        };
        if let Some(job) = self.civic_job(k, symbol) {
            return job;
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
                t!("happiness.once_day", effect)
            } else {
                let time = g.network.regions[g.region].minutes(minutes, true);
                format!("{effect} · {}", duration(time))
            },
            cost: t!("treaty.gold", k.price()),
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
                effect: format!("{} · {effect}", t!("word.active")),
                cost: t!("happiness.stop").into(),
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
            cost: t!("treaty.influence", price),
            blocked: check.err().map(|why| {
                if full {
                    t!("happiness.no_free_economic_policy").into()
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
                t!("happiness.free_policy_slot"),
                t!("happiness.government"),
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
        let effect = t!("happiness.happiness_twice_as_long", capital::HAPPINESS);
        if g.is_capital(i) {
            return settled("crown", t!("dialogs.capital"), &effect);
        }
        let old = self.w.places[g.capital(g.region)].city();
        Deed {
            action: format!(
                "act:{}",
                serde_json::to_string(&Command::Capital(i)).unwrap()
            ),
            icon: "crown",
            title: t!("happiness.make_capital"),
            effect: t!("happiness.loses", effect, old),
            cost: t!("happiness.free").into(),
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
            (
                SHOWS_BUILDINGS + 1,
                t!("happiness.shows_you_its_buildings"),
                "eye",
            ),
            (SHOWS_TROOPS, t!("happiness.shows_you_its_troops"), "swords"),
        ];
        steps.retain(|s| s.0 < joins);
        steps.push((joins, t!("happiness.joins_you_without_war"), "flag"));
        let mut s = format!(
            "<h3>{}</h3><section class='esteem'><div class='line'><b>{}</b><strong>{value}%</strong></div><div class='ladder'><i style='width:{value}%'></i>",
            t!("happiness.reputation_here"),
            match value {
                0..15 => t!("happiness.they_distrust_you"),
                15..40 => t!("happiness.they_barely_know_you"),
                40..70 => t!("happiness.they_like_you"),
                _ => t!("happiness.they_love_you"),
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
            shift(
                siege_pct(value),
                t!("happiness.slower_conquer"),
                t!("happiness.faster_conquer"),
            ),
            shift(
                resistance_pct(value),
                t!("happiness.stronger_defense"),
                t!("happiness.weaker_defense"),
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !effects.is_empty() {
            write!(
                s,
                "<small>{}</small>",
                t!("happiness.now", effects.join(" · "))
            )
            .unwrap()
        }
        s += &format!(
            "</section><h3>{}</h3><div class='deeds'>",
            t!("happiness.win_them_over")
        );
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
                    "{}{}",
                    t!("treaty.gold", gold),
                    if power > 0 {
                        format!(" · {}", t!("treaty.influence", power))
                    } else {
                        String::new()
                    }
                ),
                cost: format!("+{}%", g.mission_gain(i, r, k)),
                blocked: (purse.gold < gold || purse.power < power)
                    .then(|| t!("happiness.not_enough_gold_or").into()),
            }
            .draw()
        }
        s += "</div>";
        let heard = g.propaganda_pct(i);
        if heard < 100 {
            write!(
                s,
                "<p class='tip'>{}</p>",
                if g.is_capital(i) {
                    t!("happiness.their_capital", 100 - heard)
                } else {
                    t!("happiness.shelter", 100 - heard)
                }
            )
            .unwrap()
        }
        if !g.partners(r, owner) {
            s += &button(
                "open:espionage",
                "search",
                t!("council.send_spy"),
                "secondary",
            );
            s += &self.spy_reports()
        }
        s + &button(
            "open:peace",
            "flag",
            t!("dialogs.who_likes_you_most"),
            "secondary",
        )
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
        pair(t!("happiness.tax_rate"), format!("{}%", p.taxes))
            + &self.mood_link(
                t!("happiness.taxes_jobs_services"),
                t!("happiness.happiness_view"),
                "",
            )
    }
}
