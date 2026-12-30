use versalis::{
    capital::{HAPPINESS, MOVE_DAYS},
    game::{Command::*, Game, Mission::*, START},
    geo::{CAPITALS, World},
    reputation::{WAR_COST, resistance_pct, siege_pct},
    sight::View,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
/// Give a government an exact reputation in a province.
fn regard(g: &mut Game, i: usize, r: usize, value: u32) {
    let p = &mut g.provinces[i];
    (p.happiness, p.jobs, p.wealth, p.taxes) = (100, 100, 100, 0);
    p.influence[r] = value;
    assert_eq!(g.reputation(i, r), value);
}
fn send(from: usize, to: usize, kind: versalis::game::Mission) -> versalis::game::Command {
    Send {
        from,
        to,
        kind,
        men: 0,
    }
}
fn reload(g: &Game, w: &World) -> Game {
    let mut v: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
    v.migrate(w).unwrap();
    v
}

#[test]
fn a_good_name_makes_conquest_faster_and_a_bad_one_slower() {
    assert_eq!([0, 15, 30, 65, 100].map(siege_pct), [125, 112, 100, 75, 50]);
    assert_eq!([0, 30, 100].map(resistance_pct), [120, 100, 80]);
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let army = [40, 0, 0, 0, 0];
    let entry = w.places[tr].areas[0];
    let mut forecasts = vec![];
    for value in [0, 30, 99] {
        regard(&mut g, tr, LAZIO, value);
        let b = g.battle(LAZIO, tr, army);
        assert!(b.won());
        let time = g.siege_estimate(&w, LAZIO, entry, army).unwrap();
        forecasts.push((b.defense, time));
    }
    assert!(
        forecasts
            .windows(2)
            .all(|f| f[0].0 > f[1].0 && f[0].1 > f[1].1)
    );
    // The host uses the same numbers when the column arrives.
    regard(&mut g, tr, LAZIO, 90);
    g.set_army(ri, [30, 0, 0, 0, 0]);
    g.apply(
        &w,
        Send {
            from: ri,
            to: tr,
            kind: Attack,
            men: 25,
        },
    )
    .unwrap();
    let entry = *g.orders[0].trip.as_ref().unwrap().stops.last().unwrap();
    let expected = g
        .siege_estimate(&w, LAZIO, entry, g.orders[0].army)
        .unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.sieges[0].duration_pct, g.conquest_pct(tr, LAZIO));
    // The battle costs the attacker part of its good name.
    let until = g.sieges[0].until;
    g.tick(&w, until - g.now);
    assert_eq!(g.provinces[tr].influence[LAZIO], 90 - WAR_COST);
    g.tick(&w, end + expected - g.now);
    assert!(g.owns(tr));
}

#[test]
fn only_full_reputation_wins_a_province_without_a_war() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let troops = g.provinces[tr].troops;
    regard(&mut g, tr, LAZIO, 0);
    let gain = g.mission_gain(tr, LAZIO, Aid);
    // One point short: the people show everything, but the province stays.
    regard(&mut g, tr, LAZIO, 99 - gain);
    let mut near = g.clone();
    near.apply(&w, send(ri, tr, Aid)).unwrap();
    near.apply(&w, Next).unwrap();
    assert_eq!(near.reputation(tr, LAZIO), 99);
    assert!(!near.owns(tr));
    assert_eq!(near.insight(tr, LAZIO), View::Troops);
    regard(&mut g, tr, LAZIO, 100 - gain);
    g.apply(&w, send(ri, tr, Aid)).unwrap();
    g.apply(&w, Next).unwrap();
    assert!(g.owns(tr) && g.sieges.is_empty());
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
    assert_eq!(g.provinces[tr].troops, troops);
}

#[test]
fn hardship_completes_a_campaign_at_midnight_but_never_starts_one() {
    let (w, mut g) = campaign();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    for i in [tr, pg] {
        let p = &mut g.provinces[i];
        (p.happiness, p.jobs, p.wealth, p.taxes) = (0, 0, 0, 100);
    }
    // Both provinces suffer alike. Only one has heard from Lazio.
    g.provinces[tr].influence[LAZIO] = 40;
    g.tick(&w, 1440 - g.now);
    assert!(g.owns(tr) && !g.owns(pg));
    assert!(
        g.log
            .iter()
            .any(|e| e.message == "Terni joined Lazio peacefully" && e.notifies(UMBRIA))
    );
}

#[test]
fn campaigns_from_before_need_full_reputation_and_keep_their_historic_capitals() {
    let (w, mut g) = campaign();
    let aq = w.id("AQ");
    g.change_owner(aq, LAZIO);
    let mut save = serde_json::to_value(&g).unwrap();
    save.as_object_mut().unwrap().remove("capitals");
    let rules = save["rules"].as_object_mut().unwrap();
    rules.remove("joins_at");
    rules.insert("threshold".into(), 75.into());
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.rules.threshold, 100);
    for (r, code) in CAPITALS.iter().enumerate() {
        let i = w.id(code);
        if i == aq {
            // Abruzzo lost L'Aquila in that campaign and rules from another town.
            assert!(old.capital(r) != aq && old.provinces[old.capital(r)].owner == r);
        } else {
            assert_eq!(old.capital(r), i);
        }
    }
}

