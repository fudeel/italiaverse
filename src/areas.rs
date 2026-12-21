//! Local areas are the comuni (municipalities) of every province, with their ISTAT borders.
//! Roads join comuni that share a border, inside a province and across it. Ferries reach the
//! islands of a province from its mainland and follow the six sea links between provinces.
//! Only basic arithmetic is used, so the host and the WebAssembly client build identical
//! networks.
use crate::geo::{FERRIES, Point, World, distance};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
    pub to: usize,
    pub km: u32,
    pub ferry: bool,
}
impl Road {
    pub fn minutes(self) -> i64 {
        if self.ferry {
            45 + 2 * self.km as i64
        } else {
            1 + self.km as i64
        }
    }
}
pub struct Area {
    pub name: String,
    pub province: usize,
    /// Label point inside the comune. The seat comune uses the seat of its province.
    pub center: Point,
    /// Outline of the comune as signed arc indices, like the rings of a province.
    pub rings: Vec<Vec<i32>>,
    pub roads: Vec<Road>,
}

pub fn shoelace(r: &[Point]) -> f32 {
    let mut sum = 0.;
    for (k, &(x, y)) in r.iter().enumerate() {
        let (u, v) = r[(k + 1) % r.len()];
        sum += x * v - u * y;
    }
    sum * 0.5
}
pub fn contains(r: &[Point], (x, y): Point) -> bool {
    let mut inside = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let ((a, b), (c, d)) = (r[i], r[j]);
        if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
            inside = !inside
        }
        j = i;
    }
    inside
}
impl World {
    /// The seat comune holds the town hall, warehouse and garrison of a province.
    pub fn depot(&self, i: usize) -> usize {
        self.places[i].areas[0]
    }
    pub fn road(&self, a: usize, b: usize) -> Option<Road> {
        self.areas[a].roads.iter().copied().find(|r| r.to == b)
    }
    pub fn ferry(&self, a: usize, b: usize) -> bool {
        self.road(a, b).is_some_and(|r| r.ferry)
    }
    /// Border of a comune as closed rings of map points.
    pub fn outline(&self, a: usize) -> Vec<Vec<Point>> {
        self.areas[a].rings.iter().map(|r| self.ring(r)).collect()
    }
    /// Surface of a comune in square map units.
    pub fn surface(&self, a: usize) -> f32 {
        self.outline(a).iter().map(|r| shoelace(r).abs()).sum()
    }
    /// The comune of a province that contains a point.
    pub fn area_at(&self, province: usize, p: Point) -> Option<usize> {
        self.places[province]
            .areas
            .iter()
            .copied()
            .find(|&a| self.outline(a).iter().filter(|r| contains(r, p)).count() % 2 == 1)
    }
    fn join(&mut self, a: usize, b: usize, ferry: bool) {
        if a == b || self.road(a, b).is_some() {
            return;
        }
        let km = (distance(self.areas[a].center, self.areas[b].center) * 1.12)
            .round()
            .max(1.) as u32;
        self.areas[a].roads.push(Road { to: b, km, ferry });
        self.areas[b].roads.push(Road { to: a, km, ferry });
    }
    pub(crate) fn connect(&mut self) {
        for k in 0..self.arcs.len() {
            if let [a, b] = self.arcs[k].areas[..] {
                self.join(a, b, false)
            }
        }
        // Every province forms one network. Islands and exclaves join the part that holds the
        // seat by their shortest link: a ferry from an island, a road from an exclave.
        for i in 0..self.places.len() {
            let ids = self.places[i].areas.clone();
            let mut group = vec![usize::MAX; ids.len()];
            for start in 0..ids.len() {
                if group[start] != usize::MAX {
                    continue;
                }
                group[start] = start;
                let mut queue = vec![start];
                while let Some(k) = queue.pop() {
                    for r in &self.areas[ids[k]].roads {
                        if let Some(j) = ids.iter().position(|&a| a == r.to)
                            && group[j] == usize::MAX
                        {
                            group[j] = start;
                            queue.push(j)
                        }
                    }
                }
            }
            loop {
                let link = (0..ids.len())
                    .filter(|&k| group[k] == group[0])
                    .flat_map(|k| (0..ids.len()).map(move |j| (k, j)))
                    .filter(|&(_, j)| group[j] != group[0])
                    .min_by(|&(a, b), &(c, d)| {
                        let (a, b, c, d) = (ids[a], ids[b], ids[c], ids[d]);
                        distance(self.areas[a].center, self.areas[b].center)
                            .total_cmp(&distance(self.areas[c].center, self.areas[d].center))
                    });
                let Some((k, j)) = link else { break };
                let part = group[j];
                let members: Vec<usize> = (0..ids.len()).filter(|&m| group[m] == part).collect();
                let island = !members.iter().any(|&m| {
                    self.areas[ids[m]]
                        .roads
                        .iter()
                        .any(|r| self.areas[r.to].province != i)
                });
                self.join(ids[k], ids[j], island);
                for m in members {
                    group[m] = group[0]
                }
            }
        }
        for (a, b) in FERRIES {
            let (a, b) = (self.depot(self.id(a)), self.depot(self.id(b)));
            self.join(a, b, true)
        }
    }
    /// Roads drawn at every zoom: the fastest links between the seats of neighbouring
    /// provinces. The other roads between comuni appear when the map is close.
    pub fn trunks(&self) -> Vec<(usize, usize)> {
        let mut out = std::collections::BTreeSet::new();
        for (i, p) in self.places.iter().enumerate() {
            for &n in p.neighbors.iter().filter(|&&n| n > i) {
                let open: Vec<bool> = self
                    .areas
                    .iter()
                    .map(|a| a.province == i || a.province == n)
                    .collect();
                let (trip, closed) = self.path(self.depot(i), self.depot(n), &open);
                if !closed.is_empty() {
                    continue;
                }
                for leg in trip.stops.windows(2) {
                    out.insert((leg[0].min(leg[1]), leg[0].max(leg[1])));
                }
            }
        }
        out.into_iter().collect()
    }
}

