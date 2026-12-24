use versalis::{
    areas::{Ground, Way},
    camp::{Army, count},
    game::{Command, Game, Mission, SAVE_VERSION},
    geo::World,
    harbor::{Action, MAX_SHIPS, Phase, raze_minutes, shelling_minutes},
    network::RoadOrder,
    passage::Travel,
    treaty::{Casus, War},
};
const LAZIO: usize = 11;
const CAMPANIA: usize = 14;
const SARDEGNA: usize = 19;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for i in 0..g.provinces.len() {
        g.set_army(i, [0; 5])
    }
    (w, g)
}
fn harbor(g: &mut Game, w: &World, a: Action) -> Result<(), String> {
    g.apply(w, Command::Harbor(a))
}
fn march(w: &World, from: &str, to: usize, army: Army, attack: bool) -> Command {
    Command::Junction(RoadOrder::March {
        from: w.depot(w.id(from)),
        to,
        army,
        attack,
        trespass: false,
    })
}
fn sail(w: &World, g: &mut Game, from: &str, to: &str, attack: bool) -> Result<(), String> {
    let army = g.camps[w.id(from)].army;
    g.apply(w, march(w, from, w.depot(w.id(to)), army, attack))
}
/// Plenty of everything, with all research done.
fn rich(g: &mut Game) {
    for d in &mut g.network.regions {
        d.reserve = [5000; 8];
        d.tokens = 500;
        d.completed.push("naval_gunnery".into());
    }
    for r in &mut g.regions {
        (r.gold, r.power) = (100_000, 1000)
    }
    for c in &mut g.camps {
        c.stores = [10_000; 3]
    }
}
fn war(g: &mut Game, a: usize, b: usize) {
    g.diplomacy.wars.push(War {
        attacker: a,
        defender: b,
        cause: Casus::Surprise,
        since: 0,
        score: 0,
    })
}
fn reload(g: &Game, w: &World) -> Game {
    let mut g: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    g.migrate(w).unwrap();
    g
}
/// Give a province to another government.
fn hand(g: &mut Game, i: usize, region: usize) {
    g.change_owner(i, region)
}

#[test]
fn every_harbor_reaches_every_other_over_open_water() {
    let (w, _) = campaign();
    let ports: Vec<usize> = (0..w.places.len())
        .filter(|&i| w.places[i].harbor.is_some())
        .collect();
    let first = ports[0];
    for &to in &ports[1..] {
        let t = w.voyage(first, to).unwrap();
        assert!(
            t.stops[1..t.stops.len() - 1]
                .iter()
                .all(|&a| w.ground(a) == Ground::Sea)
        );
    }
    assert!(w.voyage(w.id("RM"), first).is_none());
}

#[test]
fn the_first_ferry_cities_start_with_a_port_and_old_saves_get_them() {
    let (w, g) = campaign();
    let mut codes: Vec<_> = g
        .harbors
        .ports
        .iter()
        .filter(|(_, p)| p.standing)
        .map(|(&i, _)| w.places[i].code.as_str())
        .collect();
    codes.sort();
    assert_eq!(
        codes,
        ["CA", "GE", "LI", "LT", "ME", "NA", "OT", "PA", "RC", "SS"]
    );
    let mut old = serde_json::to_value(&g).unwrap();
    old.as_object_mut().unwrap().remove("harbors");
    let mut old: Game = serde_json::from_value(old).unwrap();
    assert!(old.harbors.ports.is_empty());
    old.migrate(&w).unwrap();
    assert_eq!(old.harbors, g.harbors);
    assert_eq!(old.version, SAVE_VERSION);
    // A destroyed port does not come back with the next loading.
    old.harbors.ports.remove(&w.id("LT"));
    assert!(!reload(&old, &w).has_port(w.id("LT")));
}

#[test]
fn columns_on_a_retired_ferry_still_arrive() {
    let (w, mut g) = campaign();
    let (rc, me) = (w.depot(w.id("RC")), w.depot(w.id("ME")));
    let old = w.road(rc, me).unwrap();
    assert_eq!(old.way, Way::Retired);
    for i in [w.id("RC"), w.id("ME")] {
        hand(&mut g, i, LAZIO)
    }
    let trip = versalis::shipping::Trip {
        stops: vec![rc, me],
        elapsed: vec![0, old.minutes()],
        km: old.km,
    };
    g.set_army(w.id("RC"), [4, 0, 0, 0, 0]);
    sail(&w, &mut g, "RC", "ME", false).unwrap();
    // New voyages go from harbor to harbor.
    assert!(g.orders[0].trip.as_ref().unwrap().stops.len() > 3);
    g.orders[0].trip = Some(trip);
    let mut g = reload(&g, &w);
    g.tick(&w, 1440);
    assert_eq!(g.provinces[w.id("ME")].troops, 4);
}

