//! The player's own provinces in the Political view: the trust of the people, the guard against
//! spies, and borders that open and close province by province.
use versalis::{
    borders::{Action, INSULT},
    economy::Deal,
    espionage::{DAILY_POINTS, Focus, Operation, RISKS},
    game::{Command::*, Game, Mission, SAVE_VERSION},
    geo::World,
    network::RoadOrder,
    neutrality,
    passage::Travel,
    peace::Peace,
    reputation::resistance_pct,
    treaty::{Accord, Bond, Offer},
    trust::{Care as Kind, FADES, FULL, GUARD_RISK, GUARDS, PER_POINT},
};
const TOSCANA: usize = 8;
const UMBRIA: usize = 9;
const LAZIO: usize = 11;
const CAMPANIA: usize = 14;
/// Toscana on its way to a province of its own in the south.
const COLUMN: Travel = Travel::Troops {
    region: TOSCANA,
    target: None,
};

fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for r in &mut g.regions {
        r.gold = 5_000;
        r.power = 500
    }
    (w, g)
}
/// Toscana holds Caserta, so its troops have to cross Lazio.
fn corridor() -> (World, Game, [usize; 2]) {
    let (w, mut g) = setup();
    let ends = [w.id("GR"), w.id("CE")];
    g.change_owner(ends[1], TOSCANA);
    (w, g, ends)
}
fn reload(g: &Game, w: &World) -> Game {
    let mut g: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    g.migrate(w).unwrap();
    g
}
fn all_but(r: usize) -> Vec<usize> {
    (0..20).filter(|&b| b != r).collect()
}
fn set(i: usize, regions: &[usize], choice: Option<bool>) -> versalis::game::Command {
    Border(Action::Set(i, regions.to_vec(), choice))
}
fn midnight(w: &World, g: &mut Game) {
    g.tick(w, 1440 - g.now % 1440)
}
/// The provinces of a government that a march crosses.
fn crossed(w: &World, g: &Game, from: usize, to: usize, owner: usize) -> Option<Vec<usize>> {
    let trip = g.passable(w, from, to, COLUMN).ok()?;
    let mut list: Vec<usize> = trip.stops.iter().map(|&a| w.areas[a].province).collect();
    list.retain(|&i| g.provinces[i].owner == owner);
    list.dedup();
    Some(list)
}

#[test]
fn meetings_and_aid_win_trust_once_a_day_and_it_fades() {
    let (w, mut g) = setup();
    let (rome, terni) = (w.id("RM"), w.id("TR"));
    let mood = g.approval(rome, LAZIO);
    let purse = g.regions[LAZIO].clone();
    let mut trust = 0;
    for care in [Kind::Meeting, Kind::Aid] {
        let (gold, power) = g.care_cost(rome, care);
        let before = g.regions[LAZIO].clone();
        trust += g.care_gain(rome, care);
        g.apply(&w, Care(rome, care)).unwrap();
        assert_eq!(g.provinces[rome].trust, trust);
        assert_eq!(g.regions[LAZIO].gold, before.gold - gold);
        assert_eq!(g.regions[LAZIO].power, before.power - power);
        let same = g.clone();
        assert!(g.apply(&w, Care(rome, care)).is_err(), "once a day");
        assert_eq!(g, same)
    }
    assert!(g.regions[LAZIO].gold < purse.gold);
    assert_eq!(g.approval(rome, LAZIO), mood + (trust / 2) as i16);
    // The poor are more grateful for aid.
    g.provinces[w.id("RI")].jobs = 20;
    assert!(g.care_gain(w.id("RI"), Kind::Aid) > g.care_gain(rome, Kind::Aid));

    let same = g.clone();
    assert!(g.apply(&w, Care(terni, Kind::Aid)).is_err(), "Umbria");
    assert!(g.apply(&w, Care(999, Kind::Aid)).is_err());
    g.regions[LAZIO].gold = 0;
    assert!(g.apply(&w, Care(w.id("VT"), Kind::Aid)).is_err());
    g.regions[LAZIO].gold = same.regions[LAZIO].gold;
    assert_eq!(g, same);

    midnight(&w, &mut g);
    assert_eq!(g.provinces[rome].trust, trust - FADES);
    g.apply(&w, Care(rome, Kind::Meeting)).unwrap();
    g.provinces[rome].trust = FULL;
    midnight(&w, &mut g);
    midnight(&w, &mut g);
    g.provinces[rome].trust = FULL;
    assert!(g.care_check(rome, Kind::Meeting).is_err(), "already full");
}

