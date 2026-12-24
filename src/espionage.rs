//! Province-specific missions and private, time-limited field reports.
use crate::{
    camp::Army,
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
            Self::Secrets => t!("espionage.steal_secrets"),
            Self::Recon => t!("espionage.scout_troops"),
            Self::Sabotage => t!("espionage.sabotage_infrastructure"),
            Self::Influence => t!("espionage.support_propaganda"),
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
        let p = self
            .provinces
            .get(i)
            .ok_or(t!("espionage.unknown_target"))?;
        let r = self.region;
        if !self.active_region(r) || p.owner == r || self.partners(r, p.owner) {
            return Err(t!("espionage.choose_foreign_province_outside").into());
        }
        if self
            .network
            .spies
            .iter()
            .any(|a| a.region == r && a.target == i && (a.report.is_none() || a.op == op))
        {
            return Err(t!("espionage.assignment_already_active").into());
        }
        if op == Operation::Sabotage && self.camps[i].disrupted_until > self.now {
            return Err(t!("espionage.repairs_progress").into());
        }
        let price = item(op.id());
        if self.regions[r].gold < price.gold || self.regions[r].power < price.power {
            return Err(t!("espionage.insufficient_funds_or_influence").into());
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
            format!(
                "{} · {}",
                t!("espionage.spy_sent", w.places[i].city()),
                op.title()
            ),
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
                    t!("espionage.spy_recalled_from_after", name),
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
                        .map(|t| crate::catalog::known(&t.name))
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
                        "{} · {} · {} · {} · {} · {}",
                        t!("espionage.research_lv", d.level()),
                        if tech.is_empty() {
                            t!("espionage.no_projects_completed")
                        } else {
                            &tech
                        },
                        t!("espionage.tokens", d.tokens),
                        t!("espionage.oil", d.reserve[3]),
                        t!("espionage.iron", d.reserve[4]),
                        t!(
                            "espionage.traps",
                            if traps.is_empty() {
                                t!("espionage.no_traps")
                            } else {
                                &traps
                            }
                        )
                    )
                }
                Operation::Recon => {
                    let units = self
                        .network
                        .nodes
                        .iter()
                        .filter(|(_, n)| n.province == i && n.army != Army::default())
                        .map(|(a, n)| format!("#{a} · {}", crate::camp::inventory(n.army)))
                        .collect::<Vec<_>>()
                        .join(" / ");
                    t!(
                        "espionage.city_roads",
                        crate::camp::inventory(self.camps[i].army),
                        if units.is_empty() {
                            t!("espionage.no_troops_stationed")
                        } else {
                            &units
                        }
                    )
                }
                Operation::Sabotage => {
                    self.camps[i].disrupted_until = self.now + WINDOW;
                    self.whisper("alert", t!("espionage.sabotage", name), Some(i), &[b]);
                    t!("espionage.local_production_fortifications_disabled").into()
                }
                Operation::Influence => {
                    t!("espionage.propaganda_arriving_here_gains", SUPPORT)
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
