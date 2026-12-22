//! Forms of government and policy cards, after Civilization VI. Every region runs one form
//! with a fixed number of slots per kind of card. The cards change the same formulas the
//! host and the client use for taxes, upkeep, combat, marches, trade and diplomacy, so a
//! forecast always matches the outcome.
use crate::{
    game::Game,
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};

/// Influence to change the form of government, and to swap one card.
pub const FORM_COST: i64 = 60;
pub const CARD_COST: i64 = 10;
/// Days before a region may change its form of government again.
pub const FORM_DAYS: i64 = 3;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Form {
    #[default]
    Council,
    Republic,
    Federation,
    Junta,
    Technocracy,
}
pub const FORMS: [Form; 5] = [
    Form::Council,
    Form::Republic,
    Form::Federation,
    Form::Junta,
    Form::Technocracy,
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Slot {
    Economic,
    Military,
    Diplomatic,
    Wildcard,
}
pub const SLOTS: [Slot; 4] = [
    Slot::Economic,
    Slot::Military,
    Slot::Diplomatic,
    Slot::Wildcard,
];
impl Slot {
    pub fn title(self) -> &'static str {
        match self {
            Self::Economic => "Economic",
            Self::Military => "Military",
            Self::Diplomatic => "Diplomatic",
            Self::Wildcard => "Wildcard",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Economic => "coins",
            Self::Military => "swords",
            Self::Diplomatic => "branch",
            Self::Wildcard => "star",
        }
    }
}

