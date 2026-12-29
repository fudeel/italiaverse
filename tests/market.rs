use serde_json::{Value, json};
use versalis::{
    camp::MAX_STOCK,
    catalog::HOURS_48,
    coalitions::Action as Group,
    diplomacy::Policy,
    game::{Command, Game, MAX_FUNDS},
    geo::World,
    logistics::{Action, Audience, Payment},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const FOOD: usize = 0;
const OIL: usize = 3;
const IRON: usize = 4;

fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for r in [LAZIO, UMBRIA, TOSCANA] {
        g.seat(r, &format!("User{r}"), r == LAZIO).unwrap();
        g.regions[r].gold = 1000;
        g.network.regions[r].reserve[3..].fill(100);
    }
    (w, g)
}
fn reload(g: &Game, w: &World) -> Game {
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    copy.migrate(w).unwrap();
    assert_eq!(g, &copy);
    copy
}
fn gold(amount: i64) -> Payment {
    Payment { good: None, amount }
}
fn units(good: usize, amount: i64) -> Payment {
    let good = Some(good);
    Payment { good, amount }
}
/// A government asks for goods, or offers them, from its capital.
fn post(
    w: &World,
    g: &mut Game,
    r: usize,
    wanted: bool,
    lot: Payment,
    price: Payment,
    audience: Audience,
) -> Result<u32, String> {
    g.region = r;
    let order = Action::Post {
        province: g.home(w),
        wanted,
        good: lot.good.unwrap(),
        qty: lot.amount,
        price,
        audience,
    };
    g.apply(w, Command::Trade(order))?;
    Ok(g.network.commerce.listings.last().unwrap().id)
}
fn take(w: &World, g: &mut Game, r: usize, listing: u32) -> Result<(), String> {
    g.region = r;
    let province = g.home(w);
    g.apply(w, Command::Trade(Action::Take { listing, province }))
}
fn buy(w: &World, g: &mut Game, r: usize, listing: u32, qty: i64) -> Result<(), String> {
    g.region = r;
    let province = g.home(w);
    g.apply(
        w,
        Command::Trade(Action::Buy {
            listing,
            province,
            qty,
        }),
    )
}
/// Pay a computer government with goods instead of gold.
fn swap(
    w: &World,
    g: &mut Game,
    r: usize,
    listing: u32,
    lot: i64,
    good: usize,
) -> Result<(), String> {
    g.region = r;
    let province = g.home(w);
    let order = Action::Swap {
        listing,
        province,
        qty: lot,
        good,
    };
    g.apply(w, Command::Trade(order))
}
/// Goods are paid with goods only by whoever has a warehouse.
fn depot(w: &World, g: &mut Game, r: usize) {
    let town = g.capital(r);
    let node = g.network.nodes.entry(w.depot(town)).or_default();
    (node.province, node.warehouse) = (town, true);
}
fn close(w: &World, g: &mut Game, r: usize, id: u32) -> Result<(), String> {
    g.region = r;
    g.apply(w, Command::Trade(Action::Close(id)))
}
fn arrive(w: &World, g: &mut Game) {
    let end = g.network.commerce.loads[0].end;
    g.tick(w, end - g.now);
    assert!(g.network.commerce.loads.is_empty());
}
/// Whether the newest event that a government sees also notifies it.
fn told(g: &Game, r: usize) -> bool {
    let e = g.log.iter().find(|e| e.visible(r)).unwrap();
    e.at == g.now && e.notifies(r)
}

