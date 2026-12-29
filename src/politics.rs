//! Forms of government and policy cards, after Civilization VI. Every region runs one form
//! with a fixed number of slots per kind of card. The cards change the same formulas the
//! host and the client use for taxes, upkeep, combat, marches, trade and diplomacy, so a
//! forecast always matches the outcome.
use crate::{
    game::Game,
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};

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
            Self::Economic => t!("politics.economic"),
            Self::Military => t!("politics.military"),
            Self::Diplomatic => t!("politics.diplomatic"),
            Self::Wildcard => t!("politics.wildcard"),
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
            Self::Council => t!("politics.regional_council"),
            Self::Republic => t!("politics.merchant_republic"),
            Self::Federation => t!("politics.federation"),
            Self::Junta => t!("politics.military_junta"),
            Self::Technocracy => t!("politics.technocracy"),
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
            Self::Council => t!("politics.one_slot_per_field"),
            Self::Republic => t!("politics.5_tax_revenue"),
            Self::Federation => t!("politics.2_influence_day"),
            Self::Junta => t!("politics.5_defense"),
            Self::Technocracy => t!("politics.five_slots"),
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
            TaxReform => t!("politics.tax_reform"),
            FreePorts => t!("politics.free_ports"),
            PublicWorks => t!("politics.public_works"),
            CentralBank => t!("politics.central_bank"),
            Welfare => t!("politics.welfare_state"),
            Conscription => t!("politics.conscription"),
            Fortress => t!("politics.fortress_doctrine"),
            Blitz => t!("politics.rapid_deployment"),
            Shock => t!("politics.shock_troops"),
            Exchange => t!("politics.cultural_exchange"),
            Envoys => t!("politics.envoy_corps"),
            TradeLeague => t!("politics.trade_league"),
            GoodNeighbors => t!("politics.foreign_service"),
        }
    }
    pub fn icon(self) -> &'static str {
        use Card::*;
        match self {
            TaxReform => "tax",
            FreePorts => "anchor",
            PublicWorks => "jobs",
            CentralBank => "bank",
            Welfare => "happy",
            Conscription => "people",
            Fortress => "shield",
            Blitz => "fast",
            Shock => "swords",
            Exchange => "book",
            Envoys => "mail",
            TradeLeague => "deal",
            GoodNeighbors => "globe",
        }
    }
    pub fn effect(self) -> &'static str {
        use Card::*;
        match self {
            TaxReform => t!("politics.10_tax_revenue"),
            FreePorts => t!("politics.half_duty_1_freight"),
            PublicWorks => t!("politics.fund_local_jobs_150"),
            CentralBank => t!("politics.5_tax_revenue_1"),
            Welfare => t!("politics.5_happiness_target_5"),
            Conscription => t!("politics.50_garrison_upkeep"),
            Fortress => t!("politics.10_defense"),
            Blitz => t!("politics.15_march_time"),
            Shock => t!("politics.10_attack"),
            Exchange => t!("politics.3_influence_day"),
            Envoys => t!("politics.5_reputation_per_mission"),
            TradeLeague => t!("politics.6_gold_day_per"),
            GoodNeighbors => t!("politics.15_ai_governments"),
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
    /// Every talent point spent, by the id of its talent, in the order of spending.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub talents: Vec<String>,
    /// When the talents were last taken back. Points count from there.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub reset: i64,
}
fn is_zero(v: &i64) -> bool {
    *v == 0
}
pub fn governments() -> Vec<Government> {
    vec![Government::default(); 20]
}

