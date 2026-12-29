//! Wars, truces, treaties and deals, after Europa Universalis and Civilization VI.
//!
//! A war starts with a casus belli or as a surprise. Allies bound by a defensive alliance
//! join the defender. Battles and captures move the war score, and peace is a deal like any
//! other: the loser usually pays in gold, tribute or provinces, then a truce follows.
//! Deals between two players wait for the other side to answer. An AI government answers at
//! once from a list of reasons that the client shows before the deal is sent.
//! A deal for a player costs gold and can carry a few words that only the two of them read.
use crate::{
    camp::Army,
    catalog::item,
    diplomacy::{CLOSED, Diplomacy, ENEMY, FRIEND, Policy},
    game::{Game, MAX_FUNDS, Mission, number},
    geo::{REGIONS, World},
    passage::{MAX_PASSAGE, PASSAGE_DAYS, Passage},
    treasury::{MAX_TRIBUTE, TRIBUTE_DAYS, Tribute},
};
use serde::{Deserialize, Serialize};

/// Open borders and non-aggression last this many days. Alliances last until broken.
pub const ACCORD_DAYS: i64 = 10;
pub const TRUCE_DAYS: i64 = 5;
/// A player has a day to answer a proposal.
pub const PROPOSAL_MINUTES: i64 = 1440;
pub const MAX_TERMS: usize = 8;
/// Characters of the words that go with a deal.
pub const MAX_NOTE: usize = 300;
/// War score for a won battle and for a captured province.
pub const BATTLE_SCORE: i16 = 10;
pub const CAPTURE_SCORE: i16 = 25;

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
            Self::Surprise => t!("treaty.surprise_war"),
            Self::Reconquest => t!("treaty.reconquest"),
            Self::Defense => t!("treaty.defense_ally"),
            Self::Embargo => t!("treaty.retaliation"),
            Self::Rivalry => t!("treaty.rivalry"),
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Surprise => t!("treaty.no_casus_belli_their"),
            Self::Reconquest => t!("treaty.they_hold_provinces_region"),
            Self::Defense => t!("treaty.they_at_war_ally"),
            Self::Embargo => t!("treaty.they_imposed_embargo_you"),
            Self::Rivalry => t!("treaty.both_opinions_at_50"),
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
    pub fn concerns(&self, r: usize) -> bool {
        self.attacker == r || self.defender == r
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
            Self::Access => t!("treaty.open_borders"),
            Self::NonAggression => t!("treaty.non_aggression_pact"),
            Self::Alliance => t!("treaty.defensive_alliance"),
        }
    }
    /// The same inside a sentence.
    pub fn lower(self) -> String {
        t!("word.lower", self.title())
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
            Self::Peace => t!("treaty.peace_treaty"),
            Self::Pact => t!("treaty.trade_pact"),
            Self::Access => t!("treaty.open_borders"),
            Self::NonAggression => t!("treaty.non_aggression_pact"),
            Self::Alliance => t!("treaty.defensive_alliance"),
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Peace => t!("treaty.end_war_5_day"),
            Self::Pact => t!("treaty.no_duties_12_gold"),
            Self::Access => t!("treaty.troops_cargo_cross_both"),
            Self::NonAggression => t!("treaty.neither_side_may_declare"),
            Self::Alliance => t!("treaty.each_joins_others_defensive"),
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
    /// Local areas of the receiver the proposer's troops and cargo may cross.
    #[serde(default)]
    pub passage: Vec<usize>,
    /// A few words for the player who answers. They change nothing in the deal.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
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
            return Some(t!("treaty.truce_h", REGIONS[b], hours(until - self.now)));
        }
        if let Some(x) = d.bond(a, b, Accord::NonAggression) {
            return Some(t!(
                "treaty.non_aggression_pact_h",
                REGIONS[b],
                hours(x.until - self.now)
            ));
        }
        if d.allied(a, b) {
            return Some(t!("treaty.ally_leave_alliance_first", REGIONS[b]));
        }
        None
    }
    /// An attack is allowed when already at war or when war may be declared.
    pub fn hostility_check(&self, a: usize, b: usize) -> Result<(), String> {
        if self.partners(a, b) {
            return Err(t!("treaty.leave_coalition_before_attacking").into());
        }
        if self.neutral(b).is_some() {
            return Err(t!("neutrality.cannot_be_attacked", REGIONS[b]));
        }
        if self.neutral(a).is_some() {
            return Err(t!("neutrality.you_are_neutral").into());
        }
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
            return Err(t!("diplomacy.choose_another_active_government").into());
        }
        if self.diplomacy.at_war(a, b) {
            return Err(t!("treaty.already_at_war").into());
        }
        self.hostility_check(a, b)
    }
    /// Allies of the defender that join a new war against `a`.
    pub fn war_allies(&self, a: usize, b: usize) -> Vec<usize> {
        let d = &self.diplomacy;
        d.allies(b)
            .into_iter()
            .filter(|&c| {
                c != a
                    && !d.at_war(a, c)
                    && !self.partners(a, c)
                    && !d.allied(a, c)
                    && self.active_region(c)
            })
            .collect()
    }
    /// Start a war. The caller has applied the opinion changes of the declaration.
    pub(crate) fn open_war(&mut self, w: &World, a: usize, b: usize, cause: Casus) {
        if self.breaks_peace(a, b) {
            self.break_peace(a)
        }
        let joining = self.war_allies(a, b);
        let d = &mut self.diplomacy;
        d.wars.push(crate::treaty::War {
            attacker: a,
            defender: b,
            cause,
            since: self.now,
            score: 0,
        });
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
                "{} · {}",
                t!("treaty.declared_war", REGIONS[a], REGIONS[b]),
                cause.title()
            ),
            None,
            &[a, b],
        );
        for c in joining {
            self.record_to(
                "shield",
                t!(
                    "treaty.joined_war_against_defend",
                    REGIONS[c],
                    REGIONS[a],
                    REGIONS[b]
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
        let mut returning = Vec::new();
        for n in self.network.nodes.values_mut() {
            if let Some(r) = n.occupier
                && pair(r, self.provinces[n.province].owner) == (lo, hi)
            {
                returning.push((r, n.province, std::mem::take(&mut n.army)));
                n.occupier = None;
            }
        }
        for (r, i, army) in returning {
            self.retreat(r, i, army);
        }
        self.dismiss_guests(a, b);
        self.settle_guests();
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
            if o.kind == Mission::Attack && pair(o.region, o.defender.unwrap_or(owner)) == (lo, hi)
            {
                self.retreat(o.region, o.from, o.army);
            } else {
                self.orders.push(o)
            }
        }
        let _ = w;
        self.record_to(
            "flag",
            format!(
                "{} · {}",
                t!("treaty.peace_between", REGIONS[a], REGIONS[b]),
                t!("treaty.truce_days", TRUCE_DAYS)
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
        self.set_army(i, Army::default());
        if let Some(j) = home {
            self.add_army(j, army)
        }
        self.change_owner(i, to);
    }

    pub fn term_text(&self, w: &World, t: Term) -> String {
        match t {
            Term::Gold(n) => t!("treaty.gold", number(n)),
            Term::Tribute(n) => t!("treaty.gold_day_days", number(n), TRIBUTE_DAYS),
            Term::Influence(n) => t!("treaty.influence", number(n)),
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
            parts.push(t!("treaty.gives", REGIONS[from], list(&o.give)))
        }
        if !o.take.is_empty() {
            parts.push(t!("treaty.gives", REGIONS[o.to], list(&o.take)))
        }
        if !o.passage.is_empty() {
            let areas = t!("count.local_areas", o.passage.len());
            parts.push(t!("treaty.passage_through", areas))
        }
        parts.join(" · ")
    }

    /// Whether a deal can be carried out now. Players see the reason on the deal screen.
    pub fn offer_check(&self, w: &World, from: usize, o: &Offer) -> Result<(), String> {
        let to = o.to;
        let d = &self.diplomacy;
        if from >= 20 || to >= 20 || from == to || !self.active_region(to) {
            return Err(t!("diplomacy.choose_another_active_government").into());
        }
        if !self.active_region(from) {
            return Err(t!("treaty.you_hold_no_province").into());
        }
        if o.is_empty() {
            return Err(t!("treaty.add_something_deal").into());
        }
        if o.give.len() + o.take.len() > MAX_TERMS {
            return Err(t!("treaty.up_items", MAX_TERMS));
        }
        let war = d.at_war(from, to);
        let peace = o.pledges.contains(&Pledge::Peace);
        if war && !peace {
            return Err(t!("treaty.you_at_war_offer").into());
        }
        if !war && peace {
            return Err(t!("treaty.you_not_at_war").into());
        }
        // The roads of a neutral country are the same for everybody.
        let shared = [from, to].into_iter().find(|&r| {
            self.neutral(r).is_some()
                && (o.pledges.contains(&Pledge::Access) || r == to && !o.passage.is_empty())
        });
        if let Some(r) = shared {
            return Err(t!("neutrality.roads_same_for_all", REGIONS[r]));
        }
        for (i, p) in o.pledges.iter().enumerate() {
            if o.pledges[..i].contains(p) {
                return Err(t!("treaty.each_treaty_once").into());
            }
            match p {
                Pledge::Peace => {}
                Pledge::Pact if d.pact(from, to) => {
                    return Err(t!("treaty.trade_pact_already_signed").into());
                }
                Pledge::Pact if d.block(from, to).is_some() || d.mutual(from, to) < 0 => {
                    return Err(t!("treaty.trade_pact_needs_open").into());
                }
                Pledge::Alliance if d.mutual(from, to) < 0 => {
                    return Err(t!("treaty.alliance_needs_opinions_0").into());
                }
                Pledge::Access | Pledge::NonAggression | Pledge::Alliance
                    if p.accord().is_some_and(|k| d.bond(from, to, k).is_some()) =>
                {
                    return Err(t!("treaty.already_force", p.title()));
                }
                Pledge::Access if d.block(from, to).is_some() => {
                    return Err(t!("treaty.relations_closed").into());
                }
                _ => {}
            }
        }
        for (side, other, terms) in [(from, to, &o.give), (to, from, &o.take)] {
            let (mut gold, mut power, mut tribute, mut land) = (0, 0, 0, 0);
            for (i, &t) in terms.iter().enumerate() {
                if terms[..i].contains(&t) {
                    return Err(t!("treaty.each_item_once").into());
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
                        return Err(t!("treaty.does_not_hold_province", REGIONS[side]));
                    }
                    _ => return Err(t!("treaty.invalid_amount").into()),
                }
            }
            if gold > self.regions[side].gold {
                return Err(t!("treaty.lacks_gold", REGIONS[side]));
            }
            if power > self.regions[side].power {
                return Err(t!("treaty.lacks_influence", REGIONS[side]));
            }
            if self.regions[other].gold + gold > self.trade.gold_limit(other) {
                return Err(t!("treaty.treasury_full", REGIONS[other]));
            }
            if land > 0 && self.provinces.iter().filter(|p| p.owner == side).count() <= land {
                return Err(t!("treaty.must_keep_one_province", REGIONS[side]));
            }
        }
        if !o.passage.is_empty() {
            if o.passage.len() > MAX_PASSAGE {
                return Err(t!("passage.request_1_local_areas", MAX_PASSAGE));
            }
            if o.passage.iter().enumerate().any(|(i, &a)| {
                a >= w.areas.len()
                    || !w.land(a)
                    || o.passage[..i].contains(&a)
                    || self.area_owner(w, a) != to
            }) {
                return Err(t!("passage.choose_local_areas_held").into());
            }
            if o.passage
                .iter()
                .any(|&a| self.passage_until(w, a, from).is_some())
            {
                return Err(t!("passage.passage_already_granted").into());
            }
            if let Some(reason) = d.block(to, from) {
                return Err(t!("passage.improve_relations_first", reason));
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
        let mut f = vec![(t!("treaty.opinion_you"), d.opinion[to][from] / 2)];
        let goodwill = self.mods(from).goodwill;
        if goodwill != 0 {
            f.push((t!("treaty.good_neighbors"), goodwill))
        }
        let peace = o.pledges.contains(&Pledge::Peace);
        if !o.give.is_empty() {
            f.push((
                t!("treaty.what_you_offer"),
                self.value(&o.give, peace, true),
            ))
        }
        if !o.take.is_empty() {
            f.push((
                t!("treaty.what_you_ask"),
                -self.value(&o.take, peace, false),
            ))
        }
        let troops = |r: usize| self.garrisons(r);
        let strength = ((troops(from) - troops(to)) * 20 / troops(to).max(1)).clamp(-20, 20) as i16;
        for &p in &o.pledges {
            match p {
                Pledge::Peace => {
                    let war = d.war(from, to);
                    let score = war.map_or(0, |x| x.score_for(from));
                    let days = war.map_or(0, |x| (self.now - x.since) / 1440);
                    f.push((t!("treaty.war_score"), score));
                    f.push((t!("treaty.war_weariness"), (days * 4).min(30) as i16));
                    f.push((t!("treaty.wants_fight"), -10));
                }
                Pledge::Pact => f.push((
                    t!("treaty.trade_pact"),
                    if d.mutual(from, to) >= FRIEND {
                        10
                    } else {
                        -40
                    },
                )),
                Pledge::Access => f.push((
                    t!("treaty.open_borders"),
                    if d.opinion[to][from] >= 0 { 5 } else { -15 },
                )),
                Pledge::NonAggression => f.push((t!("treaty.army"), strength.max(0) + 5)),
                Pledge::Alliance => {
                    f.push((t!("treaty.alliance_commitment"), -30));
                    let common = (0..20).any(|c| {
                        c != from
                            && c != to
                            && (d.at_war(c, to) || d.opinion[to][c] <= ENEMY)
                            && (d.at_war(c, from) || d.opinion[from][c] <= ENEMY)
                    });
                    if common {
                        f.push((t!("treaty.common_enemy"), 25))
                    }
                    if d.mutual(from, to) < FRIEND {
                        f.push((t!("treaty.not_close_friends"), -20))
                    }
                }
            }
        }
        if !o.passage.is_empty() {
            f.push((
                t!("treaty.passage"),
                -crate::passage::AREA_PENALTY * o.passage.len() as i16,
            ))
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
        // Whoever helps from now on is not neutral any longer.
        for (r, why) in [from, to].map(|r| (r, self.deal_breaks_neutrality(r, from, o))) {
            if let Some(why) = why {
                self.lose_neutrality(r, why)
            }
        }
        // Peace first, so besiegers go home before any province changes hands.
        let accord_end = (self.now / 1440 + 1 + ACCORD_DAYS) * 1440;
        for &p in &o.pledges {
            let (a, b) = pair(from, to);
            match p {
                Pledge::Peace => self.make_peace(w, from, to),
                Pledge::Pact => {
                    self.diplomacy.pacts.push((a, b));
                    self.adjust_opinion(from, to, 5);
                    self.adjust_opinion(to, from, 5);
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
                    self.adjust_opinion(from, to, warmth);
                    self.adjust_opinion(to, from, warmth);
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
            self.unlock(w, &o.passage, from);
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
            self.adjust_opinion(to, from, 5);
        }
        self.review_ties();
    }
    /// Gold for sending a deal, whatever the answer. Computer governments listen for free.
    pub fn proposal_cost(&self, to: usize) -> i64 {
        if self.human(to) { item("deal").gold } else { 0 }
    }
    /// Whether the commanding region can send this deal now. The screen shows the reason.
    pub fn proposal_check(&self, w: &World, o: &Offer) -> Result<(), String> {
        let from = self.region;
        self.offer_check(w, from, o)?;
        if self.human(o.to) && self.diplomacy.pending(from, o.to).is_some() {
            return Err(t!("passage.wait_their_answer_last").into());
        }
        // The gold in the deal has to be there after the price is paid.
        let offered: i64 = o
            .give
            .iter()
            .map(|t| if let Term::Gold(n) = t { *n } else { 0 })
            .sum();
        let cost = self.proposal_cost(o.to);
        if self.regions[from].gold < offered + cost {
            return Err(t!("treaty.keep_gold_send", number(cost)));
        }
        Ok(())
    }
    /// Pay for a deal and send it with its words.
    pub(crate) fn propose(&mut self, w: &World, mut o: Offer) -> Result<(), String> {
        o.note = if self.human(o.to) {
            crate::messages::tidy(&o.note, MAX_NOTE)?
        } else {
            String::new()
        };
        self.proposal_check(w, &o)?;
        self.pay((self.proposal_cost(o.to), 0))?;
        self.submit(w, o)
    }
    /// Put a checked deal before the other side. A player answers later. An AI government
    /// answers now.
    pub(crate) fn submit(&mut self, w: &World, o: Offer) -> Result<(), String> {
        let from = self.region;
        let to = o.to;
        let text = self.summary(w, from, &o);
        if self.human(to) {
            let id = self.diplomacy.next_proposal;
            self.diplomacy.next_proposal = id
                .checked_add(1)
                .ok_or(t!("treaty.proposal_limit_reached"))?;
            self.diplomacy.proposals.push(Proposal {
                id,
                from,
                offer: o,
                at: self.now,
                until: self.now + PROPOSAL_MINUTES,
            });
            self.whisper(
                "scroll",
                t!("treaty.proposes", REGIONS[from], text),
                None,
                &[from, to],
            );
            return Ok(());
        }
        if self.acceptance(w, from, &o) >= 0 {
            self.seal(w, from, &o);
            self.record_to(
                "branch",
                t!("treaty.accepted", REGIONS[to], text),
                None,
                &[from],
            );
        } else {
            self.whisper(
                "branch",
                t!("treaty.declined", REGIONS[to], text),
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
            .ok_or(t!("treaty.proposal_no_longer_open"))?;
        let p = self.diplomacy.proposals[k].clone();
        let text = self.summary(w, p.from, &p.offer);
        if accept {
            self.offer_check(w, p.from, &p.offer)?;
            self.diplomacy.proposals.remove(k);
            self.seal(w, p.from, &p.offer);
            self.record_to(
                "branch",
                t!("treaty.accepted", REGIONS[r], text),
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
                t!("treaty.declined", REGIONS[r], text),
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
            .ok_or(t!("treaty.proposal_no_longer_open"))?;
        let p = self.diplomacy.proposals.remove(k);
        self.whisper(
            "branch",
            t!("treaty.withdrew_proposal", REGIONS[r]),
            None,
            &[r, p.offer.to],
        );
        Ok(())
    }
    /// The words of open deals go with the player who wrote or received them.
    pub(crate) fn forget_notes(&mut self, r: usize) {
        for p in &mut self.diplomacy.proposals {
            if p.from == r || p.offer.to == r {
                p.offer.note.clear()
            }
        }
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
                    t!(
                        "treaty.proposal_from_expired",
                        REGIONS[p.from],
                        REGIONS[p.offer.to]
                    ),
                    None,
                    &[p.from, p.offer.to],
                )
            }
        }
    }
    /// Midnight: treaties and truces lapse.
    pub(crate) fn review_bonds(&mut self) {
        let now = self.now;
        self.diplomacy.truces.retain(|t| t.until > now);
        for x in std::mem::take(&mut self.diplomacy.bonds) {
            if x.until > now {
                self.diplomacy.bonds.push(x)
            } else {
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
                )
            }
        }
    }
    /// Leave an alliance or close the borders before the treaty lapses.
    pub(crate) fn break_bond(&mut self, b: usize, kind: Accord) {
        let a = self.region;
        let (lo, hi) = pair(a, b);
        self.diplomacy
            .bonds
            .retain(|x| !(x.a == lo && x.b == hi && x.kind == kind));
        let opinion = match kind {
            Accord::Alliance => -25,
            _ => -5,
        };
        self.adjust_opinion(b, a, opinion);
        self.record_to(
            "branch",
            t!("treaty.ended_its", REGIONS[a], kind.lower(), REGIONS[b]),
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
            || d.proposals.iter().any(|p| {
                bad_pair(p.from, p.offer.to)
                    || p.id >= d.next_proposal
                    || p.offer.note.chars().count() > MAX_NOTE
                    || p.offer
                        .passage
                        .iter()
                        .any(|&a| a >= w.areas.len() || !w.land(a))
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
