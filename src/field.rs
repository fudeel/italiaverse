//! Provincial orders and their simulation events. Transit reserves places at the destination.
use crate::{
    camp::{Army, Camp, MAX_WORKERS, Task, count},
    game::{Game, Mission},
    geo::World,
};
use serde::{Deserialize, Serialize};

pub const IDLE: usize = 5;
/// The workers of one kind.
pub fn job(role: usize) -> &'static str {
    [
        t!("job.farmers"),
        t!("job.woodcutters"),
        t!("job.quarry_workers"),
        t!("job.builders"),
        t!("job.fishers"),
        t!("job.idle_workers"),
    ][role]
}
/// Where they work.
fn workplace(role: usize) -> &'static str {
    [
        t!("workplace.farm"),
        t!("workplace.forest"),
        t!("workplace.quarry"),
        t!("workplace.build_sites"),
        t!("workplace.fishing_pond"),
        t!("workplace.town_hall"),
    ][role]
}
pub const LOTS: [(u8, u8); 6] = [(29, 31), (49, 25), (69, 31), (29, 65), (49, 71), (69, 65)];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Post {
    #[serde(deserialize_with = "crate::camp::roll_call")]
    pub army: Army,
    pub x: u8,
    pub y: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Party {
    pub from: usize,
    pub to: usize,
    pub region: usize,
    pub amount: u32,
    pub start: i64,
    pub end: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Project {
    Market,
    Water,
    Relief,
}
impl Project {
    pub fn id(self) -> &'static str {
        ["market_hall", "fountains", "relief"][self as usize]
    }
    pub fn price(self) -> i64 {
        crate::catalog::item(self.id()).gold
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Market => t!("site.market_hall"),
            Self::Water => t!("site.public_fountains"),
            Self::Relief => t!("site.food_relief"),
        }
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Civic {
    #[serde(default)]
    pub sites: [Option<usize>; 2],
    #[serde(default)]
    pub payments: [Option<crate::catalog::Item>; 2],
    #[serde(default)]
    pub supplied: [Option<i64>; 3],
    pub market: bool,
    pub water: bool,
    pub market_end: Option<i64>,
    pub water_end: Option<i64>,
    pub relief_day: Option<i64>,
}

impl Camp {
    pub fn group(&self, r: usize) -> u32 {
        match r {
            0..=3 => self.assigned[r],
            4 => self.fishing,
            IDLE => self.idle(),
            _ => 0,
        }
    }
    fn allocate(&mut self, r: usize, n: u32) {
        match r {
            0..=3 => self.assigned[r] = n,
            4 => self.fishing = n,
            _ => {}
        }
    }
    pub fn valid_post(&self, p: Post) -> bool {
        (6..=94).contains(&p.x)
            && (8..=90).contains(&p.y)
            && p.army.iter().zip(self.army).all(|(&n, max)| n <= max)
            && count(p.army) > 0
    }
    // A detachment within ten map units of a fort gets extra cover.
    pub fn cover(&self, scale: crate::game::Scale) -> u32 {
        if self.disrupted_until != 0 {
            return 0;
        }
        let Some(p) = self.post else { return 0 };
        if LOTS.iter().zip(self.plots).any(|(&(x, y), lot)| {
            lot.is_some_and(|b| b.kind.bonus(scale) > 0)
                && (p.x as i32 - x as i32).pow(2) + (p.y as i32 - y as i32).pow(2) <= 100
        }) {
            match scale {
                crate::game::Scale::Units => count(p.army),
                crate::game::Scale::Legacy => count(p.army) / 10,
            }
        } else {
            0
        }
    }
}
impl Game {
    pub fn check_field(&self) -> Result<(), String> {
        if self.parties.iter().any(|a| {
            a.to >= self.camps.len()
                || a.from >= self.camps.len()
                || a.region >= 20
                || a.amount == 0
                || a.amount > MAX_WORKERS
                || a.start > self.now
                || a.end <= self.now
        }) || self
            .camps
            .iter()
            .any(|c| c.post.is_some_and(|p| !c.valid_post(p)))
            || self.field_events().any(|t| t <= 0)
        {
            return Err("Invalid orders in save".into());
        }
        Ok(())
    }
    pub fn field_events(&self) -> impl Iterator<Item = i64> + '_ {
        self.parties
            .iter()
            .map(|a| a.end)
            .chain(self.provinces.iter().flat_map(|p| {
                [p.civic.market_end, p.civic.water_end]
                    .into_iter()
                    .flatten()
            }))
            .map(|t| t - self.now)
    }
    pub fn inbound(&self, i: usize) -> u32 {
        self.parties
            .iter()
            .filter(|a| a.to == i && a.region == self.provinces[i].owner)
            .map(|a| a.amount)
            .sum()
    }
    pub fn worker_room(&self, i: usize) -> u32 {
        let c = &self.camps[i];
        MAX_WORKERS.saturating_sub(
            c.workers
                + self.inbound(i)
                + c.queue
                    .iter()
                    .filter(|j| matches!(j.task, Task::Hire))
                    .count() as u32,
        )
    }
    pub fn deploy(&mut self, i: usize, post: Option<Post>) -> Result<(), String> {
        if !self.owns(i) || post.is_some_and(|p| !self.camps[i].valid_post(p)) {
            return Err(t!("field.choose_available_soldiers_position").into());
        }
        self.camps[i].post = post;
        Ok(())
    }
    pub fn reassign(
        &mut self,
        w: &World,
        from: usize,
        to: usize,
        source: usize,
        role: usize,
        amount: u32,
    ) -> Result<(), String> {
        if !self.owns(from) || !self.owns(to) {
            return Err(t!("field.workers_can_travel_only").into());
        }
        let c = &self.camps[from];
        if role > IDLE || amount == 0 || amount > c.group(source) {
            return Err(t!("field.choose_available_workers").into());
        }
        if source == 3
            && amount == c.assigned[3]
            && c.queue
                .iter()
                .any(|j| matches!(j.task, Task::Build(..) | Task::Improve(_)))
        {
            return Err(t!("field.keep_builder_active_construction").into());
        }
        let remaining = c.group(source) - amount;
        if from == to {
            if source == role {
                return Err(t!("field.choose_different_job").into());
            }
            if role == 4 && c.fishing + amount > 3 {
                return Err(t!("field.pond_has_three_fishing").into());
            }
            let next = c.group(role) + amount;
            let c = &mut self.camps[from];
            c.allocate(source, remaining);
            c.allocate(role, next);
            self.note(
                "people",
                format!(
                    "{} · {}",
                    w.places[from].city(),
                    t!("field.sent", amount, workplace(role))
                ),
                Some(from),
            );
        } else {
            if role != IDLE || amount > self.worker_room(to) {
                return Err(t!("field.check_free_places_at").into());
            }
            let end = self.now + self.rules.travel(Mission::Transfer, w, from, to);
            self.camps[from].allocate(source, remaining);
            self.camps[from].workers -= amount;
            self.parties.push(Party {
                from,
                to,
                amount,
                region: self.region,
                start: self.now,
                end,
            });
            self.note(
                "people",
                t!("field.travelling", amount, w.places[to].city()),
                Some(to),
            );
        }
        Ok(())
    }
    pub fn project_check(&self, i: usize, kind: Project) -> Result<(), String> {
        if !self.owns(i) {
            return Err(t!("field.choose_own_province").into());
        }
        let p = &self.provinces[i];
        let c = &p.civic;
        let day = self.now / 1440;
        if match kind {
            Project::Market => c.market || c.market_end.is_some(),
            Project::Water => c.water || c.water_end.is_some(),
            Project::Relief => p.happiness == 100 || c.relief_day == Some(day),
        } {
            return Err(t!("field.already_provided_or_at").into());
        }
        let d = &self.network.regions[self.region];
        d.check(kind.id())?;
        let price = crate::catalog::item(kind.id());
        self.check_materials(i, price)?;
        let r = &self.regions[self.region];
        if r.gold < price.gold || r.power < price.power {
            return Err(t!("field.insufficient_funds_or_influence").into());
        }
        Ok(())
    }
    pub fn project(&mut self, w: &World, i: usize, kind: Project) -> Result<(), String> {
        self.project_check(i, kind)?;
        let day = self.now / 1440;
        let price = crate::catalog::item(kind.id());
        let duration = self.network.regions[self.region].minutes(price.minutes, true);
        self.pay(price.cost())?;
        for (k, v) in price.materials().into_iter().enumerate() {
            self.take_stock(self.region, i, k, v)
        }
        if kind != Project::Relief {
            self.provinces[i].civic.payments[kind as usize] = Some(price)
        }
        let p = &mut self.provinces[i];
        match kind {
            Project::Market => p.civic.market_end = Some(self.now + duration),
            Project::Water => p.civic.water_end = Some(self.now + duration),
            Project::Relief => {
                p.happiness = (p.happiness + 8).min(100);
                p.civic.relief_day = Some(day)
            }
        }
        self.note(
            "bank",
            t!("field.funded", kind.name(), w.places[i].city()),
            Some(i),
        );
        Ok(())
    }
    pub fn change_civic(
        &mut self,
        w: &World,
        i: usize,
        kind: Project,
        expected: i64,
        rush: bool,
    ) -> Result<(), String> {
        if !self.owns(i) || kind == Project::Relief {
            return Err(t!("field.select_active_construction").into());
        }
        let c = &self.provinces[i].civic;
        let end = if kind == Project::Market {
            c.market_end
        } else {
            c.water_end
        };
        if end != Some(expected) {
            return Err(t!("field.construction_already_changed").into());
        }
        let paid = c.payments[kind as usize].unwrap_or_else(|| crate::catalog::item(kind.id()));
        let r = self.region;
        if rush {
            self.spend_tokens(paid.rush_tokens)?
        } else {
            self.regions[r].gold = (self.regions[r].gold + paid.gold).min(self.trade.gold_limit(r));
            self.regions[r].power =
                (self.regions[r].power + paid.power).min(crate::game::MAX_FUNDS);
            for (k, v) in paid.materials().into_iter().enumerate() {
                self.return_stock(r, i, k, v / 2)
            }
        }
        let c = &mut self.provinces[i].civic;
        c.payments[kind as usize] = None;
        if !rush {
            c.sites[kind as usize] = None;
        }
        let end = rush.then_some(self.now);
        if kind == Project::Market {
            c.market_end = end
        } else {
            c.water_end = end
        }
        if rush {
            self.finish_field(w)
        }
        Ok(())
    }
    pub fn finish_field(&mut self, w: &World) {
        while let Some(index) = self.parties.iter().position(|a| a.end <= self.now) {
            let a = self.parties.remove(index);
            // If the destination changed hands, try home and then other owned towns.
            let mut left = a.amount;
            for i in [a.to, a.from].into_iter().chain(0..self.camps.len()) {
                if self.provinces[i].owner != a.region {
                    continue;
                }
                let n = left.min(self.worker_room(i));
                if n == 0 {
                    continue;
                }
                self.camps[i].workers += n;
                left -= n;
                self.whisper(
                    "people",
                    t!("field.ready", n, w.places[i].city()),
                    Some(i),
                    &[a.region],
                );
                if left == 0 {
                    break;
                }
            }
            if left > 0 {
                self.whisper(
                    "people",
                    t!("field.dispersed", left),
                    Some(a.to),
                    &[a.region],
                )
            }
        }
        for i in 0..self.provinces.len() {
            let p = &mut self.provinces[i];
            if p.civic.market_end == Some(self.now) {
                p.civic.market = true;
                p.civic.market_end = None;
                p.civic.payments[0] = None;
                p.jobs = (p.jobs + 18).min(100);
                p.wealth = (p.wealth + 14).min(100);
                let owner = self.provinces[i].owner;
                self.whisper(
                    "coins",
                    t!("field.market_opened", w.places[i].city()),
                    Some(i),
                    &[owner],
                )
            }
            if self.provinces[i].civic.water_end == Some(self.now) {
                let c = &mut self.provinces[i].civic;
                c.water = true;
                c.water_end = None;
                c.payments[1] = None;
                let owner = self.provinces[i].owner;
                self.whisper(
                    "heart",
                    t!("field.fountains_opened", w.places[i].city()),
                    Some(i),
                    &[owner],
                )
            }
        }
    }
}
