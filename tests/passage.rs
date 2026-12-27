use versalis::{
    camp::march_minutes,
    diplomacy::{Cause, Policy::*, trespass},
    economy::Deal,
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    network::RoadOrder,
    passage::{PASSAGE_DAYS, Travel, request_cost},
    treaty::{Accord, Bond},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const ABRUZZO: usize = 12;
const LOMBARDIA: usize = 2;
const EMILIA: usize = 7;
const MARCH: Travel = Travel::Troops {
    region: LAZIO,
    target: None,
};
/// Lazio holds Prato, cut off from Rome by Toscana.
fn exclave() -> (World, Game, usize, usize) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    let (rome, prato) = (w.id("RM"), w.id("PO"));
    g.change_owner(prato, LAZIO);
    g.diplomacy.opinion[TOSCANA][LAZIO] = 42;
    (w, g, rome, prato)
}
/// Ask every government on the suggested corridor and return the areas requested.
fn negotiate(w: &World, g: &mut Game, from: usize, to: usize, travel: Travel) -> Vec<usize> {
    let (_, closed) = g.route(w, from, to, travel);
    for (owner, areas) in g.closed_by_owner(w, &closed) {
        g.apply(w, Passage(owner, areas)).unwrap();
    }
    closed
}
fn transfer(from: usize, to: usize, men: u32) -> versalis::game::Command {
    Send {
        from,
        to,
        kind: Transfer,
        men,
    }
}

#[test]
fn troops_cross_foreign_areas_only_after_the_owner_grants_passage() {
    let (w, mut g, rome, prato) = exclave();
    let before = g.clone();
    let err = g.apply(&w, transfer(rome, prato, 1)).unwrap_err();
    assert!(err.contains("Toscana"), "{err}");
    assert_eq!(g, before);
    assert!(!g.reachable(&w, rome)[prato]);
    let (_, closed) = g.route(&w, rome, prato, MARCH);
    let groups = g.closed_by_owner(&w, &closed);
    assert_eq!(groups.len(), 1);
    let (owner, areas) = groups[0].clone();
    assert_eq!(owner, TOSCANA);
    assert!(g.passage_score(TOSCANA, LAZIO, areas.len()) >= 0);
    g.apply(&w, Passage(TOSCANA, areas.clone())).unwrap();
    assert_eq!(
        g.regions[LAZIO].power,
        before.regions[LAZIO].power - request_cost(areas.len()).1
    );
    let until = (g.now / 1440 + 1 + PASSAGE_DAYS) * 1440;
    for &a in &areas {
        assert_eq!(g.passage_until(&w, a, LAZIO), Some(until));
        assert_eq!(g.passage_until(&w, a, UMBRIA), None);
    }
    assert!(g.log[0].message.contains("granted"));
    assert!(g.reachable(&w, rome)[prato]);
    let trip = g.passable(&w, rome, prato, MARCH).unwrap();
    assert!(trip.stops.iter().any(|a| areas.contains(a)));
    g.apply(&w, transfer(rome, prato, 1)).unwrap();
    let order = g.orders[0].clone();
    assert_eq!(order.trip.as_ref(), Some(&trip));
    assert_eq!(
        order.end - order.start,
        march_minutes(g.rules.marching(&trip), order.army)
    );
    let troops = g.provinces[prato].troops;
    g.apply(&w, Next).unwrap();
    assert_eq!(g.provinces[prato].troops, troops + 1);
    assert!(
        g.apply(&w, Passage(TOSCANA, areas)).is_err(),
        "already granted"
    );
}