#[test]
fn trust_brings_influence_and_keeps_other_governments_out() {
    let (w, mut g) = setup();
    let i = w.id("RI");
    g.provinces[i].influence[UMBRIA] = 40;
    let (day, known) = (g.influence(LAZIO), g.reputation(i, UMBRIA));
    assert_eq!(day.trust, 0);
    let siege = g.conquest_pct(i, UMBRIA);
    g.provinces[i].trust = FULL;
    assert_eq!(g.reputation(i, UMBRIA), known - FULL / PER_POINT);
    assert!(g.conquest_pct(i, UMBRIA) > siege);
    assert!(resistance_pct(g.reputation(i, UMBRIA)) > resistance_pct(known));
    let loyal = g.influence(LAZIO);
    assert!(loyal.trust > 0 && loyal.total >= day.total);
    // Half as much again from a province that trusts fully, and nothing for anybody else.
    for p in g.provinces.iter_mut().filter(|p| p.owner == LAZIO) {
        p.trust = FULL
    }
    let all = g.influence(LAZIO);
    assert!((all.trust - (all.happiness + all.economy) / 2).abs() <= 1);
    assert_eq!(g.influence(UMBRIA).trust, 0);

    // A province at the edge stays with a government that it trusts.
    let need = g.rules.threshold - g.provinces[i].support(UMBRIA);
    g.provinces[i].influence[UMBRIA] += need - 1;
    let mut left = g.clone();
    left.provinces[i].trust = 0;
    left.tick(&w, 1440 - left.now % 1440);
    assert_eq!(left.provinces[i].owner, UMBRIA);
    assert_eq!(left.provinces[i].trust, 0);
    g.provinces[i].happiness = 100;
    midnight(&w, &mut g);
    assert_eq!(g.provinces[i].owner, LAZIO);
}

#[test]
fn a_guard_grows_dearer_and_makes_every_spy_riskier() {
    let (w, mut g) = setup();
    let i = w.id("RI");
    let risk = |g: &Game| g.spy_risk(UMBRIA, i, Operation::Influence);
    let daily = |g: &Game| g.daily_risk(UMBRIA, i, Focus::Troops);
    let (bare, calm) = (risk(&g), daily(&g));
    let mut last = 0;
    for level in 1..=GUARDS {
        let (gold, power) = g.care_cost(i, Kind::Guard);
        assert!(gold > last && power > 0);
        last = gold;
        let before = g.regions[LAZIO].gold;
        // Unlike a meeting, it can be done again at once.
        g.apply(&w, Care(i, Kind::Guard)).unwrap();
        assert_eq!(g.regions[LAZIO].gold, before - gold);
        assert_eq!(risk(&g), (bare + level * GUARD_RISK).min(RISKS[1]));
        assert_eq!(daily(&g), calm + level * GUARD_RISK / DAILY_POINTS);
    }
    assert!(
        g.apply(&w, Care(i, Kind::Guard)).is_err(),
        "as strong as it gets"
    );
    // Whoever sends the spy reads the same risk, and other provinces have none of it.
    assert_eq!(risk(&g.view(UMBRIA)), risk(&g));
    assert_eq!(daily(&g.view(UMBRIA)), daily(&g));
    assert_eq!(g.guard(w.id("RM")), 0);
    midnight(&w, &mut g);
    assert_eq!(g.provinces[i].guard, GUARDS, "it does not fade");
    g.change_owner(i, UMBRIA);
    assert_eq!(g.provinces[i].guard, 0);
}

#[test]
fn a_region_lets_everybody_through_one_province_only() {
    let (w, mut g, [from, to]) = corridor();
    assert!(crossed(&w, &g, from, to, LAZIO).is_none());
    let ways = ["VT", "RM", "LT", "FR", "RI"].map(|c| w.id(c));
    // Open to all: the shortest way.
    g.apply(&w, set(ways[0], &all_but(LAZIO), Some(true)))
        .unwrap();
    g.apply(&w, Border(Action::Copy(ways[0]))).unwrap();
    let short = crossed(&w, &g, from, to, LAZIO).unwrap();
    assert!(short.len() > 1, "{short:?}");
    // One closed province closes the way through it, or sends them around.
    let gone = short[1];
    g.apply(&w, set(gone, &[TOSCANA], Some(false))).unwrap();
    let around = crossed(&w, &g, from, to, LAZIO);
    assert!(around.is_none_or(|list| !list.contains(&gone)));
    assert!(g.admits(gone, UMBRIA) && !g.admits(gone, TOSCANA));
    // Closed to all, everywhere but in one province.
    g.apply(&w, set(gone, &all_but(LAZIO), Some(false)))
        .unwrap();
    g.apply(&w, Border(Action::Copy(gone))).unwrap();
    g.apply(&w, set(ways[4], &all_but(LAZIO), Some(true)))
        .unwrap();
    for &i in &ways {
        assert_eq!(g.admits(i, TOSCANA), i == ways[4]);
    }
    let open = g.open_areas(&w, COLUMN);
    for &i in &ways {
        let any = w.places[i].areas.iter().any(|&a| w.land(a) && open[a]);
        assert_eq!(any, i == ways[4])
    }
    // Its own troops and its own trade go everywhere.
    let own = Travel::Troops {
        region: LAZIO,
        target: None,
    };
    assert!(g.passable(&w, ways[0], ways[3], own).is_ok());
    let deal = Deal {
        region: LAZIO,
        home: ways[1],
        partner: TOSCANA,
        other: from,
        good: 0,
        import: true,
        amount: 50,
    };
    assert!(g.cargo_route(&w, deal).is_ok());
    let kept = reload(&g, &w);
    assert_eq!(kept.provinces, g.provinces);
    assert_eq!(kept.version, SAVE_VERSION);
}

