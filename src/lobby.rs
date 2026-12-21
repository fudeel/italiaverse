//! Seats for online play. Each player commands one region. A region without a player is
//! run by the AI, which answers deals and passage requests at once. Every player receives
//! the shared world but only the events and proposals meant for them.
use crate::{
    game::Game,
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};

pub const MAX_NAME: usize = 20;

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
    pub fn human(&self, r: usize) -> bool {
        self.players.iter().any(|s| s.region == r)
    }
    pub fn player(&self, r: usize) -> Option<&Seat> {
        self.players.iter().find(|s| s.region == r)
    }
    /// Take command of a free region.
    pub fn seat(&mut self, region: usize, name: &str, host: bool) -> Result<(), String> {
        if region >= 20 {
            return Err("Unknown region".into());
        }
        if !valid_name(name) {
            return Err(format!(
                "Use 1 to {MAX_NAME} letters, digits, spaces, dots or dashes"
            ));
        }
        if !self.active_region(region) {
            return Err(format!("{} holds no province", REGIONS[region]));
        }
        if self.human(region) {
            return Err(format!("{} already has a player", REGIONS[region]));
        }
        self.players.push(Seat {
            region,
            name: name.trim().to_owned(),
            host,
            online: false,
        });
        self.record_to(
            "flag",
            format!("{} took command of {}", name.trim(), REGIONS[region]),
            None,
            &[region],
        );
        Ok(())
    }
    pub fn unseat(&mut self, region: usize) {
        self.players.retain(|s| s.region != region);
    }
    /// The world as one player may see it: its own events and proposals, and no enemy forces
    /// or works in the fog.
    pub fn view(&self, w: &World, r: usize) -> Game {
        let mut g = self.clone();
        g.region = r;
        self.fog(w, &mut g, r);
        g.log.retain(|e| e.visible(r));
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
