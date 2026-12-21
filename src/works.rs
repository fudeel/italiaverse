//! Fortifications on the map grid. The map is cut into squares of one map unit, a little over a
//! kilometre. Workers leave their town hall, follow the roads, leave them for open country,
//! where they move three times slower, build a watchtower or a line of wall squares and walk
//! home. Watchtowers see far and fire on enemy columns and besiegers in range. Walls stop enemy
//! columns on the roads they cross until the column breaks through. Troops can also leave the
//! road to raze a structure of a government they fight.
//!
//! Every trip is planned when it starts: a list of waypoints with the minute each is reached.
//! Positions between them are interpolated, so the host and every browser agree on where a
//! crew or an army stands at any minute.
use crate::{
    camp::{Army, Price, SUPPLIES, count, resize},
    game::{Game, Mission, Order, number},
    geo::{Point, REGIONS, World, distance},
    passage::Travel,
};
use serde::{Deserialize, Serialize};

/// Map units per grid square.
pub const CELL: f32 = 1.;
/// Road kilometres per map unit, the factor the roads use.
pub const KM: f32 = 1.12;
/// Minutes per road kilometre for workers with their carts.
pub const WALK: f32 = 5.;
/// Minutes per road kilometre for troops, before composition, policies and campaign rules.
pub const MARCH: f32 = 4.;
/// Open country takes three times as long as a road.
pub const OFF_ROAD: f32 = 3.;
/// Columns gather for an hour before they set out, as for any march.
pub const MUSTER: i64 = 60;
/// Watchtowers fire every half hour on one enemy force within five squares.
pub const TOWER_RANGE: f32 = 5.;
pub const VOLLEY: i64 = 30;
pub const VOLLEY_HITS: u32 = 40;
/// Wall squares in one order and structures in one province.
pub const MAX_LINE: usize = 24;
pub const MAX_WORKS: usize = 80;
/// Workers in one crew.
pub const MAX_CREW: u32 = 12;
/// Breaking a wall or razing a tower takes integrity divided by strength, in hours.
pub const ASSAULT_MIN: i64 = 30;
pub const ASSAULT_MAX: i64 = 12 * 60;

