//! Municipalities from the ISTAT TopoJSON of the same edition as the provinces. Every comune
//! joins the local area of its province that covers most of it, so each area is a group of
//! whole comuni and its outline follows their borders. Area centers and roads stay exactly as
//! `areas.rs` builds them, so routes, sieges and saves do not change.
use crate::areas::{clip, contains, shoelace};
use crate::geo::{Collection, Point, Topology, World, decode, distance, index, rings, trace};
use serde::Deserialize;
use std::collections::BTreeMap;

pub struct Comune {
    pub name: String,
    /// ISTAT code of the comune.
    pub code: String,
    pub province: usize,
    /// The local area this comune belongs to.
    pub area: usize,
    /// Arc references into `World::comune_arcs`, holes and islands included.
    pub rings: Vec<Vec<i32>>,
    /// A point inside the comune where its name goes.
    pub label: Point,
    /// Surface in square map units.
    pub size: f32,
}
#[derive(Deserialize)]
struct Objects {
    comuni: Collection<Props>,
}
#[derive(Deserialize)]
struct Props {
    name: String,
    prov_acr: String,
    com_istat_code: String,
}

/// The middle of the widest stretch inside the shape along a few horizontal lines, preferring
/// lines near the middle.
fn inside(shape: &[Vec<Point>]) -> Point {
    let main = shape
        .iter()
        .max_by(|a, b| shoelace(a).abs().total_cmp(&shoelace(b).abs()))
        .unwrap();
    let (mut t, mut b) = (f32::MAX, f32::MIN);
    for &(_, y) in main {
        (t, b) = (t.min(y), b.max(y))
    }
    let mut best = (0., main[0]);
    for f in [0.5, 0.35, 0.65, 0.2, 0.8] {
        let y = t + (b - t) * f;
        let mut xs = vec![];
        for r in shape {
            for k in 0..r.len() {
                let ((a, c), (u, v)) = (r[k], r[(k + 1) % r.len()]);
                if (c > y) != (v > y) {
                    xs.push(a + (u - a) * (y - c) / (v - c))
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            let score = (pair[1] - pair[0]) * (1. - (f - 0.5f32).abs());
            if score > best.0 {
                best = (score, ((pair[0] + pair[1]) * 0.5, y))
            }
        }
    }
    best.1
}
fn covers(shape: &[Vec<Point>], p: Point) -> bool {
    shape.iter().filter(|r| contains(r, p)).count() % 2 == 1
}
impl World {
    pub fn comune_shape(&self, j: usize) -> Vec<Vec<Point>> {
        self.comuni[j]
            .rings
            .iter()
            .map(|r| trace(&self.comune_arcs, r))
            .collect()
    }
    /// How much of a shape lies in the Voronoi cell of local area `a`, cut by the same
    /// half-planes that built the cell.
    fn overlap(&self, a: usize, shape: &[Vec<Point>]) -> f32 {
        let area = &self.areas[a];
        let mut sum = 0.;
        for r in shape {
            let mut part = r.clone();
            for &b in &self.places[area.province].areas {
                if b != a && part.len() > 2 {
                    part = clip(&part, area.center, self.areas[b].center)
                }
            }
            if part.len() > 2 {
                sum += shoelace(&part)
            }
        }
        sum.abs()
    }
    /// Load the municipalities and group them into the local areas of their provinces.
    /// The comune of the province's city always joins the seat area.
    pub fn municipalities(&mut self, data: &str) {
        let topo: Topology<Objects> = serde_json::from_str(data).unwrap();
        self.comune_arcs = decode(&topo.transform, topo.arcs);
        self.comuni.clear();
        let mut seats = vec![None; self.places.len()];
        for (j, g) in topo.objects.comuni.geometries.into_iter().enumerate() {
            let rings = rings(g.arcs);
            for &n in rings.iter().flatten() {
                let arc = &mut self.comune_arcs[index(n)];
                if !arc.sides.contains(&j) {
                    arc.sides.push(j)
                }
            }
            let shape: Vec<Vec<Point>> =
                rings.iter().map(|r| trace(&self.comune_arcs, r)).collect();
            let province = self.id(&g.properties.prov_acr);
            let mut best = (-1., 0);
            for &a in &self.places[province].areas {
                let v = self.overlap(a, &shape);
                if v > best.0 {
                    best = (v, a)
                }
            }
            if covers(&shape, self.places[province].seat) {
                seats[province].get_or_insert(j);
            }
            if g.properties.name.split('/').next() == Some(self.places[province].city()) {
                seats[province] = Some(j)
            }
            self.comuni.push(Comune {
                name: g.properties.name,
                code: g.properties.com_istat_code,
                province,
                area: best.1,
                label: inside(&shape),
                size: shape.iter().map(|r| shoelace(r)).sum::<f32>().abs(),
                rings,
            })
        }
        for (i, j) in seats.into_iter().enumerate() {
            if let Some(j) = j {
                self.comuni[j].area = self.depot(i)
            }
        }
        // An area left without a comune takes the one around its center, or else the nearest
        // one, from an area that keeps another. The seat area keeps its city.
        let mut members = vec![0; self.areas.len()];
        for c in &self.comuni {
            members[c.area] += 1
        }
        // Only the land areas of a province hold comuni. Harbors and the sea come after them.
        let land: Vec<usize> = self.places.iter().flat_map(|p| p.areas.clone()).collect();
        for a in land {
            if members[a] > 0 {
                continue;
            }
            let (center, p) = (self.areas[a].center, self.areas[a].province);
            let reach = |j: usize| {
                if covers(&self.comune_shape(j), center) {
                    0.
                } else {
                    distance(self.comuni[j].label, center)
                }
            };
            let pick = (0..self.comuni.len())
                .filter(|&j| {
                    let c = &self.comuni[j];
                    c.province == p
                        && members[c.area] > 1
                        && !(c.area == self.depot(p)
                            && c.name.split('/').next() == Some(self.places[p].city()))
                })
                .map(|j| (reach(j), j))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, j)) = pick {
                members[self.comuni[j].area] -= 1;
                members[a] += 1;
                self.comuni[j].area = a
            }
        }
    }
    /// The outline of a local area: the rings of its comuni joined along the borders they
    /// share, so only the area's own edges and holes remain.
    pub fn outline(&self, a: usize) -> Vec<Vec<Point>> {
        self.union(self.comuni.iter().filter(|c| c.area == a))
    }
    /// The outline of any group of comuni.
    pub fn union<'a>(&self, group: impl Iterator<Item = &'a Comune>) -> Vec<Vec<Point>> {
        let refs: Vec<i32> = group
            .flat_map(|c| c.rings.iter().flatten().copied())
            .collect();
        let mut uses = BTreeMap::new();
        for &n in &refs {
            *uses.entry(index(n)).or_insert(0) += 1
        }
        let edges: Vec<i32> = refs.into_iter().filter(|&n| uses[&index(n)] == 1).collect();
        let ends = |n: i32| {
            let pts = &self.comune_arcs[index(n)].points;
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            let key = |p: Point| (p.0.to_bits(), p.1.to_bits());
            if n >= 0 {
                (key(a), key(b))
            } else {
                (key(b), key(a))
            }
        };
        let mut starts: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (e, &n) in edges.iter().enumerate() {
            starts.entry(ends(n).0).or_default().push(e)
        }
        let mut used = vec![false; edges.len()];
        let mut out = vec![];
        for first in 0..edges.len() {
            if used[first] {
                continue;
            }
            let (mut ring, mut e) = (vec![], first);
            loop {
                used[e] = true;
                ring.extend(trace(&self.comune_arcs, &[edges[e]]));
                let next = starts
                    .get(&ends(edges[e]).1)
                    .and_then(|list| list.iter().copied().find(|&k| !used[k]));
                match next {
                    Some(k) => e = k,
                    None => break,
                }
            }
            out.push(ring)
        }
        out
    }
}

