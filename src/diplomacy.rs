//! Directional opinion. The first index is always the observer, the second the subject.
use crate::{
    game::{Command, Game, Mission},
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};

pub const FRIEND: i16 = 30;
pub const ENEMY: i16 = -30;
pub const CLOSED: i16 = -50;
pub const DIVIDEND: i64 = 12;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Diplomacy {
    pub opinion: [[i16; 20]; 20],
    pub pacts: Vec<(usize, usize)>,
    pub embargoes: Vec<(usize, usize)>,
    pub visits: [[i64; 20]; 20],
    #[serde(default)]
    pub passage: Vec<crate::passage::Passage>,
    /// When a refused guest may ask the same owner again. Guest first, owner second.
    #[serde(default)]
    pub requests: [[i64; 20]; 20],
    #[serde(default)]
    pub wars: Vec<crate::treaty::War>,
    #[serde(default)]
    pub truces: Vec<crate::treaty::Truce>,
    /// Open borders, non-aggression pacts and defensive alliances.
    #[serde(default)]
    pub bonds: Vec<crate::treaty::Bond>,
    /// Deals waiting for a player's answer.
    #[serde(default)]
    pub proposals: Vec<crate::treaty::Proposal>,
    #[serde(default)]
    pub next_proposal: u32,
}
impl Default for Diplomacy {
    fn default() -> Self {
        let opinion =
            std::array::from_fn(|a| std::array::from_fn(|b| if a == b { 100 } else { 0 }));
        Self {
            opinion,
            pacts: vec![],
            embargoes: vec![],
            visits: [[0; 20]; 20],
            passage: vec![],
            requests: [[0; 20]; 20],
            wars: vec![],
            truces: vec![],
            bonds: vec![],
            proposals: vec![],
            next_proposal: 0,
        }
    }
}

/// Why a government changes its opinion of a marching region at dispatch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cause {
    Attacked,
    Trespassed,
    Ally,
    Rival,
}
impl Cause {
    pub fn label(self) -> &'static str {
        match self {
            Self::Attacked => t!("diplomacy.attacked"),
            Self::Trespassed => t!("diplomacy.trespass"),
            Self::Ally => t!("diplomacy.ally_target"),
            Self::Rival => t!("diplomacy.rival_target"),
        }
    }
}
/// Crossing closed areas without passage is hostile, like a smaller attack on their owner.
pub fn trespass(old: i16) -> i16 {
    (old - 35).clamp(-100, -60)
}

pub fn stance(v: i16) -> &'static str {
    match v {
        ..=-50 => t!("stance.hostile"),
        -49..=-30 => t!("stance.rival"),
        -29..=-10 => t!("stance.cool"),
        -9..=9 => t!("stance.neutral"),
        10..=29 => t!("stance.warm"),
        30..=59 => t!("stance.friendly"),
        _ => t!("stance.devoted"),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Policy {
    Stance(i16),
    Visit,
    Pact,
    Withdraw,
    Embargo,
    Lift,
    Revoke,
    /// Leave an alliance or close open borders before they lapse.
    Break(crate::treaty::Accord),
}
impl Policy {
    pub fn cost(self) -> (i64, i64) {
        match self {
            Self::Visit => crate::catalog::item("visit").cost(),
            Self::Pact => crate::catalog::item("pact").cost(),
            Self::Embargo => crate::catalog::item("embargo").cost(),
            _ => (0, 0),
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Stance(_) => t!("diplomacy.set_stance"),
            Self::Visit => t!("diplomacy.state_visit"),
            Self::Pact => t!("diplomacy.sign_trade_pact"),
            Self::Withdraw => t!("diplomacy.leave_trade_pact"),
            Self::Embargo => t!("diplomacy.impose_embargo"),
            Self::Lift => t!("diplomacy.lift_embargo"),
            Self::Revoke => t!("diplomacy.revoke_passage"),
            Self::Break(crate::treaty::Accord::Alliance) => t!("diplomacy.leave_alliance"),
            Self::Break(crate::treaty::Accord::Access) => t!("diplomacy.close_borders"),
            Self::Break(_) => t!("diplomacy.end_treaty"),
        }
    }
}

impl Diplomacy {
    pub fn pact(&self, a: usize, b: usize) -> bool {
        self.pacts.contains(&(a.min(b), a.max(b)))
    }
    pub fn barred(&self, a: usize, b: usize) -> bool {
        self.embargoes.contains(&(a, b))
    }
    pub fn mutual(&self, a: usize, b: usize) -> i16 {
        self.opinion[a][b].min(self.opinion[b][a])
    }
    pub fn block(&self, a: usize, b: usize) -> Option<&'static str> {
        if self.at_war(a, b) {
            Some(t!("diplomacy.trade_stops_during_war"))
        } else if self.barred(a, b) {
            Some(t!("diplomacy.you_imposed_embargo"))
        } else if self.barred(b, a) {
            Some(t!("diplomacy.partner_imposed_embargo"))
        } else if self.mutual(a, b) <= CLOSED {
            Some(t!("diplomacy.both_opinions_must_be"))
        } else {
            None
        }
    }
    pub fn adjust(&mut self, observer: usize, subject: usize, delta: i16) {
        let v = &mut self.opinion[observer][subject];
        *v = (*v + delta).clamp(-100, 100);
    }
}