#[test]
fn only_a_city_close_to_the_sea_builds_a_port() {
    let (w, mut g) = campaign();
    let (rome, livorno) = (w.id("RM"), w.id("LT"));
    let gold = g.regions[LAZIO].gold;
    assert_eq!(
        harbor(&mut g, &w, Action::Build(rome)).unwrap_err(),
        "Only a city close to the sea can have a port"
    );
    assert!(harbor(&mut g, &w, Action::Build(livorno)).is_err());
    assert!(harbor(&mut g, &w, Action::Build(w.id("SA"))).is_err());
    assert_eq!(g.regions[LAZIO].gold, gold);

    let salerno = w.id("SA");
    hand(&mut g, salerno, LAZIO);
    rich(&mut g);
    let before = g.regions[LAZIO].gold;
    harbor(&mut g, &w, Action::Build(salerno)).unwrap();
    assert!(harbor(&mut g, &w, Action::Build(salerno)).is_err());
    let job = g.port(salerno).unwrap().job.clone().unwrap();
    assert_eq!(g.regions[LAZIO].gold, before - job.paid.gold);
    assert!(!g.has_port(salerno));
    // Calling it off returns the gold and leaves no trace.
    harbor(&mut g, &w, Action::Cancel(salerno, job.key)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, before);
    assert!(g.port(salerno).is_none());
    harbor(&mut g, &w, Action::Build(salerno)).unwrap();
    let mut g = reload(&g, &w);
    let end = g.port(salerno).unwrap().job.as_ref().unwrap().end;
    g.tick(&w, end - g.now - 1);
    assert!(!g.has_port(salerno));
    g.tick(&w, 1);
    assert!(g.has_port(salerno));
    // A ship follows, only at a port and up to the limit.
    for n in 1..=MAX_SHIPS {
        harbor(&mut g, &w, Action::Ship(salerno)).unwrap();
        let key = g.port(salerno).unwrap().job.as_ref().unwrap().key;
        harbor(&mut g, &w, Action::Rush(salerno, key)).unwrap();
        assert_eq!(g.port(salerno).unwrap().ships, n);
    }
    assert!(harbor(&mut g, &w, Action::Ship(salerno)).is_err());
    // Without the research there are no siege ships.
    g.network.regions[LAZIO].completed.clear();
    let why = harbor(&mut g, &w, Action::Ship(w.id("LT"))).unwrap_err();
    assert!(why.contains("Naval gunnery"), "{why}");
}

#[test]
fn troops_sail_from_port_to_port() {
    let (w, mut g) = campaign();
    let (latina, cagliari) = (w.id("LT"), w.id("CA"));
    hand(&mut g, cagliari, LAZIO);
    g.set_army(latina, [6, 2, 0, 0, 0]);
    sail(&w, &mut g, "LT", "CA", false).unwrap();
    let o = g.orders[0].clone();
    let trip = o.trip.unwrap();
    assert_eq!(trip.stops[1], w.places[latina].harbor.unwrap());
    assert_eq!(
        trip.stops[trip.stops.len() - 2],
        w.places[cagliari].harbor.unwrap()
    );
    assert!(
        trip.stops[2..trip.stops.len() - 2]
            .iter()
            .all(|&a| !w.land(a))
    );
    assert_eq!(trip.crossings(&w), 1);
    let mut g = reload(&g, &w);
    g.tick(&w, o.end - g.now);
    assert_eq!(g.camps[cagliari].army, [6, 2, 0, 0, 0]);

    // An own city without a port takes no ships, and none leave from there.
    g.harbors.ports.remove(&cagliari);
    let why = sail(&w, &mut g, "CA", "LT", false).unwrap_err();
    assert!(why.contains("Build a port in Cagliari"), "{why}");
    g.set_army(latina, [1, 0, 0, 0, 0]);
    let why = sail(&w, &mut g, "LT", "CA", false).unwrap_err();
    assert!(why.contains("Build a port in Cagliari"), "{why}");
}

