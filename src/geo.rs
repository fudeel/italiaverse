//! ISTAT TopoJSON. One shared arc is also one land connection.
use crate::areas::Area;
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
    /// Provinces whose outline follows this arc.
    pub sides: Vec<usize>,
    /// Comuni whose outline follows this arc.
    pub areas: Vec<usize>,
}
pub struct Place {
    pub name: String,
    pub code: String,
    pub region: usize,
    pub seat: Point,
    pub neighbors: Vec<usize>,
    pub rings: Vec<Vec<i32>>,
    /// Comuni of this province. The first is the seat comune.
    pub areas: Vec<usize>,
    /// Smallest box around the outline: west, north, east, south.
    pub bounds: [f32; 4],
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
}
#[derive(Deserialize)]
struct Topology {
    transform: Transform,
    arcs: Vec<Vec<[i32; 2]>>,
    objects: Objects,
}
#[derive(Deserialize)]
struct Transform {
    scale: [f64; 2],
    translate: [f64; 2],
}
#[derive(Deserialize)]
struct Objects {
    provinces: Collection<Props>,
    comuni: Collection<Comune>,
}
#[derive(Deserialize)]
struct Collection<T> {
    geometries: Vec<Geometry<T>>,
}
#[derive(Deserialize)]
struct Geometry<T> {
    properties: T,
    arcs: serde_json::Value,
}
impl<T> Geometry<T> {
    /// Rings of a polygon, or of every part of a multipolygon.
    fn rings(&self) -> Vec<Vec<i32>> {
        if self.arcs[0][0].is_number() {
            serde_json::from_value(self.arcs.clone()).unwrap()
        } else {
            serde_json::from_value::<Vec<Vec<Vec<i32>>>>(self.arcs.clone())
                .unwrap()
                .concat()
        }
    }
}
#[derive(Deserialize)]
struct Props {
    prov_name: String,
    prov_acr: String,
    reg_istat_code_num: usize,
}
#[derive(Deserialize)]
struct Comune {
    name: String,
    prov: usize,
    c: [f32; 2],
}
pub fn index(n: i32) -> usize {
    (if n >= 0 { n } else { !n }) as usize
}
impl World {
    pub fn new(data: &str) -> Self {
        let topo: Topology = serde_json::from_str(data).unwrap();
        let Transform { scale, translate } = topo.transform;
        let arcs = topo
            .arcs
            .into_iter()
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
            .collect();
        let mut w = World {
            arcs,
            places: vec![],
            areas: vec![],
        };
        for (i, g) in topo.objects.provinces.geometries.into_iter().enumerate() {
            let rings = g.rings();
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
                code: p.prov_acr,
                region: p.reg_istat_code_num - 1,
                seat,
                rings,
                neighbors: vec![],
                areas: vec![],
                bounds: [0.; 4],
            });
        }
        for k in 0..w.places.len() {
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for (x, y) in w.places[k].rings.iter().flat_map(|r| w.ring(r)) {
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
            w.places[k].bounds = b;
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
        // The seat comune of each province comes first in the data.
        for g in topo.objects.comuni.geometries {
            let rings = g.rings();
            let c = g.properties;
            let k = w.areas.len();
            let place = &mut w.places[c.prov];
            let center = if place.areas.is_empty() {
                place.seat
            } else {
                (c.c[0], c.c[1])
            };
            place.areas.push(k);
            for &n in rings.iter().flatten() {
                let arc = &mut w.arcs[index(n)];
                if !arc.areas.contains(&k) {
                    arc.areas.push(k)
                }
            }
            w.areas.push(Area {
                name: c.name,
                province: c.prov,
                center,
                rings,
                roads: vec![],
            });
        }
        w.connect();
        w
    }
    pub fn id(&self, s: &str) -> usize {
        self.places.iter().position(|p| p.code == s).unwrap()
    }
    /// The province that contains a point, if it lies on land.
    pub fn province_at(&self, (x, y): Point) -> Option<usize> {
        self.places.iter().position(|p| {
            let [a, b, c, d] = p.bounds;
            (a..=c).contains(&x)
                && (b..=d).contains(&y)
                && p.rings
                    .iter()
                    .filter(|r| crate::areas::contains(&self.ring(r), (x, y)))
                    .count()
                    % 2
                    == 1
        })
    }
    pub fn ring(&self, r: &[i32]) -> Vec<Point> {
        let mut out = vec![];
        for &n in r {
            let pts = &self.arcs[index(n)].points;
            if n >= 0 {
                out.extend(pts.iter().copied())
            } else {
                out.extend(pts.iter().rev().copied())
            }
        }
        out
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
