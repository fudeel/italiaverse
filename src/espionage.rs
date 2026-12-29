//! Spies and their missions. A government trains a few spies and sends them into foreign
//! provinces, one mission each. A mission ends in one moment: the spy either comes home with the
//! result or is caught. Until then nobody else knows about it, and only a caught spy names the
//! government behind it. Research improves both sides, the cover of a government's own spies and
//! the watch it keeps on foreign ones. Reports and effects last a day.
use crate::{
    camp::Army,
    catalog::{TREE, item},
    game::{Game, Mission},
    geo::{REGIONS, World},
    neutrality::Loss,
    weather::scramble,
};
use serde::{Deserialize, Serialize};
pub const WINDOW: i64 = 1440;
/// Points that rumors add to every propaganda mission for as long as they last.
pub const SUPPORT: u32 = 10;
/// Spies of a government at once, before its research adds more.
pub const SPIES: u32 = 3;
/// Reputation from which the people of a province follow a call to revolt.
pub const REVOLT: u32 = 50;
/// Points that a capital adds to the risk of being caught.
pub const CAPITAL_RISK: u32 = 10;
/// No mission is ever safe, and none is hopeless.
pub const RISKS: [u32; 2] = [5, 95];
/// What a computer government thinks less of whoever sent a spy.
const OUTRAGE: i16 = -25;

