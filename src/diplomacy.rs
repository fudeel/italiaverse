//! Directional opinion. The first index is always the observer, the second the subject.
use crate::{
    game::{Game, Mission},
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
    /// Reputation, 0 to 100. Surprise wars, broken alliances and bankruptcy lower it.
    #[serde(default = "crate::treaty::trust")]
    pub trust: [i16; 20],
}
impl Default for Diplomacy {
    fn default() -> Self {
        // Fictional starting ties. Every government has friends and rivals, regardless of seat.
        let mut opinion = std::array::from_fn(|a| {
            std::array::from_fn(|b| {
                if a == b {
                    100
                } else {
                    (((a + b) * 13 + a * b * 3) % 39) as i16 - 19
                }
            })
        });
        for (score, ties) in [
            (
                42,
                &[
                    (0, 1),
                    (0, 6),
                    (2, 3),
                    (2, 7),
                    (3, 4),
                    (4, 5),
                    (6, 19),
                    (7, 8),
                    (8, 9),
                    (9, 10),
                    (9, 11),
                    (11, 19),
                    (10, 12),
                    (12, 13),
                    (13, 15),
                    (14, 16),
                    (14, 18),
                    (15, 16),
                    (16, 17),
                    (17, 18),
                    (18, 19),
                    (8, 11),
                ][..],
            ),
            (
                -42,
                &[
                    (0, 2),
                    (1, 3),
                    (2, 4),
                    (5, 7),
                    (6, 8),
                    (7, 10),
                    (9, 12),
                    (10, 11),
                    (11, 12),
                    (11, 14),
                    (13, 14),
                    (15, 17),
                    (16, 18),
                    (17, 19),
                ][..],
            ),
        ] {
            for &(a, b) in ties {
                opinion[a][b] = score;
                opinion[b][a] = score;
            }
        }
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
            trust: crate::treaty::trust(),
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
            Self::Attacked => "Attacked",
            Self::Trespassed => "Trespass",
            Self::Ally => "Ally of target",
            Self::Rival => "Rival of target",
        }
    }
}
/// Crossing closed areas without passage is hostile, like a smaller attack on their owner.
pub fn trespass(old: i16) -> i16 {
    (old - 35).clamp(-100, -60)
}

