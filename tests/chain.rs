//! Troops that go on to the next place when they are done with the last one.
use versalis::{
    chain::{MAX_STEPS, Step},
    game::{Command, Game, Mission},
    geo::World,
    network::RoadOrder,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const ARMY: [u32; 5] = [12, 4, 2, 0, 0];

fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    g.set_army(w.id("RM"), ARMY);
    (w, g)
}
fn reload(g: &Game, w: &World) -> Game {
    let mut g: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    g.migrate(w).unwrap();
    g
}
fn seat(w: &World, code: &str) -> usize {
    w.depot(w.id(code))
}
fn go(to: usize) -> Step {
    Step {
        to,
        attack: false,
        trespass: false,
    }
}
fn take(to: usize) -> Step {
    Step {
        to,
        attack: true,
        trespass: true,
    }
}
/// The whole army of Roma leaves for one place and then takes these steps.
fn chain(w: &World, g: &mut Game, to: usize, attack: bool, steps: Vec<Step>) -> u32 {
    g.apply(
        w,
        Command::Junction(RoadOrder::March {
            from: seat(w, "RM"),
            to,
            army: ARMY,
            attack,
            trespass: attack,
        }),
    )
    .unwrap();
    let id = g.orders[0].id;
    g.apply(w, Command::Then(id, steps)).unwrap();
    id
}
/// Run until nothing is on the road or under siege any more.
fn settle(w: &World, g: &mut Game) {
    for _ in 0..400 {
        if g.orders.is_empty() && g.sieges.is_empty() {
            return;
        }
        g.tick(w, 60)
    }
    panic!("the chain never ends")
}
fn told(g: &Game, r: usize, icon: &str) -> usize {
    let mine = |e: &&versalis::game::Event| e.icon == icon && e.notifies(r);
    g.log.iter().filter(mine).count()
}

#[test]
fn troops_walk_the_whole_chain() {
    let (w, mut g) = setup();
    let [rieti, viterbo, latina] = ["RI", "VT", "LT"].map(|c| seat(&w, c));
    // The step to the place where they already are costs no time.
    let steps = vec![go(rieti), go(viterbo), go(latina)];
    let id = chain(&w, &mut g, rieti, false, steps);
    let o = g.order(id).unwrap().clone();
    let plan = g.after_order(&w, &o);
    assert_eq!((plan.here, plan.legs.len()), (latina, 2));
    let mut g = reload(&g, &w);
    let before = g.camps[w.id("RI")].army;
    g.tick(&w, o.end - g.now);
    // The same number, so the card of the column stays open. Rieti keeps its own men.
    let next = g.order(id).unwrap();
    assert_eq!((next.from, next.to), (w.id("RI"), w.id("VT")));
    assert_eq!(next.then, [go(latina)]);
    assert_eq!(next.army, ARMY);
    assert_eq!(next.end, plan.legs[0].end);
    assert_eq!(g.camps[w.id("RI")].army, before);
    let here = g.camps[w.id("LT")].army;
    settle(&w, &mut g);
    let there = g.camps[w.id("LT")].army;
    assert_eq!(there, std::array::from_fn(|u| here[u] + ARMY[u]));
}

#[test]
fn a_chain_goes_on_from_a_captured_city_to_the_next_attack() {
    let (w, mut g) = setup();
    let (terni, perugia) = (w.id("TR"), w.id("PG"));
    g.set_army(terni, [1, 0, 0, 0, 0]);
    g.set_army(perugia, [1, 0, 0, 0, 0]);
    let gold = g.regions[LAZIO].gold;
    let steps = vec![take(w.depot(perugia)), go(w.depot(terni))];
    let id = chain(&w, &mut g, w.depot(terni), true, steps);
    let paid = gold - g.regions[LAZIO].gold;
    assert!(paid > 0);
    let plan = g.after_order(&w, g.order(id).unwrap());
    assert_eq!((plan.here, plan.legs.len()), (w.depot(terni), 2));
    assert_eq!(plan.game.provinces[perugia].owner, LAZIO);
    // The siege keeps the chain and the number of the column.
    while g.sieges.is_empty() {
        g.tick(&w, 30)
    }
    let mut g = reload(&g, &w);
    assert_eq!((g.sieges[0].id, g.sieges[0].then.len()), (id, 2));
    while g.order(id).is_none() {
        g.tick(&w, 30)
    }
    let o = g.order(id).unwrap();
    assert_eq!((o.kind, o.to), (Mission::Attack, perugia));
    assert_eq!(g.provinces[terni].owner, LAZIO);
    settle(&w, &mut g);
    assert_eq!(g.provinces[perugia].owner, LAZIO);
    // The last step found the place in the hands of its own government.
    assert!(g.provinces[terni].troops > 0);
    assert_eq!(g.provinces[perugia].troops, 0);
}

