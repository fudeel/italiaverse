use versalis::{
    camp::{Kind, Task},
    catalog::{HOURS_48, TREE, item},
    coalitions::Action as Group,
    game::{Command, Game, MAX_FUNDS},
    geo::World,
    logistics::{Action as Trade, Currency, Frequency},
    network::RoadOrder,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for r in [LAZIO, UMBRIA, 1, 2, 3, 4] {
        g.seat(r, &format!("User{r}"), r == LAZIO).unwrap()
    }
    (w, g)
}
fn junction(w: &World, i: usize) -> usize {
    w.places[i]
        .areas
        .iter()
        .copied()
        .find(|&a| w.junction(a))
        .unwrap()
}
fn reload(g: &Game, w: &World) -> Game {
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    copy.migrate(w).unwrap();
    assert_eq!(g, &copy);
    copy
}
fn warehouse(w: &World, g: &mut Game, a: usize) {
    g.apply(
        w,
        Command::Junction(RoadOrder::Build(a, "warehouse".into())),
    )
    .unwrap();
    let key = g.network.nodes[&a].job.as_ref().unwrap().key;
    g.apply(w, Command::Junction(RoadOrder::Rush(a, key)))
        .unwrap();
    assert!(g.network.nodes[&a].warehouse);
}
#[test]
fn construction_refunds_half_materials_and_rushing_is_exactly_once() {
    let (w, mut g) = setup();
    let i = w.id("FR");
    let before = g.clone();
    let p = item("radar");
    let task = Command::Queue(i, Task::Build(0, Kind::Tower));
    g.apply(&w, task.clone()).unwrap();
    g.apply(&w, Command::CancelJob(i, 0)).unwrap();
    assert_eq!(
        g.camps[i].stores[1],
        before.camps[i].stores[1] - p.wood * 5 / 2
    );
    assert_eq!(
        g.network.regions[LAZIO].reserve[6],
        before.network.regions[LAZIO].reserve[6] - p.electronics / 2
    );
    assert_eq!(g.regions[LAZIO].gold, before.regions[LAZIO].gold);
    g.apply(&w, task).unwrap();
    let rush = Command::Rush(i, 1);
    g.apply(&w, rush.clone()).unwrap();
    assert_eq!(g.camps[i].slot(Kind::Tower), Some(0));
    assert_eq!(
        g.network.regions[LAZIO].tokens,
        before.network.regions[LAZIO].tokens - p.rush_tokens
    );
    let saved = reload(&g, &w);
    assert!(g.apply(&w, rush).is_err());
    assert_eq!(g, saved);
}
#[test]
fn technology_is_funded_and_prerequisites_are_authoritative() {
    let (w, mut g) = setup();
    assert_eq!(TREE.len(), 10);
    // Every project tells the player what it gives.
    assert!(TREE.iter().all(|t| !t.effects().is_empty()));
    let i = w.id("RM");
    let build = Task::Build(3, Kind::Castle);
    assert!(g.plan(i, build).is_err());
    assert!(g.apply(&w, Command::Study("fortification".into())).is_err());
    let start = g.regions[LAZIO].gold;
    let pay = Command::InvestTech("engineering".into(), 250, 0);
    g.apply(&w, pay.clone()).unwrap();
    assert_eq!(g.regions[LAZIO].gold, start - 250);
    assert_eq!(g.network.regions[LAZIO].level(), 2);
    assert!(g.apply(&w, pay).is_err());
    assert!(g.apply(&w, Command::Study("fortification".into())).is_err());
    let mut g = reload(&g, &w);
    g.tick(&w, HOURS_48);
    assert!(g.network.regions[LAZIO].completed.is_empty());
    assert_eq!(g.network.regions[LAZIO].paid("engineering"), 250);
    let at = g.now;
    g.apply(&w, Command::Study("engineering".into())).unwrap();
    assert_eq!(at, g.now);
    assert_eq!(g.network.regions[LAZIO].invested, 300);
    assert!(g.apply(&w, Command::Study("engineering".into())).is_err());
    assert_eq!(g.network.regions[LAZIO].bonus(true), 15);
    g.apply(&w, Command::Study("fortification".into())).unwrap();
    g.tick(&w, HOURS_48);
    assert_eq!(
        g.plan(i, build).unwrap().total,
        item("bunker").minutes * 85 / 100
    );
    assert_eq!(g.plan(i, Task::Research(0)).unwrap().total, 0);
    assert!(g.network.regions[UMBRIA].completed.is_empty());
}
#[test]
fn road_marches_follow_real_stops_and_survive_restart() {
    let (w, mut g) = setup();
    let i = w.id("RM");
    let a = junction(&w, i);
    let seat = w.depot(i);
    let original = g.camps[i].army;
    for (from, to) in [(seat, a), (a, seat)] {
        g.apply(
            &w,
            Command::Junction(RoadOrder::March {
                from,
                to,
                army: [1, 0, 0, 0, 0],
                attack: false,
                trespass: false,
            }),
        )
        .unwrap();
        let t = g.orders[0].trip.as_ref().unwrap();
        assert_eq!(t.stops[0], from);
        assert_eq!(*t.stops.last().unwrap(), to);
        g = reload(&g, &w);
        g.apply(&w, Command::Next).unwrap();
        if to == a {
            assert_eq!(g.at_node(&w, a), [1, 0, 0, 0, 0]);
            assert_eq!(g.road_troops(i), 1)
        }
    }
    assert_eq!(g.camps[i].army, original);
    assert_eq!(g.road_troops(i), 0);
    for r in 0..20 {
        assert!((0..w.areas.len()).any(|a| w.junction(a) && g.area_owner(&w, a) == r))
    }
    for k in [1, 3, 4, 5, 6, 7] {
        assert!((0..w.areas.len()).any(|a| w.deposit(a) == Some(k)))
    }
}
#[test]
fn market_orders_are_price_sorted_partial_immediate_and_expire() {
    let (w, mut g) = setup();
    let i = w.id("RM");
    let j = w.id("TR");
    let start = g.network.regions[LAZIO].reserve[3];
    for unit in [9, 2, 4] {
        g.apply(
            &w,
            Command::Trade(Trade::Sell {
                province: i,
                good: 3,
                qty: 10,
                unit,
            }),
        )
        .unwrap();
    }
    assert_eq!(g.network.regions[LAZIO].reserve[3], start - 30);
    let listings = &g.network.commerce.listings;
    assert_eq!(
        listings.iter().map(|l| l.unit).collect::<Vec<_>>(),
        [2, 4, 9]
    );
    let listing = listings[0].id;
    g.region = UMBRIA;
    let buy = Command::Trade(Trade::Buy {
        province: j,
        listing,
        qty: 7,
    });
    let before = g.clone();
    g.apply(&w, buy.clone()).unwrap();
    assert_eq!(g.regions[LAZIO].gold, before.regions[LAZIO].gold + 14);
    assert_eq!(g.regions[UMBRIA].gold, before.regions[UMBRIA].gold - 14);
    assert_eq!(
        g.network.regions[UMBRIA].reserve[3],
        before.network.regions[UMBRIA].reserve[3] + 7
    );
    let unchanged = reload(&g, &w);
    assert!(g.apply(&w, buy).is_err());
    assert_eq!(g, unchanged);
    // Computer governments sell their own surplus on the same market.
    let own = |g: &Game| {
        let listings = g.network.commerce.listings.iter();
        listings.filter(|l| g.human(l.seller)).count()
    };
    g.tick(&w, HOURS_48 - 1);
    assert_eq!(own(&g), 3);
    let stock = g.network.regions[LAZIO].reserve[3];
    g.tick(&w, 1);
    assert_eq!(own(&g), 0);
    assert_eq!(g.network.regions[LAZIO].reserve[3], stock + 23);
}
#[test]
fn five_member_limit_applies_to_approvals_and_invitations() {
    let (w, mut g) = setup();
    g.apply(
        &w,
        Command::CoalitionOrder(Group::Create {
            name: "Central".into(),
            charter: "Peace".into(),
            open: true,
        }),
    )
    .unwrap();
    let id = g.membership(LAZIO).unwrap().id;
    g.region = UMBRIA;
    g.apply(&w, Command::CoalitionOrder(Group::Apply(id)))
        .unwrap();
    assert!(g.view(1).network.coalitions[0].applications.is_empty());
    assert!(
        g.apply(&w, Command::CoalitionOrder(Group::Review(id, UMBRIA, true)))
            .is_err()
    );
    g.region = LAZIO;
    g.apply(&w, Command::CoalitionOrder(Group::Review(id, UMBRIA, true)))
        .unwrap();
    assert!(g.apply(&w, Command::Declare(UMBRIA)).is_err());
    for b in 1..=4 {
        g.apply(&w, Command::CoalitionOrder(Group::Invite(id, b)))
            .unwrap()
    }
    for b in 1..=3 {
        g.region = b;
        g.apply(&w, Command::CoalitionOrder(Group::Respond(id, true)))
            .unwrap()
    }
    g.region = 4;
    let before = reload(&g, &w);
    assert!(
        g.apply(&w, Command::CoalitionOrder(Group::Respond(id, true)))
            .is_err()
    );
    assert!(
        g.apply(&w, Command::CoalitionOrder(Group::Apply(id)))
            .is_err()
    );
    assert_eq!(before, g);
    assert_eq!(g.coalition(LAZIO).count_ones(), 5);
    g.region = LAZIO;
    g.apply(&w, Command::CoalitionOrder(Group::Leave(id)))
        .unwrap();
    assert_eq!(g.membership(UMBRIA).unwrap().members[0], UMBRIA);
}
#[test]
fn shipment_pays_on_arrival_repeats_and_refunds_on_capture() {
    let (w, mut g) = setup();
    let a = w.depot(w.id("RI"));
    let b = w.depot(w.id("TR"));
    warehouse(&w, &mut g, a);
    g.apply(
        &w,
        Command::Trade(Trade::Store {
            area: a,
            good: 0,
            qty: 120,
            withdraw: false,
        }),
    )
    .unwrap();
    g.region = UMBRIA;
    warehouse(&w, &mut g, b);
    g.apply(
        &w,
        Command::Trade(Trade::Request {
            to: b,
            good: 0,
            qty: 40,
            pay: Currency::Tokens,
            reward: 5,
        }),
    )
    .unwrap();
    let offer = g.network.commerce.offers[0].id;
    let send = Command::Trade(Trade::Ship {
        from: a,
        offer,
        frequency: Frequency::Daily,
    });
    let receiver = g.network.regions[UMBRIA].tokens;
    g.region = LAZIO;
    assert!(g.apply(&w, send.clone()).is_err());
    g.apply(&w, Command::Trade(Trade::Apply(UMBRIA))).unwrap();
    g.region = UMBRIA;
    g.apply(&w, Command::Trade(Trade::Reply(LAZIO, true)))
        .unwrap();
    g.region = LAZIO;
    let sender = g.network.regions[LAZIO].tokens;
    g.apply(&w, send).unwrap();
    assert_eq!(g.network.regions[LAZIO].tokens, sender);
    assert_eq!(g.network.regions[UMBRIA].tokens, receiver - 5);
    assert_eq!(g.network.nodes[&a].stock[0], 80);
    assert_eq!(g.network.nodes[&b].stock[0], 0);
    let mut g = reload(&g, &w);
    let dt = g.network.commerce.loads[0].end - g.now;
    g.tick(&w, dt);
    assert_eq!(g.network.regions[LAZIO].tokens, sender + 5);
    assert_eq!(g.network.nodes[&b].stock[0], 40);
    g.tick(&w, 1440 - dt);
    assert_eq!(g.network.nodes[&a].stock[0], 40);
    g.change_owner(w.areas[b].province, 3);
    g.tick(&w, dt);
    assert_eq!(g.network.regions[LAZIO].tokens, sender + 5);
    assert_eq!(g.network.regions[UMBRIA].tokens, receiver - 5);
    assert_eq!(g.network.nodes[&a].stock[0], 80);
    g.tick(&w, 1440);
    assert!(g.network.commerce.routes.is_empty());
}
#[test]
fn expired_sale_returns_to_seller_even_after_loss_and_rejects_bad_prices() {
    let (w, mut g) = setup();
    let i = w.id("FR");
    let initial = g.clone();
    for unit in [-1, 0, MAX_FUNDS, i64::MAX] {
        assert!(
            g.apply(
                &w,
                Command::Trade(Trade::Sell {
                    province: i,
                    good: 0,
                    qty: 5,
                    unit
                })
            )
            .is_err()
        );
        assert_eq!(g, initial)
    }
    g.apply(
        &w,
        Command::Trade(Trade::Sell {
            province: i,
            good: 0,
            qty: 12,
            unit: 2,
        }),
    )
    .unwrap();
    g.change_owner(i, UMBRIA);
    g.tick(&w, HOURS_48);
    assert_eq!(g.network.regions[LAZIO].reserve[0], 12);
}

