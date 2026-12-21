//! Wars, truces, treaties and deals, after Europa Universalis and Civilization VI.
//!
//! A war starts with a casus belli or as a surprise. Allies bound by a defensive alliance
//! join the defender. Battles and captures move the war score, and peace is a deal like any
//! other: the loser usually pays in gold, tribute or provinces, then a truce follows.
//! Deals between two players wait for the other side to answer. An AI government answers at
//! once from a list of reasons that the client shows before the deal is sent.
use crate::{
    camp::Army,
    diplomacy::{CLOSED, Diplomacy, ENEMY, FRIEND, Policy},
    game::{Game, MAX_FUNDS, Mission},
    geo::{REGIONS, World},
    passage::{MAX_PASSAGE, PASSAGE_DAYS, Passage, municipalities},
    treasury::{MAX_TRIBUTE, TRIBUTE_DAYS, Tribute},
};
use serde::{Deserialize, Serialize};

/// Open borders and non-aggression last this many days. Alliances last until broken.
pub const ACCORD_DAYS: i64 = 10;
pub const TRUCE_DAYS: i64 = 5;
/// A player has a day to answer a proposal.
pub const PROPOSAL_MINUTES: i64 = 1440;
pub const TRUST: i16 = 50;
pub const MAX_TERMS: usize = 8;
/// War score for a won battle and for a captured province.
pub const BATTLE_SCORE: i16 = 10;
pub const CAPTURE_SCORE: i16 = 25;

