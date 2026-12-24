use versalis::{
    camp::{Kind, Task},
    field::{IDLE, LOTS, Post, Project},
    game::{Command::*, Game},
    geo::World,
};
fn start() -> (World, Game, usize, usize) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, 11);
    let (a, b) = (w.id("RM"), w.id("RI"));
    // Staff two full crews for the split and reassignment scenarios.
    for i in [a, b] {
        g.camps[i].workers = 12;
        g.camps[i].assigned = [3, 3, 2, 3];
    }
    (w, g, a, b)
}
#[test]
fn old_campaign_has_no_phantom_assignments() {
    let (w, mut g, a, _) = start();
    let mut j = serde_json::to_value(&g).unwrap();
    j["version"] = 2.into();
    j.as_object_mut().unwrap().remove("parties");
    for p in j["provinces"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("civic");
    }
    for c in j["camps"].as_array_mut().unwrap() {
        for k in ["post", "fishing"] {
            c.as_object_mut().unwrap().remove(k);
        }
    }
    let mut restored: Game = serde_json::from_value(j).unwrap();
    restored.migrate(&w).unwrap();
    assert_eq!(restored, g);
    restored.tick(&w, 1440);
    g.tick(&w, 1440);
    assert_eq!(restored, g);
    assert_eq!(restored.camps[a].idle(), 1);
}
#[test]
fn split_groups_produce_only_at_current_job() {
    let (w, mut g, a, _) = start();
    let stores = g.camps[a].stores;
    g.apply(
        &w,
        Workers {
            from: a,
            to: a,
            source: 0,
            role: 4,
            amount: 2,
        },
    )
    .unwrap();
    g.tick(&w, 60);
    assert_eq!(g.camps[a].stores[0] - stores[0], 60 * (3 + 1 + 4));
    assert_eq!(g.camps[a].idle(), 1);
    g.reassign(&w, a, a, 4, IDLE, 1).unwrap();
    g.reassign(&w, a, a, IDLE, 2, 2).unwrap();
    assert_eq!(g.camps[a].idle(), 0);
    assert_eq!(g.camps[a].assigned, [1, 3, 4, 3]);
    g.tick(&w, 60);
    assert_eq!(g.camps[a].stores[2] - stores[2], 60 * (2 + 2 + 2 + 4));
}
#[test]
fn invalid_worker_orders_and_last_builders_are_rejected_without_mutation() {
    let (w, mut g, a, b) = start();
    g.apply(&w, Queue(a, Task::Build(2, Kind::Tower))).unwrap();
    let before = g.clone();
    for (from, to, r, t, n) in [
        (a, a, 3, 0, 3),
        (a, b, 3, IDLE, 3),
        (a, b, 0, IDLE, 0),
        (a, b, 0, IDLE, u32::MAX),
        (a, b, 0, 1, 1),
        (a, a, 0, 8, 2),
        (a, a, 99, 1, 1),
        (a, w.id("TR"), 0, IDLE, 1),
        (a, 999, 1, IDLE, 1),
        (999, b, 1, IDLE, 1),
    ] {
        assert!(g.reassign(&w, from, to, r, t, n).is_err());
        assert_eq!(g, before)
    }
    g.reassign(&w, a, a, 0, 4, 3).unwrap();
    assert!(g.reassign(&w, a, a, 1, 4, 1).is_err());
}
#[test]
fn travel_reserves_capacity_survives_reload_and_produces_nothing_until_reassigned() {
    let (w, mut g, a, b) = start();
    g.camps[b].workers = 21;
    g.reassign(&w, a, b, 1, IDLE, 3).unwrap();
    assert_eq!(g.worker_room(b), 0);
    assert!(g.apply(&w, Queue(b, Task::Hire)).is_err());
    let dt = g.parties[0].end - g.now;
    assert_eq!(g.next_event(), Some(dt));
    let stock = g.camps[a].stores;
    let mut loaded: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    loaded.migrate(&w).unwrap();
    for _ in 0..dt {
        loaded.tick(&w, 1)
    }
    g.apply(&w, Next).unwrap();
    assert_eq!(g, loaded);
    assert_eq!(g.camps[b].workers, 24);
    assert_eq!(g.camps[b].idle(), 13);
    assert_eq!(stock[1] + dt * 3, g.camps[a].stores[1]);
}
#[test]
fn a_captured_destination_sends_workers_home() {
    let (w, mut g, a, b) = start();
    g.reassign(&w, a, b, 1, IDLE, 3).unwrap();
    g.change_owner(b, 2);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[a].workers, 12);
    assert_eq!(g.camps[b].workers, 12);
    assert_eq!(g.camps[a].idle(), 4);
}
#[test]
fn civic_projects_have_costs_timers_and_daily_limits() {
    let (w, mut g, a, b) = start();
    let gold = g.regions[11].gold;
    let target = g.provinces[a].target();
    for k in [Project::Water, Project::Market, Project::Relief] {
        g.apply(&w, Civic(a, k)).unwrap();
        assert!(g.apply(&w, Civic(a, k)).is_err())
    }
    assert_eq!(g.regions[11].gold, gold - 660);
    assert_eq!(g.provinces[a].happiness, 86);
    g.reassign(&w, a, b, 1, IDLE, 1).unwrap();
    let mut stepped = g.clone();
    for _ in 0..1440 {
        stepped.tick(&w, 1)
    }
    g.tick(&w, 480);
    assert_eq!(g.provinces[a].target(), target + 8);
    assert!(!g.provinces[a].civic.market);
    g.tick(&w, 240);
    assert!(g.provinces[a].civic.market);
    assert_eq!(g.provinces[a].wealth, 90);
    g.tick(&w, 720);
    assert_eq!(stepped, g);
    g.apply(&w, Civic(a, Project::Relief)).unwrap();
}
#[test]
fn a_post_is_part_of_the_garrison_and_only_gains_cover_near_a_fort() {
    let (w, mut g, a, _) = start();
    g.apply(&w, Queue(a, Task::Build(2, Kind::Tower))).unwrap();
    g.apply(&w, Next).unwrap();
    g.set_army(a, [6, 0, 0, 0, 0]);
    let baseline = g.defense_at(a, [0; 5]);
    let (x, y) = LOTS[2];
    let mut p = Post {
        army: [3, 0, 0, 0, 0],
        x: x + 7,
        y,
    };
    g.apply(&w, Deploy(a, Some(p))).unwrap();
    assert_eq!(g.defense_at(a, [0; 5]), baseline + 3);
    p.x = 15;
    g.apply(&w, Deploy(a, Some(p))).unwrap();
    assert_eq!(g.defense_at(a, [0; 5]), baseline);
    p.army = [0, 1, 0, 0, 0];
    assert!(g.apply(&w, Deploy(a, Some(p))).is_err());
    g.set_army(a, [1, 0, 0, 0, 0]);
    assert_eq!(g.camps[a].post.unwrap().army, [1, 0, 0, 0, 0]);
    g.change_owner(a, 4);
    assert!(g.camps[a].post.is_none())
}
