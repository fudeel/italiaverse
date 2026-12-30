use versalis::{
    game::{Command::*, Game, Mission::*, Rules},
    geo::{CAPITALS, REGIONS, World},
};
fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, 11);
    (w, g)
}
/// Skip to the arrival, then through every battle and occupation.
fn conclude(w: &World, g: &mut Game) {
    g.apply(w, Next).unwrap();
    while !g.sieges.is_empty() {
        g.apply(w, Next).unwrap();
    }
}

#[test]
fn every_region_is_playable() {
    let (w, mut g) = campaign();
    for (r, code) in CAPITALS.iter().enumerate() {
        g.apply(&w, Switch(r)).unwrap();
        assert_eq!(g.home(&w), w.id(code), "{}", REGIONS[r]);
        assert!(g.owns(g.home(&w)));
    }
}

#[test]
fn unemployment_poverty_taxes_and_unhappiness_increase_support() {
    let (w, g) = campaign();
    let mut p = g.provinces[w.id("RM")].clone();
    p.happiness = 100;
    p.jobs = 100;
    p.wealth = 100;
    p.taxes = 0;
    assert_eq!(p.support(0), 0);
    let high = [Diplomacy, Propaganda, Aid].map(|m| p.welcomes(m));
    p.jobs = 0;
    assert_eq!(p.support(0), 20);
    p.taxes = 100;
    assert_eq!(p.support(0), 40);
    p.happiness = 0;
    assert_eq!(p.support(0), 70);
    p.wealth = 0;
    assert_eq!(p.support(0), 80);
    for (i, k) in [Diplomacy, Propaganda, Aid].iter().enumerate() {
        assert!(p.welcomes(*k) > high[i])
    }
}

