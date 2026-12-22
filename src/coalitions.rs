//! Player-managed coalitions. The first member leads. Departures promote the next member.
use crate::{game::Game, geo::REGIONS, network::Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Coalition {
    pub id: u32,
    pub name: String,
    pub charter: String,
    pub open: bool,
    pub members: Vec<usize>,
    pub invites: Vec<usize>,
    pub applications: Vec<usize>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Create {
        name: String,
        charter: String,
        open: bool,
    },
    Apply(u32),
    Invite(u32, usize),
    Respond(u32, bool),
    Review(u32, usize, bool),
    Leave(u32),
    Remove(u32, usize),
    Withdraw(u32),
}
fn plain(s: &str, n: usize) -> bool {
    s.chars().count() <= n
        && s.chars()
            .all(|c| c.is_alphanumeric() || " .,!_?-".contains(c))
}
impl Game {
    pub fn membership(&self, r: usize) -> Option<&Coalition> {
        self.network
            .coalitions
            .iter()
            .find(|c| c.members.contains(&r))
    }
    pub fn partners(&self, a: usize, b: usize) -> bool {
        a != b && self.membership(a).is_some_and(|c| c.members.contains(&b))
    }
    pub(crate) fn remove_membership(&mut self, r: usize) {
        for c in &mut self.network.coalitions {
            c.members.retain(|&v| v != r);
            c.invites.retain(|&v| v != r);
            c.applications.retain(|&v| v != r);
        }
        self.network.coalitions.retain(|c| !c.members.is_empty());
    }
    pub fn coalition_order(&mut self, action: Action) -> Result {
        use Action::*;
        let r = self.region;
        if !self.human(r) || !self.active_region(r) {
            return Err("Only active players can manage coalitions".into());
        }
        let id = match action {
            Create {
                name,
                charter,
                open,
            } => {
                let name = name.trim().to_owned();
                if self.membership(r).is_some() {
                    return Err("Leave your current coalition first".into());
                }
                if name.is_empty() || !plain(&name, 32) || !plain(&charter, 140) {
                    return Err("Use a short name and a plain-text charter".into());
                }
                if self
                    .network
                    .coalitions
                    .iter()
                    .any(|c| c.name.to_lowercase() == name.to_lowercase())
                {
                    return Err("Coalition name taken".into());
                }
                self.remove_membership(r);
                let id = self.network.key();
                self.record("flag", format!("{} founded {name}", REGIONS[r]), None);
                self.network.coalitions.push(Coalition {
                    id,
                    name,
                    charter,
                    open,
                    members: vec![r],
                    applications: vec![],
                    invites: vec![],
                });
                return Ok(());
            }
            Apply(id)
            | Invite(id, _)
            | Respond(id, _)
            | Review(id, ..)
            | Leave(id)
            | Remove(id, _)
            | Withdraw(id) => id,
        };
        let idx = self
            .network
            .coalitions
            .iter()
            .position(|c| c.id == id)
            .ok_or("Coalition no longer active")?;
        let c = &self.network.coalitions[idx];
        let leader = c.members[0];
        let name = c.name.clone();
        let candidate = match action {
            Invite(_, b) | Review(_, b, _) | Remove(_, b) => {
                if r != leader || b >= 20 || b == r {
                    return Err("Choose another player as coalition leader".into());
                }
                b
            }
            _ => r,
        };
        if matches!(
            action,
            Apply(_) | Invite(..) | Respond(_, true) | Review(_, _, true)
        ) {
            if c.members.len() >= 5 {
                return Err("Coalitions are limited to five players".into());
            }
            if !self.human(candidate)
                || !self.active_region(candidate)
                || self.membership(candidate).is_some()
            {
                return Err("Choose an independent player".into());
            }
            if c.members
                .iter()
                .any(|&b| self.diplomacy.at_war(b, candidate))
            {
                return Err("Make peace before joining".into());
            }
        }
        let c = &mut self.network.coalitions[idx];
        let message = match action {
            Apply(_) if c.open && !c.applications.contains(&r) && !c.invites.contains(&r) => {
                c.applications.push(r);
                "applied to"
            }
            Invite(..)
                if !c.invites.contains(&candidate) && !c.applications.contains(&candidate) =>
            {
                c.invites.push(candidate);
                "was invited to"
            }
            Withdraw(_) if c.applications.contains(&r) => {
                c.applications.retain(|&b| b != r);
                "withdrew from"
            }
            Respond(_, _) if c.invites.contains(&r) => {
                c.invites.retain(|&b| b != r);
                "declined the invitation to"
            }
            Review(..) if c.applications.contains(&candidate) => {
                c.applications.retain(|&b| b != candidate);
                "was declined by"
            }
            Leave(_) | Remove(..) if c.members.contains(&candidate) => {
                self.remove_membership(candidate);
                "left"
            }
            _ => return Err("This coalition action is unavailable".into()),
        };
        let joined = matches!(action, Review(_, _, true) | Respond(_, true));
        if joined {
            self.remove_membership(candidate);
            let c = &mut self.network.coalitions[idx];
            c.members.push(candidate);
            if c.members.len() == 5 {
                c.invites.clear();
                c.applications.clear()
            }
        }
        self.whisper(
            "flag",
            format!(
                "{} {} {name}",
                REGIONS[candidate],
                if joined { "joined" } else { message }
            ),
            None,
            &[leader, candidate],
        );
        Ok(())
    }
}