#[test]
fn a_request_pays_at_once_and_the_goods_come_on_their_own() {
    let (w, mut g) = setup();
    let ask = |g: &mut Game| {
        post(
            &w,
            g,
            LAZIO,
            true,
            units(OIL, 30),
            gold(400),
            Audience::Market,
        )
    };
    let id = ask(&mut g).unwrap();
    assert_eq!(g.regions[LAZIO].gold, 600);
    // Everybody sees it and it stays open, also over a restart.
    assert_eq!(g.view(5).network.commerce.listings.len(), 1);
    let mut g = reload(&g, &w);
    g.tick(&w, 2 * HOURS_48);
    let before = g.clone();
    assert!(take(&w, &mut g, LAZIO, id).is_err());
    take(&w, &mut g, UMBRIA, id).unwrap();
    assert!(told(&g, LAZIO));
    assert_eq!(g.regions[UMBRIA].gold, before.regions[UMBRIA].gold + 400);
    let held = |g: &Game, r: usize| g.network.regions[r].reserve[OIL];
    assert_eq!(held(&g, UMBRIA), held(&before, UMBRIA) - 30);
    assert_eq!(held(&g, LAZIO), held(&before, LAZIO));
    assert_eq!(g.arriving(g.capital(LAZIO), OIL), 30);
    // Only the first one to accept trades.
    assert!(take(&w, &mut g, TOSCANA, id).is_err());
    let mut g = reload(&g, &w);
    let night = g.now / 1440;
    arrive(&w, &mut g);
    assert_eq!(g.now / 1440, night);
    assert_eq!(held(&g, LAZIO), held(&before, LAZIO) + 30);
    assert_eq!(g.victory.progress[LAZIO].goods, 30);
    assert_eq!(g.victory.progress[UMBRIA].partners, 1 << LAZIO);
}
#[test]
fn nobody_promises_more_than_there_is() {
    let (w, mut g) = setup();
    depot(&w, &mut g, LAZIO);
    depot(&w, &mut g, UMBRIA);
    g.region = LAZIO;
    let before = g.clone();
    for price in [
        gold(1001),
        gold(0),
        gold(-5),
        gold(i64::MAX),
        units(IRON, 101),
        units(OIL, 5),
        units(8, 5),
    ] {
        let lot = units(OIL, 10);
        assert!(post(&w, &mut g, LAZIO, true, lot, price, Audience::Market).is_err());
        assert_eq!(g, before);
    }
    for lot in [units(OIL, 101), units(OIL, 0), units(FOOD, MAX_STOCK + 1)] {
        assert!(post(&w, &mut g, LAZIO, false, lot, gold(5), Audience::Market).is_err());
        assert_eq!(g, before);
    }
    // Neither does whoever accepts.
    let lot = units(OIL, 90);
    let ask = post(&w, &mut g, LAZIO, true, lot, gold(9), Audience::Market).unwrap();
    let price = units(IRON, 90);
    let sale = post(&w, &mut g, LAZIO, false, lot, price, Audience::Market).unwrap();
    g.network.regions[UMBRIA].reserve[OIL] = 89;
    g.network.regions[UMBRIA].reserve[IRON] = 89;
    g.region = UMBRIA;
    let before = g.clone();
    for id in [ask, sale, 999] {
        assert!(take(&w, &mut g, UMBRIA, id).is_err());
        assert_eq!(g, before);
    }
}
#[test]
fn a_sale_takes_any_good_and_goes_to_the_buyer() {
    let (w, mut g) = setup();
    depot(&w, &mut g, LAZIO);
    depot(&w, &mut g, UMBRIA);
    let lot = units(OIL, 40);
    let price = units(IRON, 25);
    let id = post(&w, &mut g, LAZIO, false, lot, price, Audience::Market).unwrap();
    let stock = |g: &Game, r: usize, k| g.network.regions[r].reserve[k];
    assert_eq!(stock(&g, LAZIO, OIL), 60);
    take(&w, &mut g, UMBRIA, id).unwrap();
    assert_eq!(stock(&g, LAZIO, IRON), 125);
    assert_eq!(stock(&g, UMBRIA, IRON), 75);
    assert_eq!(stock(&g, UMBRIA, OIL), 100);
    arrive(&w, &mut g);
    assert!(told(&g, UMBRIA));
    assert_eq!(stock(&g, UMBRIA, OIL), 140);
}
#[test]
fn goods_for_goods_take_a_warehouse_on_both_sides() {
    let (w, mut g) = setup();
    let (lot, price) = (units(OIL, 40), units(IRON, 25));
    let one = Audience::Player(UMBRIA);
    let before = g.clone();
    assert!(!g.barters(LAZIO));
    assert!(post(&w, &mut g, LAZIO, false, lot, price, one).is_err());
    assert_eq!(g, before);
    // Gold needs no warehouse.
    let id = post(&w, &mut g, LAZIO, false, lot, gold(9), one).unwrap();
    close(&w, &mut g, LAZIO, id).unwrap();
    // One that is under construction does not count yet.
    depot(&w, &mut g, LAZIO);
    let town = w.depot(g.capital(LAZIO));
    g.network.nodes.get_mut(&town).unwrap().warehouse = false;
    assert!(post(&w, &mut g, LAZIO, false, lot, price, one).is_err());
    depot(&w, &mut g, LAZIO);
    let id = post(&w, &mut g, LAZIO, false, lot, price, one).unwrap();
    let before = g.clone();
    assert!(take(&w, &mut g, UMBRIA, id).is_err());
    g.region = LAZIO;
    assert_eq!(g, before);
    depot(&w, &mut g, UMBRIA);
    take(&w, &mut g, UMBRIA, id).unwrap();
    assert_eq!(g.network.regions[LAZIO].reserve[IRON], 125);
}
#[test]
fn computer_governments_take_goods_instead_of_gold() {
    let (w, mut g) = setup();
    g.open_market(&w);
    let sale = |g: &Game, k: usize| {
        let mut all = g.network.commerce.listings.iter();
        all.find(|l| l.good == k && !g.human(l.owner))
            .unwrap()
            .clone()
    };
    let wood = sale(&g, 1);
    let before = g.clone();
    assert!(swap(&w, &mut g, LAZIO, wood.id, 50, FOOD).is_err());
    depot(&w, &mut g, LAZIO);
    // Nor for itself, for a good that does not exist or for more than there is.
    for (id, qty, good) in [
        (wood.id, 50, 1),
        (wood.id, 50, 8),
        (wood.id, 0, FOOD),
        (wood.id, wood.qty + 1, FOOD),
        (999, 50, FOOD),
    ] {
        assert!(swap(&w, &mut g, LAZIO, id, qty, good).is_err());
    }
    assert_eq!(g.network.commerce, before.network.commerce);
    let price = g.in_goods(&wood.part(50).unwrap(), FOOD).unwrap().price;
    let (food, gold) = (g.funds(LAZIO, Some(FOOD)), g.regions[LAZIO].gold);
    let paid = g.funds(wood.owner, Some(FOOD));
    swap(&w, &mut g, LAZIO, wood.id, 50, FOOD).unwrap();
    assert_eq!(price.good, Some(FOOD));
    assert_eq!(g.funds(LAZIO, Some(FOOD)), food - price.amount);
    assert_eq!(g.regions[LAZIO].gold, gold);
    assert!(g.funds(wood.owner, Some(FOOD)) > paid);
    assert_eq!(g.arriving(g.home(&w), 1), 50);
    let left = g.network.commerce.listings.iter();
    assert_eq!(
        left.clone().find(|l| l.id == wood.id).unwrap().qty,
        wood.qty - 50
    );
    let mut g = reload(&g, &w);
    // A player names the price of an own offer.
    let id = post(
        &w,
        &mut g,
        UMBRIA,
        false,
        units(OIL, 10),
        Payment {
            good: None,
            amount: 5,
        },
        Audience::Market,
    )
    .unwrap();
    assert!(swap(&w, &mut g, LAZIO, id, 10, FOOD).is_err());
}
/// Whoever swaps a good away and back has less of it than before.
#[test]
fn nobody_gains_by_swapping_in_circles() {
    let (w, mut g) = setup();
    g.open_market(&w);
    for _ in 0..3 {
        g.tick(&w, 1440 - g.now % 1440);
    }
    let sales: Vec<_> = g.network.commerce.listings.clone();
    let sales = sales.into_iter().filter(|l| !g.human(l.owner));
    // The least of a good that buys a unit of another.
    let mut rate = [[f64::MAX; 8]; 8];
    for l in sales {
        for (k, row) in rate.iter_mut().enumerate() {
            if let Some(l) = g.in_goods(&l, k) {
                row[l.good] = row[l.good].min(l.unit_price())
            }
        }
    }
    for via in 0..8 {
        for a in 0..8 {
            for b in 0..8 {
                rate[a][b] = rate[a][b].min(rate[a][via] * rate[via][b])
            }
        }
    }
    assert!(rate[FOOD][1] < f64::MAX);
    for (k, row) in rate.iter().enumerate() {
        assert!(row[k] >= 1., "{k} {}", row[k])
    }
}
#[test]
fn food_comes_from_the_warehouse_and_then_from_the_fullest_town() {
    let (w, mut g) = setup();
    let (rome, latina) = (w.id("RM"), w.id("LT"));
    for i in 0..g.camps.len() {
        if g.owns(i) {
            g.camps[i].stores[FOOD] = 500
        }
    }
    g.camps[latina].stores[FOOD] = 2000;
    let node = g.network.nodes.entry(w.depot(rome)).or_default();
    node.province = rome;
    node.warehouse = true;
    node.stock[FOOD] = 50;
    let all = g.funds(LAZIO, Some(FOOD));
    let lot = units(FOOD, 250);
    let id = post(&w, &mut g, LAZIO, false, lot, gold(5), Audience::Market).unwrap();
    assert_eq!(g.network.nodes[&w.depot(rome)].stock[FOOD], 0);
    assert_eq!(g.camps[latina].stores[FOOD], 1000);
    assert_eq!(g.camps[rome].stores[FOOD], 500);
    assert_eq!(g.funds(LAZIO, Some(FOOD)), all - 250);
    close(&w, &mut g, LAZIO, id).unwrap();
    assert_eq!(g.funds(LAZIO, Some(FOOD)), all);
    // More of it comes from all towns, down to the same level.
    let lot = units(FOOD, 600);
    let mut even = g.clone();
    even.network.nodes.get_mut(&w.depot(rome)).unwrap().stock[FOOD] = 0;
    post(&w, &mut even, LAZIO, false, lot, gold(5), Audience::Market).unwrap();
    let own = (0..even.camps.len()).filter(|&i| even.provinces[i].owner == LAZIO);
    let stores: Vec<_> = own.map(|i| even.camps[i].stores[FOOD] / 5).collect();
    let (least, most) = (stores.iter().min().unwrap(), stores.iter().max().unwrap());
    assert!(*least > 0 && most - least <= 1, "{stores:?}");
    let lot = units(FOOD, 250);
    // A full town passes the rest on.
    let home = g.home(&w);
    g.camps[home].stores[FOOD] = MAX_STOCK * 5;
    let ask = post(&w, &mut g, LAZIO, true, lot, gold(5), Audience::Market).unwrap();
    g.camps[w.id("PG")].stores[FOOD] = 5000;
    let all = g.funds(LAZIO, Some(FOOD));
    take(&w, &mut g, UMBRIA, ask).unwrap();
    let left = g.network.commerce.loads[0].end - g.now;
    let camps = g.camps.clone();
    g.tick(&w, left);
    assert!(g.funds(LAZIO, Some(FOOD)) >= all + 250);
    assert!((0..camps.len()).any(|i| {
        i != home && g.owns(i) || g.provinces[i].owner == LAZIO && g.camps[i] != camps[i]
    }));
    reload(&g, &w);
}
#[test]
fn a_coalition_keeps_its_listings_to_itself() {
    let (w, mut g) = setup();
    let lot = units(OIL, 10);
    let team = Audience::Coalition;
    assert!(post(&w, &mut g, LAZIO, true, lot, gold(50), team).is_err());
    let group = |g: &mut Game, r: usize, order| {
        g.region = r;
        g.apply(&w, Command::CoalitionOrder(order)).unwrap()
    };
    let found = Group::Create {
        name: "Central".into(),
        charter: String::new(),
        open: true,
    };
    group(&mut g, LAZIO, found);
    assert!(post(&w, &mut g, LAZIO, true, lot, gold(50), team).is_err());
    let id = g.membership(LAZIO).unwrap().id;
    group(&mut g, LAZIO, Group::Invite(id, UMBRIA));
    group(&mut g, UMBRIA, Group::Respond(id, true));
    let ask = post(&w, &mut g, LAZIO, true, lot, gold(50), team).unwrap();
    let sale = post(&w, &mut g, LAZIO, false, lot, gold(50), team).unwrap();
    assert_eq!(g.view(UMBRIA).network.commerce.listings.len(), 2);
    assert_eq!(g.view(LAZIO).network.commerce.listings.len(), 2);
    assert!(g.view(TOSCANA).network.commerce.listings.is_empty());
    assert!(take(&w, &mut g, TOSCANA, ask).is_err());
    assert!(take(&w, &mut g, TOSCANA, sale).is_err());
    take(&w, &mut g, UMBRIA, ask).unwrap();
    take(&w, &mut g, UMBRIA, sale).unwrap();
}
#[test]
fn a_request_for_one_player_notifies_and_can_be_declined() {
    let (w, mut g) = setup();
    let lot = units(OIL, 10);
    let one = Audience::Player(UMBRIA);
    for nobody in [LAZIO, 3, 20, usize::MAX] {
        let to = Audience::Player(nobody);
        assert!(post(&w, &mut g, LAZIO, true, lot, gold(50), to).is_err());
    }
    let id = post(&w, &mut g, LAZIO, true, lot, gold(50), one).unwrap();
    assert!(told(&g, UMBRIA));
    assert_eq!(g.network.commerce.addressed(UMBRIA).count(), 1);
    // Others learn nothing of it.
    let other = g.view(TOSCANA);
    assert!(other.network.commerce.listings.is_empty());
    assert!(other.log.iter().all(|e| e.icon != "coins"));
    assert!(take(&w, &mut g, TOSCANA, id).is_err());
    assert!(close(&w, &mut g, TOSCANA, id).is_err());
    assert_eq!(g.regions[LAZIO].gold, 950);
    close(&w, &mut g, UMBRIA, id).unwrap();
    assert!(told(&g, LAZIO));
    assert_eq!(g.regions[LAZIO].gold, 1000);
    assert!(take(&w, &mut g, UMBRIA, id).is_err());
    let id = post(&w, &mut g, LAZIO, true, lot, gold(50), one).unwrap();
    take(&w, &mut g, UMBRIA, id).unwrap();
    assert_eq!(g.network.commerce.addressed(UMBRIA).count(), 0);
}
#[test]
fn war_and_embargo_close_the_market_between_two_governments() {
    let (w, mut g) = setup();
    let lot = units(OIL, 10);
    let id = post(&w, &mut g, LAZIO, true, lot, gold(50), Audience::Market).unwrap();
    g.region = LAZIO;
    g.regions[LAZIO].power = 100;
    g.apply(&w, Command::ForeignPolicy(UMBRIA, Policy::Embargo))
        .unwrap();
    assert!(take(&w, &mut g, UMBRIA, id).is_err());
    let one = Audience::Player(UMBRIA);
    assert!(post(&w, &mut g, LAZIO, true, lot, gold(50), one).is_err());
    take(&w, &mut g, TOSCANA, id).unwrap();
}
#[test]
fn whoever_leaves_or_falls_takes_nothing_along() {
    let (w, mut g) = setup();
    let lot = units(OIL, 10);
    let one = Audience::Player(UMBRIA);
    post(&w, &mut g, LAZIO, true, lot, gold(50), one).unwrap();
    post(&w, &mut g, UMBRIA, true, lot, gold(70), Audience::Market).unwrap();
    let mut left = g.clone();
    left.unseat(UMBRIA);
    assert!(left.network.commerce.listings.is_empty());
    assert_eq!(left.regions[LAZIO].gold, 1000);
    assert_eq!(left.regions[UMBRIA].gold, 1000);
    // Goods still find the capital of whoever lost the town they were for.
    let (rieti, rome) = (w.id("RI"), w.id("RM"));
    g.region = LAZIO;
    let order = Action::Post {
        province: rieti,
        wanted: true,
        good: FOOD,
        qty: 20,
        price: gold(10),
        audience: Audience::Market,
    };
    g.apply(&w, Command::Trade(order)).unwrap();
    let id = g.network.commerce.listings.last().unwrap().id;
    g.change_owner(rieti, UMBRIA);
    take(&w, &mut g, TOSCANA, id).unwrap();
    assert_eq!(g.network.commerce.loads[0].terms.province, rome);
    g.change_owner(rome, UMBRIA);
    arrive(&w, &mut g);
    reload(&g, &w);
    for i in 0..g.provinces.len() {
        if g.provinces[i].owner == UMBRIA {
            g.change_owner(i, TOSCANA)
        }
    }
    assert!(g.network.commerce.listings.is_empty());
}
/// Sales by the unit, deliveries paid on arrival and agreements between warehouses.
#[test]
fn older_campaigns_keep_their_goods_and_payments() {
    let (w, mut g) = setup();
    let lot = units(OIL, 10);
    let id = post(&w, &mut g, LAZIO, true, lot, gold(50), Audience::Market).unwrap();
    take(&w, &mut g, UMBRIA, id).unwrap();
    let mut save = serde_json::to_value(&g).unwrap();
    let c = &mut save["network"]["commerce"];
    c["listings"] = json!([{"id":70,"seller":LAZIO,"province":w.id("RM"),"good":OIL,"qty":7,
        "unit":6,"until":g.now+100}]);
    c["links"] = json!([[LAZIO, UMBRIA]]);
    c["pending"] = json!([]);
    c["offers"] = json!([{"id":71,"receiver":UMBRIA,"province":0,"to":0,"good":0,"qty":5,
        "pay":"Money","reward":10}]);
    c["routes"] = json!([]);
    let terms = &mut c["loads"][0]["terms"];
    terms["id"] = 72.into();
    terms["pay"] = "Tokens".into();
    terms["reward"] = 5.into();
    let line =
        json!({"at":0,"icon":"coins","place":null,"message":"\u{2}logistics.gone\u{1f}7\u{3}"});
    let Value::Array(log) = &mut save["log"] else {
        panic!()
    };
    log.push(line);
    let lines = log.len();
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.log.len(), lines - 1);
    assert_eq!(
        old.network.regions[UMBRIA].tokens,
        g.network.regions[UMBRIA].tokens + 5
    );
    let l = &old.network.commerce.listings[0];
    assert_eq!((l.owner, l.wanted, l.price), (LAZIO, false, gold(42)));
    let mut old = reload(&old, &w);
    old.regions[UMBRIA].gold = MAX_FUNDS;
    take(&w, &mut old, UMBRIA, 70).unwrap();
    assert_eq!(old.regions[LAZIO].gold, g.regions[LAZIO].gold + 42);
    // A sale that nobody took still ends when it was due.
    let mut late = g.clone();
    let sale = post(&w, &mut late, LAZIO, false, lot, gold(9), Audience::Market).unwrap();
    let l = late.network.commerce.listings.last_mut().unwrap();
    assert_eq!(l.id, sale);
    l.until = late.now + 100;
    late.tick(&w, 100);
    assert!(late.network.commerce.listings.iter().all(|l| l.id != sale));
    assert_eq!(late.network.regions[LAZIO].reserve[OIL], 100);
}
#[test]
fn a_buyer_takes_a_part_and_the_rest_keeps_its_price() {
    let (w, mut g) = setup();
    let lot = units(OIL, 90);
    let id = post(&w, &mut g, UMBRIA, false, lot, gold(100), Audience::Market).unwrap();
    for qty in [0, -5, 91] {
        assert!(buy(&w, &mut g, LAZIO, id, qty).is_err());
    }
    // 40 of 90 units for 100 gold cost 44.4, and the buyer pays what is above a full coin.
    buy(&w, &mut g, LAZIO, id, 40).unwrap();
    assert_eq!((g.regions[LAZIO].gold, g.regions[UMBRIA].gold), (955, 1045));
    assert_eq!(g.arriving(g.home(&w), OIL), 40);
    let left = &g.network.commerce.listings[0];
    assert_eq!((left.id, left.qty, left.price), (id, 50, gold(56)));
    assert_eq!(left.posted, Some((90, 100)));
    assert!((left.unit_price() - 100. / 90.).abs() < 1e-9);
    let mut g = reload(&g, &w);
    // A second part comes at the first price, however small it is.
    buy(&w, &mut g, TOSCANA, id, 9).unwrap();
    assert_eq!(g.regions[TOSCANA].gold, 990);
    // The seller gets back what nobody bought.
    let held = g.network.regions[UMBRIA].reserve[OIL];
    close(&w, &mut g, UMBRIA, id).unwrap();
    assert_eq!(g.network.regions[UMBRIA].reserve[OIL], held + 41);
    assert!(g.network.commerce.listings.is_empty());
    assert_eq!(g.network.commerce.loads.len(), 2);
    // All of an offer costs exactly what it says.
    let lot = units(IRON, 30);
    let id = post(&w, &mut g, UMBRIA, false, lot, gold(77), Audience::Market).unwrap();
    let before = g.regions[LAZIO].gold;
    buy(&w, &mut g, LAZIO, id, 30).unwrap();
    assert_eq!(g.regions[LAZIO].gold, before - 77);
    assert!(g.network.commerce.listings.is_empty());
    // Whoever asked for goods gets all of them at once.
    let lot = units(IRON, 30);
    let id = post(&w, &mut g, UMBRIA, true, lot, gold(60), Audience::Market).unwrap();
    assert!(buy(&w, &mut g, LAZIO, id, 10).is_err());
    take(&w, &mut g, LAZIO, id).unwrap();
}
#[test]
fn the_trucks_of_the_warehouse_take_a_sale_to_its_buyer() {
    let (w, mut g) = setup();
    g.region = UMBRIA;
    let base = g.home(&w);
    let depot = w.depot(base);
    let n = g.network.nodes.entry(depot).or_default();
    (n.province, n.warehouse, n.trucks) = (base, true, 3);
    let lot = units(OIL, 60);
    let id = post(&w, &mut g, UMBRIA, false, lot, gold(60), Audience::Market).unwrap();
    // Nothing leaves before somebody buys.
    assert_eq!(g.free_trucks(&w, base), 3);
    buy(&w, &mut g, LAZIO, id, 10).unwrap();
    let load = &g.network.commerce.loads[0];
    assert_eq!((load.base, load.trucks), (base, 1));
    assert_eq!(g.free_trucks(&w, base), 2);
    // The buyer does not learn how many trucks the seller has out.
    let seen = g.view(LAZIO);
    assert_eq!(seen.network.commerce.loads[0].trucks, 0);
    assert_eq!(g.view(UMBRIA).network.commerce.loads[0].trucks, 1);
    // Without a free truck the goods leave all the same.
    g.network.nodes.get_mut(&depot).unwrap().trucks = 1;
    buy(&w, &mut g, TOSCANA, id, 10).unwrap();
    assert_eq!(g.network.commerce.loads[1].trucks, 0);
    let mut g = reload(&g, &w);
    let end = g.network.commerce.loads.iter().map(|l| l.end).max();
    g.tick(&w, end.unwrap() - g.now);
    assert!(g.network.commerce.loads.is_empty());
    assert_eq!(g.free_trucks(&w, base), 1);
}
#[test]
fn computer_governments_always_sell_food_wood_and_stone() {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    let sellers = |g: &Game, k: usize| {
        let c = &g.network.commerce;
        c.listings.iter().filter(|l| l.good == k).count()
    };
    assert!(g.network.commerce.listings.is_empty());
    let spare = |g: &Game| -> i64 { (0..20).map(|r| g.funds(r, Some(FOOD))).sum() };
    let before = spare(&g);
    g.open_market(&w);
    assert!((0..3).all(|k| sellers(&g, k) >= 10));
    // The goods come from their towns, and nobody gets any for free.
    let food = g
        .network
        .commerce
        .listings
        .iter()
        .filter(|l| l.good == FOOD);
    let offered: i64 = food.map(|l| l.qty).sum();
    assert_eq!(spare(&g), before - offered);
    // The market opens once. After that every midnight brings goods.
    let once = g.clone();
    g.open_market(&w);
    assert_eq!(g, once);
    let first = g.network.commerce.listings[0].clone();
    buy(&w, &mut g, LAZIO, first.id, 1).unwrap();
    let mut g = reload(&g, &w);
    for day in 1..6 {
        g.tick(&w, 1440 - g.now % 1440);
        assert!((0..3).all(|k| sellers(&g, k) >= 10), "day {day}");
        // An offer that somebody bought a part of is full again.
        assert!(
            g.network
                .commerce
                .listings
                .iter()
                .all(|l| l.posted.is_none())
        );
        g = reload(&g, &w);
    }
}
#[test]
fn open_offers_and_goods_on_the_road_survive_the_new_market() {
    let (w, mut g) = setup();
    depot(&w, &mut g, UMBRIA);
    let (iron, oil) = (units(IRON, 60), units(OIL, 20));
    post(&w, &mut g, UMBRIA, false, iron, gold(330), Audience::Market).unwrap();
    post(
        &w,
        &mut g,
        UMBRIA,
        false,
        oil,
        units(IRON, 5),
        Audience::Market,
    )
    .unwrap();
    post(
        &w,
        &mut g,
        TOSCANA,
        true,
        iron,
        gold(90),
        Audience::Player(LAZIO),
    )
    .unwrap();
    let sold = post(&w, &mut g, UMBRIA, false, oil, gold(50), Audience::Market).unwrap();
    take(&w, &mut g, LAZIO, sold).unwrap();
    // As the game saved them before.
    let mut old: Value = serde_json::to_value(&g).unwrap();
    let c = old["network"]["commerce"].as_object_mut().unwrap();
    c.remove("open");
    for l in c["loads"].as_array_mut().unwrap() {
        let l = l.as_object_mut().unwrap();
        assert!(l.remove("trucks").is_some() && l.remove("base").is_some());
    }
    assert!(!old.to_string().contains("posted"));
    let mut now: Game = serde_json::from_value(old).unwrap();
    now.migrate(&w).unwrap();
    let (was, listings) = (&g.network.commerce, &now.network.commerce.listings);
    assert_eq!(&was.listings, listings);
    assert_eq!(was.loads.len(), now.network.commerce.loads.len());
    now.open_market(&w);
    let listings = &now.network.commerce.listings;
    assert_eq!(was.listings[..], listings[..3]);
    assert!(listings.len() > 3);
    let mut now = reload(&now, &w);
    arrive(&w, &mut now);
    assert_eq!(now.network.regions[LAZIO].reserve[OIL], 120);
}
