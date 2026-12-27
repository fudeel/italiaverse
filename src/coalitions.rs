//! Player-managed coalitions. The first member leads. Departures promote the next member.
use crate::{game::Game, geo::REGIONS, network::Result, neutrality::Loss};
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
            return Err(t!("coalitions.only_active_players_can").into());
        }
        let id = match action {
            Create {
                name,
                charter,
                open,
            } => {
                let name = name.trim().to_owned();
                if self.membership(r).is_some() {
                    return Err(t!("coalitions.leave_current_coalition_first").into());
                }
                if name.is_empty() || !plain(&name, 32) || !plain(&charter, 140) {
                    return Err(t!("coalitions.use_short_name_plain").into());
                }
                if self
                    .network
                    .coalitions
                    .iter()
                    .any(|c| c.name.to_lowercase() == name.to_lowercase())
                {
                    return Err(t!("coalitions.coalition_name_taken").into());
                }
                self.remove_membership(r);
                let id = self.network.key();
                self.record("flag", t!("coalitions.founded", REGIONS[r], name), None);
                self.network.coalitions.push(Coalition {
                    id,
                    name,
                    charter,
                    open,
                    members: vec![r],
                    applications: vec![],
                    invites: vec![],
                });
                self.lose_neutrality(r, Loss::Coalition);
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
            .ok_or(t!("coalitions.coalition_no_longer_active"))?;
        let c = &self.network.coalitions[idx];
        let leader = c.members[0];
        let name = c.name.clone();
        let candidate = match action {
            Invite(_, b) | Review(_, b, _) | Remove(_, b) => {
                if r != leader || b >= 20 || b == r {
                    return Err(t!("coalitions.choose_another_player_as").into());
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
                return Err(t!("coalitions.coalitions_limited_five_players").into());
            }
            if !self.human(candidate)
                || !self.active_region(candidate)
                || self.membership(candidate).is_some()
            {
                return Err(t!("coalitions.choose_independent_player").into());
            }
            if c.members
                .iter()
                .any(|&b| self.diplomacy.at_war(b, candidate))
            {
                return Err(t!("coalitions.make_peace_before_joining").into());
            }
        }
        let c = &mut self.network.coalitions[idx];
        let who = REGIONS[candidate];
        let mut message = match action {
            Apply(_) if c.open && !c.applications.contains(&r) && !c.invites.contains(&r) => {
                c.applications.push(r);
                t!("coalitions.applied", who, name)
            }
            Invite(..)
                if !c.invites.contains(&candidate) && !c.applications.contains(&candidate) =>
            {
                c.invites.push(candidate);
                t!("coalitions.invited", who, name)
            }
            Withdraw(_) if c.applications.contains(&r) => {
                c.applications.retain(|&b| b != r);
                t!("coalitions.withdrew", who, name)
            }
            Respond(_, _) if c.invites.contains(&r) => {
                c.invites.retain(|&b| b != r);
                t!("coalitions.declined", who, name)
            }
            Review(..) if c.applications.contains(&candidate) => {
                c.applications.retain(|&b| b != candidate);
                t!("coalitions.refused", who, name)
            }
            Leave(_) | Remove(..) if c.members.contains(&candidate) => {
                self.remove_membership(candidate);
                t!("coalitions.left", who, name)
            }
            _ => return Err(t!("coalitions.coalition_action_unavailable").into()),
        };
        if matches!(action, Review(_, _, true) | Respond(_, true)) {
            message = t!("coalitions.joined", who, name);
            self.remove_membership(candidate);
            let c = &mut self.network.coalitions[idx];
            c.members.push(candidate);
            if c.members.len() == 5 {
                c.invites.clear();
                c.applications.clear()
            }
            self.lose_neutrality(candidate, Loss::Coalition)
        }
        self.whisper("flag", message, None, &[leader, candidate]);
        Ok(())
    }
}
