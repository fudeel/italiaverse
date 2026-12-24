use versalis::{
    camp::{Building, Kind, Task},
    catalog::TREE,
    field::Project,
    game::{Command::*, Game},
    geo::World,
    network::RoadOrder,
    steward::{Estate, Holdings, Order, Parcel},
};
const LAZIO: usize = 11;
const TOSCANA: usize = 8;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
/// Every order has to leave a save the host can load, and one that keeps running.
fn sound(g: &Game, w: &World) -> Game {
    let mut v: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
    v.migrate(w).unwrap();
    v.apply(w, Advance(3000)).unwrap();
    v.migrate(w).unwrap();
    v
}

#[test]
fn a_region_takes_exact_reserves_levels_and_research() {
    let (w, mut g) = campaign();
    let mut h = g.holdings(TOSCANA);
    (h.gold, h.power, h.tokens) = (9_000, 400, 77);
    h.reserve[3] = 5_000;
    h.levels = [3, 2, 1];
    h.research = vec!["engineering".into(), "fortification".into()];
    g.apply(&w, Steward(Order::Region(TOSCANA, h.clone())))
        .unwrap();
    assert_eq!(g.holdings(TOSCANA), h);
    let d = &g.network.regions[TOSCANA];
    assert!(d.level() >= 2);
    assert!(d.check("bunker").is_ok());
    // Taking a project back lowers the level again, and only the owner hears of it.
    let e = g.log.first().unwrap();
    assert!(e.visible(TOSCANA) && e.notifies(TOSCANA) && !e.visible(LAZIO));
    h.research.clear();
    g.apply(&w, Steward(Order::Region(TOSCANA, h.clone())))
        .unwrap();
    assert_eq!(g.network.regions[TOSCANA].invested, 0);
    assert_eq!(g.region, LAZIO);
    sound(&g, &w);

    let before = g.clone();
    let mut bad = vec![];
    let changes: [fn(&mut Holdings); 6] = [
        |h| h.gold = -1,
        |h| h.tokens = 1_000_001,
        |h| h.reserve[7] = -5,
        |h| h.levels[1] = 4,
        |h| h.research = vec!["fortification".into()],
        |h| h.research = vec!["teleport".into()],
    ];
    for change in changes {
        let mut wrong = h.clone();
        change(&mut wrong);
        bad.push(wrong);
    }
    for wrong in bad {
        assert!(g.apply(&w, Steward(Order::Region(TOSCANA, wrong))).is_err());
    }
    assert_eq!(g, before);
    let all: Vec<_> = TREE.iter().map(|t| t.id.clone()).collect();
    h.research = all.clone();
    g.apply(&w, Steward(Order::Region(TOSCANA, h))).unwrap();
    assert_eq!(g.network.regions[TOSCANA].completed, all);
    sound(&g, &w);
}

#[test]
fn a_province_takes_troops_buildings_services_and_a_new_owner() {
    let (w, mut g) = campaign();
    let i = w.id("LI");
    let mut e = g.estate(&w, i);
    // Saving a form without changes leaves everything where it was.
    let before = g.clone();
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert_eq!((&g.camps, &g.provinces), (&before.camps, &before.provinces));
    assert_eq!((&g.harbors, &g.network), (&before.harbors, &before.network));

    e.army = [30, 4, 3, 2, 1];
    (e.workers, e.population, e.happiness) = (24, 9, 93);
    e.stores = [9999, 5000, 0];
    e.plots[4] = Some(Building {
        kind: Kind::Castle,
        level: 3,
    });
    e.plots[5] = Some(Building {
        kind: Kind::Tower,
        level: 1,
    });
    (e.market, e.water, e.warehouse, e.trucks) = (true, true, true, 10);
    (e.port, e.ships) = (true, 5);
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert_eq!(g.estate(&w, i), e);
    assert_eq!(g.provinces[i].troops, 40);
    sound(&g, &w);

    e.owner = LAZIO;
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert!(g.owns(i));
    assert_eq!(g.estate(&w, i), e);
    // Fewer workers leave the crews in proportion, and an empty town keeps running.
    e.workers = 0;
    (e.port, e.ships, e.warehouse, e.trucks) = (false, 0, false, 0);
    e.plots = [None; 6];
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert_eq!(g.estate(&w, i), e);
    sound(&g, &w);

    let before = g.clone();
    let changes: [fn(&mut Estate); 10] = [
        |e| e.owner = 20,
        |e| e.taxes = 101,
        |e| e.population = 11,
        |e| e.workers = 25,
        |e| e.trucks = 1,
        |e| e.ships = 1,
        |e| e.stores[0] = 10_000,
        |e| e.army[0] = u32::MAX,
        |e| {
            e.plots[0] = Some(Building {
                kind: Kind::Castle,
                level: 4,
            })
        },
        |e| {
            e.plots = [Some(Building {
                kind: Kind::Foundry,
                level: 1,
            }); 6]
        },
    ];
    for change in changes {
        let mut wrong = e.clone();
        change(&mut wrong);
        assert!(g.apply(&w, Steward(Order::Province(i, wrong))).is_err());
        assert_eq!(g, before);
    }
    let inland = w.id("SI");
    let mut e = g.estate(&w, inland);
    e.port = true;
    assert!(g.apply(&w, Steward(Order::Province(inland, e))).is_err());
}

