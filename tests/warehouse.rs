use versalis::{
    catalog::item,
    economy::{DELIVERIES, Deal},
    game::{Command, Game},
    geo::World,
    network::{RoadOrder, Site, SiteAction},
    warehouse::{MAX_TRUCKS, trucks_for},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    g.regions[LAZIO].gold = 5000;
    g.network.regions[LAZIO].tokens = 500;
    g.network.regions[LAZIO].reserve[3..].fill(900);
    (w, g)
}
fn build(w: &World, g: &mut Game, a: usize, id: &str) -> Result<(), String> {
    g.apply(w, Command::Junction(RoadOrder::Build(a, id.into())))
}
fn rush(w: &World, g: &mut Game, a: usize, id: &str) {
    build(w, g, a, id).unwrap();
    let key = g.network.nodes[&a].job.as_ref().unwrap().key;
    g.apply(w, Command::Junction(RoadOrder::Rush(a, key)))
        .unwrap()
}
fn reload(g: &Game, w: &World) -> Game {
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    copy.migrate(w).unwrap();
    copy
}
/// Food from Rome to another town of Lazio.
fn transfer(w: &World, amount: i64) -> Deal {
    Deal {
        region: LAZIO,
        home: w.id("RM"),
        other: w.id("LT"),
        partner: LAZIO,
        good: 0,
        amount,
        import: false,
    }
}
fn send(w: &World, g: &mut Game, d: Deal, daily: bool) -> i64 {
    let net = g.quote(w, d).unwrap().net(d);
    g.apply(w, Command::Exchange(d, net, daily)).unwrap();
    net
}
#[test]
fn warehouses_stand_only_in_the_capital_of_an_own_province() {
    let (w, mut g) = setup();
    let rome = w.id("RM");
    let town = w.depot(rome);
    let road = *w.places[rome]
        .areas
        .iter()
        .find(|&&a| w.junction(a))
        .unwrap();
    assert!(build(&w, &mut g, road, "warehouse").is_err());
    assert!(build(&w, &mut g, w.depot(w.id("TR")), "warehouse").is_err());
    assert!(build(&w, &mut g, usize::MAX, "warehouse").is_err());
    assert!(build(&w, &mut g, town, "barricade").is_err());
    assert!(build(&w, &mut g, town, "truck").is_err());
    build(&w, &mut g, town, "warehouse").unwrap();
    // It takes its time, and one job at a time.
    assert!(build(&w, &mut g, town, "truck").is_err());
    let mut g = reload(&g, &w);
    g.tick(&w, item("warehouse").minutes);
    assert!(g.network.nodes[&town].warehouse);
    assert_eq!(g.sites_at(&w, town), [Site::Warehouse]);
    assert!(build(&w, &mut g, town, "warehouse").is_err());
    build(&w, &mut g, town, "truck").unwrap();
    // Nobody else learns of the trucks.
    let seen = g.look(&w, UMBRIA);
    assert!(
        seen.network
            .nodes
            .get(&town)
            .is_none_or(|n| n.trucks == 0 && n.job.is_none())
    );
}
#[test]
fn own_trucks_carry_goods_free_of_freight_and_return_on_arrival() {
    let (w, mut g) = setup();
    let d = transfer(&w, 200);
    let town = w.depot(d.home);
    let hired = g.quote(&w, d).unwrap();
    assert!(hired.freight > 0);
    rush(&w, &mut g, town, "warehouse");
    rush(&w, &mut g, town, "truck");
    assert_eq!(trucks_for(200), 2);
    // One truck is too few for 200 units.
    assert_eq!(g.quote(&w, d).unwrap(), hired);
    rush(&w, &mut g, town, "truck");
    assert_eq!(g.free_trucks(&w, d.home), 2);
    let gold = g.regions[LAZIO].gold;
    assert_eq!(send(&w, &mut g, d, false), 0);
    assert_eq!(g.regions[LAZIO].gold, gold);
    assert_eq!(g.free_trucks(&w, d.home), 0);
    assert!(g.quote(&w, transfer(&w, 50)).unwrap().freight > 0);
    let manage = RoadOrder::Manage {
        area: town,
        site: Site::Warehouse,
        action: SiteAction::Demolish,
    };
    assert!(g.apply(&w, Command::Junction(manage.clone())).is_err());
    let mut g = reload(&g, &w);
    let left = g.trade.shipments[0].end - g.now;
    g.tick(&w, left);
    assert_eq!(g.free_trucks(&w, d.home), 2);
    g.apply(&w, Command::Junction(manage)).unwrap();
    assert_eq!(g.network.nodes[&town].trucks, 0);
}
/// Any number of units travels between own towns, and towns abroad buy whole lots.
#[test]
fn own_provinces_send_each_other_what_they_like() {
    let (w, mut g) = setup();
    let price = |g: &Game, n: i64| g.quote(&w, transfer(&w, n)).map(|q| q.freight);
    for n in [0, -1, 501] {
        assert!(price(&g, n).is_err(), "{n}");
    }
    // A part of a lot costs as much as all of it.
    assert_eq!(price(&g, 1), price(&g, 50));
    assert_eq!(price(&g, 51), price(&g, 100));
    let d = transfer(&w, 37);
    let held = |g: &Game, i: usize| g.camps[i].stores[0];
    let before = held(&g, d.home);
    send(&w, &mut g, d, false);
    assert_eq!(held(&g, d.home), before - 37 * 5);
    let mut g = reload(&g, &w);
    assert_eq!(g.trade.shipments[0].deal, d);
    let left = g.trade.shipments[0].end - g.now;
    let mut empty = g.clone();
    empty.trade.shipments.clear();
    g.tick(&w, left);
    empty.tick(&w, left);
    assert_eq!(held(&g, d.other), held(&empty, d.other) + 37 * 5);
    let abroad = Deal {
        other: w.id("PG"),
        partner: UMBRIA,
        ..transfer(&w, 60)
    };
    assert!(g.quote(&w, abroad).is_err());
}
#[test]
fn daily_routes_keep_their_trucks_until_the_last_cargo_arrives() {
    let (w, mut g) = setup();
    let d = transfer(&w, 100);
    let town = w.depot(d.home);
    rush(&w, &mut g, town, "warehouse");
    rush(&w, &mut g, town, "truck");
    g.camps[d.home].stores[0] = 40_000;
    send(&w, &mut g, d, true);
    assert_eq!(g.trade.routes[0].trucks, 1);
    assert_eq!(g.free_trucks(&w, d.home), 0);
    // A route that is stopped frees its truck once the cargo on the road is there.
    let mut stopped = reload(&g, &w);
    stopped.apply(&w, Command::EndRoute(0)).unwrap();
    assert_eq!(stopped.free_trucks(&w, d.home), 0);
    let left = stopped.trade.shipments[0].end - stopped.now;
    stopped.tick(&w, left);
    assert_eq!(stopped.free_trucks(&w, d.home), 1);
    for day in 1..i64::from(DELIVERIES) {
        g.camps[d.other].stores[0] = 5_000;
        g.camps[d.home].stores[0] = 40_000;
        g.tick(&w, day * 1440 - g.now);
        assert_eq!(g.free_trucks(&w, d.home), 0);
    }
    assert!(g.trade.routes.is_empty());
    let left = g.trade.shipments[0].end - g.now;
    g.tick(&w, left);
    assert_eq!(g.free_trucks(&w, d.home), 1);
}
#[test]
fn a_fallen_town_loses_the_trucks_on_the_road() {
    let (w, mut g) = setup();
    let d = transfer(&w, 100);
    let town = w.depot(d.home);
    rush(&w, &mut g, town, "warehouse");
    for _ in 0..3 {
        rush(&w, &mut g, town, "truck")
    }
    send(&w, &mut g, d, false);
    g.change_owner(d.home, UMBRIA);
    assert_eq!(g.network.nodes[&town].trucks, 2);
    assert_eq!(g.trucks_out(d.home), 0);
    let g = reload(&g, &w);
    assert!(g.network.nodes[&town].warehouse);
}
#[test]
fn a_warehouse_keeps_a_limited_number_of_trucks() {
    let (w, mut g) = setup();
    let town = w.depot(w.id("RM"));
    rush(&w, &mut g, town, "warehouse");
    for _ in 0..MAX_TRUCKS {
        rush(&w, &mut g, town, "truck")
    }
    assert!(build(&w, &mut g, town, "truck").is_err());
    g.network.nodes.get_mut(&town).unwrap().trucks += 1;
    assert!(g.migrate(&w).is_err());
}
#[test]
fn old_warehouses_move_into_town_with_everything_in_them() {
    let (w, mut g) = setup();
    let rome = w.id("RM");
    let roads: Vec<usize> = w.places[rome]
        .areas
        .iter()
        .copied()
        .filter(|&a| w.junction(a))
        .take(2)
        .collect();
    for (n, &a) in roads.iter().enumerate() {
        let node = g.network.nodes.entry(a).or_default();
        node.province = rome;
        node.warehouse = true;
        node.stock[n] = 300;
        node.barricade = n == 0;
    }
    let g = reload(&g, &w);
    let n = &g.network.nodes[&w.depot(rome)];
    assert!(n.warehouse);
    assert_eq!(n.stock[..3], [300, 300, 0]);
    assert!(g.network.nodes[&roads[0]].barricade);
    assert!(roads.iter().all(|a| !g.network.nodes[a].warehouse));
    assert_eq!(g, reload(&g, &w));
}
#[test]
fn the_daily_net_matches_what_midnight_changes() {
    let (w, mut g) = setup();
    // A town with loggers, and the goods its region shares.
    let i = (0..w.places.len())
        .find(|&i| g.owns(i) && g.product(&w, i) == 1)
        .expect("Lazio has a forest");
    let sites = w.yields(i, 1);
    assert_eq!(g.made(&w, i, 1), g.camps[i].hourly(1, g.scale) * 24 + sites);
    assert_eq!(g.daily_net(&w, i, 1), g.made(&w, i, 1) - g.used(i, 1));
    assert!(g.daily_net(&w, i, 1) > w.yields(i, 1) / 2);
    for k in 3..8 {
        assert_eq!(g.daily_net(&w, i, k), 0)
    }
    g.tick(&w, 1440 - g.now % 1440);
    g.camps[i].stores = [15_000; 3];
    let shared = g.network.regions[LAZIO].reserve;
    let net = [0, 1, 2].map(|k| 3000 + g.daily_net(&w, i, k));
    g.tick(&w, 1440);
    assert_eq!(g.camps[i].stores.map(|v| v / 5), net);
    assert_eq!(g.network.regions[LAZIO].reserve[1], shared[1]);
    // The balance of the region is the sum of its provinces and of nobody else.
    for k in 0..8 {
        let (made, used) = g.balance(&w, LAZIO, k);
        let own = (0..w.places.len()).filter(|&i| g.owns(i));
        assert_eq!(made - used, own.map(|i| g.daily_net(&w, i, k)).sum::<i64>());
        assert!(k < 3 || used == 0);
    }
}
#[test]
fn computer_governments_sell_what_they_have_plenty_of() {
    let (w, mut g) = setup();
    g.network.regions[UMBRIA].reserve[3] = 600;
    g.network.regions[UMBRIA].reserve[4] = 0;
    g.tick(&w, 1440);
    let listings = &g.network.commerce.listings;
    assert!(listings.iter().all(|l| l.owner != LAZIO));
    // Food, wood and stone are always for sale by somebody.
    assert!((0..3).all(|k| listings.iter().any(|l| l.good == k)));
    let own: Vec<_> = listings.iter().filter(|l| l.owner == UMBRIA).collect();
    assert!(own.iter().all(|l| l.good != 4));
    let oil = own.iter().find(|l| l.good == 3).unwrap();
    let (listing, qty, price) = (oil.id, oil.qty, oil.price.amount);
    let gold = g.regions[LAZIO].gold;
    let held = g.network.regions[LAZIO].reserve[3];
    let province = w.id("RM");
    let buy = versalis::logistics::Action::Take { listing, province };
    g.apply(&w, Command::Trade(buy)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, gold - price);
    assert_eq!(g.arriving(province, 3), qty);
    let mut g = reload(&g, &w);
    g.tick(&w, 4320);
    assert!(g.network.regions[LAZIO].reserve[3] >= held + qty);
    // What nobody bought goes back without a word.
    assert!(g.log.iter().all(|e| !e.message.contains("came_back")));
}