/// Column and row of a grid square.
pub type Cell = (i16, i16);
pub fn cell_at((x, y): Point) -> Cell {
    ((x / CELL).floor() as i16, (y / CELL).floor() as i16)
}
pub fn center((c, r): Cell) -> Point {
    ((c as f32 + 0.5) * CELL, (r as f32 + 0.5) * CELL)
}
/// Squares on a straight line between two squares, both included. Neighbours touch at a side
/// or a corner, so the line has no gaps.
pub fn line(a: Cell, b: Cell) -> Vec<Cell> {
    let (dx, dy) = (b.0 as i32 - a.0 as i32, b.1 as i32 - a.1 as i32);
    let n = dx.abs().max(dy.abs());
    (0..=n)
        .map(|i| {
            let f =
                |a: i16, d: i32| a + (d * i * 2 + n * d.signum()).div_euclid(2 * n.max(1)) as i16;
            if n == 0 { a } else { (f(a.0, dx), f(a.1, dy)) }
        })
        .collect()
}
fn adjacent(a: Cell, b: Cell) -> bool {
    a != b && (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1
}
/// Where a segment first enters a square, as a share of the segment.
pub fn enters(a: Point, b: Point, cell: Cell) -> Option<f32> {
    let (x0, y0) = (cell.0 as f32 * CELL, cell.1 as f32 * CELL);
    let (mut t0, mut t1) = (0f32, 1f32);
    for (p, d, lo) in [(a.0, b.0 - a.0, x0), (a.1, b.1 - a.1, y0)] {
        let hi = lo + CELL;
        if d.abs() < 1e-6 {
            if p < lo || p > hi {
                return None;
            }
        } else {
            let (u, v) = ((lo - p) / d, (hi - p) / d);
            t0 = t0.max(u.min(v));
            t1 = t1.min(u.max(v));
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}
fn lerp(a: Point, b: Point, f: f32) -> Point {
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}
/// Minutes to bring down a structure of this integrity with this attack strength.
pub fn assault(integrity: i64, strength: u32) -> i64 {
    (60 * integrity / strength.max(1) as i64).clamp(ASSAULT_MIN, ASSAULT_MAX)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Work {
    Tower,
    Wall,
}
pub const WORKS: [Work; 2] = [Work::Tower, Work::Wall];
impl Work {
    pub fn name(self) -> &'static str {
        ["Watchtower", "Wall"][self as usize]
    }
    pub fn model(self) -> &'static str {
        ["watch", "wall"][self as usize]
    }
    /// Gold, food, timber and stone for one square.
    pub fn price(self) -> Price {
        [Price(120, 0, 60, 120), Price(15, 0, 0, 40)][self as usize]
    }
    /// Worker-minutes to build one square.
    pub fn labor(self) -> i64 {
        [960, 240][self as usize]
    }
    /// Strength-hours an assault needs to bring it down.
    pub fn integrity(self) -> i64 {
        [3000, 2000][self as usize]
    }
    /// Squares it sees once complete.
    pub fn sight(self) -> f32 {
        [crate::sight::TOWER_SIGHT, 2.][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Waypoint {
    pub x: f32,
    pub y: f32,
    pub at: i64,
}
impl Waypoint {
    pub fn point(self) -> Point {
        (self.x, self.y)
    }
}
/// Position along waypoints at a minute. Two waypoints at one place make a stop.
pub fn along(path: &[Waypoint], t: i64) -> Point {
    let k = path.partition_point(|p| p.at <= t);
    if k == 0 {
        return path[0].point();
    }
    if k >= path.len() {
        return path[path.len() - 1].point();
    }
    let (a, b) = (path[k - 1], path[k]);
    lerp(
        a.point(),
        b.point(),
        (t - a.at) as f32 / (b.at - a.at).max(1) as f32,
    )
}
fn push(path: &mut Vec<Waypoint>, (x, y): Point, minutes: i64) {
    let at = path.last().map_or(0, |p| p.at) + minutes;
    path.push(Waypoint { x, y, at })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Structure {
    pub id: u32,
    pub kind: Work,
    pub cell: Cell,
    /// The province it stands in. Its owner owns the structure.
    pub province: usize,
    /// The minute it stands complete.
    pub ready: i64,
}
impl Structure {
    pub fn standing(&self, now: i64) -> bool {
        self.ready <= now
    }
    pub fn at(&self) -> Point {
        center(self.cell)
    }
}
/// Workers out of their town hall to build.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Crew {
    pub id: u32,
    pub home: usize,
    pub workers: u32,
    pub path: Vec<Waypoint>,
    /// Structures it builds, in order.
    pub sites: Vec<u32>,
    /// The waypoint where it left the road on the way out.
    pub exit: usize,
}
impl Crew {
    pub fn end(&self) -> i64 {
        self.path[self.path.len() - 1].at
    }
    pub fn position(&self, t: i64) -> Point {
        along(&self.path, t)
    }
}
/// Troops sent off the road to raze a structure.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sortie {
    pub id: u32,
    pub region: usize,
    pub from: usize,
    pub target: u32,
    pub army: Army,
    pub path: Vec<Waypoint>,
    /// The assault runs from this waypoint to the next one. Past the end once called off.
    pub strike: usize,
    /// Walls broken through on the way out, with the minute each falls.
    #[serde(default)]
    pub breaches: Vec<(u32, i64)>,
    /// Soldiers lost to watchtowers.
    #[serde(default)]
    pub shot: u32,
}
impl Sortie {
    pub fn end(&self) -> i64 {
        self.path[self.path.len() - 1].at
    }
    pub fn position(&self, t: i64) -> Point {
        along(&self.path, t)
    }
    /// Minute the assault begins and ends, unless it was called off.
    pub fn assault(&self) -> Option<(i64, i64)> {
        (self.strike + 1 < self.path.len())
            .then(|| (self.path[self.strike].at, self.path[self.strike + 1].at))
    }
}
/// A column stopped at a wall on its road until it breaks through.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Halt {
    pub wall: u32,
    pub x: f32,
    pub y: f32,
    /// Share of the road behind the column when it reaches the wall.
    pub at: f32,
    pub from: i64,
    pub until: i64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Works {
    pub structures: Vec<Structure>,
    pub crews: Vec<Crew>,
    pub sorties: Vec<Sortie>,
    pub next: u32,
}
impl Works {
    pub fn get(&self, id: u32) -> Option<&Structure> {
        self.structures.iter().find(|s| s.id == id)
    }
    pub fn on(&self, cell: Cell) -> Option<&Structure> {
        self.structures.iter().find(|s| s.cell == cell)
    }
    fn id(&mut self) -> u32 {
        self.next = self.next.wrapping_add(1);
        self.next
    }
}

impl Order {
    /// Minutes the column spends at walls.
    pub fn halted(&self) -> i64 {
        self.halts.iter().map(|h| h.until - h.from).sum()
    }
    /// Where the column is at a minute: on its road, at a wall it breaks through, or on the
    /// direct line an envoy travels.
    pub fn position(&self, w: &World, t: i64) -> Point {
        let Some(trip) = &self.trip else {
            let f = (t - self.start) as f32 / (self.end - self.start).max(1) as f32;
            return lerp(
                w.places[self.from].seat,
                w.places[self.to].seat,
                f.clamp(0., 1.),
            );
        };
        if let Some(h) = self.halts.iter().find(|h| (h.from..h.until).contains(&t)) {
            return (h.x, h.y);
        }
        let pause: i64 = self
            .halts
            .iter()
            .map(|h| (t.min(h.until) - h.from).max(0))
            .sum();
        let moving = (self.end - self.start - self.halted()).max(1);
        let progress = ((t - self.start - pause) as f32 / moving as f32).clamp(0., 1.);
        let (leg, f) = trip.leg_at(progress);
        lerp(
            w.areas[trip.stops[leg]].center,
            w.areas[trip.stops[leg + 1]].center,
            f,
        )
    }
    /// Share of the road behind the column at a minute.
    pub fn progress(&self, t: i64) -> f32 {
        let pause: i64 = self
            .halts
            .iter()
            .map(|h| (t.min(h.until) - h.from).max(0))
            .sum();
        let moving = (self.end - self.start - self.halted()).max(1);
        ((t - self.start - pause) as f32 / moving as f32).clamp(0., 1.)
    }
    /// Place the halts not yet reached along the road and move the arrival accordingly.
    fn retime(&mut self, moving: i64, now: i64) {
        self.halts.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut pause = 0;
        for h in &mut self.halts {
            let length = h.until - h.from;
            if h.from > now {
                h.from = (self.start + (h.at * moving as f32).round() as i64 + pause).max(now);
                h.until = h.from + length;
            }
            pause += h.until - h.from;
        }
        self.end = self.start + moving + pause;
    }
}

/// How a traveller reaches a square off the road: waypoints from the first road stop, the
/// length of each leg in road kilometres, open country counted three times, and the waypoint
/// where it leaves the road.
struct Approach {
    points: Vec<Point>,
    cost: Vec<f32>,
    exit: usize,
}
impl World {
    /// Follow the road stops, then leave the road where the square is closest: at the last
    /// stop, part way along the last leg or part way along a road out of the last comune.
    fn approach(&self, stops: &[usize], site: Point) -> Approach {
        let k = stops.len() - 1;
        let a = stops[k];
        let at = |i: usize| self.areas[i].center;
        let km = |i: usize, j: usize| self.road(i, j).map_or(0., |r| r.km as f32);
        let mut cum = vec![0f32];
        for l in stops.windows(2) {
            cum.push(cum.last().unwrap() + km(l[0], l[1]));
        }
        let open = |p: Point| distance(p, site) * KM * OFF_ROAD;
        let project = |p: Point, q: Point| {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let len = dx * dx + dy * dy;
            if len < 1e-6 {
                0.
            } else {
                (((site.0 - p.0) * dx + (site.1 - p.1) * dy) / len).clamp(0., 1.)
            }
        };
        // (cost, stops kept, leg to follow part way and its share)
        let mut best = (cum[k] + open(at(a)), k, None);
        if k >= 1 {
            let f = project(at(stops[k - 1]), at(a));
            let q = lerp(at(stops[k - 1]), at(a), f);
            let cost = cum[k - 1] + f * km(stops[k - 1], a) + open(q);
            if cost < best.0 {
                best = (cost, k - 1, Some((a, f)));
            }
        }
        for r in &self.areas[a].roads {
            if r.ferry || (k >= 1 && r.to == stops[k - 1]) {
                continue;
            }
            let f = project(at(a), at(r.to));
            let q = lerp(at(a), at(r.to), f);
            let cost = cum[k] + f * r.km as f32 + open(q);
            if cost < best.0 {
                best = (cost, k, Some((r.to, f)));
            }
        }
        let (_, kept, leg) = best;
        let mut points: Vec<Point> = stops[..=kept].iter().map(|&s| at(s)).collect();
        let mut cost = vec![0.];
        for l in stops[..=kept].windows(2) {
            cost.push(km(l[0], l[1]));
        }
        if let Some((to, f)) = leg {
            let from = stops[kept];
            points.push(lerp(at(from), at(to), f));
            cost.push(f * km(from, to));
        }
        let exit = points.len() - 1;
        let q = points[exit];
        points.push(site);
        cost.push(open(q));
        Approach { points, cost, exit }
    }
}

impl Game {
    pub fn structure_owner(&self, s: &Structure) -> usize {
        self.provinces[s.province].owner
    }
    pub fn crew_owner(&self, c: &Crew) -> usize {
        self.provinces[c.home].owner
    }
    /// Workers of a province out with a crew.
    pub fn away(&self, i: usize) -> u32 {
        self.works
            .crews
            .iter()
            .filter(|c| c.home == i)
            .map(|c| c.workers)
            .sum()
    }
    /// Workers a province can send: idle ones, then builders.
    pub fn crew_room(&self, i: usize) -> u32 {
        let c = &self.camps[i];
        c.idle() + c.assigned[3]
    }
    /// Why a square cannot take a structure of this government, if it cannot.
    pub fn site_check(&self, w: &World, cell: Cell) -> Result<usize, String> {
        let p = center(cell);
        let province = w
            .province_at(p)
            .ok_or("Build on land inside your borders")?;
        if self.provinces[province].owner != self.region {
            return Err("Build on land inside your borders".into());
        }
        if self.works.on(cell).is_some() {
            return Err("This square is taken".into());
        }
        if distance(p, w.places[province].seat) < CELL {
            return Err("Leave the town square free".into());
        }
        Ok(province)
    }
    /// Gold and materials for squares of a kind.
    pub fn works_price(&self, kind: Work, squares: usize) -> Price {
        let p = kind.price();
        let n = squares as i64;
        Price(p.0 * n, p.1 * n, p.2 * n, p.3 * n)
    }
    pub fn build(
        &mut self,
        w: &World,
        from: usize,
        kind: Work,
        cells: Vec<Cell>,
        workers: u32,
    ) -> Result<(), String> {
        if !self.owns(from) {
            return Err("Send workers from a province you control".into());
        }
        let limit = if kind == Work::Tower { 1 } else { MAX_LINE };
        if cells.is_empty() || cells.len() > limit {
            return Err(format!("Place 1 to {limit} squares"));
        }
        if cells.windows(2).any(|p| !adjacent(p[0], p[1]))
            || cells
                .iter()
                .enumerate()
                .any(|(i, c)| cells[..i].contains(c))
        {
            return Err("A wall runs through touching squares".into());
        }
        let mut provinces = vec![];
        for &c in &cells {
            provinces.push(self.site_check(w, c)?);
        }
        for &p in &provinces {
            let here = self.works.structures.iter().filter(|s| s.province == p);
            if here.count() + provinces.iter().filter(|&&q| q == p).count() > MAX_WORKS {
                return Err(format!(
                    "{} holds {MAX_WORKS} structures",
                    w.places[p].city()
                ));
            }
        }
        if workers == 0 || workers > MAX_CREW {
            return Err(format!("Send 1 to {MAX_CREW} workers"));
        }
        if workers > self.crew_room(from) {
            return Err("Not enough idle workers or builders".into());
        }
        let price = self.works_price(kind, cells.len());
        if self.regions[self.region].gold < price.0 {
            return Err("Need more gold".into());
        }
        for (n, v) in price.materials().into_iter().enumerate() {
            if v * 5 > self.camps[from].stores[n] {
                return Err(format!(
                    "Need {} more {} in {}",
                    v - self.camps[from].stores[n] / 5,
                    SUPPLIES[n].to_lowercase(),
                    w.places[from].city()
                ));
            }
        }
        let first = center(cells[0]);
        let area = w
            .area_at(provinces[0], first)
            .unwrap_or(w.depot(provinces[0]));
        let open = self.open_areas(
            w,
            Travel::Troops {
                region: self.region,
                target: None,
            },
        );
        let (trip, closed) = w.path(w.depot(from), area, &open);
        if !closed.is_empty() {
            return Err("No road to this square through your land".into());
        }
        // Plan the whole trip: out by road, across country, square after square, and back.
        let go = w.approach(&trip.stops, first);
        let leg = |km: f32, rate: f32| ((km * rate).round() as i64).max(1);
        let mut path = vec![];
        for (k, (&p, &m)) in go.points.iter().zip(&go.cost).enumerate() {
            push(&mut path, p, if k == 0 { self.now } else { leg(m, WALK) });
        }
        let labor = (kind.labor() + workers as i64 - 1) / workers as i64;
        let mut sites = vec![];
        for (k, &c) in cells.iter().enumerate() {
            if k > 0 {
                let walk = distance(center(cells[k - 1]), center(c)) * KM * OFF_ROAD;
                push(&mut path, center(c), leg(walk, WALK));
            }
            push(&mut path, center(c), labor);
            let id = self.works.id();
            self.works.structures.push(Structure {
                id,
                kind,
                cell: c,
                province: provinces[k],
                ready: path.last().unwrap().at,
            });
            sites.push(id);
        }
        let last = center(*cells.last().unwrap());
        let exit = go.points[go.exit];
        push(
            &mut path,
            exit,
            leg(distance(last, exit) * KM * OFF_ROAD, WALK),
        );
        for k in (0..go.exit).rev() {
            push(&mut path, go.points[k], leg(go.cost[k + 1], WALK));
        }
        // Builders go first only when there are not enough idle workers.
        let c = &mut self.camps[from];
        let builders = workers.saturating_sub(c.idle());
        c.assigned[3] -= builders;
        c.workers -= workers;
        self.regions[self.region].gold -= price.0;
        for (v, cost) in c.stores.iter_mut().zip(price.materials()) {
            *v -= cost * 5
        }
        let id = self.works.id();
        self.works.crews.push(Crew {
            id,
            home: from,
            workers,
            path,
            sites,
            exit: go.exit,
        });
        let what = if cells.len() == 1 {
            kind.name().to_lowercase()
        } else {
            format!("{} wall squares", cells.len())
        };
        self.note(
            "hammer",
            format!(
                "{workers} workers left {} to build a {what}",
                w.places[from].city()
            ),
            Some(from),
        );
        Ok(())
    }
    /// A crew stops work and heads home from where it stands, by the road it came.
    fn turn_back(&mut self, k: usize) {
        let now = self.now;
        let c = &mut self.works.crews[k];
        if c.end() <= now {
            return;
        }
        let here = c.position(now);
        let road: Vec<Waypoint> = c.path[..=c.exit].to_vec();
        let on_road = c.path[c.exit].at >= now;
        let mut path: Vec<Waypoint> = c.path.iter().copied().filter(|p| p.at < now).collect();
        path.push(Waypoint {
            x: here.0,
            y: here.1,
            at: now,
        });
        let leg = |km: f32| ((km * WALK).round() as i64).max(1);
        if on_road {
            // Still on the road out: retrace the stops already passed.
            for k in (0..road.len()).rev().filter(|&k| road[k].at < now) {
                let back = distance(path.last().unwrap().point(), road[k].point()) * KM;
                push(&mut path, road[k].point(), leg(back));
            }
        } else {
            let exit = road[road.len() - 1];
            push(
                &mut path,
                exit.point(),
                leg(distance(here, exit.point()) * KM * OFF_ROAD),
            );
            for k in (0..road.len() - 1).rev() {
                push(&mut path, road[k].point(), road[k + 1].at - road[k].at);
            }
        }
        c.exit = path.len() - 1;
        c.path = path;
        // Squares not yet complete are abandoned.
        let open: Vec<u32> = c.sites.drain(..).collect();
        self.works
            .structures
            .retain(|s| !open.contains(&s.id) || s.ready <= now);
    }
    pub fn recall(&mut self, id: u32) -> Result<(), String> {
        let k = self
            .works
            .crews
            .iter()
            .position(|c| c.id == id && self.provinces[c.home].owner == self.region)
            .ok_or("That crew is already home")?;
        self.turn_back(k);
        Ok(())
    }
    pub fn demolish(&mut self, w: &World, id: u32) -> Result<(), String> {
        let s = self
            .works
            .get(id)
            .filter(|s| self.provinces[s.province].owner == self.region)
            .ok_or("Choose one of your structures")?
            .clone();
        self.remove_structure(w, id);
        self.note(
            "hammer",
            format!(
                "{} near {} torn down",
                s.kind.name(),
                w.places[s.province].city()
            ),
            Some(s.province),
        );
        Ok(())
    }
    /// Take a structure off the map. Crews building it go home, columns waiting at it go on.
    fn remove_structure(&mut self, w: &World, id: u32) {
        self.works.structures.retain(|s| s.id != id);
        for k in 0..self.works.crews.len() {
            if self.works.crews[k].sites.contains(&id) {
                self.turn_back(k)
            }
        }
        let now = self.now;
        let mut moved = false;
        for o in &mut self.orders {
            if o.halts.iter().any(|h| h.wall == id && h.until > now) {
                let moving = o.end - o.start - o.halted();
                o.halts.retain(|h| h.wall != id || h.from <= now);
                for h in &mut o.halts {
                    if h.wall == id {
                        h.until = h.until.min(now)
                    }
                }
                o.retime(moving, now);
                moved = true;
            }
        }
        if moved {
            self.orders.sort_by_key(|o| o.end);
        }
        let _ = w;
    }
    /// Standing walls of governments at war with a region that a segment crosses, by the
    /// share of the segment where it meets each.
    fn walls_across(&self, a: Point, b: Point, region: usize) -> Vec<(f32, u32)> {
        let (x0, x1) = (a.0.min(b.0) - CELL, a.0.max(b.0) + CELL);
        let (y0, y1) = (a.1.min(b.1) - CELL, a.1.max(b.1) + CELL);
        let mut out: Vec<(f32, u32)> = self
            .works
            .structures
            .iter()
            .filter(|s| s.kind == Work::Wall && s.standing(self.now))
            .filter(|s| {
                let (x, y) = s.at();
                (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
            })
            .filter(|s| {
                self.diplomacy
                    .at_war(self.provinces[s.province].owner, region)
            })
            .filter_map(|s| enters(a, b, s.cell).map(|t| (t, s.id)))
            .collect();
        out.sort_by(|p, q| p.0.total_cmp(&q.0));
        out
    }
    /// Stop a column at every enemy wall still ahead on its road. Sort the orders afterwards.
    pub(crate) fn halt_column(&mut self, w: &World, k: usize) {
        let o = &self.orders[k];
        let Some(trip) = &o.trip else { return };
        if !o.kind.armed() {
            return;
        }
        let total = *trip.elapsed.last().unwrap() as f32;
        let behind = o.progress(self.now);
        let strength = self.attack_strength(o.region, o.army);
        let mut found = vec![];
        for (i, l) in trip.stops.windows(2).enumerate() {
            if w.ferry(l[0], l[1]) {
                continue;
            }
            let (a, b) = (w.areas[l[0]].center, w.areas[l[1]].center);
            let (e0, e1) = (trip.elapsed[i] as f32, trip.elapsed[i + 1] as f32);
            for (t, wall) in self.walls_across(a, b, o.region) {
                let at = (e0 + t * (e1 - e0)) / total.max(1.);
                if at > behind && !o.halts.iter().any(|h| h.wall == wall) {
                    let (x, y) = lerp(a, b, t);
                    found.push(Halt {
                        wall,
                        x,
                        y,
                        at,
                        from: self.now + 1,
                        until: self.now + 1 + assault(Work::Wall.integrity(), strength),
                    });
                }
            }
        }
        if found.is_empty() {
            return;
        }
        let o = &mut self.orders[k];
        let moving = o.end - o.start - o.halted();
        o.halts.extend(found);
        o.retime(moving, self.now);
    }
    /// A finished wall stops the enemy columns whose road crosses it.
    fn wall_raised(&mut self, w: &World) {
        for k in 0..self.orders.len() {
            self.halt_column(w, k)
        }
        self.orders.sort_by_key(|o| o.end);
    }
    /// Send troops across country to raze a structure.
    pub fn raze(&mut self, w: &World, from: usize, target: u32, army: Army) -> Result<(), String> {
        if !self.owns(from) {
            return Err("Send troops from a province you control".into());
        }
        let s = self
            .works
            .get(target)
            .ok_or("That structure is gone")?
            .clone();
        let owner = self.provinces[s.province].owner;
        if owner == self.region {
            return Err("Tear down your own structures instead".into());
        }
        if army
            .iter()
            .zip(self.camps[from].army)
            .any(|(&n, have)| n > have)
            || count(army) == 0
        {
            return Err("Choose troops from this garrison".into());
        }
        self.hostility_check(self.region, owner)?;
        let site = s.at();
        let area = w.area_at(s.province, site).unwrap_or(w.depot(s.province));
        let open = self.open_areas(
            w,
            Travel::Troops {
                region: self.region,
                target: Some(s.province),
            },
        );
        let (trip, closed) = w.path(w.depot(from), area, &open);
        if !closed.is_empty() {
            return Err(format!("No permitted route · {}", self.closure(w, &closed)));
        }
        let men = count(army);
        self.pay(Mission::Attack.cost(men))?;
        if !self.diplomacy.at_war(self.region, owner) {
            self.aggression(w, self.region, Some(owner), &[], s.province);
        }
        let region = self.region;
        let go = w.approach(&trip.stops, site);
        // Composition, policies and campaign rules scale every leg alike.
        let pace =
            self.march_time(region, 6000 * self.rules.travel_pct as i64 / 100, army) as f32 / 6000.;
        let leg = |km: f32, rate: f32| ((km * rate * pace).round() as i64).max(1);
        let mut path = vec![];
        let first = go.points[0];
        push(&mut path, first, self.now);
        push(
            &mut path,
            first,
            (MUSTER * self.rules.travel_pct as i64 / 100).max(1),
        );
        let strength = self.attack_strength(region, army);
        let mut breaches = vec![];
        for k in 1..go.points.len() {
            let (a, b) = (go.points[k - 1], go.points[k]);
            let km = go.cost[k];
            let mut done = 0.;
            for (t, wall) in self.walls_across(a, b, region) {
                if wall == target || t <= done {
                    continue;
                }
                push(&mut path, lerp(a, b, t), leg(km * (t - done), MARCH));
                let p = path.last().unwrap().point();
                push(&mut path, p, assault(Work::Wall.integrity(), strength));
                breaches.push((wall, path.last().unwrap().at));
                done = t;
            }
            push(&mut path, b, leg(km * (1. - done), MARCH));
        }
        let strike = path.len() - 1;
        push(&mut path, site, assault(s.kind.integrity(), strength));
        let exit = go.points[go.exit];
        push(
            &mut path,
            exit,
            leg(distance(site, exit) * KM, MARCH * OFF_ROAD),
        );
        for k in (0..go.exit).rev() {
            push(&mut path, go.points[k], leg(go.cost[k + 1], MARCH));
        }
        let mut remain = self.camps[from].army;
        for j in 0..3 {
            remain[j] -= army[j]
        }
        self.set_army(from, remain);
        let id = self.works.id();
        self.works.sorties.push(Sortie {
            id,
            region,
            from,
            target,
            army,
            path,
            strike,
            breaches,
            shot: 0,
        });
        self.record_to(
            "swords",
            format!(
                "{} troops of {} march on a {} near {}",
                number(men as i64),
                REGIONS[region],
                s.kind.name().to_lowercase(),
                w.places[s.province].city()
            ),
            Some(s.province),
            &[region, owner],
        );
        Ok(())
    }
    /// Peace calls off the assaults between two governments.
    pub(crate) fn recall_sorties(&mut self, a: usize, b: usize) {
        let now = self.now;
        for k in 0..self.works.sorties.len() {
            let target = self.works.sorties[k].target;
            let Some(owner) = self
                .works
                .get(target)
                .map(|s| self.provinces[s.province].owner)
            else {
                continue;
            };
            let s = &mut self.works.sorties[k];
            if ![(a, b), (b, a)].contains(&(s.region, owner))
                || s.assault().is_none_or(|(_, end)| end <= now)
            {
                continue;
            }
            // Retrace the waypoints already passed, each leg as long as it took on the way out.
            let here = s.position(now);
            let passed: Vec<Waypoint> = s.path.iter().copied().filter(|p| p.at < now).collect();
            let mut path = passed.clone();
            path.push(Waypoint {
                x: here.0,
                y: here.1,
                at: now,
            });
            let (mut previous, mut last) = (here, now);
            for p in passed.iter().rev() {
                if distance(previous, p.point()) > 1e-3 {
                    push(&mut path, p.point(), (last - p.at).max(1));
                }
                (previous, last) = (p.point(), p.at);
            }
            s.strike = path.len();
            s.breaches.retain(|&(_, t)| t <= now);
            s.path = path;
        }
    }
    /// Peace lets columns pass the walls of the former enemy.
    pub(crate) fn lift_halts(&mut self, a: usize, b: usize) {
        let walls: Vec<(u32, usize)> = self
            .works
            .structures
            .iter()
            .filter(|s| s.kind == Work::Wall)
            .map(|s| (s.id, self.provinces[s.province].owner))
            .collect();
        let now = self.now;
        for o in &mut self.orders {
            let peace = |id: u32| {
                walls
                    .iter()
                    .any(|&(w, owner)| w == id && [(a, b), (b, a)].contains(&(owner, o.region)))
            };
            if !o.halts.iter().any(|h| h.until > now && peace(h.wall)) {
                continue;
            }
            let moving = o.end - o.start - o.halted();
            o.halts.retain(|h| h.from <= now || !peace(h.wall));
            for h in &mut o.halts {
                if peace(h.wall) {
                    h.until = h.until.min(now)
                }
            }
            o.retime(moving, now);
        }
        self.orders.sort_by_key(|o| o.end);
    }
    /// Is any watchtower at war with a force on the map?
    pub(crate) fn threat(&self) -> bool {
        let mut armed = 0u32;
        for o in self.orders.iter().filter(|o| o.kind.armed()) {
            armed |= 1 << o.region
        }
        for s in &self.works.sorties {
            armed |= 1 << s.region
        }
        for s in &self.sieges {
            armed |= 1 << s.region
        }
        armed != 0
            && self
                .works
                .structures
                .iter()
                .filter(|s| s.kind == Work::Tower && s.standing(self.now))
                .any(|s| {
                    let owner = self.provinces[s.province].owner;
                    (0..20).any(|r| armed & 1 << r != 0 && self.diplomacy.at_war(owner, r))
                })
    }
    /// The enemy force a standing watchtower aims at now, if one is in range.
    pub fn tower_target(&self, w: &World, s: &Structure) -> Option<Point> {
        if s.kind != Work::Tower || !s.standing(self.now) {
            return None;
        }
        let owner = self.provinces[s.province].owner;
        let p = s.at();
        let columns = self
            .orders
            .iter()
            .filter(|o| o.kind.armed())
            .map(|o| (o.region, o.position(w, self.now)));
        let sorties = self
            .works
            .sorties
            .iter()
            .map(|x| (x.region, x.position(self.now)));
        let sieges = self
            .sieges
            .iter()
            .map(|x| (x.region, w.areas[x.area()].center));
        columns
            .chain(sorties)
            .chain(sieges)
            .filter(|&(r, at)| {
                self.diplomacy.at_war(owner, r) && distance(p, at) <= TOWER_RANGE * CELL
            })
            .map(|(_, at)| at)
            .min_by(|a, b| distance(p, *a).total_cmp(&distance(p, *b)))
    }
    /// Every watchtower fires on the nearest enemy force within range.
    pub(crate) fn volley(&mut self, w: &World) {
        if self.now % VOLLEY != 0 || !self.threat() {
            return;
        }
        // (kind: 0 column, 1 sortie, 2 siege; index; region; position)
        let mut targets: Vec<(u8, usize, usize, Point)> = vec![];
        for (k, o) in self.orders.iter().enumerate() {
            if o.kind.armed() {
                targets.push((0, k, o.region, o.position(w, self.now)))
            }
        }
        for (k, s) in self.works.sorties.iter().enumerate() {
            targets.push((1, k, s.region, s.position(self.now)))
        }
        for (k, s) in self.sieges.iter().enumerate() {
            targets.push((2, k, s.region, w.areas[s.area()].center))
        }
        let mut hits = vec![0u32; targets.len()];
        let mut shooters: Vec<Vec<usize>> = vec![vec![]; targets.len()];
        for s in &self.works.structures {
            if s.kind != Work::Tower || !s.standing(self.now) {
                continue;
            }
            let owner = self.provinces[s.province].owner;
            let p = s.at();
            if let Some(t) = (0..targets.len())
                .filter(|&t| self.diplomacy.at_war(owner, targets[t].2))
                .filter(|&t| distance(p, targets[t].3) <= TOWER_RANGE * CELL)
                .min_by(|&a, &b| distance(p, targets[a].3).total_cmp(&distance(p, targets[b].3)))
            {
                hits[t] += VOLLEY_HITS;
                if !shooters[t].contains(&owner) {
                    shooters[t].push(owner)
                }
            }
        }
        // Remove from the back so earlier indices stay valid.
        for t in (0..targets.len()).rev() {
            if hits[t] == 0 {
                continue;
            }
            let (kind, k, region, at) = targets[t];
            let near = w
                .province_at(at)
                .and_then(|p| w.area_at(p, at))
                .map_or_else(|| "the coast".to_string(), |a| w.areas[a].name.clone());
            let mut parties = shooters[t].clone();
            parties.push(region);
            let (army, shot) = match kind {
                0 => {
                    let o = &mut self.orders[k];
                    (&mut o.army, &mut o.shot)
                }
                1 => {
                    let s = &mut self.works.sorties[k];
                    (&mut s.army, &mut s.shot)
                }
                _ => {
                    let s = &mut self.sieges[k];
                    (&mut s.army, &mut s.shot)
                }
            };
            let first = *shot == 0;
            let men = count(*army);
            let lost = hits[t].min(men);
            *army = resize(*army, men - lost);
            *shot += lost;
            let left = men - lost;
            if kind == 0 {
                self.orders[k].men = left;
            }
            let who = REGIONS[region];
            if left == 0 {
                match kind {
                    0 => {
                        self.orders.remove(k);
                    }
                    1 => {
                        self.works.sorties.remove(k);
                    }
                    _ => {
                        self.sieges.remove(k);
                    }
                }
                let msg = format!("Watchtowers wiped out a column of {who} near {near}");
                self.record_to("swords", msg, None, &parties);
            } else if first {
                let msg = format!(
                    "Watchtowers fire on {} troops of {who} near {near}",
                    number(men as i64)
                );
                self.record_to("swords", msg, None, &parties);
            }
        }
    }
    /// Structures completed, crews home, walls broken and assaults ended by now.
    pub(crate) fn works_events(&mut self, w: &World) {
        let now = self.now;
        let raised: Vec<Structure> = self
            .works
            .structures
            .iter()
            .filter(|s| s.ready == now)
            .cloned()
            .collect();
        for s in raised {
            let owner = self.provinces[s.province].owner;
            let msg = format!(
                "{} complete near {}",
                s.kind.name(),
                w.places[s.province].city()
            );
            self.whisper("hammer", msg, Some(s.province), &[owner]);
            if s.kind == Work::Wall {
                self.wall_raised(w)
            }
        }
        // Walls a column broke through on its road.
        let broken: Vec<(u32, usize)> = self
            .orders
            .iter()
            .flat_map(|o| {
                o.halts
                    .iter()
                    .filter(|h| h.until == now)
                    .map(move |h| (h.wall, o.region))
            })
            .chain(self.works.sorties.iter().flat_map(|s| {
                s.breaches
                    .iter()
                    .filter(|b| b.1 == now)
                    .map(move |b| (b.0, s.region))
            }))
            .collect();
        for (id, by) in broken {
            self.fall(w, id, by)
        }
        // Assaults that end now raze their target.
        let razed: Vec<(u32, usize)> = self
            .works
            .sorties
            .iter()
            .filter(|s| s.assault().is_some_and(|(_, end)| end == now))
            .map(|s| (s.target, s.region))
            .collect();
        for (id, by) in razed {
            self.fall(w, id, by)
        }
        // Crews and sorties back home.
        let mut k = 0;
        while k < self.works.crews.len() {
            if self.works.crews[k].end() <= now {
                let c = self.works.crews.remove(k);
                let camp = &mut self.camps[c.home];
                let back = c
                    .workers
                    .min(crate::camp::MAX_WORKERS.saturating_sub(camp.workers));
                camp.workers += back;
                let owner = self.provinces[c.home].owner;
                let msg = format!("{back} workers back in {}", w.places[c.home].city());
                self.whisper("hammer", msg, Some(c.home), &[owner]);
            } else {
                k += 1
            }
        }
        let mut k = 0;
        while k < self.works.sorties.len() {
            if self.works.sorties[k].end() <= now {
                let s = self.works.sorties.remove(k);
                self.retreat(s.region, s.from, s.army);
                let msg = format!(
                    "{} troops back from the assault",
                    number(count(s.army) as i64)
                );
                self.whisper("swords", msg, Some(s.from), &[s.region]);
            } else {
                k += 1
            }
        }
    }
    /// A structure falls to an army, if it still stands.
    fn fall(&mut self, w: &World, id: u32, by: usize) {
        let Some(s) = self.works.get(id).cloned() else {
            return;
        };
        let owner = self.provinces[s.province].owner;
        if !self.diplomacy.at_war(owner, by) {
            return;
        }
        self.remove_structure(w, id);
        let msg = format!(
            "{} razed a {} near {}",
            REGIONS[by],
            s.kind.name().to_lowercase(),
            w.places[s.province].city()
        );
        self.record_to("swords", msg, Some(s.province), &[owner, by]);
    }
    /// Next minute a structure is completed, a crew or sortie arrives, or a wall falls.
    pub fn works_next(&self) -> Option<i64> {
        let now = self.now;
        let w = &self.works;
        w.structures
            .iter()
            .map(|s| s.ready)
            .chain(w.crews.iter().map(Crew::end))
            .chain(w.sorties.iter().map(Sortie::end))
            .chain(w.sorties.iter().filter_map(|s| s.assault().map(|a| a.1)))
            .chain(
                w.sorties
                    .iter()
                    .flat_map(|s| s.breaches.iter().map(|b| b.1)),
            )
            .chain(
                self.orders
                    .iter()
                    .flat_map(|o| o.halts.iter().map(|h| h.until)),
            )
            .filter(|&t| t > now)
            .min()
            .map(|t| t - now)
    }
    /// The next volley while a watchtower faces an enemy force.
    pub(crate) fn next_volley(&self) -> Option<i64> {
        self.threat()
            .then(|| (self.now / VOLLEY + 1) * VOLLEY - self.now)
    }
    /// A province changes hands: its finished structures pass to the new owner, unfinished ones
    /// are abandoned.
    pub(crate) fn works_owner(&mut self, i: usize) {
        let now = self.now;
        for k in 0..self.works.crews.len() {
            let sites = self.works.crews[k].sites.clone();
            if sites.iter().any(|id| {
                self.works
                    .get(*id)
                    .is_some_and(|s| s.province == i && s.ready > now)
            }) || self.works.crews[k].home == i
            {
                self.turn_back(k)
            }
        }
        self.works
            .structures
            .retain(|s| s.province != i || s.ready <= now);
    }
    /// A watchtower beside the first road out of every seat, two squares from the town.
    pub fn seed_works(&mut self, w: &World) {
        for i in 0..w.places.len() {
            if self.works.structures.iter().any(|s| s.province == i) {
                continue;
            }
            let seat = w.places[i].seat;
            let depot = w.depot(i);
            let Some(road) = w.areas[depot]
                .roads
                .iter()
                .filter(|r| !r.ferry)
                .max_by_key(|r| r.km)
            else {
                continue;
            };
            let to = w.areas[road.to].center;
            let len = distance(seat, to).max(0.01);
            let (dx, dy) = ((to.0 - seat.0) / len, (to.1 - seat.1) / len);
            // A few kilometres out along the road, clear of the town, covering its approach.
            for (along, side) in [(4.5, 1.2), (3.5, -1.2), (2.5, 1.2), (2., -1.2), (1.5, 1.)] {
                let p = (
                    seat.0 + dx * along - dy * side,
                    seat.1 + dy * along + dx * side,
                );
                let cell = cell_at(p);
                if w.province_at(center(cell)) == Some(i)
                    && self.works.on(cell).is_none()
                    && distance(center(cell), seat) >= CELL
                {
                    let id = self.works.id();
                    self.works.structures.push(Structure {
                        id,
                        kind: Work::Tower,
                        cell,
                        province: i,
                        ready: self.now,
                    });
                    break;
                }
            }
        }
    }
    pub(crate) fn check_works(&self, w: &World) -> Result<(), String> {
        let n = self.provinces.len();
        let bad_path = |p: &[Waypoint]| p.is_empty() || p.windows(2).any(|q| q[1].at < q[0].at);
        let works = &self.works;
        if works.structures.iter().enumerate().any(|(i, s)| {
            s.province >= n
                || s.id > works.next
                || works.structures[..i]
                    .iter()
                    .any(|t| t.id == s.id || t.cell == s.cell)
        }) || works.crews.iter().any(|c| {
            c.home >= n
                || c.workers == 0
                || c.workers > MAX_CREW
                || bad_path(&c.path)
                || c.exit >= c.path.len()
        }) || works.sorties.iter().any(|s| {
            s.region >= 20
                || s.from >= n
                || count(s.army) == 0
                || bad_path(&s.path)
                || s.breaches.len() > MAX_LINE * 4
        }) || self.orders.iter().any(|o| {
            o.halts
                .iter()
                .any(|h| h.until < h.from || !(0. ..=1.).contains(&h.at))
                || o.end - o.start < o.halted()
        }) || self
            .camps
            .iter()
            .enumerate()
            .any(|(i, c)| c.workers + self.away(i) > crate::camp::MAX_WORKERS)
            || works
                .structures
                .iter()
                .any(|s| w.province_at(s.at()) != Some(s.province))
        {
            return Err("Invalid works on the map".into());
        }
        Ok(())
    }
}