#[test]
fn works_that_no_longer_fit_are_paid_back() {
    let (w, mut g) = campaign();
    let i = w.id("RM");
    let depot = w.depot(i);
    let mut h = g.holdings(LAZIO);
    h.gold = 10_000;
    h.reserve = [500; 8];
    g.apply(&w, Steward(Order::Region(LAZIO, h))).unwrap();
    let mut e = g.estate(&w, i);
    e.stores = [5000; 3];
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    let rich = g.regions[LAZIO].gold;
    g.apply(&w, Queue(i, Task::Train(0))).unwrap();
    g.apply(&w, Queue(i, Task::Build(3, Kind::Tower))).unwrap();
    g.apply(&w, Civic(i, Project::Market)).unwrap();
    g.apply(&w, Junction(RoadOrder::Build(depot, "warehouse".into())))
        .unwrap();
    assert!(g.regions[LAZIO].gold < rich);
    // An edit of something else leaves all four orders alone.
    let mut e = g.estate(&w, i);
    e.happiness = 100;
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert_eq!(g.camps[i].queue.len(), 2);
    assert!(g.provinces[i].civic.market_end.is_some());
    assert!(g.network.nodes[&depot].job.is_some());
    e.plots[0] = None;
    e.plots[3] = Some(Building {
        kind: Kind::Tower,
        level: 2,
    });
    (e.market, e.warehouse, e.trucks) = (true, true, 1);
    g.apply(&w, Steward(Order::Province(i, e.clone()))).unwrap();
    assert!(g.camps[i].queue.is_empty());
    assert_eq!(g.regions[LAZIO].gold, rich);
    assert_eq!(g.estate(&w, i).plots, e.plots);
    sound(&g, &w);
}

#[test]
fn gifts_and_notices_reach_only_their_governments() {
    let (w, mut g) = campaign();
    let before = [g.holdings(LAZIO), g.holdings(TOSCANA), g.holdings(3)];
    let parcel = Parcel {
        gold: 500,
        tokens: 10,
        goods: [120, 0, 0, 40, 0, 0, 0, 0],
        ..Default::default()
    };
    g.apply(&w, Steward(Order::Gift(vec![LAZIO, TOSCANA], parcel)))
        .unwrap();
    for (r, old) in [(LAZIO, &before[0]), (TOSCANA, &before[1])] {
        let now = g.holdings(r);
        assert_eq!(now.gold, old.gold + 500);
        assert_eq!(now.tokens, old.tokens + 10);
        assert_eq!(now.reserve[3], old.reserve[3] + 40);
        assert!(g.log.first().unwrap().notifies(r));
    }
    assert_eq!(g.holdings(3), before[2]);
    assert!(!g.log.first().unwrap().visible(3));
    assert!(
        g.log
            .first()
            .unwrap()
            .message
            .contains("+500 gold, +10 tokens")
    );
    let notice = |s: &str| Steward(Order::Notice(vec![3], s.into()));
    g.apply(&w, notice("Tonight's update adds \"ports\""))
        .unwrap();
    assert_eq!(
        g.log.first().unwrap().message,
        "Administrator · Tonight’s update adds ”ports”"
    );
    for bad in ["", "   ", "<b>hello</b>", "a & b", &"x".repeat(241)] {
        assert!(g.apply(&w, notice(bad)).is_err());
    }
    let nothing = Steward(Order::Gift(vec![LAZIO], Parcel::default()));
    assert!(g.apply(&w, nothing).is_err());
    let negative = Parcel {
        gold: -5,
        ..Default::default()
    };
    assert!(
        g.apply(&w, Steward(Order::Gift(vec![LAZIO], negative)))
            .is_err()
    );
    sound(&g, &w);
}
