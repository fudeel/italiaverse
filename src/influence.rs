//! Where the influence of a government comes from. Its people produce it: the happier they are
//! and the better their economy, the more. Propaganda and the political presence of the
//! government multiply what the people give. Policies and talents come on top. The host pays it
//! at midnight, and the government screen shows the same numbers.
use crate::{
    game::{Game, Scale},
    talents::POLITICS,
};
use serde::Deserialize;

/// The section `influence` of `data/politics.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    /// Hundredths of influence a day from 100,000 residents who are all happy.
    pub happiness_pct: i64,
    /// The same from residents who all have work and live in prosperity.
    pub economy_pct: i64,
    /// Campaign points in foreign provinces for each percent more.
    pub points_per_pct: i64,
    /// Percent more for each policy in force.
    pub policy_pct: i64,
    /// Percent more for each government with a treaty, a pact or a coalition.
    pub tie_pct: i64,
    /// The most that propaganda can add, and the most that presence can.
    pub limit_pct: i64,
    /// Percent more from a province that trusts its government fully.
    #[serde(default = "faithful")]
    pub trust_pct: i64,
}
fn faithful() -> i64 {
    50
}
impl Sources {
    pub(crate) fn valid(&self) -> bool {
        let shares = [
            self.happiness_pct,
            self.economy_pct,
            self.policy_pct,
            self.tie_pct,
            self.limit_pct,
            self.trust_pct,
        ];
        shares.iter().all(|v| (0..=1000).contains(v)) && (1..=10_000).contains(&self.points_per_pct)
    }
}

/// The influence of one day, in hundredths, by its sources.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Influence {
    /// The daily influence in the rules of the campaign.
    pub base: i64,
    pub happiness: i64,
    pub economy: i64,
    /// What the trust of the people in their government adds.
    pub trust: i64,
    pub propaganda: i64,
    pub presence: i64,
    pub policies: i64,
    pub talents: i64,
    /// What breaking the opening peace takes away.
    pub penalty: i64,
    /// Percent that propaganda and presence add to what the people give.
    pub propaganda_pct: i64,
    pub presence_pct: i64,
    /// Campaign points in foreign provinces.
    pub points: i64,
    pub ties: i64,
    /// Whole points at midnight.
    pub total: i64,
}

impl Game {
    /// Governments bound to another by a pact, a treaty or a coalition.
    pub fn ties(&self, r: usize) -> usize {
        let d = &self.diplomacy;
        (0..20)
            .filter(|&b| {
                b != r
                    && (d.pact(r, b)
                        || self.partners(r, b)
                        || d.bonds
                            .iter()
                            .any(|x| [(r, b), (b, r)].contains(&(x.a, x.b))))
            })
            .count()
    }
    /// The influence a government gains at the next midnight, by its sources.
    pub fn influence(&self, r: usize) -> Influence {
        let s = &POLITICS.influence;
        let (mut happy, mut busy, mut loyal, mut points) = (0, 0, 0, 0);
        for p in &self.provinces {
            if p.owner != r {
                points += i64::from(p.influence[r]);
                continue;
            }
            // Residents in thousands, and what each percent of them is worth.
            let residents = match self.scale {
                Scale::Units => i64::from(p.population) * 100,
                Scale::Legacy => i64::from(p.population) / 1000,
            };
            let gives = [
                residents * i64::from(p.happiness),
                residents * i64::from(p.jobs + p.wealth) / 2,
            ];
            happy += gives[0];
            busy += gives[1];
            loyal +=
                (gives[0] * s.happiness_pct + gives[1] * s.economy_pct) * i64::from(p.trust) / 100;
        }
        let policies = self.policies(r);
        let talents = self.talents(r);
        let cards = self.government(r).cards.len() as i64;
        let ties = self.ties(r) as i64;
        let happiness = happy * s.happiness_pct / 10_000;
        let economy = busy * s.economy_pct / 10_000;
        let people = happiness + economy;
        let trust = loyal * s.trust_pct / 1_000_000;
        let propaganda_pct = (points / s.points_per_pct).min(s.limit_pct);
        let presence_pct = (cards * s.policy_pct + ties * s.tie_pct).min(s.limit_pct);
        let mut day = Influence {
            base: self.rules.influence_daily * 100,
            happiness,
            economy,
            trust,
            propaganda: people * propaganda_pct / 100,
            presence: people * presence_pct / 100,
            policies: policies.influence * 100 + people * policies.people / 100,
            talents: talents.influence * 100 + people * talents.people / 100,
            penalty: 0,
            propaganda_pct,
            presence_pct,
            points,
            ties,
            total: 0,
        };
        let sum = day.base
            + people
            + day.trust
            + day.propaganda
            + day.presence
            + day.policies
            + day.talents;
        let whole = (sum + 50) / 100;
        day.total = whole * self.vigor(r, self.closing()) / 100;
        if day.total < whole {
            day.penalty = day.total * 100 - sum
        }
        day
    }
    /// Influence a region gains at the next midnight.
    pub fn influence_income(&self, r: usize) -> i64 {
        let count = || self.influence(r).total;
        self.books.influence.get(&r).copied().unwrap_or_else(count)
    }
}
