use versalis::{
    camp::count,
    game::{Command, Game, Mission, SAVE_VERSION},
    geo::World,
    network::RoadOrder,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;

fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    g.set_army(w.id("RM"), [10, 4, 2, 0, 0]);
    g.set_army(w.id("RI"), [10, 0, 0, 0, 0]);
    (w, g)
}
fn reload(g: &Game, w: &World) -> Game {
    let mut g: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    g.migrate(w).unwrap();
    g
}
fn march(from: usize, to: usize, army: [u32; 5], attack: bool) -> Command {
    Command::Junction(RoadOrder::March {
        from,
        to,
        army,
        attack,
        trespass: false,
    })
}
/// Where a column is on the map, as minutes of road from the stop behind it.
fn position(w: &World, g: &Game, id: u32) -> ([usize; 2], f32) {
    let ([a, b], f) = g.order(id).unwrap().leg(g.now).unwrap();
    let minutes = w.road(a, b).unwrap().minutes() as f32;
    if a < b {
        ([a, b], f * minutes)
    } else {
        ([b, a], (1. - f) * minutes)
    }
}
fn same_place(w: &World, before: ([usize; 2], f32), g: &Game, id: u32) {
    let after = position(w, g, id);
    assert_eq!(before.0, after.0);
    assert!((before.1 - after.1).abs() < 2., "{before:?} {after:?}");
}
/// A long march inside Lazio, stopped halfway along its second road.
fn halfway(w: &World, g: &mut Game) -> u32 {
    let (a, b) = (w.depot(w.id("LT")), w.depot(w.id("VT")));
    g.set_army(w.id("LT"), [3, 1, 0, 0, 0]);
    g.apply(w, march(a, b, [3, 1, 0, 0, 0], false)).unwrap();
    let o = g.orders[0].clone();
    let t = o.trip.as_ref().unwrap();
    assert!(t.stops.len() > 4);
    let share = (t.elapsed[1] + t.elapsed[2]) as f32 / 2. / *t.elapsed.last().unwrap() as f32;
    g.tick(w, ((o.end - o.start) as f32 * share) as i64);
    o.id
}

#[test]
fn a_new_march_can_be_undone() {
    let (w, mut g) = setup();
    let (rm, tr) = (w.id("RM"), w.id("TR"));
    let (army, gold) = (g.camps[rm].army, g.regions[LAZIO].gold);
    g.apply(&w, march(w.depot(rm), w.depot(tr), [5, 2, 1, 0, 0], true))
        .unwrap();
    assert!(g.regions[LAZIO].gold < gold);
    let id = g.orders[0].id;
    assert_ne!(id, 0);
    g.tick(&w, 10);
    g.apply(&w, Command::Halt(id)).unwrap();
    assert!(g.orders.is_empty());
    assert_eq!(g.camps[rm].army, army);
    assert_eq!(g.regions[LAZIO].gold, gold);
    assert!(g.apply(&w, Command::Halt(id)).is_err());
    reload(&g, &w);
}

#[test]
fn a_column_halts_at_the_nearest_intersection_it_holds() {
    let (w, mut g) = setup();
    let id = halfway(&w, &mut g);
    let before = position(&w, &g, id);
    let stops = g.order(id).unwrap().trip.clone().unwrap().stops;
    let i = g
        .order(id)
        .unwrap()
        .trip
        .as_ref()
        .unwrap()
        .leg_at(g.order(id).unwrap().progress(g.now))
        .0;
    // Another government's player has no say in it.
    g.region = UMBRIA;
    assert!(g.apply(&w, Command::Halt(id)).is_err());
    g.region = LAZIO;
    g.apply(&w, Command::Halt(id)).unwrap();
    let mut g = reload(&g, &w);
    same_place(&w, before, &g, id);
    let o = g.order(id).unwrap().clone();
    let stop = *o.trip.as_ref().unwrap().stops.last().unwrap();
    assert!([stops[i], stops[i + 1]].contains(&stop));
    assert_eq!(o.kind, Mission::Transfer);
    g.tick(&w, o.end - g.now);
    assert!(g.orders.is_empty());
    assert_eq!(g.at_node(&w, stop), [3, 1, 0, 0, 0]);
    // The troops can march on from there.
    g.apply(&w, march(stop, w.depot(w.id("RM")), [3, 1, 0, 0, 0], false))
        .unwrap();
}

