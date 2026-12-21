use versalis::{
    camp::{BATCH, Kind::*, Task::*, count},
    game::{Command::*, Game, Mission::*},
    geo::World,
};

fn campaign() -> (World, Game, usize, usize) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, 11);
    let (a, b) = (w.id("RM"), w.id("RI"));
    (w, g, a, b)
}

#[test]
fn legacy_infantry_and_in_flight_orders_survive_upgrade() {
    let (w, mut g, a, b) = campaign();
    g.apply(
        &w,
        Send {
            from: a,
            to: b,
            kind: Transfer,
            men: 1375,
        },
    )
    .unwrap();
    let mut save = serde_json::to_value(&g).unwrap();
    save["version"] = 1.into();
    save.as_object_mut().unwrap().remove("camps");
    save.as_object_mut().unwrap().remove("levels");
    save["orders"][0].as_object_mut().unwrap().remove("army");
    let mut restored: Game = serde_json::from_value(save).unwrap();
    restored.migrate(&w).unwrap();
    restored.migrate(&w).unwrap();
    assert_eq!(restored, g);
    restored.apply(&w, Next).unwrap();
    assert_eq!(restored.camps[b].army, [4975, 0, 0]);
}

#[test]
fn queues_advance_together_and_workers_keep_fractional_progress() {
    let (w, mut g, a, _) = campaign();
    let before = g.clone();
    for task in [Build(3, Foundry), Train(0), Train(0), Train(1), Hire] {
        g.apply(&w, Queue(a, task)).unwrap()
    }
    assert_eq!(before.provinces, g.provinces);
    assert_eq!(before.income(g.region), g.income(g.region));
    g.tick(&w, 17);
    assert_eq!(g.camps[a].stores[0] % 5, 1);
    g.apply(&w, Assign(a, 3, true)).unwrap();
    assert_eq!(g.camps[a].eta(0), 78);
    assert_eq!(g.camps[a].eta(2), 103);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[a].workers, 13);
    assert_eq!(g.camps[a].army, [8400 + BATCH[0], 0, 0]);
    let mut replay: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    replay.migrate(&w).unwrap();
    for _ in 0..1440 {
        replay.tick(&w, 1)
    }
    g.tick(&w, 1440);
    assert_eq!(replay, g);
    assert_eq!(g.camps[a].army, [8400 + 2 * BATCH[0], BATCH[1], 0]);
    assert!(g.camps[a].queue.is_empty());
    assert_eq!(g.camps[a].slot(Foundry), Some(3));
}

#[test]
fn a_stale_cancel_does_not_refund_the_next_job() {
    let (w, mut g, a, _) = campaign();
    g.apply(&w, Queue(a, Train(0))).unwrap();
    g.apply(&w, Queue(a, Train(0))).unwrap();
    let stale = g.camps[a].queue[0].id;
    g.apply(&w, Next).unwrap();
    let before = g.clone();
    assert!(g.apply(&w, CancelJob(a, stale)).is_err());
    assert_eq!(g, before);
    let job = g.camps[a].queue[0].clone();
    g.apply(&w, CancelJob(a, job.id)).unwrap();
    assert_eq!(g.regions[11].gold, before.regions[11].gold + job.price.0);
    assert_eq!(
        g.camps[a].stores[0],
        before.camps[a].stores[0] + 5 * job.price.1
    );
    assert!(g.camps[a].queue.is_empty());
}

#[test]
fn construction_blocks_duplicates_and_requires_a_builder() {
    let (w, mut g, a, b) = campaign();
    g.apply(&w, Queue(b, Build(2, Barracks))).unwrap();
    for _ in 0..2 {
        g.apply(&w, Assign(b, 3, false)).unwrap()
    }
    let before = g.clone();
    for cmd in [
        Assign(b, 3, false),
        Assign(b, 8, true),
        Queue(b, Build(1, Barracks)),
        Queue(b, Build(2, Stable)),
        Queue(b, Train(2)),
        Queue(b, Build(7, Castle)),
        Queue(a, Research(usize::MAX)),
        Queue(w.id("TR"), Hire),
        ClearPlot(b, 2),
        Queue(usize::MAX, Hire),
    ] {
        assert!(g.apply(&w, cmd).is_err());
        assert_eq!(g, before)
    }
    g.apply(&w, Next).unwrap();
    g.apply(&w, Queue(b, Improve(2))).unwrap();
    g.apply(&w, Next).unwrap();
    g.apply(&w, Queue(b, Train(2))).unwrap();
    assert_eq!(g.camps[b].next(), Some(30));
    assert!(g.apply(&w, ClearPlot(b, 2)).is_err());
}

#[test]
fn research_is_regional_and_cannot_be_duplicated_or_exceed_level_three() {
    let (w, mut g, a, b) = campaign();
    let base = g.defense_at(b, [0; 3]);
    g.apply(&w, Queue(b, Build(2, Barracks))).unwrap();
    g.apply(&w, Next).unwrap();
    for level in [2, 3] {
        g.apply(&w, Queue(a, Research(0))).unwrap();
        let before = g.clone();
        assert!(g.apply(&w, Queue(b, Research(2))).is_err());
        assert_eq!(g, before);
        g.apply(&w, Next).unwrap();
        assert_eq!(g.levels[11][0], level);
        assert_eq!(g.levels[9][0], 1);
    }
    assert!(g.apply(&w, Queue(a, Research(0))).is_err());
    assert_eq!(g.defense_at(b, [0; 3]), base * 3 / 2);
}

#[test]
fn fortified_battle_matches_the_preview_and_preserves_surviving_types() {
    let (w, mut g, _, from) = campaign();
    // The preview leaves out watchtowers, so this battle has none.
    g.works = Default::default();
    let to = w.id("TR");
    g.apply(&w, Switch(9)).unwrap();
    let base = g.defense_at(to, [0; 3]);
    g.apply(&w, Queue(to, Build(0, Tower))).unwrap();
    assert_eq!(g.defense_at(to, [0; 3]), base);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.defense_at(to, [0; 3]), base + 450);
    g.apply(&w, Queue(to, Build(1, Castle))).unwrap();
    g.apply(&w, Next).unwrap();
    g.apply(&w, Switch(11)).unwrap();
    g.set_army(from, [4200, 500, 200]);
    assert_eq!(g.defense_at(to, [0, 0, 200]), base + 1650 - 800);
    let force = g.suggested_force(from, to).unwrap();
    assert!(count(force) < g.provinces[from].troops);
    let result = g.battle(11, to, force);
    assert!(result.won());
    g.apply(
        &w,
        March {
            from,
            to,
            kind: Attack,
            army: force,
            trespass: false,
        },
    )
    .unwrap();
    // The column reaches Terni, wins the battle, then occupies it area by area.
    g.apply(&w, Next).unwrap();
    assert!(g.sieges[0].fighting);
    while !g.sieges.is_empty() {
        g.apply(&w, Next).unwrap();
    }
    assert!(g.owns(to));
    assert_eq!(g.camps[to].army, result.survivors);
    assert!(result.survivors.iter().all(|&v| v > 0));
    assert_eq!(count(result.survivors), g.provinces[to].troops);
}
