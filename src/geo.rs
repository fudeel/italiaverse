//! ISTAT TopoJSON. One shared arc is also one land connection.
use crate::areas::Area;
use crate::comuni::Comune;
use serde::Deserialize;

pub const REGIONS: [&str; 20] = [
    "Piemonte",
    "Valle d’Aosta",
    "Lombardia",
    "Trentino-Alto Adige",
    "Veneto",
    "Friuli-Venezia Giulia",
    "Liguria",
    "Emilia-Romagna",
    "Toscana",
    "Umbria",
    "Marche",
    "Lazio",
    "Abruzzo",
    "Molise",
    "Campania",
    "Puglia",
    "Basilicata",
    "Calabria",
    "Sicilia",
    "Sardegna",
];
pub const CAPITALS: [&str; 20] = [
    "TO", "AO", "MI", "TN", "VE", "TS", "GE", "BO", "FI", "PG", "AN", "RM", "AQ", "CB", "NA", "BA",
    "PZ", "CZ", "PA", "CA",
];
/// Ferry lines from before the harbors. Their cities start a campaign with a port.
pub const FERRIES: [(&str, &str); 6] = [
    ("RC", "ME"),
    ("NA", "PA"),
    ("CA", "PA"),
    ("OT", "RM"),
    ("SS", "GE"),
    ("OT", "LI"),
];
pub type Point = (f32, f32);
pub fn project(lon: f32, lat: f32) -> Point {
    ((lon - 12.5) * 75., (42. - lat) * 100.)
}
pub fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
#[derive(Default)]
pub struct Arc {
    pub points: Vec<Point>,
    pub sides: Vec<usize>,
}
pub struct Place {
    pub name: String,
    pub code: String,
    pub region: usize,
    pub seat: Point,
    pub neighbors: Vec<usize>,
    pub rings: Vec<Vec<i32>>,
    /// Local areas of this province. The first is the seat area.
    pub areas: Vec<usize>,
    /// The harbor of a city close to the sea.
    pub harbor: Option<usize>,
    /// The goods its land suits, the best one first.
    pub resources: Vec<usize>,
}
impl Place {
    pub fn capital(&self) -> bool {
        self.code == CAPITALS[self.region]
    }
    pub fn city(&self) -> &str {
        match self.code.as_str() {
            "AO" => "Aosta",
            "PU" => "Pesaro",
            "FC" => "Forlì",
            "MS" => "Massa",
            "VB" => "Verbania",
            "BT" => "Barletta",
            "MB" => "Monza",
            "OT" => "Olbia",
            "OG" => "Tortolì",
            "VS" => "Sanluri",
            "CI" => "Carbonia",
            "RE" => "Reggio Emilia",
            _ => &self.name,
        }
    }
}
pub struct World {
    pub places: Vec<Place>,
    pub arcs: Vec<Arc>,
    pub areas: Vec<Area>,
    /// Municipalities, empty until `World::municipalities` loads them.
    pub comuni: Vec<Comune>,
    /// Municipal borders. Their sides index `comuni`.
    pub comune_arcs: Vec<Arc>,
}
#[derive(Deserialize)]
pub(crate) struct Topology<O> {
    pub transform: Transform,
    pub arcs: Vec<Vec<[i32; 2]>>,
    pub objects: O,
}
#[derive(Deserialize)]
pub(crate) struct Transform {
    scale: [f64; 2],
    translate: [f64; 2],
}
#[derive(Deserialize)]
struct Objects {
    provinces: Collection<Props>,
}
#[derive(Deserialize)]
pub(crate) struct Collection<P> {
    pub geometries: Vec<Geometry<P>>,
}
#[derive(Deserialize)]
pub(crate) struct Geometry<P> {
    pub properties: P,
    pub arcs: serde_json::Value,
}
#[derive(Deserialize)]
struct Props {
    prov_name: String,
    prov_acr: String,
    reg_istat_code_num: usize,
}
/// A river or a lake for the map: the water line and its half width at every point.
/// Scenery only. Roads bridge it and no rule reads it.
pub struct River {
    pub points: Vec<Point>,
    pub width: Vec<f32>,
}
#[derive(Deserialize)]
struct Stream {
    #[serde(default)]
    lake: bool,
    width: [f32; 2],
    path: Vec<[f32; 2]>,
}
/// Rivers from data/rivers.json as smooth curves through their recorded bends.
pub fn rivers() -> Vec<River> {
    const STEPS: usize = 7;
    serde_json::from_str::<Vec<Stream>>(include_str!("../data/rivers.json"))
        .unwrap()
        .into_iter()
        .map(|s| {
            let p: Vec<Point> = s.path.iter().map(|&[a, b]| project(a, b)).collect();
            let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
            let n = (p.len() - 1) * STEPS;
            let mut river = River {
                points: vec![],
                width: vec![],
            };
            for k in 0..=n {
                let i = (k / STEPS).min(p.len() - 2) as isize;
                let t = k as f32 / STEPS as f32 - i as f32;
                let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
                let curve = |a: f32, b: f32, c: f32, d: f32| {
                    b + 0.5
                        * t
                        * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
                };
                river
                    .points
                    .push((curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1)));
                let u = k as f32 / n as f32;
                let round = if s.lake {
                    (4. * u * (1. - u)).max(0.).sqrt()
                } else {
                    1.
                };
                river
                    .width
                    .push((s.width[0] + (s.width[1] - s.width[0]) * u) * round)
            }
            river
        })
        .collect()
}
pub fn index(n: i32) -> usize {
    (if n >= 0 { n } else { !n }) as usize
}
/// Quantized, delta-encoded arcs as projected map points.
pub(crate) fn decode(transform: &Transform, arcs: Vec<Vec<[i32; 2]>>) -> Vec<Arc> {
    let Transform { scale, translate } = transform;
    arcs.into_iter()
        .map(|chain| {
            let (mut x, mut y) = (0, 0);
            let points = chain
                .into_iter()
                .map(|[dx, dy]| {
                    x += dx;
                    y += dy;
                    project(
                        (x as f64 * scale[0] + translate[0]) as f32,
                        (y as f64 * scale[1] + translate[1]) as f32,
                    )
                })
                .collect();
            Arc {
                points,
                ..Default::default()
            }
        })
        .collect()
}
/// The rings of a polygon or a multipolygon, holes included, as one list.
pub(crate) fn rings(arcs: serde_json::Value) -> Vec<Vec<i32>> {
    if arcs[0][0].is_number() {
        serde_json::from_value(arcs).unwrap()
    } else {
        serde_json::from_value::<Vec<Vec<Vec<i32>>>>(arcs)
            .unwrap()
            .concat()
    }
}
/// Follow a ring of arc references, reversing the negative ones.
pub(crate) fn trace(arcs: &[Arc], r: &[i32]) -> Vec<Point> {
    let mut out = vec![];
    for &n in r {
        let pts = &arcs[index(n)].points;
        if n >= 0 {
            out.extend(pts.iter().copied())
        } else {
            out.extend(pts.iter().rev().copied())
        }
    }
    out
}
impl World {
    pub fn new(data: &str) -> Self {
        let topo: Topology<Objects> = serde_json::from_str(data).unwrap();
        let mut w = World {
            arcs: decode(&topo.transform, topo.arcs),
            places: vec![],
            areas: vec![],
            comuni: vec![],
            comune_arcs: vec![],
        };
        for (i, g) in topo.objects.provinces.geometries.into_iter().enumerate() {
            let rings = rings(g.arcs);
            let p = g.properties;
            let mut coords = include_str!("../data/seats.csv")
                .lines()
                .map(|s| s.split(','))
                .find(|s| s.clone().next() == Some(&p.prov_acr))
                .unwrap()
                .skip(1)
                .map(|s| s.parse().unwrap());
            let seat = project(coords.next().unwrap(), coords.next().unwrap());
            for &n in rings.iter().flatten() {
                let arc = &mut w.arcs[index(n)];
                if !arc.sides.contains(&i) {
                    arc.sides.push(i)
                }
            }
            w.places.push(Place {
                name: p.prov_name.split('/').next().unwrap().into(),
                resources: crate::production::resources(&p.prov_acr),
                code: p.prov_acr,
                region: p.reg_istat_code_num - 1,
                seat,
                rings,
                neighbors: vec![],
                areas: vec![],
                harbor: None,
            });
        }
        for arc in &w.arcs {
            if let [a, b] = arc.sides[..] {
                connect(&mut w.places, a, b)
            }
        }
        for (a, b) in FERRIES {
            let (a, b) = (w.id(a), w.id(b));
            connect(&mut w.places, a, b)
        }
        w.subdivide();
        w.chart();
        w
    }
    pub fn id(&self, s: &str) -> usize {
        self.places.iter().position(|p| p.code == s).unwrap()
    }
    pub fn ring(&self, r: &[i32]) -> Vec<Point> {
        trace(&self.arcs, r)
    }
}
fn connect(places: &mut [Place], a: usize, b: usize) {
    if a != b && !places[a].neighbors.contains(&b) {
        places[a].neighbors.push(b);
        places[b].neighbors.push(a)
    }
}

#[cfg(test)]
pub fn fixture() -> World {
    World::new(include_str!("../data/italy.topo.json"))
}
#[test]
fn connected() {
    let w = fixture();
    assert_eq!(w.places.len(), 110);
    for (r, c) in CAPITALS.iter().enumerate() {
        assert_eq!(w.places[w.id(c)].region, r)
    }
    let mut seen = [false; 110];
    let mut q = vec![0];
    while let Some(i) = q.pop() {
        if !seen[i] {
            seen[i] = true;
            q.extend(w.places[i].neighbors.iter().copied())
        }
    }
    assert!(seen.iter().all(|v| *v));
    assert!(w.places[w.id("RI")].neighbors.contains(&w.id("AQ")));
}