#[test]
fn civic_work_can_be_cancelled_or_finished_only_once() {
    use versalis::field::Project::Water;
    let (w, mut g) = setup();
    let i = w.id("FR");
    let start = g.regions[LAZIO].gold;
    let tokens = g.network.regions[LAZIO].tokens;
    let site = junction(&w, i);
    let place = |area| Command::Junction(RoadOrder::Civic { area, kind: Water });
    assert!(g.apply(&w, place(w.depot(i))).is_err());
    assert!(g.apply(&w, place(junction(&w, w.id("TR")))).is_err());
    g.apply(&w, place(site)).unwrap();
    assert_eq!(g.provinces[i].civic.sites[1], Some(site));
    let finish = g.provinces[i].civic.water_end.unwrap();
    let cancel = Command::ChangeCivic(i, Water, finish, false);
    g.apply(&w, cancel.clone()).unwrap();
    assert_eq!(g.provinces[i].civic.sites[1], None);
    assert_eq!(g.regions[LAZIO].gold, start);
    g.tick(&w, 1);
    g.apply(&w, Command::Civic(i, Water)).unwrap();
    assert!(g.apply(&w, cancel).is_err());
    let mut g = reload(&g, &w);
    let rush = Command::ChangeCivic(i, Water, finish + 1, true);
    g.apply(&w, rush.clone()).unwrap();
    assert!(g.provinces[i].civic.water);
    assert!(g.apply(&w, rush).is_err());
    assert_eq!(
        g.network.regions[LAZIO].tokens,
        tokens - item("fountains").rush_tokens
    );
}
#[test]
fn old_campaign_keeps_city_stock_and_armies_without_legacy_debt() {
    let (w, g) = setup();
    let mut save = serde_json::to_value(&g).unwrap();
    save["version"] = 10.into();
    save.as_object_mut().unwrap().remove("network");
    save["treasury"]["loans"] = serde_json::json!(vec![2; 20]);
    save["treasury"]["maintenance"] = serde_json::json!(vec![50; 20]);
    let mut restored: Game = serde_json::from_value(save).unwrap();
    restored.migrate(&w).unwrap();
    assert_eq!(restored, g);
}
#[test]
fn hidden_traps_stop_a_single_invader_once() {
    let (w, mut g) = setup();
    let to = w.id("TR");
    let b = junction(&w, to);
    g.region = UMBRIA;
    assert!(g.node_plan(&w, b, "trap").is_err());
    g.network.regions[UMBRIA].completed = vec!["engineering".into(), "fortification".into()];
    g.apply(&w, Command::Junction(RoadOrder::Build(b, "trap".into())))
        .unwrap();
    g.tick(&w, item("trap").minutes);
    assert!(g.network.nodes[&b].trap);
    assert!(!g.view(LAZIO).network.nodes[&b].trap);
    assert!(g.view(LAZIO).network.regions[UMBRIA].completed.is_empty());
    let army = g.camps[to].army;
    g.region = LAZIO;
    g.apply(
        &w,
        Command::Junction(RoadOrder::March {
            from: w.depot(w.id("RI")),
            to: b,
            army: [1, 0, 0, 0, 0],
            attack: true,
            trespass: false,
        }),
    )
    .unwrap();
    let remaining = g.orders[0].end - g.now;
    g.tick(&w, remaining);
    assert!(!g.network.nodes[&b].trap);
    assert_eq!(g.camps[to].army, army);
    assert!(g.sieges.is_empty());
}

