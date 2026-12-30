use versalis::{
    camp::MAX_STOCK,
    diplomacy::{CLOSED, ENEMY, FRIEND, Policy::*},
    economy::{Deal, Quote},
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    shipping::Shipment,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const ABRUZZO: usize = 12;
fn start() -> (World, Game, Deal) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    let d = Deal {
        region: LAZIO,
        home: w.id("RM"),
        other: w.id("TR"),
        partner: UMBRIA,
        good: 0,
        amount: 100,
        import: true,
    };
    (w, g, d)
}
/// Between two own provinces.
fn domestic(w: &World, d: Deal) -> Deal {
    Deal {
        other: w.id("RI"),
        partner: LAZIO,
        ..d
    }
}
/// A load that a campaign from before has on the road: towns abroad still traded for a price.
fn legacy(w: &World, g: &Game, d: Deal, value: i64) -> Game {
    let (from, to) = d.endpoints();
    let trip = w.itinerary(from, to);
    let quote = Quote {
        value,
        freight: 6,
        duty: 5,
    };
    let mut g = g.clone();
    g.camps[from].stores[d.good] -= 5 * d.amount;
    g.regions[d.buyer()].gold -= quote.payment(d);
    let id = g.trade.shipments.len() as u32;
    g.trade.shipments.push(Shipment {
        id,
        deal: d,
        quote,
        start: g.now,
        end: g.now + trip.duration(g.rules.travel_pct),
        trip,
        trucks: 0,
    });
    let mut old = serde_json::to_value(&g).unwrap();
    old["trade"]["next_shipment"] = (id + 1).into();
    // Fields that no longer exist do no harm.
    old["trade"]["partners"] = vec![0; 20].into();
    let mut g: Game = serde_json::from_value(old).unwrap();
    g.migrate(w).unwrap();
    g
}
fn execute(w: &World, g: &mut Game, d: Deal, weekly: bool) -> i64 {
    let net = g.quote(w, d).unwrap().net(d);
    g.apply(w, Exchange(d, net, weekly)).unwrap();
    net
}
#[test]
fn every_foreign_government_starts_neutral() {
    let (w, mut g, d) = start();
    for a in 0..20 {
        for b in 0..20 {
            assert_eq!(g.diplomacy.opinion[a][b], if a == b { 100 } else { 0 });
        }
        for (i, p) in g.provinces.iter().enumerate() {
            if p.owner != a {
                assert_eq!(g.approval(i, a), 0);
            }
        }
    }
    let before = g.approval(d.home, g.region);
    g.apply(&w, Tax(d.home, 99)).unwrap();
    assert!(g.approval(d.home, g.region) < before)
}
#[test]
fn even_a_failed_attack_costs_friends_and_pacts_on_dispatch() {
    let (w, mut g, d) = start();
    g.diplomacy.opinion[TOSCANA][UMBRIA] = 42;
    g.diplomacy.opinion[ABRUZZO][UMBRIA] = ENEMY;
    g.diplomacy.opinion[LAZIO][TOSCANA] = FRIEND;
    g.diplomacy.opinion[TOSCANA][LAZIO] = FRIEND;
    g.apply(&w, ForeignPolicy(TOSCANA, Pact)).unwrap();
    let before = g.clone();
    let predicted = g.reactions(LAZIO, UMBRIA);
    let attack = |men| Send {
        from: w.id("RI"),
        to: d.other,
        kind: Attack,
        men,
    };
    assert!(g.apply(&w, attack(0)).is_err());
    assert_eq!(g, before);
    g.apply(&w, attack(1)).unwrap();
    for (who, opinion) in predicted {
        assert_eq!(g.diplomacy.opinion[who][LAZIO], opinion)
    }
    assert!(g.diplomacy.opinion[UMBRIA][LAZIO] <= -70);
    assert!(g.diplomacy.opinion[TOSCANA][LAZIO] <= CLOSED);
    assert!(g.diplomacy.opinion[ABRUZZO][LAZIO] > before.diplomacy.opinion[ABRUZZO][LAZIO]);
    assert!(g.approval(w.id("FI"), LAZIO) < 0);
    assert!(g.diplomacy.pacts.is_empty());
    assert!(g.diplomacy.block(LAZIO, TOSCANA).is_some());
    let ties = g.diplomacy.clone();
    g.apply(&w, Switch(TOSCANA)).unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.diplomacy, ties);
    assert_eq!(g.provinces[d.other].owner, UMBRIA);
}
#[test]
fn missions_use_the_original_sender_and_the_actual_government_at_arrival() {
    let (w, mut g, d) = start();
    let to = w.id("PG");
    g.diplomacy.opinion[UMBRIA][LAZIO] = 42;
    let gain = g.mission_gain(to, LAZIO, Diplomacy);
    g.apply(
        &w,
        Send {
            from: d.home,
            to,
            kind: Diplomacy,
            men: 0,
        },
    )
    .unwrap();
    g.apply(&w, Switch(ABRUZZO)).unwrap();
    g.change_owner(to, ABRUZZO);
    let actual = g.mission_gain(to, LAZIO, Diplomacy);
    assert!(actual < gain);
    let old = g.diplomacy.opinion[ABRUZZO][LAZIO];
    g.apply(&w, Next).unwrap();
    assert_eq!(g.provinces[to].influence[LAZIO], actual);
    assert_eq!(g.diplomacy.opinion[ABRUZZO][LAZIO], old + 4);
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], 42)
}
#[test]
fn pact_visit_and_embargo_change_both_treasuries_and_access() {
    let (w, mut g, _) = start();
    g.diplomacy.opinion[UMBRIA][LAZIO] = FRIEND;
    g.diplomacy.opinion[LAZIO][UMBRIA] = FRIEND;
    let income = g.income(LAZIO);
    g.apply(&w, ForeignPolicy(UMBRIA, Pact)).unwrap();
    assert_eq!(g.income(LAZIO), income + 12);
    g.tick(&w, 1440 - g.now);
    assert_eq!(g.regions[LAZIO].gold, 2450 + income + 12);
    let buyer = g.regions[LAZIO].gold;
    let seller = g.regions[UMBRIA].gold;
    g.apply(&w, ForeignPolicy(UMBRIA, Visit)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, buyer - 100);
    assert_eq!(g.regions[UMBRIA].gold, seller + 100);
    assert!(g.apply(&w, ForeignPolicy(UMBRIA, Visit)).is_err());
    g.apply(&w, ForeignPolicy(UMBRIA, Embargo)).unwrap();
    assert_eq!(g.pact_income(UMBRIA), 0);
    g.apply(&w, Switch(UMBRIA)).unwrap();
    assert!(g.apply(&w, ForeignPolicy(LAZIO, Lift)).is_err());
    assert!(g.diplomacy.block(UMBRIA, LAZIO).is_some());
    g.apply(&w, Switch(LAZIO)).unwrap();
    g.apply(&w, ForeignPolicy(UMBRIA, Lift)).unwrap();
    assert!(g.diplomacy.block(LAZIO, UMBRIA).is_none());
    g.tick(&w, 1440);
    g.apply(&w, ForeignPolicy(UMBRIA, Visit)).unwrap();
}
/// Only players trade, on the market. A town abroad does not sell or buy on its own, whoever
/// governs it and however friendly it is.
#[test]
fn towns_abroad_neither_sell_nor_buy() {
    let (w, mut g, d) = start();
    g.seat(LAZIO, "One", true).unwrap();
    g.diplomacy.pacts.push((UMBRIA, LAZIO));
    for seated in [false, true] {
        if seated {
            g.seat(UMBRIA, "Two", false).unwrap()
        }
        let before = g.clone();
        for (good, import) in [(0, true), (1, true), (2, true), (0, false), (1, false)] {
            let d = Deal { good, import, ..d };
            assert!(g.quote(&w, d).is_err());
            for net in [-50, 0, 50] {
                assert!(g.apply(&w, Exchange(d, net, false)).is_err());
                assert!(g.apply(&w, Exchange(d, net, true)).is_err());
            }
        }
        assert_eq!(g, before);
    }
}
#[test]
fn domestic_routes_and_public_works_use_local_stores() {
    let (w, mut g, d) = start();
    let target = w.id("RI");
    let transfer = Deal {
        other: target,
        partner: LAZIO,
        import: false,
        ..d
    };
    let q = g.quote(&w, transfer).unwrap();
    assert_eq!(q.value + q.duty, 0);
    let before = g.clone();
    execute(&w, &mut g, transfer, false);
    assert_eq!(g.diplomacy, before.diplomacy);
    assert_eq!(g.regions[LAZIO].gold, 2450 - q.freight);
    assert_eq!(g.camps[target].stores, before.camps[target].stores);
    let dt = g.next_event().unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(
        g.camps[target].stores[0],
        before.camps[target].stores[0] + 500 + 3 * dt
    );
    for k in 0..3 {
        let stock = g.camps[target].stores[k];
        g.apply(&w, LocalSupply(target, k)).unwrap();
        assert_eq!(g.camps[target].stores[k], stock - 1500);
        assert!(g.apply(&w, LocalSupply(target, k)).is_err());
        assert!(g.apply(&w, LocalSupply(d.other, k)).is_err());
    }
    assert!(g.approval(target, LAZIO) > before.approval(target, LAZIO));
}
#[test]
fn invalid_deals_and_stale_quotes_leave_all_state_intact() {
    let (w, mut g, d) = start();
    let d = domestic(&w, d);
    let n = g.quote(&w, d).unwrap().net(d);
    let before = g.clone();
    for cmd in [
        Exchange(
            Deal {
                home: usize::MAX,
                ..d
            },
            n,
            false,
        ),
        Exchange(Deal { other: d.home, ..d }, n, false),
        Exchange(
            Deal {
                region: UMBRIA,
                ..d
            },
            n,
            false,
        ),
        Exchange(
            Deal {
                partner: ABRUZZO,
                ..d
            },
            n,
            false,
        ),
        Exchange(Deal { good: 3, ..d }, n, false),
        Exchange(
            Deal {
                amount: i64::MAX,
                ..d
            },
            n,
            false,
        ),
        Exchange(Deal { amount: 0, ..d }, n, false),
        Exchange(Deal { amount: -100, ..d }, n, false),
        Exchange(d, n + 1, true),
        EndRoute(99),
        LocalSupply(d.home, 3),
        ForeignPolicy(20, Pact),
        ForeignPolicy(LAZIO, Visit),
        ForeignPolicy(ABRUZZO, Pact),
        ForeignPolicy(UMBRIA, Withdraw),
    ] {
        assert!(g.apply(&w, cmd).is_err());
        assert_eq!(g, before)
    }
    g.camps[d.home].stores[0] = MAX_STOCK * 5 - 499;
    assert!(g.quote(&w, d).is_err());
    g.camps[d.home].stores[0] = 0;
    g.regions[LAZIO].gold = 0;
    assert!(g.quote(&w, d).is_err());
    g.regions[LAZIO].gold = 2450;
    assert!(g.quote(&w, d).is_ok());
    g.camps[d.other].stores[0] = 499;
    assert!(g.quote(&w, d).is_err());
}
#[test]
fn seven_deliveries_replay_at_exact_midnights_across_save_and_switch() {
    let (w, mut g, d) = start();
    let d = Deal {
        other: w.id("RI"),
        partner: LAZIO,
        amount: 50,
        ..d
    };
    let price = execute(&w, &mut g, d, true);
    assert_eq!(g.next_event(), Some(g.trade.shipments[0].end - g.now));
    assert_eq!(g.route_net(LAZIO), price);
    assert!(g.apply(&w, Exchange(d, price, true)).is_err());
    g.apply(&w, Switch(ABRUZZO)).unwrap();
    assert!(g.apply(&w, EndRoute(0)).is_err());
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    copy.migrate(&w).unwrap();
    g.tick(&w, 1440 * 6);
    for _ in 0..1440 * 6 {
        copy.tick(&w, 1)
    }
    assert_eq!(copy, g);
    assert!(g.trade.routes.is_empty());
    assert_eq!(g.trade.today[LAZIO], price);
    assert_eq!(g.trade.yesterday[LAZIO], price);
    assert!(g.trade.shipments.is_empty());
    assert_eq!(
        g.log
            .iter()
            .filter(|item| item.message.contains("delivered"))
            .count(),
        7
    );
}
#[test]
fn failed_delivery_and_capture_stop_the_contract_before_payment() {
    let (w, mut g, d) = start();
    let d = domestic(&w, d);
    execute(&w, &mut g, d, true);
    let mut next = g.clone();
    next.change_owner(d.other, ABRUZZO);
    assert!(next.trade.routes.is_empty());
    let mut cancelled = g.clone();
    cancelled.apply(&w, EndRoute(0)).unwrap();
    assert!(cancelled.trade.routes.is_empty());
    let expected = g.regions[LAZIO].gold + g.income(LAZIO);
    g.apply(&w, Next).unwrap();
    assert_eq!(g.trade.routes[0].left, 6);
    // Empty the town just before the contract renews, after local production.
    g.tick(&w, 1439 - g.now);
    g.camps[d.other].stores[0] = 0;
    g.apply(&w, Next).unwrap();
    assert!(g.trade.routes.is_empty());
    assert_eq!(g.regions[LAZIO].gold, expected);
    assert_eq!(g.trade.today[LAZIO], 0);
}
#[test]
fn civilian_demand_and_shortfalls_match_midnight_forecast() {
    let (w, mut g, d) = start();
    let i = d.home;
    let mut supplied = g.clone();
    supplied.camps[i].stores = [12000; 3];
    g.camps[i].stores = [0; 3];
    g.camps[i].assigned = [0, 0, 0, 1];
    let forecast = [0, 1, 2].map(|k| supplied.forecast_stock(&w, i, k));
    for v in forecast {
        assert!(v > 0)
    }
    g.tick(&w, 960);
    supplied.tick(&w, 960);
    assert_eq!(supplied.camps[i].stores.map(|n| n / 5), forecast);
    assert_eq!(g.camps[i].stores, [0; 3]);
    let (a, b) = (&g.provinces[i], &supplied.provinces[i]);
    assert_eq!(a.jobs + 2, b.jobs);
    assert_eq!(a.wealth + 2, b.wealth);
    assert_eq!(a.happiness + 3, b.happiness);
}
#[test]
fn version_three_preserves_territory_stores_and_funds_and_initializes_ties() {
    let (w, g, _) = start();
    let mut saved = serde_json::to_value(&g).unwrap();
    saved["version"] = 3.into();
    for key in ["diplomacy", "trade"] {
        saved.as_object_mut().unwrap().remove(key);
    }
    for p in saved["provinces"].as_array_mut().unwrap() {
        p["civic"].as_object_mut().unwrap().remove("supplied");
    }
    let mut loaded: Game = serde_json::from_value(saved).unwrap();
    loaded.migrate(&w).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded.version, SAVE_VERSION);
    assert_eq!(loaded, g);
}