/// Version 8 split each province into three to six generated districts. Their centers, in
/// saved index order, map old routes, sieges and passage rights onto comuni.
struct Districts(Vec<(usize, Point)>);
impl Districts {
    fn new(w: &World) -> Self {
        Self(
            include_str!("../data/districts-v8.csv")
                .lines()
                .map(|l| {
                    let v: Vec<&str> = l.split(',').collect();
                    (w.id(v[0]), (v[1].parse().unwrap(), v[2].parse().unwrap()))
                })
                .collect(),
        )
    }
    /// The comune at the center of an old district.
    fn comune(&self, w: &World, k: usize, province: usize) -> usize {
        let Some(&(p, c)) = self.0.get(k).filter(|d| d.0 == province) else {
            return w.depot(province);
        };
        w.area_at(p, c).unwrap_or_else(|| {
            let ids = &w.places[p].areas;
            *ids.iter()
                .min_by(|&&a, &&b| {
                    distance(w.areas[a].center, c).total_cmp(&distance(w.areas[b].center, c))
                })
                .unwrap()
        })
    }
    /// Every comune whose label lies in an old district.
    fn cell(&self, w: &World, k: usize) -> Vec<usize> {
        let Some(&(p, _)) = self.0.get(k) else {
            return vec![];
        };
        let near = |c: Point| {
            (0..self.0.len())
                .filter(|&j| self.0[j].0 == p)
                .min_by(|&a, &b| distance(self.0[a].1, c).total_cmp(&distance(self.0[b].1, c)))
        };
        w.places[p]
            .areas
            .iter()
            .copied()
            .filter(|&a| near(w.areas[a].center) == Some(k))
            .collect()
    }
}
impl crate::game::Game {
    /// Move a version 8 campaign from generated districts onto comuni. Marches and cargo keep
    /// their timing on the new roads, sieges keep their share of the road already occupied, and
    /// passage covers every comune of the district it was granted for.
    pub(crate) fn adopt_comuni(&mut self, w: &World) {
        let old = Districts::new(w);
        for o in &mut self.orders {
            if o.trip.is_none() || o.from.max(o.to) >= w.places.len() {
                continue;
            }
            o.trip = Some(if o.kind == crate::game::Mission::Attack {
                let last = o.trip.as_ref().and_then(|t| t.stops.last().copied());
                let entry = old.comune(w, last.unwrap_or(usize::MAX), o.to);
                w.border(&w.path(w.depot(o.from), entry, &[]).0, o.to)
            } else {
                w.itinerary(o.from, o.to)
            })
        }
        for s in &mut self.trade.shipments {
            let (a, b) = s.deal.endpoints();
            if a != b && a.max(b) < w.places.len() {
                s.trip = w.itinerary(a, b)
            }
        }
        for s in &mut self.sieges {
            if s.province >= w.places.len() || s.path.is_empty() {
                continue;
            }
            let path = w.invasion(old.comune(w, s.path[0], s.province));
            s.taken = if s.taken == 0 {
                0
            } else {
                (s.taken * path.len() / s.path.len()).clamp(1, path.len() - 1)
            }
            .min(path.len() - 1);
            s.path = path;
        }
        let mut granted: Vec<crate::passage::Passage> = vec![];
        for p in std::mem::take(&mut self.diplomacy.passage) {
            for area in old.cell(w, p.area) {
                if !granted.iter().any(|q| q.area == area && q.guest == p.guest) {
                    granted.push(crate::passage::Passage { area, ..p })
                }
            }
        }
        self.diplomacy.passage = granted;
        for p in &mut self.diplomacy.proposals {
            let mut areas: Vec<usize> = vec![];
            for &k in &p.offer.passage {
                for a in old.cell(w, k) {
                    if !areas.contains(&a) {
                        areas.push(a)
                    }
                }
            }
            areas.truncate(crate::passage::MAX_PASSAGE);
            p.offer.passage = areas;
        }
    }
}

