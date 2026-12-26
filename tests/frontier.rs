//! The borders on the map follow the troops that occupy a province.
use std::collections::BTreeSet;
use std::sync::LazyLock;
use versalis::{
    frontier::{Frontier, Line},
    game::*,
    geo::*,
    siege::Siege,
};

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
        id: 0,
        then: vec![],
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
/// Every border line of Lazio ends at another line or at the sea.
fn closed(lines: &[Line], w: &World) {
    let coast: Vec<Point> = w
        .arcs
        .iter()
        .filter(|a| a.sides.len() == 1)
        .flat_map(|a| a.points.clone())
        .collect();
    for (k, line) in lines.iter().enumerate() {
        let ends = [line.points[0], line.points[line.points.len() - 1]];
        if ends[0] == ends[1] {
            continue;
        }
        for p in ends {
            let others = lines
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != k)
                .flat_map(|(_, l)| &l.points);
            assert!(
                others.chain(&coast).any(|&q| distance(p, q) < 0.05),
                "a border stops in the open at {p:?}"
            )
        }
    }
}
fn outline(f: &mut Frontier, w: &World) -> Vec<(bool, Vec<(i32, i32)>)> {
    let mut out: Vec<_> = f
        .lines(w, LAZIO)
        .into_iter()
        .map(|l| {
            let whole = |v: f32| (v * 100.) as i32;
            let mut points: Vec<_> = l.points.iter().map(|p| (whole(p.0), whole(p.1))).collect();
            points.sort_unstable();
            (l.own, points)
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_border_moves_with_the_troops_until_the_seat_falls() {
    let w = &*WORLD;
    let mut g = Game::new(w, LAZIO);
    let to = w.id("AQ");
    let all = w.comuni.iter().filter(|c| c.province == to).count();
    let entry = *w.places[to].areas.last().unwrap();
    g.sieges.push(siege(w, &g, "RI", "AQ", entry));
    let areas = g.sieges[0].path.len();
    let mut f = Frontier::default();
    f.settle(w, &g);
    assert!(gained(&f, w, &g, to).is_empty(), "troops hold nothing yet");
    let (mut last, mut changes) = (BTreeSet::new(), 0);
    while g.sieges[0].taken < areas {
        g.now += 60;
        let s = &mut g.sieges[0];
        if g.now >= s.until {
            s.taken += 1;
            (s.since, s.until) = (g.now, g.now + 360);
        }
        show(&mut f, w, &g);
        let now = gained(&f, w, &g, to);
        assert!(now.is_superset(&last), "occupied land was given back");
        assert!(
            now.len() - last.len() <= all.div_ceil(areas),
            "the border jumped over {} of {all} comuni",
            now.len() - last.len()
        );
        changes += usize::from(now.len() > last.len());
        closed(&f.lines(w, LAZIO), w);
        last = now;
    }
    assert!(
        changes >= 2 * areas,
        "only {changes} moves over {areas} areas"
    );
    assert_eq!(last.len(), all);
    // The province changes hands. The border is there already.
    g.sieges.clear();
    g.provinces[to].owner = LAZIO;
    assert!(!f.moving(w, &g));
    assert!(gained(&f, w, &g, to).is_empty());
    let mut fresh = Frontier::default();
    fresh.settle(w, &g);
    assert_eq!(outline(&mut f, w), outline(&mut fresh, w));
}
#[test]
fn a_battle_holds_the_border_where_it_is() {
    let w = &*WORLD;
    let mut g = Game::new(w, LAZIO);
    let to = w.id("AQ");
    g.sieges.push(siege(
        w,
        &g,
        "RI",
        "AQ",
        *w.places[to].areas.last().unwrap(),
    ));
    g.sieges[0].taken = 1;
    g.sieges[0].fighting = true;
    let mut f = Frontier::default();
    f.settle(w, &g);
    let held = gained(&f, w, &g, to);
    assert!(!held.is_empty());
    g.now += 300;
    assert!(!f.moving(w, &g));
    assert_eq!(gained(&f, w, &g, to), held);
}
#[test]
fn a_lost_siege_gives_the_land_back_in_steps() {
    let w = &*WORLD;
    let mut g = Game::new(w, LAZIO);
    let to = w.id("AQ");
    g.sieges.push(siege(
        w,
        &g,
        "RI",
        "AQ",
        *w.places[to].areas.last().unwrap(),
    ));
    g.sieges[0].taken = g.sieges[0].path.len() - 1;
    let mut f = Frontier::default();
    f.settle(w, &g);
    let mut last = gained(&f, w, &g, to);
    assert!(!last.is_empty());
    g.sieges.clear();
    let mut steps = 0;
    while f.moving(w, &g) {
        f.advance(w, &g);
        let now = gained(&f, w, &g, to);
        assert!(now.len() < last.len() && now.is_subset(&last));
        closed(&f.lines(w, LAZIO), w);
        last = now;
        steps += 1
    }
    assert!(last.is_empty());
    assert!((5..=14).contains(&steps), "{steps} steps");
}
#[test]
fn a_province_handed_over_is_crossed_in_a_few_steps() {
    let w = &*WORLD;
    let mut g = Game::new(w, LAZIO);
    let to = w.id("TR");
    let mut f = Frontier::default();
    assert!(!f.ready() && !f.moving(w, &g));
    f.settle(w, &g);
    let before = outline(&mut f, w);
    g.provinces[to].owner = LAZIO;
    assert!(f.moving(w, &g));
    assert_eq!(outline(&mut f, w), before, "the border starts where it was");
    let steps = show(&mut f, w, &g);
    assert!((10..=14).contains(&steps), "{steps} steps");
    let mut fresh = Frontier::default();
    fresh.settle(w, &g);
    assert_eq!(outline(&mut f, w), outline(&mut fresh, w));
}