#[test]
fn weekly_shipments_reserve_space_and_close_without_cancelling_cargo() {
    let (w, mut g) = setup();
    let a = w.depot(w.id("RI"));
    let b = w.depot(w.id("TR"));
    warehouse(&w, &mut g, a);
    let initial = g.network.regions[LAZIO].reserve[3];
    g.apply(
        &w,
        Command::Trade(Trade::Store {
            area: a,
            good: 3,
            qty: 30,
            withdraw: false,
        }),
    )
    .unwrap();
    assert_eq!(g.network.regions[LAZIO].reserve[3], initial - 30);
    g.apply(&w, Command::Trade(Trade::Apply(UMBRIA))).unwrap();
    g.region = UMBRIA;
    warehouse(&w, &mut g, b);
    let space = g.storage_room(b);
    g.apply(&w, Command::Trade(Trade::Reply(LAZIO, true)))
        .unwrap();
    g.apply(
        &w,
        Command::Trade(Trade::Request {
            to: b,
            good: 3,
            qty: 10,
            pay: Currency::Bullion,
            reward: 2,
        }),
    )
    .unwrap();
    let offer = g.network.commerce.offers[0].id;
    g.region = LAZIO;
    let cmd = Command::Trade(Trade::Ship {
        from: a,
        offer,
        frequency: Frequency::Weekly,
    });
    let start = g.network.regions[LAZIO].reserve[5];
    g.apply(&w, cmd.clone()).unwrap();
    assert!(g.apply(&w, cmd).is_err());
    assert_eq!(g.storage_room(b), space - 10);
    let travel = g.network.commerce.loads[0].end - g.now;
    g.tick(&w, travel);
    assert_eq!(g.network.regions[LAZIO].reserve[5], start + 2);
    g.tick(&w, 10080 - travel - 1);
    assert_eq!(g.network.nodes[&a].stock[3], 20);
    g.tick(&w, 1);
    assert_eq!(g.network.nodes[&a].stock[3], 10);
    assert_eq!(g.storage_room(b), space - 20);
    g.region = UMBRIA;
    g.apply(&w, Command::Trade(Trade::Close(offer))).unwrap();
    assert!(g.network.commerce.routes.is_empty());
    let mut g = reload(&g, &w);
    g.tick(&w, travel);
    assert_eq!(g.network.nodes[&b].stock[3], 20);
    g.apply(
        &w,
        Command::Trade(Trade::Store {
            area: b,
            good: 3,
            qty: 20,
            withdraw: true,
        }),
    )
    .unwrap();
    assert_eq!(g.storage_room(b), space);
}

