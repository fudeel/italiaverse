//! The daily budget, after the Europa Universalis ledger. Every midnight a region collects
//! taxes, pays garrison upkeep and loan interest, receives pact dividends and settles
//! tribute. A deficit takes loans automatically. With no loans left the region goes
//! bankrupt: its debt is written off at the cost of happiness, wealth and reputation.
use crate::{
    game::{Game, MAX_FUNDS, Scale},
    geo::REGIONS,
};
use serde::{Deserialize, Serialize};

pub const LOAN: i64 = 500;
/// Gold of interest per loan each midnight.
pub const INTEREST: i64 = 10;
pub const BASE_LOANS: u32 = 3;
/// Army maintenance ranges from half pay to full pay.
pub const MIN_MAINTENANCE: u32 = 50;
/// Days a tribute agreed in a deal is paid.
pub const TRIBUTE_DAYS: i64 = 10;
pub const MAX_TRIBUTE: i64 = 500;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Tribute {
    pub from: usize,
    pub to: usize,
    pub gold: i64,
    /// The last midnight it is paid.
    pub until: i64,
}
fn full_pay() -> [u32; 20] {
    [100; 20]
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Treasury {
    #[serde(default)]
    pub loans: [u32; 20],
    /// Garrison upkeep paid, in percent. Lower pay weakens attack and defense.
    #[serde(default = "full_pay")]
    pub maintenance: [u32; 20],
    #[serde(default)]
    pub tributes: Vec<Tribute>,
}
impl Default for Treasury {
    fn default() -> Self {
        Self {
            loans: [0; 20],
            maintenance: full_pay(),
            tributes: vec![],
        }
    }
}

/// One region's daily accounts. Every number is in gold per day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ledger {
    pub taxes: i64,
    pub upkeep: i64,
    pub pacts: i64,
    pub tribute_in: i64,
    pub tribute_out: i64,
    pub interest: i64,
}
impl Ledger {
    pub fn income(&self) -> i64 {
        self.taxes + self.pacts + self.tribute_in
    }
    pub fn expenses(&self) -> i64 {
        self.upkeep + self.tribute_out + self.interest
    }
    pub fn total(&self) -> i64 {
        self.income() - self.expenses()
    }
}