pub fn stance(v: i16) -> &'static str {
    match v {
        ..=-50 => "Hostile",
        -49..=-30 => "Rival",
        -29..=-10 => "Cool",
        -9..=9 => "Neutral",
        10..=29 => "Warm",
        30..=59 => "Friendly",
        _ => "Devoted",
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Policy {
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
            Self::Visit => (100, 8),
            Self::Pact => (0, 15),
            Self::Embargo => (0, 5),
            _ => (0, 0),
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Visit => "State visit",
            Self::Pact => "Sign trade pact",
            Self::Withdraw => "Leave trade pact",
            Self::Embargo => "Impose embargo",
            Self::Lift => "Lift embargo",
            Self::Revoke => "Revoke passage",
            Self::Break(crate::treaty::Accord::Alliance) => "Leave alliance",
            Self::Break(crate::treaty::Accord::Access) => "Close borders",
            Self::Break(_) => "End treaty",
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
        if self.barred(a, b) {
            Some("You imposed an embargo")
        } else if self.barred(b, a) {
            Some("Your partner imposed an embargo")
        } else if self.mutual(a, b) <= CLOSED {
            Some("Both opinions must be above −50")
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
        self.treasury.loans[r] = 0;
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
                    - p.taxes as i16,
            )
        } else {
            (
                self.diplomacy.opinion[p.owner][player],
                (p.support(player).min(100) as i16 * 2 - 50).clamp(-25, 65),
            )
        }
    }
    pub fn approval(&self, id: usize, player: usize) -> i16 {
        let (government, local) = self.sentiment(id, player);
        (government + local).clamp(-100, 100)
    }
    pub fn mission_gain(&self, id: usize, player: usize, k: Mission) -> u32 {
        let p = &self.provinces[id];
        if k.armed() {
            return 0;
        }
        let bonus = self.diplomacy.opinion[p.owner][player] / 10;
        (k.gain(p) as i16 + bonus).max(1) as u32 + self.mods(player).support
    }
    pub(crate) fn mission_relations(&mut self, r: usize, other: usize, k: Mission) {
        self.diplomacy.adjust(other, r, k.goodwill());
        self.review_ties();
    }
    pub fn policy_check(&self, b: usize, k: Policy) -> Result<(), String> {
        let a = self.region;
        let d = &self.diplomacy;
        if b >= 20 || a == b || !self.active_region(b) || !self.active_region(a) {
            return Err("Choose another active government".into());
        }
        match k {
            Policy::Visit if d.visits[a][b] > self.now => {
                return Err(format!(
                    "Available in {}h",
                    (d.visits[a][b] - self.now + 59) / 60
                ));
            }
            Policy::Visit if self.regions[b].gold > self.trade.gold_limit(b) - 100 => {
                return Err("Their treasury is full".into());
            }
            Policy::Pact if d.pact(a, b) => return Err("Pact already signed".into()),
            Policy::Pact if self.human(b) => {
                return Err("A player decides. Send them a proposal".into());
            }
            Policy::Pact if d.at_war(a, b) => return Err("You are at war".into()),
            Policy::Pact if d.block(a, b).is_some() || d.mutual(a, b) < FRIEND => {
                return Err("Requires open trade and both opinions at +30".into());
            }
            Policy::Withdraw if !d.pact(a, b) => return Err("No active pact".into()),
            Policy::Embargo if d.barred(a, b) => return Err("Already imposed".into()),
            Policy::Lift if !d.barred(a, b) => return Err("No embargo to lift".into()),
            Policy::Revoke
                if !d
                    .passage
                    .iter()
                    .any(|p| p.owner == a && p.guest == b && p.until > self.now) =>
            {
                return Err("They hold no passage through your areas".into());
            }
            Policy::Break(kind) if d.bond(a, b, kind).is_none() => {
                return Err(format!("No {} with them", kind.title().to_lowercase()));
            }
            Policy::Visit if d.at_war(a, b) => return Err("You are at war".into()),
            _ => {}
        }
        let (gold, power) = k.cost();
        if self.regions[a].gold < gold || self.regions[a].power < power {
            return Err("Insufficient gold or influence".into());
        }
        Ok(())
    }
    pub(crate) fn foreign_policy(&mut self, b: usize, k: Policy) -> Result<(), String> {
        self.policy_check(b, k)?;
        let a = self.region;
        self.pay(k.cost())?;
        let d = &mut self.diplomacy;
        let pair = (a.min(b), a.max(b));
        match k {
            Policy::Visit => {
                self.regions[b].gold += 100;
                d.visits[a][b] = self.now + 1440;
                d.adjust(b, a, 20);
                d.adjust(a, b, 10);
            }
            Policy::Pact => {
                d.pacts.push(pair);
                d.adjust(b, a, 5);
                d.adjust(a, b, 5);
            }
            Policy::Withdraw => {
                d.pacts.retain(|&p| p != pair);
                d.adjust(b, a, -15);
            }
            Policy::Embargo => {
                d.embargoes.push((a, b));
                d.adjust(b, a, -20);
            }
            Policy::Lift => {
                d.embargoes.retain(|&p| p != (a, b));
                d.adjust(b, a, 5);
            }
            Policy::Revoke => {
                d.passage.retain(|p| p.owner != a || p.guest != b);
                d.adjust(b, a, -10);
            }
            Policy::Break(kind) => {
                self.break_bond(b, kind);
                return Ok(());
            }
        }
        self.review_ties();
        self.record_to(
            "branch",
            format!(
                "{} · {} and {} · their opinion {:+}",
                k.title(),
                REGIONS[a],
                REGIONS[b],
                self.diplomacy.opinion[b][a]
            ),
            None,
            &[b],
        );
        Ok(())
    }
    pub(crate) fn review_ties(&mut self) {
        for (a, b) in std::mem::take(&mut self.diplomacy.pacts) {
            if self.diplomacy.mutual(a, b) < 0 || self.diplomacy.block(a, b).is_some() {
                self.record(
                    "coins",
                    format!("Trade pact ended between {} and {}", REGIONS[a], REGIONS[b]),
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
                    format!(
                        "{} between {} and {} ended",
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
                    self.diplomacy.adjust(a, b, -25);
                }
                format!("{} attacked {}", REGIONS[a], REGIONS[b])
            }
            None => format!("{} marched without passage", REGIONS[a]),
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