#[test]
fn a_standing_port_keeps_landings_away_until_it_is_destroyed() {
    let (w, mut g) = campaign();
    let (latina, cagliari) = (w.id("LT"), w.id("CA"));
    g.set_army(latina, [10, 0, 0, 0, 0]);
    let gold = g.regions[LAZIO].gold;
    let why = sail(&w, &mut g, "LT", "CA", true).unwrap_err();
    assert!(why.contains("port of Cagliari still stands"), "{why}");
    assert_eq!((g.regions[LAZIO].gold, g.orders.len()), (gold, 0));
    assert!(!g.diplomacy.at_war(LAZIO, SARDEGNA));
    assert!(!g.reachable(&w, latina)[cagliari]);
    // Nor does the plain attack order land there, trespassing or not.
    for trespass in [false, true] {
        let r = g.apply(
            &w,
            Command::March {
                from: latina,
                to: cagliari,
                kind: Mission::Attack,
                army: [5, 0, 0, 0, 0],
                trespass,
            },
        );
        assert!(r.is_err());
    }
    let port = g.harbors.ports.get_mut(&cagliari).unwrap();
    (port.standing, port.ruined) = (false, true);
    assert!(g.reachable(&w, latina)[cagliari]);
    // The road intersections behind the city stay out of reach from the sea.
    let inland = w.places[cagliari]
        .areas
        .iter()
        .copied()
        .find(|&a| w.junction(a));
    let order = march(&w, "LT", inland.unwrap(), [3, 0, 0, 0, 0], true);
    let why = g.clone().apply(&w, order).unwrap_err();
    assert!(why.contains("itself to land there"), "{why}");
    let mut late = g.clone();
    sail(&w, &mut g, "LT", "CA", true).unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    let s = g.siege(cagliari, LAZIO).unwrap().clone();
    assert_eq!(
        s.path,
        [w.places[cagliari].harbor.unwrap(), w.depot(cagliari)]
    );
    let mut g = reload(&g, &w);
    g.tick(&w, 3 * 1440);
    assert_eq!(g.provinces[cagliari].owner, LAZIO);
    assert!(!g.has_port(cagliari));

    // A port finished while the troops are at sea turns them back.
    sail(&w, &mut late, "LT", "CA", true).unwrap();
    let port = late.harbors.ports.get_mut(&cagliari).unwrap();
    (port.standing, port.ruined) = (true, false);
    let end = late.orders[0].end;
    late.tick(&w, end - late.now);
    assert!(late.siege(cagliari, LAZIO).is_none());
    assert_eq!(late.provinces[latina].troops, 10);
}

#[test]
fn a_column_at_sea_can_turn_back_or_sail_elsewhere() {
    let (w, mut g) = campaign();
    let (latina, cagliari, sassari) = (w.id("LT"), w.id("CA"), w.id("SS"));
    for i in [cagliari, sassari] {
        hand(&mut g, i, LAZIO)
    }
    g.set_army(latina, [6, 0, 0, 0, 0]);
    sail(&w, &mut g, "LT", "CA", false).unwrap();
    let o = g.orders[0].clone();
    g.tick(&w, (o.end - o.start) / 2);
    let ([a, b], _) = g.orders[0].leg(g.now).unwrap();
    assert!(!w.land(a) && !w.land(b));
    let mut back = g.clone();
    back.apply(&w, Command::Halt(o.id)).unwrap();
    let end = back.orders[0].end;
    back.tick(&w, end - back.now);
    let home = [latina, cagliari].map(|i| back.provinces[i].troops);
    assert_eq!(home[0] + home[1], 6);

    let to = w.depot(sassari);
    let turn = |attack| Command::Redirect {
        id: o.id,
        to,
        attack,
        trespass: false,
    };
    g.apply(&w, turn(false)).unwrap();
    let mut shut = g.clone();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.provinces[sassari].troops, 6);
    // Hostile ports stop the change of course as well.
    shut.apply(
        &w,
        Command::Redirect {
            id: o.id,
            to: w.depot(cagliari),
            attack: false,
            trespass: false,
        },
    )
    .unwrap();
    for i in [cagliari, sassari] {
        hand(&mut shut, i, SARDEGNA)
    }
    let why = shut.apply(&w, turn(true)).unwrap_err();
    assert!(why.contains("still stands"), "{why}");
}

#[test]
fn goods_sail_without_ports() {
    let (w, mut g) = campaign();
    g.harbors.ports.clear();
    let cargo = Travel::Cargo {
        region: LAZIO,
        partner: SARDEGNA,
    };
    let trip = g.passable(&w, w.id("LT"), w.id("CA"), cargo).unwrap();
    assert_eq!(trip.crossings(&w), 1);
    let troops = Travel::Troops {
        region: LAZIO,
        target: None,
    };
    assert!(g.passable(&w, w.id("LT"), w.id("CA"), troops).is_err());
}