#[test]
fn a_column_changes_course_from_where_it_is() {
    let (w, mut g) = setup();
    let id = halfway(&w, &mut g);
    let to = w.depot(w.id("RI"));
    let redirect = |to, attack| Command::Redirect {
        id,
        to,
        attack,
        trespass: false,
    };
    let before = position(&w, &g, id);
    g.apply(&w, redirect(to, false)).unwrap();
    same_place(&w, before, &g, id);
    assert!(g.apply(&w, redirect(to, false)).is_err());
    // It can also turn back, then attack.
    let before = position(&w, &g, id);
    g.apply(&w, redirect(w.depot(w.id("LT")), false)).unwrap();
    same_place(&w, before, &g, id);
    let gold = g.regions[LAZIO].gold;
    let tr = w.id("TR");
    assert!(g.apply(&w, redirect(w.depot(tr), false)).is_err());
    let before = position(&w, &g, id);
    g.apply(&w, redirect(w.depot(tr), true)).unwrap();
    same_place(&w, before, &g, id);
    assert!(g.regions[LAZIO].gold < gold && g.diplomacy.at_war(LAZIO, UMBRIA));
    let mut g = reload(&g, &w);
    let o = g.order(id).unwrap().clone();
    assert_eq!((o.kind, o.to), (Mission::Attack, tr));
    let last = *o.trip.as_ref().unwrap().stops.last().unwrap();
    assert_eq!(w.areas[last].province, tr);
    // Choosing another target needs no second payment.
    let gold = g.regions[LAZIO].gold;
    g.apply(&w, redirect(w.depot(w.id("PG")), true)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, gold);
    g.apply(&w, redirect(w.depot(tr), true)).unwrap();
    g.set_army(tr, [0; 5]);
    g.tick(&w, g.order(id).unwrap().end - g.now);
    assert_eq!(g.sieges[0].province, tr);
}

#[test]
fn a_column_stops_in_enemy_land_too() {
    let (w, mut g) = setup();
    let (ri, pg) = (w.id("RI"), w.id("PG"));
    let deep = *w.places[pg]
        .areas
        .iter()
        .filter(|&&a| w.junction(a))
        .max_by_key(|&&a| g.road_route(&w, w.depot(ri), a, true).0.km)
        .unwrap();
    g.apply(&w, march(w.depot(ri), deep, [5, 0, 0, 0, 0], true))
        .unwrap();
    let o = g.orders[0].clone();
    let t = o.trip.as_ref().unwrap();
    // Just before the target, deep in Umbria.
    g.tick(&w, o.end - o.start - 1);
    assert_eq!(g.area_owner(&w, t.stops[t.stops.len() - 2]), UMBRIA);
    g.apply(&w, Command::Halt(o.id)).unwrap();
    let mut g = reload(&g, &w);
    let halt = g.order(o.id).unwrap().clone();
    let stop = *halt.trip.as_ref().unwrap().stops.last().unwrap();
    // The nearest intersection or city, whoever holds it. Nobody is attacked there.
    assert!(t.stops.contains(&stop) && halt.kind == Mission::Transfer);
    g.tick(&w, halt.end - g.now);
    assert!(g.sieges.is_empty() && g.orders.is_empty());
    assert_eq!(g.military_owner(&w, stop), UMBRIA);
    assert_eq!(g.troops_of(&w, stop, LAZIO)[0], 5);
}

#[test]
fn every_idle_army_gathers_at_one_place() {
    let (w, mut g) = setup();
    let rm = w.id("RM");
    let total: u32 = (0..w.places.len())
        .filter(|&i| g.owns(i))
        .map(|i| g.provinces[i].troops)
        .sum();
    assert!(g.apply(&w, Command::Gather(w.depot(w.id("TR")))).is_err());
    g.apply(&w, Command::Gather(w.depot(rm))).unwrap();
    assert!(g.orders.len() >= 3 && g.orders.iter().all(|o| o.to == rm));
    let mut g = reload(&g, &w);
    g.tick(&w, 1440);
    assert_eq!(g.provinces[rm].troops, total);
    assert!(g.apply(&w, Command::Gather(w.depot(rm))).is_err());
}