#[test]
fn placements_validate_region_and_release_the_site_on_cancellation() {
    let (w, mut g) = setup();
    let i = w.id("FR");
    let a = junction(&w, i);
    let build = |area| {
        Command::Junction(RoadOrder::Place {
            area,
            plot: 2,
            kind: Kind::Tower,
        })
    };
    let before = g.clone();
    for area in [w.depot(i), junction(&w, w.id("TR")), usize::MAX] {
        assert!(g.apply(&w, build(area)).is_err());
        assert_eq!(g, before);
    }
    g.apply(&w, build(a)).unwrap();
    assert_eq!(g.camps[i].sites[2], Some(a));
    let mut g = reload(&g, &w);
    assert!(g.apply(&w, build(a)).is_err());
    g.apply(&w, Command::CancelJob(i, 0)).unwrap();
    assert_eq!(g.camps[i].sites[2], None);
    g.apply(&w, build(a)).unwrap();
    g.apply(&w, Command::Rush(i, 1)).unwrap();
    assert_eq!(g.camps[i].sites[2], Some(a));
    g.apply(&w, Command::ClearPlot(i, 2)).unwrap();
    assert_eq!(g.camps[i].sites[2], None);
}
#[test]
fn spy_reports_are_private_time_limited_and_affect_the_target_only() {
    use versalis::{
        espionage::{Operation::*, SUPPORT, WINDOW},
        game::Mission,
    };
    let (w, mut g) = setup();
    let i = w.id("TR");
    let a = junction(&w, i);
    g.network.nodes.insert(
        a,
        versalis::network::Node {
            province: i,
            army: [0, 1, 1, 0, 0],
            trap: true,
            ..Default::default()
        },
    );
    let view = g.view(LAZIO);
    assert_eq!(view.network.nodes[&a].army, [0; 5]);
    assert_eq!(view.camps[i].army, [0; 5]);
    assert!(view.camps[i].masked_defense.is_some());
    for army in [[1, 0, 0, 0, 0], [30, 40, 50, 0, 0]] {
        assert_eq!(view.defense_at(i, army), g.defense_at(i, army));
        assert_eq!(
            view.siege_estimate(&w, LAZIO, a, army),
            g.siege_estimate(&w, LAZIO, a, army)
        );
        assert_eq!(
            versalis::camp::count(view.battle(LAZIO, i, army).survivors),
            versalis::camp::count(g.battle(LAZIO, i, army).survivors)
        );
    }
    assert!(!g.view(LAZIO).network.nodes[&a].trap);
    assert!(g.apply(&w, Command::Spy(w.id("FR"), Recon)).is_err());
    assert!(g.apply(&w, Command::Spy(usize::MAX, Secrets)).is_err());
    let base = g.mission_gain(i, LAZIO, Mission::Propaganda);
    let income = g.camps[i].hourly(0, g.scale);
    for op in [Recon, Secrets, Influence, Sabotage] {
        g.apply(&w, Command::Spy(i, op)).unwrap();
        let before = reload(&g, &w);
        assert!(g.apply(&w, Command::Spy(i, op)).is_err());
        assert_eq!(g, before);
        assert!(g.view(UMBRIA).network.spies.is_empty());
        g.tick(&w, item(op.id()).minutes - 1);
        assert!(!g.intel(LAZIO, i, op));
        g.tick(&w, 1);
        assert!(g.intel(LAZIO, i, op));
    }
    let v = g.view(LAZIO);
    assert_eq!(v.camps[i].army, g.camps[i].army);
    assert!(v.camps[i].masked_defense.is_none());
    assert_eq!(v.network.nodes[&a].army, [0, 1, 1, 0, 0]);
    assert!(v.network.nodes[&a].trap);
    assert!(!g.view(2).network.nodes[&a].trap);
    assert_eq!(
        g.mission_gain(i, LAZIO, Mission::Propaganda),
        base + SUPPORT
    );
    assert_eq!(g.camps[i].hourly(0, g.scale), 0);
    assert!(g.camps[w.id("FR")].hourly(0, g.scale) > 0);
    let mut g = reload(&g, &w);
    g.tick(&w, WINDOW);
    assert_eq!(g.camps[i].hourly(0, g.scale), income);
    assert!(!g.view(LAZIO).network.nodes[&a].trap);
    assert!(g.network.spies.is_empty());
    assert!(g.view(LAZIO).camps[i].masked_defense.is_some());
    assert_eq!(
        g.mission_gain(i, LAZIO, Mission::Propaganda),
        Mission::Propaganda.gain(&g.provinces[i]) * g.propaganda_pct(i) / 100
    );
}
#[test]
fn paid_research_in_old_saves_is_credited_once() {
    let (w, mut g) = setup();
    g.version = 11;
    let d = &mut g.network.regions[LAZIO];
    d.completed.push("ballistics".into());
    d.project = Some(("engineering".into(), g.now + HOURS_48));
    g.migrate(&w).unwrap();
    let d = &g.network.regions[LAZIO];
    assert_eq!(d.invested, 550);
    assert_eq!(d.completed.len(), 2);
    assert!(d.project.is_none());
    reload(&g, &w);
}