/// Every government starts with these, also in campaigns from before spies were trained.
pub fn first_spies() -> u32 {
    2
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Operation {
    Secrets,
    Recon,
    Sabotage,
    /// Rumors against the government of the province.
    Influence,
    /// The province changes sides without a war.
    Revolt,
}
/// From the safest to the most daring, as the screen lists them.
pub const OPERATIONS: [Operation; 5] = [
    Operation::Recon,
    Operation::Secrets,
    Operation::Influence,
    Operation::Sabotage,
    Operation::Revolt,
];
impl Operation {
    pub fn id(self) -> &'static str {
        match self {
            Self::Secrets => "spy_secrets",
            Self::Recon => "spy_recon",
            Self::Sabotage => "spy_sabotage",
            Self::Influence => "spy_influence",
            Self::Revolt => "spy_revolt",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Secrets => t!("espionage.steal_secrets"),
            Self::Recon => t!("espionage.scout_troops"),
            Self::Sabotage => t!("espionage.sabotage_infrastructure"),
            Self::Influence => t!("espionage.support_propaganda"),
            Self::Revolt => t!("espionage.start_revolt"),
        }
    }
    /// The risk of being caught, in percent, before research on either side.
    pub fn risk(self) -> u32 {
        match self {
            Self::Recon => 10,
            Self::Secrets => 15,
            Self::Influence => 20,
            Self::Sabotage => 30,
            Self::Revolt => 40,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Assignment {
    pub region: usize,
    pub target: usize,
    pub owner: usize,
    pub op: Operation,
    pub end: i64,
    pub report: Option<String>,
}
impl Game {
    pub fn intel(&self, region: usize, province: usize, op: Operation) -> bool {
        self.network.spies.iter().any(|a| {
            a.region == region
                && a.target == province
                && a.op == op
                && a.report.is_some()
                && a.end > self.now
        })
    }
    /// Spies of a government that wait at home. The others are still on a mission.
    pub fn free_spies(&self, r: usize) -> u32 {
        let away = self.network.spies.iter();
        let away = away.filter(|a| a.region == r && a.report.is_none()).count();
        self.network.regions[r].spies.saturating_sub(away as u32)
    }
    pub fn spy_limit(&self, r: usize) -> u32 {
        SPIES + self.network.regions[r].gained(|t| t.spies)
    }
    /// Points that the counter-espionage of a government adds to the risk of foreign spies.
    pub fn watch(&self, r: usize) -> u32 {
        let d = &self.network.regions[r];
        d.masked_watch
            .unwrap_or_else(|| d.gained(|t| t.watch) + self.mods(r).watch)
    }
    /// How likely a spy of `r` is caught in a province, in percent.
    pub fn spy_risk(&self, r: usize, i: usize, op: Operation) -> u32 {
        let mut risk = op.risk() + self.watch(self.provinces[i].owner) + self.guard(i);
        if self.is_capital(i) {
            risk += CAPITAL_RISK
        }
        let cover = self.network.regions[r].gained(|t| t.cover) + self.mods(r).cover;
        risk.saturating_sub(cover).clamp(RISKS[0], RISKS[1])
    }
    /// Give the campaign its own luck. Without it, as in `Game::new`, nobody is ever caught.
    pub fn settle_cipher(&mut self, seed: u64) {
        if self.network.cipher == 0 {
            self.network.cipher = scramble(seed) | 1
        }
    }
    /// The same for every way to reach the minute, and never known to a player in advance.
    fn caught(&self, m: &Assignment) -> bool {
        let parts = [m.region, m.target, m.op as usize, m.end as usize];
        let luck = parts
            .iter()
            .fold(self.network.cipher, |h, &v| scramble(h ^ v as u64));
        self.network.cipher != 0 && luck % 100 < u64::from(self.spy_risk(m.region, m.target, m.op))
    }
    pub fn recruit_check(&self) -> Result<(), String> {
        let r = self.region;
        let d = &self.network.regions[r];
        let limit = self.spy_limit(r);
        if !self.active_region(r) {
            return Err(t!("treaty.you_hold_no_province").into());
        }
        if d.spies + d.recruits.len() as u32 >= limit {
            return Err(t!("espionage.no_room", limit));
        }
        self.purse_check(item("spy").cost())
    }
    pub(crate) fn train_spy(&mut self) -> Result<(), String> {
        self.recruit_check()?;
        let p = item("spy");
        self.pay(p.cost())?;
        let ready = self.now + p.minutes;
        self.network.regions[self.region].recruits.push(ready);
        Ok(())
    }
    fn purse_check(&self, (gold, power): (i64, i64)) -> Result<(), String> {
        let purse = &self.regions[self.region];
        if purse.gold < gold || purse.power < power {
            return Err(t!("espionage.insufficient_funds_or_influence").into());
        }
        Ok(())
    }
    pub fn spy_check(&self, i: usize, op: Operation) -> Result<(), String> {
        let p = self
            .provinces
            .get(i)
            .ok_or(t!("espionage.unknown_target"))?;
        let r = self.region;
        if !self.active_region(r) || p.owner == r || self.partners(r, p.owner) {
            return Err(t!("espionage.choose_foreign_province_outside").into());
        }
        self.network.regions[r].check(op.id())?;
        if self
            .network
            .spies
            .iter()
            .any(|a| a.region == r && a.target == i && (a.report.is_none() || a.op == op))
        {
            return Err(t!("espionage.assignment_already_active").into());
        }
        if op == Operation::Sabotage && self.camps[i].disrupted_until > self.now {
            return Err(t!("espionage.repairs_progress").into());
        }
        if op == Operation::Revolt {
            if self.is_capital(i) {
                return Err(t!("espionage.capital_stays").into());
            }
            if self.reputation(i, r) < REVOLT {
                return Err(t!("espionage.needs_reputation", REVOLT));
            }
        }
        if self.free_spies(r) == 0 {
            return Err(t!("espionage.no_spy_free").into());
        }
        self.purse_check(item(op.id()).cost())
    }
    pub fn send_spy(&mut self, w: &World, i: usize, op: Operation) -> Result<(), String> {
        self.spy_check(i, op)?;
        let p = item(op.id());
        self.pay(p.cost())?;
        let r = self.region;
        self.network.spies.push(Assignment {
            region: r,
            target: i,
            owner: self.provinces[i].owner,
            op,
            end: self.now + p.minutes,
            report: None,
        });
        self.whisper(
            "search",
            format!(
                "{} · {}",
                t!("espionage.spy_sent", w.places[i].city()),
                op.title()
            ),
            Some(i),
            &[r],
        );
        Ok(())
    }
    pub(crate) fn finish_spies(&mut self, w: &World) {
        for c in &mut self.camps {
            if c.disrupted_until <= self.now {
                c.disrupted_until = 0;
            }
        }
        for r in 0..REGIONS.len() {
            let d = &mut self.network.regions[r];
            let training = d.recruits.len();
            d.recruits.retain(|&end| end > self.now);
            let ready = training - d.recruits.len();
            d.spies += ready as u32;
            for _ in 0..ready {
                self.whisper("search", t!("espionage.spy_ready").into(), None, &[r])
            }
        }
        // Provinces change hands after the reports, which are about their old government.
        let mut won = vec![];
        for mut m in std::mem::take(&mut self.network.spies) {
            if m.end > self.now {
                self.network.spies.push(m);
                continue;
            }
            if m.report.is_some() {
                continue;
            }
            let (r, i, b) = (m.region, m.target, m.owner);
            let name = w.places[i].city();
            if self.provinces[i].owner != b || !self.active_region(r) || self.partners(r, b) {
                self.whisper(
                    "search",
                    t!("espionage.spy_recalled_from_after", name),
                    Some(i),
                    &[r],
                );
                continue;
            }
            if self.caught(&m) {
                self.unmask(w, r, b, i);
                continue;
            }
            let report = match m.op {
                Operation::Secrets => self.secrets(b, i),
                Operation::Recon => self.muster(i),
                Operation::Sabotage => {
                    self.close_sites(w, i, self.now + WINDOW);
                    self.whisper("alert", t!("espionage.sabotage", name), Some(i), &[b]);
                    t!("espionage.local_production_fortifications_disabled").into()
                }
                Operation::Influence => {
                    // As much as open propaganda, and nobody blames the government behind it.
                    let gain = self.mission_gain(i, r, Mission::Propaganda);
                    let p = &mut self.provinces[i];
                    p.influence[r] = (p.influence[r] + gain).min(100);
                    if self.reputation(i, r) >= self.rules.threshold {
                        won.push((i, r, m.op))
                    }
                    t!("espionage.propaganda_arriving_here_gains", SUPPORT, gain)
                }
                Operation::Revolt if self.is_capital(i) || self.reputation(i, r) < REVOLT => {
                    t!("espionage.nobody_followed").into()
                }
                Operation::Revolt => {
                    won.push((i, r, m.op));
                    t!("espionage.they_rise").into()
                }
            };
            self.whisper(
                "search",
                format!("{name} · {} · {report}", m.op.title()),
                Some(i),
                &[r],
            );
            m.report = Some(report);
            m.end = self.now + WINDOW;
            self.network.spies.push(m);
        }
        for (i, r, op) in won {
            let owner = self.provinces[i].owner;
            // Two governments can win the same province in one minute. The first one has it.
            if self.network.spies.iter().any(|m| m.target == i) {
                self.welcome(i, r);
                let city = w.places[i].city();
                let msg = if op == Operation::Revolt {
                    t!("espionage.changed_sides", city, REGIONS[r])
                } else {
                    t!("game.joined_peacefully", city, REGIONS[r])
                };
                self.record_to("flag", msg, Some(i), &[r, owner]);
            }
        }
    }
    /// A spy of `r` was caught in the province `i` of `b`. This is the one place where a
    /// government is named for spying, so whatever else follows from that belongs here.
    pub(crate) fn unmask(&mut self, w: &World, r: usize, b: usize, i: usize) {
        let d = &mut self.network.regions[r];
        d.spies = d.spies.saturating_sub(1);
        self.whisper(
            "alert",
            t!("espionage.caught", w.places[i].city(), REGIONS[r]),
            Some(i),
            &[r, b],
        );
        self.adjust_opinion(b, r, OUTRAGE);
        self.review_ties();
        self.lose_neutrality(r, Loss::Spy);
        let limit = self.spy_limit(b);
        let d = &mut self.network.regions[b];
        if d.gained(|t| t.turns.into()) > 0 && d.spies + (d.recruits.len() as u32) < limit {
            d.spies += 1;
            self.whisper("search", t!("espionage.turned").into(), Some(i), &[b])
        }
    }
    /// The research, the reserves and the traps of a government.
    fn secrets(&self, b: usize, i: usize) -> String {
        let d = &self.network.regions[b];
        let tech = TREE
            .iter()
            .filter(|t| d.completed.contains(&t.id))
            .map(|t| crate::catalog::known(&t.name))
            .collect::<Vec<_>>()
            .join(", ");
        let traps = self
            .network
            .nodes
            .iter()
            .filter(|(_, n)| n.province == i && n.trap)
            .map(|(a, _)| format!("#{a}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{} · {} · {} · {} · {} · {}",
            t!("espionage.research_lv", d.level()),
            if tech.is_empty() {
                t!("espionage.no_projects_completed")
            } else {
                &tech
            },
            t!("espionage.tokens", d.tokens),
            t!("espionage.oil", d.reserve[3]),
            t!("espionage.iron", d.reserve[4]),
            t!(
                "espionage.traps",
                if traps.is_empty() {
                    t!("espionage.no_traps")
                } else {
                    &traps
                }
            )
        )
    }
    /// The troops of a province, in the city and beside its roads.
    fn muster(&self, i: usize) -> String {
        let units = self
            .network
            .nodes
            .iter()
            .filter(|(_, n)| n.province == i && n.army != Army::default())
            .map(|(a, n)| format!("#{a} · {}", crate::camp::inventory(n.army)))
            .collect::<Vec<_>>()
            .join(" / ");
        t!(
            "espionage.city_roads",
            crate::camp::inventory(self.camps[i].army),
            if units.is_empty() {
                t!("espionage.no_troops_stationed")
            } else {
                &units
            }
        )
    }
}
