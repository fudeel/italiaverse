//! Local areas split every province into districts around its seat. Roads join neighbouring
//! areas and cross every shared border. Harbors and sea lanes follow in `sea`. Only basic
//! arithmetic is used, so the host and the WebAssembly client build identical networks.
use crate::geo::{FERRIES, Point, World, distance};

pub const DIRECTIONS: [&str; 8] = [
    "Est",
    "Nord-Est",
    "Nord",
    "Nord-Ovest",
    "Ovest",
    "Sud-Ovest",
    "Sud",
    "Sud-Est",
];
/// Map units between road crossings sampled along a shared border.
const CROSSING: f32 = 24.;

/// What a leg of a trip runs along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Road,
    /// Open water between two crossings.
    Lane,
    /// Between a harbor and the open water. Loading and unloading take their time.
    Boarding,
    /// Straight from one harbor to another.
    Crossing,
    /// A ferry from city to city, from before the harbors. Trips under way when a campaign was
    /// saved still follow it. New ones do not.
    Retired,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
    pub to: usize,
    pub km: u32,
    pub ferry: bool,
    pub way: Way,
}
impl Road {
    pub fn minutes(self) -> i64 {
        let km = self.km as i64;
        match self.way {
            Way::Road => 4 + km,
            Way::Lane => 2 * km,
            Way::Boarding => 22 + 2 * km,
            Way::Crossing | Way::Retired => 45 + 2 * km,
        }
    }
}
/// Where an area lies. Only land can be held, built on or crossed on foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Land,
    /// The waterfront of a city close to the sea.
    Harbor,
    /// A crossing of sea lanes. It belongs to nobody; its province is only the nearest one.
    Sea,
}
pub struct Area {
    pub name: String,
    pub ground: Ground,
    pub province: usize,
    pub center: Point,
    /// Voronoi cell around the center. The map clips it to the province outline.
    pub cell: Vec<Point>,
    pub roads: Vec<Road>,
}

impl Area {
    /// Radius of a circle as large as the area.
    pub fn radius(&self) -> f32 {
        (shoelace(&self.cell).abs() / std::f32::consts::PI).sqrt()
    }
}