pub fn trust() -> [i16; 20] {
    [TRUST; 20]
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Casus {
    Surprise,
    Reconquest,
    Defense,
    Embargo,
    Rivalry,
}
impl Casus {
    pub fn title(self) -> &'static str {
        match self {
            Self::Surprise => "Surprise war",
            Self::Reconquest => "Reconquest",
            Self::Defense => "Defense of an ally",
            Self::Embargo => "Retaliation",
            Self::Rivalry => "Rivalry",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Surprise => "No casus belli · −15 reputation and their friends turn hostile",
            Self::Reconquest => "They hold provinces of your region",
            Self::Defense => "They are at war with your ally",
            Self::Embargo => "They imposed an embargo on you",
            Self::Rivalry => "Both opinions at −50 or worse",
        }
    }
    pub fn trust(self) -> i16 {
        match self {
            Self::Surprise => -15,
            Self::Embargo | Self::Rivalry => -5,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct War {
    pub attacker: usize,
    pub defender: usize,
    pub cause: Casus,
    pub since: i64,
    /// The attacker's advantage, −100 to +100.
    pub score: i16,
}
impl War {
    pub fn involves(&self, a: usize, b: usize) -> bool {
        (self.attacker, self.defender) == (a, b) || (self.attacker, self.defender) == (b, a)
    }
    /// War score seen from one side.
    pub fn score_for(&self, r: usize) -> i16 {
        if r == self.attacker {
            self.score
        } else {
            -self.score
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Accord {
    Access,
    NonAggression,
    Alliance,
}
impl Accord {
    pub fn title(self) -> &'static str {
        match self {
            Self::Access => "Open borders",
            Self::NonAggression => "Non-aggression pact",
            Self::Alliance => "Defensive alliance",
        }
    }
}
/// A treaty between two governments, lower index first.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bond {
    pub a: usize,
    pub b: usize,
    pub kind: Accord,
    pub until: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Truce {
    pub a: usize,
    pub b: usize,
    pub until: i64,
}

/// Something one side hands over in a deal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Term {
    Gold(i64),
    /// Gold every midnight for ten days.
    Tribute(i64),
    Influence(i64),
    Province(usize),
}
/// A promise both sides make.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Pledge {
    Peace,
    Pact,
    Access,
    NonAggression,
    Alliance,
}
pub const PLEDGES: [Pledge; 5] = [
    Pledge::Peace,
    Pledge::Pact,
    Pledge::Access,
    Pledge::NonAggression,
    Pledge::Alliance,
];
impl Pledge {
    pub fn title(self) -> &'static str {
        match self {
            Self::Peace => "Peace treaty",
            Self::Pact => "Trade pact",
            Self::Access => "Open borders",
            Self::NonAggression => "Non-aggression pact",
            Self::Alliance => "Defensive alliance",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Peace => "End the war · 5-day truce",
            Self::Pact => "No duties · +12 gold a day each",
            Self::Access => "Troops and cargo cross both lands · 10 days",
            Self::NonAggression => "Neither side may declare war · 10 days",
            Self::Alliance => "Each joins the other's defensive wars · open borders",
        }
    }
    fn accord(self) -> Option<Accord> {
        match self {
            Self::Access => Some(Accord::Access),
            Self::NonAggression => Some(Accord::NonAggression),
            Self::Alliance => Some(Accord::Alliance),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Offer {
    pub to: usize,
    /// What the proposer hands over.
    #[serde(default)]
    pub give: Vec<Term>,
    /// What the proposer asks for.
    #[serde(default)]
    pub take: Vec<Term>,
    #[serde(default)]
    pub pledges: Vec<Pledge>,
    /// Comuni of the receiver the proposer's troops and cargo may cross.
    #[serde(default)]
    pub passage: Vec<usize>,
}
impl Offer {
    pub fn is_empty(&self) -> bool {
        self.give.is_empty()
            && self.take.is_empty()
            && self.pledges.is_empty()
            && self.passage.is_empty()
    }
    /// A gift asks nothing back.
    pub fn gift(&self) -> bool {
        !self.give.is_empty()
            && self.take.is_empty()
            && self.pledges.is_empty()
            && self.passage.is_empty()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Proposal {
    pub id: u32,
    pub from: usize,
    pub offer: Offer,
    pub at: i64,
    pub until: i64,
}

fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

impl Diplomacy {
    pub fn war(&self, a: usize, b: usize) -> Option<&War> {
        self.wars.iter().find(|w| w.involves(a, b))
    }
    pub fn at_war(&self, a: usize, b: usize) -> bool {
        self.war(a, b).is_some()
    }
    pub fn enemies(&self, r: usize) -> impl Iterator<Item = usize> + '_ {
        self.wars.iter().filter_map(move |w| {
            if w.attacker == r {
                Some(w.defender)
            } else if w.defender == r {
                Some(w.attacker)
            } else {
                None
            }
        })
    }
    pub fn bond(&self, a: usize, b: usize, kind: Accord) -> Option<&Bond> {
        let (a, b) = pair(a, b);
        self.bonds
            .iter()
            .find(|x| x.a == a && x.b == b && x.kind == kind)
    }
    pub fn allied(&self, a: usize, b: usize) -> bool {
        self.bond(a, b, Accord::Alliance).is_some()
    }
    /// Troops and cargo of `guest` may cross the land of `host`.
    pub fn open_borders(&self, host: usize, guest: usize) -> bool {
        self.bond(host, guest, Accord::Access).is_some() || self.allied(host, guest)
    }
    pub fn allies(&self, r: usize) -> Vec<usize> {
        self.bonds
            .iter()
            .filter(|x| x.kind == Accord::Alliance)
            .filter_map(|x| {
                if x.a == r {
                    Some(x.b)
                } else if x.b == r {
                    Some(x.a)
                } else {
                    None
                }
            })
            .collect()
    }
    pub fn truce(&self, a: usize, b: usize) -> Option<i64> {
        let (a, b) = pair(a, b);
        self.truces
            .iter()
            .find(|t| t.a == a && t.b == b)
            .map(|t| t.until)
    }
    pub fn shift_trust(&mut self, r: usize, delta: i16) {
        self.trust[r] = (self.trust[r] + delta).clamp(0, 100);
    }
    pub fn pending(&self, from: usize, to: usize) -> Option<&Proposal> {
        self.proposals
            .iter()
            .find(|p| p.from == from && p.offer.to == to)
    }
}

fn hours(minutes: i64) -> i64 {
    (minutes + 59) / 60
}

impl Game {
    /// The best reason this region has to fight that one, or a surprise war.
    pub fn casus_belli(&self, w: &World, a: usize, b: usize) -> Casus {
        let d = &self.diplomacy;
        if self
            .provinces
            .iter()
            .zip(&w.places)
            .any(|(p, place)| p.owner == b && place.region == a)
        {
            Casus::Reconquest
        } else if d.allies(a).iter().any(|&c| c != b && d.at_war(b, c)) {
            Casus::Defense
        } else if d.barred(b, a) {
            Casus::Embargo
        } else if d.mutual(a, b) <= CLOSED {
            Casus::Rivalry
        } else {
            Casus::Surprise
        }
    }
    /// Why `a` may not fight `b` now: a truce, a non-aggression pact or an alliance.
    pub fn peace_bound(&self, a: usize, b: usize) -> Option<String> {
        let d = &self.diplomacy;
        if let Some(until) = d.truce(a, b).filter(|&t| t > self.now) {
            return Some(format!(
                "Truce with {} for {}h",
                REGIONS[b],
                hours(until - self.now)
            ));
        }
        if let Some(x) = d.bond(a, b, Accord::NonAggression) {
            return Some(format!(
                "Non-aggression pact with {} for {}h",
                REGIONS[b],
                hours(x.until - self.now)
            ));
        }
        if d.allied(a, b) {
            return Some(format!(
                "{} is your ally. Leave the alliance first",
                REGIONS[b]
            ));
        }
        None
    }
    /// An attack is allowed when already at war or when war may be declared.
    pub fn hostility_check(&self, a: usize, b: usize) -> Result<(), String> {
        if self.diplomacy.at_war(a, b) {
            return Ok(());
        }
        match self.peace_bound(a, b) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }
    pub fn declare_check(&self, b: usize) -> Result<(), String> {
        let a = self.region;
        if b >= 20 || a == b || !self.active_region(b) || !self.active_region(a) {
            return Err("Choose another active government".into());
        }
        if self.diplomacy.at_war(a, b) {
            return Err("Already at war".into());
        }
        self.hostility_check(a, b)
    }
    /// Allies of the defender that join a new war against `a`.
    pub fn war_allies(&self, a: usize, b: usize) -> Vec<usize> {
        let d = &self.diplomacy;
        d.allies(b)
            .into_iter()
            .filter(|&c| c != a && !d.at_war(a, c) && !d.allied(a, c) && self.active_region(c))
            .collect()
    }
    /// Start a war. The caller has applied the opinion changes of the declaration.
    pub(crate) fn open_war(&mut self, w: &World, a: usize, b: usize, cause: Casus) {
        let joining = self.war_allies(a, b);
        let d = &mut self.diplomacy;
        d.wars.push(crate::treaty::War {
            attacker: a,
            defender: b,
            cause,
            since: self.now,
            score: 0,
        });
        d.shift_trust(a, cause.trust());
        d.bonds
            .retain(|x| !(pair(x.a, x.b) == pair(a, b) && x.kind == Accord::Access));
        d.proposals.retain(|p| {
            !((p.from == a && p.offer.to == b) || (p.from == b && p.offer.to == a))
                || p.offer.pledges.contains(&Pledge::Peace)
        });
        for &c in &joining {
            d.wars.push(crate::treaty::War {
                attacker: c,
                defender: a,
                cause: Casus::Defense,
                since: self.now,
                score: 0,
            });
        }
        let _ = w;
        self.record_to(
            "swords",
            format!(
                "{} declared war on {} · {}",
                REGIONS[a],
                REGIONS[b],
                cause.title()
            ),
            None,
            &[a, b],
        );
        for c in joining {
            self.record_to(
                "shield",
                format!(
                    "{} joined the war against {} to defend {}",
                    REGIONS[c], REGIONS[a], REGIONS[b]
                ),
                None,
                &[a, b, c],
            );
        }
    }
    /// A formal declaration: the same reactions as an attack, without marching.
    pub(crate) fn declare(&mut self, w: &World, b: usize) -> Result<(), String> {
        self.declare_check(b)?;
        let a = self.region;
        let place = self.provinces.iter().position(|p| p.owner == b).unwrap();
        self.aggression(w, a, Some(b), &[], place);
        Ok(())
    }
    /// Battles and captures move the war score of the war between the two sides.
    pub(crate) fn war_score(&mut self, winner: usize, loser: usize, points: i16) {
        if let Some(war) = self
            .diplomacy
            .wars
            .iter_mut()
            .find(|x| x.involves(winner, loser))
        {
            let delta = if war.attacker == winner {
                points
            } else {
                -points
            };
            war.score = (war.score + delta).clamp(-100, 100);
        }
    }
    /// Troops of a region return to where they set out, or to any province it holds.
    pub(crate) fn retreat(&mut self, region: usize, from: usize, army: Army) {
        let home = if self.provinces[from].owner == region {
            Some(from)
        } else {
            self.provinces.iter().position(|p| p.owner == region)
        };
        if let Some(i) = home {
            self.add_army(i, army)
        }
    }
    /// Peace ends the war, lifts every siege between the two and starts a truce.
    pub(crate) fn make_peace(&mut self, w: &World, a: usize, b: usize) {
        self.diplomacy.wars.retain(|x| !x.involves(a, b));
        let (lo, hi) = pair(a, b);
        let until = (self.now / 1440 + 1 + TRUCE_DAYS) * 1440;
        self.diplomacy.truces.retain(|t| (t.a, t.b) != (lo, hi));
        self.diplomacy.truces.push(Truce {
            a: lo,
            b: hi,
            until,
        });
        for s in std::mem::take(&mut self.sieges) {
            let owner = self.provinces[s.province].owner;
            if pair(s.region, owner) == (lo, hi) {
                self.retreat(s.region, s.from, s.army);
            } else {
                self.sieges.push(s)
            }
        }
        for o in std::mem::take(&mut self.orders) {
            let owner = self.provinces[o.to].owner;
            if o.kind == Mission::Attack && pair(o.region, owner) == (lo, hi) {
                self.retreat(o.region, o.from, o.army);
            } else {
                self.orders.push(o)
            }
        }
        self.recall_sorties(a, b);
        self.lift_halts(a, b);
        let _ = w;
        self.record_to(
            "flag",
            format!(
                "Peace between {} and {} · truce for {TRUCE_DAYS} days",
                REGIONS[a], REGIONS[b]
            ),
            None,
            &[a, b],
        );
    }
    /// Hand a province over. Its garrison withdraws to the giver's nearest province.
    pub(crate) fn cede(&mut self, w: &World, i: usize, to: usize) {
        let giver = self.provinces[i].owner;
        let seat = w.places[i].seat;
        let home = (0..self.provinces.len())
            .filter(|&j| j != i && self.provinces[j].owner == giver)
            .min_by_key(|&j| crate::geo::distance(w.places[j].seat, seat) as i64);
        let army = self.camps[i].army;
        self.set_army(i, [0; 3]);
        if let Some(j) = home {
            self.add_army(j, army)
        }
        self.change_owner(i, to);
    }

    pub fn term_text(&self, w: &World, t: Term) -> String {
        match t {
            Term::Gold(n) => format!("{n} gold"),
            Term::Tribute(n) => format!("{n} gold a day for {TRIBUTE_DAYS} days"),
            Term::Influence(n) => format!("{n} influence"),
            Term::Province(i) => w.places[i].city().to_owned(),
        }
    }
    /// One line for the event log and the notification.
    pub fn summary(&self, w: &World, from: usize, o: &Offer) -> String {
        let mut parts: Vec<String> = o.pledges.iter().map(|p| p.title().to_owned()).collect();
        let list = |terms: &[Term]| {
            terms
                .iter()
                .map(|&t| self.term_text(w, t))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !o.give.is_empty() {
            parts.push(format!("{} gives {}", REGIONS[from], list(&o.give)))
        }
        if !o.take.is_empty() {
            parts.push(format!("{} gives {}", REGIONS[o.to], list(&o.take)))
        }
        if !o.passage.is_empty() {
            parts.push(format!(
                "passage through {}",
                municipalities(o.passage.len())
            ))
        }
        parts.join(" · ")
    }

    /// Whether a deal can be carried out now. Players see the reason on the deal screen.
    pub fn offer_check(&self, w: &World, from: usize, o: &Offer) -> Result<(), String> {
        let to = o.to;
        let d = &self.diplomacy;
        if from >= 20 || to >= 20 || from == to || !self.active_region(to) {
            return Err("Choose another active government".into());
        }
        if !self.active_region(from) {
            return Err("You hold no province".into());
        }
        if o.is_empty() {
            return Err("Add something to the deal".into());
        }
        if o.give.len() + o.take.len() > MAX_TERMS {
            return Err(format!("Up to {MAX_TERMS} items"));
        }
        let war = d.at_war(from, to);
        let peace = o.pledges.contains(&Pledge::Peace);
        if war && !peace {
            return Err("You are at war. Offer peace first".into());
        }
        if !war && peace {
            return Err("You are not at war".into());
        }
        for (i, p) in o.pledges.iter().enumerate() {
            if o.pledges[..i].contains(p) {
                return Err("Each treaty once".into());
            }
            match p {
                Pledge::Peace => {}
                Pledge::Pact if d.pact(from, to) => return Err("Trade pact already signed".into()),
                Pledge::Pact if d.block(from, to).is_some() || d.mutual(from, to) < 0 => {
                    return Err("A trade pact needs open trade and opinions of 0 or better".into());
                }
                Pledge::Alliance if d.mutual(from, to) < 0 => {
                    return Err("An alliance needs opinions of 0 or better".into());
                }
                Pledge::Access | Pledge::NonAggression | Pledge::Alliance
                    if p.accord().is_some_and(|k| d.bond(from, to, k).is_some()) =>
                {
                    return Err(format!("{} already in force", p.title()));
                }
                Pledge::Access if d.block(from, to).is_some() => {
                    return Err("Relations are closed".into());
                }
                _ => {}
            }
        }
        for (side, other, terms) in [(from, to, &o.give), (to, from, &o.take)] {
            let (mut gold, mut power, mut tribute, mut land) = (0, 0, 0, 0);
            for (i, &t) in terms.iter().enumerate() {
                if terms[..i].contains(&t) {
                    return Err("Each item once".into());
                }
                match t {
                    Term::Gold(n) if (1..=MAX_FUNDS).contains(&n) => gold += n,
                    Term::Influence(n) if (1..=MAX_FUNDS).contains(&n) => power += n,
                    Term::Tribute(n) if (1..=MAX_TRIBUTE).contains(&n) && tribute == 0 => {
                        tribute = n
                    }
                    Term::Province(i)
                        if i < self.provinces.len() && self.provinces[i].owner == side =>
                    {
                        land += 1
                    }
                    Term::Province(_) => {
                        return Err(format!("{} does not hold that province", REGIONS[side]));
                    }
                    _ => return Err("Invalid amount".into()),
                }
            }
            if gold > self.regions[side].gold {
                return Err(format!("{} lacks the gold", REGIONS[side]));
            }
            if power > self.regions[side].power {
                return Err(format!("{} lacks the influence", REGIONS[side]));
            }
            if self.regions[other].gold + gold > self.trade.gold_limit(other) {
                return Err(format!("{} treasury full", REGIONS[other]));
            }
            if land > 0 && self.provinces.iter().filter(|p| p.owner == side).count() <= land {
                return Err(format!("{} must keep one province", REGIONS[side]));
            }
        }
        if !o.passage.is_empty() {
            if o.passage.len() > MAX_PASSAGE {
                return Err(format!("Request 1 to {MAX_PASSAGE} municipalities"));
            }
            if o.passage.iter().enumerate().any(|(i, &a)| {
                a >= w.areas.len() || o.passage[..i].contains(&a) || self.area_owner(w, a) != to
            }) {
                return Err("Choose municipalities held by that government".into());
            }
            if o.passage
                .iter()
                .any(|&a| self.passage_until(w, a, from).is_some())
            {
                return Err("Passage already granted".into());
            }
            if let Some(reason) = d.block(to, from) {
                return Err(format!("{reason}. Improve relations first"));
            }
        }
        Ok(())
    }

    /// Gold value of a list of terms to the side that receives them.
    fn value(&self, terms: &[Term], peace: bool, receiving: bool) -> i16 {
        let mut v: i64 = 0;
        for &t in terms {
            v += match t {
                Term::Gold(n) => n / 20,
                Term::Tribute(n) => n * TRIBUTE_DAYS / 20,
                Term::Influence(n) => n / 3,
                Term::Province(_) if receiving => 40,
                Term::Province(_) if peace => 30,
                Term::Province(_) => 80,
            }
        }
        v.min(i16::MAX as i64 / 2) as i16
    }
    /// The reasons an AI government weighs, in the order shown. It accepts at 0 or more.
    pub fn consider(&self, w: &World, from: usize, o: &Offer) -> Vec<(&'static str, i16)> {
        let d = &self.diplomacy;
        let to = o.to;
        let mut f = vec![
            ("Opinion of you", d.opinion[to][from] / 2),
            ("Your reputation", (d.trust[from] - TRUST) / 2),
        ];
        let goodwill = self.mods(from).goodwill;
        if goodwill != 0 {
            f.push(("Good neighbors", goodwill))
        }
        let peace = o.pledges.contains(&Pledge::Peace);
        if !o.give.is_empty() {
            f.push(("What you offer", self.value(&o.give, peace, true)))
        }
        if !o.take.is_empty() {
            f.push(("What you ask", -self.value(&o.take, peace, false)))
        }
        let troops = |r: usize| -> i64 {
            self.provinces
                .iter()
                .filter(|p| p.owner == r)
                .map(|p| p.troops as i64)
                .sum()
        };
        let strength = ((troops(from) - troops(to)) * 20 / troops(to).max(1)).clamp(-20, 20) as i16;
        for &p in &o.pledges {
            match p {
                Pledge::Peace => {
                    let war = d.war(from, to);
                    let score = war.map_or(0, |x| x.score_for(from));
                    let days = war.map_or(0, |x| (self.now - x.since) / 1440);
                    f.push(("War score", score));
                    f.push(("War weariness", (days * 4).min(30) as i16));
                    f.push(("Wants to fight on", -10));
                }
                Pledge::Pact => f.push((
                    "Trade pact",
                    if d.mutual(from, to) >= FRIEND {
                        10
                    } else {
                        -40
                    },
                )),
                Pledge::Access => f.push((
                    "Open borders",
                    if d.opinion[to][from] >= 0 { 5 } else { -15 },
                )),
                Pledge::NonAggression => f.push(("Your army", strength.max(0) + 5)),
                Pledge::Alliance => {
                    f.push(("Alliance commitment", -30));
                    let common = (0..20).any(|c| {
                        c != from
                            && c != to
                            && (d.at_war(c, to) || d.opinion[to][c] <= ENEMY)
                            && (d.at_war(c, from) || d.opinion[from][c] <= ENEMY)
                    });
                    if common {
                        f.push(("Common enemy", 25))
                    }
                    if d.mutual(from, to) < FRIEND {
                        f.push(("Not close friends", -20))
                    }
                }
            }
        }
        if !o.passage.is_empty() {
            f.push(("Passage", -crate::passage::penalty(o.passage.len())))
        }
        let _ = w;
        f
    }
    pub fn acceptance(&self, w: &World, from: usize, o: &Offer) -> i16 {
        if o.gift() {
            return 100;
        }
        self.consider(w, from, o).iter().map(|f| f.1).sum()
    }
    /// Carry out an accepted deal.
    fn seal(&mut self, w: &World, from: usize, o: &Offer) {
        let to = o.to;
        // Peace first, so besiegers go home before any province changes hands.
        let accord_end = (self.now / 1440 + 1 + ACCORD_DAYS) * 1440;
        for &p in &o.pledges {
            let (a, b) = pair(from, to);
            match p {
                Pledge::Peace => self.make_peace(w, from, to),
                Pledge::Pact => {
                    self.diplomacy.pacts.push((a, b));
                    self.diplomacy.adjust(from, to, 5);
                    self.diplomacy.adjust(to, from, 5);
                }
                _ => {
                    let kind = p.accord().unwrap();
                    let until = if kind == Accord::Alliance {
                        i64::MAX
                    } else {
                        accord_end
                    };
                    self.diplomacy.bonds.push(Bond { a, b, kind, until });
                    let warmth = if kind == Accord::Alliance { 10 } else { 3 };
                    self.diplomacy.adjust(from, to, warmth);
                    self.diplomacy.adjust(to, from, warmth);
                }
            }
        }
        for (giver, receiver, terms) in [(from, to, o.give.clone()), (to, from, o.take.clone())] {
            for t in terms {
                match t {
                    Term::Gold(n) => {
                        self.regions[giver].gold -= n;
                        self.regions[receiver].gold += n;
                    }
                    Term::Influence(n) => {
                        self.regions[giver].power -= n;
                        self.regions[receiver].power =
                            (self.regions[receiver].power + n).min(MAX_FUNDS);
                    }
                    Term::Tribute(n) => self.treasury.tributes.push(Tribute {
                        from: giver,
                        to: receiver,
                        gold: n,
                        until: (self.now / 1440 + TRIBUTE_DAYS) * 1440,
                    }),
                    Term::Province(i) => self.cede(w, i, receiver),
                }
            }
        }
        if !o.passage.is_empty() {
            let until = (self.now / 1440 + 1 + PASSAGE_DAYS) * 1440;
            self.diplomacy
                .passage
                .retain(|p| p.guest != from || !o.passage.contains(&p.area));
            for &area in &o.passage {
                self.diplomacy.passage.push(Passage {
                    area,
                    owner: to,
                    guest: from,
                    until,
                })
            }
        }
        if o.gift() {
            self.diplomacy.adjust(to, from, 5);
        }
        self.review_ties();
    }
    /// Send a deal. A player answers later. An AI government answers now.
    pub(crate) fn propose(&mut self, w: &World, o: Offer) -> Result<(), String> {
        let from = self.region;
        self.offer_check(w, from, &o)?;
        let to = o.to;
        let text = self.summary(w, from, &o);
        if self.human(to) {
            if self.diplomacy.pending(from, to).is_some() {
                return Err("Wait for their answer to your last proposal".into());
            }
            let id = self.diplomacy.next_proposal;
            self.diplomacy.next_proposal = id.checked_add(1).ok_or("Proposal limit reached")?;
            self.diplomacy.proposals.push(Proposal {
                id,
                from,
                offer: o,
                at: self.now,
                until: self.now + PROPOSAL_MINUTES,
            });
            self.whisper(
                "scroll",
                format!("{} proposes {text}", REGIONS[from]),
                None,
                &[from, to],
            );
            return Ok(());
        }
        if self.acceptance(w, from, &o) >= 0 {
            self.seal(w, from, &o);
            self.record_to(
                "branch",
                format!("{} accepted {text}", REGIONS[to]),
                None,
                &[from],
            );
        } else {
            self.whisper(
                "branch",
                format!("{} declined {text}", REGIONS[to]),
                None,
                &[from],
            );
        }
        Ok(())
    }
    /// The receiver accepts or declines. An accepted deal must still be possible.
    pub(crate) fn answer(&mut self, w: &World, id: u32, accept: bool) -> Result<(), String> {
        let r = self.region;
        let k = self
            .diplomacy
            .proposals
            .iter()
            .position(|p| p.id == id && p.offer.to == r)
            .ok_or("This proposal is no longer open")?;
        let p = self.diplomacy.proposals[k].clone();
        let text = self.summary(w, p.from, &p.offer);
        if accept {
            self.offer_check(w, p.from, &p.offer)?;
            self.diplomacy.proposals.remove(k);
            self.seal(w, p.from, &p.offer);
            self.record_to(
                "branch",
                format!("{} accepted {text}", REGIONS[r]),
                None,
                &[p.from, r],
            );
        } else {
            self.diplomacy.proposals.remove(k);
            if !p.offer.passage.is_empty() {
                self.diplomacy.requests[p.from][r] = self.now + 1440;
            }
            self.whisper(
                "branch",
                format!("{} declined {text}", REGIONS[r]),
                None,
                &[p.from, r],
            );
        }
        Ok(())
    }
    pub(crate) fn retract(&mut self, id: u32) -> Result<(), String> {
        let r = self.region;
        let k = self
            .diplomacy
            .proposals
            .iter()
            .position(|p| p.id == id && p.from == r)
            .ok_or("This proposal is no longer open")?;
        let p = self.diplomacy.proposals.remove(k);
        self.whisper(
            "branch",
            format!("{} withdrew a proposal", REGIONS[r]),
            None,
            &[r, p.offer.to],
        );
        Ok(())
    }
    /// Unanswered proposals lapse after a day.
    pub(crate) fn expire_proposals(&mut self) {
        let now = self.now;
        if self.diplomacy.proposals.iter().all(|p| p.until > now) {
            return;
        }
        for p in std::mem::take(&mut self.diplomacy.proposals) {
            if p.until > now {
                self.diplomacy.proposals.push(p)
            } else {
                self.whisper(
                    "clock",
                    format!(
                        "A proposal from {} to {} expired",
                        REGIONS[p.from], REGIONS[p.offer.to]
                    ),
                    None,
                    &[p.from, p.offer.to],
                )
            }
        }
    }
    /// Midnight: treaties and truces lapse, and reputation drifts back toward 50.
    pub(crate) fn review_bonds(&mut self) {
        let now = self.now;
        self.diplomacy.truces.retain(|t| t.until > now);
        for x in std::mem::take(&mut self.diplomacy.bonds) {
            if x.until > now {
                self.diplomacy.bonds.push(x)
            } else {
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
                )
            }
        }
        for v in &mut self.diplomacy.trust {
            *v += (TRUST - *v).signum();
        }
    }
    /// Leave an alliance or close the borders before the treaty lapses.
    pub(crate) fn break_bond(&mut self, b: usize, kind: Accord) {
        let a = self.region;
        let (lo, hi) = pair(a, b);
        self.diplomacy
            .bonds
            .retain(|x| !(x.a == lo && x.b == hi && x.kind == kind));
        let (opinion, trust) = match kind {
            Accord::Alliance => (-25, -10),
            _ => (-5, 0),
        };
        self.diplomacy.adjust(b, a, opinion);
        self.diplomacy.shift_trust(a, trust);
        self.record_to(
            "branch",
            format!(
                "{} ended its {} with {}",
                REGIONS[a],
                kind.title().to_lowercase(),
                REGIONS[b]
            ),
            None,
            &[a, b],
        );
    }
    pub(crate) fn check_treaties(&self, w: &World) -> Result<(), String> {
        let d = &self.diplomacy;
        let bad_pair = |a: usize, b: usize| a >= 20 || b >= 20 || a == b;
        if d.wars.iter().enumerate().any(|(i, x)| {
            bad_pair(x.attacker, x.defender)
                || !(-100..=100).contains(&x.score)
                || d.wars[..i]
                    .iter()
                    .any(|y| y.involves(x.attacker, x.defender))
        }) || d.truces.iter().any(|t| t.a >= t.b || t.b >= 20)
            || d.bonds.iter().enumerate().any(|(i, x)| {
                x.a >= x.b
                    || x.b >= 20
                    || d.bonds[..i]
                        .iter()
                        .any(|y| (y.a, y.b, y.kind) == (x.a, x.b, x.kind))
            })
            || d.trust.iter().any(|v| !(0..=100).contains(v))
            || d.proposals.iter().any(|p| {
                bad_pair(p.from, p.offer.to)
                    || p.id >= d.next_proposal
                    || p.offer.passage.iter().any(|&a| a >= w.areas.len())
                    || p.offer
                        .give
                        .iter()
                        .chain(&p.offer.take)
                        .any(|t| matches!(t, Term::Province(i) if *i >= self.provinces.len()))
            })
        {
            return Err("Invalid treaties".into());
        }
        Ok(())
    }
}

impl Policy {
    /// Leaving a treaty early.
    pub fn breaks(self) -> Option<Accord> {
        match self {
            Self::Break(k) => Some(k),
            _ => None,
        }
    }
}
