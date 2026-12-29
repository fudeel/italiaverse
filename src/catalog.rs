//! Shared catalogue with embedded defaults and optional server-side overrides. The host and the WASM client read the same definitions.
use crate::{
    camp::{BRANCHES, Camp, Price, Task},
    game::{Game, number},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

pub const HOURS_48: i64 = 2880;
/// How many goods there are. Food, wood and stone, the first three, are the supplies of a town.
pub const GOODS: usize = 8;
/// The name of a good.
pub fn good(k: usize) -> &'static str {
    [
        t!("good.food"),
        t!("good.wood"),
        t!("good.stone"),
        t!("good.oil"),
        t!("good.iron"),
        t!("good.bullion"),
        t!("good.electronics"),
        t!("good.silicon"),
    ][k]
}
/// Its name inside a sentence.
pub fn some_good(k: usize) -> String {
    t!("word.lower", good(k))
}
/// A name from the files in `data/`, in the language of the reader. A server can change these
/// files, and names of its own stay as they are.
pub fn known(name: &str) -> &str {
    match name {
        "Army" => t!("research.branch_army"),
        "Industry" => t!("research.branch_industry"),
        "Ground forces" => t!("research.track_ground"),
        "Engineering" => t!("research.track_engineering"),
        "Fortifications" => t!("research.track_fortifications"),
        "Navy" => t!("research.track_navy"),
        "Weather troops" => t!("research.track_weather"),
        "Scouting" => t!("research.track_scouting"),
        "Ballistics" => t!("research.ballistics"),
        "Civil engineering" => t!("research.engineering"),
        "Field fortifications" => t!("research.fortification"),
        "Training logistics" => t!("research.logistics"),
        "Naval gunnery" => t!("research.naval_gunnery"),
        "All-weather training" => t!("research.weathercraft"),
        "Field optics" => t!("research.optics"),
        "Aerial reconnaissance" => t!("research.reconnaissance"),
        "Factory automation" => t!("research.automation"),
        "Amphibious engineering" => t!("research.amphibious"),
        "Espionage" => t!("research.branch_espionage"),
        "Secret operations" => t!("research.track_operations"),
        "Counter-espionage" => t!("research.track_counter"),
        "Field agents" => t!("research.agents"),
        "False identities" => t!("research.cover"),
        "Subversion" => t!("research.subversion"),
        "Informants" => t!("research.informants"),
        "Counter-intelligence" => t!("research.counterintelligence"),
        "Double agents" => t!("research.double_agents"),
        "Propaganda" => t!("mission.propaganda"),
        "Economy" => t!("word.economy"),
        "Diplomacy" => t!("word.diplomacy"),
        "Patriotic press" => t!("talents.press"),
        "Street orators" => t!("talents.orators"),
        "Public rallies" => t!("talents.rallies"),
        "Counter-propaganda" => t!("talents.rebuttal"),
        "Political clubs" => t!("talents.clubs"),
        "Songs and flags" => t!("talents.anthems"),
        "Voice of the nation" => t!("talents.voice"),
        "Fair taxes" => t!("talents.fair_taxes"),
        "Good administration" => t!("talents.thrift"),
        "Cooperatives" => t!("talents.cooperatives"),
        "Master builders" => t!("talents.builders"),
        "Public schools" => t!("talents.schools"),
        "Chambers of commerce" => t!("talents.chambers"),
        "Economic miracle" => t!("talents.boom"),
        "Consulates" => t!("talents.consuls"),
        "Good manners" => t!("talents.manners"),
        "Border guards" => t!("talents.border_guards"),
        "Trade treaties" => t!("talents.trade_treaties"),
        "Secret service" => t!("talents.secret_service"),
        "Permanent embassies" => t!("talents.embassies"),
        "Concert of nations" => t!("talents.concert"),
        "National guard" => t!("talents.national_guard"),
        "Drill" => t!("talents.drill"),
        "Army supply" => t!("talents.supply"),
        "Forced marches" => t!("talents.forced_marches"),
        "Chosen officers" => t!("talents.officers"),
        "Military engineers" => t!("talents.sappers"),
        "Spirit of the Thousand" => t!("talents.thousand"),
        "Treasury grant" => t!("boost.treasury_grant"),
        "Diplomatic support" => t!("boost.diplomatic_support"),
        "Construction tokens" => t!("boost.construction_tokens"),
        _ => name,
    }
}
pub const BRANCH: [&str; BRANCHES] = ["infantry", "armor", "artillery", "rangers", "amphibians"];
pub const BUILDINGS: [&str; 5] = ["barracks", "motor_pool", "arsenal", "radar", "bunker"];
pub type Stock = [i64; GOODS];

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
#[derive(Clone, Serialize, Deserialize)]
pub struct Pack {
    pub code: String,
    pub coins: i64,
    pub cents: i64,
}
#[derive(Clone, Serialize, Deserialize)]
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
/// Units a province makes in a day of the good it works on. The goods without a common yield are
/// rare: only the provinces with a deposit make them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Production {
    pub common: Stock,
    pub rich: Stock,
    /// How long new sites take before they start to work.
    pub setup_minutes: i64,
}
/// Custom price files from before provinces chose what to make keep their other values.
impl Default for Production {
    fn default() -> Self {
        let c: Catalog = serde_json::from_str(DEFAULT_PRICES).unwrap();
        c.production
    }
}
#[derive(Deserialize)]
pub struct Catalog {
    pub exchange: Exchange,
    pub starting_tokens: i64,
    pub warehouse_capacity: i64,
    #[serde(default)]
    pub production: Production,
    /// Gold for one unit where computer governments sell their surplus. They keep what costs 0.
    #[serde(default)]
    pub surplus_price: Stock,
    /// Tokens for a player who completes a tutorial, once for each.
    #[serde(default = "lesson_tokens")]
    pub lesson: i64,
    pub packs: Vec<Pack>,
    pub boosts: Vec<Boost>,
    pub items: BTreeMap<String, Item>,
}
fn lesson_tokens() -> i64 {
    5
}
const DEFAULT_PRICES: &str = include_str!("../data/prices.json");
const DEFAULT_TREE: &str = include_str!("../data/research.json");
const DEFAULT_CONQUEST: &str = include_str!("../data/conquest.json");
const DEFAULT_POLITICS: &str = include_str!("../data/politics.json");
/// The files as the browser gets them: prices, research, conquest and politics.
pub type Sources = (String, String, String, String);
static SOURCES: std::sync::OnceLock<Sources> = std::sync::OnceLock::new();
pub(crate) fn politics_source() -> &'static str {
    SOURCES.get().map_or(DEFAULT_POLITICS, |v| &v.3)
}
/// The browser receives a snapshot before constructing the world. Game commands
/// never supply prices. A portable binary also works without the data directory.
pub fn configure(sources: Sources) {
    if SOURCES.set(sources).is_ok() {
        LazyLock::force(&PRICES);
        LazyLock::force(&TREE);
        LazyLock::force(&CONQUEST);
        LazyLock::force(&crate::talents::POLITICS);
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
    configure((
        read("data/prices.json", DEFAULT_PRICES),
        read("data/research.json", DEFAULT_TREE),
        read("data/conquest.json", DEFAULT_CONQUEST),
        read("data/politics.json", DEFAULT_POLITICS),
    ))
}
pub fn snapshot() -> String {
    serde_json::to_string(SOURCES.get().expect("Load catalogue first")).unwrap()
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
    // Custom files may leave out research projects.
    let projects: Vec<Technology> = serde_json::from_str(DEFAULT_TREE).unwrap();
    for (id, original) in defaults.items {
        if projects.iter().any(|t| t.id == id) {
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
            && (c.production.common.iter().chain(&c.production.rich))
                .all(|v| (0..=1_000_000).contains(v))
            && (0..=1_000_000).contains(&c.production.setup_minutes)
            && c.surplus_price.iter().all(|v| (0..=10_000).contains(v))
            && (0..=1_000_000).contains(&c.starting_tokens)
            && (0..=1_000_000).contains(&c.lesson)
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
    pub branch: String,
    pub min_investment: i64,
    pub requires: Vec<String>,
    pub unlocks: Vec<String>,
    /// The row of the research screen. Without one, a project continues the row of a project
    /// it requires.
    #[serde(default)]
    pub track: String,
    /// The picture on the research screen, a mesh of the client.
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub build_pct: i64,
    #[serde(default)]
    pub train_pct: i64,
    /// Road intersections added to the sight of every army.
    #[serde(default)]
    pub troop_sight: usize,
    /// Road intersections added to the sight of radar posts.
    #[serde(default)]
    pub tower_sight: usize,
    /// More spies that a government can have at once.
    #[serde(default)]
    pub spies: u32,
    /// Points off the risk that its own spies are caught.
    #[serde(default)]
    pub cover: u32,
    /// Points on the risk of every foreign spy in its provinces.
    #[serde(default)]
    pub watch: u32,
    /// Whoever it catches spies for it from then on.
    #[serde(default)]
    pub turns: bool,
}
impl Technology {
    /// What the project gives, in a few words each. Add a line here with every new effect.
    pub fn effects(&self) -> Vec<String> {
        let mut list: Vec<String> = self
            .unlocks
            .iter()
            .map(|id| match id.as_str() {
                "rangers" => t!("catalog.unlocks_rangers_at_their").into(),
                "amphibians" => t!("catalog.unlocks_amphibians_at_their").into(),
                "siege_ship" => t!("catalog.unlocks_siege_ships_which").into(),
                "artillery" => t!("catalog.unlocks_artillery").into(),
                "bunker" => t!("catalog.unlocks_command_bunkers").into(),
                "trap" => t!("catalog.unlocks_traps").into(),
                "spy_sabotage" => t!("catalog.unlocks_sabotage").into(),
                "spy_influence" => t!("catalog.unlocks_rumors").into(),
                "spy_revolt" => t!("catalog.unlocks_revolts").into(),
                _ => t!("catalog.unlocks", id.replace('_', " ")),
            })
            .collect();
        if self.build_pct > 0 {
            list.push(t!("catalog.building_takes_less_time", self.build_pct))
        }
        if self.train_pct > 0 {
            list.push(t!("catalog.training_takes_less_time", self.train_pct))
        }
        if self.troop_sight > 0 {
            list.push(t!("catalog.troop_sight", self.troop_sight))
        }
        if self.tower_sight > 0 {
            list.push(t!("catalog.tower_sight", self.tower_sight))
        }
        if self.spies > 0 {
            list.push(t!("catalog.more_spies", self.spies))
        }
        if self.cover > 0 {
            list.push(t!("catalog.spy_cover", self.cover))
        }
        if self.watch > 0 {
            list.push(t!("catalog.spy_watch", self.watch))
        }
        if self.turns {
            list.push(t!("catalog.spies_turn").into())
        }
        list
    }
}
pub static TREE: LazyLock<Vec<Technology>> = LazyLock::new(|| {
    let tree: Vec<Technology> = serde_json::from_str(SOURCES.get().map_or(DEFAULT_TREE, |v| &v.1))
        .expect("Invalid research.json");
    let mut ids = std::collections::BTreeSet::new();
    let mut unlocks = std::collections::BTreeSet::new();
    for t in &tree {
        assert!(
            !t.branch.is_empty()
                && !t.branch.contains(['<', '>', '&'])
                && (0..=1_000_000_000).contains(&t.min_investment)
                && !t.name.contains(['<', '>', '&'])
                && !t.track.contains(['<', '>', '&'])
                && t.model.bytes().all(|c| c.is_ascii_alphanumeric())
                && (0..=80).contains(&t.train_pct)
                && (0..=80).contains(&t.build_pct)
                && t.troop_sight <= 3
                && t.tower_sight <= 3
                && t.spies <= 10
                && t.cover <= 100
                && t.watch <= 100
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
    let mut capital = 0;
    for t in &tree {
        assert!(
            tree.iter()
                .all(|other| other.level.cmp(&t.level)
                    == other.min_investment.cmp(&t.min_investment)),
            "Each research level needs one increasing investment threshold"
        );
    }
    for _ in 0..tree.len() {
        let t = tree
            .iter()
            .find(|t| {
                !available.contains(&t.id)
                    && t.min_investment <= capital
                    && t.requires.iter().all(|id| available.contains(id))
            })
            .expect("Unreachable research level or prerequisite cycle");
        available.insert(t.id.clone());
        capital += item(&t.id).gold;
    }
    tree
});

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Development {
    pub tokens: i64,
    pub reserve: Stock,
    pub completed: Vec<String>,
    #[serde(default)]
    pub invested: i64,
    #[serde(default)]
    pub funding: BTreeMap<String, i64>,
    // Version 11 campaigns paid in full on starting a project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<(String, i64)>,
    /// Trained spies, at home or on a mission.
    #[serde(default = "crate::espionage::first_spies")]
    pub spies: u32,
    /// When each spy in training is ready.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recruits: Vec<i64>,
    /// What a player may know of the counter-espionage of others. The host keeps none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masked_watch: Option<u32>,
}
impl Default for Development {
    fn default() -> Self {
        Self {
            tokens: PRICES.starting_tokens,
            reserve: [0, 0, 0, 100, 140, 60, 80, 80],
            completed: vec![],
            invested: 0,
            funding: BTreeMap::new(),
            project: None,
            spies: crate::espionage::first_spies(),
            recruits: vec![],
            masked_watch: None,
        }
    }
}
impl Task {
    pub fn catalog_id(self, c: &Camp) -> Result<&'static str, String> {
        Ok(match self {
            Self::Build(_, k) => BUILDINGS[k as usize],
            Self::Improve(i) => BUILDINGS[c.building(i)?.kind as usize],
            Self::Train(_) | Self::Special(_) => {
                BRANCH[self.recruit(c).ok_or(t!("camp.select_training_building"))?]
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
    pub fn level(&self) -> usize {
        TREE.iter()
            .filter(|t| self.invested >= t.min_investment)
            .map(|t| t.level)
            .max()
            .unwrap_or(1)
    }
    pub fn paid(&self, id: &str) -> i64 {
        self.funding.get(id).copied().unwrap_or(0)
    }
    pub fn migrate_research(&mut self) {
        if let Some((id, _)) = self.project.take()
            && !self.completed.contains(&id)
        {
            self.completed.push(id);
        }
        self.invested = self
            .completed
            .iter()
            .filter_map(|id| PRICES.items.get(id))
            .map(|v| v.gold)
            .sum();
    }

    pub fn check(&self, id: &str) -> Result<(), String> {
        if let Some(t) = TREE
            .iter()
            .find(|t| t.unlocks.iter().any(|u| u == id) && !self.completed.contains(&t.id))
        {
            return Err(format!(
                "{} · {}",
                t!("catalog.requires", known(&t.name)),
                t!("catalog.research_lv", t.level)
            ));
        }
        Ok(())
    }
    /// What the finished projects add up to.
    pub fn gained(&self, field: fn(&Technology) -> u32) -> u32 {
        let done = TREE.iter().filter(|t| self.completed.contains(&t.id));
        done.map(field).sum()
    }
    pub fn bonus(&self, build: bool) -> i64 {
        TREE.iter()
            .filter(|t| self.completed.contains(&t.id))
            .map(|t| if build { t.build_pct } else { t.train_pct })
            .sum::<i64>()
            .clamp(0, 80)
    }
}
impl Game {
    /// Minutes that a construction or a training takes with the research and the talents of a
    /// government.
    pub fn work_minutes(&self, r: usize, minutes: i64, build: bool) -> i64 {
        let m = self.mods(r);
        let talent = if build { m.build } else { m.train };
        let less = (self.network.regions[r].bonus(build) - talent).clamp(0, 80);
        ((minutes * (100 - less) + 99) / 100).max(1)
    }
    pub fn study_check(&self, t: &Technology) -> Result<(), String> {
        let r = self.region;
        let d = &self.network.regions[r];
        if d.completed.contains(&t.id) {
            return Err(t!("catalog.completed").into());
        }
        if d.invested < t.min_investment {
            return Err(t!(
                "catalog.invest_more_gold_reach",
                t.min_investment - d.invested,
                t.level
            ));
        }
        for id in &t.requires {
            if !d.completed.contains(id) {
                return Err(t!(
                    "catalog.requires",
                    known(&TREE.iter().find(|t| t.id == *id).unwrap().name)
                ));
            }
        }
        Ok(())
    }
    pub fn study(&mut self, id: String) -> Result<(), String> {
        let tech = TREE
            .iter()
            .find(|t| t.id == id)
            .ok_or(t!("catalog.unknown_research"))?;
        let paid = self.network.regions[self.region].paid(&id);
        self.invest_tech(tech.id.clone(), (item(&id).gold - paid).max(0), paid)
    }
    pub fn invest_tech(&mut self, id: String, amount: i64, expected: i64) -> Result<(), String> {
        let t = TREE
            .iter()
            .find(|t| t.id == id)
            .ok_or(t!("catalog.unknown_research"))?;
        self.study_check(t)?;
        let r = self.region;
        let price = item(&id);
        let paid = self.network.regions[r].paid(&id);
        let left = (price.gold - paid).max(0);
        if expected != paid || amount < 0 || amount > left || amount == 0 && left > 0 {
            return Err(t!("catalog.review_current_investment").into());
        }
        let done = amount == left;
        self.pay((amount, if done { price.power } else { 0 }))?;
        let d = &mut self.network.regions[r];
        d.invested += amount;
        if done {
            d.funding.remove(&id);
            d.completed.push(id);
        } else {
            d.funding.insert(id, paid + amount);
        }
        let message = if done {
            t!("catalog.unlocked", known(&t.name))
        } else {
            t!("catalog.gold_invested", number(amount), known(&t.name))
        };
        self.whisper("star", message, None, &[r]);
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
            0
        } else {
            self.work_minutes(self.region, minutes, t.construction())
        };
        Ok((price, extra, minutes))
    }
    pub fn rush(&mut self, w: &crate::geo::World, i: usize, key: u32) -> Result<(), String> {
        if !self.owns(i) {
            return Err(t!("catalog.select_own_construction").into());
        }
        let c = &self.camps[i];
        let j = c
            .queue
            .iter()
            .find(|j| j.task.construction())
            .filter(|j| j.id == key)
            .ok_or(t!("catalog.select_active_construction"))?;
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
            return Err(t!("catalog.not_enough_campaign_tokens").into());
        }
        d.tokens -= cost;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conquest {
    pub area_minutes: i64,
    /// Time a capital takes compared with any other province, in percent.
    pub capital_pct: i64,
    pub below: Vec<[i64; 2]>,
    pub neutral_happiness: i64,
    pub full_happiness_pct: i64,
    /// A reputation that neither helps nor hinders an attacker.
    pub neutral_reputation: i64,
    /// Time a conquest takes at no reputation and at full reputation, in percent.
    pub hated_pct: i64,
    pub loved_pct: i64,
    /// Strength the defenders gain at no reputation and lose at full reputation, in percent.
    pub reputation_defense_pct: i64,
}
pub static CONQUEST: LazyLock<Conquest> = LazyLock::new(|| {
    let c: Conquest = serde_json::from_str(SOURCES.get().map_or(DEFAULT_CONQUEST, |v| &v.2))
        .expect("Invalid conquest.json");
    assert!(
        (1..=100000).contains(&c.area_minutes)
            && (100..=1000).contains(&c.capital_pct)
            && (1..100).contains(&c.neutral_happiness)
            && (100..=1000).contains(&c.full_happiness_pct)
            && (1..100).contains(&c.neutral_reputation)
            && (100..=1000).contains(&c.hated_pct)
            && (1..=100).contains(&c.loved_pct)
            && (0..=90).contains(&c.reputation_defense_pct)
            && c.below
                .iter()
                .all(|[h, p]| (1..=c.neutral_happiness).contains(h) && (1..=100).contains(p))
            && c.below.windows(2).all(|a| a[0][0] < a[1][0]),
        "Invalid conquest thresholds"
    );
    c
});
pub fn conquest_pct(happiness: u32) -> i64 {
    let c = &*CONQUEST;
    let h = i64::from(happiness.min(100));
    if h < c.neutral_happiness {
        return c
            .below
            .iter()
            .find(|[upper, _]| h < *upper)
            .map_or(100, |v| v[1]);
    }
    100 + (h - c.neutral_happiness) * (c.full_happiness_pct - 100) / (100 - c.neutral_happiness)
}
