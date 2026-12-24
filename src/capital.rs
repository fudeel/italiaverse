//! The capital of a government is the province its player chose. A campaign starts with the
//! historic regional capital, and nothing else sets that town apart. A capital is happier,
//! takes twice as long to conquer and is hard to reach with propaganda.
use crate::{
    game::Game,
    geo::{CAPITALS, REGIONS, World},
};
use serde::{Deserialize, Serialize};

/// Points a capital adds to the happiness target of its province.
pub const HAPPINESS: u32 = 20;
/// Share of foreign propaganda that gets through to a capital, in percent.
pub const PROPAGANDA_PCT: u32 = 50;
/// Days before a government may move its capital again.
pub const MOVE_DAYS: i64 = 3;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Seat {
    pub province: usize,
    /// When the player last moved the capital. Zero for the first one.
    #[serde(default)]
    pub since: i64,
}
/// The historic capitals every government starts with.
pub fn historic(w: &World) -> Vec<Seat> {
    CAPITALS
        .iter()
        .map(|code| Seat {
            province: w.id(code),
            since: 0,
        })
        .collect()
}

impl Game {
    /// The province a government rules from. When it is lost, the largest town takes over.
    pub fn capital(&self, r: usize) -> usize {
        let seat = self.capitals.get(r).map_or(0, |s| s.province);
        if self.provinces.get(seat).is_some_and(|p| p.owner == r) {
            return seat;
        }
        (0..self.provinces.len())
            .filter(|&i| self.provinces[i].owner == r)
            .max_by_key(|&i| (self.provinces[i].population, std::cmp::Reverse(i)))
            .unwrap_or(seat)
    }
    /// Whether a province is the capital of the government that holds it.
    pub fn is_capital(&self, i: usize) -> bool {
        self.capital(self.provinces[i].owner) == i
    }
    /// Points on top of what jobs, wealth and taxes give a province: the policies of its
    /// government and the pride of a capital.
    pub fn morale_bonus(&self, i: usize) -> u32 {
        self.mods(self.provinces[i].owner).happiness
            + if self.is_capital(i) { HAPPINESS } else { 0 }
    }
    pub fn capital_check(&self, i: usize) -> Result<(), String> {
        let r = self.region;
        if !self.owns(i) {
            return Err("Select a province you control".into());
        }
        let old = self.capital(r);
        if old == i {
            return Err("Already your capital".into());
        }
        let since = self.capitals[r].since;
        if since > 0 && self.now < since + MOVE_DAYS * 1440 {
            return Err(format!(
                "Can move again in {}h",
                (since + MOVE_DAYS * 1440 - self.now + 59) / 60
            ));
        }
        if self.sieges.iter().any(|s| [i, old].contains(&s.province)) {
            return Err("Not while the old or the new capital is under attack".into());
        }
        Ok(())
    }
    pub(crate) fn move_capital(&mut self, w: &World, i: usize) -> Result<(), String> {
        self.capital_check(i)?;
        let r = self.region;
        self.capitals[r] = Seat {
            province: i,
            since: self.now.max(1),
        };
        let msg = format!(
            "{} is the new capital of {}",
            w.places[i].city(),
            REGIONS[r]
        );
        self.record("crown", msg, Some(i));
        Ok(())
    }
    /// A government that lost its capital rules from its largest town and may choose at once.
    pub(crate) fn relocate(&mut self, r: usize) {
        if let Some(seat) = self.capitals.get(r)
            && self.provinces[seat.province].owner != r
        {
            self.capitals[r] = Seat {
                province: self.capital(r),
                since: 0,
            }
        }
    }
    /// Older campaigns start with the historic capitals, or the largest town of whoever lost it.
    pub(crate) fn migrate_capitals(&mut self, w: &World) -> Result<(), String> {
        if self.capitals.is_empty() {
            self.capitals = historic(w);
        }
        if self.capitals.len() != REGIONS.len()
            || self
                .capitals
                .iter()
                .any(|s| s.province >= self.provinces.len() || s.since < 0)
        {
            return Err("Invalid capital".into());
        }
        for r in 0..REGIONS.len() {
            self.relocate(r)
        }
        Ok(())
    }
}