#[test]
fn every_local_area_is_a_group_of_whole_comuni() {
    let mut w = crate::geo::fixture();
    w.municipalities(include_str!("../data/comuni.topo.json"));
    assert_eq!(w.comuni.len(), 7896);
    let mut sizes = vec![0.; w.areas.len()];
    let mut flat = vec![];
    for (j, c) in w.comuni.iter().enumerate() {
        assert_eq!(w.areas[c.area].province, c.province, "{}", c.name);
        if c.size == 0. {
            flat.push(c.name.as_str());
            continue;
        }
        assert!(covers(&w.comune_shape(j), c.label), "{}", c.name);
        sizes[c.area] += c.size
    }
    // The simplified source collapses one tiny comune to a line. It keeps its name and area.
    assert_eq!(flat, ["Miagliano"]);
    // Every city lies in the seat area of its province.
    for (i, p) in w.places.iter().enumerate() {
        let city = p.city().replace("Reggio Emilia", "Reggio nell'Emilia");
        let city = city.replace("Reggio Calabria", "Reggio di Calabria");
        let c = w
            .comuni
            .iter()
            .find(|c| c.name.split('/').next() == Some(&city));
        assert_eq!(c.map(|c| c.area), Some(w.depot(i)), "{}", p.name)
    }
    // Merged outlines enclose exactly the comuni of their area.
    for a in w.places.iter().flat_map(|p| p.areas.clone()) {
        let size = sizes[a];
        assert!(size > 0., "{} has no comune", w.areas[a].name);
        let merged = w.outline(a).iter().map(|r| shoelace(r)).sum::<f32>().abs();
        assert!(
            (merged - size).abs() < size * 1e-3 + 0.01,
            "{}",
            w.areas[a].name
        );
    }
    // A border separates at most two comuni.
    assert!(w.comune_arcs.iter().all(|a| a.sides.len() <= 2));
}
