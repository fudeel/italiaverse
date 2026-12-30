//! Profit and loss of other regions. What a region makes, uses, earns and spends in a day is its
//! own business. Friends read it, and so does whoever has a spy on its economy. The host counts
//! it for them, because it depends on workers and troops that a player's map leaves out. The mood
//! and the wealth of a foreign province are secrets too. What follows from them is not, such as
//! how much a campaign there would bring, so the host sends that in their place, as a `Veil`.
use crate::{
    catalog::{GOODS, conquest_pct},
    espionage::Focus,
    game::{Game, Mission, Province},
    geo::{REGIONS, World},
    treasury::Budget,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One day of a province: goods made and used, gold from taxes and gold for its garrison.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Page {
    pub made: [i64; GOODS],
    pub used: [i64; GOODS],
    pub taxes: i64,
    pub upkeep: i64,
}
/// What the host tells a player about others. `made`, `used`, `province_taxes`,
/// `province_upkeep` and `budget` read it first, so the client counts as it does at home.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Books {
    pub provinces: BTreeMap<usize, Page>,
    pub regions: BTreeMap<usize, Budget>,
    /// The influence that a government gains in a day, for whoever watches its politics.
    #[serde(default)]
    pub influence: BTreeMap<usize, i64>,
}
impl Books {
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty() && self.influence.is_empty()
    }
}
/// What follows from the mood, the jobs, the wealth and the taxes of a province, for a player who
/// may not read them. The numbers themselves are 0 in that player's world.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Veil {
    hardship: u32,
    /// What a diplomatic mission, propaganda and aid would bring.
    gains: [u32; 3],
    /// Time for a conquest, in percent.
    pace: i64,
    /// Propaganda that people hear while this is the capital, in percent.
    heard: u32,
    /// Strength of a garrison behind its walls, in percent.
    shelter: u32,
    /// What decides the price of food, wood and stone between two regions.
    pub(crate) needs: [i64; 3],
    purse: i64,
}
const PEACEFUL: [Mission; 3] = [Mission::Diplomacy, Mission::Propaganda, Mission::Aid];

impl Province {
    /// How ready people are to listen to others because life is hard.
    pub fn hardship(&self) -> u32 {
        if let Some(v) = &self.veil {
            return v.hardship;
        }
        ((100 - self.happiness) * 30
            + (100 - self.jobs) * 20
            + self.taxes * 20
            + (100 - self.wealth) * 10)
            / 100
    }
    /// What a peaceful mission brings before friendship and rumors count.
    pub fn welcomes(&self, k: Mission) -> u32 {
        let known = |v: &Veil| PEACEFUL.iter().zip(v.gains).find(|(m, _)| **m == k);
        match (&self.veil, k) {
            (Some(v), _) => known(v).map_or(0, |(_, gain)| gain),
            (_, Mission::Diplomacy) => 20 + self.taxes / 5,
            (_, Mission::Propaganda) => 14 + (100 - self.happiness) / 4,
            (_, Mission::Aid) => 18 + (100 - self.jobs) / 4 + (100 - self.wealth) / 6,
            _ => 0,
        }
    }
    /// The share of the normal time that a conquest takes because of the mood, in percent.
    pub fn pace(&self) -> i64 {
        let mood = || conquest_pct(self.happiness);
        self.veil.as_ref().map_or_else(mood, |v| v.pace)
    }
    /// The share of foreign propaganda that a capital lets through to its region, in percent.
    pub fn heard(&self) -> u32 {
        let mood = || 100 - self.happiness.min(100) / 4;
        self.veil.as_ref().map_or_else(mood, |v| v.heard)
    }
    /// The strength of a garrison in this town, in percent. Happy people help it.
    pub fn shelter(&self) -> u32 {
        let mood = || 110 + self.happiness / 5;
        self.veil.as_ref().map_or_else(mood, |v| v.shelter)
    }
    /// What the wealth of a town adds to the price of a lot.
    pub fn purse(&self) -> i64 {
        let wealth = || i64::from(self.wealth) / 15;
        self.veil.as_ref().map_or_else(wealth, |v| v.purse)
    }
    /// Leave out the mood, the living conditions or both, and tell what follows from them.
    pub(crate) fn cover_up(&mut self, needs: [i64; 3], mood: bool, living: bool) {
        if !mood && !living {
            return;
        }
        self.veil = Some(Veil {
            hardship: self.hardship(),
            gains: PEACEFUL.map(|k| self.welcomes(k)),
            pace: self.pace(),
            heard: self.heard(),
            shelter: self.shelter(),
            needs,
            purse: self.purse(),
        });
        if mood {
            self.happiness = 0
        }
        if living {
            (self.jobs, self.wealth, self.taxes) = (0, 0, 0)
        }
    }
}

impl Game {
    /// Whether `r` may read profit and loss of the region `b`. Ask this before `made`, `balance`,
    /// `province_income` and the like about somebody else, or the numbers are wrong.
    pub fn books_open(&self, r: usize, b: usize) -> bool {
        r == b
            || self.friends(r, b)
            || self.network.agents.iter().any(|a| {
                self.provinces[a.target].owner == b && self.watches(r, a.target, Focus::Economy)
            })
    }
    /// The regions besides its own whose books a government reads now.
    pub fn open_books(&self, r: usize) -> Vec<usize> {
        (0..REGIONS.len())
            .filter(|&b| b != r && self.active_region(b) && self.books_open(r, b))
            .collect()
    }
    /// The accounts of others as the host counts them for one player.
    pub(crate) fn copy_books(&self, w: &World, r: usize) -> Books {
        let mut books = Books::default();
        for b in self.open_books(r) {
            books.regions.insert(b, self.budget(b));
            for i in (0..self.provinces.len()).filter(|&i| self.provinces[i].owner == b) {
                let page = Page {
                    made: std::array::from_fn(|k| self.made(w, i, k)),
                    used: std::array::from_fn(|k| self.used(i, k)),
                    taxes: self.province_taxes(i),
                    upkeep: self.province_upkeep(i),
                };
                books.provinces.insert(i, page);
            }
        }
        for a in self.network.agents.iter().filter(|a| a.region == r) {
            if self.watches(r, a.target, Focus::Politics) {
                let b = self.provinces[a.target].owner;
                books.influence.insert(b, self.influence_income(b));
            }
        }
        books
    }
}
