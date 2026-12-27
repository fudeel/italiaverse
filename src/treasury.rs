//! Daily tax income, pact dividends, garrison upkeep and agreed tribute.
use crate::game::{Game, MAX_FUNDS, Scale};
use serde::{Deserialize, Serialize};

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
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Treasury {
    #[serde(default)]
    pub tributes: Vec<Tribute>,
}

/// One region's daily accounts. Every number is in gold per day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Budget {
    pub taxes: i64,
    pub upkeep: i64,
    pub pacts: i64,
    pub tribute_in: i64,
    pub tribute_out: i64,
}
impl Budget {
    pub fn income(&self) -> i64 {
        self.taxes + self.pacts + self.tribute_in
    }
    pub fn expenses(&self) -> i64 {
        self.upkeep + self.tribute_out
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
        let full = revenue * self.rules.revenue_pct as i64 / 100 * (100 + m.tax) / 100;
        full * self.vigor(p.owner, self.closing()) / 100
    }
    /// Garrison upkeep of a province with its owner's policies.
    pub fn province_upkeep(&self, i: usize) -> i64 {
        let p = &self.provinces[i];
        let m = self.mods(p.owner);
        let base = match self.scale {
            Scale::Units => {
                (p.troops + self.road_troops(i)) as i64 * crate::catalog::item("upkeep").gold
            }
            Scale::Legacy => p.troops as i64 / 500,
        };
        base * (100 + m.upkeep) / 100 * self.appetite(p.owner) / 100
    }
    pub fn province_income(&self, i: usize) -> i64 {
        self.province_taxes(i) - self.province_upkeep(i)
    }
    pub fn budget(&self, r: usize) -> Budget {
        let mut l = Budget {
            pacts: self.pact_income(r),
            ..Default::default()
        };
        for (i, p) in self.provinces.iter().enumerate() {
            if p.owner == r {
                l.taxes += self.province_taxes(i);
                l.upkeep += self.province_upkeep(i);
            }
        }
        if self.scale == Scale::Units {
            let away: i64 = self
                .network
                .nodes
                .values()
                .filter(|n| n.occupier == Some(r))
                .map(|n| n.army)
                .chain(
                    self.network
                        .guests
                        .iter()
                        .filter(|g| g.region == r)
                        .map(|g| g.army),
                )
                .map(|army| i64::from(crate::camp::count(army)))
                .sum();
            let gold = away * crate::catalog::item("upkeep").gold;
            l.upkeep += gold * (100 + self.mods(r).upkeep) / 100 * self.appetite(r) / 100;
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
    /// Influence a region gains at the next midnight.
    pub fn influence_income(&self, r: usize) -> i64 {
        self.influence_with(r, self.mods(r).influence)
    }
    /// The same with another bonus from the policies.
    pub fn influence_with(&self, r: usize, bonus: i64) -> i64 {
        (self.rules.influence_daily + bonus) * self.vigor(r, self.closing()) / 100
    }
    /// The midnight budget of every region, then the end of lapsed tributes.
    pub(crate) fn settle_treasury(&mut self) {
        for r in 0..20 {
            let gold = self.regions[r].gold + self.income(r);
            let limit = self.trade.gold_limit(r);
            let influence = self.influence_income(r);
            let region = &mut self.regions[r];
            region.gold = gold.clamp(0, limit);
            region.power = (region.power + influence).clamp(0, MAX_FUNDS)
        }
        let now = self.now;
        self.treasury.tributes.retain(|t| t.until > now);
    }
    pub(crate) fn check_treasury(&self) -> Result<(), String> {
        let t = &self.treasury;
        if t.tributes.iter().any(|x| {
            x.from >= 20
                || x.to >= 20
                || x.from == x.to
                || !(1..=MAX_TRIBUTE).contains(&x.gold)
                || x.until < 0
        }) {
            return Err("Invalid treasury".into());
        }
        Ok(())
    }
}
