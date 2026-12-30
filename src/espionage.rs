//! Spies, what they watch and their missions. A government trains spies and sends them into
//! foreign provinces. A spy that stays there watches one side of the province, its `Focus`, and
//! tells its government what it sees for as long as it is there. The government picks another
//! side whenever it likes. Once a day luck decides whether the spy is caught, and some sides are
//! riskier than others. A mission is different: it ends in one moment, and the spy either comes
//! home with the result or is caught. Nobody else knows about any of this, and only a caught spy
//! names the government behind it. Research improves both sides, the cover of a government's own
//! spies and the watch it keeps on foreign ones. The effects of a mission last a day.
use crate::{
    catalog::item,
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
pub const SPIES: u32 = 6;
/// The price and the way of a spy that stays in a province.
pub const POST: &str = "spy_recon";
/// Between the lowest and the highest daily risk of a spy that stays, in percent. Even the best
/// counter-espionage needs a week on average.
pub const DAILY: [u32; 2] = [1, 15];
/// Points of watch or cover that change the daily risk by one percent.
pub const DAILY_POINTS: u32 = 10;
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
/// What a spy watches in the province where it stays, from the safest to the riskiest.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Focus {
    /// Where the mood of the people is heading, and why.
    Happiness,
    /// Buildings, works under way and traps, and the research of the government.
    Region,
    /// Policies, talents and influence of the government, and whom the people here prefer.
    Politics,
    /// What the whole region makes, uses, earns and spends in a day.
    Economy,
    /// Every soldier in the province, and what it trains.
    Troops,
}
pub const FOCUSES: [Focus; 5] = [
    Focus::Happiness,
    Focus::Region,
    Focus::Politics,
    Focus::Economy,
    Focus::Troops,
];
impl Focus {
    pub fn title(self) -> &'static str {
        match self {
            Self::Happiness => t!("word.happiness"),
            Self::Region => t!("word.region"),
            Self::Politics => t!("hud.political"),
            Self::Economy => t!("word.economy"),
            Self::Troops => t!("word.troops"),
        }
    }
    /// The risk of being caught in a day, in percent, before research on either side.
    pub fn risk(self) -> u32 {
        match self {
            Self::Happiness => 1,
            Self::Region => 2,
            Self::Politics => 3,
            Self::Economy => 4,
            Self::Troops => 6,
        }
    }
}
/// A spy that stays in a province.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Agent {
    pub region: usize,
    pub target: usize,
    pub focus: Focus,
    /// The riskiest side it has watched since luck last decided. A quick look counts all day.
    pub peak: Focus,
    /// When it gets there. Before that it sees nothing.
    pub since: i64,
    /// When luck decides next. For a spy on its way this is its arrival.
    pub check: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Operation {
    /// This and `Recon` are only in campaigns from before spies stayed in a province.
    Secrets,
    Recon,
    Sabotage,
    /// Rumors against the government of the province.
    Influence,
    /// The province changes sides without a war.
    Revolt,
}
/// From the safest to the most daring, as the screen lists them.
pub const OPERATIONS: [Operation; 3] =
    [Operation::Influence, Operation::Sabotage, Operation::Revolt];