impl Game {
    // Only computer governments react automatically to events.
    pub(crate) fn adjust_opinion(&mut self, observer: usize, subject: usize, delta: i16) {
        if !self.human(observer) {
            self.diplomacy.adjust(observer, subject, delta);
        }
    }
    pub fn active_region(&self, r: usize) -> bool {
        self.provinces.iter().any(|p| p.owner == r)
    }
    pub fn pact_income(&self, r: usize) -> i64 {
        self.diplomacy
            .pacts
            .iter()
            .filter(|&&(a, b)| a == r || b == r)
            .count() as i64
            * (DIVIDEND + self.mods(r).dividend)
    }
    pub(crate) fn check_diplomacy(&self) -> Result<(), String> {
        let d = &self.diplomacy;
        if d.opinion
            .iter()
            .flatten()
            .any(|v| !(-100..=100).contains(v))
            || (0..20).any(|i| d.opinion[i][i] != 100)
            || d.embargoes.iter().enumerate().any(|(i, &(a, b))| {
                a >= 20 || b >= 20 || a == b || d.embargoes[..i].contains(&(a, b))
            })
            || d.pacts.iter().enumerate().any(|(i, &(a, b))| {
                a >= b
                    || b >= 20
                    || d.pacts[..i].contains(&(a, b))
                    || !self.active_region(a)
                    || !self.active_region(b)
                    || d.block(a, b).is_some()
                    || d.mutual(a, b) < 0
            })
        {
            return Err("Invalid diplomatic ties".into());
        }
        Ok(())
    }
    pub(crate) fn retire_region(&mut self, r: usize) {
        if self.victory.result.is_none() {
            self.victory.progress[r] = Default::default();
        }
        let d = &mut self.diplomacy;
        d.pacts.retain(|&(a, b)| a != r && b != r);
        d.embargoes.retain(|&(a, b)| a != r && b != r);
        d.passage.retain(|p| p.owner != r && p.guest != r);
        d.wars.retain(|x| x.attacker != r && x.defender != r);
        d.truces.retain(|x| x.a != r && x.b != r);
        d.bonds.retain(|x| x.a != r && x.b != r);
        d.proposals.retain(|p| p.from != r && p.offer.to != r);
        self.treasury.tributes.retain(|t| t.from != r && t.to != r);
        // An eliminated host still needs the clock, result and reset controls,
        // even when the last remaining government belongs to a guest.
        if !self.player(r).is_some_and(|s| s.host) {
            self.unseat(r);
        }
    }
    /// Return the government and local components independently for the map inspector.
    pub fn sentiment(&self, id: usize, player: usize) -> (i16, i16) {
        let p = &self.provinces[id];
        if p.owner == player {
            (
                0,
                p.happiness as i16 - 50 + (p.jobs as i16 + p.wealth as i16 - 120) / 3 + 25
                    - p.taxes as i16
                    + (p.trust / 2) as i16,
            )
        } else {
            (self.diplomacy.opinion[p.owner][player], 0)
        }
    }
    pub fn approval(&self, id: usize, player: usize) -> i16 {
        let (government, local) = self.sentiment(id, player);
        (government + local).clamp(-100, 100)
    }
    pub(crate) fn mission_relations(&mut self, r: usize, other: usize, k: Mission) {
        self.adjust_opinion(other, r, k.goodwill());
        self.review_ties();
    }
    pub fn policy_check(&self, b: usize, k: Policy) -> Result<(), String> {
        let a = self.region;
        let d = &self.diplomacy;
        if b >= 20 || a == b || !self.active_region(b) || !self.active_region(a) {
            return Err(t!("diplomacy.choose_another_active_government").into());
        }
        match k {
            Policy::Stance(v) if !self.human(a) || !matches!(v, -30 | 0 | 60) => {
                return Err(t!("diplomacy.choose_valid_player_stance").into());
            }
            Policy::Visit if self.human(b) => {
                return Err(t!("diplomacy.players_choose_their_own").into());
            }
            Policy::Visit if d.visits[a][b] > self.now => {
                return Err(t!(
                    "diplomacy.available_h",
                    (d.visits[a][b] - self.now + 59) / 60
                ));
            }
            Policy::Visit if self.regions[b].gold > self.trade.gold_limit(b) - 100 => {
                return Err(t!("diplomacy.their_treasury_full").into());
            }
            Policy::Pact if d.pact(a, b) => return Err(t!("diplomacy.pact_already_signed").into()),
            Policy::Pact if self.human(b) => {
                return Err(t!("diplomacy.player_decides_send_them").into());
            }
            Policy::Pact if d.at_war(a, b) => return Err(t!("diplomacy.you_at_war").into()),
            Policy::Pact if d.block(a, b).is_some() || d.mutual(a, b) < FRIEND => {
                return Err(t!("diplomacy.requires_open_trade_both").into());
            }
            Policy::Withdraw if !d.pact(a, b) => return Err(t!("diplomacy.no_active_pact").into()),
            Policy::Embargo if d.barred(a, b) => return Err(t!("diplomacy.already_imposed").into()),
            Policy::Lift if !d.barred(a, b) => return Err(t!("diplomacy.no_embargo_lift").into()),
            Policy::Revoke
                if !d
                    .passage
                    .iter()
                    .any(|p| p.owner == a && p.guest == b && p.until > self.now) =>
            {
                return Err(t!("diplomacy.they_hold_no_passage").into());
            }
            Policy::Break(kind) if d.bond(a, b, kind).is_none() => {
                return Err(t!("diplomacy.no_them", kind.lower()));
            }
            Policy::Visit if d.at_war(a, b) => return Err(t!("diplomacy.you_at_war").into()),
            _ => {}
        }
        let (gold, power) = k.cost();
        if self.regions[a].gold < gold || self.regions[a].power < power {
            return Err(t!("diplomacy.insufficient_gold_or_influence").into());
        }
        Ok(())
    }
    pub(crate) fn foreign_policy(&mut self, b: usize, k: Policy) -> Result<(), String> {
        self.policy_check(b, k)?;
        let a = self.region;
        let loss = self.breaks_neutrality(&Command::ForeignPolicy(b, k));
        self.pay(k.cost())?;
        if let Some(why) = loss {
            self.lose_neutrality(a, why)
        }

        let pair = (a.min(b), a.max(b));
        match k {
            Policy::Stance(v) => self.diplomacy.opinion[a][b] = v,
            Policy::Visit => {
                self.regions[b].gold += k.cost().0;
                self.diplomacy.visits[a][b] = self.now + 1440;
                self.adjust_opinion(b, a, 20);
                self.adjust_opinion(a, b, 10);
            }
            Policy::Pact => {
                self.diplomacy.pacts.push(pair);
                self.adjust_opinion(b, a, 5);
                self.adjust_opinion(a, b, 5);
            }
            Policy::Withdraw => {
                self.diplomacy.pacts.retain(|&p| p != pair);
                self.adjust_opinion(b, a, -15);
            }
            Policy::Embargo => {
                self.diplomacy.embargoes.push((a, b));
                self.adjust_opinion(b, a, -20);
            }
            Policy::Lift => {
                self.diplomacy.embargoes.retain(|&p| p != (a, b));
                self.adjust_opinion(b, a, 5);
            }
            Policy::Revoke => {
                self.diplomacy
                    .passage
                    .retain(|p| p.owner != a || p.guest != b);
                self.adjust_opinion(b, a, -10);
            }
            Policy::Break(kind) => {
                self.break_bond(b, kind);
                return Ok(());
            }
        }
        self.review_ties();
        let message = match k {
            Policy::Stance(v) => t!(
                "diplomacy.set_its_stance_toward",
                REGIONS[a],
                REGIONS[b],
                stance(v)
            ),
            _ if self.human(b) => format!(
                "{} · {}",
                k.title(),
                t!("diplomacy.and", REGIONS[a], REGIONS[b])
            ),
            _ => format!(
                "{} · {} · {}",
                k.title(),
                t!("diplomacy.and", REGIONS[a], REGIONS[b]),
                t!(
                    "diplomacy.their_opinion",
                    format_args!("{:+}", self.diplomacy.opinion[b][a])
                )
            ),
        };
        self.record_to("branch", message, None, &[b]);
        Ok(())
    }
    pub(crate) fn review_ties(&mut self) {
        for (a, b) in std::mem::take(&mut self.diplomacy.pacts) {
            if self.diplomacy.mutual(a, b) < 0 || self.diplomacy.block(a, b).is_some() {
                self.record(
                    "coins",
                    t!("diplomacy.trade_pact_ended_between", REGIONS[a], REGIONS[b]),
                    None,
                );
            } else {
                self.diplomacy.pacts.push((a, b))
            }
        }
        // Closed relations end open borders and alliances too.
        for x in std::mem::take(&mut self.diplomacy.bonds) {
            if self.diplomacy.block(x.a, x.b).is_some() {
                self.record_to(
                    "branch",
                    t!(
                        "diplomacy.between_ended",
                        x.kind.title(),
                        REGIONS[x.a],
                        REGIONS[x.b]
                    ),
                    None,
                    &[x.a, x.b],
                );
            } else {
                self.diplomacy.bonds.push(x)
            }
        }
        self.close_hostile_passage();
        self.close_invalid_routes();
    }

