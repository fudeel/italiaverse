//! Profit and loss of other regions. What a region makes, uses, earns and spends in a day is its
//! own business. Friends read it, and so does whoever has a spy on its economy. The host counts
//! it for them, because it depends on workers and troops that a player's map leaves out.
use crate::{
    catalog::GOODS,
    espionage::Focus,
    game::Game,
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
}
impl Books {
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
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
        books
    }
}
