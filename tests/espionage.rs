//! Spies: training, research on both sides, what a spy that stays in a province tells about it,
//! missions, and what happens when one is caught.
use versalis::{
    catalog::{TREE, item},
    economy::Deal,
    espionage::{
        Assignment, DAILY, FOCUSES, Focus, OPERATIONS, Operation::*, POST, REVOLT, RISKS, SPIES,
        SUPPORT, WINDOW,
    },
    game::{Command, Game, Mission},
    geo::World,
    network::Node,
};
const LOMBARDIA: usize = 2;
const UMBRIA: usize = 9;
const LAZIO: usize = 11;

/// Lazio with a full purse and without weather or luck.
fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for r in [UMBRIA, LAZIO] {
        g.regions[r].gold = 50_000;
        g.regions[r].power = 5_000;
    }
    (w, g)
}
fn learn(g: &mut Game, r: usize, ids: &[&str]) {
    let done = &mut g.network.regions[r].completed;
    done.extend(ids.iter().map(|id| (*id).to_owned()))
}
fn branch(track: &str) -> Vec<&'static str> {
    let own = TREE.iter().filter(|t| t.track == track);
    own.map(|t| t.id.as_str()).collect()
}
fn reload(g: &Game, w: &World) -> Game {
    let mut g: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
    g.migrate(w).unwrap();
    g
}
/// The same campaign with the luck that lets this mission fail, or succeed.
fn fated(g: &Game, w: &World, minutes: i64, caught: bool) -> Game {
    let spies = |g: &Game| g.network.regions[LAZIO].spies;
    (1..500)
        .map(|seed| {
            let mut g = g.clone();
            g.settle_cipher(seed);
            g.tick(w, minutes);
            g
        })
        .find(|next| (spies(next) < spies(g)) == caught)
        .expect("Both ends of a mission are possible")
}

