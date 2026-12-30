//! The Happiness view. Everything that changes the mood of a province is ordered here: taxes,
//! jobs, services, the welfare policy and the capital. Abroad it only tells how people feel.
use super::{
    art::icon,
    ui::{button, link},
    *,
};
use crate::{
    capital, catalog,
    economy::{program, supply_cost},
    politics::Card,
};
use std::fmt::Write;

/// One order as a button: what it does, what it costs and why it cannot be given now.
pub struct Deed<'a> {
    pub action: String,
    pub icon: &'a str,
    pub title: &'a str,
    pub effect: String,
    pub cost: String,
    pub blocked: Option<String>,
}
impl Deed<'_> {
    pub fn draw(self) -> String {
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
impl App {
    pub fn happiness_panel(&self) -> String {
        let mut s = self.mood();
        if self.g.knows_mood(self.g.region, self.selected) {
            s += &self.reasons()
        } else if self.spy_target() {
            s += &self.spy_lock()
        }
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
        }
        s
    }
    /// How people feel, and where that is heading if the player can know.
    pub(super) fn mood(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        if !g.knows_mood(g.region, i) {
            return format!(
                "<div class='mood' style='--pct:{0}%'><strong>{0}%</strong></div>",
                p.happiness
            );
        }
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
            s += &button(
                &format!("trade-food:{i}"),
                "food",
                t!("happiness.get_food"),
                "secondary",
            )
        }
        s
    }
    /// What the happiness target is made of, one chip each.
    pub(super) fn reasons(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let p = &g.provinces[i];
        let mut s = String::from("<div class='reasons'>");
        for (k, v) in [
            (t!("happiness.basics"), 30),
            (&t!("word.lower", t!("word.jobs")), (p.jobs / 2) as i32),
            (&t!("word.lower", t!("word.wealth")), (p.wealth / 3) as i32),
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
                let time = g.work_minutes(g.region, minutes, true);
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
}
