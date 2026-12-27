use versalis::{
    camp::MAX_STOCK,
    catalog::{GOODS, PRICES},
    espionage::{Operation, WINDOW},
    game::{Command, Game},
    geo::World,
    production::{COMMON, RARE},
};

const LAZIO: usize = 11;
const DAY: i64 = 1440;

fn setup() -> (World, Game) {
    let mut w = World::new(include_str!("../data/italy.topo.json"));
    w.municipalities(include_str!("../data/comuni.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
fn midnight(g: &mut Game, w: &World) {
    g.tick(w, DAY - g.now % DAY)
}
fn reserve(g: &Game, k: usize) -> i64 {
    g.network.regions[LAZIO].reserve[k]
}

#[test]
fn every_province_has_a_speciality_and_rare_goods_need_a_deposit() {
    let (w, g) = setup();
    for (i, p) in w.places.iter().enumerate() {
        let best = p.resources[0];
        assert_eq!(g.product(&w, i), best, "{}", p.code);
        for k in COMMON {
            let n = w.yields(i, k);
            assert!(n > 0, "{} makes some of everything common", p.code);
            assert!(!w.suits(i, k) || n >= 3 * PRICES.production.common[k]);
        }
        for k in RARE {
            assert_eq!(w.yields(i, k) > 0, w.suits(i, k), "{}", p.code)
        }
        let mut goods = p.resources.clone();
        goods.sort();
        goods.dedup();
        assert_eq!(goods.len(), p.resources.len(), "{}", p.code);
    }
    let rare = |i: usize| RARE.iter().any(|&k| w.suits(i, k));
    for r in 0..20 {
        assert!((0..w.places.len()).any(|i| w.places[i].region == r && rare(i)))
    }
    for k in RARE {
        let n = (0..w.places.len()).filter(|&i| w.suits(i, k)).count();
        assert!((8..=25).contains(&n), "{n} provinces have good {k}")
    }
}
#[test]
fn only_the_owner_assigns_a_good_that_the_province_can_make() {
    let (w, mut g) = setup();
    let (latina, viterbo) = (w.id("LT"), w.id("VT"));
    let refused = |g: &mut Game, i: usize, k: usize| {
        let before = g.clone();
        assert!(g.apply(&w, Command::Produce(i, k)).is_err());
        assert_eq!(*g, before)
    };
    for k in RARE {
        refused(&mut g, latina, k)
    }
    let same = g.product(&w, latina);
    refused(&mut g, latina, same);
    refused(&mut g, latina, GOODS);
    refused(&mut g, w.id("MI"), 0);
    refused(&mut g, usize::MAX, 0);
    assert_eq!(g.product(&w, viterbo), 7);
    g.apply(&w, Command::Produce(viterbo, 0)).unwrap();
    assert_eq!(g.product(&w, viterbo), 0);
    let setup = PRICES.production.setup_minutes;
    assert_eq!(g.setup_left(viterbo), setup);
    g.tick(&w, setup);
    assert_eq!(g.setup_left(viterbo), 0);
}
#[test]
fn a_change_pays_the_work_so_far_and_starts_after_the_setup() {
    let (w, mut g) = setup();
    let i = w.id("VT");
    midnight(&mut g, &w);
    let day = w.yields(i, 7);
    let before = reserve(&g, 7);
    // Half a day of silicon, then iron.
    g.tick(&w, DAY / 2);
    assert_eq!(reserve(&g, 7), before);
    g.apply(&w, Command::Produce(i, 4)).unwrap();
    assert_eq!(reserve(&g, 7), before + day / 2);
    // Turning back at once is paid nothing twice.
    g.apply(&w, Command::Produce(i, 7)).unwrap();
    g.apply(&w, Command::Produce(i, 4)).unwrap();
    assert_eq!(reserve(&g, 7), before + day / 2);
    // Frosinone makes iron too.
    let iron = reserve(&g, 4) + w.yields(w.id("FR"), 4);
    let left = DAY / 2 - PRICES.production.setup_minutes;
    midnight(&mut g, &w);
    assert_eq!(reserve(&g, 4), iron + w.yields(i, 4) * left / DAY);
    let full = reserve(&g, 4) + g.daily_net(&w, i, 4) + g.daily_net(&w, w.id("FR"), 4);
    midnight(&mut g, &w);
    assert_eq!(reserve(&g, 4), full);
    assert_eq!(reserve(&g, 7), before + day / 2);
}
#[test]
fn towns_receive_food_wood_and_stone_while_people_work() {
    let (w, mut g) = setup();
    let i = w.id("VT");
    let idle = g.hourly(&w, i, 0);
    g.apply(&w, Command::Produce(i, 0)).unwrap();
    assert_eq!(g.hourly(&w, i, 0), idle + w.yields(i, 0) / 24);
    let stores = |g: &Game| g.camps[i].stores[0];
    let start = stores(&g);
    let setup = PRICES.production.setup_minutes;
    let forecast = g.forecast_stock(&w, i, 0);
    // One jump and many small steps end in the same place.
    let mut slow = g.clone();
    for _ in 0..(setup + 60) / 5 {
        slow.tick(&w, 5)
    }
    g.tick(&w, setup);
    assert_eq!(stores(&g), start + idle * 5 * setup / 60);
    g.tick(&w, 60);
    assert_eq!(
        stores(&g),
        start + idle * 5 * (setup + 60) / 60 + w.yields(i, 0) * 5 / 24
    );
    assert_eq!(stores(&slow), stores(&g));
    midnight(&mut g, &w);
    assert_eq!(stores(&g) / 5, forecast);
    // A full storehouse takes no more.
    g.camps[i].stores[0] = MAX_STOCK * 5;
    g.tick(&w, 60);
    assert_eq!(stores(&g), MAX_STOCK * 5);
}
#[test]
fn sabotage_and_conquest_stop_the_sites() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    let umbria = g.provinces[i].owner;
    assert_eq!(g.product(&w, i), 4);
    midnight(&mut g, &w);
    g.regions[LAZIO].power = 999;
    g.regions[LAZIO].gold = 9999;
    g.network.regions[LAZIO].completed.push("agents".into());
    g.apply(&w, Command::Spy(i, Operation::Sabotage)).unwrap();
    let hit = versalis::catalog::item("spy_sabotage").minutes;
    let iron = |g: &Game, r: usize| g.network.regions[r].reserve[4];
    let before = iron(&g, umbria);
    g.tick(&w, hit);
    // The work until then is paid, and nothing while the sites are closed.
    let paid = before + w.yields(i, 4) * hit / DAY;
    assert_eq!(iron(&g, umbria), paid);
    assert_eq!(g.daily_net(&w, i, 4), 0);
    g.tick(&w, WINDOW - 1);
    assert_eq!(iron(&g, umbria), paid);
    g.tick(&w, 1);
    assert!(g.daily_net(&w, i, 4) > 0);
    // Whoever takes the province sets it to work again.
    let lazio = iron(&g, LAZIO);
    g.change_owner(i, LAZIO);
    assert_eq!(g.setup_left(i), PRICES.production.setup_minutes);
    assert_eq!(iron(&g, LAZIO), lazio);
    assert_eq!(g.product(&w, i), 4);
}
#[test]
fn older_campaigns_start_with_the_speciality_of_each_province() {
    let (w, g) = setup();
    let mut save = serde_json::to_value(&g).unwrap();
    for c in save["camps"].as_array_mut().unwrap() {
        let c = c.as_object_mut().unwrap();
        c.remove("product").unwrap();
        c.remove("product_from").unwrap();
    }
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    old.tick(&w, 100 * DAY - old.now);
    let i = w.id("VT");
    let held = reserve(&old, 7);
    let mut later: Game = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    later.migrate(&w).unwrap();
    assert_eq!(later, old);
    // Only the last day counts, however long ago the campaign began.
    later.camps[i].product_from = 0;
    midnight(&mut later, &w);
    assert_eq!(reserve(&later, 7), (held + w.yields(i, 7)).min(MAX_STOCK));
    // A good that does not exist never loads.
    later.camps[i].product = Some(GOODS);
    assert!(later.migrate(&w).is_err())
}
#[test]
fn farms_and_mines_stand_in_municipalities_of_their_province() {
    let (w, _) = setup();
    for (i, p) in w.places.iter().enumerate() {
        for k in 0..GOODS {
            let sites = w.worksites(i, k);
            assert_eq!(sites, w.worksites(i, k));
            assert!(!sites.is_empty() && sites.len() <= 5, "{}", p.code);
            for (n, &j) in sites.iter().enumerate() {
                assert_eq!(w.comuni[j].province, i);
                assert!(!sites[..n].contains(&j))
            }
        }
        let best = p.resources[0];
        let poor = COMMON.into_iter().find(|&k| !w.suits(i, k));
        if let Some(k) = poor {
            assert!(
                w.worksites(i, best).len() > w.worksites(i, k).len(),
                "{}",
                p.code
            )
        }
    }
}
