use versalis::{
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    passage::{MAX_PASSAGE, penalty, request_cost},
};
const UMBRIA: usize = 9;
const LAZIO: usize = 11;

fn attack(from: usize, to: usize, men: u32) -> versalis::game::Command {
    Send {
        from,
        to,
        kind: Attack,
        men,
    }
}
/// Version 8 district indices of a province, its seat district first.
fn districts(code: &str) -> Vec<usize> {
    include_str!("../data/districts-v8.csv")
        .lines()
        .enumerate()
        .filter(|(_, l)| l.split(',').next() == Some(code))
        .map(|(k, _)| k)
        .collect()
}
fn center(k: usize) -> (f32, f32) {
    let line = include_str!("../data/districts-v8.csv")
        .lines()
        .nth(k)
        .unwrap();
    let v: Vec<f32> = line
        .split(',')
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    (v[0], v[1])
}

#[test]
fn every_comune_has_a_name_a_province_and_a_place_on_the_road_network() {
    let w = World::new(include_str!("../data/italy.topo.json"));
    assert_eq!(w.areas.len(), 7896);
    assert_eq!(w.places.iter().map(|p| p.areas.len()).sum::<usize>(), 7896);
    let roma = w.depot(w.id("RM"));
    assert_eq!(w.areas[roma].name, "Roma");
    assert_eq!(w.places[w.id("RM")].areas.len(), 121);
    assert_eq!(w.areas[w.depot(w.id("BZ"))].name, "Bolzano");
    // Rome to Milan takes about as long as it did between generated districts.
    let trip = w.itinerary(w.id("MI"), w.id("RM"));
    assert!((480..=540).contains(&trip.km), "{}", trip.km);
    assert!(trip.stops.len() > 30);
    // Passage costs grow with the comuni requested, up to a whole province.
    assert_eq!(penalty(1), 1);
    assert_eq!(penalty(12), 3);
    assert_eq!(penalty(13), 4);
    assert_eq!(request_cost(12).1, 8);
    assert!(w.places.iter().all(|p| p.areas.len() <= MAX_PASSAGE));
}

#[test]
fn version_8_districts_move_onto_comuni() {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    let (ri, tr, aq, pg) = (w.id("RI"), w.id("TR"), w.id("AQ"), w.id("PG"));
    g.set_army(tr, [0; 3]);
    g.apply(&w, attack(ri, tr, 800)).unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.sieges.len(), 1);
    g.apply(&w, attack(ri, aq, 500)).unwrap();
    let order = g.orders[0].clone();

    // Rewrite the save as version 8 left it: district indices everywhere.
    let mut save = serde_json::to_value(&g).unwrap();
    save["version"] = 8.into();
    let (terni, aquila, perugia, rieti) = (
        districts("TR"),
        districts("AQ"),
        districts("PG"),
        districts("RI"),
    );
    assert!(terni.len() >= 3 && perugia.len() >= 3);
    save["sieges"][0]["path"] = serde_json::json!([terni[2], terni[1], terni[0]]);
    save["sieges"][0]["taken"] = 1.into();
    save["orders"][0]["trip"] = serde_json::json!({
        "stops": [rieti[0], aquila[1]],
        "elapsed": [0, 120],
        "km": 100,
    });
    save["diplomacy"]["passage"] = serde_json::json!([{
        "area": perugia[1],
        "owner": UMBRIA,
        "guest": LAZIO,
        "until": g.now + 3 * 1440,
    }]);
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.version, SAVE_VERSION);

    // The siege restarts from the comune at the old border district, a third of the way in.
    let s = &old.sieges[0];
    assert_eq!(s.path[0], w.area_at(tr, center(terni[2])).unwrap());
    assert_eq!(*s.path.last().unwrap(), w.depot(tr));
    assert!(s.path.iter().all(|&a| w.areas[a].province == tr));
    assert!(s.taken < s.path.len() && (s.taken > 0 || s.path.len() == 1));
    // The march keeps its timing and now ends in a comune of L'Aquila.
    let o = &old.orders[0];
    assert_eq!((o.start, o.end), (order.start, order.end));
    let trip = o.trip.as_ref().unwrap();
    assert!(w.valid_attack(trip, ri, aq));
    // Passage covers the comuni of the old district, and only them.
    let granted: Vec<usize> = old.diplomacy.passage.iter().map(|p| p.area).collect();
    assert!(granted.len() > 1);
    assert!(granted.iter().all(|&a| w.areas[a].province == pg));
    assert!(granted.contains(&w.area_at(pg, center(perugia[1])).unwrap()));
    assert!(!granted.contains(&w.depot(pg)));
    assert!(
        old.diplomacy
            .passage
            .iter()
            .all(|p| p.owner == UMBRIA && p.guest == LAZIO && old.area_owner(&w, p.area) == UMBRIA)
    );
}