#[test]
fn legacy_upgrade_finishes_once_without_consuming_the_training_queue() {
    let (w, mut g) = setup();
    let i = w.id("RM");
    g.apply(&w, Command::Queue(i, Task::Train(0))).unwrap();
    let mut job = g.plan(i, Task::Research(0)).unwrap();
    let price = job.price.0;
    job.total = HOURS_48;
    job.left = 45;
    g.camps[i].queue.push(job);
    g.version = 11;
    let gold = g.regions[LAZIO].gold;
    g.migrate(&w).unwrap();
    assert_eq!(g.levels[LAZIO][0], 2);
    assert_eq!(g.camps[i].queue.len(), 1);
    assert_eq!(g.camps[i].queue[0].task, Task::Train(0));
    assert_eq!(g.network.regions[LAZIO].invested, price);
    assert_eq!(g.regions[LAZIO].gold, gold);
    reload(&g, &w);
}

#[test]
fn hostile_junction_stops_there_and_can_issue_a_separate_city_order() {
    let (w, mut g) = setup();
    let (i, j) = (w.id("RI"), w.id("TR"));
    let (a, b) = (w.depot(i), junction(&w, j));
    let city = g.camps[j].army;
    let army = [2, 1, 1, 0, 0];
    g.set_army(i, army);
    let march = |from, to, attack| {
        Command::Junction(RoadOrder::March {
            from,
            to,
            army,
            attack,
            trespass: false,
        })
    };
    g.apply(&w, march(a, b, true)).unwrap();
    assert_eq!(g.orders[0].junction, Some(b));
    let mut g = reload(&g, &w);
    g.tick(&w, g.orders[0].end - g.now);
    assert_eq!(g.provinces[j].owner, UMBRIA);
    assert_eq!(g.camps[j].army, city);
    assert!(g.sieges.is_empty());
    assert_eq!(g.military_owner(&w, b), LAZIO);
    assert_eq!(g.view(LAZIO).at_node(&w, b), army);
    assert_eq!(g.road_troops(j), 0);
    let mut g = reload(&g, &w);
    g.region = UMBRIA;
    assert!(g.apply(&w, march(b, w.depot(j), false)).is_err());
    g.region = LAZIO;
    let mut retake = g.clone();
    retake.region = UMBRIA;
    retake.set_army(j, [60, 20, 20, 0, 0]);
    retake
        .apply(
            &w,
            Command::Junction(RoadOrder::March {
                from: w.depot(j),
                to: b,
                army: [30, 10, 10, 0, 0],
                attack: true,
                trespass: false,
            }),
        )
        .unwrap();
    retake.tick(&w, retake.orders[0].end - retake.now);
    assert_eq!(retake.military_owner(&w, b), UMBRIA);
    assert_eq!(retake.camps[j].army, [30, 10, 10, 0, 0]);
    assert!(retake.sieges.is_empty());
    let mut returning = g.clone();
    returning.apply(&w, march(b, a, false)).unwrap();
    assert_eq!(returning.military_owner(&w, b), UMBRIA);
    returning.tick(&w, returning.orders[0].end - returning.now);
    assert_eq!(returning.camps[i].army, army);
    g.apply(&w, march(b, w.depot(j), true)).unwrap();
    assert_eq!(g.orders[0].region, LAZIO);
    assert!(g.orders[0].junction.is_none());
    let mut g = reload(&g, &w);
    g.tick(&w, g.orders[0].end - g.now);
    assert_eq!(g.sieges.len(), 1);
    assert_eq!(g.sieges[0].province, j);
}