#[test]
fn every_province_splits_into_connected_comuni_with_border_roads() {
    let w = crate::geo::fixture();
    assert_eq!(w.areas.len(), 7896);
    for (i, p) in w.places.iter().enumerate() {
        assert!(!p.areas.is_empty(), "{}", p.name);
        assert_eq!(w.areas[w.depot(i)].center, p.seat);
        let mut names: Vec<_> = p.areas.iter().map(|&a| &w.areas[a].name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), p.areas.len(), "{}", p.name);
        // Every comune is reachable from the seat without leaving the province.
        let mut seen = vec![w.depot(i)];
        let mut q = vec![w.depot(i)];
        while let Some(a) = q.pop() {
            for r in &w.areas[a].roads {
                if w.areas[r.to].province == i && !seen.contains(&r.to) {
                    seen.push(r.to);
                    q.push(r.to)
                }
            }
        }
        assert_eq!(seen.len(), p.areas.len(), "{}", p.name);
        for &n in &p.neighbors {
            assert!(
                p.areas
                    .iter()
                    .any(|&a| w.areas[a].roads.iter().any(|r| w.areas[r.to].province == n)),
                "{} to {}",
                p.name,
                w.places[n].name
            );
        }
        // Label points lie inside their comune, except where a seat sits on the coast.
        // Generalized borders leave Miagliano without a surface.
        for &a in p.areas[1..].iter().filter(|&&a| w.surface(a) > 0.) {
            assert_eq!(
                w.area_at(i, w.areas[a].center),
                Some(a),
                "{}",
                w.areas[a].name
            );
        }
    }
    let (rc, me) = (w.depot(w.id("RC")), w.depot(w.id("ME")));
    assert!(w.ferry(rc, me) && w.ferry(me, rc));
    assert!(!w.ferry(w.depot(w.id("RM")), w.depot(w.id("RI"))));
    let named = |s: &str| w.areas.iter().position(|a| a.name == s).unwrap();
    // Capri and Anacapri share the island and reach the mainland by ferry.
    let island = [named("Capri"), named("Anacapri")];
    assert!(w.road(island[0], island[1]).is_some_and(|r| !r.ferry));
    let links = island
        .iter()
        .flat_map(|&a| &w.areas[a].roads)
        .filter(|r| !island.contains(&r.to));
    assert!(links.clone().count() > 0 && links.clone().all(|r| r.ferry));
    assert!(
        w.road(named("Fiumicino"), named("Roma"))
            .is_some_and(|r| !r.ferry)
    );
    // Trunk roads join every pair of neighbouring seats over land.
    let trunks = w.trunks();
    assert!(trunks.len() > 300 && trunks.len() < w.areas.len());
}
