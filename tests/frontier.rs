//! The borders on the map follow the troops that occupy a province.
use std::collections::BTreeSet;
use std::sync::LazyLock;
use versalis::{frontier::Frontier, game::*, geo::*, siege::Siege};

static WORLD: LazyLock<World> = LazyLock::new(|| {
    let mut w = World::new(include_str!("../data/italy.topo.json"));
    w.municipalities(include_str!("../data/comuni.topo.json"));
    w
});
const LAZIO: usize = 11;

fn siege(w: &World, g: &Game, from: &str, to: &str, entry: usize) -> Siege {
    let (from, to) = (w.id(from), w.id(to));
    let path = w.invasion(entry);
    Siege {
        region: g.provinces[from].owner,
        defender: g.provinces[to].owner,
        province: to,
        from,
        army: [10, 0, 0, 0, 0],
        path,
        taken: 0,
        fighting: false,
        duration_pct: 100,
        since: g.now,
        until: g.now + 360,
    }
}
fn show(f: &mut Frontier, w: &World, g: &Game) -> usize {
    let mut steps = 0;
    while f.moving(w, g) {
        f.advance(w, g);
        steps += 1;
        assert!(steps < 40, "the border never arrives")
    }
    steps
}
fn gained(f: &Frontier, w: &World, g: &Game, to: usize) -> BTreeSet<usize> {
    f.gains(w, g)
        .into_iter()
        .filter(|&((p, r), _)| p == to && r == LAZIO)
        .flat_map(|(_, list)| list)
        .collect()
}
#[test]
fn dangling() {
    let w = &*WORLD;
    let mut g = Game::new(w, LAZIO);
    let to = w.id("AQ");
    let entry = *w.places[to].areas.last().unwrap();
    g.sieges.push(siege(w, &g, "RI", "AQ", entry));
    let coast: Vec<Point> = w
        .arcs
        .iter()
        .filter(|a| a.sides.len() == 1)
        .flat_map(|a| a.points.clone())
        .collect();
    let n = g.sieges[0].path.len();
    println!("path {n}");
    let mut f = Frontier::default();
    f.settle(w, &g);
    for step in 0..n * 6 {
        g.now += 60;
        if g.now >= g.sieges[0].until {
            let s = &mut g.sieges[0];
            s.taken += 1;
            s.since = g.now;
            s.until = g.now + 360;
            if s.taken == n {
                break;
            }
        }
        show(&mut f, w, &g);
        let lines = f.lines(w, LAZIO);
        let ends: Vec<(usize, Point)> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.points[0] != *l.points.last().unwrap())
            .flat_map(|(k, l)| [(k, l.points[0]), (k, *l.points.last().unwrap())])
            .collect();
        for &(k, p) in &ends {
            let near = lines
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != k)
                .flat_map(|(_, l)| l.points.iter())
                .map(|q| distance(*q, p))
                .fold(f32::MAX, f32::min);
            let sea = coast.iter().map(|q| distance(*q, p)).fold(f32::MAX, f32::min);
            if near > 0.05 && sea > 0.05 {
                println!("step {step}: end {p:?} of {k} ({} pts own {}) is {near:.2} off, sea {sea:.2}", lines[k].points.len(), lines[k].own)
            }
        }
        println!("step {step}: {} gained, {} lines", gained(&f, w, &g, to).len(), lines.len());
    }
}