impl Operation {
    pub fn id(self) -> &'static str {
        match self {
            Self::Secrets | Self::Recon => POST,
            Self::Sabotage => "spy_sabotage",
            Self::Influence => "spy_influence",
            Self::Revolt => "spy_revolt",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Secrets | Self::Recon => t!("council.send_spy"),
            Self::Sabotage => t!("espionage.sabotage_infrastructure"),
            Self::Influence => t!("espionage.support_propaganda"),
            Self::Revolt => t!("espionage.start_revolt"),
        }
    }
    /// The risk of being caught, in percent, before research on either side.
    pub fn risk(self) -> u32 {
        match self {
            Self::Secrets | Self::Recon => 0,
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
    /// The spy of a government that stays in a province, or is on its way there.
    pub fn agent(&self, r: usize, i: usize) -> Option<&Agent> {
        let mut agents = self.network.agents.iter();
        agents.find(|a| a.region == r && a.target == i)
    }
    /// Whether a spy of `r` watches this side of a province now.
    pub fn watches(&self, r: usize, i: usize, focus: Focus) -> bool {
        self.agent(r, i)
            .is_some_and(|a| a.focus == focus && a.since <= self.now)
    }
    /// Whether `r` knows why the people of a province feel as they do.
    pub fn knows_mood(&self, r: usize, i: usize) -> bool {
        let owner = self.provinces[i].owner;
        r == owner || self.friends(r, owner) || self.watches(r, i, Focus::Happiness)
    }
    /// Whether a spy of `r` in any province of `b` reads the research of its government.
    pub fn knows_research(&self, r: usize, b: usize) -> bool {
        (self.network.agents.iter()).any(|a| {
            self.provinces[a.target].owner == b && self.watches(r, a.target, Focus::Region)
        })
    }
    /// Spies of a government that wait at home. The others stay abroad or are on a mission.
    pub fn free_spies(&self, r: usize) -> u32 {
        let missions = self.network.spies.iter();
        let missions = missions.filter(|a| a.region == r && a.report.is_none());
        let posted = self.network.agents.iter().filter(|a| a.region == r);
        let away = missions.count() + posted.count();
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
    /// The watch on foreign spies in one province. Whatever makes a province safer from them
    /// belongs here.
    pub fn watch_at(&self, i: usize) -> u32 {
        let seat = if self.is_capital(i) { CAPITAL_RISK } else { 0 };
        self.watch(self.provinces[i].owner) + self.guard(i) + seat
    }
    /// Points that the spies of a government take off their risk.
    pub fn cover(&self, r: usize) -> u32 {
        self.network.regions[r].gained(|t| t.cover) + self.mods(r).cover
    }
    /// How likely a spy of `r` is caught on a mission in a province, in percent.
    pub fn spy_risk(&self, r: usize, i: usize, op: Operation) -> u32 {
        let risk = op.risk() + self.watch_at(i);
        risk.saturating_sub(self.cover(r)).clamp(RISKS[0], RISKS[1])
    }
    /// How likely a spy of `r` that stays in a province is caught in a day, in percent.
    pub fn daily_risk(&self, r: usize, i: usize, focus: Focus) -> u32 {
        let risk = focus.risk() + self.watch_at(i) / DAILY_POINTS;
        risk.saturating_sub(self.cover(r) / DAILY_POINTS)
            .clamp(DAILY[0], DAILY[1])
    }
    /// Give the campaign its own luck. Without it, as in `Game::new`, nobody is ever caught.
    pub fn settle_cipher(&mut self, seed: u64) {
        if self.network.cipher == 0 {
            self.network.cipher = scramble(seed) | 1
        }
    }
    /// The same for every way to reach the minute, and never known to a player in advance.
    fn unlucky(&self, parts: [usize; 4], risk: u32) -> bool {
        let luck = parts
            .iter()
            .fold(self.network.cipher, |h, &v| scramble(h ^ v as u64));
        self.network.cipher != 0 && luck % 100 < u64::from(risk)
    }
    fn caught(&self, m: &Assignment) -> bool {
        let parts = [m.region, m.target, m.op as usize, m.end as usize];
        self.unlucky(parts, self.spy_risk(m.region, m.target, m.op))
    }
    fn exposed(&self, a: &Agent) -> bool {
        // The numbers after those of the missions.
        let parts = [a.region, a.target, 8 + a.peak as usize, a.check as usize];
        self.unlucky(parts, self.daily_risk(a.region, a.target, a.peak))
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
    /// Whether spies of the commanding region may go to a province at all.
    fn abroad(&self, i: usize) -> Result<(), String> {
        let p = self
            .provinces
            .get(i)
            .ok_or(t!("espionage.unknown_target"))?;
        let r = self.region;
        if !self.active_region(r) || p.owner == r || self.partners(r, p.owner) {
            return Err(t!("espionage.choose_foreign_province_outside").into());
        }
        Ok(())
    }
    pub fn post_check(&self, i: usize) -> Result<(), String> {
        self.abroad(i)?;
        if self.agent(self.region, i).is_some() {
            return Err(t!("espionage.already_there").into());
        }
        if self.free_spies(self.region) == 0 {
            return Err(t!("espionage.no_spy_free").into());
        }
        self.purse_check(item(POST).cost())
    }
    /// Send a spy to stay in a province.
    pub(crate) fn post_spy(&mut self, w: &World, i: usize, focus: Focus) -> Result<(), String> {
        self.post_check(i)?;
        let p = item(POST);
        self.pay(p.cost())?;
        let r = self.region;
        let since = self.now + p.minutes;
        self.network.agents.push(Agent {
            region: r,
            target: i,
            focus,
            peak: focus,
            since,
            check: since,
        });
        let msg = t!("espionage.spy_sent", w.places[i].city());
        self.whisper(
            "search",
            format!("{msg} · {}", focus.title()),
            Some(i),
            &[r],
        );
        Ok(())
    }
    /// Let the spy in a province watch another side of it. It costs nothing and works at once.
    pub(crate) fn refocus(&mut self, i: usize, focus: Focus) -> Result<(), String> {
        let (r, now) = (self.region, self.now);
        let mut agents = self.network.agents.iter_mut();
        let a = agents
            .find(|a| a.region == r && a.target == i)
            .ok_or(t!("espionage.nobody_there"))?;
        a.focus = focus;
        a.peak = if a.since <= now {
            a.peak.max(focus)
        } else {
            focus
        };
        Ok(())
    }
    /// Call the spy in a province home.
    pub(crate) fn recall_spy(&mut self, i: usize) -> Result<(), String> {
        let r = self.region;
        self.agent(r, i).ok_or(t!("espionage.nobody_there"))?;
        self.network
            .agents
            .retain(|a| a.region != r || a.target != i);
        Ok(())
    }
    /// Campaigns from before spies stayed in a province had missions that watched it for a day.
    /// Those spies stay now, as long as their government has enough of them.
    pub(crate) fn settle_scouts(&mut self) {
        let spies = std::mem::take(&mut self.network.spies);
        let (rest, mut scouts): (Vec<_>, Vec<_>) =
            spies.into_iter().partition(|m| OPERATIONS.contains(&m.op));
        self.network.spies = rest;
        // Whoever is on the way goes first, because that spy is busy already.
        scouts.sort_by_key(|m| m.report.is_some());
        // Their old reports are out of date, and so are the words for them.
        let words = ["steal_secrets", "scout_troops"];
        self.log
            .retain(|e| !words.iter().any(|k| e.message.contains(k)));
        for m in scouts {
            if m.region >= 20
                || self.free_spies(m.region) == 0
                || self.agent(m.region, m.target).is_some()
            {
                continue;
            }
            let focus = if m.op == Operation::Recon {
                Focus::Troops
            } else {
                Focus::Region
            };
            let (since, check) = match m.report {
                Some(_) => (self.now, self.now + WINDOW),
                None => (m.end, m.end),
            };
            self.network.agents.push(Agent {
                region: m.region,
                target: m.target,
                focus,
                peak: focus,
                since,
                check,
            })
        }
    }
    pub fn spy_check(&self, i: usize, op: Operation) -> Result<(), String> {
        self.abroad(i)?;
        let r = self.region;
        if !OPERATIONS.contains(&op) {
            return Err(t!("espionage.unknown_target").into());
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
        self.finish_agents(w);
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
                // `settle_scouts` has turned these into spies that stay.
                Operation::Secrets | Operation::Recon => continue,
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
    /// The spies that stay: whoever arrives, whoever has to go home and whoever is caught today.
    fn finish_agents(&mut self, w: &World) {
        for mut a in std::mem::take(&mut self.network.agents) {
            let (r, i) = (a.region, a.target);
            let b = self.provinces[i].owner;
            let name = w.places[i].city();
            if r == b || !self.active_region(r) || self.partners(r, b) {
                let msg = t!("espionage.spy_recalled_from_after", name);
                self.whisper("search", msg, Some(i), &[r]);
                continue;
            }
            if a.check <= self.now {
                if a.check == a.since {
                    let msg = t!("espionage.spy_in_place", name);
                    let msg = format!("{msg} · {}", a.focus.title());
                    self.whisper("search", msg, Some(i), &[r])
                } else if self.exposed(&a) {
                    self.unmask(w, r, b, i);
                    continue;
                }
                a.check += WINDOW;
                a.peak = a.focus
            }
            self.network.agents.push(a)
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
}