impl Game {
    /// Tax revenue of a province with its owner's policies.
    pub fn province_taxes(&self, i: usize) -> i64 {
        self.taxes_at(i, self.provinces[i].taxes)
    }
    /// Tax revenue of a province at another tax rate, for the tax slider.
    pub fn taxes_at(&self, i: usize, rate: u32) -> i64 {
        let p = &self.provinces[i];
        let m = self.mods(p.owner);
        let revenue = crate::game::Province {
            taxes: rate,
            ..p.clone()
        }
        .revenue(self.scale);
        revenue * self.rules.revenue_pct as i64 / 100 * (100 + m.tax) / 100
    }
    /// Garrison upkeep of a province with its owner's policies and army maintenance.
    pub fn province_upkeep(&self, i: usize) -> i64 {
        self.upkeep_at(i, self.treasury.maintenance[self.provinces[i].owner])
    }
    pub fn upkeep_at(&self, i: usize, pay: u32) -> i64 {
        let p = &self.provinces[i];
        let m = self.mods(p.owner);
        let base = match self.scale {
            Scale::Units => p.troops as i64 * 2,
            Scale::Legacy => p.troops as i64 / 500,
        };
        base * (100 + m.upkeep) / 100 * pay as i64 / 100
    }
    pub fn province_income(&self, i: usize) -> i64 {
        self.province_taxes(i) - self.province_upkeep(i)
    }
    pub fn interest(&self, r: usize) -> i64 {
        let rate = if self.mods(r).interest_half {
            INTEREST / 2
        } else {
            INTEREST
        };
        self.treasury.loans[r] as i64 * rate
    }
    pub fn ledger(&self, r: usize) -> Ledger {
        let mut l = Ledger {
            pacts: self.pact_income(r),
            interest: self.interest(r),
            ..Default::default()
        };
        for (i, p) in self.provinces.iter().enumerate() {
            if p.owner == r {
                l.taxes += self.province_taxes(i);
                l.upkeep += self.province_upkeep(i);
            }
        }
        for t in &self.treasury.tributes {
            if t.to == r {
                l.tribute_in += t.gold
            }
            if t.from == r {
                l.tribute_out += t.gold
            }
        }
        l
    }
    pub fn loan_limit(&self, r: usize) -> u32 {
        let land = self.provinces.iter().filter(|p| p.owner == r).count() as u32;
        BASE_LOANS + land / 2 + self.mods(r).loans
    }
    /// Combat strength in percent at the current army pay: 75% at half pay.
    pub fn morale(&self, r: usize) -> u64 {
        50 + self.treasury.maintenance[r] as u64 / 2
    }
    pub(crate) fn borrow(&mut self) -> Result<(), String> {
        let r = self.region;
        if self.treasury.loans[r] >= self.loan_limit(r) {
            return Err("No more credit. Repay a loan first".into());
        }
        if self.regions[r].gold + LOAN > self.trade.gold_limit(r) {
            return Err("Your treasury is full".into());
        }
        self.treasury.loans[r] += 1;
        self.regions[r].gold += LOAN;
        self.note("bank", format!("{} borrowed {LOAN} gold", REGIONS[r]), None);
        Ok(())
    }
    pub(crate) fn repay(&mut self) -> Result<(), String> {
        let r = self.region;
        if self.treasury.loans[r] == 0 {
            return Err("No loans to repay".into());
        }
        self.pay((LOAN, 0))?;
        self.treasury.loans[r] -= 1;
        self.note("bank", format!("{} repaid a loan", REGIONS[r]), None);
        Ok(())
    }
    pub(crate) fn set_maintenance(&mut self, pct: u32) -> Result<(), String> {
        if !(MIN_MAINTENANCE..=100).contains(&pct) {
            return Err(format!("Army pay must be {MIN_MAINTENANCE}–100%"));
        }
        let r = self.region;
        self.treasury.maintenance[r] = pct;
        self.note(
            "shield",
            format!("Army pay set to {pct}% in {}", REGIONS[r]),
            None,
        );
        Ok(())
    }
    /// Debt is written off. Every province suffers and the world trusts the region less.
    fn bankruptcy(&mut self, r: usize) {
        self.treasury.loans[r] = 0;
        self.treasury.tributes.retain(|t| t.from != r);
        for p in self.provinces.iter_mut().filter(|p| p.owner == r) {
            p.happiness = p.happiness.saturating_sub(10);
            p.wealth = p.wealth.saturating_sub(5);
        }
        self.diplomacy.shift_trust(r, -20);
        self.record_to(
            "alert",
            format!("{} declared bankruptcy", REGIONS[r]),
            None,
            &[r],
        );
    }
    /// The midnight budget of every region, then the end of lapsed tributes.
    pub(crate) fn settle_treasury(&mut self) {
        for r in 0..20 {
            let mut gold = self.regions[r].gold + self.income(r);
            if gold < 0 && self.active_region(r) {
                let limit = self.loan_limit(r);
                let mut taken = 0;
                while gold < 0 && self.treasury.loans[r] < limit {
                    self.treasury.loans[r] += 1;
                    gold += LOAN;
                    taken += 1;
                }
                if taken > 0 {
                    self.whisper(
                        "bank",
                        format!(
                            "Deficit covered by {} · {} loans now",
                            crate::passage::plural(taken, "emergency loan"),
                            self.treasury.loans[r]
                        ),
                        None,
                        &[r],
                    );
                }
                if gold < 0 {
                    self.bankruptcy(r);
                    gold = 0;
                }
            }
            let limit = self.trade.gold_limit(r);
            let influence = self.rules.influence_daily + self.mods(r).influence;
            let region = &mut self.regions[r];
            region.gold = gold.clamp(0, limit);
            region.power = (region.power + influence).clamp(0, MAX_FUNDS)
        }
        let now = self.now;
        self.treasury.tributes.retain(|t| t.until > now);
    }
    pub(crate) fn check_treasury(&self) -> Result<(), String> {
        let t = &self.treasury;
        if t.loans.iter().any(|&n| n > 1000)
            || t.maintenance
                .iter()
                .any(|v| !(MIN_MAINTENANCE..=100).contains(v))
            || t.tributes.iter().any(|x| {
                x.from >= 20
                    || x.to >= 20
                    || x.from == x.to
                    || !(1..=MAX_TRIBUTE).contains(&x.gold)
                    || x.until < 0
            })
        {
            return Err("Invalid treasury".into());
        }
        Ok(())
    }
}
