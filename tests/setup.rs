use versalis::{
    camp::count,
    game::{Command, Game, Rules},
    geo::World,
    peace::PEACE_DAYS,
    setup::Setup,
    victory::Path,
};

fn world() -> World {
    World::new(include_str!("../data/italy.topo.json"))
}

#[test]
fn a_new_campaign_uses_the_default_setup() {
    let w = world();
    // The rules alone start without weather and without the opening peace.
    let setup = Setup {
        peace: 0,
        ..Default::default()
    };
    assert_eq!(Game::new(&w, 11), Game::with(&w, 11, &setup).unwrap());
    let g = Game::with(&w, 11, &Setup::default()).unwrap();
    assert_eq!(g.peace_left(), Some(PEACE_DAYS * 1440));
}

#[test]
fn an_administrator_decides_what_every_region_starts_with() {
    let w = world();
    let setup = Setup {
        gold: 9000,
        power: 300,
        tokens: 5,
        goods: [100, 200, 300, 11, 12, 13, 14, 15],
        army: [20, 0, 3],
        workers: 24,
        rules: Rules {
            travel_pct: 50,
            ..Default::default()
        },
        focus: Some(Path::Commerce),
        season: 30,
        peace: 12,
    };
    let mut g = Game::with(&w, 0, &setup).unwrap();
    for r in 0..20 {
        assert_eq!((g.regions[r].gold, g.regions[r].power), (9000, 300));
        let d = &g.network.regions[r];
        assert_eq!(d.tokens, 5);
        assert_eq!(d.reserve[3..], [11, 12, 13, 14, 15]);
        let towns = || {
            (0..w.places.len())
                .filter(|&i| w.places[i].region == r)
                .map(|i| &g.camps[i])
        };
        assert_eq!(towns().map(|c| count(c.army)).sum::<u32>(), 23);
        assert_eq!(towns().map(|c| c.workers).sum::<u32>(), 24);
        assert!(towns().all(|c| c.stores == [500, 1000, 1500]));
    }
    assert_eq!(g.rules.travel_pct, 50);
    assert_eq!(g.victory.focus, Some(Path::Commerce));
    assert_eq!(g.peace_left(), Some(12 * 1440));
    // The campaign is a valid one: it saves, loads and runs over its first midnights.
    let text = serde_json::to_string(&g).unwrap();
    let mut loaded: Game = serde_json::from_str(&text).unwrap();
    loaded.migrate(&w).unwrap();
    g.apply(&w, Command::Advance(3 * 1440)).unwrap();
    assert!(!g.victory.finished());
}

#[test]
fn a_short_season_ends_with_the_best_score() {
    let w = world();
    let setup = Setup {
        season: 7,
        focus: Some(Path::Score),
        ..Default::default()
    };
    let mut g = Game::with(&w, 0, &setup).unwrap();
    g.apply(&w, Command::Advance(8 * 1440)).unwrap();
    let result = g.victory.result.as_ref().unwrap();
    assert_eq!(result.at, 7 * 1440);
    assert_eq!(result.wins[0].path, Path::Score);
    // A finished campaign with a short season still loads.
    let text = serde_json::to_string(&g).unwrap();
    let mut loaded: Game = serde_json::from_str(&text).unwrap();
    loaded.migrate(&w).unwrap();
}

#[test]
fn setups_outside_the_limits_are_refused() {
    let w = world();
    let refuse = |f: fn(&mut Setup)| {
        let mut s = Setup::default();
        f(&mut s);
        assert!(Game::with(&w, 0, &s).is_err());
    };
    refuse(|s| s.gold = -1);
    refuse(|s| s.goods[0] = 10_000);
    refuse(|s| s.goods[7] = -1);
    refuse(|s| s.army[2] = 501);
    refuse(|s| s.workers = 25);
    refuse(|s| s.workers = 0);
    refuse(|s| s.season = 6);
    refuse(|s| s.peace = -1);
    refuse(|s| s.peace = 366);
    refuse(|s| s.rules.threshold = 0);
    assert!(Game::with(&w, 20, &Setup::default()).is_err());
}
