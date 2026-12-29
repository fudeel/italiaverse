use versalis::{
    game::{Command::*, Game, Mission::*},
    geo::World,
    peace::{PEACE_DAYS, PENALTY},
    setup::Setup,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;

/// A campaign in its opening peace, with an army in Rieti at the border of Umbria.
fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::with(&w, LAZIO, &Setup::default()).unwrap();
    g.set_army(w.id("RI"), [60, 10, 10, 0, 0]);
    (w, g)
}
fn attack(w: &World) -> versalis::game::Command {
    March {
        from: w.id("RI"),
        to: w.id("TR"),
        kind: Attack,
        army: [40, 5, 5, 0, 0],
        trespass: false,
    }
}
fn reload(w: &World, g: &Game) -> Game {
    let mut loaded: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
    loaded.migrate(w).unwrap();
    loaded
}

#[test]
fn the_peace_begins_with_the_campaign_and_ends_on_the_minute() {
    let (w, mut g) = campaign();
    let length = PEACE_DAYS * 1440;
    assert_eq!(g.peace_left(), Some(length));
    // The real date moves the start of a campaign, never the length of its peace.
    g.begin(500 * 1440 + 1111);
    assert_eq!(g.peace_left(), Some(length));
    g.tick(&w, length - 1);
    assert_eq!(g.peace_left(), Some(1));
    assert!(!g.log.iter().any(|e| e.message.contains("peace is over")));
    g.tick(&w, 5000);
    assert_eq!(g.peace_left(), None);
    let end = g.log.iter().find(|e| e.message.contains("peace is over"));
    assert_eq!(end.unwrap().at, 1111 + length);
    // A new start keeps the length that the administrator chose.
    g.apply(&w, Reset(UMBRIA)).unwrap();
    assert_eq!(g.peace_left(), Some(length));
}

#[test]
fn everybody_arms_and_spies_in_peace_without_a_penalty() {
    let (w, mut g) = campaign();
    let free = Game::new(&w, LAZIO);
    let tr = w.id("TR");
    let spy = PostSpy(tr, versalis::espionage::Focus::Troops);
    g.apply(&w, spy).unwrap();
    g.apply(
        &w,
        Send {
            from: w.id("RM"),
            to: tr,
            kind: Propaganda,
            men: 0,
        },
    )
    .unwrap();
    assert!(g.peace.broken.is_empty());
    for r in 0..20 {
        assert!(!g.penalized(r, g.now));
        assert_eq!(g.budget(r).taxes, free.budget(r).taxes);
    }
}

#[test]
fn whoever_attacks_in_peace_pays_until_it_ends() {
    let (w, mut g) = campaign();
    let mut free = g.clone();
    free.peace = Default::default();
    let (rm, tr) = (w.id("RM"), w.id("TR"));
    let (budget, power) = (g.budget(LAZIO), g.influence_income(LAZIO));
    assert!(g.breaks_peace(LAZIO, UMBRIA));
    for game in [&mut g, &mut free] {
        game.apply(&w, attack(&w)).unwrap();
    }
    assert!(g.broke_peace(LAZIO) && !g.broke_peace(UMBRIA));
    assert!(
        g.log
            .iter()
            .any(|e| e.message.contains("broke the opening peace"))
    );
    // Troops at 40% of their speed take two and a half times as long.
    let time = |g: &Game| g.orders[0].end - g.orders[0].start;
    assert_eq!(time(&g), time(&free) * 5 / 2);
    // Attack and defense fall to 40%.
    let army = g.orders[0].army;
    let [tired, fit] = [&g, &free].map(|g| g.battle(LAZIO, tr, army));
    assert_eq!(tired.attack, fit.attack * 40 / 100);
    assert_eq!(tired.defense, fit.defense);
    let camps = [&g, &free].map(|g| g.battle(UMBRIA, w.id("RI"), army));
    assert!(camps[0].defense * 100 <= camps[1].defense * 50);
    assert_eq!(camps[0].attack, camps[1].attack);
    // Sites and workers make 40%, people and troops use 160%.
    for k in 0..3 {
        assert_eq!(g.crafted(rm, k), free.crafted(rm, k) * 40 / 100);
        assert_eq!(g.produced(&w, rm, k), free.produced(&w, rm, k) * 40 / 100);
        assert_eq!(g.used(rm, k), free.used(rm, k) * 160 / 100);
    }
    let after = g.budget(LAZIO);
    assert!((after.taxes - budget.taxes * 40 / 100).abs() <= 5);
    assert!((after.upkeep - free.budget(LAZIO).upkeep * 160 / 100).abs() <= 5);
    assert_eq!(g.influence_income(LAZIO), power * 40 / 100);
    // The attacked pay nothing, not even when they strike back.
    assert_eq!(g.budget(UMBRIA).taxes, free.budget(UMBRIA).taxes);
    assert!(!g.breaks_peace(UMBRIA, LAZIO));
    // The penalty goes away with the peace, and the war stays.
    g = reload(&w, &g);
    assert!(g.penalized(LAZIO, g.now));
    g.tick(&w, g.peace_left().unwrap());
    assert!(!g.penalized(LAZIO, g.now));
    assert_eq!(g.vigor(LAZIO, g.now), 100);
    assert!(g.crafted(rm, 0) == free.crafted(rm, 0));
}