#[test]
fn all_civilian_strategies_can_win_terni_without_losses() {
    let (w, initial) = campaign();
    let from = w.id("RI");
    let to = w.id("TR");
    for kind in [Diplomacy, Propaganda, Aid] {
        let mut g = initial.clone();
        let p = &initial.provinces[to];
        assert_eq!(p.support(g.region), 53);
        // Earlier campaigns brought the province within reach. Only full reputation wins it.
        let gain = g.mission_gain(to, g.region, kind);
        g.provinces[to].influence[g.region] = 100 - 53 - gain;
        assert_eq!(g.reputation(to, g.region), 100 - gain);
        g.apply(
            &w,
            Send {
                from,
                to,
                kind,
                men: 0,
            },
        )
        .unwrap();
        assert!(!g.owns(to));
        g.apply(&w, Next).unwrap();
        assert!(g.owns(to));
        assert_eq!(g.provinces[to].troops, p.troops);
        assert_eq!(g.provinces[from].troops, initial.provinces[from].troops);
        assert!(g.orders.is_empty());
        assert_eq!(g.provinces[to].influence, [0; 20])
    }
}
#[test]
fn political_campaigns_accumulate_but_belong_to_sender() {
    let (w, mut g) = campaign();
    let from = w.id("RM");
    let to = w.id("FI");
    g.apply(
        &w,
        Send {
            from,
            to,
            kind: Propaganda,
            men: 0,
        },
    )
    .unwrap();
    g.apply(&w, Switch(10)).unwrap();
    g.apply(&w, Next).unwrap();
    let p = &g.provinces[to];
    assert!(p.influence[11] > 0);
    assert_eq!(p.influence[10], 0);
    assert_eq!(p.owner, 8);
}
#[test]
fn failed_order_cannot_spend_or_create_units() {
    let (w, mut g) = campaign();
    let from = w.id("RM");
    let to = w.id("VT");
    let before = g.clone();
    for cmd in [
        Send {
            from,
            to: w.id("MI"),
            kind: Attack,
            men: 100,
        },
        Send {
            from,
            to,
            kind: Transfer,
            men: 1000000,
        },
        Send {
            from,
            to,
            kind: Attack,
            men: 200,
        },
        Send {
            from,
            to,
            kind: Diplomacy,
            men: 0,
        },
        Send {
            from,
            to: w.id("TR"),
            kind: Aid,
            men: 50,
        },
        Send {
            from: 998,
            to,
            kind: Transfer,
            men: 1,
        },
        Switch(20),
        Reset(20),
        Advance(-1),
        Speed(123456),
        Next,
        Configure(Rules {
            threshold: 0,
            ..Rules::default()
        }),
    ] {
        assert!(g.apply(&w, cmd).is_err());
        assert_eq!(g, before);
    }
    g.apply(
        &w,
        Funds {
            region: 11,
            gold: 0,
            power: 0,
        },
    )
    .unwrap();
    let before = g.clone();
    assert!(
        g.apply(&w, Queue(from, versalis::camp::Task::Train(0)))
            .is_err()
    );
    assert_eq!(g, before)
}
#[test]
fn replay_rome_reinforcement_then_attack() {
    let (w, mut g) = campaign();
    let (rome, ri, aq) = (w.id("RM"), w.id("RI"), w.id("AQ"));
    g.apply(
        &w,
        Send {
            from: rome,
            to: ri,
            kind: Transfer,
            men: 3,
        },
    )
    .unwrap();
    assert_eq!(g.provinces[rome].troops, 0);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.provinces[ri].troops, 6);
    let army = versalis::camp::resize(g.camps[ri].army, 5);
    let preview = g.battle(11, aq, army);
    assert!(preview.won());
    let survivors = versalis::camp::count(preview.survivors);
    g.apply(
        &w,
        Send {
            from: ri,
            to: aq,
            kind: Attack,
            men: 5,
        },
    )
    .unwrap();
    assert_eq!(g.provinces[ri].troops, 1);
    let arrival = g.orders[0].end;
    g.tick(&w, arrival - g.now);
    // The battle at the border takes hours, then every area up to the seat is occupied.
    let siege = g.sieges[0].clone();
    assert!(siege.fighting && siege.until > g.now && !g.owns(aq));
    g.tick(&w, siege.until - g.now);
    assert_eq!(g.provinces[aq].troops, 0);
    assert_eq!(g.sieges[0].men(), survivors);
    let left = g.sieges[0].occupation() * g.sieges[0].path.len() as i64;
    g.tick(&w, left - 1);
    assert!(!g.owns(aq));
    g.tick(&w, 1);
    assert!(g.owns(aq) && g.sieges.is_empty());
    assert_eq!(g.provinces[aq].troops, survivors);
}
#[test]
fn timed_arrivals_survive_save_reload_and_speed_changes() {
    let (w, mut g) = campaign();
    for (kind, to) in [
        (Aid, "MI"),
        (Propaganda, "TR"),
        (Diplomacy, "TR"),
        (Aid, "PA"),
    ] {
        g.apply(
            &w,
            Send {
                from: w.id("RM"),
                to: w.id(to),
                kind,
                men: 0,
            },
        )
        .unwrap()
    }
    let encoded = serde_json::to_string(&g).unwrap();
    let mut replay: Game = serde_json::from_str(&encoded).unwrap();
    g.apply(&w, Advance(4320)).unwrap();
    for _ in 0..4320 {
        replay.tick(&w, 1)
    }
    assert_eq!(g, replay);
    assert!(g.orders.is_empty())
}
#[test]
fn admin_region_bulk_edit_keeps_local_troops_local() {
    let (w, mut g) = campaign();
    let before = g.clone();
    let target = w.id("TR");
    g.apply(
        &w,
        Edit {
            target,
            owner: 11,
            population: 5,
            troops: 345,
            jobs: Some(1),
            happiness: Some(5),
            taxes: Some(92),
            wealth: None,
            support: 6,
            whole: true,
        },
    )
    .unwrap();
    let pg = w.id("PG");
    assert_eq!(g.provinces[pg].taxes, 92);
    assert_eq!(g.provinces[pg].troops, before.provinces[pg].troops);
    assert_eq!(g.provinces[pg].owner, 9);
    assert!(g.owns(target));
    assert_eq!(g.provinces[w.id("RM")], before.provinces[w.id("RM")]);
}
#[test]
fn daily_budget_and_custom_rules_work_at_midnight() {
    let (w, mut g) = campaign();
    let r = g.region;
    g.apply(
        &w,
        Configure(Rules {
            influence_daily: 55,
            travel_pct: 0,
            revenue_pct: 200,
            ..Rules::default()
        }),
    )
    .unwrap();
    let gold = g.regions[r].gold + g.income(r);
    let power = g.regions[r].power + g.influence_income(r);
    assert_eq!(g.influence(r).base, 5500);
    g.tick(&w, 1440 - g.now);
    assert_eq!(g.regions[r].gold, gold);
    assert_eq!(g.regions[r].power, power);
    g.apply(
        &w,
        Send {
            from: w.id("RM"),
            to: w.id("TO"),
            kind: Aid,
            men: 0,
        },
    )
    .unwrap();
    assert_eq!(g.orders[0].end, g.now + 1)
}
#[test]
fn attack_fails_at_defense_and_can_win_from_island() {
    let (w, mut g) = campaign();
    let to = w.id("OT");
    let from = w.id("RM");
    // Nobody lands where a port stands.
    g.harbors.ports.remove(&to);
    g.set_army(to, [3, 0, 0, 0, 0]);
    g.set_army(from, [7, 0, 0, 0, 0]);
    let troops = g.provinces[to].troops;
    let men = 3;
    assert!(!g.battle(g.region, to, [men, 0, 0, 0, 0]).won());
    g.apply(
        &w,
        Send {
            from,
            to,
            kind: Attack,
            men,
        },
    )
    .unwrap();
    conclude(&w, &mut g);
    assert!(!g.owns(to));
    assert!(g.provinces[to].troops < troops);
    g.apply(
        &w,
        Send {
            from,
            to,
            kind: Attack,
            men: 4,
        },
    )
    .unwrap();
    conclude(&w, &mut g);
    assert!(g.owns(to));
}
#[test]
fn victory_pauses_clock_and_reset_restores_initial_state() {
    let (w, mut g) = campaign();
    let new = g.clone();
    for p in &mut g.provinces {
        p.owner = 11
    }
    let to = w.id("TR");
    g.provinces[to].owner = 9;
    g.provinces[to].influence[11] = 40;
    g.apply(&w, Speed(5)).unwrap();
    g.apply(
        &w,
        Send {
            from: w.id("RI"),
            to,
            kind: Aid,
            men: 0,
        },
    )
    .unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.speed, 0);
    assert!(g.log[0].message.contains("unified Italy"));
    g.apply(&w, Reset(11)).unwrap();
    assert_eq!(g, new)
}