pub(crate) fn shoelace(r: &[Point]) -> f32 {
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
/// Keep the half of the polygon closer to `a` than to `b`.
pub(crate) fn clip(poly: &[Point], a: Point, b: Point) -> Vec<Point> {
    let (nx, ny) = (b.0 - a.0, b.1 - a.1);
    let c = (nx * (a.0 + b.0) + ny * (a.1 + b.1)) * 0.5;
    let side = |p: Point| nx * p.0 + ny * p.1 - c;
    let mut out = vec![];
    for k in 0..poly.len() {
        let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
        let (sp, sq) = (side(p), side(q));
        if sp <= 0. {
            out.push(p)
        }
        if (sp <= 0.) != (sq <= 0.) {
            let t = sp / (sp - sq);
            out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))
        }
    }
    out
}
/// Compass sector of a vector, counter-clockwise from east, without trigonometry.
fn sector(dx: f32, dy: f32) -> usize {
    let (x, y) = (dx, -dy);
    const TAN: f32 = 0.414_213_57;
    if y.abs() <= x.abs() * TAN {
        if x >= 0. { 0 } else { 4 }
    } else if x.abs() <= y.abs() * TAN {
        if y > 0. { 2 } else { 6 }
    } else {
        match (x > 0., y > 0.) {
            (true, true) => 1,
            (false, true) => 3,
            (false, false) => 5,
            (true, false) => 7,
        }
    }
}
pub(crate) fn nearest(seeds: &[Point], p: Point) -> usize {
    (0..seeds.len())
        .min_by(|&a, &b| distance(seeds[a], p).total_cmp(&distance(seeds[b], p)))
        .unwrap()
}
/// Seeds start at the seat, spread by farthest point and settle with a few Lloyd steps.
fn seeds(seat: Point, grid: &[Point], n: usize) -> Vec<Point> {
    let mut seeds = vec![seat];
    while seeds.len() < n {
        let far = |p: &Point| distance(seeds[nearest(&seeds, *p)], *p);
        let next = grid
            .iter()
            .copied()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap();
        seeds.push(next)
    }
    for _ in 0..8 {
        let mut clusters = vec![vec![]; n];
        for &p in grid {
            clusters[nearest(&seeds, p)].push(p)
        }
        for k in 1..n {
            let points = &clusters[k];
            if points.is_empty() {
                continue;
            }
            let count = points.len() as f32;
            let mean = (
                points.iter().map(|p| p.0).sum::<f32>() / count,
                points.iter().map(|p| p.1).sum::<f32>() / count,
            );
            // Snap to the cluster so every center stays on land inside the province.
            seeds[k] = points[nearest(points, mean)];
        }
    }
    seeds
}
impl World {
    /// The seat area holds the town hall, warehouse and garrison of a province.
    /// Level ground kept around a seat, so neighbouring towns never touch.
    pub fn town_radius(&self, i: usize) -> f32 {
        let seat = self.places[i].seat;
        let gap = self
            .places
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, p)| distance(p.seat, seat))
            .fold(f32::MAX, f32::min);
        (gap * 0.48).clamp(5., 9.)
    }
    pub fn depot(&self, i: usize) -> usize {
        self.places[i].areas[0]
    }
    pub fn road(&self, a: usize, b: usize) -> Option<Road> {
        self.areas[a].roads.iter().copied().find(|r| r.to == b)
    }
    pub fn ferry(&self, a: usize, b: usize) -> bool {
        self.road(a, b).is_some_and(|r| r.ferry)
    }
    pub(crate) fn join(&mut self, a: usize, b: usize, way: Way) {
        if a == b || self.road(a, b).is_some() {
            return;
        }
        let km = (distance(self.areas[a].center, self.areas[b].center) * 1.12)
            .round()
            .max(1.) as u32;
        let ferry = way != Way::Road;
        for (a, to) in [(a, b), (b, a)] {
            self.areas[a].roads.push(Road { to, km, ferry, way })
        }
    }
    pub(crate) fn subdivide(&mut self) {
        for i in 0..self.places.len() {
            let rings: Vec<Vec<Point>> =
                self.places[i].rings.iter().map(|r| self.ring(r)).collect();
            // Islands keep the district of the nearest mainland center.
            let main = rings
                .iter()
                .max_by(|a, b| shoelace(a).abs().total_cmp(&shoelace(b).abs()))
                .unwrap();
            let size = shoelace(main).abs();
            let seat = self.places[i].seat;
            let (mut l, mut t, mut r, mut b) = (seat.0, seat.1, seat.0, seat.1);
            for &(x, y) in main {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
            }
            let step = (size / 140.).sqrt().max(1.);
            let inside = |p: Point| {
                contains(main, p) && rings.iter().filter(|r| contains(r, p)).count() % 2 == 1
            };
            let mut grid = vec![];
            let mut y = t + step * 0.5;
            while y < b {
                let mut x = l + step * 0.5;
                while x < r {
                    if inside((x, y)) {
                        grid.push((x, y))
                    }
                    x += step;
                }
                y += step;
            }
            let n = ((size / 650.).round() as usize)
                .clamp(3, 6)
                .min(grid.len() + 1);
            let seeds = seeds(seat, &grid, n);
            let frame = [
                (l - 40., t - 40.),
                (r + 40., t - 40.),
                (r + 40., b + 40.),
                (l - 40., b + 40.),
            ];
            let base = self.areas.len();
            let city = self.places[i].city().to_owned();
            let mut taken = [false; 8];
            for (k, &center) in seeds.iter().enumerate() {
                let mut cell = frame.to_vec();
                for (j, &other) in seeds.iter().enumerate() {
                    if j != k {
                        cell = clip(&cell, center, other)
                    }
                }
                let name = if k == 0 {
                    format!("{city} Centro")
                } else {
                    let s = sector(center.0 - seat.0, center.1 - seat.1);
                    let free = [0, 1, 7, 2, 6, 3, 5, 4]
                        .into_iter()
                        .map(|d| (s + d) % 8)
                        .find(|&d| !taken[d])
                        .unwrap();
                    taken[free] = true;
                    format!("{city} {}", DIRECTIONS[free])
                };
                self.areas.push(Area {
                    name,
                    ground: Ground::Land,
                    province: i,
                    center,
                    cell,
                    roads: vec![],
                });
            }
            self.places[i].areas = (base..base + seeds.len()).collect();
            // Neighbouring cells share an edge on their bisector. Skip pairs that only meet
            // across a bay, then join any remaining components by their shortest link.
            let mut group: Vec<usize> = (0..seeds.len()).collect();
            for k in 0..seeds.len() {
                for j in k + 1..seeds.len() {
                    let (a, c) = (seeds[k], seeds[j]);
                    let shared = self.areas[base + k]
                        .cell
                        .iter()
                        .filter(|v| (distance(**v, a) - distance(**v, c)).abs() < 0.02)
                        .count();
                    let mid = ((a.0 + c.0) * 0.5, (a.1 + c.1) * 0.5);
                    if shared >= 2 && contains(main, mid) {
                        self.join(base + k, base + j, Way::Road);
                        let (from, to) = (group[j], group[k]);
                        group
                            .iter_mut()
                            .filter(|g| **g == from)
                            .for_each(|g| *g = to);
                    }
                }
            }
            loop {
                let link = (0..seeds.len())
                    .flat_map(|k| (0..seeds.len()).map(move |j| (k, j)))
                    .filter(|&(k, j)| group[k] != group[j])
                    .min_by(|&(a, b), &(c, d)| {
                        distance(seeds[a], seeds[b]).total_cmp(&distance(seeds[c], seeds[d]))
                    });
                let Some((k, j)) = link else { break };
                self.join(base + k, base + j, Way::Road);
                let (from, to) = (group[j], group[k]);
                group
                    .iter_mut()
                    .filter(|g| **g == from)
                    .for_each(|g| *g = to);
            }
        }
        // Border crossings link the districts that meet along every shared arc.
        for a in 0..self.arcs.len() {
            let [p, q] = self.arcs[a].sides[..] else {
                continue;
            };
            let points = &self.arcs[a].points;
            let length: f32 = points.windows(2).map(|s| distance(s[0], s[1])).sum();
            let samples = (length / CROSSING).ceil().max(1.) as usize;
            let mut crossings = vec![];
            for s in 0..samples {
                let mut goal = (s as f32 + 0.5) * length / samples as f32;
                let mut spot = points[0];
                for leg in points.windows(2) {
                    let d = distance(leg[0], leg[1]);
                    if goal <= d && d > 0. {
                        let t = goal / d;
                        spot = (
                            leg[0].0 + (leg[1].0 - leg[0].0) * t,
                            leg[0].1 + (leg[1].1 - leg[0].1) * t,
                        );
                        break;
                    }
                    goal -= d;
                    spot = leg[1];
                }
                let side = |i: usize| {
                    let ids = &self.places[i].areas;
                    let centers: Vec<Point> = ids.iter().map(|&k| self.areas[k].center).collect();
                    ids[nearest(&centers, spot)]
                };
                crossings.push((side(p), side(q)))
            }
            for (u, v) in crossings {
                self.join(u, v, Way::Road)
            }
        }
        for (a, b) in FERRIES {
            let (a, b) = (self.depot(self.id(a)), self.depot(self.id(b)));
            self.join(a, b, Way::Retired)
        }
    }
}

#[test]
fn every_province_splits_into_connected_areas_with_border_roads() {
    let w = crate::geo::fixture();
    assert!(w.areas.len() > 3 * w.places.len());
    for (i, p) in w.places.iter().enumerate() {
        assert!((3..=6).contains(&p.areas.len()), "{}", p.name);
        assert_eq!(w.areas[w.depot(i)].center, p.seat);
        let mut names: Vec<_> = p.areas.iter().map(|&a| &w.areas[a].name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), p.areas.len());
        // Every district is reachable from the seat without leaving the province.
        let mut seen = vec![w.depot(i)];
        let mut q = vec![w.depot(i)];
        while let Some(a) = q.pop() {
            for r in &w.areas[a].roads {
                if w.land(r.to) && w.areas[r.to].province == i && !seen.contains(&r.to) {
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
    }
    let (rc, me) = (w.depot(w.id("RC")), w.depot(w.id("ME")));
    assert!(w.ferry(rc, me) && w.ferry(me, rc));
    assert!(!w.ferry(w.depot(w.id("RM")), w.depot(w.id("RI"))));
}