#[test]
fn road_and_ferry_legs_are_shared_by_goods_and_armored_payment() {
    let (w, g, d) = start();
    let d = Deal {
        other: w.id("CA"),
        partner: 19,
        good: 1,
        ..d
    };
    let mut g = legacy(&w, &g, d, 60);
    let s = &g.trade.shipments[0];
    assert!(s.trip.crossings(&w) > 0);
    assert_eq!(*s.trip.stops.first().unwrap(), w.depot(d.other));
    assert_eq!(*s.trip.stops.last().unwrap(), w.depot(d.home));
    assert_eq!(s.segment(g.now, false), (0, 0.));
    assert_eq!(s.segment(g.now, true), (s.trip.stops.len() - 2, 1.));
    let dt = s.end - g.now;
    g.apply(&w, Switch(19)).unwrap();
    g.tick(&w, dt - 1);
    assert_eq!(g.trade.incoming(d.home)[1], 100);
    assert_eq!(g.trade.receivable(19), 60);
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    copy.migrate(&w).unwrap();
    copy.apply(&w, Next).unwrap();
    g.tick(&w, 1);
    assert_eq!(copy, g);
    assert!(g.trade.shipments.is_empty());
    assert_eq!(g.trade.receivable(19), 0);
}
#[test]
fn storage_is_reserved_and_embargo_preserves_a_dispatched_load() {
    let (w, mut g, d) = start();
    g.camps[d.home].stores[0] = 5 * (MAX_STOCK - 100);
    let own = domestic(&w, d);
    assert!(g.quote(&w, own).is_ok());
    let mut g = legacy(&w, &g, d, 60);
    assert!(g.quote(&w, own).is_err());
    let dt = g.next_event().unwrap();
    g.tick(&w, dt - 1);
    assert_eq!(g.camps[d.home].stores[0], 5 * (MAX_STOCK - 100));
    g.apply(&w, ForeignPolicy(UMBRIA, Embargo)).unwrap();
    g.tick(&w, 1);
    assert_eq!(g.camps[d.home].stores[0], 5 * MAX_STOCK);
    assert_eq!(g.regions[UMBRIA].gold, 2450 + 60);
}
#[test]
fn captured_warehouse_receives_cargo_but_never_redirects_protected_payment() {
    let (w, g, d) = start();
    let mut g = legacy(&w, &g, d, 60);
    g.change_owner(d.home, ABRUZZO);
    let dt = g.next_event().unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.regions[UMBRIA].gold, 2450 + 60);
    assert_eq!(g.regions[ABRUZZO].gold, 2450);
    assert!(g.victory.progress.iter().all(|p| p.goods == 0));
    assert_eq!(g.camps[d.home].stores[0], 1800 + 4 * dt + 500);
    assert!(g.log[0].message.contains("seized"));
    assert_eq!(g.log[0].receipt, Some([LAZIO, UMBRIA]));
}
#[test]
fn invalid_shipment_or_excess_inbound_fails_validation() {
    let (w, mut g, d) = start();
    let d = domestic(&w, d);
    execute(&w, &mut g, d, false);
    let mut invalid = g.clone();
    invalid.trade.shipments[0].trip.stops[0] = usize::MAX;
    assert!(invalid.migrate(&w).is_err());
    invalid = g.clone();
    invalid.trade.shipments[0].end = g.now;
    assert!(invalid.migrate(&w).is_err());
    g.camps[d.home].stores[0] = 5 * MAX_STOCK;
    assert!(g.migrate(&w).is_err());
}