#[test]
fn troops_that_cannot_go_on_stay_and_say_so() {
    let (w, mut g) = setup();
    let (rieti, terni) = (seat(&w, "RI"), w.id("TR"));
    // Umbria holds Terni, and nobody ordered an attack.
    let id = chain(&w, &mut g, rieti, false, vec![go(w.depot(terni))]);
    let army = g.camps[w.id("RI")].army;
    let old = told(&g, LAZIO, "flag");
    g.tick(&w, g.order(id).unwrap().end - g.now);
    assert!(g.orders.is_empty());
    let now = g.camps[w.id("RI")].army;
    assert_eq!(now, std::array::from_fn(|u| army[u] + ARMY[u]));
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
    assert_eq!(told(&g, LAZIO, "flag"), old + 1);
    // The news is for the government of these troops alone.
    let news = g.log.iter().find(|e| e.icon == "flag").unwrap();
    assert!(!news.visible(UMBRIA));

    // An attack without the gold for it does not leave either.
    let (w, mut g) = setup();
    let id = chain(&w, &mut g, rieti, false, vec![take(w.depot(terni))]);
    g.regions[LAZIO].gold = 0;
    g.tick(&w, g.order(id).unwrap().end - g.now);
    assert!(g.orders.is_empty() && !g.diplomacy.at_war(LAZIO, UMBRIA));
}

#[test]
fn a_chain_can_change_until_it_ends() {
    let (w, mut g) = setup();
    let [rieti, viterbo] = ["RI", "VT"].map(|c| seat(&w, c));
    let id = chain(&w, &mut g, rieti, false, vec![go(viterbo)]);
    // Nobody else commands these troops or knows where they go.
    assert!(g.view(LAZIO).order(id).unwrap().then.len() == 1);
    assert!(g.view(UMBRIA).order(id).unwrap().then.is_empty());
    g.region = UMBRIA;
    assert!(g.apply(&w, Command::Then(id, vec![])).is_err());
    g.region = LAZIO;
    let long = vec![go(viterbo); MAX_STEPS + 1];
    assert!(g.apply(&w, Command::Then(id, long)).is_err());
    assert!(
        g.apply(&w, Command::Then(id, vec![go(usize::MAX)]))
            .is_err()
    );
    assert_eq!(g.order(id).unwrap().then, [go(viterbo)]);
    g.apply(&w, Command::Then(id, vec![])).unwrap();
    assert!(g.order(id).unwrap().then.is_empty());
    // A halt and a new target end the chain.
    g.apply(&w, Command::Then(id, vec![go(viterbo)])).unwrap();
    g.tick(&w, 31);
    g.apply(
        &w,
        Command::Redirect {
            id,
            to: seat(&w, "LT"),
            attack: false,
            trespass: false,
        },
    )
    .unwrap();
    assert!(g.order(id).unwrap().then.is_empty());
    g.apply(&w, Command::Then(id, vec![go(viterbo)])).unwrap();
    g.apply(&w, Command::Halt(id)).unwrap();
    assert!(g.orders.iter().all(|o| o.then.is_empty()));
    // A damaged save is refused.
    g.orders[0].then = vec![go(usize::MAX)];
    let mut bad: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert!(bad.migrate(&w).is_err());
}

#[test]
fn a_siege_takes_new_steps() {
    let (w, mut g) = setup();
    let terni = w.id("TR");
    g.set_army(terni, [1, 0, 0, 0, 0]);
    let id = chain(&w, &mut g, w.depot(terni), true, vec![]);
    while g.sieges.is_empty() {
        g.tick(&w, 30)
    }
    let steps = vec![go(seat(&w, "RI"))];
    g.apply(&w, Command::ThenSiege(terni, steps)).unwrap();
    let plan = g.after_siege(&w, &g.sieges[0]);
    assert_eq!(plan.here, seat(&w, "RI"));
    assert!(plan.legs[0].closed.is_empty() && plan.game.now > g.sieges[0].until);
    settle(&w, &mut g);
    assert_eq!(g.provinces[terni].owner, LAZIO);
    assert_eq!(g.provinces[terni].troops, 0);
    assert!(g.order(id).is_none() && g.provinces[w.id("RI")].troops > 12);
}
