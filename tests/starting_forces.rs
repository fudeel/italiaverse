use versalis::{
    camp::{Camp, Force, Kind, Task, count},
    game::{Command::*, Game, Mission, Scale},
    geo::{CAPITALS, REGIONS, World},
    weather::Weather,
};

fn world() -> World {
    World::new(include_str!("../data/italy.topo.json"))
}

#[test]
fn all_regions_share_one_roster_and_every_province_gets_a_garrison() {
    let w = world();
    let mut g = Game::new(&w, 11);
    assert_eq!(g.scale, Scale::Units);
    for (r, name) in REGIONS.iter().enumerate() {
        let home = w.id(CAPITALS[r]);
        let mut totals = [0; 3];
        let mut workers = 0;
        let towns: Vec<_> = g
            .provinces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.owner == r)
            .collect();
        let n = towns.len() as u32;
        for (i, p) in towns {
            let c = &g.camps[i];
            assert_eq!(count(c.army), p.troops);
            assert!((15 / n..=15_u32.div_ceil(n)).contains(&p.troops), "{name}");
            assert!(p.troops > 0 && c.workers > 0 && c.assigned[3] >= 1);
            assert!((12 / n..=12_u32.div_ceil(n)).contains(&c.workers), "{name}");
            assert_eq!(c.assigned.iter().sum::<u32>() + c.idle(), c.workers);
            let range = if i == home { 7..=10 } else { 2..=5 };
            assert!(range.contains(&p.population), "{name}");
            workers += c.workers;
            for (sum, units) in totals.iter_mut().zip(c.army) {
                assert!((5 / n..=5_u32.div_ceil(n)).contains(&units), "{name}");
                *sum += units;
            }
        }
        assert_eq!(totals, [5, 5, 5], "{name}");
        assert_eq!(workers, 12, "{name}");
        assert_eq!(g.levels[r], [1; 3]);
        assert_eq!(g.camps[home].slot(Kind::Barracks), Some(0));
        g.apply(
            &w,
            Join {
                region: r,
                name: format!("Player {r}"),
            },
        )
        .unwrap();
        assert_eq!(g.home(&w), home);
    }
    assert_eq!(g.camps[w.id("AO")].army, [5, 5, 5, 0, 0]);
    assert_eq!(g.camps[w.id("RM")].army, [1, 1, 1, 0, 0]);
    let before = g.clone();
    assert!(g.apply(&w, Switch(1)).is_err());
    assert!(
        g.apply(
            &w,
            Join {
                region: 1,
                name: "Guest".into()
            }
        )
        .is_err()
    );
    assert_eq!(g, before);
}

#[test]
fn train_one_of_each_type_and_keep_workers_separate() {
    let w = world();
    let mut g = Game::new(&w, 11);
    let i = g.home(&w);
    g.apply(&w, Queue(i, Task::Build(2, Kind::Foundry)))
        .unwrap();
    g.apply(&w, Next).unwrap();
    assert!(g.apply(&w, Queue(i, Task::Train(2))).is_err());
    g.apply(&w, Study("ballistics".into())).unwrap();
    assert!(g.plan(i, Task::Train(2)).is_ok());
    for u in 0..3 {
        let mut expected = g.camps[i].army;
        expected[u] += 1;
        g.apply(&w, Queue(i, Task::Train(u))).unwrap();
        assert_eq!(g.camps[i].reserved(g.scale), 1);
        g.apply(&w, Next).unwrap();
        assert_eq!(g.camps[i].army, expected);
    }
    let before = g.camps[i].workers;
    g.apply(&w, Queue(i, Task::Hire)).unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[i].workers, before + 1);
    assert_eq!(g.provinces[i].troops, 6);
    let after = g.camps.clone();
    g.apply(&w, Switch(1)).unwrap();
    g.apply(&w, Switch(11)).unwrap();
    assert_eq!(g.camps, after);
    g.apply(&w, Reset(1)).unwrap();
    assert_eq!(g, Game::new(&w, 1));
}

#[test]
fn single_units_have_distinct_strength_cost_and_upkeep() {
    let w = world();
    let mut g = Game::new(&w, 11);
    let i = g.home(&w);
    for (army, attack) in [
        ([1, 0, 0, 0, 0], 10),
        ([0, 1, 0, 0, 0], 16),
        ([0, 0, 1, 0, 0], 13),
        ([0, 0, 0, 1, 0], 9),
        ([0, 0, 0, 0, 1], 13),
    ] {
        g.set_army(i, army);
        assert_eq!(
            g.attack_strength(11, army, Force::default(), Weather::Clear),
            attack
        );
        assert_eq!(g.province_upkeep(i), 2);
    }
    assert_eq!(g.scale.mission_cost(Mission::Attack, 1), (55, 0));
    g.set_army(i, [0; 5]);
    assert_eq!(g.province_upkeep(i), 0);
    assert!(g.province_income(i) > 0);
}

#[test]
fn pre_unit_save_keeps_population_and_pending_recruits_until_reset() {
    let w = world();
    let mut g = Game::new(&w, 11);
    let i = g.home(&w);
    g.scale = Scale::Legacy;
    g.camps[i] = Camp::new(8400, true);
    g.provinces[i].troops = 8400;
    g.provinces[i].population = 1_280_000;
    g.apply(&w, Queue(i, Task::Train(0))).unwrap();
    let mut old = serde_json::to_value(&g).unwrap();
    old["version"] = 9.into();
    old.as_object_mut().unwrap().remove("scale");
    let mut restored: Game = serde_json::from_value(old).unwrap();
    restored.migrate(&w).unwrap();
    assert_eq!(restored, g);
    restored.apply(&w, Next).unwrap();
    assert_eq!(restored.provinces[i].troops, 8900);
    assert_eq!(restored.provinces[i].population, 1_280_000);
    restored.apply(&w, Reset(11)).unwrap();
    assert_eq!(restored.scale, Scale::Units);
    assert_eq!(restored.provinces[i].population, 10);
    assert_eq!(restored.camps[i].army, [1, 1, 1, 0, 0]);
}
