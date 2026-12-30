//! Neutral regions. A government can declare itself neutral. Nobody may attack it and it attacks
//! nobody, but it still arms, trades, spies and wins provinces over. Its roads are open to the
//! troops of everybody or closed to everybody, never only to some. Whoever helps a government
//! that is not neutral, joins forces with another one or lets a spy get caught loses the
//! neutrality for the rest of the campaign.
use crate::{
    coalitions,
    diplomacy::Policy,
    game::{Command, Game, Mission},
    geo::{REGIONS, World},
    guests::Guest,
    treaty::{Accord, Offer, Pledge},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Neutral {
    pub region: usize,
    pub since: i64,
    /// Everybody may cross its land, or nobody.
    pub open: bool,
    /// When it lost its neutrality for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<i64>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Action {
    /// Become neutral, with the roads open to everybody or to nobody.
    Declare(bool),
    Roads(bool),
    Renounce,
}
/// How a government loses its neutrality.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loss {
    Renounced,
    Coalition,
    Alliance,
    Pact,
    Aid,
    Spy,
}
impl Loss {
    /// What happened, for the news.
    pub fn reason(self) -> &'static str {
        match self {
            Self::Renounced => t!("neutrality.renounced"),
            Self::Coalition => t!("neutrality.joined_coalition"),
            Self::Alliance => t!("neutrality.made_alliance"),
            Self::Pact => t!("neutrality.signed_pact"),
            Self::Aid => t!("neutrality.gave_aid"),
            Self::Spy => t!("neutrality.spy_caught"),
        }
    }
}

