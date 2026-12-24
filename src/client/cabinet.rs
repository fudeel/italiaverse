//! The government screen. It always speaks for the whole region: what the government gives
//! now, one-tap plans, and a tile per part for players who want to choose themselves.
use super::{
    art::{crest, icon},
    *,
};
use crate::politics::{CARDS, Card, FORMS, Form, Modifiers, SLOTS, Slot, fits};
use std::fmt::Write;

/// A government made for one goal: a form and the cards that serve it, best first.
struct Plan {
    title: &'static str,
    icon: &'static str,
    line: &'static str,
    form: Form,
    cards: [Card; 4],
}
const PLANS: [Plan; 4] = [
    Plan {
        title: "Get rich",
        icon: "coins",
        line: "More taxes, cheaper trade",
        form: Form::Republic,
        cards: [
            Card::TaxReform,
            Card::CentralBank,
            Card::TradeLeague,
            Card::FreePorts,
        ],
    },
    Plan {
        title: "Attack",
        icon: "swords",
        line: "Stronger and faster armies",
        form: Form::Junta,
        cards: [
            Card::Shock,
            Card::Blitz,
            Card::TaxReform,
            Card::Conscription,
        ],
    },
    Plan {
        title: "Defend",
        icon: "shield",
        line: "Tough garrisons at half the cost",
        form: Form::Junta,
        cards: [
            Card::Fortress,
            Card::Conscription,
            Card::CentralBank,
            Card::TaxReform,
        ],
    },
    Plan {
        title: "Win friends",
        icon: "branch",
        line: "More influence and support",
        form: Form::Federation,
        cards: [
            Card::Exchange,
            Card::Envoys,
            Card::CentralBank,
            Card::Conscription,
        ],
    },
];

fn slot_class(k: Slot) -> &'static str {
    match k {
        Slot::Economic => "economic",
        Slot::Military => "military",
        Slot::Diplomatic => "diplomatic",
        Slot::Wildcard => "wildcard",
    }
}
/// Cards in the order the host fills slots: each in its own kind, then the wildcards.
fn layout(form: Form, cards: &[Card]) -> Vec<(Slot, Option<Card>)> {
    let mut slots: Vec<(Slot, Option<Card>)> = SLOTS
        .iter()
        .zip(form.slots())
        .flat_map(|(&k, n)| std::iter::repeat_n((k, None), n))
        .collect();
    for &c in cards {
        let place = slots
            .iter()
            .position(|s| s.0 == c.slot() && s.1.is_none())
            .or_else(|| {
                slots
                    .iter()
                    .position(|s| s.0 == Slot::Wildcard && s.1.is_none())
            });
        if let Some(k) = place {
            slots[k].1 = Some(c)
        }
    }
    slots
}
/// The cards of a list that fit the form, in order. Welfare is switched in the Happiness
/// view, so a change of government here never drops it.
fn fill(form: Form, cards: &[Card]) -> Vec<Card> {
    let welfare = cards.iter().filter(|c| **c == Card::Welfare);
    let others = cards.iter().filter(|c| **c != Card::Welfare);
    let mut kept = vec![];
    for &c in welfare.chain(others) {
        if fits(form, &[kept.as_slice(), &[c]].concat()) {
            kept.push(c)
        }
    }
    kept
}
fn same(a: &[Card], b: &[Card]) -> bool {
    a.len() == b.len() && a.iter().all(|c| b.contains(c))
}
/// Label, value, unit and whether less is better, for everything a government changes.
fn effects(m: &Modifiers) -> [(&'static str, i64, &'static str, bool); 13] {
    [
        ("taxes", m.tax, "%", false),
        ("influence a day", m.influence, "", false),
        ("attack", m.attack, "%", false),
        ("defense", m.defense, "%", false),
        ("march time", m.march, "%", true),
        ("garrison cost", m.upkeep, "%", true),
        ("happiness", m.happiness as i64, "", false),
        ("support per mission", m.support as i64, "", false),
        ("gold per trade pact", m.dividend, "", false),
        ("with AI governments", m.goodwill as i64, "", false),
        ("gold cost of local jobs", -m.invest, "", true),
        ("gold freight per lot", -m.freight, "", true),
        ("trade duty", -50 * m.duty_half as i64, "%", true),
    ]
}
/// The difference between two governments as short tags, or everything one gives.
fn tags(from: &Modifiers, to: &Modifiers) -> String {
    let mut s = String::new();
    for ((label, a, unit, lower), (_, b, _, _)) in effects(from).into_iter().zip(effects(to)) {
        if a != b {
            write!(
                s,
                "<span class='effect {}'><b>{:+}{unit}</b> {label}</span>",
                if (b < a) == lower { "good" } else { "bad" },
                b - a
            )
            .unwrap()
        }
    }
    s
}