#[test]
fn infrastructure_orders_use_the_held_building_and_spawn_at_its_intersection() {
    use versalis::network::{Site, SiteAction::*};
    let (w, mut g) = setup();
    let i = w.id("FR");
    let a = junction(&w, i);
    let original = g.camps[i].army;
    let place = Command::Junction(RoadOrder::Place {
        area: a,
        plot: 0,
        kind: Kind::Barracks,
    });
    g.apply(&w, place).unwrap();
    assert!(g.sites_at(&w, a).is_empty());
    g.apply(&w, Command::Rush(i, 0)).unwrap();
    let site = g.sites_at(&w, a)[0];
    assert!(matches!(site, Site::Plot(0, _)));
    let manage = |area, site, action| Command::Junction(RoadOrder::Manage { area, site, action });
    assert!(g.apply(&w, manage(w.depot(i), site, Train)).is_err());
    assert!(
        g.apply(&w, manage(junction(&w, w.id("TR")), site, Train))
            .is_err()
    );
    g.apply(&w, manage(a, site, Train)).unwrap();
    assert!(g.apply(&w, manage(a, site, Demolish)).is_err());
    let mut g = reload(&g, &w);
    g.tick(&w, item("infantry").minutes);
    assert_eq!(g.camps[i].army, original);
    assert_eq!(g.at_node(&w, a), [1, 0, 0, 0, 0]);
    g.camps[i].stores = [5000; 3];
    g.apply(&w, manage(a, site, Upgrade)).unwrap();
    g.apply(&w, Command::Rush(i, 2)).unwrap();
    assert_eq!(g.camps[i].building(0).unwrap().level, 2);
    assert!(g.apply(&w, manage(a, site, Demolish)).is_err());
    let upgraded = g.sites_at(&w, a)[0];
    g.apply(&w, manage(a, upgraded, Demolish)).unwrap();
    assert!(g.camps[i].empty(0));
    assert!(g.sites_at(&w, a).is_empty());
    assert_eq!(g.at_node(&w, a), [1, 0, 0, 0, 0]);
    let town = w.depot(i);
    warehouse(&w, &mut g, town);
    let remove = manage(town, Site::Warehouse, Demolish);
    g.network.nodes.get_mut(&town).unwrap().stock[0] = 1;
    assert!(g.apply(&w, remove.clone()).is_err());
    g.network.nodes.get_mut(&town).unwrap().stock[0] = 0;
    g.apply(&w, remove).unwrap();
    assert!(!g.network.nodes[&town].warehouse);
}