/// Everything the form, its cards and the talents change, in percent or flat points. The names
/// are also those of the effects in `data/politics.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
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
    pub happiness: u32,
    pub support: u32,
    pub dividend: i64,
    pub goodwill: i16,
    /// Influence that the people produce.
    pub people: i64,
    /// Foreign propaganda that nobody hears at home.
    pub shield: i64,
    /// Time of construction, training and conquests.
    pub build: i64,
    pub train: i64,
    pub siege: i64,
    /// Risk of the own spies abroad and of foreign spies at home.
    pub cover: u32,
    pub watch: u32,
}
impl Modifiers {
    pub fn add(&mut self, m: &Modifiers) {
        self.tax += m.tax;
        self.upkeep += m.upkeep;
        self.influence += m.influence;
        self.attack += m.attack;
        self.defense += m.defense;
        self.march += m.march;
        self.duty_half |= m.duty_half;
        self.freight += m.freight;
        self.invest += m.invest;
        self.happiness += m.happiness;
        self.support += m.support;
        self.dividend += m.dividend;
        self.goodwill += m.goodwill;
        self.people += m.people;
        self.shield += m.shield;
        self.build += m.build;
        self.train += m.train;
        self.siege += m.siege;
        self.cover += m.cover;
        self.watch += m.watch
    }
    /// Whether the numbers of a file stay in a range that no formula turns around.
    pub(crate) fn sensible(&self) -> bool {
        let shares = [
            self.tax,
            self.attack,
            self.defense,
            self.people,
            self.influence,
            self.freight,
            self.invest,
            self.dividend,
            self.shield,
        ];
        let less = [self.upkeep, self.march, self.build, self.train, self.siege];
        shares.iter().all(|v| (0..=100).contains(v))
            && less.iter().all(|v| (-20..=0).contains(v))
            && [self.happiness, self.support, self.cover, self.watch]
                .iter()
                .all(|v| *v <= 100)
            && (0..=100).contains(&self.goodwill)
    }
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
        self.mods_with(r, g.form, &g.cards)
    }
    /// The same with another form and other cards. The talents stay.
    pub fn mods_with(&self, r: usize, form: Form, cards: &[Card]) -> Modifiers {
        let mut m = Self::modifiers(form, cards);
        m.add(&self.talents(r));
        m
    }
    /// What the form and its cards change, without the talents.
    pub fn policies(&self, r: usize) -> Modifiers {
        let g = &self.governments[r];
        Self::modifiers(g.form, &g.cards)
    }
    /// What the talents of a government change.
    pub fn talents(&self, r: usize) -> Modifiers {
        crate::talents::gifts(&self.governments[r].talents)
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
                    m.tax += 5;
                    m.influence += 1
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
        let form_cost = if form != g.form {
            crate::catalog::item("reform").power
        } else {
            0
        };
        form_cost + changed * crate::catalog::item("policy_card").power
    }
    pub fn reform_check(&self, form: Form, cards: &[Card]) -> Result<i64, String> {
        let r = self.region;
        let g = &self.governments[r];
        if !fits(form, cards) {
            return Err(t!("politics.those_cards_do_not").into());
        }
        let owned = self.provinces.iter().filter(|p| p.owner == r).count();
        if owned < form.provinces() {
            return Err(t!("politics.needs_provinces", form.provinces()));
        }
        if form != g.form && g.since > 0 && self.now < g.since + FORM_DAYS * 1440 {
            return Err(t!(
                "politics.new_form_allowed_h",
                (g.since + FORM_DAYS * 1440 - self.now + 59) / 60
            ));
        }
        if form == g.form && cards == g.cards.as_slice() {
            return Err(t!("politics.nothing_changed").into());
        }
        let cost = self.reform_cost(r, form, cards);
        if self.regions[r].power < cost {
            return Err(t!("politics.needs_influence", cost));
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
            t!(
                "politics.adopted",
                REGIONS[r],
                t!("word.lower", form.title())
            )
        } else {
            t!("politics.changed_its_policies", REGIONS[r])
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
        let (mut land, mut people) = (0, 0);
        for p in self.provinces.iter().filter(|p| p.owner == r) {
            land += 1;
            people += p.population as i64;
        }
        if land == 0 {
            return 0;
        }
        let troops = self.garrisons(r);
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
            || self.governments.iter().any(|g| {
                !fits(g.form, &g.cards) || g.since < 0 || g.reset < 0 || g.reset > self.now
            })
        {
            return Err("Invalid government".into());
        }
        Ok(())
    }
}