#[test]
fn tracking_skips_to_the_exact_delivery_even_after_time_has_moved() {
    let (w, g, d) = start();
    let mut g = legacy(&w, &g, d, 60);
    let s = g.trade.shipments[0].clone();
    g.apply(&w, Speed(5)).unwrap();
    g.tick(&w, 7);
    g.apply(&w, Switch(TOSCANA)).unwrap();
    assert!(g.apply(&w, AwaitShipment(s.id)).is_err());
    g.apply(&w, Switch(UMBRIA)).unwrap();
    g.apply(&w, AwaitShipment(s.id)).unwrap();
    assert_eq!(g.now, s.end);
    assert_eq!(g.speed, 0);
    assert!(g.trade.shipments.is_empty());
    assert!(g.apply(&w, AwaitShipment(s.id)).is_err());
    assert_eq!(g.now, s.end);
}

#[test]
fn new_freight_quotes_charge_for_actual_route_and_ferry_legs() {
    let (w, mut g, mut d) = start();
    d.other = w.id("CA");
    d.partner = LAZIO;
    g.change_owner(d.other, LAZIO);
    let trip = g.cargo_route(&w, d).unwrap();
    let voyages = trip.crossings(&w) as i64;
    assert!(voyages > 0);
    let quote = g.quote(&w, d).unwrap();
    assert_eq!(quote.freight, 2 * (2 + voyages + trip.km as i64 / 140));
    execute(&w, &mut g, d, true);
    g.provinces[d.home].civic.market = true;
    assert_eq!(g.trade.routes[0].quote, quote);
    assert_eq!(g.quote(&w, d).unwrap().freight, quote.freight - 2);
}

#[test]
fn players_choose_their_own_stance() {
    let (w, mut g, _) = start();
    g.seat(LAZIO, "One", true).unwrap();
    g.seat(UMBRIA, "Two", false).unwrap();
    assert!(g.apply(&w, ForeignPolicy(UMBRIA, Visit)).is_err());
    assert!(g.apply(&w, ForeignPolicy(UMBRIA, Stance(100))).is_err());
    g.apply(&w, ForeignPolicy(UMBRIA, Stance(60))).unwrap();
    g.apply(&w, ForeignPolicy(UMBRIA, Embargo)).unwrap();
    assert_eq!(g.diplomacy.opinion[LAZIO][UMBRIA], 60);
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], 0);
    g.apply(&w, Declare(UMBRIA)).unwrap();
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], 0);
    assert!(g.diplomacy.block(LAZIO, UMBRIA).is_some());
}
