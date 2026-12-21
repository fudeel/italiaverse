//! Offline cartography. Turns the openpolis ISTAT municipality TopoJSON into data/italy.topo.json:
//! every comune with its name, province and a label point, and every province merged from its
//! comuni so both layers share the same arcs. Run after downloading
//! https://github.com/openpolis/geojson-italy/blob/master/topojson/limits_IT_municipalities.topo.json
//! with cargo run --release --bin comuni -- path/to/limits_IT_municipalities.topo.json
use serde_json::{Value, json};
use std::collections::HashMap;
use versalis::geo::{Point, project};

type Ring = Vec<i32>;

fn rings(arcs: &Value) -> Vec<Ring> {
    if arcs[0][0].is_number() {
        serde_json::from_value(arcs.clone()).unwrap()
    } else {
        serde_json::from_value::<Vec<Vec<Ring>>>(arcs.clone())
            .unwrap()
            .concat()
    }
}
fn index(n: i32) -> usize {
    (if n >= 0 { n } else { !n }) as usize
}
fn shoelace(r: &[Point]) -> f32 {
    let mut sum = 0.;
    for (k, &(x, y)) in r.iter().enumerate() {
        let (u, v) = r[(k + 1) % r.len()];
        sum += x * v - u * y;
    }
    sum * 0.5
}
/// Even-odd crossings of a horizontal line through `y`, sorted.
fn crossings(rings: &[Vec<Point>], y: f32) -> Vec<f32> {
    let mut xs = vec![];
    for r in rings {
        for k in 0..r.len() {
            let ((a, b), (c, d)) = (r[k], r[(k + 1) % r.len()]);
            if (b > y) != (d > y) {
                xs.push(a + (c - a) * (y - b) / (d - b))
            }
        }
    }
    xs.sort_by(f32::total_cmp);
    xs
}
/// A point well inside the comune: the centroid of its largest ring when that lies inside,
/// otherwise the middle of the widest span on a line through it.
fn label(rings: &[Vec<Point>]) -> Point {
    let main = rings
        .iter()
        .max_by(|a, b| shoelace(a).abs().total_cmp(&shoelace(b).abs()))
        .unwrap();
    let area = shoelace(main);
    let (mut cx, mut cy) = (0., 0.);
    for (k, &(x, y)) in main.iter().enumerate() {
        let (u, v) = main[(k + 1) % main.len()];
        let f = x * v - u * y;
        cx += (x + u) * f;
        cy += (y + v) * f;
    }
    let centroid = (cx / (6. * area), cy / (6. * area));
    let inside = |p: Point| {
        crossings(rings, p.1)
            .chunks(2)
            .any(|s| s.len() == 2 && s[0] < p.0 && p.0 < s[1])
    };
    if area.abs() > 1e-6 && inside(centroid) {
        return centroid;
    }
    let (top, bottom) = main
        .iter()
        .fold((f32::MAX, f32::MIN), |(t, b), p| (t.min(p.1), b.max(p.1)));
    let mut best = (0., main[0]);
    for step in 1..16 {
        let y = top + (bottom - top) * step as f32 / 16.;
        for s in crossings(rings, y).chunks(2) {
            if s.len() == 2 && s[1] - s[0] > best.0 {
                best = (s[1] - s[0], ((s[0] + s[1]) * 0.5, y))
            }
        }
    }
    best.1
}
fn city(code: &str, name: &str) -> String {
    match code {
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
        "RE" => "Reggio nell'Emilia",
        "RC" => "Reggio di Calabria",
        _ => name.split('/').next().unwrap(),
    }
    .to_owned()
}
fn simple(s: &str) -> String {
    s.split('/')
        .next()
        .unwrap()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

struct Comune {
    name: String,
    code: u32,
    rings: Vec<Ring>,
    center: Point,
}

fn main() {
    let source = std::env::args()
        .nth(1)
        .expect("Pass the path of limits_IT_municipalities.topo.json");
    let topo: Value = serde_json::from_str(&std::fs::read_to_string(source).unwrap()).unwrap();
    let scale = [
        topo["transform"]["scale"][0].as_f64().unwrap(),
        topo["transform"]["scale"][1].as_f64().unwrap(),
    ];
    let translate = [
        topo["transform"]["translate"][0].as_f64().unwrap(),
        topo["transform"]["translate"][1].as_f64().unwrap(),
    ];
    let arcs: Vec<Vec<[i32; 2]>> = serde_json::from_value(topo["arcs"].clone()).unwrap();
    // Absolute quantized vertices and projected points of every arc.
    let mut ends = vec![];
    let mut points: Vec<Vec<Point>> = vec![];
    for chain in &arcs {
        let (mut x, mut y) = (0, 0);
        let mut pts = vec![];
        let mut first = None;
        for &[dx, dy] in chain {
            x += dx;
            y += dy;
            first.get_or_insert((x, y));
            pts.push(project(
                (x as f64 * scale[0] + translate[0]) as f32,
                (y as f64 * scale[1] + translate[1]) as f32,
            ));
        }
        ends.push((first.unwrap(), (x, y)));
        points.push(pts);
    }
    let ring_points = |r: &Ring| {
        let mut out = vec![];
        for &n in r {
            let pts = &points[index(n)];
            if n >= 0 {
                out.extend(pts.iter().copied())
            } else {
                out.extend(pts.iter().rev().copied())
            }
        }
        out
    };
    let seats: HashMap<String, Point> = include_str!("../../data/seats.csv")
        .lines()
        .map(|l| {
            let v: Vec<&str> = l.split(',').collect();
            (
                v[0].to_owned(),
                project(v[1].parse().unwrap(), v[2].parse().unwrap()),
            )
        })
        .collect();

    // Provinces in ISTAT order, which is also the order of every saved campaign.
    let mut provinces: Vec<(u64, Value, Vec<Comune>)> = vec![];
    for g in topo["objects"]["comuni"]["geometries"].as_array().unwrap() {
        let p = &g["properties"];
        let order = p["prov_istat_code_num"].as_u64().unwrap();
        let rings = rings(&g["arcs"]);
        let outline: Vec<Vec<Point>> = rings.iter().map(&ring_points).collect();
        let comune = Comune {
            name: p["name"]
                .as_str()
                .unwrap()
                .split('/')
                .next()
                .unwrap()
                .to_owned(),
            code: p["com_istat_code_num"].as_u64().unwrap() as u32,
            center: label(&outline),
            rings,
        };
        match provinces.iter_mut().find(|v| v.0 == order) {
            Some(v) => v.2.push(comune),
            None => provinces.push((
                order,
                json!({
                    "prov_name": p["prov_name"],
                    "prov_acr": p["prov_acr"],
                    "prov_istat_code_num": p["prov_istat_code_num"],
                    "reg_istat_code_num": p["reg_istat_code_num"],
                }),
                vec![comune],
            )),
        }
    }
    provinces.sort_by_key(|p| p.0);
    assert_eq!(provinces.len(), 110);

    let mut province_geometries = vec![];
    let mut comune_geometries = vec![];
    for (i, (_, props, comuni)) in provinces.iter_mut().enumerate() {
        let code = props["prov_acr"].as_str().unwrap().to_owned();
        let name = props["prov_name"].as_str().unwrap().to_owned();
        // The comune of the provincial seat comes first and holds the town hall.
        let want = simple(&city(&code, &name));
        let seat = seats[&code];
        let at = |c: &Comune| {
            let outline: Vec<Vec<Point>> = c.rings.iter().map(&ring_points).collect();
            crossings(&outline, seat.1)
                .chunks(2)
                .any(|s| s.len() == 2 && s[0] < seat.0 && seat.0 < s[1])
        };
        comuni.sort_by_key(|c| c.code);
        let k = comuni
            .iter()
            .position(|c| simple(&c.name) == want)
            .or_else(|| {
                eprintln!("{code}: no comune named {want}, using the one at the seat");
                comuni.iter().position(at)
            })
            .unwrap_or_else(|| panic!("{code}: no seat comune"));
        if !at(&comuni[k]) {
            eprintln!("{code}: seat point lies outside {}", comuni[k].name)
        }
        let first = comuni.remove(k);
        comuni.insert(0, first);
        // Arcs used once in the province form its outline, internal borders twice.
        let mut uses: HashMap<usize, usize> = HashMap::new();
        for c in comuni.iter() {
            for &n in c.rings.iter().flatten() {
                *uses.entry(index(n)).or_default() += 1
            }
        }
        let mut free: Vec<i32> = comuni
            .iter()
            .flat_map(|c| c.rings.iter().flatten().copied())
            .filter(|&n| uses[&index(n)] == 1)
            .collect();
        let start = |n: i32| {
            let (a, b) = ends[index(n)];
            if n >= 0 { a } else { b }
        };
        let end = |n: i32| {
            let (a, b) = ends[index(n)];
            if n >= 0 { b } else { a }
        };
        let mut outline: Vec<Ring> = vec![];
        while let Some(n) = free.pop() {
            let mut ring = vec![n];
            let origin = start(n);
            let mut at = end(n);
            while at != origin {
                let Some(k) = free.iter().position(|&m| start(m) == at) else {
                    panic!("{code}: open outline")
                };
                let m = free.remove(k);
                at = end(m);
                ring.push(m);
            }
            outline.push(ring);
        }
        province_geometries.push(json!({"type": "Polygon", "arcs": outline, "properties": props}));
        let round = |v: f32| (v as f64 * 100.).round() / 100.;
        for c in comuni.iter() {
            comune_geometries.push(json!({
                "type": "Polygon",
                "arcs": c.rings,
                "properties": {"name": c.name, "prov": i, "c": [round(c.center.0), round(c.center.1)]},
            }));
        }
    }
    let out = json!({
        "type": "Topology",
        "transform": topo["transform"],
        "objects": {
            "provinces": {"type": "GeometryCollection", "geometries": province_geometries},
            "comuni": {"type": "GeometryCollection", "geometries": comune_geometries},
        },
        "arcs": arcs,
    });
    std::fs::write("data/italy.topo.json", serde_json::to_string(&out).unwrap()).unwrap();
    eprintln!(
        "Wrote {} provinces and {} comuni",
        provinces.len(),
        comune_geometries.len()
    );
}
