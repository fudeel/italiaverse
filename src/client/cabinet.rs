//! The government screen: one page with the form of government, one-tap plans and the branches.
//! A branch holds its policies above its talents, which `talents.rs` draws together with the page
//! about influence. Policies cost influence and talents cost points, but both go into one draft
//! that the bar at the bottom explains and one button sends.
use super::{art::icon, *};
use crate::{
    politics::{CARDS, Card, FORMS, Form, Modifiers, SLOTS, Slot, fits},
    talents::{POLITICS, find, gifts},
};
use std::fmt::Write;

/// A government made for one goal: a form and the cards that serve it, best first.
struct Plan {
    title: &'static str,
    icon: &'static str,
    line: &'static str,
    form: Form,
    cards: [Card; 4],
}
fn plans() -> [Plan; 4] {
    [
        Plan {
            title: t!("cabinet.get_rich"),
            icon: "coins",
            line: t!("cabinet.more_taxes_cheaper_trade"),
            form: Form::Republic,
            cards: [
                Card::TaxReform,
                Card::CentralBank,
                Card::TradeLeague,
                Card::FreePorts,
            ],
        },
        Plan {
            title: t!("cabinet.plan_attack"),
            icon: "swords",
            line: t!("cabinet.stronger_faster_armies"),
            form: Form::Junta,
            cards: [
                Card::Shock,
                Card::Blitz,
                Card::TaxReform,
                Card::Conscription,
            ],
        },
        Plan {
            title: t!("cabinet.plan_defend"),
            icon: "shield",
            line: t!("cabinet.tough_garrisons_at_half"),
            form: Form::Junta,
            cards: [
                Card::Fortress,
                Card::Conscription,
                Card::CentralBank,
                Card::TaxReform,
            ],
        },
        Plan {
            title: t!("cabinet.win_friends"),
            icon: "branch",
            line: t!("cabinet.more_influence_support"),
            form: Form::Federation,
            cards: [
                Card::Exchange,
                Card::Envoys,
                Card::CentralBank,
                Card::Conscription,
            ],
        },
    ]
}