#[test]
fn rivals_refuse_and_hear_a_new_request_only_after_a_day() {
    let (w, mut g, rome, _) = exclave();
    let teramo = w.places[w.id("TE")].areas.clone();
    assert!(g.passage_score(ABRUZZO, LAZIO, teramo.len()) < 0);
    let power = g.regions[LAZIO].power;
    g.apply(&w, Passage(ABRUZZO, teramo.clone())).unwrap();
    assert!(g.log[0].message.contains("refused"));
    assert!(g.diplomacy.passage.is_empty());
    assert_eq!(g.regions[LAZIO].power, power - request_cost(teramo.len()).1);
    let before = g.clone();
    let err = g.apply(&w, Passage(ABRUZZO, teramo.clone())).unwrap_err();
    assert!(err.contains("24h"), "{err}");
    assert_eq!(g, before);
    let tuscan = w.places[w.id("SI")].areas[0];
    let roman = w.depot(rome);
    for cmd in [
        Passage(LAZIO, vec![roman]),
        Passage(TOSCANA, vec![]),
        Passage(TOSCANA, vec![tuscan, tuscan]),
        Passage(TOSCANA, vec![w.areas.len()]),
        Passage(TOSCANA, vec![teramo[0]]),
        Passage(20, vec![tuscan]),
        Passage(TOSCANA, (0..30).collect()),
    ] {
        assert!(g.apply(&w, cmd).is_err());
        assert_eq!(g, before);
    }
    g.tick(&w, 1440);
    g.apply(&w, Passage(ABRUZZO, teramo)).unwrap();
    assert!(g.log[0].message.contains("refused"));
}

#[test]
fn passage_lapses_at_midnight_and_closes_with_hostility_capture_or_revocation() {
    let (w, mut g, rome, prato) = exclave();
    let granted = negotiate(&w, &mut g, rome, prato, MARCH);
    let until = g.diplomacy.passage[0].until;
    let mut lapse = g.clone();
    lapse.tick(&w, until - lapse.now - 1);
    assert!(lapse.passable(&w, rome, prato, MARCH).is_ok());
    lapse.tick(&w, 1);
    assert!(lapse.diplomacy.passage.is_empty());
    assert!(lapse.passable(&w, rome, prato, MARCH).is_err());
    assert!(lapse.log.iter().any(|e| {
        e.message
            .contains("Passage through Toscana for Lazio ended")
    }));

    // Toscana is a friend of Umbria and turns hostile at dispatch.
    let mut war = g.clone();
    war.diplomacy.opinion[TOSCANA][UMBRIA] = 42;
    war.apply(
        &w,
        Send {
            from: w.id("RI"),
            to: w.id("TR"),
            kind: Attack,
            men: 1,
        },
    )
    .unwrap();
    assert!(war.diplomacy.passage.is_empty());
    assert!(
        war.log
            .iter()
            .any(|e| e.message == "Toscana closed its roads to Lazio")
    );

    let mut captured = g.clone();
    let province = w.areas[granted[0]].province;
    captured.change_owner(province, UMBRIA);
    assert_eq!(captured.passage_until(&w, granted[0], LAZIO), None);
    captured.tick(&w, 1440 - captured.now % 1440);
    assert!(
        captured
            .diplomacy
            .passage
            .iter()
            .all(|p| p.area != granted[0])
    );

    let opinion = g.diplomacy.opinion[LAZIO][TOSCANA];
    g.apply(&w, Switch(TOSCANA)).unwrap();
    assert!(g.apply(&w, ForeignPolicy(UMBRIA, Revoke)).is_err());
    g.apply(&w, ForeignPolicy(LAZIO, Revoke)).unwrap();
    assert!(g.diplomacy.passage.is_empty());
    assert_eq!(g.diplomacy.opinion[LAZIO][TOSCANA], opinion - 10);
    assert!(g.apply(&w, ForeignPolicy(LAZIO, Revoke)).is_err());
}