#[test]
fn ground_troops_tear_down_a_port() {
    let (w, mut g) = campaign();
    let naples = w.id("NA");
    rich(&mut g);
    assert!(harbor(&mut g, &w, Action::Raze(naples)).is_err());
    war(&mut g, LAZIO, CAMPANIA);
    assert!(harbor(&mut g, &w, Action::Raze(naples)).is_err());
    // Troops hold a road intersection of the province.
    let a = *w.places[naples]
        .areas
        .iter()
        .find(|&&a| w.junction(a))
        .unwrap();
    g.set_army(w.id("LT"), [6, 0, 0, 0, 0]);
    g.apply(&w, march(&w, "LT", a, [6, 0, 0, 0, 0], true))
        .or_else(|_| {
            g.apply(
                &w,
                Command::Junction(RoadOrder::March {
                    from: w.depot(w.id("LT")),
                    to: a,
                    army: [6, 0, 0, 0, 0],
                    attack: true,
                    trespass: true,
                }),
            )
        })
        .unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.at_node(&w, a), [6, 0, 0, 0, 0]);
    assert_eq!(g.wreckers(&w, LAZIO, naples), Some((a, [6, 0, 0, 0, 0])));
    let mut left = g.clone();
    harbor(&mut g, &w, Action::Raze(naples)).unwrap();
    assert!(harbor(&mut g, &w, Action::Raze(naples)).is_err());
    let time = raze_minutes([6, 0, 0, 0, 0], g.scale);
    let mut g = reload(&g, &w);
    g.tick(&w, time - 1);
    assert!(g.has_port(naples));
    g.tick(&w, 1);
    assert!(!g.has_port(naples) && g.port(naples).unwrap().ruined);
    // Its owner builds it again once the enemy is gone.
    // Troops that leave in time spare the port.
    harbor(&mut left, &w, Action::Raze(naples)).unwrap();
    left.apply(
        &w,
        Command::Junction(RoadOrder::March {
            from: a,
            to: w.depot(w.id("LT")),
            army: [6, 0, 0, 0, 0],
            attack: false,
            trespass: true,
        }),
    )
    .unwrap();
    left.tick(&w, time + 1);
    assert!(left.has_port(naples));
    assert!(left.port(naples).unwrap().raze.is_none());
}

#[test]
fn besiegers_tear_the_port_down_while_they_occupy_the_province() {
    let (w, mut g) = campaign();
    let (naples, caserta) = (w.id("NA"), w.id("CE"));
    war(&mut g, LAZIO, CAMPANIA);
    hand(&mut g, caserta, LAZIO);
    g.set_army(caserta, [20, 0, 0, 0, 0]);
    g.set_army(naples, [1, 0, 0, 0, 0]);
    sail(&w, &mut g, "CE", "NA", true).unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    // Not during the battle.
    assert!(g.siege(naples, LAZIO).unwrap().fighting);
    assert!(harbor(&mut g, &w, Action::Raze(naples)).is_err());
    let end = g.siege(naples, LAZIO).unwrap().until;
    g.tick(&w, end - g.now);
    // Whoever sees the city sees its harbor.
    let sight = g.sight(&w, LAZIO);
    assert!(sight.troops(w.depot(naples)) && sight.troops(w.places[naples].harbor.unwrap()));
    harbor(&mut g, &w, Action::Raze(naples)).unwrap();
    let men = g.siege(naples, LAZIO).unwrap().army;
    g.tick(&w, raze_minutes(men, g.scale));
    assert!(!g.has_port(naples));
}

fn squadron(w: &World, g: &mut Game, ships: u32) {
    rich(g);
    g.harbors.ports.get_mut(&w.id("LT")).unwrap().ships = ships;
}

