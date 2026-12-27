//! The opening peace. A campaign can begin with some days in which every government builds, arms
//! and spies without a fight. Nobody is forced to keep it, but whoever starts a war meanwhile
//! pays for it until the peace is over: slower and weaker troops, longer conquests, more
//! consumption and less production. The attacked and their allies pay nothing.
use crate::{game::Game, geo::REGIONS, harbor::Phase};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

const DAY: i64 = 1440;
/// Days of peace a campaign begins with unless its administrator chooses others.
pub const PEACE_DAYS: i64 = 3;
pub const MAX_PEACE: i64 = 365;
/// What a government that breaks the peace loses, or needs on top, in percent.
pub const PENALTY: i64 = 60;
/// Troops with 40% of their speed need two and a half times as long.
pub const SLOW_PCT: i64 = 100 * 100 / (100 - PENALTY);
/// Conquests and consumption with 60% on top.
pub const MORE_PCT: i64 = 100 + PENALTY;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Peace {
    /// The minute it ends. Zero is a campaign without one.
    pub until: i64,
    /// Governments that started a war meanwhile, and the minute each one did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub broken: Vec<(usize, i64)>,
}
/// Move the ends of something half done, so that it stays half done and takes `left` minutes.
fn stretch(now: i64, start: &mut i64, end: &mut i64, left: i64) {
    let before = (*end - now).max(1);
    *start = now - (now - *start) * left / before;
    *end = now + left
}

impl Game {
    /// Minutes until the opening peace is over, while it lasts.
    pub fn peace_left(&self) -> Option<i64> {
        (self.now < self.peace.until).then(|| self.peace.until - self.now)
    }
    /// Whether a government that attacks another now breaks the peace. Whoever has uninvited
    /// troops at home may throw them out.
    pub fn breaks_peace(&self, attacker: usize, victim: usize) -> bool {
        self.peace_left().is_some()
            && attacker != victim
            && !self.diplomacy.at_war(attacker, victim)
            && !self.broke_peace(attacker)
            && !self.intrudes(victim, attacker)
    }
    pub fn broke_peace(&self, r: usize) -> bool {
        self.peace.broken.iter().any(|b| b.0 == r)
    }
    /// Whether an attack on these governments breaks the peace.
    pub fn starts_war(&self, attacker: usize, victims: &[usize]) -> bool {
        victims.iter().any(|&b| self.breaks_peace(attacker, b))
    }
    /// The campaign as it is for a government once it attacks others, for forecasts and orders
    /// that already count the penalty.
    pub fn facing(&self, attacker: usize, victims: &[usize]) -> Cow<'_, Game> {
        if self.starts_war(attacker, victims) {
            let mut after = self.clone();
            after.breach(attacker);
            Cow::Owned(after)
        } else {
            Cow::Borrowed(self)
        }
    }
    /// Whether a government pays for breaking the peace at a minute.
    pub fn penalized(&self, r: usize, at: i64) -> bool {
        at < self.peace.until && self.peace.broken.iter().any(|b| b.0 == r && b.1 <= at)
    }
    /// What is left of the strength and the production of a government, in percent.
    pub fn vigor(&self, r: usize, at: i64) -> i64 {
        if self.penalized(r, at) {
            100 - PENALTY
        } else {
            100
        }
    }
    /// The midnight that settles the accounts of this day.
    pub fn closing(&self) -> i64 {
        (self.now + DAY - 1) / DAY * DAY
    }
    /// What a government uses at the end of the day, in percent.
    pub fn appetite(&self, r: usize) -> i64 {
        if self.penalized(r, self.closing()) {
            MORE_PCT
        } else {
            100
        }
    }
    /// Hundredths of the minutes of full work that a region has done until a moment. The
    /// difference between two moments is the same in any steps.
    pub(crate) fn toil(&self, r: usize, at: i64) -> i64 {
        let from = self.peace.broken.iter().find(|b| b.0 == r);
        let lost = from.map_or(0, |b| (at.min(self.peace.until) - b.1).max(0));
        at * 100 - lost * PENALTY
    }
    /// Minutes that something takes from a moment on, if the penalty makes it last `pct` percent
    /// of its usual time. What the end of the peace interrupts goes on at the usual pace.
    pub(crate) fn delayed(&self, r: usize, at: i64, minutes: i64, pct: i64) -> i64 {
        if !self.penalized(r, at) {
            return minutes;
        }
        let left = self.peace.until - at;
        (minutes * pct / 100).min(minutes + left - left * 100 / pct)
    }
    /// A government breaks the peace. Its troops under way lose their pace at once.
    pub(crate) fn breach(&mut self, r: usize) {
        if self.peace_left().is_none() || self.broke_peace(r) {
            return;
        }
        let now = self.now;
        self.peace.broken.push((r, now));
        for k in 0..self.orders.len() {
            let o = &self.orders[k];
            if o.region == r && o.kind.armed() && o.end > now {
                let left = self.delayed(r, now, o.end - now, SLOW_PCT);
                let o = &mut self.orders[k];
                stretch(now, &mut o.start, &mut o.end, left)
            }
        }
        self.orders.sort_by_key(|o| o.end);
        for k in 0..self.sieges.len() {
            let s = &self.sieges[k];
            if s.region == r && s.until > now {
                let left = self.delayed(r, now, s.until - now, MORE_PCT);
                let s = &mut self.sieges[k];
                stretch(now, &mut s.since, &mut s.until, left)
            }
        }
        for k in 0..self.harbors.raids.len() {
            let x = &self.harbors.raids[k];
            if x.region == r && x.phase != Phase::Shelling && x.end > now {
                let left = self.delayed(r, now, x.end - now, SLOW_PCT);
                let x = &mut self.harbors.raids[k];
                stretch(now, &mut x.start, &mut x.end, left)
            }
        }
    }
    /// The same, with the news for everybody.
    pub(crate) fn break_peace(&mut self, r: usize) {
        if self.peace_left().is_none() || self.broke_peace(r) {
            return;
        }
        self.breach(r);
        let msg = format!(
            "{} · {}",
            t!("peace.broke", REGIONS[r]),
            t!("peace.pays", PENALTY)
        );
        self.record_to("swords", msg, None, &[r]);
    }
    pub(crate) fn check_peace(&self) -> Result<(), String> {
        let p = &self.peace;
        if p.until < 0
            || p.broken.iter().enumerate().any(|(i, &(r, at))| {
                r >= REGIONS.len()
                    || at < 0
                    || at >= p.until
                    || p.broken[..i].iter().any(|b| b.0 == r)
            })
        {
            return Err("Invalid opening peace".into());
        }
        Ok(())
    }
}
