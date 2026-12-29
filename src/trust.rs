//! The trust of the people in their own government, and the guard that keeps foreign spies out of
//! a province. Both belong to one province and to the government that holds it. Trust lets fewer
//! people listen to other governments and brings more influence. It fades day by day.
use crate::{
    catalog::item,
    game::{Game, Province},
    geo::World,
};
use serde::{Deserialize, Serialize};

pub const FULL: u32 = 100;
/// Points that people forget every midnight.
pub const FADES: u32 = 3;
/// Points of trust that cost every other government one point of reputation.
pub const PER_POINT: u32 = 4;
/// Points of a public meeting, before policies and talents add theirs.
const MEETING: u32 = 10;
/// How often a government can invest in the guard of a province.
pub const GUARDS: u32 = 3;
/// Points that each time adds to the risk of foreign spies.
pub const GUARD_RISK: u32 = 10;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Care {
    /// Meet the people. Once a day.
    Meeting,
    /// Send aid from the treasury. Those who have least are the most grateful. Once a day.
    Aid,
    /// Invest in counter-espionage. It stays until the province changes hands.
    Guard,
}
impl Care {
    pub fn id(self) -> &'static str {
        match self {
            Self::Meeting => "meeting",
            Self::Aid => "home_aid",
            Self::Guard => "guard",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Meeting => t!("trust.meeting"),
            Self::Aid => t!("trust.aid"),
            Self::Guard => t!("trust.guard"),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Meeting => "horn",
            Self::Aid => "heart",
            Self::Guard => "eye",
        }
    }
}

impl Province {
    /// Points of reputation that every other government loses here.
    pub fn loyalty(&self) -> u32 {
        self.trust / PER_POINT
    }
    pub(crate) fn forget(&mut self) {
        self.trust = self.trust.saturating_sub(FADES)
    }
    /// A new government starts without trust and without guard.
    pub(crate) fn estrange(&mut self) {
        self.trust = 0;
        self.guard = 0;
        self.cared = [None; 2];
        self.border = Default::default()
    }
}
impl Game {
    /// Points that the guard of a province adds to the risk of foreign spies.
    pub fn guard(&self, i: usize) -> u32 {
        self.provinces[i].guard * GUARD_RISK
    }
    /// Gold and influence. Every investment in the same guard costs more than the last.
    pub fn care_cost(&self, i: usize, care: Care) -> (i64, i64) {
        let (gold, power) = item(care.id()).cost();
        let times = match care {
            Care::Guard => i64::from(self.provinces[i].guard) + 1,
            _ => 1,
        };
        (gold * times, power * times)
    }
    /// Points of trust, or of risk for foreign spies.
    pub fn care_gain(&self, i: usize, care: Care) -> u32 {
        let p = &self.provinces[i];
        match care {
            Care::Meeting => MEETING + self.mods(p.owner).support,
            Care::Aid => 8 + (100 - p.jobs.min(100)) / 5 + (100 - p.wealth.min(100)) / 5,
            Care::Guard => GUARD_RISK,
        }
    }
    pub fn care_check(&self, i: usize, care: Care) -> Result<(), String> {
        if !self.owns(i) {
            return Err(t!("game.select_province_you_control").into());
        }
        let p = &self.provinces[i];
        match care {
            Care::Guard if p.guard >= GUARDS => return Err(t!("trust.guard_full").into()),
            Care::Guard => (),
            _ if p.trust >= FULL => return Err(t!("trust.full").into()),
            _ if p.cared[care as usize] == Some(self.now / 1440) => {
                return Err(t!("trust.tomorrow").into());
            }
            _ => (),
        }
        let (gold, power) = self.care_cost(i, care);
        let purse = &self.regions[self.region];
        if purse.gold < gold {
            return Err(t!("game.not_enough_gold").into());
        }
        if purse.power < power {
            return Err(t!("game.not_enough_influence").into());
        }
        Ok(())
    }
    pub(crate) fn care(&mut self, w: &World, i: usize, care: Care) -> Result<(), String> {
        self.care_check(i, care)?;
        let gain = self.care_gain(i, care);
        self.pay(self.care_cost(i, care))?;
        let day = self.now / 1440;
        let city = w.places[i].city();
        let p = &mut self.provinces[i];
        let msg = if care == Care::Guard {
            p.guard += 1;
            t!("trust.guarded", city, p.guard * GUARD_RISK)
        } else {
            p.trust = (p.trust + gain).min(FULL);
            p.cared[care as usize] = Some(day);
            t!("trust.gained", care.title(), city, p.trust)
        };
        self.note(care.icon(), msg, Some(i));
        Ok(())
    }
    pub(crate) fn check_homes(&self) -> Result<(), String> {
        let wrong = |p: &Province| {
            p.trust > FULL
                || p.guard > GUARDS
                || p.cared.iter().flatten().any(|&day| day < 0)
                || !p.border.valid(p.owner)
        };
        if self.provinces.iter().any(wrong) {
            return Err("Invalid trust, guard or border".into());
        }
        Ok(())
    }
}
