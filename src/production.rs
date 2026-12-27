//! What every province makes for its region. A province works on one good at a time, and its owner
//! chooses which in the Economy panel. Everybody can grow food, cut wood, quarry stone and dig
//! iron, and the provinces with the right land make several times more. The rare goods need a
//! deposit. `data/resources.csv` lists what the land of each province suits.
use crate::{
    camp::MAX_STOCK,
    catalog::{GOODS, PRICES, some_good},
    comuni::Comune,
    game::Game,
    geo::{World, distance},
};

const DAY: i64 = 1440;
/// The goods every province can make, then the rare ones, as the Economy panel shows them.
pub const COMMON: [usize; 4] = [0, 1, 2, 4];
pub const RARE: [usize; 4] = [3, 5, 6, 7];
/// The goods as `data/resources.csv` names them, in their usual order.
const NAMES: [&str; GOODS] = [
    "food",
    "wood",
    "stone",
    "oil",
    "iron",
    "gold",
    "electronics",
    "silicon",
];
/// The goods that the land of a province suits. It starts with the first of them.
pub(crate) fn resources(code: &str) -> Vec<usize> {
    let row = include_str!("../data/resources.csv")
        .lines()
        .find_map(|s| s.strip_prefix(code)?.strip_prefix(','))
        .unwrap();
    row.split_whitespace()
        .map(|s| NAMES.iter().position(|&n| n == s).unwrap())
        .collect()
}

impl World {
    /// Whether a province has the fields, the woods, the rock or the deposit for a good.
    pub fn suits(&self, i: usize, k: usize) -> bool {
        self.places[i].resources.contains(&k)
    }
    /// What a province makes in a day when it works on a good. 0 for what it cannot make.
    pub fn yields(&self, i: usize, k: usize) -> i64 {
        let p = &PRICES.production;
        if self.suits(i, k) {
            p.rich[k]
        } else {
            p.common[k]
        }
    }
    /// The municipalities where a province works on a good: a few of the larger ones, apart from
    /// each other and from the main town, and more of them where the land suits the good.
    pub fn worksites(&self, i: usize, k: usize) -> Vec<usize> {
        let count = if self.suits(i, k) { 5 } else { 2 };
        let seat = self.places[i].seat;
        let mut land: Vec<(usize, &Comune)> = self
            .comuni
            .iter()
            .enumerate()
            .filter(|(_, c)| c.province == i && c.size > 0.)
            .collect();
        land.sort_by(|a, b| b.1.size.total_cmp(&a.1.size));
        land.truncate(24);
        let mut chosen: Vec<usize> = vec![];
        while chosen.len() < count {
            // Every good starts from another place, so the sites move when the work changes.
            let room = |j: usize, c: &Comune| {
                let near = chosen
                    .iter()
                    .map(|&o| distance(self.comuni[o].label, c.label));
                let turn = 1. + ((j * 7 + k * 5) % GOODS) as f32 * 0.08;
                near.fold(distance(seat, c.label), f32::min) * turn
            };
            let best = land
                .iter()
                .filter(|(j, _)| !chosen.contains(j))
                .max_by(|a, b| room(a.0, a.1).total_cmp(&room(b.0, b.1)));
            let Some(&(j, _)) = best else { break };
            chosen.push(j)
        }
        chosen
    }
}
impl Game {
    /// The good a province works on. Until somebody chooses, it is what the land suits best.
    pub fn product(&self, w: &World, i: usize) -> usize {
        self.camps[i].product.unwrap_or(w.places[i].resources[0])
    }
    /// What the sites of a province make of a good in a full day at the pace they have now.
    pub fn produced(&self, w: &World, i: usize, k: usize) -> i64 {
        self.output(w, i, k) * self.vigor(self.provinces[i].owner, self.now) / 100
    }
    /// The same at full pace.
    fn output(&self, w: &World, i: usize, k: usize) -> i64 {
        if self.product(w, i) == k && self.camps[i].disrupted_until == 0 {
            w.yields(i, k)
        } else {
            0
        }
    }
    /// Minutes until the sites of a province start to work.
    pub fn setup_left(&self, i: usize) -> i64 {
        (self.camps[i].product_from - self.now).max(0)
    }
    /// Food, wood or stone that a town makes in an hour, with its sites and with its workers.
    pub fn hourly(&self, w: &World, i: usize, k: usize) -> i64 {
        self.crafted(i, k) + self.produced(w, i, k) / 24
    }
    /// What the workers and the workshops of a town make in an hour.
    pub fn crafted(&self, i: usize, k: usize) -> i64 {
        self.camps[i].hourly(k, self.scale) * self.vigor(self.provinces[i].owner, self.now) / 100
    }
    /// Why a province cannot turn to a good.
    pub fn production_check(&self, w: &World, i: usize, k: usize) -> Result<(), String> {
        if !self.owns(i) || k >= GOODS {
            return Err(t!("camp.choose_province_you_control").into());
        }
        if w.yields(i, k) == 0 {
            return Err(t!("production.no_deposit", some_good(k)));
        }
        if self.product(w, i) == k {
            return Err(t!("production.already_makes", some_good(k)));
        }
        Ok(())
    }
    /// Turn a province to another good. What it made until now is paid, and the new sites start
    /// after a few hours.
    pub(crate) fn produce(&mut self, w: &World, i: usize, k: usize) -> Result<(), String> {
        self.production_check(w, i, k)?;
        self.collect(w, i);
        let c = &mut self.camps[i];
        c.product = Some(k);
        c.product_from = self.now + PRICES.production.setup_minutes;
        self.note(
            "layers",
            t!("production.now_makes", w.places[i].city(), some_good(k)),
            Some(i),
        );
        Ok(())
    }
    /// The units a town has received from its sites and its workers between two moments of one
    /// day, in fifths.
    pub(crate) fn harvest(&self, w: &World, i: usize, from: i64, to: i64) -> [i64; 3] {
        let r = self.provinces[i].owner;
        let open = from.max(self.camps[i].product_from);
        // Counting from the start of the campaign keeps the sum the same in any steps.
        let sum = |n: i64, from: i64, day: i64| {
            if to > from {
                n * self.toil(r, to) / day - n * self.toil(r, from) / day
            } else {
                0
            }
        };
        [0, 1, 2].map(|k| {
            sum(self.output(w, i, k), open, DAY * 100 / 5)
                + sum(self.camps[i].hourly(k, self.scale), from, 60 * 100 / 5)
        })
    }
    /// Food, wood and stone reach the town while people work. Everything else is paid to the
    /// region here, for the time since the last payment.
    pub(crate) fn collect(&mut self, w: &World, i: usize) {
        let k = self.product(w, i);
        let r = self.provinces[i].owner;
        let c = &mut self.camps[i];
        let from = c.product_from.max((self.now - 1) / DAY * DAY);
        c.product_from = c.product_from.max(self.now);
        if k >= 3 && self.now > from {
            let work = self.toil(r, self.now) - self.toil(r, from);
            let v = &mut self.network.regions[r].reserve[k];
            let n = w.yields(i, k) * work / (DAY * 100);
            *v += n.min((MAX_STOCK - *v).max(0))
        }
    }
    /// Sabotage closes the sites of a province until it is repaired.
    pub(crate) fn close_sites(&mut self, w: &World, i: usize, until: i64) {
        self.collect(w, i);
        let c = &mut self.camps[i];
        c.disrupted_until = until;
        c.product_from = c.product_from.max(until)
    }
}