#[test]
fn the_player_moves_the_capital_and_its_advantages_go_with_it() {
    let (w, mut g) = campaign();
    let (rm, ri, pg) = (w.id("RM"), w.id("RI"), w.id("PG"));
    assert!(g.is_capital(rm) && !g.is_capital(ri));
    assert!(g.apply(&w, Capital(rm)).is_err());
    assert!(g.apply(&w, Capital(pg)).is_err());
    assert!(g.apply(&w, Capital(usize::MAX)).is_err());
    for i in [rm, ri] {
        let p = &mut g.provinces[i];
        (p.happiness, p.jobs, p.wealth, p.taxes) = (50, 60, 60, 20);
    }
    let (plain, proud) = (g.target(ri), g.target(rm));
    assert_eq!(proud, plain + HAPPINESS);
    let (slow, fast) = (g.conquest_pct(rm, UMBRIA), g.conquest_pct(ri, UMBRIA));
    assert_eq!(slow, 2 * fast);
    assert!(g.propaganda_pct(rm) < g.propaganda_pct(ri));

    g.apply(&w, Capital(ri)).unwrap();
    assert_eq!(g.home(&w), ri);
    assert_eq!((g.target(ri), g.target(rm)), (proud, plain));
    assert_eq!(g.conquest_pct(ri, UMBRIA), slow);
    assert_eq!(g.conquest_pct(rm, UMBRIA), fast);
    assert_eq!(g.propaganda_pct(ri), versalis::capital::PROPAGANDA_PCT);
    // Midnight applies the target the panel showed.
    let mut day = g.clone();
    day.tick(&w, 1440 - START);
    assert_eq!(day.provinces[ri].happiness, 51);

    // It may move again after a few days, and the choice survives a restart.
    assert!(g.apply(&w, Capital(rm)).is_err());
    g.tick(&w, MOVE_DAYS * 1440);
    let mut g = reload(&g, &w);
    assert_eq!(g.home(&w), ri);
    g.apply(&w, Capital(rm)).unwrap();
    assert!(g.is_capital(rm));
}

#[test]
fn a_happy_capital_shields_its_region_from_propaganda() {
    let (w, mut g) = campaign();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    assert!(g.is_capital(pg));
    g.provinces[pg].happiness = 100;
    let shielded = g.mission_gain(tr, LAZIO, Propaganda);
    g.provinces[pg].happiness = 0;
    let open = g.mission_gain(tr, LAZIO, Propaganda);
    assert_eq!(open, g.provinces[tr].welcomes(Propaganda));
    assert_eq!(shielded, open * 75 / 100);
    // Diplomats and aid are not propaganda.
    assert_eq!(
        g.mission_gain(pg, LAZIO, Aid),
        g.provinces[pg].welcomes(Aid)
    );
}

#[test]
fn a_government_that_loses_its_capital_rules_from_its_largest_town() {
    let (w, mut g) = campaign();
    let (rm, vt) = (w.id("RM"), w.id("VT"));
    g.provinces[vt].population = 9;
    g.change_owner(rm, UMBRIA);
    assert_eq!(g.capital(LAZIO), vt);
    assert!(!g.is_capital(rm));
    // It may choose another one at once, and the old capital does not come back by itself.
    let fr = w.id("FR");
    g.apply(&w, Capital(fr)).unwrap();
    g.change_owner(rm, LAZIO);
    assert_eq!(g.capital(LAZIO), fr);
    reload(&g, &w);
    let mut bad = g.clone();
    bad.capitals[LAZIO].province = w.places.len();
    assert!(bad.migrate(&w).is_err());
}

#[test]
fn the_capital_stays_put_under_attack() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(ri, [0; 5]);
    g.set_army(tr, [9, 0, 0, 0, 0]);
    g.apply(&w, Switch(UMBRIA)).unwrap();
    g.apply(
        &w,
        Send {
            from: tr,
            to: ri,
            kind: Attack,
            men: 5,
        },
    )
    .unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.sieges.len(), 1);
    g.apply(&w, Switch(LAZIO)).unwrap();
    let why = g.apply(&w, Capital(ri)).unwrap_err();
    assert!(why.contains("under attack"), "{why}");
}

#[test]
fn one_order_sets_the_tax_of_every_province_you_control() {
    let (w, mut g) = campaign();
    let tr = w.id("TR");
    let foreign = g.provinces[tr].taxes;
    assert!(g.apply(&w, TaxRegion(101)).is_err());
    g.apply(&w, TaxRegion(foreign + 1)).unwrap();
    let mut mine = g.provinces.iter().filter(|p| p.owner == LAZIO);
    assert!(mine.all(|p| p.taxes == foreign + 1));
    assert_eq!(g.provinces[tr].taxes, foreign);
}
