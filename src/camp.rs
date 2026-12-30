//! Provincial construction and recruitment. The shared planner drives both
//! UI quotes and server validation. All work and yields use integer units.
use crate::{
    catalog::good,
    game::{Game, MAX_MEN, Mission, Scale, number},
    geo::World,
    neutrality::Loss,
    passage::Travel,
    shipping::Trip,
    weather::Weather,
};
use serde::{Deserialize, Serialize};

/// Infantry, armor, artillery, and the specialists that research unlocks: rangers on foot and
/// amphibious vehicles.
pub const BRANCHES: usize = 5;
pub type Army = [u32; BRANCHES];
pub type Levels = [u8; 3];
pub const MODELS: [&str; BRANCHES] = ["soldier", "cavalry", "cannon", "ranger", "amphibian"];
/// The regional level each branch fights at. Specialists share it with the branch of their
/// training building.
pub const SCHOOL: [usize; BRANCHES] = [0, 1, 2, 0, 1];
/// Soldiers on foot. Only they can occupy land. The other branches are vehicles.
pub const FOOT: [bool; BRANCHES] = [true, false, false, true, false];
/// Strength of each branch in fair weather.
pub const POWER: [u64; BRANCHES] = [100, 160, 130, 90, 130];
/// Extra strength of vehicles, in percent, against an enemy entirely on foot.
pub const SHOCK: u64 = 50;
pub const BATCH: Army = [1; BRANCHES];
/// The name of a branch.
pub fn unit(u: usize) -> &'static str {
    [
        t!("unit.infantry"),
        t!("unit.armor"),
        t!("unit.artillery"),
        t!("unit.rangers"),
        t!("unit.amphibians"),
    ][u]
}
/// So many of a branch, such as "5 Infantry".
pub fn units(n: u32, u: usize) -> String {
    let n = number(n as i64);
    match u {
        0 => t!("units.infantry", n),
        1 => t!("units.armor", n),
        2 => t!("units.artillery", n),
        3 => t!("units.rangers", n),
        _ => t!("units.amphibians", n),
    }
}
impl Scale {
    pub fn batch(self) -> Army {
        match self {
            Self::Units => BATCH,
            Self::Legacy => [500, 250, 100, 400, 200],
        }
    }
    pub fn penetration(self) -> u32 {
        match self {
            Self::Units => 8,
            Self::Legacy => 4,
        }
    }
}
pub const LIMIT: u8 = 3;
pub const MAX_WORKERS: u32 = 24;
pub const MAX_STOCK: i64 = 9999;
pub const PLOTS: usize = 6;
const BUILDERS: usize = PLOTS;
const HALL: usize = PLOTS + 1;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Barracks,
    Stable,
    Foundry,
    Tower,
    Castle,
}
pub const KINDS: [Kind; 5] = [
    Kind::Barracks,
    Kind::Stable,
    Kind::Foundry,
    Kind::Tower,
    Kind::Castle,
];
impl Kind {
    pub fn name(self) -> &'static str {
        [
            t!("kind.barracks"),
            t!("kind.motor_pool"),
            t!("kind.arsenal"),
            t!("kind.radar_post"),
            t!("kind.command_bunker"),
        ][self as usize]
    }
    pub fn model(self) -> &'static str {
        ["barracks", "stable", "foundry", "tower", "castle"][self as usize]
    }
    pub fn unit(self) -> Option<usize> {
        let i = self as usize;
        (i < 3).then_some(i)
    }
    /// The weather specialists this building also trains once they are researched.
    pub fn specialist(self) -> Option<usize> {
        match self {
            Self::Barracks => Some(3),
            Self::Stable => Some(4),
            _ => None,
        }
    }
    pub fn bonus(self, scale: Scale) -> u32 {
        match scale {
            Scale::Units => [0, 0, 0, 9, 24][self as usize],
            Scale::Legacy => [0, 0, 0, 450, 1200][self as usize],
        }
    }
    pub fn cost(self) -> Price {
        crate::catalog::item(crate::catalog::BUILDINGS[self as usize]).price()
    }
    fn work(self) -> i64 {
        crate::catalog::item(crate::catalog::BUILDINGS[self as usize]).minutes
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Building {
    pub kind: Kind,
    pub level: u8,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Price(pub i64, pub i64, pub i64, pub i64);
impl Price {
    pub fn materials(self) -> [i64; 3] {
        [self.1, self.2, self.3]
    }
    fn times(self, n: i64) -> Self {
        Self(self.0 * n, self.1 * n, self.2 * n, self.3 * n)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Task {
    Build(usize, Kind),
    Improve(usize),
    Train(usize),
    Research(usize),
    Hire,
    /// Train the building's weather specialists.
    Special(usize),
}
impl Task {
    pub fn lane(self) -> usize {
        match self {
            Self::Build(..) | Self::Improve(_) => BUILDERS,
            Self::Train(i) | Self::Special(i) | Self::Research(i) => i,
            Self::Hire => HALL,
        }
    }
    pub fn site(self) -> Option<usize> {
        match self {
            Self::Build(i, _)
            | Self::Improve(i)
            | Self::Train(i)
            | Self::Special(i)
            | Self::Research(i) => Some(i),
            Self::Hire => None,
        }
    }
    /// The branch a training order recruits.
    pub fn recruit(self, c: &Camp) -> Option<usize> {
        match self {
            Self::Train(i) => c.building(i).ok()?.kind.unit(),
            Self::Special(i) => c.building(i).ok()?.kind.specialist(),
            _ => None,
        }
    }
    pub fn label(self, c: &Camp, scale: Scale) -> String {
        match self {
            Self::Build(_, kind) => t!("camp.build", kind.name()),
            Self::Improve(i) => t!("camp.upgrade", c.plots[i].unwrap().kind.name()),
            Self::Train(_) | Self::Special(_) => {
                let u = self.recruit(c).unwrap();
                t!("camp.train", units(scale.batch()[u], u))
            }
            Self::Research(i) => t!(
                "camp.upgrade",
                unit(c.plots[i].unwrap().kind.unit().unwrap())
            ),
            Self::Hire => t!("camp.hire_worker").into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Job {
    #[serde(default)]
    pub industry: [i64; 5],
    pub task: Task,
    pub price: Price,
    pub total: i64,
    pub left: i64,
    #[serde(default)]
    pub id: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Camp {
    /// Public defense total in player snapshots that omit the unit roster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masked_defense: Option<u64>,
    /// The part of that total that vehicles contribute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masked_vehicles: Option<u64>,
    #[serde(default)]
    pub disrupted_until: i64,
    #[serde(default)]
    pub sites: [Option<usize>; PLOTS],
    #[serde(deserialize_with = "roll_call")]
    pub army: Army,
    pub plots: [Option<Building>; PLOTS],
    pub workers: u32,
    #[serde(default)]
    pub fishing: u32,
    #[serde(default)]
    pub post: Option<crate::field::Post>,
    /// The good this province works on. Until its owner chooses, it is what the land suits best.
    #[serde(default)]
    pub product: Option<usize>,
    /// What the sites made is paid until this moment. It lies ahead while they are being set up.
    #[serde(default)]
    pub product_from: i64,
    pub assigned: [u32; 4],
    // Each point of material is five worker-minutes, so partial work survives reassignments.
    pub stores: [i64; 3],
    pub queue: Vec<Job>,
    /// Newly trained companies either stay here or march to this friendly neighbor.
    #[serde(default)]
    pub rally: Option<usize>,
    #[serde(default)]
    next_job: u32,
}
impl Camp {
    pub fn new(troops: u32, capital: bool) -> Self {
        let mut plots = [None; PLOTS];
        if capital {
            plots[0] = Some(Building {
                kind: Kind::Barracks,
                level: 1,
            });
            plots[1] = Some(Building {
                kind: Kind::Stable,
                level: 1,
            });
        }
        Self {
            masked_defense: None,
            masked_vehicles: None,
            disrupted_until: 0,
            sites: [None; PLOTS],
            army: infantry(troops),
            plots,
            workers: 12,
            fishing: 0,
            post: None,
            product: None,
            product_from: 0,
            assigned: [3, 3, 2, 3],
            stores: [1800, 1900, 1600],
            queue: vec![],
            rally: None,
            next_job: 0,
        }
    }
    pub fn idle(&self) -> u32 {
        self.workers - self.fishing - self.assigned.iter().sum::<u32>()
    }
    pub fn fort(&self, scale: Scale) -> u32 {
        if self.disrupted_until != 0 {
            return 0;
        }
        self.plots
            .iter()
            .flatten()
            .map(|b| b.kind.bonus(scale) * b.level as u32)
            .sum()
    }
    pub fn building(&self, i: usize) -> Result<Building, String> {
        self.plots
            .get(i)
            .copied()
            .flatten()
            .ok_or_else(|| t!("camp.select_completed_building").into())
    }
    pub fn slot(&self, kind: Kind) -> Option<usize> {
        self.plots
            .iter()
            .position(|p| p.is_some_and(|b| b.kind == kind))
    }
    pub fn building_job(&self, i: usize) -> Option<&Job> {
        self.queue
            .iter()
            .find(|j| j.task.site() == Some(i) && j.task.lane() == BUILDERS)
    }
    pub fn empty(&self, i: usize) -> bool {
        i < PLOTS && self.plots[i].is_none() && self.building_job(i).is_none()
    }
    pub fn rate(&self, t: Task) -> i64 {
        if t.lane() == BUILDERS {
            self.assigned[3] as i64
        } else {
            1
        }
    }
    pub fn eta(&self, index: usize) -> i64 {
        let t = self.queue[index].task;
        self.queue[..=index]
            .iter()
            .filter(|j| j.task.lane() == t.lane())
            .map(|j| (j.left + self.rate(t) - 1) / self.rate(t))
            .sum()
    }
    pub fn next(&self) -> Option<i64> {
        (0..self.queue.len()).map(|i| self.eta(i)).min()
    }
    pub fn quote(&self, t: Task, levels: Levels) -> Result<(Price, i64), String> {
        match t {
            Task::Build(_, k) => Ok((k.cost(), k.work())),
            Task::Improve(i) => {
                let b = self.building(i)?;
                Ok((
                    b.kind.cost().times(b.level as i64),
                    b.kind.work() * b.level as i64,
                ))
            }
            Task::Hire => {
                let p = crate::catalog::item("worker");
                Ok((p.price(), p.minutes))
            }
            Task::Research(i) => {
                let u = self.building(i)?.kind.unit();
                let lv = levels[u.ok_or(t!("camp.select_training_building"))?] as i64;
                Ok((crate::catalog::item("unit_upgrade").price().times(lv), 0))
            }
            Task::Train(i) | Task::Special(i) => {
                let b = self.building(i)?;
                let u = t.recruit(self).ok_or(t!("camp.select_training_building"))?;
                let unit = crate::catalog::item(crate::catalog::BRANCH[u]);
                Ok((unit.price(), (unit.minutes / b.level as i64).max(1)))
            }
        }
    }
    fn advance(&mut self, dt: i64, harvest: [i64; 3], inbound: [i64; 3]) {
        for (i, incoming) in inbound.into_iter().enumerate() {
            self.stores[i] = (self.stores[i] + harvest[i]).min((MAX_STOCK - incoming) * 5)
        }
        let mut busy = [false; PLOTS + 2];
        for job in &mut self.queue {
            let lane = job.task.lane();
            if !busy[lane] {
                busy[lane] = true;
                job.left -= dt
                    * if lane == BUILDERS {
                        self.assigned[3] as i64
                    } else {
                        1
                    }
            }
        }
    }
    pub fn reserved(&self, scale: Scale) -> u32 {
        self.queue
            .iter()
            .filter_map(|j| Some(scale.batch()[j.task.recruit(self)?]))
            .sum()
    }
}

pub fn count(army: Army) -> u32 {
    army.iter().sum()
}
/// Soldiers on foot in an army.
pub fn humans(army: Army) -> u32 {
    army.iter()
        .zip(FOOT)
        .filter(|(_, f)| *f)
        .map(|(n, _)| n)
        .sum()
}
/// An army of ordinary infantry.
pub const fn infantry(men: u32) -> Army {
    let mut army = [0; BRANCHES];
    army[0] = men;
    army
}
/// Reads an army from a save or an order. Those written before the specialists list three
/// branches.
pub fn roll_call<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Army, D::Error> {
    let list = Vec::<u32>::deserialize(d)?;
    if !(3..=BRANCHES).contains(&list.len()) {
        return Err(serde::de::Error::invalid_length(
            list.len(),
            &"one number for each branch",
        ));
    }
    let mut army = Army::default();
    army[..list.len()].copy_from_slice(&list);
    Ok(army)
}
pub fn main_unit(army: Army) -> usize {
    (0..BRANCHES).max_by_key(|&u| army[u]).unwrap()
}
pub fn roster(army: Army, levels: Levels) -> String {
    army.iter()
        .enumerate()
        .filter(|(_, n)| **n != 0)
        .map(|(i, &n)| t!("camp.lv", units(n, i), levels[SCHOOL[i]]))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Used by both the dispatch preview and arrival resolution.
pub struct Battle {
    pub attack: u32,
    pub defense: u32,
    pub survivors: Army,
}
impl Battle {
    pub fn won(&self) -> bool {
        self.attack > self.defense
    }
    /// What is left of troops who held their place in this battle.
    pub fn held(&self, army: Army) -> Army {
        let men = u64::from(count(army));
        let losses = men * u64::from(self.attack) * 3 / (u64::from(self.defense.max(1)) * 4);
        resize(army, (men - losses) as u32)
    }
}
/// Scale all branches together, distributing rounding remainders deterministically.
pub fn resize(army: Army, total: u32) -> Army {
    let n = count(army) as u64;
    if n == 0 {
        return infantry(total);
    }
    let mut carried = 0;
    army.map(|v| {
        let a = total as u64 * v as u64 + carried;
        carried = a % n;
        (a / n) as u32
    })
}
/// Losses never take the last soldier on foot of a mixed army that won: without one the
/// vehicles could not occupy what they conquered.
pub(crate) fn keep_foot(before: Army, mut after: Army) -> Army {
    if humans(before) > 0 && humans(after) == 0 && count(after) > 0 {
        let vehicle = main_unit(after);
        let soldier = if before[0] >= before[3] { 0 } else { 3 };
        after[vehicle] -= 1;
        after[soldier] += 1;
    }
    after
}
/// "5 infantry, 2 armor" for reports. An empty garrison has no troops.
pub fn inventory(army: Army) -> String {
    let list: Vec<_> = army
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(u, &n)| t!("word.lower", units(n, u)))
        .collect();
    if list.is_empty() {
        t!("camp.no_troops").into()
    } else {
        list.join(", ")
    }
}
/// What an army brings to a battle: its soldiers on foot and its vehicles apart, because
/// vehicles hit harder the more of the enemy fights on foot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Force {
    pub foot: u64,
    pub vehicles: u64,
}
impl Force {
    /// Points of an army at these levels. The weather takes or adds a percentage by branch.
    pub fn new(army: Army, levels: Levels, weather: [u64; BRANCHES]) -> Self {
        let mut f = Self::default();
        for i in 0..BRANCHES {
            let points = army[i] as u64
                * POWER[i]
                * (100 + 25 * (levels[SCHOOL[i]] as u64 - 1))
                * weather[i]
                / 100;
            if FOOT[i] {
                f.foot += points
            } else {
                f.vehicles += points
            }
        }
        f
    }
    pub fn total(self) -> u64 {
        self.foot + self.vehicles
    }
    /// The same army with only part of its strength, in percent.
    pub fn tired(self, vigor: i64) -> Self {
        let [foot, vehicles] = [self.foot, self.vehicles].map(|v| v * vigor as u64 / 100);
        Self { foot, vehicles }
    }
    /// Points against an enemy. Vehicles gain up to `SHOCK` percent.
    pub fn against(self, enemy: Self) -> u64 {
        self.total() + self.shock(enemy)
    }
    /// Two forces side by side.
    pub fn with(self, other: Self) -> Self {
        Self {
            foot: self.foot + other.foot,
            vehicles: self.vehicles + other.vehicles,
        }
    }
    /// The points vehicles gain because part of the enemy fights on foot.
    pub fn shock(self, enemy: Self) -> u64 {
        self.vehicles * enemy.foot * SHOCK / (enemy.total().max(1) * 100)
    }
}
/// Keep the advantages of each branch even for a single unit.
pub(crate) fn points(scale: Scale) -> u64 {
    if scale == Scale::Units { 1000 } else { 10000 }
}
pub fn strength(army: Army, levels: Levels, scale: Scale) -> u32 {
    (Force::new(army, levels, [100; BRANCHES]).total() / points(scale)) as u32
}
pub fn march_minutes(base: i64, army: Army) -> i64 {
    if army[2] > 0 {
        base * 5 / 4
    } else if humans(army) == 0 && count(army) > 0 {
        (base * 2 / 3).max(1)
    } else {
        base
    }
}

impl Game {
    pub fn migrate(&mut self, w: &World) -> Result<(), String> {
        if self.provinces.len() != w.places.len()
            || self.regions.len() != 20
            || self.region >= 20
            || self.provinces.iter().any(|p| {
                p.owner >= 20
                    || !(1..=self.scale.population_limit()).contains(&p.population)
                    || p.troops > MAX_MEN
            })
            || !(1..=crate::game::SAVE_VERSION).contains(&self.version)
        {
            return Err("Incompatible campaign".into());
        }
        if self.version == 1 {
            self.camps = self
                .provinces
                .iter()
                .zip(&w.places)
                .map(|(p, place)| Camp::new(p.troops, place.capital()))
                .collect();
            for o in &mut self.orders {
                o.army = infantry(o.men)
            }
        }
        if self.version < 6 {
            // Older cargo followed province seats. Keep its timing on the nearest road route.
            for s in &mut self.trade.shipments {
                let (a, b) = s.deal.endpoints();
                if a != b && a.max(b) < w.places.len() {
                    s.trip = w.itinerary(a, b)
                }
            }
        }
        if self.version < 8 {
            // Attacks under way before wars existed belong to a war from now on.
            let fights: Vec<(usize, usize)> = self
                .orders
                .iter()
                .filter(|o| o.kind == Mission::Attack)
                .filter_map(|o| Some((o.region, o.defender?)))
                .chain(self.sieges.iter().map(|s| (s.region, s.defender)))
                .collect();
            for (a, b) in fights {
                if a != b && a.max(b) < 20 && !self.diplomacy.at_war(a, b) {
                    self.diplomacy.wars.push(crate::treaty::War {
                        attacker: a,
                        defender: b,
                        cause: crate::treaty::Casus::Surprise,
                        since: self.now,
                        score: 0,
                    })
                }
            }
        }
        let legacy_victory = self.version < 9;
        let timed_research = self.version < 12;
        if timed_research {
            for d in &mut self.network.regions {
                d.migrate_research();
            }
        }
        self.version = crate::game::SAVE_VERSION;
        self.number_orders();
        self.migrate_capitals(w)?;
        self.settle_scouts();
        if self.camps.len() != self.provinces.len()
            || self
                .camps
                .iter()
                .zip(&self.provinces)
                .any(|(c, p)| count(c.army) != p.troops)
        {
            return Err("Garrison totals disagree with the save".into());
        }
        if self
            .levels
            .iter()
            .flatten()
            .any(|v| !(1..=LIMIT).contains(v))
        {
            return Err("Invalid troop level".into());
        }
        for (i, c) in self.camps.iter_mut().enumerate() {
            if c.rally.is_some_and(|to| {
                !w.places[i].neighbors.contains(&to)
                    || self.provinces[to].owner != self.provinces[i].owner
            }) {
                c.rally = None;
            }
            if c.next_job == 0 {
                for job in &mut c.queue {
                    job.id = c.next_job;
                    c.next_job += 1;
                }
            }
            if c.masked_defense.is_some()
                || c.masked_vehicles.is_some()
                || c.stores.iter().any(|&v| !(0..=MAX_STOCK * 5).contains(&v))
                || c.product.is_some_and(|k| k >= crate::catalog::GOODS)
                || c.workers > MAX_WORKERS
                || c.fishing > 3
                || c.fishing as u64 + c.assigned.iter().map(|&n| n as u64).sum::<u64>()
                    > c.workers as u64
                || c.plots
                    .iter()
                    .flatten()
                    .any(|b| !(1..=LIMIT).contains(&b.level))
                || c.queue.iter().any(|j| {
                    j.left <= 0
                        || j.left > j.total
                        || c.rate(j.task) == 0
                        || match j.task {
                            Task::Build(site, _) => site >= PLOTS || c.plots[site].is_some(),
                            Task::Improve(site) => c.building(site).is_err(),
                            Task::Research(site) => {
                                c.building(site).ok().and_then(|b| b.kind.unit()).is_none()
                            }
                            Task::Train(_) | Task::Special(_) => j.task.recruit(c).is_none(),
                            Task::Hire => false,
                        }
                })
            {
                return Err(format!("Invalid camp in {}", w.places[i].city()));
            }
            // Prepaid upgrades from a timed campaign have already met their funding goal.
            if timed_research {
                let r = self.provinces[i].owner;
                c.queue.retain(|j| {
                    let Task::Research(slot) = j.task else {
                        return true;
                    };
                    let u = c.plots[slot].unwrap().kind.unit().unwrap();
                    self.levels[r][u] = (self.levels[r][u] + 1).min(LIMIT);
                    self.network.regions[r].invested += j.price.0;
                    false
                });
            }
        }
        self.move_warehouses(w);
        self.upgrade_market();
        self.close_stalls();
        self.check_network(w)?;
        self.check_field()?;
        self.found_ports(w);
        self.check_harbors(w)?;
        self.check_sieges(w)?;
        self.check_chains(w)?;
        self.check_diplomacy()?;
        self.check_treaties(w)?;
        self.check_politics(w)?;
        self.settle_talents();
        self.check_treasury()?;
        self.check_peace()?;
        self.check_neutrals()?;
        self.check_homes()?;
        self.check_players()?;
        self.check_messages()?;
        self.check_routes(w)?;
        self.check_trade(w)?;
        self.migrate_victory(legacy_victory)
    }
    /// The strength of a garrison. It fights from shelter, whatever the weather.
    pub(crate) fn garrison(&self, i: usize) -> Force {
        let p = &self.provinces[i];
        let c = &self.camps[i];
        let (total, vehicles) = if let Some(total) = c.masked_defense {
            (total, c.masked_vehicles.unwrap_or(0))
        } else {
            let f = Force::new(c.army, self.levels[p.owner], [100; BRANCHES]);
            let [men, vehicles] = [f.total(), f.vehicles]
                .map(|v| v / points(self.scale) * (110 + p.happiness / 5) as u64 / 100);
            (men + c.cover(self.scale) as u64, vehicles)
        };
        Force {
            foot: total - vehicles.min(total),
            vehicles: vehicles.min(total),
        }
    }
    /// What a garrison has left at a minute if its government broke the opening peace.
    fn garrison_on(&self, i: usize, when: i64) -> Force {
        self.garrison(i)
            .tired(self.vigor(self.provinces[i].owner, when))
    }
    pub fn defense_at(&self, i: usize, attacker: Army) -> u32 {
        self.defense_with(i, self.garrison_on(i, self.now), attacker)
    }
    /// The same for a garrison that may have friends beside it.
    fn defense_with(&self, i: usize, garrison: Force, attacker: Army) -> u32 {
        let p = &self.provinces[i];
        let bonus = self.camps[i]
            .fort(self.scale)
            .saturating_sub(attacker[2] * self.scale.penetration());
        let doctrine = (100 + self.mods(p.owner).defense).max(0) as u64;
        // The share on foot, whoever attacks and whatever the weather.
        let enemy = Force::new(attacker, [1; 3], [100; BRANCHES]);
        ((garrison.against(enemy) + bonus as u64) * self.rules.defense_pct as u64 / 100 * doctrine
            / 100) as u32
    }
    /// Attack strength against an enemy with the attacker's doctrine, out in the weather.
    pub fn attack_strength(&self, region: usize, army: Army, enemy: Force, sky: Weather) -> u32 {
        self.attack_on(region, army, enemy, sky, self.now)
    }
    fn attack_on(&self, region: usize, army: Army, enemy: Force, sky: Weather, when: i64) -> u32 {
        let doctrine = (100 + self.mods(region).attack).max(0) as u64;
        let force =
            Force::new(army, self.levels[region], sky.strength()).tired(self.vigor(region, when));
        (force.against(enemy) / points(self.scale) * doctrine / 100) as u32
    }
    /// Both sides of a fight for the troops and barricades of a road intersection. Everybody
    /// who defends it fights together. On friendly ground these are only the guests.
    pub fn skirmish(
        &self,
        w: &World,
        region: usize,
        army: Army,
        a: usize,
        n: &crate::network::Node,
        when: i64,
    ) -> (u32, u32) {
        let holder = n.occupier.unwrap_or(self.provinces[n.province].owner);
        let foes = self.opponents(w, a, region);
        let held = holder != region && !self.friends(holder, region);
        let side = |r: usize, army: Army| {
            Force::new(army, self.levels[r], [100; BRANCHES]).tired(self.vigor(r, when))
        };
        let mut enemy = Force::default();
        if held {
            enemy = side(holder, n.army)
        }
        for g in self.guests_at(w, a).filter(|g| foes.contains(&g.region)) {
            enemy = enemy.with(side(g.region, g.army))
        }
        let ours = Force::new(army, [1; 3], [100; BRANCHES]);
        (
            self.attack_on(region, army, enemy, self.weather_on(w, a, when), when),
            (enemy.against(ours) / points(self.scale)) as u32 + u32::from(held && n.barricade) * 15,
        )
    }
    /// Minutes a column needs for a march under the region's policies in fair weather.
    pub fn march_time(&self, region: usize, base: i64, army: Army) -> i64 {
        (march_minutes(base, army) * (100 + self.mods(region).march) / 100).max(1)
    }
    /// A battle for a province that begins now.
    pub fn battle(&self, region: usize, to: usize, army: Army) -> Battle {
        self.battle_at(region, to, army, self.now)
    }
    /// A battle for a province in the weather of the minute it begins.
    pub fn battle_at(&self, region: usize, to: usize, army: Army, when: i64) -> Battle {
        let garrison = self
            .garrison_on(to, when)
            .with(self.backing(to, region, when));
        let attack = self.attack_on(region, army, garrison, self.weather(to, when), when);
        // The people help an attacker they like and stand by the garrison against one they do not.
        let resistance = crate::reputation::resistance_pct(self.reputation(to, region)) as u64;
        let defense = (u64::from(self.defense_with(to, garrison, army)) * resistance / 100) as u32;
        let mut battle = Battle {
            attack,
            defense,
            survivors: army,
        };
        battle.survivors = if battle.won() {
            let losses = count(army) as u64 * defense as u64 / attack as u64;
            keep_foot(army, resize(army, count(army) - losses as u32))
        } else if self.camps[to].masked_defense.is_some() {
            // A masked client predicts only the number of survivors.
            battle.held(infantry(self.provinces[to].troops))
        } else {
            battle.held(self.camps[to].army)
        };
        battle
    }
    /// Try whole percentages of the garrison, aiming for a 10% strength margin.
    pub fn suggested_force(&self, from: usize, to: usize) -> Option<Army> {
        let region = self.provinces[from].owner;
        self.enough(region, self.camps[from].army, to, self.now)
    }
    /// The smallest part of an army that wins with a margin, or that wins at all, in a battle
    /// that begins at `when`. It includes soldiers on foot if there are any.
    pub fn enough(&self, region: usize, available: Army, to: usize, when: i64) -> Option<Army> {
        let mut best = None;
        for pct in 1..=100 {
            let part = resize(available, (count(available) * pct).div_ceil(100));
            let army = keep_foot(available, part);
            let result = self.battle_at(region, to, army, when);
            if result.won() {
                best = Some(army);
                if u64::from(result.attack) * 10 >= u64::from(result.defense) * 11 {
                    break;
                }
            }
        }
        best
    }
    pub fn set_army(&mut self, i: usize, army: Army) {
        self.camps[i].army = army;
        if let Some(post) = &mut self.camps[i].post {
            for (v, limit) in post.army.iter_mut().zip(army) {
                *v = (*v).min(limit)
            }
            if count(post.army) == 0 {
                self.camps[i].post = None
            }
        }
        self.provinces[i].troops = count(army);
    }
    pub fn add_army(&mut self, i: usize, army: Army) {
        let mut current = self.camps[i].army;
        for (v, n) in current.iter_mut().zip(army) {
            *v += n
        }
        let cap = MAX_MEN - self.camps[i].reserved(self.scale);
        if count(current) > cap {
            current = resize(current, cap)
        }
        self.set_army(i, current)
    }
    pub fn change_owner(&mut self, i: usize, region: usize) {
        if region != self.provinces[i].owner {
            let old = self.provinces[i].owner;
            self.provinces[i].owner = region;
            self.lost_nodes(i, old);
            self.settle_guests();
            self.send_home(region);
            self.seize_port(i);
            self.close_invalid_routes();
            if !self.active_region(old) {
                self.retire_region(old);
            }
            self.provinces[i].influence = [0; 20];
            self.provinces[i].estrange();
            self.relocate(old);
            self.camps[i].post = None;
            // The new owner has to set the sites to work again.
            let ready = self.now + crate::catalog::PRICES.production.setup_minutes;
            self.camps[i].product_from = self.camps[i].product_from.max(ready);
            self.camps[i].queue.clear();
            let c = &mut self.camps[i];
            for (plot, site) in c.plots.iter().zip(&mut c.sites) {
                if plot.is_none() {
                    *site = None;
                }
            }
            self.network.spies.retain(|m| m.target != i);
            self.camps[i].rally = None;
            for camp in &mut self.camps {
                if camp.rally == Some(i) {
                    camp.rally = None;
                }
            }
        }
    }
    pub fn next_event(&self) -> Option<i64> {
        self.orders
            .first()
            .map(|o| o.end - self.now)
            .into_iter()
            .chain(self.camps.iter().filter_map(Camp::next))
            .chain(self.network.next().map(|t| (t - self.now).max(1)))
            .chain(
                self.camps
                    .iter()
                    .filter(|c| c.disrupted_until > self.now)
                    .map(|c| c.disrupted_until - self.now),
            )
            .chain(self.field_events())
            .chain(self.harbor_events())
            .chain(self.trade.shipments.iter().map(|s| s.end - self.now))
            .chain(
                self.sieges
                    .iter()
                    .filter(|s| !s.waiting())
                    .map(|s| s.until - self.now),
            )
            .chain((!self.trade.routes.is_empty()).then_some(1440 - self.now % 1440))
            .min()
    }
    pub fn assign(&mut self, i: usize, role: usize, add: bool) -> Result<(), String> {
        if !self.owns(i) || role >= 4 {
            return Err(t!("camp.choose_local_worker_role").into());
        }
        let c = &mut self.camps[i];
        if add {
            if c.idle() == 0 {
                return Err(t!("camp.release_worker_minus_or").into());
            }
            c.assigned[role] += 1
        } else {
            if c.assigned[role] == 0 {
                return Err(t!("camp.no_workers_role").into());
            }
            if role == 3 && c.assigned[3] == 1 && c.queue.iter().any(|j| j.task.lane() == BUILDERS)
            {
                return Err(t!("camp.keep_one_builder_until").into());
            }
            c.assigned[role] -= 1
        }
        Ok(())
    }
    pub fn plan(&self, i: usize, t: Task) -> Result<Job, String> {
        if !self.owns(i) {
            return Err(t!("camp.choose_province_you_control").into());
        }
        let c = &self.camps[i];
        let levels = self.levels[self.region];
        let (price, industry, total) = self.job_quote(i, t)?;
        let d = &self.network.regions[self.region];
        d.check(t.catalog_id(c)?)?;
        for (k, cost) in industry.iter().enumerate() {
            if d.reserve[k + 3] < *cost {
                return Err(t!("camp.need_more", good(k + 3)));
            }
        }
        let same = |j: &Job| j.task.lane() == t.lane();
        if c.queue.iter().filter(|j| same(j)).count() >= 5 {
            return Err(t!("camp.queue_has_five_orders").into());
        }
        if c.rate(t) == 0 {
            return Err(t!("camp.assign_at_least_one").into());
        }
        match t {
            Task::Build(slot, k) => {
                if !c.empty(slot) {
                    return Err(t!("camp.pick_empty_plot").into());
                }
                if k != Kind::Tower
                    && (c.slot(k).is_some()
                        || c.queue
                            .iter()
                            .any(|j| matches!(j.task,Task::Build(_,b) if b==k)))
                {
                    return Err(t!("camp.already_placed", k.name()));
                }
            }
            Task::Improve(slot) => {
                if c.building(slot)?.level >= LIMIT {
                    return Err(t!("camp.building_at_maximum_level").into());
                }
                if c.queue.iter().any(|j| j.task.site() == Some(slot)) {
                    return Err(t!("camp.finish_buildings_current_orders").into());
                }
            }
            Task::Train(slot) | Task::Special(slot) | Task::Research(slot) => {
                let kind = c.building(slot)?.kind;
                if c.sites[slot].is_some_and(|a| {
                    self.network
                        .nodes
                        .get(&a)
                        .is_some_and(|n| n.occupier.is_some())
                }) {
                    return Err(t!("camp.retake_intersection_first").into());
                }
                if c.building_job(slot).is_some() {
                    return Err(t!("camp.building_upgrade_underway").into());
                }
                if let Some(u) = t.recruit(c) {
                    if self.room(i) < self.scale.batch()[u] {
                        return Err(t!("camp.garrison_full").into());
                    }
                } else {
                    let u = kind.unit().ok_or(t!("camp.select_training_building"))?;
                    if levels[u] >= LIMIT {
                        return Err(t!("camp.unit_at_maximum_level").into());
                    }
                    if self.camps.iter().enumerate().any(|(n,base)|self.owns(n)&&base.queue.iter().any(|j|matches!(j.task,Task::Research(s) if base.plots[s].unwrap().kind.unit()==Some(u)))){return Err(t!("camp.unit_upgrade_already_underway").into())}
                }
            }
            Task::Hire => {
                if self.worker_room(i) == 0 {
                    return Err(t!("camp.worker_limit_reached").into());
                }
            }
        }
        if self.regions[self.region].gold < price.0 {
            return Err(t!("camp.need_more_gold").into());
        }
        for (n, v) in price.materials().into_iter().enumerate() {
            if v * 5 > c.stores[n] {
                return Err(t!(
                    "camp.need_more_2",
                    v - c.stores[n] / 5,
                    t!("word.lower", good(n))
                ));
            }
        }
        Ok(Job {
            industry,
            task: t,
            price,
            total,
            left: total,
            id: c.next_job,
        })
    }
    pub fn enqueue(&mut self, w: &World, i: usize, t: Task) -> Result<(), String> {
        let job = self.plan(i, t)?;
        let c = &mut self.camps[i];
        let label = t.label(c, self.scale);
        self.regions[self.region].gold -= job.price.0;
        for (k, cost) in job.industry.iter().enumerate() {
            self.network.regions[self.region].reserve[k + 3] -= cost;
        }
        for (v, cost) in c.stores.iter_mut().zip(job.price.materials()) {
            *v -= cost * 5
        }
        if let Task::Research(slot) = t {
            let u = c.plots[slot].unwrap().kind.unit().unwrap();
            self.levels[self.region][u] += 1;
            self.network.regions[self.region].invested += job.price.0;
            self.note(
                "star",
                t!("camp.reached_lv", unit(u), self.levels[self.region][u]),
                Some(i),
            );
            return Ok(());
        }
        c.next_job = c.next_job.wrapping_add(1);
        c.queue.push(job);
        self.note(
            "clock",
            format!("{} · {}", w.places[i].city(), t!("camp.queued", label)),
            Some(i),
        );
        Ok(())
    }
    // A timer can finish between displaying the queue and receiving the click.
    // Resolve the stable identifier before changing any resources.
    pub fn cancel_job(&mut self, i: usize, key: u32) -> Result<(), String> {
        let index = self
            .camps
            .get(i)
            .and_then(|c| c.queue.iter().position(|j| j.id == key))
            .ok_or(t!("camp.order_already_finished"))?;
        self.cancel(i, index)
    }
    pub fn cancel(&mut self, i: usize, index: usize) -> Result<(), String> {
        if !self.owns(i) || index >= self.camps[i].queue.len() {
            return Err(t!("camp.order_already_complete").into());
        }
        let c = &mut self.camps[i];
        let j = c.queue.remove(index);
        if let Task::Build(slot, _) = j.task {
            c.sites[slot] = None;
        }
        let divisor = if j.task.construction() { 2 } else { 1 };
        let p = j.price;
        for (k, v) in p.materials().into_iter().enumerate() {
            self.return_stock(self.region, i, k, v / divisor)
        }
        for (k, cost) in j.industry.iter().enumerate() {
            self.network.regions[self.region].reserve[k + 3] += cost / divisor;
        }
        let r = &mut self.regions[self.region];
        r.gold = (r.gold + j.price.0).min(self.trade.gold_limit(self.region));
        Ok(())
    }
    pub fn clear_plot(&mut self, i: usize, slot: usize) -> Result<(), String> {
        if !self.owns(i) {
            return Err(t!("camp.choose_province_you_control").into());
        }
        let c = &mut self.camps[i];
        c.building(slot)?;
        if c.queue.iter().any(|j| j.task.site() == Some(slot)) {
            return Err(t!("camp.cancel_buildings_orders_first").into());
        }
        c.plots[slot] = None;
        c.sites[slot] = None;
        Ok(())
    }
    pub fn work(&mut self, w: &World, dt: i64) {
        for i in 0..self.camps.len() {
            let harvest = self.harvest(w, i, self.now - dt, self.now);
            self.camps[i].advance(dt, harvest, self.trade.incoming(i));
            while let Some(index) = self.camps[i].queue.iter().position(|j| j.left <= 0) {
                let c = &mut self.camps[i];
                let j = c.queue.remove(index);
                let r = self.provinces[i].owner;
                let report = match j.task {
                    Task::Build(slot, kind) => {
                        c.plots[slot] = Some(Building { kind, level: 1 });
                        t!("camp.built", kind.name())
                    }
                    Task::Improve(slot) => {
                        let b = c.plots[slot].as_mut().unwrap();
                        b.level += 1;
                        t!("camp.reached_lv", b.kind.name(), b.level)
                    }
                    Task::Hire => {
                        c.workers += 1;
                        t!("camp.worker_ready_assign").into()
                    }
                    Task::Research(slot) => {
                        let u = c.plots[slot].unwrap().kind.unit().unwrap();
                        self.levels[r][u] += 1;
                        t!("camp.reached_lv", unit(u), self.levels[r][u])
                    }
                    Task::Train(slot) | Task::Special(slot) => {
                        let u = j.task.recruit(c).unwrap();
                        let mut crew = Army::default();
                        crew[u] = self.scale.batch()[u];
                        let group = units(crew[u], u);
                        // Training can finish while the administrator is commanding another region.
                        // Attribute movement to the province owner, never to the active seat.
                        let target = c.rally;
                        let travel = Travel::Troops {
                            region: r,
                            target: None,
                        };
                        if let Some(a) = c.sites[slot]
                            && self.military_owner(w, a) == r
                        {
                            self.station(w, a, r, crew);
                            t!("camp.ready_at", group, w.areas[a].name, a)
                        } else if let Some(to) = target
                            && w.places[i].neighbors.contains(&to)
                            && self.provinces[to].owner == r
                            && self.room(to) >= crew[u]
                            && let Ok(trip) = self.passable(w, i, to, travel)
                        {
                            self.dispatch(w, [i, to], Mission::Transfer, crew, Some(trip), None);
                            t!("camp.marching", group, w.places[to].city())
                        } else {
                            self.add_army(i, crew);
                            if target.is_some() {
                                format!(
                                    "{} · {}",
                                    t!("camp.stayed_here", group),
                                    t!("camp.rally_point_unavailable")
                                )
                            } else {
                                t!("camp.ready", group)
                            }
                        }
                    }
                };
                self.whisper(
                    "shield",
                    format!("{} · {report}", w.places[i].city()),
                    Some(i),
                    &[r],
                );
            }
        }
    }
    /// Reserve space for both local production and reinforcements already on the way.
    pub fn room(&self, i: usize) -> u32 {
        let incoming = self.orders.iter().filter(|o| {
            o.to == i
                && o.junction.is_none()
                && o.region == self.provinces[i].owner
                && o.kind.armed()
        });
        incoming.fold(
            MAX_MEN.saturating_sub(self.provinces[i].troops + self.camps[i].reserved(self.scale)),
            |room, o| room.saturating_sub(o.men),
        )
    }
    pub fn set_rally(&mut self, w: &World, from: usize, to: Option<usize>) -> Result<(), String> {
        if !self.owns(from) {
            return Err(t!("camp.choose_province_you_control").into());
        }
        if let Some(id) = to
            && (!self.owns(id) || !w.places[from].neighbors.contains(&id))
        {
            return Err(t!("camp.choose_neighboring_province_you").into());
        }
        self.camps[from].rally = to;
        let destination = to.unwrap_or(from);
        self.note(
            "flag",
            t!(
                "camp.recruits_will_gather",
                w.places[from].city(),
                w.places[destination].city()
            ),
            Some(from),
        );
        Ok(())
    }
    pub(crate) fn dispatch(
        &mut self,
        w: &World,
        [from, to]: [usize; 2],
        kind: Mission,
        army: Army,
        trip: Option<Trip>,
        junction: Option<usize>,
    ) {
        // Only player orders can depart from a junction in a foreign province.
        let region = if trip.as_ref().is_some_and(|t| w.junction(t.stops[0])) {
            self.region
        } else {
            self.provinces[from].owner
        };
        self.column(w, region, [from, to], kind, army, trip, junction)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn column(
        &mut self,
        w: &World,
        region: usize,
        [from, to]: [usize; 2],
        kind: Mission,
        army: Army,
        trip: Option<Trip>,
        junction: Option<usize>,
    ) {
        let time = trip.as_ref().map_or_else(
            || self.march_time(region, self.rules.travel(kind, w, from, to), army),
            |t| self.journey(w, region, t, army, 0.),
        );
        let end = self.now + time;
        let id = self.network.key();
        self.orders.push(crate::game::Order {
            id,
            region,
            junction,
            defender: (kind == Mission::Attack)
                .then(|| junction.map_or(self.provinces[to].owner, |a| self.military_owner(w, a))),
            from,
            to,
            kind,
            army,
            men: count(army),
            start: self.now,
            end,
            trip,
            lodged: false,
            then: vec![],
        });
        self.orders.sort_by_key(|o| o.end);
    }
    pub fn march(
        &mut self,
        w: &World,
        from: usize,
        to: usize,
        kind: Mission,
        army: Army,
        trespass: bool,
    ) -> Result<(), String> {
        if !self.owns(from) || to >= self.provinces.len() || from == to {
            return Err(t!("camp.choose_different_province_you").into());
        }
        if self.owns(to) != (kind == Mission::Transfer) {
            return Err(t!("camp.ownership_changed_review_target").into());
        }
        if army
            .iter()
            .zip(self.camps[from].army)
            .any(|(&n, have)| n > have)
        {
            return Err(t!("camp.not_enough_units_garrison").into());
        }
        let men = count(army);
        let mut trip = None;
        let mut closed = vec![];
        if kind.armed() {
            if men == 0 {
                return Err(t!("camp.select_troops_dispatch").into());
            }
            if kind == Mission::Attack {
                self.hostility_check(self.region, self.provinces[to].owner)?;
            }
            let target = (kind == Mission::Attack).then_some(to);
            let travel = Travel::Troops {
                region: self.region,
                target,
            };
            // Without consent to trespass, a closed area blocks the march. Attacks halt at
            // the border of their target and take it area by area.
            let (route, blocked) = self.march_route(w, from, to, travel);
            if let Some((_, why)) = self.harbor_block(w, self.region, &route, &blocked) {
                return Err(why);
            }
            if !trespass && !blocked.is_empty() {
                return Err(format!(
                    "{} · {}",
                    t!("camp.no_permitted_route"),
                    self.closure(w, &blocked)
                ));
            }
            trip = Some(route);
            closed = blocked;
            if kind == Mission::Transfer && self.room(to) < men {
                return Err(t!("camp.destination_garrison_full").into());
            }
        } else if men != 0 {
            return Err(t!("camp.civilian_missions_travel_without").into());
        }
        self.pay(self.scale.mission_cost(kind, men))?;
        if kind == Mission::Aid && self.neutral(self.provinces[to].owner).is_none() {
            self.lose_neutrality(self.region, Loss::Aid)
        }
        let victim = (kind == Mission::Attack).then(|| self.provinces[to].owner);
        if victim.is_some() || !closed.is_empty() {
            self.aggression(w, self.region, victim, &closed, to)
        }
        let mut remain = self.camps[from].army;
        for (v, n) in remain.iter_mut().zip(army) {
            *v -= n
        }
        self.set_army(from, remain);
        self.dispatch(w, [from, to], kind, army, trip, None);
        self.note(
            kind.icon(),
            t!("camp.sent", kind.title(), w.places[to].city()),
            Some(to),
        );
        Ok(())
    }
}
