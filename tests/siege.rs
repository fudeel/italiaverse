use versalis::{
    camp::count,
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    siege::{AREA_MINUTES, fight_minutes},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for p in &mut g.provinces {
        // A mood and a reputation that neither help nor hinder.
        (p.happiness, p.jobs, p.wealth, p.taxes) = (50, 100, 100, 0);
        p.influence[LAZIO] = 30 - p.support(LAZIO);
    }
    // Staged infantry columns travel at the same speed.
    g.set_army(w.id("RI"), [10, 0, 0, 0, 0]);
    g.set_army(w.id("TR"), [3, 0, 0, 0, 0]);
    (w, g)
}
fn attack(from: usize, to: usize, men: u32) -> versalis::game::Command {
    Send {
        from,
        to,
        kind: Attack,
        men,
    }
}
/// Advance to the arrival of the first order.
fn arrive(w: &World, g: &mut Game) {
    let end = g.orders[0].end;
    g.tick(w, end - g.now);
}

#[test]
fn undefended_areas_take_six_hours_and_twice_as_long_in_a_capital() {
    let (w, mut g) = campaign();
    let (ri, aq) = (w.id("RI"), w.id("AQ"));
    g.set_army(aq, [0; 5]);
    g.apply(&w, attack(ri, aq, 3)).unwrap();
    // The column halts in the first local area of the province, not at the seat.
    let trip = g.orders[0].trip.clone().unwrap();
    let entry = *trip.stops.last().unwrap();
    assert_eq!(w.areas[entry].province, aq);
    let estimate = g
        .siege_estimate(&w, LAZIO, entry, g.orders[0].army)
        .unwrap();
    arrive(&w, &mut g);
    let s = g.sieges[0].clone();
    assert!(!s.fighting && !g.owns(aq));
    assert_eq!(s.path[0], entry);
    assert_eq!(*s.path.last().unwrap(), w.depot(aq));
    assert!(g.is_capital(aq));
    assert_eq!(s.occupation(), 2 * AREA_MINUTES);
    assert_eq!(s.until - s.since, s.occupation());
    assert_eq!(estimate, s.occupation() * s.path.len() as i64);
    g.tick(&w, estimate - 1);
    assert!(!g.owns(aq));
    assert_eq!(g.sieges[0].taken, s.path.len() - 1);
    g.tick(&w, 1);
    assert!(g.owns(aq) && g.sieges.is_empty());
    assert_eq!(g.provinces[aq].troops, 3);
    assert!(g.log[0].message.contains("captured L'Aquila"));
}

#[test]
fn an_ordinary_seat_takes_six_hours() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    assert!(!g.is_capital(tr));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 2)).unwrap();
    arrive(&w, &mut g);
    let s = g.sieges[0].clone();
    assert_eq!(s.occupation(), AREA_MINUTES);
    g.tick(&w, AREA_MINUTES * s.path.len() as i64);
    assert!(g.owns(tr));
}

#[test]
fn the_garrison_fights_first_and_the_battle_matches_the_forecast() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let happiness = g.provinces[tr].happiness;
    let army = g.suggested_force(ri, tr).unwrap();
    let preview = g.battle(LAZIO, tr, army);
    g.apply(
        &w,
        March {
            from: ri,
            to: tr,
            kind: Attack,
            army,
            trespass: false,
        },
    )
    .unwrap();
    arrive(&w, &mut g);
    let s = g.sieges[0].clone();
    assert!(s.fighting);
    assert_eq!(
        s.until - s.since,
        fight_minutes(preview.attack, preview.defense, g.scale)
    );
    assert!(s.until - s.since >= 120);
    assert_eq!(g.provinces[tr].happiness, happiness);
    g.tick(&w, s.until - g.now);
    // Defenders are gone and the column begins to occupy the border area.
    let s = g.sieges[0].clone();
    assert!(!s.fighting && s.taken == 0);
    assert_eq!(s.army, preview.survivors);
    assert_eq!(g.provinces[tr].troops, 0);
    assert_eq!(g.provinces[tr].happiness, happiness.saturating_sub(15));
    assert_eq!(s.until - s.since, AREA_MINUTES);
    assert!(!g.owns(tr));
}

#[test]
fn a_lost_battle_ends_the_siege_and_leaves_the_defenders() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let defenders = g.provinces[tr].troops;
    g.apply(&w, attack(ri, tr, 3)).unwrap();
    arrive(&w, &mut g);
    let preview = g.battle(LAZIO, tr, g.sieges[0].army);
    assert!(!preview.won());
    let end = g.sieges[0].until;
    g.tick(&w, end - g.now);
    assert!(g.sieges.is_empty() && !g.owns(tr));
    assert_eq!(g.camps[tr].army, preview.survivors);
    assert!(g.provinces[tr].troops < defenders);
    assert!(g.log[0].message.contains("repelled"));
}

