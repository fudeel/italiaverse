//! What the people of a province think of each government, from 0 to 100. Local hardship and the
//! campaign points a government has earned there add up to it. A good name opens doors: the
//! garrison fights with less heart, the occupation takes less time, and at the top the province
//! joins without a war. A bad name does the opposite.
use crate::{
    catalog::CONQUEST,
    game::{Game, Mission},
    geo::{REGIONS, World},
};

/// Reputation an attacker loses in a province with every battle or occupation.
pub const WAR_COST: u32 = 15;

/// A percentage that moves in a straight line from `low` at 0 over 100 at the neutral
/// reputation to `high` at 100.
fn slope(reputation: u32, low: i64, high: i64) -> i64 {
    let neutral = CONQUEST.neutral_reputation;
    let v = i64::from(reputation.min(100));
    if v < neutral {
        100 + (low - 100) * (neutral - v) / neutral
    } else {
        100 + (high - 100) * (v - neutral) / (100 - neutral)
    }
}
/// Time a conquest takes at a reputation, in percent.
pub fn siege_pct(reputation: u32) -> i64 {
    slope(reputation, CONQUEST.hated_pct, CONQUEST.loved_pct)
}
/// Strength the defenders find against a government with a reputation, in percent.
pub fn resistance_pct(reputation: u32) -> i64 {
    let d = CONQUEST.reputation_defense_pct;
    slope(reputation, 100 + d, 100 - d)
}

impl Game {
    /// What a province thinks of a government. Its own government always counts as 100.
    pub fn reputation(&self, i: usize, r: usize) -> u32 {
        let p = &self.provinces[i];
        if p.owner == r {
            100
        } else {
            p.support(r).min(100)
        }
    }
    /// Time a government needs for every stage of a conquest, in percent: the happiness of the
    /// province, the reputation of the attacker and twice as long for a capital.
    pub fn conquest_pct(&self, i: usize, r: usize) -> i64 {
        let pct = crate::catalog::conquest_pct(self.provinces[i].happiness)
            * siege_pct(self.reputation(i, r))
            / 100
            * (100 + self.mods(r).siege)
            / 100;
        let pct = if self.is_capital(i) {
            pct * CONQUEST.capital_pct / 100
        } else {
            pct
        };
        pct.clamp(1, 1000)
    }
    /// Share of a propaganda campaign that gets through to a province, in percent. A capital
    /// halves it. The rest of its region follows the mood of the capital. Talents can keep more
    /// of it out.
    pub fn propaganda_pct(&self, i: usize) -> u32 {
        let owner = self.provinces[i].owner;
        let seat = self.capital(owner);
        let heard = if seat == i {
            crate::capital::PROPAGANDA_PCT
        } else {
            100 - self.provinces[seat].happiness.min(100) / 4
        };
        heard * (100 - self.mods(owner).shield.clamp(0, 100) as u32) / 100
    }
    /// Take over a province whose people chose a government.
    pub(crate) fn welcome(&mut self, i: usize, r: usize) {
        self.change_owner(i, r);
        let p = &mut self.provinces[i];
        p.happiness = (p.happiness + 12).min(100);
    }
    /// Hardship can carry a campaign over the top at midnight. The government with the most
    /// campaign points goes first. Nobody joins a government that never campaigned there.
    pub(crate) fn defections(&mut self, w: &World) {
        for i in 0..self.provinces.len() {
            let owner = self.provinces[i].owner;
            let p = &self.provinces[i];
            let choice = (0..REGIONS.len())
                .filter(|&r| r != owner && p.influence[r] > 0 && self.active_region(r))
                .filter(|&r| p.support(r) >= self.rules.threshold)
                .max_by_key(|&r| (p.influence[r], std::cmp::Reverse(r)));
            if let Some(r) = choice {
                self.welcome(i, r);
                let msg = t!("game.joined_peacefully", w.places[i].city(), REGIONS[r]);
                self.record_to("flag", msg, Some(i), &[r, owner]);
            }
        }
    }
    /// What a mission adds to the reputation of its sender in a province.
    pub fn mission_gain(&self, id: usize, player: usize, k: Mission) -> u32 {
        let p = &self.provinces[id];
        if k.armed() {
            return 0;
        }
        let bonus = self.diplomacy.opinion[p.owner][player] / 10;
        let spy = if k == Mission::Propaganda
            && self.intel(player, id, crate::espionage::Operation::Influence)
        {
            crate::espionage::SUPPORT
        } else {
            0
        };
        let gain = (k.gain(p) as i16 + bonus).max(1) as u32;
        let heard = if k == Mission::Propaganda {
            (gain * self.propaganda_pct(id) / 100).max(1)
        } else {
            gain
        };
        heard + self.mods(player).support + spy
    }
}