impl App {
    /// The reform being drafted, or the government in force.
    fn draft_government(&self) -> (Form, Vec<Card>) {
        let gov = self.g.government(self.g.region);
        self.reform
            .clone()
            .unwrap_or_else(|| (gov.form, gov.cards.clone()))
    }
    /// The cards of a plan, with Welfare kept if it is in force.
    fn plan_cards(&self, plan: &Plan) -> Vec<Card> {
        let gov = self.g.government(self.g.region);
        let welfare = gov.cards.iter().filter(|c| **c == Card::Welfare);
        let cards: Vec<Card> = welfare.chain(&plan.cards).copied().collect();
        fill(plan.form, &cards)
    }
    pub fn government_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let gov = g.government(r);
        let (form, cards) = self.draft_government();
        let (mut land, mut happiness) = (0, 0);
        for p in g.provinces.iter().filter(|p| p.owner == r) {
            land += 1;
            happiness += p.happiness as usize;
        }
        let now = g.mods(r);
        let given = tags(&Modifiers::default(), &now);
        let mut s = format!(
            "<section class='realm-card'>{}<div><b>{}</b><small>Rules {} of {}</small></div></section><div class='realm-stats'>",
            crest(r),
            gov.form.title(),
            if land == 1 {
                "the only province".into()
            } else {
                format!("all {land} provinces")
            },
            REGIONS[r]
        );
        for (symbol, value, label) in [
            ("coins", format!("{:+}", g.income(r)), "gold a day"),
            (
                "crown",
                format!("{:+}", g.rules.influence_daily + now.influence),
                "influence a day",
            ),
            (
                "happy",
                format!("{}%", happiness / land.max(1)),
                "average happiness",
            ),
        ] {
            write!(
                s,
                "<div>{}<b>{value}</b><small>{label}</small></div>",
                icon(symbol)
            )
            .unwrap()
        }
        write!(
            s,
            "</div><div class='effects'>{}</div><h3>Choose a goal</h3><div class='plans'>",
            if given.is_empty() {
                "<span class='effect'>No bonus yet. Choose a goal below.</span>"
            } else {
                &given
            }
        )
        .unwrap();
        for (k, plan) in PLANS.iter().enumerate() {
            let filled = self.plan_cards(plan);
            let current = plan.form == gov.form && same(&filled, &gov.cards);
            write!(
                s,
                "<button class='plan' data-action='plan:{k}' aria-pressed='{}'>{}<b>{}</b><small>{}</small><em>{}</em></button>",
                plan.form == form && same(&filled, &cards),
                icon(plan.icon),
                plan.title,
                plan.line,
                if current {
                    "Active".into()
                } else {
                    format!("{} influence", g.reform_cost(r, plan.form, &filled))
                }
            )
            .unwrap()
        }
        write!(
            s,
            "</div><h3>Or choose each part</h3><div class='desk'><button class='part' data-action='desk:0' aria-expanded='{}'>{}<small>Government</small><b>{}</b><span>{}</span></button>",
            self.desk == Some(0),
            icon("crown"),
            form.title(),
            form.bonus()
        )
        .unwrap();
        let slots = layout(form, &cards);
        for (k, (kind, card)) in slots.iter().enumerate() {
            let (action, title, effect) = match card {
                Some(Card::Welfare) => (
                    format!(
                        "services:{}",
                        if g.owns(self.selected) {
                            self.selected
                        } else {
                            g.home(&self.w)
                        }
                    ),
                    Card::Welfare.title(),
                    "Change it in Happiness",
                ),
                Some(c) => (format!("desk:{}", k + 1), c.title(), c.effect()),
                None => (format!("desk:{}", k + 1), "Empty", "Tap to add a policy"),
            };
            write!(
                s,
                "<button class='part {}{}' data-action='{action}' aria-expanded='{}'>{}<small>{}</small><b>{title}</b><span>{effect}</span></button>",
                slot_class(*kind),
                if card.is_none() { " vacant" } else { "" },
                self.desk == Some(k + 1),
                icon(kind.icon()),
                if *kind == Slot::Wildcard {
                    "Any policy"
                } else {
                    kind.title()
                }
            )
            .unwrap()
        }
        s += "</div>";
        match self.desk {
            Some(0) => s += &self.form_options(form, land),
            Some(k) if k <= slots.len() => s += &self.card_options(&slots, k - 1),
            _ => {}
        }
        s + &self.reform_bar(form, &cards)
    }
    fn form_options(&self, form: Form, land: usize) -> String {
        let mut s = String::from("<div class='options-list'>");
        for (k, f) in FORMS.iter().enumerate() {
            let mut pips = String::new();
            for (kind, n) in SLOTS.iter().zip(f.slots()) {
                for _ in 0..n {
                    write!(pips, "<i class='{}'></i>", slot_class(*kind)).unwrap()
                }
            }
            let locked = land < f.provinces();
            write!(
                s,
                "<button data-action='regime:{k}' aria-pressed='{}' {}><b>{}</b><small>{}</small><span class='pips'>{pips}</span></button>",
                *f == form,
                if locked { "disabled" } else { "" },
                f.title(),
                if locked {
                    format!("Needs {} provinces", f.provinces())
                } else {
                    f.bonus().into()
                }
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// Policies for one slot. Cards already used in another slot are left out.
    fn card_options(&self, slots: &[(Slot, Option<Card>)], k: usize) -> String {
        let (kind, now) = slots[k];
        let mut s = String::from("<div class='options-list'>");
        for (i, c) in CARDS.iter().enumerate() {
            let fits_kind = kind == Slot::Wildcard || c.slot() == kind;
            let elsewhere = slots
                .iter()
                .enumerate()
                .any(|(j, slot)| j != k && slot.1 == Some(*c));
            if !fits_kind || elsewhere || *c == Card::Welfare {
                continue;
            }
            write!(
                s,
                "<button class='{}' data-action='card:{i}' aria-pressed='{}'><b>{}</b><small>{}</small></button>",
                slot_class(c.slot()),
                now == Some(*c),
                c.title(),
                c.effect()
            )
            .unwrap()
        }
        s + "</div>"
    }
    /// What the drafted reform changes and costs. Hidden while nothing is drafted.
    fn reform_bar(&self, form: Form, cards: &[Card]) -> String {
        if self.reform.is_none() {
            return String::new();
        }
        let g = &self.g;
        let r = g.region;
        let check = g.reform_check(form, cards);
        let cost = g.reform_cost(r, form, cards);
        let mut changes = tags(&g.mods(r), &Game::modifiers(form, cards));
        if changes.is_empty() {
            changes = "<span class='effect'>Same bonuses as now</span>".into()
        }
        let note = match &check {
            Ok(_) => String::new(),
            Err(why) => {
                let have = g.regions[r].power;
                let daily = g.rules.influence_daily + g.mods(r).influence;
                let wait = if have < cost && daily > 0 {
                    format!(
                        " · you have {have}, about {} days to go",
                        (cost - have + daily - 1) / daily
                    )
                } else {
                    String::new()
                };
                format!("<p class='missing'>{why}{wait}</p>")
            }
        };
        let price = if cost > 0 {
            format!("{cost} influence")
        } else {
            "free".into()
        };
        format!(
            "<footer id='reform'><div class='effects'>{changes}</div>{note}<div class='duo'><button type='button' class='secondary' data-action='reform-reset'>Undo</button><button type='button' class='primary' data-action='reform' {}>Apply · {price}</button></div></footer>",
            if check.is_err() { "disabled" } else { "" }
        )
    }
    /// Keep a draft only while it differs from the government in force.
    fn draft(&mut self, form: Form, cards: Vec<Card>) {
        let gov = self.g.government(self.g.region);
        self.reform = (form != gov.form || !same(&cards, &gov.cards)).then_some((form, cards))
    }
    /// Open a part, pick a plan, a form or a policy, or send the reform.
    pub fn draft_reform(&mut self, cmd: &str, id: usize) {
        let (form, cards) = self.draft_government();
        match cmd {
            "desk" => self.desk = (self.desk != Some(id)).then_some(id),
            "plan" => {
                let Some(plan) = PLANS.get(id) else { return };
                let cards = self.plan_cards(plan);
                self.desk = None;
                self.draft(plan.form, cards)
            }
            "regime" => {
                let Some(&f) = FORMS.get(id) else { return };
                let cards = fill(f, &cards);
                self.desk = layout(f, &cards)
                    .iter()
                    .position(|slot| slot.1.is_none())
                    .map(|k| k + 1);
                self.draft(f, cards)
            }
            "card" => {
                let Some(&c) = CARDS.get(id) else { return };
                let mut slots = layout(form, &cards);
                let Some(k) = self
                    .desk
                    .and_then(|k| k.checked_sub(1))
                    .filter(|&k| k < slots.len())
                else {
                    return;
                };
                if slots[k].0 != Slot::Wildcard && slots[k].0 != c.slot() {
                    return;
                }
                slots[k].1 = (slots[k].1 != Some(c)).then_some(c);
                let cards: Vec<Card> = slots.iter().filter_map(|slot| slot.1).collect();
                // Cards may move up when one is taken out. Go on with this part if it is empty,
                // or with the next empty one, or close the list.
                let slots = layout(form, &cards);
                self.desk = Some(k)
                    .filter(|&k| slots[k].1.is_none())
                    .or_else(|| slots.iter().position(|slot| slot.1.is_none()))
                    .map(|k| k + 1);
                self.draft(form, cards)
            }
            "reform" => {
                self.negotiating = true;
                self.desk = None;
                return send(Command::Reform(form, cards));
            }
            _ => {
                self.reform = None;
                self.desk = None
            }
        }
        self.dialog_view()
    }
}
