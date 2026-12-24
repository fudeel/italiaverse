use versalis::{
    camp::{BATCH, Kind, Task, count},
    game::{Command::*, Game, MAX_MEN, Mission::*},
    geo::World,
};

fn campaign() -> (World, Game, usize, usize) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, 11);
    let (a, b) = (w.id("RM"), w.id("RI"));
    (w, g, a, b)
}

#[test]
fn rally_dispatches_the_trained_type_after_switching_and_reloading() {
    let (w, mut g, from, to) = campaign();
    let cavalry = g.camps[from].slot(Kind::Stable).unwrap();
    g.apply(&w, Rally(from, Some(to))).unwrap();
    g.apply(&w, Queue(from, Task::Train(cavalry))).unwrap();
    g.apply(&w, Switch(9)).unwrap();
    let before = g.camps[from].army;
    let arrival = g.next_event().unwrap();
    g.tick(&w, arrival - 1);
    assert!(g.orders.is_empty());
    let mut g: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    g.migrate(&w).unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[from].army, before);
    assert_eq!(g.orders.len(), 1);
    let order = &g.orders[0];
    assert_eq!(
        (order.region, order.from, order.to, order.kind),
        (11, from, to, Transfer)
    );
    assert_eq!(order.army, [0, BATCH[1], 0, 0, 0]);
    assert_eq!(order.start, g.now);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[to].army, [1, 1 + BATCH[1], 1, 0, 0]);
    assert_eq!(g.provinces[to].troops, count(g.camps[to].army));
}

#[test]
fn reject_hostile_distant_and_invalid_destinations_and_clear_captured_routes() {
    let (w, mut g, from, to) = campaign();
    let old = g.clone();
    for (a, b) in [
        (from, from),
        (from, w.id("TR")),
        (from, usize::MAX),
        (usize::MAX, to),
        (w.id("VT"), w.id("LT")),
        (w.id("TR"), to),
    ] {
        assert!(g.apply(&w, Rally(a, Some(b))).is_err());
        assert_eq!(g, old);
    }
    g.apply(&w, Rally(from, Some(to))).unwrap();
    g.apply(&w, Rally(to, Some(from))).unwrap();
    g.apply(&w, Queue(from, Task::Train(0))).unwrap();
    g.change_owner(to, 9);
    assert_eq!(g.camps[from].rally, None);
    assert_eq!(g.camps[to].rally, None);
    g.apply(&w, Next).unwrap();
    assert!(g.orders.is_empty());
    assert_eq!(
        g.provinces[from].troops,
        old.provinces[from].troops + BATCH[0]
    );
}

#[test]
fn simultaneous_queues_cannot_displace_garrison_or_reserve_the_same_space() {
    let (w, mut g, from, to) = campaign();
    g.set_army(to, [MAX_MEN - BATCH[0], 0, 0, 0, 0]);
    g.apply(&w, Rally(from, Some(to))).unwrap();
    g.apply(&w, Queue(from, Task::Train(0))).unwrap();
    g.apply(&w, Queue(from, Task::Train(0))).unwrap();
    let original = g.provinces[from].troops;
    g.apply(&w, Next).unwrap();
    assert_eq!(g.room(to), 0);
    let before = g.clone();
    assert!(
        g.apply(
            &w,
            Send {
                from,
                to,
                kind: Transfer,
                men: 1
            }
        )
        .is_err()
    );
    assert_eq!(g, before);
    g.tick(&w, 1440);
    assert_eq!(g.provinces[from].troops, original + BATCH[0]);
    assert_eq!(g.provinces[to].troops, MAX_MEN);
}

#[test]
fn cancelling_rally_leaves_the_queue_and_the_economy_untouched() {
    let (w, mut g, from, to) = campaign();
    g.apply(&w, Queue(from, Task::Train(0))).unwrap();
    let old = g.clone();
    g.apply(&w, Rally(from, Some(to))).unwrap();
    g.apply(&w, Rally(from, None)).unwrap();
    assert_eq!(g.provinces, old.provinces);
    assert_eq!(g.regions, old.regions);
    assert_eq!(g.camps, old.camps);
    g.apply(&w, Next).unwrap();
    assert!(g.orders.is_empty());
    assert_eq!(g.camps[from].army[0], old.camps[from].army[0] + BATCH[0]);
}
