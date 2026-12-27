//! Spies: training, research on both sides, missions, and what happens when one is caught.
use versalis::{
    catalog::{TREE, item},
    espionage::{OPERATIONS, Operation::*, REVOLT, RISKS, SPIES, SUPPORT, WINDOW},
    game::{Command, Game, Mission},
    geo::World,
    network::Node,
};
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
    let before = reload(&g, &w);
    assert_eq!(g, before);
    assert!(g.apply(&w, Command::TrainSpy).is_err());
    assert_eq!(g, before);
    assert_eq!(g.next_event(), Some(p.minutes));
    g.tick(&w, p.minutes - 1);
    assert_eq!(g.free_spies(LAZIO), 2);
    g.tick(&w, 1);
    assert_eq!(g.free_spies(LAZIO), 3);
    // Research makes room for more, and an empty purse trains nobody.
    learn(&mut g, LAZIO, &branch("Secret operations"));
    assert_eq!(g.spy_limit(LAZIO), SPIES + 2);
    g.regions[LAZIO].gold = p.gold - 1;
    assert!(g.apply(&w, Command::TrainSpy).is_err());
}
#[test]
fn every_mission_keeps_one_spy_busy() {
    let (w, mut g) = setup();
    let (tr, pg) = (w.id("TR"), w.id("PG"));
    g.apply(&w, Command::Spy(tr, Recon)).unwrap();
    g.apply(&w, Command::Spy(pg, Secrets)).unwrap();
    assert_eq!(g.free_spies(LAZIO), 0);
    assert!(g.apply(&w, Command::Spy(w.id("SI"), Recon)).is_err());
    g.tick(&w, item("spy_recon").minutes);
    // The report stays, the spy is home.
    assert!(g.intel(LAZIO, tr, Recon));
    assert_eq!(g.free_spies(LAZIO), 1);
    // A province that changes hands sends the spy back.
    g.change_owner(pg, 8);
    assert_eq!(g.free_spies(LAZIO), 2);
    assert!(g.apply(&w, Command::Spy(w.id("FR"), Recon)).is_err());
}
#[test]
fn the_branch_unlocks_missions_in_order() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    g.provinces[i].influence[LAZIO] = 40;
    for op in OPERATIONS {
        assert_eq!(g.spy_check(i, op).is_ok(), matches!(op, Recon | Secrets));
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
    assert_eq!(risk(&g, tr, Recon), RISKS[0], "No mission is safe");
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
    g.apply(&w, Command::Spy(w.id("TR"), Recon)).unwrap();
    let hit = item("spy_recon").minutes;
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
    g.provinces[i].influence[LAZIO] = 99 - before as u32;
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
    // A report from before the revolt is about the old government and ends with it.
    g.apply(&w, Command::Spy(tr, Recon)).unwrap();
    g.tick(&w, item("spy_recon").minutes);
    g.apply(&w, Command::Spy(tr, Revolt)).unwrap();
    let hit = item("spy_revolt").minutes;
    let mut lost = g.clone();
    let opinion = g.diplomacy.opinion[UMBRIA][LAZIO];
    g.tick(&w, hit);
    assert_eq!(g.provinces[tr].owner, LAZIO);
    assert!(!g.network.nodes[a].trap);
    assert!(g.network.spies.is_empty());
    assert_eq!(g.free_spies(LAZIO), 2);
    assert!(g.diplomacy.wars.is_empty());
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], opinion);
    reload(&g, &w);
    // The mood can turn while the spy is at work.
    lost.provinces[tr].influence[LAZIO] = 0;
    lost.provinces[tr].happiness = 100;
    lost.tick(&w, hit);
    assert_eq!(lost.provinces[tr].owner, UMBRIA);
    assert_eq!(lost.free_spies(LAZIO), 2);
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
fn older_campaigns_start_with_two_spies_and_keep_their_missions() {
    let (w, mut g) = setup();
    let i = w.id("TR");
    g.apply(&w, Command::Spy(i, Recon)).unwrap();
    let mut save = serde_json::to_value(&g).unwrap();
    let network = save["network"].as_object_mut().unwrap();
    network.remove("cipher").unwrap();
    for d in network["regions"].as_array_mut().unwrap() {
        d.as_object_mut().unwrap().remove("spies").unwrap();
    }
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old, g);
    assert_eq!(old.free_spies(LAZIO), 1);
    old.tick(&w, item("spy_recon").minutes + WINDOW);
    assert_eq!(old.free_spies(LAZIO), 2);
    // A training that should be over never loads.
    old.network.regions[LAZIO].recruits.push(old.now);
    assert!(old.migrate(&w).is_err());
}