fn slot_class(k: Slot) -> &'static str {
    match k {
        Slot::Economic => "economic",
        Slot::Military => "military",
        Slot::Diplomatic => "diplomatic",
        Slot::Wildcard => "wildcard",
    }
}
/// The branch that holds the slots of a kind.
fn branch_of(kind: Slot) -> usize {
    let mut branches = POLITICS.branches.iter();
    branches.position(|b| b.slot == Some(kind)).unwrap_or(0)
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
fn effects(m: &Modifiers) -> [(&'static str, i64, &'static str, bool); 20] {
    [
        (t!("word.taxes"), m.tax, "%", false),
        (t!("cabinet.influence_day"), m.influence, "", false),
        (t!("word.attack"), m.attack, "%", false),
        (t!("word.defense"), m.defense, "%", false),
        (t!("cabinet.march_time"), m.march, "%", true),
        (t!("cabinet.garrison_cost"), m.upkeep, "%", true),
        (t!("word.happiness"), m.happiness as i64, "", false),
        (
            t!("cabinet.support_per_mission"),
            m.support as i64,
            "",
            false,
        ),
        (t!("cabinet.gold_per_trade_pact"), m.dividend, "", false),
        (t!("cabinet.ai_governments"), m.goodwill as i64, "", false),
        (t!("cabinet.gold_cost_local_jobs"), -m.invest, "", true),
        (t!("cabinet.gold_freight_per_lot"), -m.freight, "", true),
        (
            t!("cabinet.trade_duty"),
            -50 * m.duty_half as i64,
            "%",
            true,
        ),
        (t!("cabinet.influence_people"), m.people, "%", false),
        (t!("cabinet.foreign_propaganda"), -m.shield, "%", true),
        (t!("cabinet.building_time"), m.build, "%", true),
        (t!("cabinet.training_time"), m.train, "%", true),
        (t!("cabinet.conquest_time"), m.siege, "%", true),
        (t!("cabinet.own_spy_risk"), -(m.cover as i64), "%", true),
        (t!("cabinet.foreign_spy_risk"), m.watch as i64, "%", false),
    ]
}
/// The difference between two governments as short tags, or everything one gives.
pub(super) fn tags(from: &Modifiers, to: &Modifiers) -> String {
    let mut s = String::new();
    for ((label, a, unit, lower), (_, b, _, _)) in effects(from).into_iter().zip(effects(to)) {
        if a != b {
            write!(
                s,
                "<span class='effect {}'><b>{:+}{unit}</b> {}</span>",
                if (b < a) == lower { "good" } else { "bad" },
                b - a,
                t!("word.lower", label)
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
        self.wings()
            + &if self.wing == super::talents::INFLUENCE {
                self.influence_view()
            } else {
                self.cabinet_view()
            }
    }
    fn cabinet_view(&self) -> String {
        let (form, cards) = self.draft_government();
        let slots = layout(form, &cards);
        self.points_view(form)
            + &self.plans_view(form, &cards)
            + &self.branches(|k| self.policy_slots(&slots, k))
            + &self.neutrality_row()
            + &self.government_bar(form, &cards, &slots)
    }
    /// Whole governments that one tap drafts.
    fn plans_view(&self, form: Form, cards: &[Card]) -> String {
        let g = &self.g;
        let gov = g.government(g.region);
        let mut s = format!(
            "<section class='plans'><small>{}</small>",
            t!("cabinet.choose_goal")
        );
        for (k, plan) in plans().iter().enumerate() {
            let filled = self.plan_cards(plan);
            write!(
                s,
                "<button class='plan' data-action='plan:{k}' aria-pressed='{}' title='{}'>{}<span><b>{}</b><em>{}</em></span></button>",
                plan.form == form && same(&filled, cards),
                plan.line,
                icon(plan.icon),
                plan.title,
                if plan.form == gov.form && same(&filled, &gov.cards) {
                    t!("word.active").into()
                } else {
                    icon("crown") + &g.reform_cost(g.region, plan.form, &filled).to_string()
                }
            )
            .unwrap()
        }
        s + "</section>"
    }
    /// The policies of a branch. Without a slot for them it leads to the forms of government.
    fn policy_slots(&self, slots: &[(Slot, Option<Card>)], branch: usize) -> String {
        let gov = self.g.government(self.g.region);
        let mut s = String::new();
        for (k, (kind, card)) in slots.iter().enumerate() {
            if branch_of(*kind) != branch {
                continue;
            }
            let action = match card {
                // Welfare is switched in the Happiness view.
                Some(Card::Welfare) => format!(
                    "services:{}",
                    if self.g.owns(self.selected) {
                        self.selected
                    } else {
                        self.g.home(&self.w)
                    }
                ),
                _ => format!("desk:{}", k + 1),
            };
            write!(
                s,
                "<button class='policy {}{}' data-action='{action}' aria-expanded='{}' title='{}'>{}<b>{}</b></button>",
                slot_class(*kind),
                match card {
                    None => " vacant",
                    Some(c) if !gov.cards.contains(c) => " draft",
                    _ => "",
                },
                self.desk == Some(k + 1),
                card.map_or(kind.title(), Card::effect),
                icon(card.map_or("plus", Card::icon)),
                card.map_or(kind.title(), Card::title)
            )
            .unwrap()
        }
        if s.is_empty() && SLOTS.iter().any(|&kind| branch_of(kind) == branch) {
            write!(
                s,
                "<button class='policy shut' data-action='desk:0' title='{0}'>{1}<b>{0}</b></button>",
                t!("cabinet.no_slot"),
                icon("lock")
            )
            .unwrap()
        }
        s
    }
    /// The bar at the bottom: what was tapped last, and the draft with the button that sends it.
    fn government_bar(&self, form: Form, cards: &[Card], slots: &[(Slot, Option<Card>)]) -> String {
        let g = &self.g;
        let r = g.region;
        let now = g.mods(r);
        let drafting = self.reform.is_some() || !self.learn.is_empty();
        let mut s = String::from("<footer id='reform'>");
        match self.desk {
            Some(0) => s += &self.form_options(form),
            Some(k) if k <= slots.len() => s += &self.card_options(slots, k - 1),
            _ if find(&self.talent).is_some() => s += &self.talent_card(),
            _ => {
                let (label, given) = if drafting {
                    let mut then = g.mods_with(r, form, cards);
                    then.add(&gifts(&self.learn));
                    (t!("cabinet.changes"), tags(&now, &then))
                } else {
                    (t!("talents.now"), tags(&Modifiers::default(), &now))
                };
                if !given.is_empty() {
                    write!(
                        s,
                        "<div class='effects'><small>{label}</small>{given}</div>"
                    )
                    .unwrap()
                } else {
                    let none = if drafting {
                        t!("cabinet.same_bonuses_as_now")
                    } else {
                        t!("cabinet.hint")
                    };
                    write!(s, "<p>{none}</p>").unwrap()
                }
            }
        }
        if drafting {
            s += &self.draft_buttons(form, cards)
        }
        s + "</footer>"
    }
    /// Undo and the button that sends the whole draft, with its price.
    fn draft_buttons(&self, form: Form, cards: &[Card]) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::new();
        let mut label = vec![];
        let mut ready = true;
        if !self.learn.is_empty() {
            label.push(t!("talents.points", self.learn.len()))
        }
        if self.reform.is_some() {
            let cost = g.reform_cost(r, form, cards);
            label.push(if cost > 0 {
                t!("treaty.influence", cost)
            } else {
                t!("cabinet.free").into()
            });
            if let Err(why) = g.reform_check(form, cards) {
                ready = false;
                let have = g.regions[r].power;
                let daily = g.influence_income(r);
                let wait = if have < cost && daily > 0 {
                    format!(
                        " · {}",
                        t!(
                            "cabinet.you_have_about_days",
                            have,
                            (cost - have + daily - 1) / daily
                        )
                    )
                } else {
                    String::new()
                };
                write!(s, "<p class='missing'>{why}{wait}</p>").unwrap()
            }
        }
        write!(
            s,
            "<div class='duo'><button type='button' class='secondary' data-action='reform-reset'>{}</button><button type='button' class='primary' data-action='reform' {}>{} · {}</button></div>",
            t!("word.undo"),
            if ready { "" } else { "disabled" },
            t!("word.apply"),
            label.join(" · ")
        )
        .unwrap();
        s
    }
    fn form_options(&self, form: Form) -> String {
        let g = &self.g;
        let land = g.provinces.iter().filter(|p| p.owner == g.region).count();
        let mut s = options_head("crown", t!("cabinet.form"), 0);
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
                    t!("politics.needs_provinces", f.provinces())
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
        let mut s = options_head(kind.icon(), kind.title(), k + 1);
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
    /// Keep a draft only while it differs from the government in force.
    fn draft(&mut self, form: Form, cards: Vec<Card>) {
        let gov = self.g.government(self.g.region);
        self.reform = (form != gov.form || !same(&cards, &gov.cards)).then_some((form, cards))
    }
    /// Open a part, pick a plan, a form or a policy, or send the draft with its talents.
    pub fn draft_reform(&mut self, cmd: &str, id: usize) {
        let (form, cards) = self.draft_government();
        self.unlearn = false;
        if cmd != "reform" {
            self.talent.clear()
        }
        match cmd {
            "desk" => self.desk = (self.desk != Some(id)).then_some(id),
            "plan" => {
                let plans = plans();
                let Some(plan) = plans.get(id) else { return };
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
                let learn = self.learn.clone();
                let order = match (self.reform.is_some(), learn.is_empty()) {
                    (true, true) => Command::Reform(form, cards),
                    (true, false) => Command::Govern(form, cards, learn),
                    (false, false) => Command::Talents(learn),
                    (false, true) => return,
                };
                self.negotiating = true;
                self.desk = None;
                return send(order);
            }
            _ => {
                self.reform = None;
                self.learn.clear();
                self.desk = None
            }
        }
        self.dialog_view()
    }
}
/// The title of a list of choices in the bar, with the button that closes it.
fn options_head(symbol: &str, title: &str, part: usize) -> String {
    format!(
        "<div class='options-head'>{}<b>{title}</b>{}</div><div class='options-list'>",
        icon(symbol),
        super::ui::button(&format!("desk:{part}"), "close", t!("word.close"), "only")
    )
}