    /// Snapshot reactions before changing any ties. A failed attack is still an act of aggression.
    pub fn reactions(&self, attacker: usize, victim: usize) -> Vec<(usize, i16)> {
        let d = &self.diplomacy;
        let old = d.opinion[victim][attacker];
        let mut result = vec![(victim, (old - 35).clamp(-100, -70))];
        for observer in 0..20 {
            if observer == attacker || observer == victim || !self.active_region(observer) {
                continue;
            }
            let tie = d.opinion[observer][victim];
            let before = d.opinion[observer][attacker];
            let after = if tie >= FRIEND || d.pact(observer, victim) {
                (before - 20)
                    .min(if d.pact(observer, victim) { -65 } else { -50 })
                    .max(-100)
            } else if tie <= ENEMY && old > CLOSED {
                (before + 8).min(100)
            } else {
                continue;
            };
            if after != before {
                result.push((observer, after))
            }
        }
        result
    }
    /// A war with a casus belli angers the victim, but its friends only cool toward you.
    pub fn justified(&self, attacker: usize, victim: usize) -> Vec<(usize, i16)> {
        let d = &self.diplomacy;
        let old = d.opinion[victim][attacker];
        let mut result = vec![(victim, (old - 35).clamp(-100, -50))];
        for observer in 0..20 {
            if observer == attacker || observer == victim || !self.active_region(observer) {
                continue;
            }
            let tie = d.opinion[observer][victim];
            let before = d.opinion[observer][attacker];
            let after = if d.pact(observer, victim) || d.allied(observer, victim) {
                (before - 20).max(-100)
            } else if tie >= FRIEND {
                (before - 10).max(-100)
            } else if tie <= ENEMY && old > CLOSED {
                (before + 8).min(100)
            } else {
                continue;
            };
            if after != before {
                result.push((observer, after))
            }
        }
        result
    }
    /// Every opinion of the marching region that changes at dispatch, from one snapshot: the
    /// declaration of war on `victim` and its friends and rivals, then each owner of a closed
    /// area crossed. A war already under way provokes nobody again.
    pub fn provocations(
        &self,
        w: &World,
        attacker: usize,
        victim: Option<usize>,
        closed: &[usize],
    ) -> Vec<(usize, i16, Cause)> {
        let mut out = vec![];
        let victim = victim.filter(|&b| !self.diplomacy.at_war(attacker, b));
        if let Some(b) = victim {
            let list = if self.casus_belli(w, attacker, b) == crate::treaty::Casus::Surprise {
                self.reactions(attacker, b)
            } else {
                self.justified(attacker, b)
            };
            for (i, (c, v)) in list.into_iter().enumerate() {
                let cause = if i == 0 {
                    Cause::Attacked
                } else if v < self.diplomacy.opinion[c][attacker] {
                    Cause::Ally
                } else {
                    Cause::Rival
                };
                out.push((c, v, cause))
            }
        }
        for (owner, _) in self.closed_by_owner(w, closed) {
            let v = trespass(self.diplomacy.opinion[owner][attacker]);
            match out.iter_mut().find(|e| e.0 == owner) {
                Some(e) if e.1 <= v => {}
                Some(e) => {
                    e.1 = v;
                    if e.2 != Cause::Attacked {
                        e.2 = Cause::Trespassed
                    }
                }
                None => out.push((owner, v, Cause::Trespassed)),
            }
        }
        out.retain(|(observer, _, _)| !self.human(*observer));
        out
    }
    pub(crate) fn aggression(
        &mut self,
        w: &World,
        a: usize,
        victim: Option<usize>,
        closed: &[usize],
        place: usize,
    ) {
        let mut report = vec![];
        let new_war = victim
            .filter(|&b| !self.diplomacy.at_war(a, b))
            .map(|b| (b, self.casus_belli(w, a, b)));
        let mut notified = vec![a];
        for (r, score, _) in self.provocations(w, a, victim, closed) {
            self.diplomacy.opinion[r][a] = score;
            report.push(format!("{} {score:+}", REGIONS[r]));
            notified.push(r);
        }
        let what = match victim {
            Some(b) => {
                notified.push(b);
                if new_war.is_some() {
                    self.adjust_opinion(a, b, -25);
                }
                t!("diplomacy.attacked_2", REGIONS[a], REGIONS[b])
            }
            None => t!("diplomacy.marched_without_passage", REGIONS[a]),
        };
        if let Some((b, cause)) = new_war {
            self.open_war(w, a, b, cause);
        }
        self.review_ties();
        let msg = if report.is_empty() {
            what
        } else {
            format!("{what} · {}", report.join(", "))
        };
        self.record_to("swords", msg, Some(place), &notified);
    }
}
impl Mission {
    pub fn goodwill(self) -> i16 {
        match self {
            Self::Diplomacy => 4,
            Self::Aid => 10,
            Self::Propaganda => -15,
            _ => 0,
        }
    }
}