#[test]
fn defenders_who_arrive_stop_the_occupation_until_a_new_battle() {
    let (w, mut g) = campaign();
    let (ri, tr, pg) = (w.id("RI"), w.id("TR"), w.id("PG"));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 8)).unwrap();
    arrive(&w, &mut g);
    assert!(!g.sieges[0].fighting);
    // Umbria sends a relief column from Perugia.
    g.apply(&w, Switch(UMBRIA)).unwrap();
    g.apply(
        &w,
        March {
            from: pg,
            to: tr,
            kind: Transfer,
            army: [0, 1, 0, 0, 0],
            trespass: false,
        },
    )
    .unwrap();
    let relief = g.orders[0].end;
    assert!(relief < g.sieges[0].until);
    g.tick(&w, relief - g.now);
    let s = g.sieges[0].clone();
    assert!(s.fighting && s.taken == 0 && s.since == g.now);
    assert!(g.log.iter().any(|e| e.message.contains("battle resumes")));
    g.tick(&w, s.until - g.now);
    assert_eq!(g.provinces[tr].troops, 0);
    assert!(!g.sieges[0].fighting);
    assert_eq!(g.sieges[0].until - g.now, AREA_MINUTES);
}

#[test]
fn a_second_column_joins_the_siege() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 3)).unwrap();
    g.apply(&w, attack(ri, tr, 2)).unwrap();
    // Both columns left together and arrive in the same minute.
    arrive(&w, &mut g);
    assert!(g.orders.is_empty());
    assert_eq!(g.sieges.len(), 1);
    assert_eq!(g.sieges[0].men(), 5);
    while !g.sieges.is_empty() {
        g.apply(&w, Next).unwrap();
    }
    assert_eq!(g.provinces[tr].troops, 5);
}

#[test]
fn a_province_taken_meanwhile_returns_the_besiegers_to_its_garrison() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 3)).unwrap();
    arrive(&w, &mut g);
    g.change_owner(tr, LAZIO);
    g.apply(&w, Next).unwrap();
    assert!(g.sieges.is_empty());
    assert_eq!(g.provinces[tr].troops, 3);
}

#[test]
fn sieges_survive_reload_and_legacy_marches_besiege_the_seat() {
    let (w, mut g) = campaign();
    let (ri, tr, aq) = (w.id("RI"), w.id("TR"), w.id("AQ"));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 3)).unwrap();
    arrive(&w, &mut g);
    let text = serde_json::to_string(&g).unwrap();
    let mut loaded: Game = serde_json::from_str(&text).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded, g);

    // A version 6 march still follows its road to the seat and occupies only the seat.
    g.set_army(aq, [0; 5]);
    g.apply(&w, attack(ri, aq, 2)).unwrap();
    let mut save = serde_json::to_value(&g).unwrap();
    let full = g.route(
        &w,
        ri,
        aq,
        versalis::passage::Travel::Troops {
            region: LAZIO,
            target: Some(aq),
        },
    );
    save["version"] = 6.into();
    save["orders"][0]["trip"] = serde_json::to_value(&full.0).unwrap();
    save.as_object_mut().unwrap().remove("sieges");
    let mut legacy: Game = serde_json::from_value(save).unwrap();
    legacy.migrate(&w).unwrap();
    assert_eq!(legacy.version, SAVE_VERSION);
    assert!(legacy.sieges.is_empty());
    arrive(&w, &mut legacy);
    let s = legacy.siege(aq, LAZIO).unwrap();
    assert_eq!(s.path, vec![w.depot(aq)]);
    assert_eq!(s.until - s.since, 2 * AREA_MINUTES);
    assert_eq!(count(s.army), 2);
}

#[test]
fn corrupt_sieges_are_rejected() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(tr, [0; 5]);
    g.apply(&w, attack(ri, tr, 3)).unwrap();
    arrive(&w, &mut g);
    for corrupt in [
        |s: &mut versalis::siege::Siege| s.taken = s.path.len(),
        |s: &mut versalis::siege::Siege| s.path.clear(),
        |s: &mut versalis::siege::Siege| s.army = [0; 5],
        |s: &mut versalis::siege::Siege| s.path.push(0),
    ] {
        let mut bad = g.clone();
        corrupt(&mut bad.sieges[0]);
        assert!(bad.migrate(&w).is_err());
    }
}

#[test]
fn happiness_thresholds_scale_the_forecast_and_every_siege_phase() {
    let (w, g) = campaign();
    let (from, to) = (w.id("RI"), w.id("TR"));
    for (h, pct) in [
        (0, 50),
        (19, 50),
        (20, 80),
        (39, 80),
        (40, 90),
        (49, 90),
        (50, 100),
        (51, 102),
        (75, 150),
        (100, 200),
    ] {
        assert_eq!(versalis::catalog::conquest_pct(h), pct);
        let mut g = g.clone();
        let p = &mut g.provinces[to];
        p.happiness = h;
        p.influence[LAZIO] = 0;
        p.influence[LAZIO] = 30 - p.support(LAZIO);
        let army = [10, 0, 0, 0, 0];
        let battle = g.battle(LAZIO, to, army);
        g.apply(&w, attack(from, to, 10)).unwrap();
        let entry = *g.orders[0].trip.as_ref().unwrap().stops.last().unwrap();
        let expected = g.siege_estimate(&w, LAZIO, entry, army).unwrap();
        arrive(&w, &mut g);
        assert_eq!(g.sieges[0].duration_pct, pct);
        assert_eq!(
            g.sieges[0].until - g.now,
            (fight_minutes(battle.attack, battle.defense, g.scale) * pct + 99) / 100
        );
        g.tick(&w, expected - 1);
        assert!(!g.owns(to));
        g.tick(&w, 1);
        assert!(g.owns(to));
    }
}
