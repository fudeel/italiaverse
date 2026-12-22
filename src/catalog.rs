//! Shared catalogue with embedded defaults and optional server-side overrides. The host and the WASM client read the same definitions.
use crate::{
    camp::{Camp, Price, Task},
    game::Game,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

pub const HOURS_48: i64 = 2880;
pub const GOODS: [&str; 8] = [
    "Food",
    "Wood",
    "Stone",
    "Oil",
    "Iron",
    "Gold bullion",
    "Electronics",
    "Silicon",
];
pub const BRANCH: [&str; 3] = ["infantry", "armor", "artillery"];
pub const BUILDINGS: [&str; 5] = ["barracks", "motor_pool", "arsenal", "radar", "bunker"];
pub type Stock = [i64; 8];

#[derive(Default, Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    pub gold: i64,
    pub power: i64,
    pub food: i64,
    pub wood: i64,
    pub stone: i64,
    pub oil: i64,
    pub iron: i64,
    pub bullion: i64,
    pub electronics: i64,
    pub silicon: i64,
    pub minutes: i64,
    pub rush_tokens: i64,
    pub per_unit: i64,
}
impl Item {
    pub fn price(self) -> Price {
        Price(self.gold, self.food, self.wood, self.stone)
    }
    pub fn cost(self) -> (i64, i64) {
        (self.gold, self.power)
    }
    pub fn industry(self) -> [i64; 5] {
        [
            self.oil,
            self.iron,
            self.bullion,
            self.electronics,
            self.silicon,
        ]
    }
    pub fn materials(self) -> Stock {
        [
            self.food,
            self.wood,
            self.stone,
            self.oil,
            self.iron,
            self.bullion,
            self.electronics,
            self.silicon,
        ]
    }
}
#[derive(Serialize, Deserialize)]
pub struct Pack {
    pub code: String,
    pub coins: i64,
    pub cents: i64,
}
#[derive(Serialize, Deserialize)]
pub struct Boost {
    pub code: String,
    pub label: String,
    pub cost: i64,
    pub gold: i64,
    pub power: i64,
    #[serde(default)]
    pub tokens: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    pub food_lot: i64,
    pub wood_lot: i64,
    pub stone_lot: i64,
    pub spread: i64,
    pub base_freight: i64,
    pub km_per_gold: i64,
    pub friendly_duty_pct: i64,
    pub neutral_duty_pct: i64,
    pub hostile_duty_pct: i64,
}
#[derive(Deserialize)]
pub struct Catalog {
    pub exchange: Exchange,
    pub starting_tokens: i64,
    pub warehouse_capacity: i64,
    pub deposit_per_day: i64,
    pub packs: Vec<Pack>,
    pub boosts: Vec<Boost>,
    pub items: BTreeMap<String, Item>,
}
const DEFAULT_PRICES: &str = include_str!("../data/prices.json");
const DEFAULT_TREE: &str = include_str!("../data/research.json");
static SOURCES: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
/// The browser receives a snapshot before constructing the world. Game commands
/// never supply prices. A portable binary also works without the data directory.
pub fn configure(prices: String, research: String) {
    if SOURCES.set((prices, research)).is_ok() {
        LazyLock::force(&PRICES);
        LazyLock::force(&TREE);
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load_files() {
    fn read(path: &str, fallback: &str) -> String {
        match std::fs::read_to_string(path) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => fallback.to_owned(),
            Err(e) => panic!("Cannot load {path}: {e}"),
        }
    }
    configure(
        read("data/prices.json", DEFAULT_PRICES),
        read("data/research.json", DEFAULT_TREE),
    )
}
pub fn snapshot() -> String {
    let (p, t) = SOURCES.get().expect("Load catalogue first");
    serde_json::to_string(&(p, t)).unwrap()
}
pub static PRICES: LazyLock<Catalog> = LazyLock::new(|| {
    let c: Catalog = serde_json::from_str(SOURCES.get().map_or(DEFAULT_PRICES, |v| &v.0))
        .expect("Invalid prices.json");
    let defaults: Catalog = serde_json::from_str(DEFAULT_PRICES).unwrap();
    let x = &c.exchange;
    assert!(
        (1..=1_000_000).contains(&x.km_per_gold)
            && [
                x.food_lot,
                x.wood_lot,
                x.stone_lot,
                x.spread,
                x.base_freight
            ]
            .iter()
            .all(|v| (0..=1_000_000).contains(v))
            && [x.friendly_duty_pct, x.neutral_duty_pct, x.hostile_duty_pct]
                .iter()
                .all(|v| (0..=100).contains(v)),
        "Invalid exchange prices"
    );
    for (id, original) in defaults.items {
        if [
            "ballistics",
            "engineering",
            "fortification",
            "logistics",
            "automation",
        ]
        .contains(&id.as_str())
        {
            continue;
        }
        let p = c
            .items
            .get(&id)
            .unwrap_or_else(|| panic!("Missing prices.json item {id}"));
        assert!(
            original.minutes == 0 || p.minutes > 0,
            "{id} needs a positive duration"
        );
    }
    assert!(
        (1..=1_000_000).contains(&c.warehouse_capacity)
            && (0..=1_000_000).contains(&c.deposit_per_day)
            && (0..=1_000_000).contains(&c.starting_tokens)
    );
    for (id, p) in &c.items {
        assert!(
            !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
            "Invalid item ID"
        );
        assert!(
            p.materials()
                .into_iter()
                .chain([p.gold, p.power, p.minutes, p.rush_tokens, p.per_unit])
                .all(|n| (0..=1_000_000).contains(&n)),
            "Invalid price for {id}"
        );
    }
    assert!(c.boosts.iter().all(|b| {
        (1..=1_000_000).contains(&b.cost)
            && [b.tokens, b.gold, b.power]
                .iter()
                .all(|v| (0..=1_000_000).contains(v))
    }));
    assert!(
        c.packs
            .iter()
            .all(|p| (1..=1_000_000).contains(&p.coins) && (1..=1_000_000).contains(&p.cents))
    );
    c
});
pub fn item(id: &str) -> Item {
    PRICES.items[id]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Technology {
    pub id: String,
    pub name: String,
    pub level: usize,
    pub requires: Vec<String>,
    pub unlocks: Vec<String>,
    #[serde(default)]
    pub build_pct: i64,
    #[serde(default)]
    pub train_pct: i64,
}
pub static TREE: LazyLock<Vec<Technology>> = LazyLock::new(|| {
    let tree: Vec<Technology> = serde_json::from_str(SOURCES.get().map_or(DEFAULT_TREE, |v| &v.1))
        .expect("Invalid research.json");
    let mut ids = std::collections::BTreeSet::new();
    let mut unlocks = std::collections::BTreeSet::new();
    for t in &tree {
        assert!(
            !t.name.contains(['<', '>', '&'])
                && (0..=80).contains(&t.train_pct)
                && (0..=80).contains(&t.build_pct)
        );
        assert!(
            ids.insert(&t.id)
                && PRICES.items.contains_key(&t.id)
                && t.level > 0
                && t.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
            "Invalid research ID {}",
            t.id
        );
        assert!(
            t.unlocks
                .iter()
                .all(|id| PRICES.items.contains_key(id) && unlocks.insert(id)),
            "Duplicate or invalid unlock"
        );
    }
    let mut available = std::collections::BTreeSet::new();
    for _ in 0..tree.len() {
        let t = tree
            .iter()
            .find(|t| {
                !available.contains(&t.id)
                    && t.level <= available.len() + 1
                    && t.requires.iter().all(|id| available.contains(id))
            })
            .expect("Unreachable research level or prerequisite cycle");
        available.insert(t.id.clone());
    }
    tree
});

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Development {
    pub tokens: i64,
    pub reserve: Stock,
    pub completed: Vec<String>,
    pub project: Option<(String, i64)>,
}
impl Default for Development {
    fn default() -> Self {
        Self {
            tokens: PRICES.starting_tokens,
            reserve: [0, 0, 0, 100, 140, 60, 80, 80],
            completed: vec![],
            project: None,
        }
    }
}
impl Task {
    pub fn catalog_id(self, c: &Camp) -> Result<&'static str, String> {
        Ok(match self {
            Self::Build(_, k) => BUILDINGS[k as usize],
            Self::Improve(i) => BUILDINGS[c.building(i)?.kind as usize],
            Self::Train(i) => {
                BRANCH[c
                    .building(i)?
                    .kind
                    .unit()
                    .ok_or("Select a training building")?]
            }
            Self::Research(_) => "unit_upgrade",
            Self::Hire => "worker",
        })
    }
    pub fn construction(self) -> bool {
        matches!(self, Self::Build(..) | Self::Improve(_))
    }
}
impl Development {
    pub fn check(&self, id: &str) -> Result<(), String> {
        if let Some(t) = TREE
            .iter()
            .find(|t| t.unlocks.iter().any(|u| u == id) && !self.completed.contains(&t.id))
        {
            return Err(format!("Requires {} · Research Lv {}", t.name, t.level));
        }
        Ok(())
    }
    pub fn bonus(&self, build: bool) -> i64 {
        TREE.iter()
            .filter(|t| self.completed.contains(&t.id))
            .map(|t| if build { t.build_pct } else { t.train_pct })
            .sum::<i64>()
            .clamp(0, 80)
    }
    pub fn minutes(&self, minutes: i64, build: bool) -> i64 {
        ((minutes * (100 - self.bonus(build)) + 99) / 100).max(1)
    }
}
impl Game {
    pub fn study_check(&self, t: &Technology) -> Result<(), String> {
        let r = self.region;
        let d = &self.network.regions[r];
        if d.completed.contains(&t.id) {
            return Err("Completed".into());
        }
        if d.project.is_some() {
            return Err("Laboratory busy".into());
        }
        if d.completed.len() + 1 < t.level {
            return Err(format!("Reach level {}", t.level));
        }
        for id in &t.requires {
            if !d.completed.contains(id) {
                return Err(format!(
                    "Requires {}",
                    TREE.iter().find(|t| t.id == *id).unwrap().name
                ));
            }
        }
        let price = item(&t.id);
        if self.regions[r].gold < price.gold || self.regions[r].power < price.power {
            return Err("Insufficient funds or influence".into());
        }
        Ok(())
    }
    pub fn study(&mut self, id: String) -> Result<(), String> {
        let t = TREE.iter().find(|t| t.id == id).ok_or("Unknown research")?;
        self.study_check(t)?;
        self.pay(item(&id).cost())?;
        self.network.regions[self.region].project = Some((id, self.now + HOURS_48));
        self.note("clock", format!("{} · research started", t.name), None);
        Ok(())
    }
    pub fn job_quote(&self, i: usize, t: Task) -> Result<(Price, [i64; 5], i64), String> {
        let c = &self.camps[i];
        let (price, minutes) = c.quote(t, self.levels[self.region])?;
        let mult = match t {
            Task::Improve(s) => c.building(s)?.level as i64,
            Task::Research(s) => {
                self.levels[self.region][c.building(s)?.kind.unit().unwrap()] as i64
            }
            _ => 1,
        };
        let extra = item(t.catalog_id(c)?).industry().map(|n| n * mult);
        let minutes = if matches!(t, Task::Research(_)) {
            HOURS_48
        } else {
            self.network.regions[self.region].minutes(minutes, t.construction())
        };
        Ok((price, extra, minutes))
    }
    pub fn rush(&mut self, w: &crate::geo::World, i: usize, key: u32) -> Result<(), String> {
        if !self.owns(i) {
            return Err("Select your own construction".into());
        }
        let c = &self.camps[i];
        let j = c
            .queue
            .iter()
            .find(|j| j.task.construction())
            .filter(|j| j.id == key)
            .ok_or("Select the active construction")?;
        let cost = item(j.task.catalog_id(c)?).rush_tokens;
        self.spend_tokens(cost)?;
        self.camps[i]
            .queue
            .iter_mut()
            .find(|j| j.id == key)
            .unwrap()
            .left = 0;
        self.work(w, 0);
        Ok(())
    }
    pub fn spend_tokens(&mut self, cost: i64) -> Result<(), String> {
        let d = &mut self.network.regions[self.region];
        if d.tokens < cost {
            return Err("Not enough campaign tokens".into());
        }
        d.tokens -= cost;
        Ok(())
    }
}