#[test]
fn siege_ships_shell_a_port_and_sail_home() {
    let (w, mut g) = campaign();
    let (latina, cagliari) = (w.id("LT"), w.id("CA"));
    squadron(&w, &mut g, 3);
    g.harbors.ports.get_mut(&cagliari).unwrap().ships = 1;
    let bombard = |ships| Action::Bombard {
        from: latina,
        to: cagliari,
        ships,
    };
    assert!(harbor(&mut g, &w, bombard(4)).is_err());
    assert!(harbor(&mut g, &w, bombard(0)).is_err());
    let gold = g.regions[LAZIO].gold;
    harbor(&mut g, &w, bombard(3)).unwrap();
    assert!(g.regions[LAZIO].gold < gold && g.diplomacy.at_war(LAZIO, SARDEGNA));
    assert_eq!(g.port(latina).unwrap().ships, 0);
    let mut g = reload(&g, &w);
    let raid = g.harbors.raids[0].clone();
    g.tick(&w, raid.end - g.now);
    // One ship sinks with the defender.
    let raid = g.harbors.raids[0].clone();
    assert_eq!((raid.phase, raid.ships), (Phase::Shelling, 2));
    assert_eq!(raid.end - raid.start, shelling_minutes(2));
    assert_eq!(g.port(cagliari).unwrap().ships, 0);
    let mut g = reload(&g, &w);
    g.tick(&w, raid.end - g.now);
    assert!(!g.has_port(cagliari));
    let raid = g.harbors.raids[0].clone();
    assert_eq!(raid.phase, Phase::Returning);
    g.tick(&w, raid.end - g.now);
    assert!(g.harbors.raids.is_empty());
    assert_eq!(g.port(latina).unwrap().ships, 2);
    // Now the troops can land.
    g.set_army(latina, [4, 0, 0, 0, 0]);
    sail(&w, &mut g, "LT", "CA", true).unwrap();
}

#[test]
fn siege_ships_can_be_recalled_and_find_another_port() {
    let (w, mut g) = campaign();
    let (latina, cagliari, sassari) = (w.id("LT"), w.id("CA"), w.id("SS"));
    squadron(&w, &mut g, 2);
    hand(&mut g, sassari, LAZIO);
    let order = Action::Bombard {
        from: latina,
        to: cagliari,
        ships: 2,
    };
    harbor(&mut g, &w, order).unwrap();
    let raid = g.harbors.raids[0].clone();
    g.tick(&w, (raid.end - raid.start) / 3);
    let ([a, b], f) = g.harbors.raids[0].leg(g.now);
    harbor(&mut g, &w, Action::Recall(raid.id)).unwrap();
    assert!(harbor(&mut g, &w, Action::Recall(raid.id)).is_err());
    let back = g.harbors.raids[0].clone();
    let (stops, along) = back.leg(g.now);
    assert_eq!(stops, [b, a]);
    assert!((along - (1. - f)).abs() < 0.05);
    assert_eq!(back.end - g.now, (raid.end - raid.start) / 3);
    // Their port is lost meanwhile, so they go on to the next one.
    let mut lost = g.clone();
    let mut g = reload(&g, &w);
    g.tick(&w, back.end - g.now);
    assert_eq!(g.port(latina).unwrap().ships, 2);
    lost.harbors.ports.remove(&latina);
    lost.tick(&w, 5 * 1440);
    assert_eq!(lost.port(sassari).unwrap().ships, 2);
}

#[test]
fn a_port_changes_hands_with_its_city_and_loses_its_ships() {
    let (w, mut g) = campaign();
    let latina = w.id("LT");
    squadron(&w, &mut g, 2);
    harbor(&mut g, &w, Action::Ship(latina)).unwrap();
    hand(&mut g, latina, CAMPANIA);
    let port = g.port(latina).unwrap();
    assert!(port.standing && port.ships == 0 && port.job.is_none());
    reload(&g, &w);
}

#[test]
fn a_government_sees_only_the_ships_in_sight() {
    let (w, mut g) = campaign();
    let (latina, cagliari) = (w.id("LT"), w.id("CA"));
    squadron(&w, &mut g, 3);
    harbor(&mut g, &w, Action::Ship(latina)).unwrap();
    let seen = g.look(&w, SARDEGNA);
    let port = seen.port(latina).unwrap();
    assert!(port.standing && port.ships == 0 && port.job.is_none());
    assert_eq!(g.look(&w, LAZIO).port(latina), g.port(latina));
    // A port looks out over the water around it.
    let sight = g.sight(&w, LAZIO);
    let harbor_area = w.places[latina].harbor.unwrap();
    assert!(sight.troops(harbor_area));
    let near = w.areas[harbor_area].roads.iter().filter(|r| !w.land(r.to));
    assert!(near.clone().count() > 0 && near.clone().all(|r| sight.troops(r.to)));
    harbor(
        &mut g,
        &w,
        Action::Bombard {
            from: latina,
            to: cagliari,
            ships: 3,
        },
    )
    .unwrap();
    assert!(g.look(&w, SARDEGNA).harbors.raids.is_empty());
    assert_eq!(g.look(&w, LAZIO).harbors.raids.len(), 1);
    let end = g.harbors.raids[0].end;
    g.tick(&w, end - g.now - 1);
    assert_eq!(g.look(&w, SARDEGNA).harbors.raids.len(), 1);
    assert!(count(g.camps[latina].army) == 0);
}
