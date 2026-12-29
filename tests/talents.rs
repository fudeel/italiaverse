//! Political talents and the sources of influence.
use versalis::{
    game::{Command::*, Game, Mission, START},
    geo::World,
    politics::{Card, Form, SLOTS},
    talents::{POLITICS, find, gifts, learn_check},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
fn days(w: &World, g: &mut Game, n: i64) {
    g.tick(w, n * 1440 - g.now % 1440);
}
fn ids(list: &[(&str, usize)]) -> Vec<String> {
    let each = |&(id, n): &(&str, usize)| vec![id.to_string(); n];
    list.iter().flat_map(each).collect()
}
fn learn(w: &World, g: &mut Game, list: &[(&str, usize)]) -> Result<(), String> {
    g.apply(w, Talents(ids(list)))
}

#[test]
fn a_point_comes_every_midnight_up_to_ten() {
    let (w, mut g) = campaign();
    assert_eq!(g.talent_points(LAZIO), 0);
    assert_eq!(g.next_point(LAZIO), Some(1440 - START));
    assert!(learn(&w, &mut g, &[("orators", 1)]).is_err());
    let mut steps = g.clone();
    days(&w, &mut g, 1);
    assert_eq!((g.talent_points(LAZIO), g.free_points(LAZIO)), (1, 1));
    // Every government has the same, so whoever takes a region later has its points.
    assert_eq!(g.free_points(UMBRIA), 1);
    learn(&w, &mut g, &[("orators", 1)]).unwrap();
    assert_eq!(g.free_points(LAZIO), 0);
    assert!(learn(&w, &mut g, &[("orators", 1)]).is_err());
    days(&w, &mut g, 12);
    assert_eq!((g.talent_points(LAZIO), g.free_points(LAZIO)), (10, 9));
    assert_eq!(g.next_point(LAZIO), None);
    // The speed of the clock makes no difference.
    while steps.now < g.now {
        steps.tick(&w, 97.min(g.now - steps.now))
    }
    assert_eq!(steps.talent_points(LAZIO), 10);
}

#[test]
fn rows_ranks_and_earlier_talents_hold_a_branch_together() {
    let (w, mut g) = campaign();
    days(&w, &mut g, 10);
    let fails = |g: &Game, list: &[(&str, usize)], word: &str| {
        let err = g.talents_check(&ids(list)).unwrap_err();
        assert!(err.contains(word), "{list:?}: {err}")
    };
    fails(&g, &[], "Nothing");
    fails(&g, &[("nonsense", 1)], "Unknown");
    fails(&g, &[("rallies", 1)], "Spend 2 points");
    // Points in one branch open nothing in another.
    fails(&g, &[("fair_taxes", 3), ("rallies", 1)], "Propaganda");
    fails(&g, &[("orators", 4)], "all its ranks");
    fails(
        &g,
        &[("press", 2), ("rallies", 2), ("clubs", 1)],
        "Street orators at rank 3",
    );
    fails(
        &g,
        &[
            ("orators", 3),
            ("fair_taxes", 3),
            ("drill", 3),
            ("manners", 2),
        ],
        "No point",
    );
    // An order with a mistake spends nothing.
    assert!(learn(&w, &mut g, &[("orators", 2), ("voice", 1)]).is_err());
    assert_eq!(g.free_points(LAZIO), 10);
    // The last talent of a branch takes seven points.
    let path = [("orators", 3), ("press", 1), ("clubs", 2), ("voice", 1)];
    learn(&w, &mut g, &path).unwrap();
    assert_eq!(g.free_points(LAZIO), 3);
    let m = g.talents(LAZIO);
    assert_eq!((m.people, m.influence), (3 * 10 + 2 * 15 + 25, 1 + 3));
    learn(&w, &mut g, &[("national_guard", 2), ("drill", 1)]).unwrap();
    assert_eq!(g.free_points(LAZIO), 0);
}

#[test]
fn every_branch_can_be_climbed_to_its_end_but_never_filled() {
    for b in &POLITICS.branches {
        let ranks: usize = b.talents.iter().map(|t| t.ranks).sum();
        assert!(ranks > POLITICS.points, "{}", b.name);
        let mut learned: Vec<String> = vec![];
        while let Some(t) = b
            .talents
            .iter()
            .find(|t| learn_check(&learned, &t.id).is_ok())
        {
            learned.push(t.id.clone())
        }
        assert_eq!(learned.len(), ranks, "{}", b.name);
        let top = b.talents.iter().map(|t| t.row).max().unwrap();
        assert!((top - 1) * POLITICS.points_per_row < POLITICS.points);
        // Nothing in the file is without an effect.
        for t in &b.talents {
            assert_ne!(t.gives, Default::default(), "{}", t.id);
            assert!(find(&t.id).is_some())
        }
    }
}

#[test]
fn a_reset_takes_the_points_too_and_they_come_back_one_a_day() {
    let (w, mut g) = campaign();
    days(&w, &mut g, 10);
    assert!(g.apply(&w, ResetTalents).is_err());
    learn(&w, &mut g, &[("orators", 3), ("press", 2)]).unwrap();
    g.tick(&w, 600);
    g.apply(&w, ResetTalents).unwrap();
    assert!(g.government(LAZIO).talents.is_empty());
    assert_eq!(g.talents(LAZIO), Default::default());
    assert_eq!((g.talent_points(LAZIO), g.free_points(LAZIO)), (0, 0));
    // The others keep theirs.
    assert_eq!(g.talent_points(UMBRIA), 10);
    assert_eq!(g.next_point(LAZIO), Some(840));
    g.tick(&w, 840);
    assert_eq!(g.free_points(LAZIO), 1);
    days(&w, &mut g, 20);
    assert_eq!(g.free_points(LAZIO), 10);
}

#[test]
fn talents_change_what_their_words_say() {
    let (w, mut g) = campaign();
    days(&w, &mut g, 10);
    let [rm, ri, tr] = ["RM", "RI", "TR"].map(|c| w.id(c));
    let with = |list: &[(&str, usize)]| {
        let mut after = g.clone();
        learn(&w, &mut after, list).unwrap();
        after
    };
    let taxes = |g: &Game| g.budget(LAZIO).taxes;
    let rich = with(&[
        ("fair_taxes", 3),
        ("thrift", 2),
        ("chambers", 2),
        ("boom", 1),
    ]);
    assert_eq!(rich.mods(LAZIO).tax, 9 + 4 + 10);
    assert!(taxes(&rich) > taxes(&g));
    assert_eq!(rich.invest_cost(LAZIO), g.invest_cost(LAZIO) - 50);
    assert_eq!(rich.target(ri), g.target(ri) + 5);
    let built = with(&[("thrift", 2), ("builders", 2)]);
    assert_eq!(g.work_minutes(LAZIO, 1000, true), 1000);
    assert_eq!(built.work_minutes(LAZIO, 1000, true), 840);
    assert_eq!(built.work_minutes(LAZIO, 1000, false), 1000);
    assert_eq!(with(&[("drill", 3)]).work_minutes(LAZIO, 1000, false), 820);
    // Policies and talents add up, also in the plan of a siege.
    let army = g.camps[ri].army;
    let path = [
        ("drill", 3),
        ("national_guard", 1),
        ("officers", 2),
        ("thousand", 1),
    ];
    let strong = with(&path);
    let base = g.battle(LAZIO, tr, army).attack;
    assert_eq!(strong.battle(LAZIO, tr, army).attack, base * 111 / 100);
    let quick = with(&[("drill", 2), ("forced_marches", 2), ("sappers", 2)]);
    assert_eq!(quick.march_time(LAZIO, 1000, [100, 0, 0, 0, 0]), 900);
    assert_eq!(
        quick.conquest_pct(tr, LAZIO),
        g.conquest_pct(tr, LAZIO) * 88 / 100
    );
    // Foreign propaganda finds fewer ears, and envoys find more.
    let deaf = with(&[("press", 2), ("rebuttal", 2)]);
    assert_eq!(deaf.propaganda_pct(rm), g.propaganda_pct(rm) * 70 / 100);
    let kind = with(&[("manners", 3), ("consuls", 1), ("embassies", 2)]);
    let gain = |g: &Game| g.mission_gain(tr, LAZIO, Mission::Aid);
    assert_eq!(gain(&kind), gain(&g) + 8);
    let spies = with(&[("border_guards", 2), ("secret_service", 2)]);
    assert_eq!(spies.watch(LAZIO), g.watch(LAZIO) + 10);
    let op = versalis::espionage::Operation::Influence;
    assert!(spies.spy_risk(LAZIO, tr, op) <= g.spy_risk(LAZIO, tr, op));
    // Another government may know, because every forecast needs it.
    assert_eq!(strong.view(UMBRIA).mods(LAZIO), strong.mods(LAZIO));
}

#[test]
fn happy_and_rich_people_produce_more_influence() {
    let (w, mut g) = campaign();
    let day = g.influence(LAZIO);
    assert_eq!(day.base, 500);
    assert!(day.happiness > 0 && day.economy > 0);
    // From the first day on it is about twice the old five.
    assert!((8..=15).contains(&day.total), "{day:?}");
    let own = |g: &Game| {
        let ids = (0..g.provinces.len()).filter(|&i| g.provinces[i].owner == LAZIO);
        ids.collect::<Vec<_>>()
    };
    for i in own(&g) {
        g.provinces[i].happiness = 100
    }
    let happy = g.influence(LAZIO);
    assert!(happy.happiness > day.happiness && happy.total > day.total);
    assert_eq!(happy.economy, day.economy);
    for i in own(&g) {
        g.provinces[i].jobs = 100;
        g.provinces[i].wealth = 100
    }
    let rich = g.influence(LAZIO);
    assert!(rich.economy > happy.economy && rich.total > happy.total);
    for i in own(&g) {
        let p = &mut g.provinces[i];
        (p.happiness, p.jobs, p.wealth) = (0, 0, 0)
    }
    assert_eq!(g.influence_income(LAZIO), g.rules.influence_daily);
    // What the page says is what midnight pays.
    for i in own(&g) {
        g.provinces[i].happiness = 80
    }
    let (power, income) = (g.regions[LAZIO].power, g.influence_income(LAZIO));
    days(&w, &mut g, 1);
    assert_eq!(g.regions[LAZIO].power, power + income);
}

#[test]
fn propaganda_and_presence_multiply_what_the_people_give() {
    let (w, mut g) = campaign();
    let day = g.influence(LAZIO);
    let people = day.happiness + day.economy;
    assert_eq!((day.propaganda, day.presence), (0, 0));
    g.provinces[w.id("TR")].influence[LAZIO] = 40;
    let loud = g.influence(LAZIO);
    assert_eq!((loud.points, loud.propaganda_pct), (40, 20));
    assert_eq!(loud.propaganda, people * 20 / 100);
    // What a government has at home is not propaganda abroad.
    g.provinces[w.id("RM")].influence[LAZIO] = 90;
    assert_eq!(g.influence(LAZIO), loud);
    for p in g.provinces.iter_mut().filter(|p| p.owner != LAZIO) {
        p.influence[LAZIO] = 30
    }
    assert_eq!(
        g.influence(LAZIO).propaganda_pct,
        POLITICS.influence.limit_pct
    );
    g.regions[LAZIO].power = 1000;
    let cards = vec![Card::TaxReform, Card::Exchange];
    g.apply(&w, Reform(Form::Council, cards)).unwrap();
    g.diplomacy.pacts.push((UMBRIA, LAZIO));
    let known = g.influence(LAZIO);
    assert_eq!((known.presence_pct, known.ties), (25, 1));
    assert_eq!(known.presence, people * 25 / 100);
    assert_eq!(known.policies, 300);
    // Talents add to the people and to the day.
    days(&w, &mut g, 10);
    let before = g.influence(LAZIO);
    learn(&w, &mut g, &[("orators", 3), ("press", 2)]).unwrap();
    let after = g.influence(LAZIO);
    let people = after.happiness + after.economy;
    assert_eq!(after.talents, 200 + people * 30 / 100);
    assert_eq!(after.happiness, before.happiness);
    assert!(after.total >= before.total + 2);
    // A player sees the same number that the host pays.
    assert_eq!(g.view(LAZIO).influence(LAZIO), after);
}

#[test]
fn policies_and_talents_go_together_or_not_at_all() {
    let (w, mut g) = campaign();
    days(&w, &mut g, 3);
    g.regions[LAZIO].power = 10;
    let before = g.clone();
    let order = |cards: &[Card], n| Govern(Form::Council, cards.to_vec(), ids(&[("orators", n)]));
    // One policy too many for the influence, then one point too many.
    let both = [Card::TaxReform, Card::Exchange];
    assert!(g.apply(&w, order(&both, 3)).is_err());
    assert!(g.apply(&w, order(&both[..1], 4)).is_err());
    assert_eq!(g, before);
    g.apply(&w, order(&both[..1], 3)).unwrap();
    assert_eq!(g.government(LAZIO).cards, both[..1]);
    assert_eq!(g.free_points(LAZIO), 0);
    assert_eq!(g.regions[LAZIO].power, 0);
}

#[test]
fn every_kind_of_policy_has_a_branch() {
    for kind in SLOTS {
        let branches = POLITICS.branches.iter();
        assert_eq!(branches.filter(|b| b.slot == Some(kind)).count(), 1);
    }
}

#[test]
fn older_campaigns_go_on_and_get_the_points_of_their_days() {
    let (w, mut g) = campaign();
    g.apply(&w, Reform(Form::Council, vec![Card::Exchange]))
        .unwrap();
    days(&w, &mut g, 6);
    let mut save = serde_json::to_value(&g).unwrap();
    // A save from before talents has none of their fields, and neither has a new one without.
    let text = save["governments"].to_string();
    assert!(
        !text.contains("talents") && !text.contains("reset"),
        "{text}"
    );
    let mut old: Game = serde_json::from_value(save.clone()).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old, g);
    assert_eq!(old.government(LAZIO).cards, [Card::Exchange]);
    assert_eq!(old.free_points(LAZIO), 6);
    learn(&w, &mut old, &[("orators", 3), ("press", 1)]).unwrap();
    let text = serde_json::to_string(&old).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.migrate(&w).unwrap();
    assert_eq!(back, old);
    // What the branches of this server do not know gives its point back.
    let list = ["orators", "gone", "voice", "press"];
    save["governments"][LAZIO]["talents"] = serde_json::json!(list);
    let mut odd: Game = serde_json::from_value(save).unwrap();
    odd.migrate(&w).unwrap();
    assert_eq!(odd.government(LAZIO).talents, ["orators", "press"]);
    assert_eq!(odd.free_points(LAZIO), 4);
    assert_eq!(gifts(&odd.government(LAZIO).talents).people, 10);
}
