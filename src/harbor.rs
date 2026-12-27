//! Ports. A city with a harbor on its shore can build one. Troops go to sea and come ashore at
//! ports their government may use, and at no foreign city while a port still stands there. A port
//! falls to troops in its province or to siege ships from another port. Transports never harm it.
use crate::{
    areas::Ground,
    camp::{Army, count},
    catalog::item,
    game::{Game, Mission, Scale},
    geo::{FERRIES, REGIONS, World},
    network::{Construction, Result},
    passage::Travel,
    shipping::Trip,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Siege ships one port can hold.
pub const MAX_SHIPS: u32 = 5;
/// Minutes one unit needs to tear down a port alone. Every other unit shares the work.
const RAZE_WORK: i64 = 20 * 60;
/// Minutes one ship needs to shell a port to ruins.
const SHELLING_WORK: i64 = 6 * 60;
const QUICKEST: i64 = 2 * 60;
const RAZE_LIMIT: i64 = 12 * 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Harbors {
    /// The ports of the first ferry lines have been placed. Older saves get them on loading.
    #[serde(default)]
    pub founded: bool,
    /// By province. One without an entry never had a port.
    #[serde(default)]
    pub ports: BTreeMap<usize, Port>,
    #[serde(default)]
    pub raids: Vec<Raid>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Port {
    pub standing: bool,
    pub ruined: bool,
    /// Siege ships at anchor.
    #[serde(default)]
    pub ships: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<Construction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raze: Option<Raze>,
}
/// Troops tearing down an enemy port. They have to stay in the area until it is done.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Raze {
    pub region: usize,
    pub area: usize,
    pub start: i64,
    pub end: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Phase {
    Sailing,
    Shelling,
    Returning,
}
/// Siege ships on their way to an enemy port and back.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Raid {
    pub id: u32,
    pub region: usize,
    pub defender: usize,
    /// The provinces of the home port and of the target.
    pub from: usize,
    pub to: usize,
    pub ships: u32,
    pub phase: Phase,
    pub start: i64,
    pub end: i64,
    /// The way they sail now, or sailed before they opened fire.
    pub trip: Trip,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Build(usize),
    /// Lay down a siege ship.
    Ship(usize),
    Cancel(usize, u32),
    Rush(usize, u32),
    /// Tear down an enemy port with the troops already in its province.
    Raze(usize),
    Bombard {
        from: usize,
        to: usize,
        ships: u32,
    },
    /// Call siege ships home.
    Recall(u32),
}

impl Raid {
    pub fn progress(&self, now: i64) -> f32 {
        ((now - self.start) as f32 / (self.end - self.start).max(1) as f32).clamp(0., 1.)
    }
    /// The stretch of sea the ships are on, or the harbor they shell twice.
    pub fn leg(&self, now: i64) -> ([usize; 2], f32) {
        if self.phase == Phase::Shelling {
            let a = *self.trip.stops.last().unwrap();
            return ([a, a], 1.);
        }
        let (i, f) = self.trip.leg_at(self.progress(now));
        ([self.trip.stops[i], self.trip.stops[i + 1]], f)
    }
    pub fn area(&self, now: i64) -> usize {
        let (stops, f) = self.leg(now);
        stops[usize::from(f >= 0.5)]
    }
}
impl Trip {
    fn reversed(&self) -> Trip {
        let total = *self.elapsed.last().unwrap();
        Trip {
            stops: self.stops.iter().rev().copied().collect(),
            elapsed: self.elapsed.iter().rev().map(|t| total - t).collect(),
            km: self.km,
        }
    }
}
impl World {
    /// The way of ships between two harbors, over open water only.
    pub fn voyage(&self, from: usize, to: usize) -> Option<Trip> {
        let (a, b) = (self.places[from].harbor?, self.places[to].harbor?);
        let water: Vec<bool> = (0..self.areas.len())
            .map(|i| i == a || i == b || self.ground(i) == Ground::Sea)
            .collect();
        let (trip, closed) = self.path(a, b, &water);
        (a != b && closed.is_empty()).then_some(trip)
    }
}

pub fn raze_minutes(army: Army, scale: Scale) -> i64 {
    let men = i64::from(count(army));
    let units = if scale == Scale::Units {
        men
    } else {
        men / 1000
    };
    (RAZE_WORK / units.max(1)).clamp(QUICKEST, RAZE_LIMIT)
}
pub fn shelling_minutes(ships: u32) -> i64 {
    (SHELLING_WORK / i64::from(ships.max(1))).max(QUICKEST)
}

impl Game {
    pub fn port(&self, i: usize) -> Option<&Port> {
        self.harbors.ports.get(&i)
    }
    /// Whether a port stands in the province.
    pub fn has_port(&self, i: usize) -> bool {
        self.port(i).is_some_and(|p| p.standing)
    }
    /// The first ferry cities already have a port when a campaign starts.
    pub(crate) fn found_ports(&mut self, w: &World) {
        if std::mem::replace(&mut self.harbors.founded, true) {
            return;
        }
        for code in FERRIES.iter().flat_map(|&(a, b)| [a, b]).chain(["LT"]) {
            let i = w.id(code);
            // The line of Rome sails from Latina, the closest city to its shore.
            if w.places[i].harbor.is_some() {
                self.harbors.ports.entry(i).or_default().standing = true
            }
        }
    }
    /// Whether troops of a region may pass between land and sea at this city.
    pub fn may_board(&self, r: usize, i: usize) -> bool {
        let owner = self.provinces[i].owner;
        self.has_port(i)
            && (owner == r
                || self.neutral(owner).is_some_and(|n| n.open)
                || self.partners(r, owner)
                || self.diplomacy.open_borders(owner, r) && !self.diplomacy.at_war(owner, r))
    }
    /// The neutral country or the harbor that stops troops on their route, by province, and why.
    /// No permission to pass changes that.
    pub fn harbor_block(
        &self,
        w: &World,
        r: usize,
        t: &Trip,
        closed: &[usize],
    ) -> Option<(usize, String)> {
        let wall = self.neutral_block(w, closed);
        if let Some(wall) = wall.or_else(|| self.neutral_trespass(w, r, closed)) {
            return Some(wall);
        }
        let k = t
            .stops
            .iter()
            .position(|a| !w.land(*a) && closed.contains(a))?;
        let leaving = k > 0 && w.land(t.stops[k - 1]);
        let mut i = w.areas[t.stops[k]].province;
        // The way may end on another shore only because the port of the target stands.
        let goal = w.areas[*t.stops.last().unwrap()].province;
        if self.provinces[i].owner != r && self.provinces[goal].owner != r && self.has_port(goal) {
            i = goal
        }
        let city = w.places[i].city();
        let why = if self.provinces[i].owner == r {
            t!("harbor.build_port_first", city)
        } else if leaving {
            t!("harbor.troops_go_sea_only").into()
        } else if self.has_port(i) {
            t!("harbor.port_still_stands_destroy", city)
        } else {
            t!("harbor.attack_itself_land_there", city)
        };
        Some((i, why))
    }
    /// Open areas for troops bound for one place. A landing on a hostile shore is an attack on
    /// its city, never a way to the land behind it.
    pub fn open_way(&self, w: &World, r: usize, to: usize, attack: bool) -> Vec<bool> {
        let p = w.areas[to].province;
        let mut open = self.open_areas(
            w,
            Travel::Troops {
                region: r,
                target: attack.then_some(p),
            },
        );
        if attack
            && to != w.depot(p)
            && let Some(h) = w.places[p].harbor
        {
            open[h] = self.may_board(r, p)
        }
        // Whoever only wants to stand on foreign land needs passage there too.
        if attack || self.military_owner(w, to) == r {
            open[to] = true
        }
        open
    }
    /// Troops cannot land where a port has risen since they set out. They sail back.
    pub(crate) fn turned_away(&mut self, w: &World, o: &crate::game::Order) -> bool {
        let shore = o.trip.as_ref().and_then(|t| t.stops.last());
        let Some(i) = shore.and_then(|&a| w.harbor_of(a)) else {
            return false;
        };
        if !self.has_port(i) {
            return false;
        }
        self.retreat(o.region, o.from, o.army);
        let msg = t!("harbor.port_held_off_landing", w.places[i].city());
        self.record_to("shield", msg, Some(i), &[o.region, self.provinces[i].owner]);
        true
    }
    /// Whether enemy troops stand at the gates of a province.
    fn threatened(&self, i: usize) -> bool {
        self.sieges.iter().any(|s| s.province == i)
            || self.port(i).is_some_and(|p| p.raze.is_some())
            || self
                .harbors
                .raids
                .iter()
                .any(|r| r.to == i && r.phase == Phase::Shelling)
    }
    /// The price of a port or a siege ship, or why it cannot be built now.
    pub fn harbor_plan(&self, w: &World, i: usize, id: &str) -> Result<crate::catalog::Item> {
        if !self.owns(i) {
            return Err(t!("harbor.select_province_you_control").into());
        }
        if w.places[i].harbor.is_none() {
            return Err(t!("harbor.only_city_close_sea").into());
        }
        let port = self.port(i);
        if port.is_some_and(|p| p.job.is_some()) {
            return Err(t!("harbor.construction_progress").into());
        }
        let standing = self.has_port(i);
        match id {
            "port" if standing => return Err(t!("harbor.already_built").into()),
            "siege_ship" if !standing => return Err(t!("harbor.build_port_first_2").into()),
            "siege_ship" if self.fleet(i) >= MAX_SHIPS => {
                return Err(t!("harbor.port_holds_siege_ships", MAX_SHIPS));
            }
            "port" | "siege_ship" => (),
            _ => return Err(t!("harbor.unknown_harbor_work").into()),
        }
        if self.threatened(i) {
            return Err(t!("harbor.drive_enemy_away_first").into());
        }
        self.network.regions[self.region].check(id)?;
        let p = item(id);
        self.check_materials(i, p)?;
        Ok(p)
    }
    /// Siege ships at anchor and those on their way back to this port.
    pub(crate) fn fleet(&self, i: usize) -> u32 {
        let away: u32 = self
            .harbors
            .raids
            .iter()
            .filter(|r| r.from == i && r.region == self.provinces[i].owner)
            .map(|r| r.ships)
            .sum();
        self.port(i).map_or(0, |p| p.ships) + away
    }
    /// The largest group of a region's troops that can reach the port of a province on foot:
    /// at one of its road intersections, or besieging it with no battle under way.
    pub fn wreckers(&self, w: &World, r: usize, i: usize) -> Option<(usize, Army)> {
        let siege = self
            .siege(i, r)
            .filter(|s| !s.fighting)
            .map(|s| (s.area(), s.army));
        let posts = w.places[i].areas.iter().filter_map(|a| {
            let n = self.network.nodes.get(a)?;
            (n.occupier == Some(r)).then_some((*a, n.army))
        });
        posts
            .chain(siege)
            .filter(|(_, army)| count(*army) > 0)
            .max_by_key(|(a, army)| (count(*army), std::cmp::Reverse(*a)))
    }
    /// Troops ready to tear down an enemy port and the minutes they need.
    pub fn raze_plan(&self, w: &World, i: usize) -> Result<(usize, i64)> {
        let r = self.region;
        let owner = self
            .provinces
            .get(i)
            .ok_or(t!("harbor.unknown_province"))?
            .owner;
        if owner == r || !self.has_port(i) {
            return Err(t!("harbor.no_enemy_port_stands").into());
        }
        if self.port(i).is_some_and(|p| p.raze.is_some()) {
            return Err(t!("harbor.troops_already_tear_port").into());
        }
        let (a, army) = self
            .wreckers(w, r, i)
            .ok_or(t!("harbor.take_road_intersection_province"))?;
        if !self.diplomacy.at_war(r, owner) {
            return Err(t!("harbor.you_not_at_war", REGIONS[owner]));
        }
        Ok((a, raze_minutes(army, self.scale)))
    }
    /// The voyage of siege ships to an enemy port and the minutes it takes.
    pub fn raid_plan(&self, w: &World, from: usize, to: usize, ships: u32) -> Result<(Trip, i64)> {
        let r = self.region;
        if from.max(to) >= self.provinces.len() || !self.owns(from) || !self.has_port(from) {
            return Err(t!("harbor.choose_port_you_control").into());
        }
        let owner = self.provinces[to].owner;
        if owner == r || !self.has_port(to) {
            return Err(t!("harbor.no_enemy_port_stands").into());
        }
        if ships == 0 || self.port(from).unwrap().ships < ships {
            return Err(t!("harbor.not_enough_siege_ships").into());
        }
        self.hostility_check(r, owner)?;
        let trip = w.voyage(from, to).ok_or(t!("harbor.no_way_by_sea"))?;
        let tired = self.broke_peace(r) || self.breaks_peace(r, owner);
        let time = self.trip_time(w, r, &trip, Army::default(), 0., tired);
        Ok((trip, time))
    }
    pub(crate) fn harbor_order(&mut self, w: &World, action: Action) -> Result {
        let r = self.region;
        match action {
            Action::Build(i) | Action::Ship(i) => {
                let id = if matches!(action, Action::Build(_)) {
                    "port"
                } else {
                    "siege_ship"
                };
                let p = self.harbor_plan(w, i, id)?;
                self.pay((p.gold, 0))?;
                for (k, v) in p.materials().into_iter().enumerate() {
                    self.take_stock(r, i, k, v)
                }
                let end = self.now + self.network.regions[r].minutes(p.minutes, true);
                let key = self.network.key();
                self.harbors.ports.entry(i).or_default().job = Some(Construction {
                    key,
                    id: id.into(),
                    start: self.now,
                    end,
                    paid: p,
                });
            }
            Action::Cancel(i, key) | Action::Rush(i, key) => {
                let job = self
                    .port(i)
                    .filter(|_| self.owns(i))
                    .and_then(|p| p.job.clone())
                    .filter(|j| j.key == key)
                    .ok_or(t!("harbor.construction_finished"))?;
                if matches!(action, Action::Rush(..)) {
                    self.spend_tokens(job.paid.rush_tokens)?;
                    self.finish_works(w, i);
                    return Ok(());
                }
                let port = self.harbors.ports.get_mut(&i).unwrap();
                port.job = None;
                if !port.standing && !port.ruined {
                    self.harbors.ports.remove(&i);
                }
                self.regions[r].gold =
                    (self.regions[r].gold + job.paid.gold).min(self.trade.gold_limit(r));
                for (k, v) in job.paid.materials().into_iter().enumerate() {
                    self.return_stock(r, i, k, v / 2)
                }
            }
            Action::Raze(i) => {
                let (area, time) = self.raze_plan(w, i)?;
                let owner = self.provinces[i].owner;
                self.harbors.ports.get_mut(&i).unwrap().raze = Some(Raze {
                    region: r,
                    area,
                    start: self.now,
                    end: self.now + time,
                });
                let msg = t!(
                    "harbor.troops_tear_down_port",
                    REGIONS[r],
                    w.places[i].city()
                );
                self.record_to("swords", msg, Some(i), &[r, owner]);
            }
            Action::Bombard { from, to, ships } => {
                let (trip, time) = self.raid_plan(w, from, to, ships)?;
                self.pay(self.scale.mission_cost(Mission::Attack, ships))?;
                let defender = self.provinces[to].owner;
                self.aggression(w, r, Some(defender), &[], to);
                self.harbors.ports.get_mut(&from).unwrap().ships -= ships;
                let id = self.network.key();
                self.harbors.raids.push(Raid {
                    id,
                    region: r,
                    defender,
                    from,
                    to,
                    ships,
                    phase: Phase::Sailing,
                    start: self.now,
                    end: self.now + time,
                    trip,
                });
                let msg = t!(
                    "harbor.sailed",
                    t!("count.siege_ships", ships),
                    w.places[to].city()
                );
                self.note("swords", msg, Some(to));
            }
            Action::Recall(id) => {
                let k = self
                    .harbors
                    .raids
                    .iter()
                    .position(|x| x.id == id && x.region == r && x.phase != Phase::Returning)
                    .ok_or(t!("harbor.these_ships_already_their"))?;
                let raid = self.harbors.raids.remove(k);
                let to = raid.to;
                self.sail_home(w, raid);
                self.note(
                    "flag",
                    t!("harbor.siege_ships_called_back").into(),
                    Some(to),
                );
            }
        }
        Ok(())
    }
    fn finish_works(&mut self, w: &World, i: usize) {
        let owner = self.provinces[i].owner;
        let port = self.harbors.ports.get_mut(&i).unwrap();
        let job = port.job.take().unwrap();
        let city = w.places[i].city();
        if job.id == "port" {
            (port.standing, port.ruined) = (true, false);
            self.record_to("flag", t!("harbor.port_ready", city), Some(i), &[owner])
        } else {
            port.ships += 1;
            let msg = t!("harbor.siege_ship_ready", city);
            self.whisper("flag", msg, Some(i), &[owner])
        }
    }
    /// The port is gone, with every ship and work in it.
    fn ruin(&mut self, w: &World, i: usize, by: usize) {
        self.harbors.ports.insert(
            i,
            Port {
                ruined: true,
                ..Default::default()
            },
        );
        let owner = self.provinces[i].owner;
        self.war_score(by, owner, crate::treaty::BATTLE_SCORE);
        let msg = t!("harbor.destroyed_port", REGIONS[by], w.places[i].city());
        self.record_to("swords", msg, Some(i), &[by, owner]);
    }
    /// Whether the troops tearing down a port are still there and still at war.
    fn razing(&self, w: &World, i: usize, x: Raze) -> bool {
        let owner = self.provinces[i].owner;
        // Besiegers move on from area to area and keep at it.
        let there = self.siege(i, x.region).is_some_and(|s| !s.fighting)
            || self.network.nodes.get(&x.area).is_some_and(|n| {
                w.areas[x.area].province == i && n.occupier == Some(x.region) && count(n.army) > 0
            });
        there && owner != x.region && self.diplomacy.at_war(x.region, owner)
    }
    /// Ships turn around on open water, or leave a harbor under fire.
    fn sail_home(&mut self, w: &World, mut raid: Raid) {
        let total = raid.end - raid.start;
        let done = self.now - raid.start;
        let shelling = raid.phase == Phase::Shelling;
        raid.trip = raid.trip.reversed();
        raid.phase = Phase::Returning;
        if shelling {
            let time = self.journey(w, raid.region, &raid.trip, Army::default(), 0.);
            (raid.start, raid.end) = (self.now, self.now + time)
        } else {
            raid.end = self.now + done.max(1);
            raid.start = raid.end - total
        }
        self.harbors.raids.push(raid)
    }
    fn raid_step(&mut self, w: &World, mut raid: Raid) {
        let (r, to) = (raid.region, raid.to);
        let city = w.places[to].city();
        if raid.phase == Phase::Returning {
            // Another own port takes the ships in when theirs is lost.
            let here = *raid.trip.stops.last().unwrap();
            let home = w.areas[here].province;
            let free = |i: usize| {
                self.provinces[i].owner == r
                    && self.has_port(i)
                    && self.port(i).unwrap().ships + raid.ships <= MAX_SHIPS
            };
            if free(home) {
                self.harbors.ports.get_mut(&home).unwrap().ships += raid.ships;
                let msg = t!("harbor.siege_ships_back", w.places[home].city());
                return self.whisper("flag", msg, Some(home), &[r]);
            }
            let next = (0..self.provinces.len())
                .filter(|&i| i != home && free(i))
                .filter_map(|i| Some((w.voyage(home, i)?, i)))
                .min_by_key(|(t, i)| (*t.elapsed.last().unwrap(), *i));
            let Some((trip, port)) = next else {
                let msg = t!("harbor.siege_ships_found_no").into();
                return self.whisper("swords", msg, Some(home), &[r]);
            };
            let time = self.journey(w, r, &trip, Army::default(), 0.);
            (raid.trip, raid.from) = (trip, port);
            (raid.start, raid.end) = (self.now, self.now + time);
            return self.harbors.raids.push(raid);
        }
        let owner = self.provinces[to].owner;
        if owner == r || !self.has_port(to) || !self.diplomacy.at_war(r, owner) {
            let msg = t!("harbor.siege_ships_left_peace", city);
            self.whisper("flag", msg, Some(to), &[r]);
            return self.sail_home(w, raid);
        }
        if raid.phase == Phase::Sailing {
            let port = self.harbors.ports.get_mut(&to).unwrap();
            let sunk = port.ships.min(raid.ships);
            port.ships -= sunk;
            raid.ships -= sunk;
            if sunk > 0 {
                let msg = format!(
                    "{} · {}",
                    t!("harbor.sea_battle_off", city),
                    t!("harbor.each_side_lost", t!("count.siege_ships", sunk))
                );
                self.record_to("swords", msg, Some(to), &[r, owner]);
            }
            if raid.ships == 0 {
                return;
            }
            raid.phase = Phase::Shelling;
            raid.defender = owner;
            (raid.start, raid.end) = (self.now, self.now + shelling_minutes(raid.ships));
            let msg = t!("harbor.siege_ships_shell_port", REGIONS[r], city);
            self.record_to("swords", msg, Some(to), &[r, owner]);
            return self.harbors.raids.push(raid);
        }
        self.ruin(w, to, r);
        self.sail_home(w, raid)
    }
    /// Minutes until the next work, raid or ruin in a harbor.
    pub fn harbor_events(&self) -> impl Iterator<Item = i64> + '_ {
        self.harbors
            .ports
            .values()
            .flat_map(|p| [p.job.as_ref().map(|j| j.end), p.raze.map(|x| x.end)])
            .flatten()
            .chain(self.harbors.raids.iter().map(|x| x.end))
            .map(|t| (t - self.now).max(1))
    }
    pub(crate) fn finish_harbors(&mut self, w: &World) {
        if self.harbors.ports.is_empty() && self.harbors.raids.is_empty() {
            return;
        }
        for i in self.harbors.ports.keys().copied().collect::<Vec<_>>() {
            let port = &self.harbors.ports[&i];
            if port.job.as_ref().is_some_and(|j| j.end <= self.now) {
                self.finish_works(w, i)
            }
            let Some(x) = self.harbors.ports[&i].raze else {
                continue;
            };
            if !self.razing(w, i, x) {
                self.harbors.ports.get_mut(&i).unwrap().raze = None
            } else if x.end <= self.now {
                self.ruin(w, i, x.region)
            }
        }
        while let Some(k) = (0..self.harbors.raids.len())
            .filter(|&k| self.harbors.raids[k].end <= self.now)
            .min_by_key(|&k| (self.harbors.raids[k].end, self.harbors.raids[k].id))
        {
            let raid = self.harbors.raids.remove(k);
            self.raid_step(w, raid)
        }
    }
    /// The port changes hands with its city. Works end and ships at anchor are scuttled.
    pub(crate) fn seize_port(&mut self, i: usize) {
        if let Some(p) = self.harbors.ports.get_mut(&i) {
            (p.job, p.raze, p.ships) = (None, None, 0);
            if !p.standing && !p.ruined {
                self.harbors.ports.remove(&i);
            }
        }
    }
    /// Leave out the works and ships of other governments.
    pub(crate) fn hide_harbors(&mut self, r: usize, seen: impl Fn(usize) -> bool) {
        for (&i, p) in &mut self.harbors.ports {
            if self.provinces[i].owner != r && !seen(i) {
                (p.job, p.ships) = (None, 0);
                p.raze = p.raze.filter(|x| x.region == r)
            }
        }
        self.harbors.ports.retain(|_, p| *p != Port::default())
    }
    pub(crate) fn check_harbors(&self, w: &World) -> Result {
        let n = self.provinces.len();
        let harbor = |i: usize| w.places.get(i).and_then(|p| p.harbor);
        if self.harbors.ports.iter().any(|(&i, p)| {
            harbor(i).is_none()
                || p.standing && p.ruined
                || !p.standing && (p.ships > 0 || p.raze.is_some())
                || p.ships > MAX_SHIPS
                || p.job.as_ref().is_some_and(|j| {
                    j.start > self.now
                        || j.end <= self.now
                        || j.id != if p.standing { "siege_ship" } else { "port" }
                })
                || p.raze.is_some_and(|x| {
                    x.region >= 20
                        || x.area >= w.areas.len()
                        || x.end <= self.now
                        || x.end <= x.start
                })
        }) || self.harbors.raids.iter().any(|x| {
            x.region.max(x.defender) >= 20
                || x.from.max(x.to) >= n
                || !(1..=MAX_SHIPS).contains(&x.ships)
                || x.end <= self.now
                || x.end <= x.start
                || x.trip.stops.len() < 2
                || !w.valid_path(&x.trip, x.trip.stops[0], *x.trip.stops.last().unwrap())
                || x.trip.stops.iter().any(|&a| w.land(a))
        }) {
            return Err("Invalid port or siege ships".into());
        }
        Ok(())
    }
}