impl Form {
    pub fn title(self) -> &'static str {
        match self {
            Self::Council => "Regional council",
            Self::Republic => "Merchant republic",
            Self::Federation => "Federation",
            Self::Junta => "Military junta",
            Self::Technocracy => "Technocracy",
        }
    }
    /// Economic, military, diplomatic and wildcard slots.
    pub fn slots(self) -> [usize; 4] {
        match self {
            Self::Council => [1, 1, 1, 0],
            Self::Republic => [2, 0, 1, 1],
            Self::Federation => [1, 1, 2, 0],
            Self::Junta => [1, 2, 0, 1],
            Self::Technocracy => [2, 1, 1, 1],
        }
    }
    pub fn bonus(self) -> &'static str {
        match self {
            Self::Council => "One slot per field · no passive bonus",
            Self::Republic => "+5% tax revenue",
            Self::Federation => "+2 influence a day",
            Self::Junta => "+5% defense",
            Self::Technocracy => "Five slots",
        }
    }
    /// Provinces needed to adopt this form.
    pub fn provinces(self) -> usize {
        match self {
            Self::Technocracy => 8,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Card {
    TaxReform,
    FreePorts,
    PublicWorks,
    CentralBank,
    Welfare,
    Conscription,
    Fortress,
    Blitz,
    Shock,
    Exchange,
    Envoys,
    TradeLeague,
    GoodNeighbors,
}
pub const CARDS: [Card; 13] = [
    Card::TaxReform,
    Card::FreePorts,
    Card::PublicWorks,
    Card::CentralBank,
    Card::Welfare,
    Card::Conscription,
    Card::Fortress,
    Card::Blitz,
    Card::Shock,
    Card::Exchange,
    Card::Envoys,
    Card::TradeLeague,
    Card::GoodNeighbors,
];
impl Card {
    pub fn slot(self) -> Slot {
        use Card::*;
        match self {
            TaxReform | FreePorts | PublicWorks | CentralBank | Welfare => Slot::Economic,
            Conscription | Fortress | Blitz | Shock => Slot::Military,
            Exchange | Envoys | TradeLeague | GoodNeighbors => Slot::Diplomatic,
        }
    }
    pub fn title(self) -> &'static str {
        use Card::*;
        match self {
            TaxReform => "Tax reform",
            FreePorts => "Free ports",
            PublicWorks => "Public works",
            CentralBank => "Central bank",
            Welfare => "Welfare state",
            Conscription => "Conscription",
            Fortress => "Fortress doctrine",
            Blitz => "Rapid deployment",
            Shock => "Shock troops",
            Exchange => "Cultural exchange",
            Envoys => "Envoy corps",
            TradeLeague => "Trade league",
            GoodNeighbors => "Foreign service",
        }
    }
    pub fn effect(self) -> &'static str {
        use Card::*;
        match self {
            TaxReform => "+10% tax revenue",
            FreePorts => "Half duty and −1 freight per lot",
            PublicWorks => "Fund local jobs for 150 gold",
            CentralBank => "Half loan interest · +2 loans",
            Welfare => "+5 happiness target · −5% tax",
            Conscription => "−50% garrison upkeep",
            Fortress => "+10% defense",
            Blitz => "−15% march time",
            Shock => "+10% attack",
            Exchange => "+3 influence a day",
            Envoys => "+5 support per mission",
            TradeLeague => "+6 gold a day per trade pact",
            GoodNeighbors => "+15 with AI governments",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Government {
    pub form: Form,
    pub cards: Vec<Card>,
    /// When the form last changed.
    #[serde(default)]
    pub since: i64,
}
pub fn governments() -> Vec<Government> {
    vec![Government::default(); 20]
}

/// Everything the form and its cards change, in percent or flat points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Modifiers {
    pub tax: i64,
    pub upkeep: i64,
    pub influence: i64,
    pub attack: i64,
    pub defense: i64,
    pub march: i64,
    pub duty_half: bool,
    pub freight: i64,
    pub invest: i64,
    pub loans: u32,
    pub interest_half: bool,
    pub happiness: u32,
    pub support: u32,
    pub dividend: i64,
    pub goodwill: i16,
}

/// Cards must fit the slots of the form: a wildcard slot takes any card.
pub fn fits(form: Form, cards: &[Card]) -> bool {
    let mut free = form.slots();
    for (i, c) in cards.iter().enumerate() {
        if cards[..i].contains(c) {
            return false;
        }
        let k = SLOTS.iter().position(|&s| s == c.slot()).unwrap();
        if free[k] > 0 {
            free[k] -= 1
        } else if free[3] > 0 {
            free[3] -= 1
        } else {
            return false;
        }
    }
    true
}

impl Game {
    pub fn government(&self, r: usize) -> &Government {
        &self.governments[r]
    }
    pub fn mods(&self, r: usize) -> Modifiers {
        let g = &self.governments[r];
        Self::modifiers(g.form, &g.cards)
    }
    pub fn modifiers(form: Form, cards: &[Card]) -> Modifiers {
        let mut m = Modifiers::default();
        match form {
            Form::Republic => m.tax += 5,
            Form::Federation => m.influence += 2,
            Form::Junta => m.defense += 5,
            _ => {}
        }
        for &c in cards {
            use Card::*;
            match c {
                TaxReform => m.tax += 10,
                FreePorts => {
                    m.duty_half = true;
                    m.freight += 1
                }
                PublicWorks => m.invest += 50,
                CentralBank => {
                    m.interest_half = true;
                    m.loans += 2
                }
                Welfare => {
                    m.happiness += 5;
                    m.tax -= 5
                }
                Conscription => m.upkeep -= 50,
                Fortress => m.defense += 10,
                Blitz => m.march -= 15,
                Shock => m.attack += 10,
                Exchange => m.influence += 3,
                Envoys => m.support += 5,
                TradeLeague => m.dividend += 6,
                GoodNeighbors => m.goodwill += 15,
            }
        }
        m
    }
    /// Influence a reform costs: a new form, plus every card that was not in place.
    pub fn reform_cost(&self, r: usize, form: Form, cards: &[Card]) -> i64 {
        let g = &self.governments[r];
        let changed = cards.iter().filter(|c| !g.cards.contains(c)).count() as i64;
        let form_cost = if form != g.form { FORM_COST } else { 0 };
        form_cost + changed * CARD_COST
    }
    pub fn reform_check(&self, form: Form, cards: &[Card]) -> Result<i64, String> {
        let r = self.region;
        let g = &self.governments[r];
        if !fits(form, cards) {
            return Err("Those cards do not fit the slots".into());
        }
        let owned = self.provinces.iter().filter(|p| p.owner == r).count();
        if owned < form.provinces() {
            return Err(format!("Needs {} provinces", form.provinces()));
        }
        if form != g.form && g.since > 0 && self.now < g.since + FORM_DAYS * 1440 {
            return Err(format!(
                "New form allowed in {}h",
                (g.since + FORM_DAYS * 1440 - self.now + 59) / 60
            ));
        }
        if form == g.form && cards == g.cards.as_slice() {
            return Err("Nothing changed".into());
        }
        let cost = self.reform_cost(r, form, cards);
        if self.regions[r].power < cost {
            return Err(format!("Needs {cost} influence"));
        }
        Ok(cost)
    }
    pub(crate) fn reform(&mut self, form: Form, cards: Vec<Card>) -> Result<(), String> {
        let cost = self.reform_check(form, &cards)?;
        let r = self.region;
        self.pay((0, cost))?;
        let g = &mut self.governments[r];
        let new_form = g.form != form;
        if new_form {
            g.since = self.now.max(1);
        }
        g.form = form;
        g.cards = cards;
        let msg = if new_form {
            format!("{} adopted a {}", REGIONS[r], form.title().to_lowercase())
        } else {
            format!("{} changed its policies", REGIONS[r])
        };
        if new_form {
            self.record("crown", msg, None)
        } else {
            self.note("crown", msg, None)
        }
        Ok(())
    }
    /// World ranking score: land, people, treasury and army.
    pub fn score(&self, r: usize) -> i64 {
        let (mut land, mut people, mut troops) = (0, 0, 0);
        for p in self.provinces.iter().filter(|p| p.owner == r) {
            land += 1;
            people += p.population as i64;
            troops += p.troops as i64;
        }
        if land == 0 {
            return 0;
        }
        let contribution = match self.scale {
            crate::game::Scale::Units => people * 5 + troops * 2,
            crate::game::Scale::Legacy => people / 20_000 + troops / 200,
        };
        land * 100 + contribution + self.regions[r].gold / 50
    }
    pub fn ranking(&self) -> Vec<usize> {
        let mut ids: Vec<usize> = (0..20).filter(|&r| self.active_region(r)).collect();
        ids.sort_by_key(|&r| (-self.score(r), r));
        ids
    }
    pub(crate) fn check_politics(&self, w: &World) -> Result<(), String> {
        let _ = w;
        if self.governments.len() != 20
            || self
                .governments
                .iter()
                .any(|g| !fits(g.form, &g.cards) || g.since < 0)
        {
            return Err("Invalid government".into());
        }
        Ok(())
    }
}