#[test]
fn cargo_uses_partner_areas_and_contracts_end_when_the_roads_close() {
    let (w, mut g, rome, prato) = exclave();
    let florence = Deal {
        region: LAZIO,
        home: rome,
        other: w.id("FI"),
        partner: TOSCANA,
        good: 0,
        amount: 100,
        import: true,
    };
    let trip = g.cargo_route(&w, florence).unwrap();
    assert!(
        trip.stops
            .iter()
            .all(|&a| [LAZIO, TOSCANA].contains(&g.area_owner(&w, a)))
    );
    assert!(g.quote(&w, florence).is_ok());
    let milan = Deal {
        other: w.id("MI"),
        partner: LOMBARDIA,
        ..florence
    };
    let err = g.quote(&w, milan).unwrap_err();
    assert!(err.starts_with("No permitted route"), "{err}");
    let home = Deal {
        other: prato,
        partner: LAZIO,
        import: false,
        ..florence
    };
    assert!(g.quote(&w, home).is_err());
    negotiate(
        &w,
        &mut g,
        rome,
        prato,
        Travel::Cargo {
            region: LAZIO,
            partner: LAZIO,
        },
    );
    let q = g.quote(&w, home).unwrap();
    g.apply(&w, Exchange(home, q.net(home), true)).unwrap();
    let shipment = &g.trade.shipments[0];
    assert!(w.valid_trip(&shipment.trip, rome, prato));
    assert_eq!(shipment.trip, g.cargo_route(&w, home).unwrap());
    g.apply(&w, ForeignPolicy(TOSCANA, Embargo)).unwrap();
    assert!(g.diplomacy.passage.is_empty());
    assert_eq!(
        g.trade.routes.len(),
        1,
        "domestic contracts survive an embargo"
    );
    g.tick(&w, 1440 - g.now % 1440);
    assert!(g.trade.routes.is_empty());
    assert!(
        g.log
            .iter()
            .any(|e| e.message.contains("ended · No permitted route"))
    );
    assert!(g.trade.shipments.iter().all(|s| s.end > g.now));
}

#[test]
fn rights_and_road_marches_survive_reload_and_legacy_cargo_is_rerouted() {
    let (w, mut g, rome, prato) = exclave();
    negotiate(&w, &mut g, rome, prato, MARCH);
    g.apply(&w, transfer(rome, prato, 1)).unwrap();
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    copy.migrate(&w).unwrap();
    assert_eq!(copy, g);
    let mut broken = g.clone();
    broken.orders[0].trip.as_mut().unwrap().stops.swap(1, 2);
    assert!(broken.migrate(&w).is_err());
    let mut broken = g.clone();
    broken.diplomacy.passage[0].area = w.areas.len();
    assert!(broken.migrate(&w).is_err());
    let mut broken = g.clone();
    let twin = broken.diplomacy.passage[0];
    broken.diplomacy.passage.push(twin);
    assert!(broken.migrate(&w).is_err());

    let (w, mut g, rome, _) = exclave();
    let deal = Deal {
        region: LAZIO,
        home: rome,
        other: w.id("TR"),
        partner: UMBRIA,
        good: 1,
        amount: 100,
        import: true,
    };
    let q = g.quote(&w, deal).unwrap();
    g.apply(&w, Exchange(deal, q.net(deal), false)).unwrap();
    let mut saved = serde_json::to_value(&g).unwrap();
    saved["version"] = 5.into();
    for key in ["passage", "requests"] {
        saved["diplomacy"].as_object_mut().unwrap().remove(key);
    }
    // Version 5 stored province seats as stops.
    saved["trade"]["shipments"][0]["trip"]["stops"] = serde_json::json!([deal.other, rome]);
    saved["trade"]["shipments"][0]["trip"]["elapsed"] = serde_json::json!([0, 90]);
    let mut legacy: Game = serde_json::from_value(saved).unwrap();
    legacy.migrate(&w).unwrap();
    assert_eq!(legacy.version, SAVE_VERSION);
    assert_eq!(
        legacy.trade.shipments[0].trip,
        w.itinerary(deal.other, rome)
    );
    assert_eq!(legacy.trade.shipments[0].end, g.trade.shipments[0].end);
    legacy.apply(&w, Next).unwrap();
    assert!(legacy.trade.shipments.is_empty());
}

