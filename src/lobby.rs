//! Seats for online play. Each player commands one region. A region without a player is
//! run by the AI, which answers deals and passage requests at once. Every player receives
//! the shared world but only the events and proposals meant for them.
use crate::{camp::Army, espionage::Focus, game::Game, geo::REGIONS, language::Language};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub const MAX_NAME: usize = 20;
/// The name of a player who deleted their account. It shows in the language of the reader.
pub const FORMER: &str = "Former player";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Seat {
    pub region: usize,
    pub name: String,
    /// The player at the host machine, who also controls the clock and the admin tools.
    #[serde(default)]
    pub host: bool,
    /// Set by the host for each view: the player polled in the last few seconds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub online: bool,
}

/// Names appear in other players' interfaces, so only plain characters are allowed.
pub fn valid_name(s: &str) -> bool {
    let n = s.chars().count();
    (1..=MAX_NAME).contains(&n)
        && !s.trim().is_empty()
        && s.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c))
}

impl Game {
    /// Put the events, the reports and the names into the language of whoever reads them.
    pub fn read(&mut self, language: &Language) {
        let events = self.log.iter_mut().map(|e| &mut e.message);
        let reports = self.network.spies.iter_mut();
        for text in events.chain(reports.filter_map(|s| s.report.as_mut())) {
            if let Cow::Owned(read) = language.read(text) {
                *text = read
            }
        }
        for seat in self.players.iter_mut().filter(|s| s.name == FORMER) {
            seat.name = language.word("lobby.former_player").into()
        }
    }
    pub fn human(&self, r: usize) -> bool {
        self.players.iter().any(|s| s.region == r)
    }
    pub fn player(&self, r: usize) -> Option<&Seat> {
        self.players.iter().find(|s| s.region == r)
    }
    /// Take command of a free region.
    pub fn seat(&mut self, region: usize, name: &str, host: bool) -> Result<(), String> {
        if region >= 20 {
            return Err(t!("game.unknown_region").into());
        }
        if !valid_name(name) {
            return Err(t!("lobby.use_1_letters_digits", MAX_NAME));
        }
        if !self.active_region(region) {
            return Err(t!("lobby.holds_no_province", REGIONS[region]));
        }
        if self.human(region) {
            return Err(t!("lobby.already_has_player", REGIONS[region]));
        }
        self.players.push(Seat {
            region,
            name: name.trim().to_owned(),
            host,
            online: false,
        });
        self.record_to(
            "flag",
            t!("lobby.took_command", name.trim(), REGIONS[region]),
            None,
            &[region],
        );
        Ok(())
    }
    /// Take the name of a player who leaves out of the news.
    pub fn forget_name(&mut self, region: usize) {
        let Some(name) = self.player(region).map(|s| s.name.clone()) else {
            return;
        };
        let news = |name: &str| t!("lobby.took_command", name, REGIONS[region]);
        let (old, new) = (news(&name), news(t!("lobby.former_player")));
        for e in self.log.iter_mut().filter(|e| e.message == old) {
            e.message.clone_from(&new)
        }
    }
    pub fn unseat(&mut self, region: usize) {
        self.forget_name(region);
        self.players.retain(|s| s.region != region);
        self.forget_messages(region);
        self.leave_market(region);
        self.remove_membership(region);
        // The computer keeps no neutrality. The next player may choose it again.
        self.neutrals
            .retain(|n| n.region != region || n.lost.is_some());
        self.network.spies.retain(|m| m.region != region);
        self.network.agents.retain(|a| a.region != region);
        for p in self.provinces.iter_mut().filter(|p| p.owner == region) {
            p.border = Default::default()
        }
        for n in self
            .network
            .nodes
            .values_mut()
            .filter(|n| n.occupier == Some(region))
        {
            n.army = Army::default();
            n.occupier = None;
        }
        self.network.guests.retain(|g| g.region != region);
        self.settle_guests()
    }
    /// The world as one player may know it. `look` also leaves out what is out of sight.
    pub fn view(&self, r: usize) -> Game {
        let mut g = self.clone();
        g.region = r;
        g.log.retain(|e| e.visible(r));
        // Where the troops of others go next is their secret.
        for o in g.orders.iter_mut().filter(|o| o.region != r) {
            o.then.clear()
        }
        for s in g.sieges.iter_mut().filter(|s| s.region != r) {
            s.then.clear()
        }
        g.messages.retain(|m| m.involves(r));
        g.network.spies.retain(|v| v.region == r);
        g.network.agents.retain(|a| a.region == r);
        g.network.cipher = 0;
        for (owner, d) in g.network.regions.iter_mut().enumerate() {
            if owner != r {
                if !self.knows_research(r, owner) {
                    d.tokens = 0;
                    d.invested = 0;
                    d.project = None;
                    d.completed.clear();
                }
                if !self.books_open(r, owner) {
                    d.reserve = [0; 8]
                }
                d.funding.clear();
                d.masked_watch = Some(self.watch(owner));
                d.spies = 0;
                d.recruits.clear();
            }
        }
        for c in &mut g.network.coalitions {
            if c.members[0] != r {
                c.invites.retain(|&b| b == r);
                c.applications.retain(|&b| b == r)
            }
        }
        let c = &mut g.network.commerce;
        c.listings
            .retain(|l| l.owner == r || self.sees_listing(r, l));
        c.loads.retain(|l| l.sender == r || l.terms.receiver == r);
        for l in c.loads.iter_mut().filter(|l| l.sender != r) {
            l.trucks = 0
        }
        for (i, c) in g.camps.iter_mut().enumerate() {
            let owner = g.provinces[i].owner;
            if owner != r && self.insight(i, r) != crate::sight::View::Troops {
                // With the guests who would fight this player beside it.
                // The penalty of its holder comes later and is not theirs.
                let backing = self.backing(i, r, self.now);
                let garrison = self
                    .garrison(i)
                    .with(backing.tired(100 * 100 / self.vigor(owner, self.now)));
                c.masked_defense = Some(garrison.total());
                c.masked_vehicles = Some(garrison.vehicles);
                c.army = Army::default();
                c.post = None;
            }
            // Who works where tells what a province makes in a day.
            if !self.books_open(r, owner) {
                c.assigned = [0; 4];
                c.fishing = 0;
                c.product = None;
                c.product_from = 0;
            }
        }
        for (i, p) in g.provinces.iter_mut().enumerate() {
            // Whoever knows why people are happy knows how they live, too.
            let mood = self.knows_mood(r, i);
            let needs = self.provinces[i].needs(i, self.scale);
            p.cover_up(needs, !mood, !mood && !self.books_open(r, p.owner))
        }
        let known = |i: usize| {
            self.provinces[i].owner == r || self.insight(i, r) == crate::sight::View::Troops
        };
        g.network
            .guests
            .retain(|v| v.region == r || known(v.province));
        g.hide_harbors(r, |i| self.insight(i, r) == crate::sight::View::Troops);
        for n in g.network.nodes.values_mut() {
            if g.provinces[n.province].owner != r {
                if !self.watches(r, n.province, Focus::Region) {
                    n.trap = false;
                }
                if n.occupier != Some(r) && !self.watches(r, n.province, Focus::Troops) {
                    n.army = Army::default();
                }
                n.stock = [0; 8];
                n.trucks = 0;
                n.job = None;
            }
        }
        g.diplomacy
            .proposals
            .retain(|p| p.from == r || p.offer.to == r);
        g
    }
    pub(crate) fn check_players(&self) -> Result<(), String> {
        if self.players.iter().enumerate().any(|(i, s)| {
            s.region >= 20
                || !valid_name(&s.name)
                || self.players[..i].iter().any(|t| t.region == s.region)
        }) {
            return Err("Invalid players".into());
        }
        Ok(())
    }
}