impl Game {
    fn stance_of(&self, r: usize) -> Option<&Neutral> {
        self.neutrals.iter().find(|n| n.region == r)
    }
    /// The neutrality a government keeps now.
    pub fn neutral(&self, r: usize) -> Option<&Neutral> {
        self.stance_of(r).filter(|n| n.lost.is_none())
    }
    /// When a government lost its neutrality, if it ever did.
    pub fn neutrality_lost(&self, r: usize) -> Option<i64> {
        self.stance_of(r)?.lost
    }
    pub fn neutrality_check(&self, action: Action) -> Result<(), String> {
        let r = self.region;
        if !self.active_region(r) {
            return Err(t!("treaty.you_hold_no_province").into());
        }
        let now = self.neutral(r);
        match action {
            Action::Declare(_) if now.is_some() => Err(t!("neutrality.already_neutral").into()),
            Action::Declare(_) if self.neutrality_lost(r).is_some() => {
                Err(t!("neutrality.lost_for_good").into())
            }
            Action::Declare(_) if self.diplomacy.wars.iter().any(|w| w.concerns(r)) => {
                Err(t!("neutrality.make_peace_first").into())
            }
            Action::Declare(_) => {
                let dues = self.treasury.tributes.iter().find(|t| t.from == r);
                match dues.filter(|t| self.neutral(t.to).is_none()) {
                    Some(t) => Err(t!("neutrality.pays_tribute", REGIONS[t.to])),
                    None => Ok(()),
                }
            }
            _ if now.is_none() => Err(t!("neutrality.not_neutral").into()),
            Action::Roads(open) if now.is_some_and(|n| n.open == open) => {
                Err(t!("neutrality.roads_already_so").into())
            }
            _ => Ok(()),
        }
    }
    /// What a government gives up when it becomes neutral.
    pub fn neutrality_ends(&self, r: usize) -> Vec<String> {
        let d = &self.diplomacy;
        let coalition = self.membership(r).map(|c| c.name.clone());
        let bonds = d.bonds.iter().filter(|x| {
            matches!(x.kind, Accord::Alliance | Accord::Access) && (x.a == r || x.b == r)
        });
        let pacts = d.pacts.iter().filter(|&&(a, b)| {
            a == r && self.neutral(b).is_none() || b == r && self.neutral(a).is_none()
        });
        let mut guests: Vec<usize> = d
            .passage
            .iter()
            .filter(|p| p.owner == r && p.until > self.now)
            .map(|p| p.guest)
            .collect();
        guests.dedup();
        let with = |what: &str, other: usize| format!("{what} · {}", REGIONS[other]);
        coalition
            .into_iter()
            .chain(bonds.map(|x| with(x.kind.title(), x.a + x.b - r)))
            .chain(pacts.map(|&(a, b)| with(t!("treaty.trade_pact"), a + b - r)))
            .chain(
                guests
                    .into_iter()
                    .map(|g| with(t!("neutrality.passage_granted"), g)),
            )
            .collect()
    }
    pub(crate) fn neutrality(&mut self, action: Action) -> Result<(), String> {
        self.neutrality_check(action)?;
        let r = self.region;
        match action {
            Action::Declare(open) => {
                self.remove_membership(r);
                let friends: Vec<usize> = (0..REGIONS.len())
                    .filter(|&b| self.neutral(b).is_some())
                    .collect();
                let d = &mut self.diplomacy;
                d.bonds
                    .retain(|x| x.kind == Accord::NonAggression || x.a != r && x.b != r);
                d.pacts.retain(|&(a, b)| {
                    a != r && b != r || friends.contains(&a) || friends.contains(&b)
                });
                d.passage.retain(|p| p.owner != r);
                // Nobody agreed to these deals with a neutral country.
                d.proposals.retain(|p| p.from != r && p.offer.to != r);
                self.neutrals.push(Neutral {
                    region: r,
                    since: self.now,
                    open,
                    lost: None,
                });
                // Its own troops leave the friends they stood beside.
                let away = self.network.guests.extract_if(.., |g| g.region == r);
                for g in away.collect::<Vec<_>>() {
                    self.retreat(r, g.province, g.army)
                }
                self.send_home(r);
                self.close_invalid_routes();
                let msg = format!(
                    "{} · {}",
                    t!("neutrality.declared", REGIONS[r]),
                    roads(open)
                );
                self.record_to("shield", msg, None, &[r]);
            }
            Action::Roads(open) => {
                let n = self.neutrals.iter_mut().find(|n| n.region == r).unwrap();
                n.open = open;
                self.send_home(r);
                self.close_invalid_routes();
                let msg = format!("{} · {}", REGIONS[r], roads(open));
                self.record_to("shield", msg, None, &[r]);
            }
            Action::Renounce => self.lose_neutrality(r, Loss::Renounced),
        }
        Ok(())
    }
    /// Troops of others go home from the intersections they hold in a neutral country, and from
    /// all of it while its roads are closed.
    pub(crate) fn send_home(&mut self, r: usize) {
        let Some(shut) = self.neutral(r).map(|n| !n.open) else {
            return;
        };
        let mut leaving = vec![];
        for n in self.network.nodes.values_mut() {
            if self.provinces[n.province].owner == r
                && let Some(b) = n.occupier.take_if(|b| *b != r)
            {
                leaving.push((b, n.province, std::mem::take(&mut n.army)))
            }
        }
        if shut {
            let inside = |g: &mut Guest| g.region != r && self.provinces[g.province].owner == r;
            let guests = self.network.guests.extract_if(.., inside);
            leaving.extend(guests.map(|g| (g.region, g.province, g.army)))
        }
        for (b, i, army) in leaving {
            self.retreat(b, i, army)
        }
        self.settle_guests()
    }
    /// A government is neutral no longer, and never will be again.
    pub(crate) fn lose_neutrality(&mut self, r: usize, why: Loss) {
        if self.neutral(r).is_none() {
            return;
        }
        let others: Vec<usize> = (0..REGIONS.len())
            .filter(|&b| b != r && self.neutral(b).is_some())
            .collect();
        let now = self.now;
        let n = self.neutrals.iter_mut().find(|n| n.region == r).unwrap();
        n.lost = Some(now);
        // Its neutral partners keep their own neutrality, and nobody answers old deals unwarned.
        let apart =
            |a: usize, b: usize| !(a == r && others.contains(&b) || b == r && others.contains(&a));
        let d = &mut self.diplomacy;
        d.pacts.retain(|&(a, b)| apart(a, b));
        d.proposals.retain(|p| apart(p.from, p.offer.to));
        self.treasury.tributes.retain(|t| apart(t.from, t.to));
        self.close_invalid_routes();
        let msg = format!(
            "{} · {}",
            t!("neutrality.lost_event", REGIONS[r]),
            why.reason()
        );
        self.record_to("flag", msg, None, &[r]);
    }
    /// How a deal between two governments would end the neutrality of one of them.
    pub fn deal_breaks_neutrality(&self, r: usize, from: usize, o: &Offer) -> Option<Loss> {
        self.neutral(r)?;
        let (other, gives) = if r == from {
            (o.to, &o.give)
        } else {
            (from, &o.take)
        };
        if o.pledges.contains(&Pledge::Alliance) {
            return Some(Loss::Alliance);
        }
        if self.neutral(other).is_some() {
            return None;
        }
        if o.pledges.contains(&Pledge::Pact) {
            Some(Loss::Pact)
        } else {
            (!gives.is_empty()).then_some(Loss::Aid)
        }
    }
    /// How an order of the commanding region would end its neutrality. The screens warn first.
    pub fn breaks_neutrality(&self, cmd: &Command) -> Option<Loss> {
        let r = self.region;
        self.neutral(r)?;
        let helps = |b: usize| b != r && self.neutral(b).is_none();
        match cmd {
            Command::Neutrality(Action::Renounce) => Some(Loss::Renounced),
            Command::CoalitionOrder(
                coalitions::Action::Create { .. }
                | coalitions::Action::Apply(_)
                | coalitions::Action::Respond(_, true),
            ) => Some(Loss::Coalition),
            Command::Propose(o) => self.deal_breaks_neutrality(r, r, o),
            Command::Answer(id, true) => {
                let p = self.diplomacy.proposals.iter().find(|p| p.id == *id)?;
                self.deal_breaks_neutrality(r, p.from, &p.offer)
            }
            Command::ForeignPolicy(b, Policy::Visit) if helps(*b) => Some(Loss::Aid),
            Command::ForeignPolicy(b, Policy::Pact) if helps(*b) => Some(Loss::Pact),
            Command::Send { to, kind, .. } | Command::March { to, kind, .. }
                if *kind == Mission::Aid && helps(self.provinces.get(*to)?.owner) =>
            {
                Some(Loss::Aid)
            }
            _ => None,
        }
    }
    /// The neutral country that keeps the troops of all others out of a local area. Unlike other
    /// governments it lets nobody in, not even troops that march without permission.
    pub fn shut_by(&self, w: &World, a: usize) -> Option<usize> {
        let owner = self.provinces[w.areas[a].province].owner;
        let shut = w.land(a) && self.neutral(owner).is_some_and(|n| !n.open);
        shut.then_some(owner)
    }
    /// The neutral country that keeps a road closed, and why.
    pub fn neutral_block(&self, w: &World, closed: &[usize]) -> Option<(usize, String)> {
        closed.iter().find_map(|&a| {
            let owner = self.shut_by(w, a)?;
            let why = t!("neutrality.lets_nobody_through", REGIONS[owner]);
            Some((w.areas[a].province, why))
        })
    }
    /// The same for troops of a government. A neutral one keeps to open roads itself.
    pub fn neutral_wall(&self, w: &World, r: usize, closed: &[usize]) -> Option<(usize, String)> {
        if let Some(wall) = self.neutral_block(w, closed) {
            return Some(wall);
        }
        self.neutral(r)?;
        let a = closed.iter().find(|&&a| w.land(a))?;
        Some((
            w.areas[*a].province,
            t!("neutrality.no_trespass").to_owned(),
        ))
    }
    pub(crate) fn check_neutrals(&self) -> Result<(), String> {
        if self.neutrals.iter().enumerate().any(|(i, n)| {
            n.region >= REGIONS.len()
                || n.lost.is_some_and(|at| at < n.since)
                || self.neutrals[..i].iter().any(|x| x.region == n.region)
                || n.lost.is_none()
                    && (self.membership(n.region).is_some()
                        || self.diplomacy.wars.iter().any(|w| w.concerns(n.region)))
        }) {
            return Err("Invalid neutral region".into());
        }
        Ok(())
    }
}
/// Who may cross a neutral country.
pub fn roads(open: bool) -> &'static str {
    if open {
        t!("neutrality.roads_open")
    } else {
        t!("neutrality.roads_closed")
    }
}