#[test]
fn attacks_enter_the_target_but_never_cross_a_third_government() {
    let (w, mut g, rome, _) = exclave();
    let reach = g.reachable(&w, rome);
    let aquila = w.id("AQ");
    assert!(reach[aquila] && !reach[w.id("MI")]);
    // By sea, the port of Olbia keeps attackers away. Oristano has none.
    assert!(!reach[w.id("OT")] && reach[w.id("OR")]);
    let attack = |to| Send {
        from: rome,
        to,
        kind: Attack,
        men: 1,
    };
    g.apply(&w, attack(aquila)).unwrap();
    let trip = g.orders[0].trip.clone().unwrap();
    assert!(
        trip.stops
            .iter()
            .all(|&a| [LAZIO, ABRUZZO].contains(&g.area_owner(&w, a)))
    );
    let before = g.clone();
    let err = g.apply(&w, attack(w.id("MI"))).unwrap_err();
    assert!(err.contains("passage needed"), "{err}");
    assert_eq!(g, before);
}

#[test]
fn confirmed_trespass_crosses_closed_areas_and_matches_the_previewed_conflicts() {
    let (w, mut g, rome, prato) = exclave();
    let army = [g.camps[rome].army[0].div_ceil(2), 0, 0, 0, 0];
    let march = |to, kind, trespass| March {
        from: rome,
        to,
        kind,
        army,
        trespass,
    };
    let before = g.clone();
    assert!(g.apply(&w, march(prato, Transfer, false)).is_err());
    assert_eq!(g, before);
    let (route, closed) = g.route(&w, rome, prato, MARCH);
    let old = g.diplomacy.opinion[TOSCANA][LAZIO];
    let preview = g.provocations(&w, LAZIO, None, &closed);
    assert_eq!(preview, vec![(TOSCANA, trespass(old), Cause::Trespassed)]);
    g.apply(&w, march(prato, Transfer, true)).unwrap();
    assert_eq!(g.orders[0].trip.as_ref(), Some(&route));
    assert_eq!(g.diplomacy.opinion[TOSCANA][LAZIO], trespass(old));
    assert!(g.diplomacy.block(TOSCANA, LAZIO).is_some());
    assert!(g.log.iter().any(|e| {
        e.message
            .starts_with("Lazio marched without passage · Toscana")
    }));

    // An attack across a third government angers the victim, its friends and the trespassed.
    let (w, mut g, rome, _) = exclave();
    let milan = w.id("MI");
    let victim = g.provinces[milan].owner;
    let travel = Travel::Troops {
        region: LAZIO,
        target: Some(milan),
    };
    // The attack halts in the first area of Milano. Only areas on the way count.
    let (route, closed) = g.march_route(&w, rome, milan, travel);
    assert_eq!(w.areas[*route.stops.last().unwrap()].province, milan);
    assert!(
        route.stops[..route.stops.len() - 1]
            .iter()
            .all(|&a| w.areas[a].province != milan)
    );
    let preview = g.provocations(&w, LAZIO, Some(victim), &closed);
    assert_eq!(preview[0], (victim, preview[0].1, Cause::Attacked));
    let crossed = g.closed_by_owner(&w, &closed);
    assert!(crossed.iter().any(|(o, _)| *o != victim));
    for (owner, _) in &crossed {
        assert!(preview.iter().any(|e| e.0 == *owner && e.1 <= -60));
    }
    g.apply(&w, march(milan, Attack, true)).unwrap();
    assert_eq!(g.orders[0].trip.as_ref(), Some(&route));
    for (r, v, _) in preview {
        assert_eq!(g.diplomacy.opinion[r][LAZIO], v, "{r}");
    }
}