#[test]
fn spies_take_gold_and_time_and_there_is_only_room_for_a_few() {
    let (w, mut g) = setup();
    let p = item("spy");
    let start = g.regions[LAZIO].gold;
    assert_eq!(g.free_spies(LAZIO), 2);
    assert_eq!(g.spy_limit(LAZIO), SPIES);
    g.apply(&w, Command::TrainSpy).unwrap();
    assert_eq!(g.regions[LAZIO].gold, start - p.gold);
    // A spy in training takes up room but goes nowhere.
    assert_eq!(g.free_spies(LAZIO), 2);
    for _ in 3..SPIES {
        g.apply(&w, Command::TrainSpy).unwrap();
    }
    let before = reload(&g, &w);
    assert_eq!(g, before);
    assert!(g.apply(&w, Command::TrainSpy).is_err());
    assert_eq!(g, before);
    assert_eq!(g.next_event(), Some(p.minutes));
    g.tick(&w, p.minutes - 1);
    assert_eq!(g.free_spies(LAZIO), 2);
    g.tick(&w, 1);
    assert_eq!(g.free_spies(LAZIO), SPIES);
    // Research makes room for more, and an empty purse trains nobody.
    learn(&mut g, LAZIO, &branch("Secret operations"));
    assert_eq!(g.spy_limit(LAZIO), SPIES + 4);
    g.regions[LAZIO].gold = p.gold - 1;
    assert!(g.apply(&w, Command::TrainSpy).is_err());
}
#[test]
fn every_mission_keeps_one_spy_busy() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    learn(&mut g, LAZIO, &["agents"]);
    g.apply(&w, Command::Spy(tr, Influence)).unwrap();
    g.apply(&w, Command::Spy(pg, Sabotage)).unwrap();
    assert_eq!(g.free_spies(LAZIO), 0);
    assert!(g.apply(&w, Command::Spy(w.id("SI"), Influence)).is_err());
    g.tick(&w, item("spy_influence").minutes);
    // The report stays, the spy is home.
    assert!(g.intel(LAZIO, tr, Influence));
    assert_eq!(g.free_spies(LAZIO), 1);
    // A province that changes hands sends the spy back.
    g.change_owner(pg, 8);
    assert_eq!(g.free_spies(LAZIO), 2);
    assert!(g.apply(&w, Command::Spy(w.id("FR"), Influence)).is_err());
}
#[test]
fn the_branch_unlocks_missions_in_order() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    g.provinces[i].influence[LAZIO] = 40;
    for op in OPERATIONS {
        assert!(!g.spy_check(i, op).is_ok());
    }
    for (id, op) in [("agents", Sabotage), ("agents", Influence)] {
        let mut g = g.clone();
        g.apply(&w, Command::Study(id.into())).unwrap();
        g.spy_check(i, op).unwrap();
        assert!(g.spy_check(i, Revolt).is_err());
    }
    assert!(g.apply(&w, Command::Study("subversion".into())).is_err());
    for id in ["agents", "informants", "cover", "counterintelligence"] {
        g.apply(&w, Command::Study(id.into())).unwrap()
    }
    for id in ["subversion", "double_agents"] {
        g.apply(&w, Command::Study(id.into())).unwrap()
    }
    g.spy_check(i, Revolt).unwrap();
}
#[test]
fn research_on_both_sides_moves_the_risk() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    let risk = |g: &Game, i, op| g.spy_risk(LAZIO, i, op);
    for op in OPERATIONS {
        assert_eq!(risk(&g, tr, op), op.risk());
        assert!(risk(&g, pg, op) > op.risk(), "A capital is watched");
    }
    learn(&mut g, UMBRIA, &branch("Counter-espionage"));
    assert_eq!(g.watch(UMBRIA), 50);
    assert_eq!(risk(&g, tr, Sabotage), Sabotage.risk() + 50);
    assert_eq!(risk(&g, pg, Revolt), RISKS[1]);
    learn(&mut g, LAZIO, &branch("Secret operations"));
    assert_eq!(risk(&g, tr, Sabotage), Sabotage.risk() + 30);
    // The player sees the same risk without learning the research behind it.
    let v = g.view(LAZIO);
    assert!(v.network.regions[UMBRIA].completed.is_empty());
    for op in OPERATIONS {
        assert_eq!(risk(&v, tr, op), risk(&g, tr, op));
    }
    let mut g = Game::new(&w, LAZIO);
    learn(&mut g, LAZIO, &branch("Secret operations"));
    assert_eq!(risk(&g, tr, Influence), RISKS[0], "No mission is safe");
}
#[test]
fn a_caught_spy_is_lost_and_names_its_government() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    learn(&mut g, LAZIO, &["agents"]);
    g.apply(&w, Command::Spy(i, Sabotage)).unwrap();
    let hit = item("spy_sabotage").minutes;
    let opinion = |g: &Game| g.diplomacy.opinion[UMBRIA][LAZIO];
    let news = |g: &Game, r: usize| g.log.iter().filter(|e| e.visible(r)).count();

    let bad = fated(&g, &w, hit, true);
    assert_eq!(bad.network.regions[LAZIO].spies, 1);
    assert_eq!(bad.free_spies(LAZIO), 1);
    assert!(bad.network.spies.is_empty());
    assert_eq!(bad.camps[i].disrupted_until, 0, "Nothing was sabotaged");
    assert!(opinion(&bad) < opinion(&g));
    assert!(bad.log[0].visible(LAZIO) && bad.log[0].notifies(UMBRIA));
    assert!(bad.log[0].message.contains("Lazio"));
    assert_eq!(news(&bad, 2), news(&g, 2), "The others hear nothing");
    assert!(!bad.diplomacy.at_war(LAZIO, UMBRIA));

    let good = fated(&g, &w, hit, false);
    assert_eq!(good.free_spies(LAZIO), 2);
    assert!(good.camps[i].disrupted_until > good.now);
    assert_eq!(opinion(&good), opinion(&g));
    // The victim knows about the damage and not about who did it.
    let told = good.log.iter().filter(|e| e.visible(UMBRIA));
    assert!(told.clone().any(|e| e.message.contains("Sabotage")));
    assert!(told.into_iter().all(|e| !e.message.contains("Lazio")));
}
#[test]
fn double_agents_change_sides() {
    let (w, mut g) = setup();
    learn(&mut g, LAZIO, &["agents"]);
    g.apply(&w, Command::Spy(w.id("TR"), Influence)).unwrap();
    let hit = item("spy_influence").minutes;
    assert_eq!(fated(&g, &w, hit, true).network.regions[UMBRIA].spies, 2);
    learn(&mut g, UMBRIA, &branch("Counter-espionage"));
    assert_eq!(fated(&g, &w, hit, true).network.regions[UMBRIA].spies, 3);
    g.network.regions[UMBRIA].spies = SPIES;
    let full = fated(&g, &w, hit, true);
    assert_eq!(full.network.regions[UMBRIA].spies, SPIES);
}
#[test]
fn luck_follows_the_risk_and_not_the_clock() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    learn(&mut g, LAZIO, &["agents"]);
    g.apply(&w, Command::Spy(i, Sabotage)).unwrap();
    let hit = item("spy_sabotage").minutes;
    let caught = |mut g: Game, step: i64| {
        for _ in 0..hit / step {
            g.tick(&w, step)
        }
        g.network.regions[LAZIO].spies == 1
    };
    assert!(!caught(g.clone(), hit), "Without a cipher nobody is caught");
    let mut lost = 0;
    for seed in 1..=400 {
        let mut g = g.clone();
        g.settle_cipher(seed);
        let end = caught(g.clone(), hit);
        lost += u32::from(end);
        if seed % 40 == 0 {
            assert_eq!(end, caught(g, 60));
        }
    }
    // 30% of 400, give or take four standard deviations.
    assert!((84..=156).contains(&lost), "{lost} of 400");
    // Nobody can read the outcome from what the host sends.
    g.settle_cipher(7);
    assert_ne!(g.network.cipher, 0);
    assert_eq!(g.view(LAZIO).network.cipher, 0);
    let kept = g.network.cipher;
    g.settle_cipher(8);
    assert_eq!(g.network.cipher, kept);
    g.apply(&w, Command::Reset(LAZIO)).unwrap();
    assert!(![0, kept].contains(&g.network.cipher));
}
#[test]
fn rumors_win_people_over_in_secret() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    learn(&mut g, LAZIO, &["agents"]);
    let before = g.reputation(i, LAZIO);
    let gain = g.mission_gain(i, LAZIO, Mission::Propaganda);
    let opinion = g.diplomacy.opinion[UMBRIA][LAZIO];
    g.apply(&w, Command::Spy(i, Influence)).unwrap();
    g.tick(&w, item("spy_influence").minutes);
    assert_eq!(g.reputation(i, LAZIO), before + gain);
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], opinion);
    assert_eq!(
        g.mission_gain(i, LAZIO, Mission::Propaganda),
        gain + SUPPORT
    );
    // At full reputation the province joins at once, like after any other mission.
    let mut g = setup().1;
    learn(&mut g, LAZIO, &["agents"]);
    g.provinces[i].influence[LAZIO] = 99 - before;
    g.apply(&w, Command::Spy(i, Influence)).unwrap();
    g.tick(&w, item("spy_influence").minutes);
    assert_eq!(g.provinces[i].owner, LAZIO);
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
}
#[test]
fn a_revolt_wins_a_province_without_a_war() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    learn(&mut g, LAZIO, &branch("Secret operations"));
    for i in [tr, pg] {
        g.provinces[i].influence[LAZIO] = 60;
    }
    assert!(g.spy_check(pg, Revolt).is_err(), "Not in a capital");
    let mut cold = g.clone();
    cold.provinces[tr].influence[LAZIO] = 0;
    cold.provinces[tr].happiness = 100;
    assert!(cold.reputation(tr, LAZIO) < REVOLT);
    assert!(cold.spy_check(tr, Revolt).is_err());

    let a = w.places[tr].areas.iter().find(|&&a| w.junction(a)).unwrap();
    let trap = Node {
        province: tr,
        trap: true,
        ..Default::default()
    };
    g.network.nodes.insert(*a, trap);
    // The spy who watched the province comes home when it is won.
    g.apply(&w, Command::PostSpy(tr, Focus::Troops)).unwrap();
    g.tick(&w, item(POST).minutes);
    g.apply(&w, Command::Spy(tr, Revolt)).unwrap();
    let hit = item("spy_revolt").minutes;
    let mut lost = g.clone();
    let opinion = g.diplomacy.opinion[UMBRIA][LAZIO];
    g.tick(&w, hit);
    assert_eq!(g.provinces[tr].owner, LAZIO);
    assert!(!g.network.nodes[a].trap);
    assert!(g.network.spies.is_empty() && g.network.agents.is_empty());
    assert_eq!(g.free_spies(LAZIO), 2);
    assert!(g.diplomacy.wars.is_empty());
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], opinion);
    reload(&g, &w);
    // The mood can turn while the spy is at work.
    lost.provinces[tr].influence[LAZIO] = 0;
    lost.provinces[tr].happiness = 100;
    lost.tick(&w, hit);
    assert_eq!(lost.provinces[tr].owner, UMBRIA);
    assert_eq!(lost.free_spies(LAZIO), 1);
    assert!(lost.watches(LAZIO, tr, Focus::Troops));
}
#[test]
fn two_governments_cannot_win_the_same_province_at_once() {
    let (w, mut g) = setup();
    let tr = w.id("TR");
    for r in [LAZIO, 8] {
        learn(&mut g, r, &branch("Secret operations"));
        g.provinces[tr].influence[r] = 60;
        g.regions[r].gold = 9_999;
        g.regions[r].power = 999;
        g.region = r;
        g.apply(&w, Command::Spy(tr, Revolt)).unwrap();
    }
    g.tick(&w, item("spy_revolt").minutes);
    assert_eq!(g.provinces[tr].owner, LAZIO);
}
#[test]
fn older_campaigns_keep_their_spies_and_those_who_scouted_stay() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    let mission = |target, op, end, report: Option<&str>| Assignment {
        region: LAZIO,
        target,
        owner: UMBRIA,
        op,
        end,
        report: report.map(Into::into),
    };
    let now = g.now;
    g.network.spies = vec![
        mission(pg, Secrets, now + WINDOW, Some("Research Lv 1")),
        mission(tr, Recon, now + 60, None),
        mission(w.id("SI"), Secrets, now + WINDOW, Some("Research Lv 1")),
    ];
    let mut save = serde_json::to_value(&g).unwrap();
    let network = save["network"].as_object_mut().unwrap();
    network.remove("cipher").unwrap();
    assert!(!network.contains_key("agents"));
    for d in network["regions"].as_array_mut().unwrap() {
        d.as_object_mut().unwrap().remove("spies").unwrap();
    }
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    // There were two spies, so the third report has nobody to go on with it.
    assert!(old.network.spies.is_empty());
    assert_eq!(old.free_spies(LAZIO), 0);
    assert!(old.watches(LAZIO, pg, Focus::Region));
    assert!(!old.watches(LAZIO, tr, Focus::Troops));
    old = reload(&old, &w);
    old.tick(&w, 60);
    assert!(old.watches(LAZIO, tr, Focus::Troops));
    // A training that should be over never loads, and neither does a spy with a lost day.
    let mut bad = old.clone();
    bad.network.regions[LAZIO].recruits.push(old.now);
    assert!(bad.migrate(&w).is_err());
    old.network.agents[0].check = old.now;
    assert!(old.migrate(&w).is_err());
}
#[test]
fn a_spy_stays_and_turns_to_another_side_at_once() {
    let (w, mut g) = setup();
    let tr = w.id("TR");
    let gold = g.regions[LAZIO].gold;
    g.apply(&w, Command::PostSpy(tr, Focus::Happiness)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, gold - item(POST).gold);
    assert_eq!(g.free_spies(LAZIO), 1);
    // One spy for each province, and only abroad.
    let before = reload(&g, &w);
    for i in [tr, w.id("FR"), usize::MAX] {
        assert!(g.apply(&w, Command::PostSpy(i, Focus::Troops)).is_err());
    }
    assert!(
        g.apply(&w, Command::Refocus(w.id("PG"), Focus::Troops))
            .is_err()
    );
    assert_eq!(g, before);
    // On the way it sees nothing, and can already be told something else.
    g.apply(&w, Command::Refocus(tr, Focus::Region)).unwrap();
    g.tick(&w, item(POST).minutes - 1);
    assert!(FOCUSES.iter().all(|&f| !g.watches(LAZIO, tr, f)));
    g.tick(&w, 1);
    assert!(g.log[0].visible(LAZIO) && !g.log[0].visible(UMBRIA));
    let gold = g.regions[LAZIO].gold;
    for focus in FOCUSES {
        g.apply(&w, Command::Refocus(tr, focus)).unwrap();
        for f in FOCUSES {
            assert_eq!(g.watches(LAZIO, tr, f), f == focus);
        }
    }
    assert_eq!(g.regions[LAZIO].gold, gold);
    // Weeks later it is still there. Without a cipher nobody is ever caught.
    g.tick(&w, 30 * WINDOW);
    assert!(g.watches(LAZIO, tr, Focus::Troops));
    // Nobody else hears of it.
    assert!(g.view(UMBRIA).network.agents.is_empty());
    assert_eq!(g.view(LAZIO).network.agents, g.network.agents);
    // Another conqueror is watched as well, the own government is not.
    g.change_owner(tr, 8);
    assert!(g.watches(LAZIO, tr, Focus::Troops));
    let mut home = g.clone();
    home.change_owner(tr, LAZIO);
    assert_eq!(home.free_spies(LAZIO), 2);
    g.apply(&w, Command::RecallSpy(tr)).unwrap();
    assert_eq!(g.free_spies(LAZIO), 2);
    assert!(g.apply(&w, Command::RecallSpy(tr)).is_err());
}
#[test]
fn every_focus_tells_its_own_side_and_nothing_else() {
    // Far from the troops of Lazio, which see for themselves.
    let (w, mut g) = setup();
    let bg = w.id("BG");
    learn(&mut g, LOMBARDIA, &["ballistics"]);
    let road = w.places[bg].areas.iter().find(|&&a| w.junction(a)).unwrap();
    let node = Node {
        province: bg,
        trap: true,
        army: [3, 0, 0, 0, 0],
        ..Default::default()
    };
    g.network.nodes.insert(*road, node);
    let army = g.camps[bg].army;
    assert_ne!(army, [0; 5]);
    let look = |g: &Game| g.look(&w, LAZIO);
    let blind = look(&g);
    assert!(!blind.knows_mood(LAZIO, bg) && !blind.books_open(LAZIO, LOMBARDIA));
    g.apply(&w, Command::PostSpy(bg, Focus::Happiness)).unwrap();
    g.tick(&w, item(POST).minutes);
    for focus in FOCUSES {
        g.apply(&w, Command::Refocus(bg, focus)).unwrap();
        let v = look(&g);
        let sees = |f| f == focus;
        assert_eq!(v.knows_mood(LAZIO, bg), sees(Focus::Happiness));
        assert_eq!(v.camps[bg].army == army, sees(Focus::Troops));
        let there = v.network.nodes.get(road);
        let trap = there.is_some_and(|n| n.trap);
        let men = there.is_some_and(|n| n.army[0] == 3);
        assert_eq!(trap, sees(Focus::Region));
        assert_eq!(men, sees(Focus::Troops));
        let known = v.network.regions[LOMBARDIA].completed.is_empty();
        assert_eq!(!known, sees(Focus::Region));
        assert_eq!(v.books_open(LAZIO, LOMBARDIA), sees(Focus::Economy));
        assert_eq!(v.books.regions.is_empty(), !sees(Focus::Economy));
        assert_eq!(v.books.influence.is_empty(), !sees(Focus::Politics));
        if focus == Focus::Politics {
            let daily = |g: &Game| g.influence_income(LOMBARDIA);
            assert_eq!(daily(&v), daily(&g));
        }
        assert!(!v.books_open(LAZIO, UMBRIA), "Only the region of the spy");
    }
}
#[test]
fn profit_and_loss_is_for_the_owner_friends_and_spies() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    let exact = |g: &Game| {
        let v = g.look(&w, LAZIO);
        assert!(v.books_open(LAZIO, UMBRIA));
        // One spy opens the books of the whole region, to the last number.
        for i in [tr, pg] {
            for k in 0..8 {
                assert_eq!(v.made(&w, i, k), g.made(&w, i, k));
                assert_eq!(v.used(i, k), g.used(i, k));
            }
            assert_eq!(v.province_income(i), g.province_income(i));
        }
        for k in 0..8 {
            assert_eq!(v.balance(&w, UMBRIA, k), g.balance(&w, UMBRIA, k));
        }
        assert_eq!(v.budget(UMBRIA), g.budget(UMBRIA));
    };
    let closed = |g: &Game| {
        let v = g.look(&w, LAZIO);
        assert!(!v.books_open(LAZIO, UMBRIA) && v.books.is_empty());
        assert_eq!((v.camps[tr].assigned, v.camps[tr].fishing), ([0; 4], 0));
        assert_eq!(v.budget(LAZIO), g.budget(LAZIO));
    };
    closed(&g);
    let mut spied = g.clone();
    let post = Command::PostSpy(tr, Focus::Economy);
    spied.apply(&w, post).unwrap();
    closed(&spied);
    spied.tick(&w, item(POST).minutes);
    exact(&spied);
    spied
        .apply(&w, Command::Refocus(tr, Focus::Troops))
        .unwrap();
    closed(&spied);
    // Allies read each other without spies.
    g.diplomacy.bonds.push(versalis::treaty::Bond {
        a: UMBRIA,
        b: LAZIO,
        kind: versalis::treaty::Accord::Alliance,
        until: g.now + 10 * WINDOW,
    });
    exact(&g);
    assert_eq!(g.open_books(LAZIO), [UMBRIA]);
    // The host itself keeps no copy.
    assert!(g.books.is_empty());
}
#[test]
fn mood_and_wealth_abroad_stay_secret_without_a_spy() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    g.camps[tr].product = Some(2);
    let feels = |g: &Game, i: usize| g.provinces[i].happiness;
    let lives = |g: &Game, i: usize| {
        let p = &g.provinces[i];
        [p.jobs, p.wealth, p.taxes]
    };
    // What a player may work out stays right to the last number, whatever is left out.
    let look = |g: &Game| {
        let v = g.look(&w, LAZIO);
        for i in 0..w.places.len() {
            assert_eq!(v.reputation(i, LAZIO), g.reputation(i, LAZIO));
            assert_eq!(v.conquest_pct(i, LAZIO), g.conquest_pct(i, LAZIO));
            assert_eq!(v.propaganda_pct(i), g.propaganda_pct(i));
            for k in [Mission::Diplomacy, Mission::Propaganda, Mission::Aid] {
                assert_eq!(v.mission_gain(i, LAZIO, k), g.mission_gain(i, LAZIO, k));
            }
            if g.provinces[i].owner != LAZIO && v.provinces[i].veil.is_some() {
                for good in 0..3 {
                    let deal = Deal {
                        region: LAZIO,
                        home: w.id("RI"),
                        other: i,
                        partner: g.provinces[i].owner,
                        good,
                        amount: 50,
                        import: false,
                    };
                    assert_eq!(v.quote(&w, deal), g.quote(&w, deal));
                }
            }
            if g.provinces[i].owner == LAZIO {
                assert_eq!((feels(&v, i), lives(&v, i)), (feels(g, i), lives(g, i)));
                assert!(v.provinces[i].veil.is_none());
            }
        }
        v
    };
    let v = look(&g);
    for i in (0..w.places.len()).filter(|&i| g.provinces[i].owner != LAZIO) {
        assert_eq!((feels(&v, i), lives(&v, i)), (0, [0; 3]));
        assert_eq!(v.camps[i].product, None);
    }
    g.apply(&w, Command::PostSpy(tr, Focus::Happiness)).unwrap();
    g.tick(&w, item(POST).minutes);
    let v = look(&g);
    assert_eq!(
        (feels(&v, tr), lives(&v, tr)),
        (feels(&g, tr), lives(&g, tr))
    );
    assert_eq!((feels(&v, pg), lives(&v, pg)), (0, [0; 3]));
    // The economy of the whole region, and nothing about how people feel.
    g.apply(&w, Command::Refocus(tr, Focus::Economy)).unwrap();
    let v = look(&g);
    for i in [tr, pg] {
        assert_eq!((feels(&v, i), lives(&v, i)), (0, lives(&g, i)));
    }
    assert_eq!(v.camps[tr].product, Some(2));
    // The host itself hides nothing, and neither does a saved campaign.
    assert!(g.provinces.iter().all(|p| p.veil.is_none()));
}
#[test]
fn what_a_spy_watches_decides_its_daily_risk() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    let risks = |g: &Game, i| FOCUSES.map(|f| g.daily_risk(LAZIO, i, f));
    let base = risks(&g, tr);
    assert_eq!(base, FOCUSES.map(Focus::risk));
    assert!(base.is_sorted_by(|a, b| a < b), "{base:?}");
    assert_eq!(FOCUSES[4], Focus::Troops);
    assert_eq!(risks(&g, pg), base.map(|n| n + 1), "A capital is watched");
    // The best counter-espionage costs a spy six more points a day, never more than the limit.
    learn(&mut g, UMBRIA, &branch("Counter-espionage"));
    assert_eq!(risks(&g, pg), base.map(|n| (n + 6).min(DAILY[1])));
    learn(&mut g, LAZIO, &branch("Secret operations"));
    assert_eq!(risks(&g, tr), base.map(|n| n + 3));
    assert_eq!(risks(&g.view(LAZIO), tr), risks(&g, tr));
}
#[test]
fn a_quick_look_at_the_troops_counts_for_the_whole_day() {
    let (w, mut g) = setup();
    let tr = w.id("TR");
    g.apply(&w, Command::PostSpy(tr, Focus::Troops)).unwrap();
    g.apply(&w, Command::Refocus(tr, Focus::Happiness)).unwrap();
    let peak = |g: &Game| g.agent(LAZIO, tr).unwrap().peak;
    // Nothing to see on the way, so nothing to risk.
    assert_eq!(peak(&g), Focus::Happiness);
    g.tick(&w, item(POST).minutes);
    g.apply(&w, Command::Refocus(tr, Focus::Troops)).unwrap();
    g.apply(&w, Command::Refocus(tr, Focus::Happiness)).unwrap();
    assert_eq!(peak(&g), Focus::Troops);
    g.tick(&w, WINDOW);
    assert_eq!(peak(&g), Focus::Happiness);
}
#[test]
fn spies_that_stay_are_hard_to_catch() {
    let (w, mut g) = setup();
    let tr = w.id("TR");
    g.apply(&w, Command::PostSpy(tr, Focus::Troops)).unwrap();
    g.tick(&w, item(POST).minutes);
    let caught = |focus: Focus| {
        let mut g = g.clone();
        g.apply(&w, Command::Refocus(tr, focus)).unwrap();
        // The next night decides with the riskiest side of the day.
        g.network.agents[0].peak = focus;
        let lost = (1..=600).filter(|&seed| {
            let mut g = g.clone();
            g.settle_cipher(seed);
            g.tick(&w, WINDOW);
            g.network.regions[LAZIO].spies == 1
        });
        lost.count()
    };
    let (mood, troops) = (caught(Focus::Happiness), caught(Focus::Troops));
    // 1% and 6% of 600, give or take four standard deviations.
    assert!(
        mood <= 16 && (13..=59).contains(&troops),
        "{mood}, {troops}"
    );
    assert!(mood < troops);
    // A caught one names its government, like on a mission.
    let bad = fated(&g, &w, WINDOW, true);
    assert!(bad.network.agents.is_empty());
    assert!(bad.diplomacy.opinion[UMBRIA][LAZIO] < g.diplomacy.opinion[UMBRIA][LAZIO]);
    assert!(
        bad.log
            .iter()
            .any(|e| e.notifies(UMBRIA) && e.message.contains("Lazio"))
    );
    // The same at every speed.
    let mut slow = g.clone();
    slow.settle_cipher(5);
    let mut fast = slow.clone();
    fast.tick(&w, 5 * WINDOW);
    for _ in 0..5 * 24 {
        slow.tick(&w, 60);
    }
    assert_eq!(slow.network.agents, fast.network.agents);
}
