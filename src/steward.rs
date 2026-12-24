//! What an administrator may change inside a running campaign: the reserves and research of a
//! region, everything about a province, gifts and notices. Every order leaves a world that the
//! rules accept, as if the players had reached it themselves.
use crate::{
    camp::{Army, Building, Kind, LIMIT, Levels, MAX_STOCK, MAX_WORKERS, PLOTS, Task},
    catalog::{GOODS, Stock, TREE, good, item, known},
    field::Project,
    game::{Game, MAX_FUNDS, MAX_MEN, number},
    geo::{REGIONS, World},
    harbor::{Action, MAX_SHIPS},
    network::{Result, RoadOrder},
    warehouse::MAX_TRUCKS,
};
use serde::{Deserialize, Serialize};

/// The most of one good or of campaign tokens an administrator can leave with a region.
pub const MAX_GOODS: i64 = 1_000_000;
pub const MAX_NOTICE: usize = 240;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Order {
    Region(usize, Holdings),
    Province(usize, Estate),
    Gift(Vec<usize>, Parcel),
    /// Words from the administrator, for some governments or for everyone.
    Notice(Vec<usize>, String),
}
/// What a government owns apart from its provinces.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Holdings {
    pub gold: i64,
    pub power: i64,
    pub tokens: i64,
    /// Reserves of all eight goods. Food, wood and stone usually lie in the towns.
    pub reserve: Stock,
    pub levels: Levels,
    pub research: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Estate {
    pub owner: usize,
    pub population: u32,
    pub happiness: u32,
    pub jobs: u32,
    pub wealth: u32,
    pub taxes: u32,
    pub army: Army,
    pub workers: u32,
    /// Food, wood and stone in town, in whole units.
    pub stores: [i64; 3],
    pub plots: [Option<Building>; PLOTS],
    pub market: bool,
    pub water: bool,
    pub warehouse: bool,
    pub trucks: u32,
    pub port: bool,
    pub ships: u32,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Parcel {
    pub gold: i64,
    pub power: i64,
    pub tokens: i64,
    pub goods: Stock,
}

/// Players read events as part of the page, so a notice keeps plain characters only.
pub fn plain(s: &str) -> Result<String> {
    let s = s.trim();
    if !(1..=MAX_NOTICE).contains(&s.chars().count())
        || s.chars().any(|c| c.is_control() || "<>&".contains(c))
    {
        return Err(t!("steward.write_1_characters_without", MAX_NOTICE));
    }
    Ok(s.replace('\'', "’").replace('"', "”"))
}
fn within(ok: bool, msg: &str) -> Result {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn governments(regions: &[usize]) -> Result {
    within(
        !regions.is_empty() && regions.iter().all(|&r| r < REGIONS.len()),
        t!("steward.choose_region"),
    )
}

impl Game {
    pub fn holdings(&self, r: usize) -> Holdings {
        let d = &self.network.regions[r];
        Holdings {
            gold: self.regions[r].gold,
            power: self.regions[r].power,
            tokens: d.tokens,
            reserve: d.reserve,
            levels: self.levels[r],
            research: d.completed.clone(),
        }
    }
    pub fn estate(&self, w: &World, i: usize) -> Estate {
        let (p, c) = (&self.provinces[i], &self.camps[i]);
        let depot = self.network.nodes.get(&w.depot(i));
        let port = self.harbors.ports.get(&i);
        Estate {
            owner: p.owner,
            population: p.population,
            happiness: p.happiness,
            jobs: p.jobs,
            wealth: p.wealth,
            taxes: p.taxes,
            army: c.army,
            workers: c.workers,
            stores: c.stores.map(|v| v / 5),
            plots: c.plots,
            market: p.civic.market,
            water: p.civic.water,
            warehouse: depot.is_some_and(|n| n.warehouse),
            trucks: depot.map_or(0, |n| n.trucks),
            port: port.is_some_and(|p| p.standing),
            ships: port.map_or(0, |p| p.ships),
        }
    }
    pub(crate) fn steward(&mut self, w: &World, order: Order) -> Result {
        match order {
            Order::Region(r, h) => self.settle_region(r, h),
            Order::Province(i, e) => self.settle_province(w, i, e),
            Order::Gift(regions, parcel) => self.gift(&regions, parcel),
            Order::Notice(regions, text) => {
                governments(&regions)?;
                let text = plain(&text)?;
                self.whisper(
                    "horn",
                    format!("{} · {text}", t!("steward.administrator")),
                    None,
                    &regions,
                );
                Ok(())
            }
        }
    }
    fn settle_region(&mut self, r: usize, h: Holdings) -> Result {
        governments(&[r])?;
        within(
            (0..=self.trade.gold_limit(r)).contains(&h.gold) && (0..=MAX_FUNDS).contains(&h.power),
            t!("game.limit_1_billion_including"),
        )?;
        within(
            h.reserve
                .iter()
                .chain([&h.tokens])
                .all(|v| (0..=MAX_GOODS).contains(v)),
            t!("steward.goods_tokens_go_up"),
        )?;
        within(
            h.levels.iter().all(|v| (1..=LIMIT).contains(v)),
            t!("steward.unit_levels_go_from"),
        )?;
        let mut done: Vec<String> = vec![];
        for t in TREE.iter().filter(|t| h.research.contains(&t.id)) {
            if let Some(id) = t.requires.iter().find(|id| !h.research.contains(id)) {
                let first = TREE
                    .iter()
                    .find(|t| t.id == *id)
                    .map_or("", |t| known(&t.name));
                return Err(t!("steward.needs_first", known(&t.name), first));
            }
            done.push(t.id.clone());
        }
        within(
            done.len() == h.research.len(),
            t!("steward.unknown_research_project"),
        )?;
        (self.regions[r].gold, self.regions[r].power) = (h.gold, h.power);
        self.levels[r] = h.levels;
        let d = &mut self.network.regions[r];
        (d.tokens, d.reserve) = (h.tokens, h.reserve);
        // The research level follows the gold invested, so projects count at their full price.
        for t in TREE.iter() {
            let cost = item(&t.id).gold;
            match (d.completed.contains(&t.id), done.contains(&t.id)) {
                (false, true) => {
                    d.invested += cost - d.funding.remove(&t.id).unwrap_or(0).min(cost)
                }
                (true, false) => d.invested = (d.invested - cost).max(0),
                _ => (),
            }
        }
        d.completed = done;
        let msg = t!("steward.administrator_updated_reserves", REGIONS[r]);
        self.whisper("settings", msg, None, &[r]);
        Ok(())
    }
    fn settle_province(&mut self, w: &World, i: usize, e: Estate) -> Result {
        within(i < self.provinces.len(), t!("game.unknown_province"))?;
        governments(&[e.owner])?;
        within(
            [e.happiness, e.jobs, e.wealth, e.taxes]
                .iter()
                .all(|&v| v <= 100),
            t!("steward.percentages_go_from_0"),
        )?;
        within(
            (1..=self.scale.population_limit()).contains(&e.population),
            t!("steward.population_outside_allowed_range"),
        )?;
        let moved = e.owner != self.provinces[i].owner;
        let training = if moved {
            0
        } else {
            self.camps[i].reserved(self.scale)
        };
        let men: u64 = e.army.iter().map(|&n| u64::from(n)).sum();
        within(
            men + u64::from(training) <= u64::from(MAX_MEN),
            t!("steward.garrison_too_large"),
        )?;
        within(
            e.stores.iter().all(|v| (0..=MAX_STOCK).contains(v)),
            t!("steward.town_stores_up_9"),
        )?;
        for (slot, b) in e.plots.iter().enumerate() {
            let Some(b) = b else { continue };
            within(
                (1..=LIMIT).contains(&b.level),
                t!("steward.building_levels_go_from"),
            )?;
            within(
                b.kind == Kind::Tower
                    || !e.plots[..slot]
                        .iter()
                        .flatten()
                        .any(|other| other.kind == b.kind),
                t!("steward.only_radar_posts_can"),
            )?;
        }
        within(
            e.warehouse || e.trucks == 0,
            t!("steward.trucks_need_warehouse_town"),
        )?;
        within(e.trucks <= MAX_TRUCKS, t!("steward.warehouse_keeps_up_10"))?;
        within(e.port || e.ships == 0, t!("steward.siege_ships_need_port"))?;
        within(
            !e.port || w.places[i].harbor.is_some(),
            t!("steward.city_has_no_harbor"),
        )?;
        let before = self.estate(w, i);
        within(
            e.warehouse || !before.warehouse || self.warehouse_idle(w, i),
            t!("steward.goods_or_trucks_warehouse"),
        )?;
        if !moved {
            within(
                e.trucks >= self.trucks_out(i),
                t!("steward.some_these_trucks_road"),
            )?;
            let away = self.fleet(i) - before.ships;
            within(e.ships + away <= MAX_SHIPS, t!("steward.port_holds_up_5"))?;
        }
        let arriving = if moved {
            0
        } else {
            let hired = |j: &&crate::camp::Job| matches!(j.task, Task::Hire);
            self.inbound(i) + self.camps[i].queue.iter().filter(hired).count() as u32
        };
        within(
            e.workers + arriving <= MAX_WORKERS,
            t!("steward.province_has_room_24"),
        )?;
        if moved {
            self.change_owner(i, e.owner);
        }
        // What an edit replaces is paid back to the owner, as if they had cancelled it.
        let seat = std::mem::replace(&mut self.region, e.owner);
        let paid_back = self.clear_works(w, i, &e);
        self.region = seat;
        paid_back?;
        self.settle_camp(i, &e);
        self.set_army(i, e.army);
        let p = &mut self.provinces[i];
        (p.population, p.happiness, p.jobs) = (e.population, e.happiness, e.jobs);
        (p.wealth, p.taxes) = (e.wealth, e.taxes);
        let c = &mut p.civic;
        if c.market != e.market {
            (c.market, c.sites[0]) = (e.market, None);
        }
        if c.water != e.water {
            (c.water, c.sites[1]) = (e.water, None);
        }
        if (before.warehouse, before.trucks) != (e.warehouse, e.trucks) {
            let n = self.network.nodes.entry(w.depot(i)).or_default();
            (n.province, n.warehouse, n.trucks) = (i, e.warehouse, e.trucks);
        }
        if e.port {
            let port = self.harbors.ports.entry(i).or_default();
            (port.standing, port.ruined, port.ships) = (true, false, e.ships);
        } else if before.port {
            self.harbors.ports.remove(&i);
        }
        let msg = t!("steward.administrator_updated", w.places[i].city());
        self.whisper("settings", msg, Some(i), &[e.owner]);
        self.check_unification();
        Ok(())
    }
    /// Cancel the orders of a province that no longer fit what will stand there.
    fn clear_works(&mut self, w: &World, i: usize, e: &Estate) -> Result {
        let plots = self.camps[i].plots;
        while let Some(k) = self.camps[i].queue.iter().position(|j| {
            j.task.site().is_some_and(|s| plots[s] != e.plots[s])
                || matches!(j.task, Task::Build(_, kind) if kind != Kind::Tower
                    && e.plots.iter().flatten().any(|b| b.kind == kind))
                || e.workers == 0 && j.task.construction()
        }) {
            self.cancel(i, k)?;
        }
        let c = self.provinces[i].civic.clone();
        if let Some(end) = c.market_end.filter(|_| e.market) {
            self.change_civic(w, i, Project::Market, end, false)?;
        }
        if let Some(end) = c.water_end.filter(|_| e.water) {
            self.change_civic(w, i, Project::Water, end, false)?;
        }
        let a = w.depot(i);
        if let Some(job) = self.network.nodes.get(&a).and_then(|n| n.job.clone())
            && (e.warehouse != (job.id == "truck") || e.trucks == MAX_TRUCKS)
        {
            self.road_order(w, RoadOrder::Cancel(a, job.key))?;
        }
        if let Some(job) = self.harbors.ports.get(&i).and_then(|p| p.job.clone())
            && (e.port != (job.id == "siege_ship") || e.ships == MAX_SHIPS)
        {
            self.harbor_order(w, Action::Cancel(i, job.key))?;
        }
        Ok(())
    }
    /// Nothing in the warehouse, on its trucks or promised to it.
    fn warehouse_idle(&self, w: &World, i: usize) -> bool {
        let a = w.depot(i);
        let ours = |x: usize| w.areas[x].province == i;
        let c = &self.network.commerce;
        self.trucks_out(i) == 0
            && self
                .network
                .nodes
                .get(&a)
                .is_none_or(|n| n.stock.iter().all(|&v| v == 0))
            && !c.loads.iter().any(|l| ours(l.from) || ours(l.terms.to))
            && !c.offers.iter().any(|o| o.to == a)
            && !c.routes.iter().any(|s| s.from == a)
    }
    fn settle_camp(&mut self, i: usize, e: &Estate) {
        let c = &mut self.camps[i];
        for k in 0..PLOTS {
            c.plots[k] = e.plots[k];
            if e.plots[k].is_none() && c.building_job(k).is_none() {
                c.sites[k] = None;
            }
        }
        c.workers = e.workers;
        // Fewer workers leave the largest crews first, but never the last builder of a site.
        let building = c.queue.iter().any(|j| j.task.construction());
        while c.fishing + c.assigned.iter().sum::<u32>() > c.workers {
            if c.fishing > 0 {
                c.fishing -= 1;
                continue;
            }
            let spare = |k: &usize| c.assigned[*k] > u32::from(*k == 3 && building);
            let k = (0..4).filter(spare).max_by_key(|&k| c.assigned[k]);
            c.assigned[k.unwrap_or(3)] -= 1;
        }
        // Keep the exact stock where the whole units did not change.
        for (now, wanted) in c.stores.iter_mut().zip(e.stores) {
            if *now / 5 != wanted {
                *now = wanted * 5
            }
        }
    }
    fn gift(&mut self, regions: &[usize], parcel: Parcel) -> Result {
        governments(regions)?;
        let goods: Vec<_> = parcel.goods.into_iter().zip((0..GOODS).map(good)).collect();
        let items: Vec<_> = [
            (parcel.gold, t!("word.gold")),
            (parcel.power, t!("word.influence")),
            (parcel.tokens, t!("word.tokens")),
        ]
        .into_iter()
        .chain(goods)
        .filter(|(n, _)| *n != 0)
        .collect();
        within(!items.is_empty(), t!("steward.choose_what_send"))?;
        within(
            items.iter().all(|(n, _)| (1..=MAX_GOODS).contains(n)),
            t!("steward.send_up_1_million"),
        )?;
        for &r in regions {
            let limit = self.trade.gold_limit(r);
            let funds = &mut self.regions[r];
            funds.gold = (funds.gold + parcel.gold).min(limit.max(funds.gold));
            funds.power = (funds.power + parcel.power).min(MAX_FUNDS);
            self.network.regions[r].tokens += parcel.tokens;
            let seat = self.capital(r);
            for (k, v) in parcel.goods.into_iter().enumerate() {
                self.return_stock(r, seat, k, v)
            }
        }
        let list = items
            .iter()
            .map(|(n, name)| format!("+{} {}", number(*n), t!("word.lower", name)))
            .collect::<Vec<_>>()
            .join(", ");
        self.whisper(
            "coins",
            t!("steward.administrator_sent_you", list),
            None,
            regions,
        );
        Ok(())
    }
}