#[test]
fn a_conquest_that_breaks_the_peace_takes_sixty_percent_longer() {
    let (w, mut g) = campaign();
    let tr = w.id("TR");
    g.set_army(tr, Default::default());
    let mut free = g.clone();
    free.peace = Default::default();
    let mut forecasts = vec![];
    for game in [&mut g, &mut free] {
        game.apply(&w, attack(&w)).unwrap();
        let o = &game.orders[0];
        let (end, entry) = (o.end, *o.trip.as_ref().unwrap().stops.last().unwrap());
        // The same stages add up to the forecast, also those that run after the peace.
        let time = game.siege_estimate_at(&w, LAZIO, entry, o.army, end);
        forecasts.push(end + time.unwrap());
        game.tick(&w, end - game.now);
    }
    let area = |g: &Game| g.sieges[0].until - g.sieges[0].since;
    assert_eq!(area(&g), area(&free) * (100 + PENALTY) / 100);
    let forecast = forecasts[0];
    while g.provinces[tr].owner != LAZIO {
        g.apply(&w, Next).unwrap();
        assert!(g.now <= forecast);
    }
    assert_eq!(g.now, forecast);
}

#[test]
fn what_the_end_of_the_peace_interrupts_goes_on_at_full_pace() {
    let (w, mut g) = campaign();
    g.tick(&w, PEACE_DAYS * 1440 - 60);
    let mut free = g.clone();
    free.peace = Default::default();
    for game in [&mut g, &mut free] {
        game.apply(&w, attack(&w)).unwrap()
    }
    let time = |g: &Game| g.orders[0].end - g.now;
    // An hour of the slow march covers 24 minutes of the usual one.
    assert_eq!(time(&g), time(&free) + 36);
    // Under weather the same holds, whatever the sky does.
    g.climate = 7;
    let trip = g.orders[0].trip.clone().unwrap();
    let army = g.orders[0].army;
    let slow = g.journey(&w, LAZIO, &trip, army, 0.);
    g.peace.broken.clear();
    let usual = g.journey(&w, LAZIO, &trip, army, 0.);
    assert!(slow > usual && slow <= usual + 60, "{slow} {usual}");
}

#[test]
fn troops_and_sieges_under_way_slow_down_when_the_peace_breaks() {
    let (w, mut g) = campaign();
    let transfer = March {
        from: w.id("RM"),
        to: w.id("LT"),
        kind: Transfer,
        army: [1, 0, 0, 0, 0],
        trespass: false,
    };
    g.apply(&w, transfer).unwrap();
    let rest = g.orders[0].end - g.now;
    g.tick(&w, rest / 2);
    let left = g.orders[0].end - g.now;
    let before = g.orders[0].progress(g.now);
    g.apply(&w, Declare(TOSCANA)).unwrap();
    let o = &g.orders[0];
    assert_eq!(o.end - g.now, left * 5 / 2);
    // The column stays where it is on its road.
    assert!((o.progress(g.now) - before).abs() < 0.01);
    assert_eq!(g.peace.broken, [(LAZIO, g.now)]);
}

#[test]
fn a_day_under_penalty_ends_the_same_in_any_steps() {
    let (w, mut g) = campaign();
    g.apply(&w, attack(&w)).unwrap();
    let mut slow = g.clone();
    g.tick(&w, 4 * 1440);
    for _ in 0..4 * 1440 / 32 {
        slow.tick(&w, 32)
    }
    assert_eq!(g, slow);
    let forecast = {
        let mut g = g.clone();
        g.peace.until = g.now + 700;
        g.peace.broken = vec![(LAZIO, g.now - 1)];
        g.now += 1;
        let i = w.id("LT");
        let expected = g.forecast_stock(&w, i, 0);
        g.tick(&w, 1440 - g.now % 1440);
        (expected, g.camps[i].stores[0] / 5)
    };
    assert!((forecast.0 - forecast.1).abs() <= 1, "{forecast:?}");
}

#[test]
fn old_campaigns_have_no_opening_peace() {
    let (w, g) = campaign();
    let mut save = serde_json::to_value(&g).unwrap();
    save.as_object_mut().unwrap().remove("peace");
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.peace_left(), None);
    // A damaged one is refused.
    let mut bad = g.clone();
    bad.peace.broken = vec![(20, 500)];
    assert!(bad.migrate(&w).is_err());
}