#[test]
fn a_siege_can_be_lifted() {
    let (w, mut g) = setup();
    let (ri, aq) = (w.id("RI"), w.id("AQ"));
    g.set_army(aq, [0; 5]);
    let total = g.provinces[ri].troops;
    g.apply(&w, march(w.depot(ri), w.depot(aq), [4, 0, 0, 0, 0], true))
        .unwrap();
    g.tick(&w, g.orders[0].end - g.now);
    assert_eq!(g.sieges.len(), 1);
    assert!(g.apply(&w, Command::LiftSiege(ri)).is_err());
    g.region = UMBRIA;
    assert!(g.apply(&w, Command::LiftSiege(aq)).is_err());
    g.region = LAZIO;
    g.apply(&w, Command::LiftSiege(aq)).unwrap();
    assert!(g.sieges.is_empty());
    let mut g = reload(&g, &w);
    let o = g.orders[0].clone();
    assert_eq!((o.region, o.from, count(o.army)), (LAZIO, aq, 4));
    g.tick(&w, o.end - g.now);
    assert!(g.provinces[o.to].owner == LAZIO && !g.owns(aq));
    if o.to == ri {
        assert_eq!(g.provinces[ri].troops, total)
    }
}

#[test]
fn envoys_and_workers_come_back() {
    let (w, mut g) = setup();
    let (rm, tr, ri) = (w.id("RM"), w.id("TR"), w.id("RI"));
    let mission = Command::Send {
        from: rm,
        to: tr,
        kind: Mission::Diplomacy,
        men: 0,
    };
    let funds = (g.regions[LAZIO].gold, g.regions[LAZIO].power);
    g.apply(&w, mission.clone()).unwrap();
    g.apply(&w, Command::Halt(g.orders[0].id)).unwrap();
    assert_eq!(funds, (g.regions[LAZIO].gold, g.regions[LAZIO].power));
    // Later the envoys return, but what they spent is gone.
    g.apply(&w, mission).unwrap();
    let left = g.regions[LAZIO].clone();
    g.tick(&w, 40);
    let influence = g.provinces[tr].influence;
    g.apply(&w, Command::Halt(g.orders[0].id)).unwrap();
    assert!(g.orders.is_empty() && g.regions[LAZIO] == left);
    g.tick(&w, 600);
    assert_eq!(g.provinces[tr].influence, influence);

    g.camps[rm].assigned = [0; 4];
    let workers = g.camps[rm].workers;
    g.apply(
        &w,
        Command::Workers {
            from: rm,
            to: ri,
            source: 5,
            role: 5,
            amount: 1,
        },
    )
    .unwrap();
    g.tick(&w, 20);
    let end = g.parties[0].end;
    let recall = Command::Recall {
        from: rm,
        to: ri,
        end,
    };
    g.apply(&w, recall.clone()).unwrap();
    assert!(g.apply(&w, recall).is_err());
    let mut g = reload(&g, &w);
    assert_eq!(g.parties[0].end - g.now, 20);
    g.tick(&w, 20);
    assert_eq!(g.camps[rm].workers, workers);
}

#[test]
fn saves_without_order_numbers_still_load() {
    let (w, mut g) = setup();
    halfway(&w, &mut g);
    g.apply(
        &w,
        march(
            w.depot(w.id("RM")),
            w.depot(w.id("RI")),
            [1, 0, 0, 0, 0],
            false,
        ),
    )
    .unwrap();
    let mut save = serde_json::to_value(&g).unwrap();
    assert_eq!(save["version"], SAVE_VERSION);
    for o in save["orders"].as_array_mut().unwrap() {
        o.as_object_mut().unwrap().remove("id");
    }
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    let ids: Vec<_> = old.orders.iter().map(|o| o.id).collect();
    assert!(ids[0] != 0 && ids[1] != 0 && ids[0] != ids[1]);
    old.apply(&w, Command::Halt(ids[0])).unwrap();
}
