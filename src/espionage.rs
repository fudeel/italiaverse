//! Province-specific missions and private, time-limited field reports.
use crate::{
    catalog::{TREE, item},
    game::Game,
    geo::World,
};
use serde::{Deserialize, Serialize};
pub const WINDOW: i64 = 1440;
pub const SUPPORT: u32 = 10;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Operation {
    Secrets,
    Recon,
    Sabotage,
    Influence,
}
impl Operation {
    pub fn id(self) -> &'static str {
        match self {
            Self::Secrets => "spy_secrets",
            Self::Recon => "spy_recon",
            Self::Sabotage => "spy_sabotage",
            Self::Influence => "spy_influence",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Secrets => "Steal secrets",
            Self::Recon => "Scout troops",
            Self::Sabotage => "Sabotage infrastructure",
            Self::Influence => "Support propaganda",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Assignment {
    pub region: usize,
    pub target: usize,
    pub owner: usize,
    pub op: Operation,
    pub end: i64,
    pub report: Option<String>,
}
impl Game {
    pub fn intel(&self, region: usize, province: usize, op: Operation) -> bool {
        self.network.spies.iter().any(|a| {
            a.region == region
                && a.target == province
                && a.op == op
                && a.report.is_some()
                && a.end > self.now
        })
    }
    pub fn spy_check(&self, i: usize, op: Operation) -> Result<(), String> {
        let p = self.provinces.get(i).ok_or("Unknown target")?;
        let r = self.region;
        if !self.active_region(r) || p.owner == r || self.partners(r, p.owner) {
            return Err("Choose a foreign province outside your coalition".into());
        }
        if self
            .network
            .spies
            .iter()
            .any(|a| a.region == r && a.target == i && (a.report.is_none() || a.op == op))
        {
            return Err("Assignment already active".into());
        }
        if op == Operation::Sabotage && self.camps[i].disrupted_until > self.now {
            return Err("Repairs in progress".into());
        }
        let price = item(op.id());
        if self.regions[r].gold < price.gold || self.regions[r].power < price.power {
            return Err("Insufficient funds or influence".into());
        }
        Ok(())
    }
    pub fn send_spy(&mut self, w: &World, i: usize, op: Operation) -> Result<(), String> {
        self.spy_check(i, op)?;
        let p = item(op.id());
        self.pay(p.cost())?;
        let r = self.region;
        self.network.spies.push(Assignment {
            region: r,
            target: i,
            owner: self.provinces[i].owner,
            op,
            end: self.now + p.minutes,
            report: None,
        });
        self.whisper(
            "search",
            format!("Spy sent to {} · {}", w.places[i].city(), op.title()),
            Some(i),
            &[r],
        );
        Ok(())
    }
    pub(crate) fn finish_spies(&mut self, w: &World) {
        for c in &mut self.camps {
            if c.disrupted_until <= self.now {
                c.disrupted_until = 0;
            }
        }
        for mut m in std::mem::take(&mut self.network.spies) {
            if m.end > self.now {
                self.network.spies.push(m);
                continue;
            }
            if m.report.is_some() {
                continue;
            }
            let (r, i, b) = (m.region, m.target, m.owner);
            let name = w.places[i].city();
            if self.provinces[i].owner != b || !self.active_region(r) || self.partners(r, b) {
                self.whisper(
                    "search",
                    format!("Spy recalled from {name} after a change of control or alliance"),
                    Some(i),
                    &[r],
                );
                continue;
            }
            let report = match m.op {
                Operation::Secrets => {
                    let d = &self.network.regions[b];
                    let tech = TREE
                        .iter()
                        .filter(|t| d.completed.contains(&t.id))
                        .map(|t| t.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let traps = self
                        .network
                        .nodes
                        .iter()
                        .filter(|(_, n)| n.province == i && n.trap)
                        .map(|(a, _)| format!("#{a}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "Research Lv {} · {} · {} tokens · {} oil · {} iron · Traps {}",
                        d.level(),
                        if tech.is_empty() {
                            "No projects completed"
                        } else {
                            &tech
                        },
                        d.tokens,
                        d.reserve[3],
                        d.reserve[4],
                        if traps.is_empty() { "none" } else { &traps }
                    )
                }
                Operation::Recon => {
                    let [inf, armor, art] = self.camps[i].army;
                    let units = self
                        .network
                        .nodes
                        .iter()
                        .filter(|(_, n)| n.province == i && n.army != [0; 3])
                        .map(|(a, n)| {
                            format!(
                                "#{a} · {} infantry, {} armor, {} artillery",
                                n.army[0], n.army[1], n.army[2]
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" / ");
                    format!(
                        "City · {inf} infantry, {armor} armor, {art} artillery. Roads · {}",
                        if units.is_empty() {
                            "No troops stationed"
                        } else {
                            &units
                        }
                    )
                }
                Operation::Sabotage => {
                    self.camps[i].disrupted_until = self.now + WINDOW;
                    self.whisper("alert",format!("Sabotage in {name}. Local production and fortifications offline for 24h."),Some(i),&[b]);
                    "Local production and fortifications disabled for 24h.".into()
                }
                Operation::Influence => {
                    format!("Propaganda arriving here gains +{SUPPORT} support for 24h.")
                }
            };
            self.whisper(
                "search",
                format!("{name} · {} · {report}", m.op.title()),
                Some(i),
                &[r],
            );
            m.report = Some(report);
            m.end = self.now + WINDOW;
            self.network.spies.push(m);
        }
    }
}