#[test]
fn a_closed_border_comes_before_treaties_and_insults_only_those_who_had_one() {
    let (w, mut g, [from, to]) = corridor();
    g.diplomacy.bonds.push(Bond {
        a: TOSCANA,
        b: LAZIO,
        kind: Accord::Access,
        until: 1_000_000,
    });
    let through = crossed(&w, &g, from, to, LAZIO).unwrap();
    let i = through[0];
    let opinion = g.diplomacy.opinion;
    g.apply(&w, set(i, &all_but(LAZIO), Some(false))).unwrap();
    assert!(!g.admits(i, TOSCANA));
    assert!(crossed(&w, &g, from, to, LAZIO).is_none_or(|list| !list.contains(&i)));
    assert_eq!(
        g.diplomacy.opinion[TOSCANA][LAZIO],
        opinion[TOSCANA][LAZIO] + INSULT
    );
    assert_eq!(g.diplomacy.opinion[UMBRIA], opinion[UMBRIA]);
    // The treaty itself stands, and counts again as soon as the choice is gone.
    g.apply(&w, set(i, &all_but(LAZIO), None)).unwrap();
    assert!(g.admits(i, TOSCANA) && !g.admits(i, UMBRIA));
    assert_eq!(crossed(&w, &g, from, to, LAZIO).unwrap(), through);

    // At war nobody asks, and nobody is invited.
    g.apply(&w, set(i, &[CAMPANIA], Some(true))).unwrap();
    assert!(g.admits(i, CAMPANIA));
    g.apply(&w, Declare(CAMPANIA)).unwrap();
    assert!(!g.admits(i, CAMPANIA));
    let raid = Travel::Troops {
        region: CAMPANIA,
        target: None,
    };
    assert!(g.open_areas(&w, raid)[w.depot(i)]);
}

#[test]
fn passage_ends_at_a_closed_border_and_a_new_grant_opens_it() {
    let (w, mut g, [from, to]) = corridor();
    g.seat(LAZIO, "Host", true).unwrap();
    g.seat(TOSCANA, "Guest", false).unwrap();
    let (_, closed) = g.route(&w, from, to, COLUMN);
    let ask = |g: &mut Game| {
        g.region = TOSCANA;
        for (owner, areas) in g.closed_by_owner(&w, &closed) {
            assert_eq!(owner, LAZIO);
            let offer = Offer {
                to: LAZIO,
                passage: areas,
                ..Default::default()
            };
            g.apply(&w, Propose(offer)).unwrap();
        }
        g.region = LAZIO;
        let id = g.diplomacy.proposals.last().unwrap().id;
        g.apply(&w, Answer(id, true)).unwrap();
    };
    ask(&mut g);
    let first = crossed(&w, &g, from, to, LAZIO).unwrap()[0];
    let told = |g: &Game| {
        let news = g.log.iter().filter(|e| e.notifies(TOSCANA));
        news.filter(|e| e.message.contains("closed its border"))
            .count()
    };
    let news = told(&g);
    for _ in 0..3 {
        g.apply(&w, set(first, &[TOSCANA], Some(false))).unwrap();
        assert!(crossed(&w, &g, from, to, LAZIO).is_none());
        g.apply(&w, set(first, &[TOSCANA], None)).unwrap();
        assert!(crossed(&w, &g, from, to, LAZIO).is_some());
    }
    assert_eq!(told(&g), news + 1, "one note a day");
    assert!(
        g.log
            .iter()
            .all(|e| !e.message.contains("closed its border") || !e.visible(UMBRIA))
    );
    // At midnight the grant behind a closed border is gone. A new one opens the border again.
    g.apply(&w, set(first, &[TOSCANA], Some(false))).unwrap();
    midnight(&w, &mut g);
    let gone = |p: &versalis::passage::Passage| w.areas[p.area].province != first;
    assert!(g.diplomacy.passage.iter().all(gone));
    g.diplomacy.passage.clear();
    ask(&mut g);
    assert_eq!(g.border(first, TOSCANA), None);
    assert!(crossed(&w, &g, from, to, LAZIO).is_some());
}

