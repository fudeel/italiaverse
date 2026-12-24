//! The sea around Italy. Cities close to the water have a harbor on their shore, and lanes join
//! the harbors through crossings spread over the open sea. All of them follow the local areas in
//! `World::areas`, so a trip runs over land and water alike and the ids of the land never change.
//! `scripts/sea-lanes.mjs` draws the chart in data/sea.json.
use crate::{
    areas::{Area, Ground, Way},
    geo::{World, distance, project},
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chart {
    harbors: Vec<(String, f32, f32)>,
    crossings: Vec<(String, f32, f32)>,
    /// Pairs of places: first the harbors, then the crossings.
    lanes: Vec<[usize; 2]>,
}
impl World {
    pub(crate) fn chart(&mut self) {
        let chart: Chart = serde_json::from_str(include_str!("../data/sea.json")).unwrap();
        let base = self.areas.len();
        for (code, lon, lat) in &chart.harbors {
            let i = self.id(code);
            let harbor = self.areas.len();
            self.areas.push(Area {
                name: format!("Porto di {}", self.places[i].city()),
                ground: Ground::Harbor,
                province: i,
                center: project(*lon, *lat),
                cell: vec![],
                roads: vec![],
            });
            self.places[i].harbor = Some(harbor);
            self.join(self.depot(i), harbor, Way::Road);
        }
        let shore = base..self.areas.len();
        for (name, lon, lat) in chart.crossings {
            let center = project(lon, lat);
            let near = shore
                .clone()
                .min_by(|&a, &b| {
                    distance(self.areas[a].center, center)
                        .total_cmp(&distance(self.areas[b].center, center))
                })
                .unwrap();
            self.areas.push(Area {
                name,
                ground: Ground::Sea,
                province: self.areas[near].province,
                center,
                cell: vec![],
                roads: vec![],
            })
        }
        for [a, b] in chart.lanes {
            let ashore = [a, b].iter().filter(|&&v| v < shore.len()).count();
            let way = [Way::Lane, Way::Boarding, Way::Crossing][ashore];
            self.join(base + a, base + b, way)
        }
    }
    pub fn ground(&self, a: usize) -> Ground {
        self.areas[a].ground
    }
    pub fn land(&self, a: usize) -> bool {
        self.ground(a) == Ground::Land
    }
    /// Whether an area is part of a province, with its harbor and without the sea around it.
    pub fn within(&self, a: usize, province: usize) -> bool {
        self.areas[a].province == province && self.ground(a) != Ground::Sea
    }
    /// The province whose harbor this is.
    pub fn harbor_of(&self, a: usize) -> Option<usize> {
        (self.ground(a) == Ground::Harbor).then(|| self.areas[a].province)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        areas::{Ground, Way, contains},
        geo::{Point, distance, fixture},
    };

    #[test]
    fn lanes_join_every_harbor_and_stay_on_the_water() {
        let w = fixture();
        let count = |g: Ground| w.areas.iter().filter(|a| a.ground == g).count();
        assert!(count(Ground::Harbor) >= 35 && count(Ground::Sea) >= 200);
        let first = w.areas.iter().position(|a| a.ground != Ground::Land);
        assert!(
            w.areas[first.unwrap()..]
                .iter()
                .all(|a| a.ground != Ground::Land)
        );
        for (i, p) in w.places.iter().enumerate() {
            let Some(h) = p.harbor else { continue };
            assert_eq!(w.harbor_of(h), Some(i));
            assert!(!p.areas.contains(&h) && !w.junction(h));
            assert!(distance(p.seat, w.areas[h].center) < 11., "{}", p.name);
            assert_eq!(w.road(w.depot(i), h).unwrap().way, Way::Road);
        }
        // Every harbor reaches every other one without touching land.
        let start = first.unwrap();
        let (mut seen, mut queue) = (vec![false; w.areas.len()], vec![start]);
        while let Some(a) = queue.pop() {
            if !std::mem::replace(&mut seen[a], true) {
                queue.extend(
                    w.areas[a]
                        .roads
                        .iter()
                        .map(|r| r.to)
                        .filter(|&b| !w.land(b)),
                )
            }
        }
        assert!((start..w.areas.len()).all(|a| seen[a]));
        // Every outline with its bounds, which rule out most of the coast at once.
        let rings: Vec<(Vec<Point>, [f32; 4])> = w
            .places
            .iter()
            .flat_map(|p| p.rings.iter().map(|r| w.ring(r)))
            .map(|r| {
                let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for &(x, y) in &r {
                    b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
                }
                (r, b)
            })
            .collect();
        let ashore = |p: Point| {
            rings.iter().any(|(r, b)| {
                (b[0]..=b[2]).contains(&p.0) && (b[1]..=b[3]).contains(&p.1) && contains(r, p)
            })
        };
        for (a, area) in w.areas.iter().enumerate().skip(start) {
            for road in area.roads.iter().filter(|r| r.to > a) {
                let (p, q) = (area.center, w.areas[road.to].center);
                let length = distance(p, q);
                let mut at = 2.;
                while at < length - 2. {
                    let t = at / length;
                    let spot = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                    assert!(
                        !ashore(spot),
                        "{} to {} runs ashore",
                        area.name,
                        w.areas[road.to].name
                    );
                    at += 3.;
                }
            }
        }
    }
    #[test]
    fn capes_and_straits_need_no_long_way_round() {
        let w = fixture();
        let open: Vec<bool> = (0..w.areas.len()).map(|a| !w.land(a)).collect();
        let port = |s: &str| w.places[w.id(s)].harbor.unwrap();
        for (a, b, km) in [
            ("RC", "ME", 25),
            ("NA", "CT", 540),
            ("GE", "LI", 190),
            ("SS", "OT", 200),
            ("LE", "TA", 300),
            ("LT", "OT", 330),
            ("VE", "BA", 700),
        ] {
            let (trip, closed) = w.path(port(a), port(b), &open);
            assert!(closed.is_empty(), "{a} to {b}");
            assert!(trip.km < km, "{a} to {b} takes {} km", trip.km);
        }
    }
}
