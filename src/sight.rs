//! Line of sight. A government sees its own land in full. Beyond its borders its troops and
//! buildings see the road intersections around them, one ahead unless they are lookouts or
//! research improves them. Fog, storms and snow take one off for troops. The people of a province that thinks highly of the government help
//! too: they show its buildings, and from a little further its troops. The host leaves out of a
//! player's world whatever that player cannot see, and the client darkens the same places.
use crate::{
    areas::Way,
    camp::{Army, Kind, PLOTS, count},
    catalog::TREE,
    espionage::Focus,
    game::{Game, Order},
    geo::{Point, World, distance},
    network::Site,
    weather::Weather,
};

/// Road intersections ahead that troops and buildings see.
pub const STANDARD: usize = 1;
/// Radar posts see farther.
pub const LOOKOUT: usize = 2;
/// Above this reputation the people of a province show its buildings.
pub const SHOWS_BUILDINGS: u32 = 90;
/// From this reputation on they also show its troops.
pub const SHOWS_TROOPS: u32 = 95;

/// How much of a place a government sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    /// Nothing but the land and who holds it.
    #[default]
    Dark,
    /// Also its roads, towns and buildings.
    Buildings,
    /// Also the troops in it and those passing through.
    Troops,
}
/// Whatever looks out over the land around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eye {
    Troops(Army),
    /// A town hall, or anything built beside a road.
    Building(Option<Site>),
}
/// What one government sees of every local area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight(Vec<View>);
impl Sight {
    pub fn view(&self, area: usize) -> View {
        self.0.get(area).copied().unwrap_or_default()
    }
    /// The land is lit, with its roads, towns and buildings.
    pub fn lit(&self, area: usize) -> bool {
        self.view(area) != View::Dark
    }
    pub fn troops(&self, area: usize) -> bool {
        self.view(area) == View::Troops
    }
    fn show(&mut self, area: usize, view: View) {
        self.0[area] = self.0[area].max(view)
    }
}
impl World {
    /// The local area nearest to a point, for whoever travels off the roads.
    fn nearest_area(&self, p: Point) -> usize {
        (0..self.areas.len())
            .filter(|&a| self.land(a))
            .min_by(|&a, &b| {
                distance(self.areas[a].center, p).total_cmp(&distance(self.areas[b].center, p))
            })
            .unwrap()
    }
    fn between(&self, from: usize, to: usize, t: f32) -> usize {
        let ((x, y), (u, v)) = (self.places[from].seat, self.places[to].seat);
        self.nearest_area((x + (u - x) * t, y + (v - y) * t))
    }
}
impl Game {
    /// Road intersections ahead that one source sees under the sky above it. Everything that
    /// lengthens or shortens sight belongs here.
    pub fn sight_range(&self, r: usize, eye: Eye, sky: Weather) -> usize {
        let known = |field: fn(&crate::catalog::Technology) -> usize| -> usize {
            let d = &self.network.regions[r];
            TREE.iter()
                .filter(|t| d.completed.contains(&t.id))
                .map(field)
                .sum()
        };
        match eye {
            Eye::Troops(army) => sky.view(army) + known(|t| t.troop_sight),
            Eye::Building(Some(Site::Plot(_, b))) if b.kind == Kind::Tower => {
                LOOKOUT + known(|t| t.tower_sight)
            }
            Eye::Building(_) => STANDARD,
        }
    }
    /// What a government knows about a province wherever its own troops are.
    pub fn insight(&self, i: usize, r: usize) -> View {
        let standing = self.reputation(i, r);
        if standing >= SHOWS_TROOPS
            || self.partners(r, self.provinces[i].owner)
            || self.watches(r, i, Focus::Troops)
        {
            View::Troops
        } else if standing > SHOWS_BUILDINGS || self.watches(r, i, Focus::Region) {
            View::Buildings
        } else {
            View::Dark
        }
    }
    /// The area a column or envoys are nearest to.
    pub fn whereabouts(&self, w: &World, o: &Order) -> usize {
        match o.leg(self.now) {
            Some((stops, f)) => stops[usize::from(f >= 0.5)],
            None => w.between(o.from, o.to, o.progress(self.now)),
        }
    }
    /// Everything of a government that looks around, and where it stands.
    fn eyes(&self, w: &World, r: usize) -> Vec<(usize, Eye)> {
        let mut eyes = vec![];
        for (i, p) in w.places.iter().enumerate() {
            if self.provinces[i].owner != r {
                continue;
            }
            let c = &self.camps[i];
            let hall = w.depot(i);
            eyes.push((hall, Eye::Building(None)));
            eyes.push((hall, Eye::Troops(c.army)));
            for slot in 0..PLOTS {
                if let (Some(b), None) = (c.plots[slot], c.sites[slot]) {
                    eyes.push((hall, Eye::Building(Some(Site::Plot(slot, b)))))
                }
            }
            if let Some(h) = p.harbor.filter(|_| self.has_port(i)) {
                eyes.push((h, Eye::Building(None)))
            }
            for &a in &p.areas {
                for site in self.sites_at(w, a) {
                    eyes.push((a, Eye::Building(Some(site))))
                }
            }
        }
        for (&a, n) in &self.network.nodes {
            if n.occupier.unwrap_or(self.provinces[n.province].owner) == r {
                eyes.push((a, Eye::Troops(n.army)))
            }
        }
        for g in self.network.guests.iter().filter(|g| g.region == r) {
            eyes.push((g.area(w), Eye::Troops(g.army)))
        }
        for o in self.orders.iter().filter(|o| o.region == r) {
            if o.kind.armed() {
                eyes.push((self.whereabouts(w, o), Eye::Troops(o.army)))
            }
        }
        for s in self.sieges.iter().filter(|s| s.region == r) {
            eyes.push((s.area(), Eye::Troops(s.army)))
        }
        for x in self.harbors.raids.iter().filter(|x| x.region == r) {
            eyes.push((x.area(self.now), Eye::Building(None)))
        }
        eyes.retain(|(_, e)| !matches!(e, Eye::Troops(army) if count(*army) == 0));
        eyes
    }
    /// What a government sees now.
    pub fn sight(&self, w: &World, r: usize) -> Sight {
        let mut s = Sight(vec![View::Dark; w.areas.len()]);
        for (i, p) in w.places.iter().enumerate() {
            let view = if self.provinces[i].owner == r {
                View::Troops
            } else {
                self.insight(i, r)
            };
            for &a in p.areas.iter().chain(&p.harbor) {
                s.show(a, view)
            }
        }
        for (a, eye) in self.eyes(w, r) {
            // Follow the roads outwards, one intersection at a time.
            let mut seen = vec![a];
            let mut edge = 0..1;
            for _ in 0..self.sight_range(r, eye, self.weather_on(w, a, self.now)) {
                for k in edge.clone() {
                    // A harbor looks out to the nearest crossings, never to the far shore.
                    for road in w.areas[seen[k]]
                        .roads
                        .iter()
                        .filter(|r| r.way != Way::Retired)
                    {
                        if !seen.contains(&road.to) {
                            seen.push(road.to)
                        }
                    }
                }
                edge = edge.end..seen.len();
            }
            for a in seen {
                s.show(a, View::Troops)
            }
        }
        // Whoever sees a city also sees the harbor on its shore.
        for (i, p) in w.places.iter().enumerate() {
            if let Some(h) = p.harbor {
                s.show(h, s.view(w.depot(i)))
            }
        }
        s
    }
    /// The world on a player's map: `view` without the foreign troops, buildings and crews that
    /// are out of sight, and with the troops at every intersection in sight.
    pub fn look(&self, w: &World, r: usize) -> Game {
        let sight = self.sight(w, r);
        let mut g = self.view(r);
        g.orders
            .retain(|o| o.region == r || sight.troops(self.whereabouts(w, o)));
        g.sieges
            .retain(|s| s.region == r || s.defender == r || sight.troops(s.area()));
        g.parties.retain(|p| {
            let t = (self.now - p.start) as f32 / (p.end - p.start).max(1) as f32;
            p.region == r || sight.troops(w.between(p.from, p.to, t))
        });
        // The history tells of fighting and troop movements only where the player can see them.
        g.log.retain(|e| {
            e.icon != "swords" || e.notifies(r) || e.place.is_none_or(|i| sight.troops(w.depot(i)))
        });
        g.harbors.clone_from(&self.harbors);
        g.hide_harbors(r, |i| w.places[i].harbor.is_some_and(|h| sight.troops(h)));
        g.harbors
            .raids
            .retain(|x| x.region == r || sight.troops(x.area(self.now)));
        g.unseen = vec![0; 20];
        g.books = self.copy_books(w, r);
        for (i, p) in g.provinces.iter_mut().enumerate() {
            if p.owner == r {
                continue;
            }
            let c = &mut g.camps[i];
            let hall = w.depot(i);
            // A town in sight shows what defends it, so the forecast of an attack stays right.
            for slot in 0..PLOTS {
                let hidden = c.sites[slot].is_some_and(|a| !sight.lit(a));
                if hidden {
                    c.sites[slot] = None
                }
                if !sight.lit(hall) && (hidden || c.sites[slot].is_none()) {
                    c.plots[slot] = None
                }
            }
            for k in 0..p.civic.sites.len() {
                if p.civic.sites[k].is_some_and(|a| !sight.lit(a)) {
                    p.civic.sites[k] = None
                }
            }
            let plots = c.plots;
            c.queue
                .retain(|j| sight.lit(hall) && j.task.site().is_none_or(|s| plots[s].is_some()));
            if sight.troops(hall) {
                c.army = self.camps[i].army;
                c.masked_defense = None;
                c.masked_vehicles = None;
            } else {
                g.unseen[p.owner] += p.troops;
                p.troops = 0;
                c.army = Army::default();
                c.masked_defense = Some(0);
                c.masked_vehicles = None;
                c.post = None;
            }
        }
        g.network.nodes.retain(|a, n| {
            let mine = n.occupier == Some(r) || self.provinces[n.province].owner == r;
            n.army = if mine || sight.troops(*a) {
                self.network.nodes[a].army
            } else {
                Army::default()
            };
            mine || sight.lit(*a)
        });
        g.network.guests.clone_from(&self.network.guests);
        g.network
            .guests
            .retain(|v| v.region == r || sight.troops(v.area(w)));
        g
    }
    /// Garrison troops of a region, with those a player's map leaves out.
    pub fn garrisons(&self, r: usize) -> i64 {
        let seen: i64 = self
            .provinces
            .iter()
            .filter(|p| p.owner == r)
            .map(|p| p.troops as i64)
            .sum();
        seen + self.unseen.get(r).map_or(0, |&n| n as i64)
    }
}
