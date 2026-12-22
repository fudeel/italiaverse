//! The government and the treasury. Forms and policy cards follow Civilization VI. The
//! ledger, loans and army pay follow Europa Universalis. Both screens show the same
//! formulas the host applies, so a change previews its exact effect.
use super::{art::icon, ui::button, *};
use crate::{
    politics::{CARDS, Card, FORMS, Form, SLOTS, Slot, fits},
    treasury::{INTEREST, LOAN, MIN_MAINTENANCE},
};
use std::fmt::Write;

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
fn line(label: &str, n: i64) -> String {
    format!(
        "<div class='line'><span>{label}</span><b class='{}'>{n:+}</b></div>",
        if n < 0 {
            "negative"
        } else if n > 0 {
            "positive"
        } else {
            ""
        }
    )
}

impl App {
    /// The reform being drafted, or the government in force.
    fn draft_government(&self) -> (Form, Vec<Card>) {
        let gov = self.g.government(self.g.region);
        self.reform
            .clone()
            .unwrap_or_else(|| (gov.form, gov.cards.clone()))
    }
    pub fn government_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let gov = g.government(r);
        let (form, cards) = self.draft_government();
        let land = g.provinces.iter().filter(|p| p.owner == r).count();
        let mut s = format!(
            "<div class='regime'>{}<div><small>Government in force</small><b>{}</b><span>{}{}</span></div><strong>{} influence</strong></div>",
            icon("crown"),
            gov.form.title(),
            gov.form.bonus(),
            if gov.since > 0 {
                format!(" · adopted {}", date(gov.since))
            } else {
                String::new()
            },
            number(g.regions[r].power)
        );
        s += "<p class='council-intro'>Your government determines which policies you can use across your region. The regional council has one economic, one military and one diplomatic slot. It has no automatic bonus.</p><h3>1 · Choose a government</h3><div class='polities'>";
        for (k, f) in FORMS.iter().enumerate() {
            let mut slots = String::new();
            for (kind, n) in SLOTS.iter().zip(f.slots()) {
                for _ in 0..n {
                    write!(
                        slots,
                        "<i class='{}' title='{}'></i>",
                        slot_class(*kind),
                        kind.title()
                    )
                    .unwrap()
                }
            }
            let locked = land < f.provinces();
            let limit = match f {
                Form::Council => "No flexible slot",
                Form::Republic => "Military cards need the wildcard",
                Form::Federation => "No flexible slot",
                Form::Junta => "Diplomatic cards need the wildcard",
                Form::Technocracy => "No automatic bonus",
            };
            let capacity = SLOTS
                .iter()
                .zip(f.slots())
                .filter(|(_, n)| *n > 0)
                .map(|(slot, n)| format!("{n} {}", slot.title()))
                .collect::<Vec<_>>()
                .join(" · ");

            write!(
                s,
                "<button class='polity' data-action='regime:{k}' aria-pressed='{}' {}><b>{}</b><span class='pips'>{slots}</span><small class='benefit'>{}</small><small>{capacity}</small><small class='tradeoff'>{limit}</small>{}</button>",
                *f == form,
                if locked { "disabled" } else { "" },
                f.title(),
                f.bonus(),
                if locked {
                    format!("<small class='missing'>Needs {} provinces</small>", f.provinces())
                } else if *f == gov.form {
                    "<small class='current'>In force</small>".into()
                } else {
                    String::new()
                }
            )
            .unwrap()
        }
        write!(s,"</div><div class='slot-link'>{} ↓ {} slots</div><h3>2 · Fill your slots</h3><p class='tip'>Select a card to fill its matching slot. Wildcards accept any field. Tap a filled slot to free it.</p><div class='slots'>",form.title(),form.slots().iter().sum::<usize>()).unwrap();
        for (kind, card) in layout(form, &cards) {
            match card {
                Some(c) => write!(
                    s,
                    "<button class='slot {}' data-action='card:{}' title='Remove'>{}<b>{}</b><small>{}</small></button>",
                    slot_class(kind),
                    CARDS.iter().position(|&x| x == c).unwrap(),
                    icon(kind.icon()),
                    c.title(),
                    c.effect()
                ),
                None => write!(
                    s,
                    "<div class='slot {} vacant'>{}<b>{} slot</b><small>Choose a card below</small></div>",
                    slot_class(kind),
                    icon(kind.icon()),
                    kind.title()
                ),
            }
            .unwrap()
        }
        s += "</div>";
        for kind in &SLOTS[..3] {
            write!(s, "<h3>{} cards</h3><div class='cards'>", kind.title()).unwrap();
            for (k, c) in CARDS.iter().enumerate().filter(|(_, c)| c.slot() == *kind) {
                let on = cards.contains(c);
                let room = on || fits(form, &[cards.as_slice(), &[*c]].concat());
                write!(
                    s,
                    "<button class='card {}' data-action='card:{k}' aria-pressed='{on}' {}><b>{}</b><small>{}</small>{}</button>",
                    slot_class(*kind),
                    if room { "" } else { "disabled" },
                    c.title(),
                    c.effect(),
                    if gov.cards.contains(c) {
                        "<em>In force</em>"
                    } else {
                        ""
                    }
                )
                .unwrap()
            }
            s += "</div>";
        }
        s += "<h3>3 · Review regional effects</h3><section class='reform-impact'>";
        let a = g.mods(r);
        let b = Game::modifiers(form, &cards);
        let mut changed = false;
        for (label, before, after, unit, lower) in [
            ("Tax revenue", a.tax, b.tax, "%", false),
            ("Garrison cost", a.upkeep, b.upkeep, "%", true),
            ("Influence per day", a.influence, b.influence, "", false),
            ("Defense", a.defense, b.defense, "%", false),
            ("Attack", a.attack, b.attack, "%", false),
            ("March time", a.march, b.march, "%", true),
            (
                "Happiness target",
                a.happiness as i64,
                b.happiness as i64,
                "",
                false,
            ),
            (
                "Mission support",
                a.support as i64,
                b.support as i64,
                "",
                false,
            ),
            ("Pact income", a.dividend, b.dividend, "", false),
            (
                "Computer negotiations",
                a.goodwill as i64,
                b.goodwill as i64,
                "",
                false,
            ),
            ("Extra loans", a.loans as i64, b.loans as i64, "", false),
            ("Job funding discount", a.invest, b.invest, "", false),
            ("Freight discount", a.freight, b.freight, "", false),
            (
                "Duty discount",
                50 * a.duty_half as i64,
                50 * b.duty_half as i64,
                "%",
                false,
            ),
            (
                "Interest discount",
                50 * a.interest_half as i64,
                50 * b.interest_half as i64,
                "%",
                false,
            ),
        ] {
            if before != after {
                changed = true;
                let tone = if (after < before) == lower {
                    "positive"
                } else {
                    "negative"
                };
                write!(s,"<div class='line'><span>{label}</span><b class='{tone}'>{before:+}{unit} → {after:+}{unit}</b></div>").unwrap();
            }
        }
        if !changed {
            s += "<small>No change to current bonuses.</small>";
        }
        for c in gov.cards.iter().filter(|c| !cards.contains(c)) {
            write!(
                s,
                "<p class='tradeoff'>Removed · {} · {}</p>",
                c.title(),
                c.effect()
            )
            .unwrap();
        }
        s += "</section>";
        write!(s, "<div id='reform'>{}</div>", self.reform_verdict()).unwrap();
        s
    }
    fn reform_verdict(&self) -> String {
        let (form, cards) = self.draft_government();
        let mut s = String::new();
        let check = self.g.reform_check(form, &cards);
        match &check {
            Ok(cost) => write!(
                s,
                "<p class='tip'>Costs <b>{cost} influence</b> · a new form costs 60 and each new card 10. A new form waits {} days before the next.</p>",
                crate::politics::FORM_DAYS
            )
            .unwrap(),
            Err(why) if self.reform.is_some() => {
                write!(s, "<p class='missing'>{why}</p>").unwrap()
            }
            Err(_) => s += "<p class='tip'>Pick a form and cards to draft a reform</p>",
        }
        write!(
            s,
            "<div class='duo'>{}<button type='button' class='primary' data-action='reform' {}>{}<span>Enact reform</span></button></div>",
            button("reform-reset", "close", "Reset", "secondary"),
            if check.is_err() { "disabled" } else { "" },
            icon("crown")
        )
        .unwrap();
        s
    }
    /// Change the drafted form or toggle a card.
    pub fn draft_reform(&mut self, cmd: &str, id: usize) {
        let (mut form, mut cards) = self.draft_government();
        match cmd {
            "regime" => {
                let Some(&f) = FORMS.get(id) else { return };
                form = f;
                // Keep the cards that still fit, in order.
                let mut kept = vec![];
                for c in cards {
                    if fits(form, &[kept.as_slice(), &[c]].concat()) {
                        kept.push(c)
                    }
                }
                cards = kept
            }
            "card" => {
                let Some(&c) = CARDS.get(id) else { return };
                if let Some(k) = cards.iter().position(|&x| x == c) {
                    cards.remove(k);
                } else if fits(form, &[cards.as_slice(), &[c]].concat()) {
                    cards.push(c)
                } else {
                    return notice("No free slot for that card");
                }
            }
            "reform" => {
                self.negotiating = true;
                return send(Command::Reform(form, cards));
            }
            _ => {
                self.reform = None;
                return self.dialog_view();
            }
        }
        self.reform = Some((form, cards));
        self.dialog_view()
    }
    /// Daily accounts, loans, army pay and tribute.
    pub fn ledger_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let l = g.ledger(r);
        let routes = g.route_net(r);
        let net = l.total() + routes;
        let gold = g.regions[r].gold;
        let loans = g.treasury.loans[r];
        let limit = g.loan_limit(r);
        let left = limit.saturating_sub(loans);
        let balance = gold + l.total();
        let short = (-balance).max(0);
        let needed = (short + LOAN - 1) / LOAN;
        let income = l.income() + routes.max(0);
        let expenses = l.expenses() - routes.min(0);
        let mut s = format!(
            "<section class='cashflow'><div><small>Gold now</small><b>{}</b></div><div><small>Next change</small><b class='{}'>{net:+}</b></div><div><small>Projected gold</small><b>{}</b></div></section><p class='budget-note'>Midnight in {} · Forecast before new loans, including scheduled contracts.</p>",
            number(gold),
            if net < 0 { "negative" } else { "positive" },
            number(gold + net),
            duration(1440 - g.now % 1440)
        );
        if needed > left as i64 {
            write!(s,"<p class='budget-alert critical'><b>Bankruptcy risk</b> You are short {short} gold before contracts. Available credit covers {}. Bankruptcy clears debts but costs every province 10 happiness and 5 wealth.</p>",left as i64*LOAN).unwrap();
        } else if needed > 0 {
            write!(s,"<p class='budget-alert warn'><b>Emergency borrowing</b> A shortfall of {short} gold before contracts triggers {needed} automatic loan(s) of {LOAN} gold. Reduce upkeep or raise taxes below.</p>").unwrap();
        } else if net < 0 {
            write!(s,"<p class='budget-alert warn'><b>Projected deficit · {} gold</b> Your reserves cover the regular bills. Contracts settle afterward and can fail if either side lacks funds.</p>",-net).unwrap();
        } else {
            s += "<p class='budget-alert'><b>Bills covered</b> No emergency borrowing expected at the current rates.</p>";
        }
        write!(s,"<div class='columns budget-columns'><section><h3>Income <b class='positive'>+{income}</b></h3>").unwrap();
        s += &line("Taxes", l.taxes);
        s += &line("Trade pacts", l.pacts);
        s += &line("Tribute received", l.tribute_in);
        s += &line("Contracts by midnight", routes.max(0));
        write!(
            s,
            "</section><section><h3>Expenses <b class='negative'>−{expenses}</b></h3>"
        )
        .unwrap();
        s += &line("Garrison upkeep", -l.upkeep);
        s += &line("Tribute paid", -l.tribute_out);
        s += &line("Loan interest", -l.interest);
        s += &line("Contracts by midnight", routes.min(0));
        s += "</section></div>";
        write!(s,"<div class='line'><span>Trade already settled</span><b>Today {:+} · Yesterday {:+}</b></div>",g.trade.today[r],g.trade.yesterday[r]).unwrap();
        s += "<details class='finance' open><summary>Debt and army spending</summary>";
        let rate = g.interest(r) / (g.treasury.loans[r] as i64).max(1);
        let rate = if g.treasury.loans[r] == 0 {
            if g.mods(r).interest_half {
                INTEREST / 2
            } else {
                INTEREST
            }
        } else {
            rate
        };
        write!(
            s,
            "<h3>Loans · {loans} / {limit}</h3><p class='tip'>Each loan brings {LOAN} gold and costs {rate} gold a day until repaid.</p><div class='duo'>{}{}</div>",
            if g.treasury.loans[r] < g.loan_limit(r) {
                button("borrow", "bank", "Borrow", "secondary")
            } else {
                "<button class='secondary' disabled>No more credit</button>".into()
            },
            if g.treasury.loans[r] > 0 && gold >= LOAN {
                button("repay", "coins", "Repay a loan", "secondary")
            } else {
                format!("<button class='secondary' disabled>{}</button>",if loans==0{"No debt"}else{"Need 500 gold"})
            }
        )
        .unwrap();
        let pay = self.pay.unwrap_or(g.treasury.maintenance[r]);
        write!(
            s,
            "<h3>Army pay</h3><label class='slider'><span>Maintenance <output id='paylabel'>{pay}%</output></span><input type='range' min='{MIN_MAINTENANCE}' max='100' step='5' value='{pay}' data-live='pay' data-change='maintenance' aria-label='Army maintenance'></label><div id='payview'>{}</div>",
            self.pay_preview(pay)
        )
        .unwrap();
        s += "</details>";
        let tributes: Vec<_> = g
            .treasury
            .tributes
            .iter()
            .filter(|t| t.from == r || t.to == r)
            .collect();
        if !tributes.is_empty() {
            s += "<h3>Tribute</h3>";
            for t in tributes {
                let incoming = t.to == r;
                let other = if incoming { t.from } else { t.to };
                write!(
                    s,
                    "<div class='line'><span>{} {} · {} left</span><b class='{}'>{:+}</b></div>",
                    if incoming { "From" } else { "To" },
                    REGIONS[other],
                    duration(t.until - g.now + 1),
                    if incoming { "positive" } else { "negative" },
                    if incoming { t.gold } else { -t.gold }
                )
                .unwrap()
            }
        }
        let m = g.mods(r);
        let effects: Vec<String> = [
            (m.tax != 0).then(|| format!("Taxes {:+}%", m.tax)),
            (m.upkeep != 0).then(|| format!("Upkeep {:+}%", m.upkeep)),
            m.interest_half.then(|| "Half interest".into()),
            (m.loans != 0).then(|| format!("{:+} loans", m.loans)),
            (m.dividend != 0).then(|| format!("Pacts {:+} gold", m.dividend)),
            m.duty_half.then(|| "Half duties".into()),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !effects.is_empty() {
            write!(
                s,
                "<button class='policy' data-action='open:government'><div><b>Policies in force</b><small>{}</small></div>{}</button>",
                effects.join(" · "),
                icon("right")
            )
            .unwrap()
        }
        s += &button("open:routes", "map", "Manage routes", "secondary");
        s += &self.shortages();
        s += "<details class='finance'><summary>Province income and tax rates</summary><p class='tip'>Select a province to change its tax rate. Totals exclude regional contracts and loans.</p>";
        let mut ids: Vec<usize> = (0..g.provinces.len()).filter(|&i| g.owns(i)).collect();
        ids.sort_by_key(|&i| -g.province_income(i));
        for i in ids {
            write!(
                s,
                "<button class='row' data-action='go:{i}'>{}<div><b>{}</b><small>{} tax · {} upkeep · {}% rate</small></div><strong>{:+}</strong>{}</button>",
                icon("bank"),
                self.w.places[i].name,
                g.province_taxes(i),
                g.province_upkeep(i),
                g.provinces[i].taxes,
                g.province_income(i),
                icon("right")
            )
            .unwrap()
        }
        s += "</details>";
        s
    }
    /// Upkeep and fighting strength at another army pay.
    pub fn pay_preview(&self, pay: u32) -> String {
        let g = &self.g;
        let r = g.region;
        let upkeep: i64 = g
            .provinces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.owner == r)
            .map(|(i, _)| g.upkeep_at(i, pay))
            .sum();
        format!(
            "<div class='line'><span>Garrison upkeep</span><b>−{upkeep} gold a day</b></div><div class='line'><span>Attack and defense</span><b class='{}'>{}%</b></div>",
            if pay < 100 { "negative" } else { "positive" },
            50 + pay / 2
        )
    }
}