/// Emilia-Romagna with an agreement that opens Lombardia. From Piacenza to Ferrara the road on the
/// far bank of the Po is the shorter one.
fn neighbors_of_the_po(kind: Accord) -> (World, Game, usize, usize) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, EMILIA);
    g.diplomacy.bonds.push(Bond {
        a: LOMBARDIA,
        b: EMILIA,
        kind,
        until: i64::MAX,
    });
    let (piacenza, ferrara) = (w.id("PC"), w.id("FE"));
    (w, g, piacenza, ferrara)
}
/// Whose land these stops lie on, without the sea.
fn hosts(w: &World, g: &Game, stops: &[usize]) -> Vec<usize> {
    let mut hosts: Vec<usize> = stops
        .iter()
        .filter(|&&a| w.land(a))
        .map(|&a| g.area_owner(w, a))
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    hosts
}
const HOME: Travel = Travel::Troops {
    region: EMILIA,
    target: None,
};

#[test]
fn troops_go_home_through_their_own_land_or_that_of_friends_first() {
    // The border is open, but the land beyond it belongs to nobody they fight with.
    let (w, mut g, from, to) = neighbors_of_the_po(Accord::Access);
    let (a, b) = (w.depot(from), w.depot(to));
    let shortest = w.path(a, b, &[]).0;
    assert_eq!(hosts(&w, &g, &shortest.stops), [LOMBARDIA, EMILIA]);
    let (trip, closed) = g.route(&w, from, to, HOME);
    assert!(closed.is_empty());
    assert_eq!(hosts(&w, &g, &trip.stops), [EMILIA]);
    assert!(trip.elapsed.last() > shortest.elapsed.last());
    // The order takes the road that the map showed.
    g.apply(&w, transfer(from, to, 1)).unwrap();
    assert_eq!(g.orders[0].trip.as_ref(), Some(&trip));
    // An attack takes the shortest road, as before.
    let attack = Travel::Troops {
        region: EMILIA,
        target: Some(to),
    };
    assert_eq!(g.route(&w, from, to, attack).0, shortest);

    // Friends are as good as home, so the shorter road is theirs.
    let (w, g, from, to) = neighbors_of_the_po(Accord::Alliance);
    assert_eq!(g.route(&w, from, to, HOME).0, shortest);
}

#[test]
fn troops_leave_friendly_land_only_where_it_does_not_lead_on() {
    let (w, mut g, from, to) = neighbors_of_the_po(Accord::Access);
    let (home, _) = g.route(&w, from, to, HOME);
    // Someone else takes the provinces in between.
    for code in ["PR", "RE", "MO", "BO"] {
        g.change_owner(w.id(code), TOSCANA);
    }
    let (trip, closed) = g.route(&w, from, to, HOME);
    assert!(closed.is_empty(), "{closed:?}");
    assert_ne!(trip, home);
    assert!(hosts(&w, &g, &trip.stops).contains(&LOMBARDIA));
    // Without an open border there is nothing left but to ask, as before.
    g.diplomacy.bonds.clear();
    assert!(!g.route(&w, from, to, HOME).1.is_empty());
}

#[test]
fn a_column_with_a_new_destination_keeps_to_friendly_land_too() {
    let (w, mut g, from, to) = neighbors_of_the_po(Accord::Access);
    let (a, near, far) = (w.depot(from), w.depot(w.id("PR")), w.depot(to));
    g.set_army(from, [2, 0, 0, 0, 0]);
    g.apply(
        &w,
        Junction(RoadOrder::March {
            from: a,
            to: near,
            army: [2, 0, 0, 0, 0],
            attack: false,
            trespass: false,
        }),
    )
    .unwrap();
    let id = g.orders[0].id;
    g.apply(
        &w,
        Redirect {
            id,
            to: far,
            attack: false,
            trespass: false,
        },
    )
    .unwrap();
    let trip = g.order(id).unwrap().trip.clone().unwrap();
    assert_eq!(trip.stops.last(), Some(&far));
    assert_eq!(hosts(&w, &g, &trip.stops), [EMILIA]);
}