#[test]
fn guests_in_an_open_province_are_invited_until_it_closes() {
    let (w, mut g) = setup();
    g.peace = Peace {
        until: g.now + 3 * 1440,
        broken: vec![],
    };
    let i = w.id("VT");
    g.apply(&w, set(i, &[TOSCANA], Some(true))).unwrap();
    g.region = TOSCANA;
    let from = w.id("GR");
    g.set_army(from, [6, 0, 0, 0, 0]);
    let order = RoadOrder::March {
        from: w.depot(from),
        to: w.depot(i),
        army: [2, 0, 0, 0, 0],
        attack: false,
        trespass: false,
    };
    g.apply(&w, Junction(order)).unwrap();
    g.region = LAZIO;
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.network.guests.len(), 1);
    assert!(!g.intrudes(TOSCANA, LAZIO));
    g.apply(&w, set(i, &[TOSCANA], None)).unwrap();
    assert!(g.intrudes(TOSCANA, LAZIO));
}

#[test]
fn ports_follow_the_border_of_their_province() {
    let (w, mut g) = setup();
    let i = (0..w.places.len())
        .find(|&i| g.owns(i) && g.has_port(i))
        .unwrap();
    assert!(!g.may_board(TOSCANA, i));
    g.apply(&w, set(i, &[TOSCANA], Some(true))).unwrap();
    assert!(g.may_board(TOSCANA, i) && !g.may_board(UMBRIA, i));
    assert!(g.may_board(LAZIO, i));
}

#[test]
fn neutral_countries_treat_everybody_alike() {
    let (w, mut g) = setup();
    let i = w.id("VT");
    g.apply(&w, set(i, &[TOSCANA], Some(true))).unwrap();
    g.apply(&w, Neutrality(neutrality::Action::Declare(false)))
        .unwrap();
    assert!(!g.admits(i, TOSCANA));
    let before = g.clone();
    assert!(g.apply(&w, set(i, &[UMBRIA], Some(true))).is_err());
    assert_eq!(g, before);
    g.apply(&w, Neutrality(neutrality::Action::Roads(true)))
        .unwrap();
    assert!(g.admits(i, TOSCANA) && g.admits(i, UMBRIA));
    // Its own choices count again once it is not neutral any longer.
    g.apply(&w, Neutrality(neutrality::Action::Renounce))
        .unwrap();
    assert!(g.admits(i, TOSCANA) && !g.admits(i, UMBRIA));
}

#[test]
fn choices_go_with_their_government_and_wrong_ones_are_refused() {
    let (w, mut g) = setup();
    let i = w.id("VT");
    let before = g.clone();
    for cmd in [
        set(w.id("TR"), &[TOSCANA], Some(true)),
        set(i, &[], Some(true)),
        set(i, &[LAZIO], Some(false)),
        set(i, &[20], Some(false)),
        set(999, &[TOSCANA], Some(true)),
        Border(Action::Copy(w.id("TR"))),
    ] {
        assert!(g.apply(&w, cmd).is_err());
        assert_eq!(g, before);
    }
    g.apply(&w, set(i, &[TOSCANA], Some(true))).unwrap();
    // The people of Umbria see it too, because their troops have to know the way.
    assert!(g.view(UMBRIA).admits(i, TOSCANA));
    let mut lost = g.clone();
    lost.change_owner(i, UMBRIA);
    assert_eq!(lost.border(i, TOSCANA), None);
    g.seat(LAZIO, "Player", false).unwrap();
    g.unseat(LAZIO);
    assert_eq!(g.border(i, TOSCANA), None);

    // A campaign from before has neither trust nor guard nor borders.
    let mut old = serde_json::to_value(&before).unwrap();
    for p in old["provinces"].as_array_mut().unwrap() {
        for key in ["trust", "guard", "cared", "border"] {
            p.as_object_mut().unwrap().remove(key).unwrap();
        }
    }
    let mut old: Game = serde_json::from_value(old).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.provinces, before.provinces);
    for (key, wrong) in [
        ("trust", serde_json::json!(101)),
        ("guard", serde_json::json!(GUARDS + 1)),
        ("border", serde_json::json!({"open": 1 << LAZIO, "shut": 0})),
        ("border", serde_json::json!({"open": 1, "shut": 1})),
        ("border", serde_json::json!({"open": 1 << 20, "shut": 0})),
    ] {
        let mut bad = serde_json::to_value(&before).unwrap();
        bad["provinces"][i][key] = wrong;
        let mut bad: Game = serde_json::from_value(bad).unwrap();
        assert!(bad.migrate(&w).is_err(), "{key}");
    }
    // Aid abroad works as it always did.
    assert_eq!(Mission::Aid.cost(0), (250, 0));
}
