//! Troops at places that others hold: they go exactly where they are sent, and an attack meets
//! everybody who defends the place.
use versalis::{
    camp::count,
    chain::Step,
    coalitions::Coalition,
    game::{Command, Game, Mission, SAVE_VERSION},
    geo::World,
    guests::Guest,
    network::{Node, RoadOrder},
    neutrality::Action,
    peace::Peace,
    sight::View,
    treaty::{Offer, Pledge, Term},
};
const TOSCANA: usize = 8;
const UMBRIA: usize = 9;
const LAZIO: usize = 11;
const ABRUZZO: usize = 12;

fn setup() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    g.set_army(w.id("RM"), [10, 0, 0, 0, 0]);
    g.set_army(w.id("RI"), [12, 0, 0, 0, 0]);
    for r in &mut g.regions {
        r.gold = 5_000
    }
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
/// An intersection of a province, the nearest one to its city.
fn crossing(w: &World, code: &str) -> usize {
    let areas = &w.places[w.id(code)].areas;
    let mut all = areas.iter().copied().filter(|&a| w.junction(a));
    all.next().unwrap()
}
fn march(from: usize, to: usize, men: u32, attack: bool, trespass: bool) -> Command {
    Command::Junction(RoadOrder::March {
        from,
        to,
        army: [men, 0, 0, 0, 0],
        attack,
        trespass,
    })
}
/// Give an order for a region and let its troops arrive.
fn go(w: &World, g: &mut Game, r: usize, order: Command) {
    g.region = r;
    g.apply(w, order).unwrap();
    g.region = LAZIO;
    let end = g.orders.last().unwrap().end;
    g.tick(w, end - g.now);
}
fn ally(g: &mut Game, members: &[usize]) {
    let id = 900 + g.network.coalitions.len() as u32;
    g.network.coalitions.push(Coalition {
        id,
        name: format!("League{id}"),
        charter: String::new(),
        open: false,
        members: members.to_vec(),
        invites: vec![],
        applications: vec![],
    })
}
fn post(g: &mut Game, w: &World, a: usize, men: u32) {
    g.network.nodes.insert(
        a,
        Node {
            province: w.areas[a].province,
            army: [men, 0, 0, 0, 0],
            ..Default::default()
        },
    );
}
fn visit(g: &mut Game, w: &World, a: usize, region: usize, men: u32) {
    g.network.guests.push(Guest {
        region,
        province: w.areas[a].province,
        junction: w.junction(a).then_some(a),
        army: [men, 0, 0, 0, 0],
    })
}

#[test]
fn troops_go_exactly_where_they_are_sent() {
    let (w, mut g) = setup();
    let (rieti, terni) = (seat(&w, "RI"), seat(&w, "TR"));
    let near = crossing(&w, "TR");
    post(&mut g, &w, near, 3);
    // Umbria has not opened its land, so the player has to insist.
    assert!(g.apply(&w, march(rieti, near, 5, false, false)).is_err());
    go(&w, &mut g, LAZIO, march(rieti, near, 5, false, true));
    assert!(g.orders.is_empty() && g.sieges.is_empty());
    let mut g = reload(&g, &w);
    // They stand there beside the troops of the holder, and nobody is at war.
    assert_eq!(count(g.troops_of(&w, near, LAZIO)), 5);
    assert_eq!(count(g.at_node(&w, near)), 3);
    assert_eq!(g.military_owner(&w, near), UMBRIA);
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
    // More troops join them, some go on to the city and leave the others behind.
    go(&w, &mut g, LAZIO, march(rieti, near, 2, false, true));
    assert_eq!(count(g.troops_of(&w, near, LAZIO)), 7);
    let garrison = g.provinces[w.id("TR")].troops;
    go(&w, &mut g, LAZIO, march(near, terni, 3, false, true));
    assert_eq!(count(g.troops_of(&w, near, LAZIO)), 4);
    assert_eq!(count(g.troops_of(&w, terni, LAZIO)), 3);
    let province = &g.provinces[w.id("TR")];
    assert_eq!((province.owner, province.troops), (UMBRIA, garrison));
    // They see what is around them.
    assert!(g.sight(&w, LAZIO).view(terni) == View::Troops);
    // An undone order puts them back where they stood.
    g.apply(&w, march(terni, rieti, 3, false, true)).unwrap();
    assert!(g.network.guests.iter().all(|v| v.junction.is_some()));
    let id = g.orders[0].id;
    let mut g = reload(&g, &w);
    g.apply(&w, Command::Halt(id)).unwrap();
    assert_eq!(count(g.troops_of(&w, terni, LAZIO)), 3);
    // More than there are cannot leave.
    assert!(g.apply(&w, march(terni, rieti, 4, false, true)).is_err());
}

#[test]
fn partners_only_move_on_each_others_land() {
    let (w, mut g) = setup();
    ally(&mut g, &[LAZIO, UMBRIA]);
    let (rieti, terni, perugia) = (seat(&w, "RI"), seat(&w, "TR"), seat(&w, "PG"));
    let opinion = g.diplomacy.opinion[UMBRIA][LAZIO];
    assert!(g.opponents(&w, terni, LAZIO).is_empty());
    assert!(g.apply(&w, march(rieti, terni, 6, true, true)).is_err());
    g.apply(&w, march(rieti, terni, 6, false, false)).unwrap();
    // From there they go on to another place, as the player likes.
    let id = g.orders[0].id;
    let steps = vec![Step {
        to: perugia,
        attack: true,
        trespass: true,
    }];
    g.apply(&w, Command::Then(id, steps)).unwrap();
    let plan = g.after_order(&w, g.order(id).unwrap());
    assert_eq!(plan.here, perugia);
    assert_eq!(plan.legs[0].trip.stops.last(), Some(&perugia));
    g.tick(&w, g.order(id).unwrap().end - g.now);
    let o = g.order(id).unwrap();
    assert_eq!((o.kind, o.to), (Mission::Transfer, w.id("PG")));
    g.tick(&w, o.end - g.now);
    assert!(g.orders.is_empty() && g.sieges.is_empty() && g.diplomacy.wars.is_empty());
    assert_eq!(count(g.troops_of(&w, perugia, LAZIO)), 6);
    assert_eq!(g.provinces[w.id("PG")].owner, UMBRIA);
    assert_eq!(g.diplomacy.opinion[UMBRIA][LAZIO], opinion);
}

#[test]
fn an_attack_meets_everybody_who_defends_the_place() {
    let (w, mut g) = setup();
    ally(&mut g, &[LAZIO, UMBRIA]);
    let near = crossing(&w, "PG");
    post(&mut g, &w, near, 4);
    visit(&mut g, &w, near, LAZIO, 6);
    // Somebody who only passes by keeps out of it.
    visit(&mut g, &w, near, ABRUZZO, 2);
    assert_eq!(g.opponents(&w, near, TOSCANA), [UMBRIA, LAZIO]);
    let node = g.network.nodes[&near].clone();
    let fight = |g: &Game, men| g.skirmish(&w, TOSCANA, [men, 0, 0, 0, 0], near, &node, g.now);
    let mut alone = g.clone();
    alone.network.guests.clear();
    assert!(fight(&g, 8).1 >= 2 * fight(&alone, 8).1);

    // Eight men beat the four of Umbria, but not the ten of the coalition.
    let siena = seat(&w, "SI");
    g.set_army(w.id("SI"), [40, 0, 0, 0, 0]);
    let mut lost = g.clone();
    go(&w, &mut lost, TOSCANA, march(siena, near, 8, true, true));
    assert_eq!(count(lost.at_node(&w, near)), 4);
    assert_eq!(count(lost.troops_of(&w, near, LAZIO)), 6);
    assert!(lost.diplomacy.at_war(TOSCANA, UMBRIA) && lost.diplomacy.at_war(TOSCANA, LAZIO));

    // The war with the guests begins with the fight. The attacker started it.
    g.region = TOSCANA;
    g.apply(&w, march(siena, near, 40, true, true)).unwrap();
    g.region = LAZIO;
    assert!(g.diplomacy.at_war(TOSCANA, UMBRIA));
    let mut g = reload(&g, &w);
    g.tick(&w, g.orders[0].end - g.now);
    let mut wars = g.diplomacy.wars.iter();
    let war = wars.find(|x| x.involves(TOSCANA, LAZIO)).unwrap();
    assert_eq!((war.attacker, war.defender), (TOSCANA, LAZIO));
    assert!(!g.diplomacy.at_war(TOSCANA, ABRUZZO));
    // The winner holds the place. Its defenders are gone, the bystanders are not.
    assert_eq!(g.military_owner(&w, near), TOSCANA);
    let left = count(g.at_node(&w, near));
    assert!((20..40).contains(&left), "{left}");
    assert_eq!(count(g.troops_of(&w, near, LAZIO)), 0);
    assert_eq!(count(g.troops_of(&w, near, ABRUZZO)), 2);
    reload(&g, &w);
}

#[test]
fn friends_defend_a_city_together() {
    let (w, mut g) = setup();
    ally(&mut g, &[LAZIO, UMBRIA]);
    let (pg, siena) = (w.id("PG"), seat(&w, "SI"));
    let hall = w.depot(pg);
    g.set_army(pg, [4, 0, 0, 0, 0]);
    g.set_army(w.id("SI"), [60, 0, 0, 0, 0]);
    let men = 8;
    let alone = g.battle(TOSCANA, pg, [men, 0, 0, 0, 0]);
    visit(&mut g, &w, hall, LAZIO, 12);
    let both = g.battle(TOSCANA, pg, [men, 0, 0, 0, 0]);
    assert!(both.defense > 2 * alone.defense && !both.won());
    // The forecast of a map that hides the garrison counts them as well.
    let blind = g.view(TOSCANA).battle(TOSCANA, pg, [men, 0, 0, 0, 0]);
    assert_eq!(blind.defense, both.defense);

    let mut lost = g.clone();
    go(&w, &mut lost, TOSCANA, march(siena, hall, men, true, true));
    assert!(lost.sieges[0].fighting && lost.diplomacy.at_war(TOSCANA, LAZIO));
    let mut lost = reload(&lost, &w);
    lost.tick(&w, lost.sieges[0].until - lost.now);
    assert!(lost.sieges.is_empty());
    // Garrison and guests share the losses.
    let (own, guests) = (lost.provinces[pg].troops, lost.troops_of(&w, hall, LAZIO));
    assert!(
        own <= 4 && (6..12).contains(&count(guests)),
        "{own} {guests:?}"
    );

    go(&w, &mut g, TOSCANA, march(siena, hall, 60, true, true));
    for _ in 0..400 {
        if g.sieges.is_empty() {
            break;
        }
        g.tick(&w, 60)
    }
    assert_eq!(g.provinces[pg].owner, TOSCANA);
    assert!(g.network.guests.is_empty());
}

#[test]
fn a_city_without_a_garrison_is_held_by_its_guests() {
    let (w, mut g) = setup();
    ally(&mut g, &[LAZIO, UMBRIA]);
    let (pg, siena) = (w.id("PG"), seat(&w, "SI"));
    g.set_army(pg, [0; 5]);
    g.set_army(w.id("SI"), [20, 0, 0, 0, 0]);
    let attack = march(siena, w.depot(pg), 20, true, true);
    go(&w, &mut g, TOSCANA, attack);
    assert!(!g.sieges[0].fighting && !g.diplomacy.at_war(TOSCANA, LAZIO));
    // Partners who reach the city during the occupation stop it.
    visit(&mut g, &w, w.depot(pg), LAZIO, 30);
    g.tick(&w, 1);
    assert!(g.sieges[0].fighting && g.diplomacy.at_war(TOSCANA, LAZIO));
    g.tick(&w, g.sieges[0].until - g.now);
    assert!(g.sieges.is_empty() && g.provinces[pg].owner == UMBRIA);
    assert!(count(g.troops_of(&w, w.depot(pg), LAZIO)) > 0);
}

#[test]
fn friends_of_the_attacker_keep_out_of_the_fight() {
    let (w, mut g) = setup();
    ally(&mut g, &[TOSCANA, ABRUZZO]);
    let near = crossing(&w, "PG");
    post(&mut g, &w, near, 2);
    visit(&mut g, &w, near, ABRUZZO, 5);
    g.set_army(w.id("SI"), [20, 0, 0, 0, 0]);
    let attack = march(seat(&w, "SI"), near, 20, true, true);
    go(&w, &mut g, TOSCANA, attack);
    assert_eq!(g.military_owner(&w, near), TOSCANA);
    assert_eq!(count(g.troops_of(&w, near, ABRUZZO)), 5);
    assert!(!g.diplomacy.at_war(TOSCANA, ABRUZZO));
    // Two partners besiege the same city. The slower one joins the other in it.
    let pg = w.id("PG");
    g.set_army(pg, [0; 5]);
    g.set_army(w.id("SI"), [30, 0, 0, 0, 0]);
    let hall = w.depot(pg);
    g.region = ABRUZZO;
    g.apply(&w, march(near, hall, 5, true, true)).unwrap();
    g.region = TOSCANA;
    let siena = seat(&w, "SI");
    g.apply(&w, march(siena, hall, 30, true, true)).unwrap();
    g.region = LAZIO;
    for _ in 0..400 {
        g.tick(&w, 60);
        if g.orders.is_empty() && g.sieges.is_empty() {
            break;
        }
    }
    let owner = g.provinces[pg].owner;
    assert!([TOSCANA, ABRUZZO].contains(&owner));
    assert!(!g.diplomacy.at_war(TOSCANA, ABRUZZO));
    let other = TOSCANA + ABRUZZO - owner;
    assert!(count(g.troops_of(&w, hall, owner)) > 0);
    assert!(count(g.troops_of(&w, hall, other)) > 0);
}

#[test]
fn nobody_has_to_put_up_with_foreign_troops() {
    let (w, mut g) = setup();
    let (rieti, ri) = (seat(&w, "RI"), w.id("RI"));
    visit(&mut g, &w, rieti, UMBRIA, 3);
    // The garrison attacks them where it stands. Nobody has to march for that.
    assert!(g.apply(&w, march(rieti, rieti, 9, false, false)).is_err());
    assert_eq!(g.opponents(&w, rieti, LAZIO), [UMBRIA]);
    g.apply(&w, march(rieti, rieti, 9, true, false)).unwrap();
    assert!(g.orders.is_empty() && g.network.guests.is_empty());
    assert!(g.diplomacy.at_war(LAZIO, UMBRIA));
    assert!((3..12).contains(&g.provinces[ri].troops));
    // A partner's guests are welcome.
    ally(&mut g, &[LAZIO, ABRUZZO]);
    visit(&mut g, &w, rieti, ABRUZZO, 3);
    assert!(g.apply(&w, march(rieti, rieti, 3, true, false)).is_err());
}

#[test]
fn guests_attack_the_place_where_they_stand() {
    let (w, mut g) = setup();
    let (near, terni) = (crossing(&w, "TR"), w.id("TR"));
    post(&mut g, &w, near, 2);
    visit(&mut g, &w, near, LAZIO, 12);
    visit(&mut g, &w, w.depot(terni), LAZIO, 40);
    g.apply(&w, march(near, near, 12, true, false)).unwrap();
    assert_eq!(g.military_owner(&w, near), LAZIO);
    assert!((6..=12).contains(&count(g.at_node(&w, near))));
    // In a city they begin a siege, from the inside.
    let hall = w.depot(terni);
    g.apply(&w, march(hall, hall, 40, true, false)).unwrap();
    assert_eq!((g.sieges[0].province, g.sieges[0].region), (terni, LAZIO));
    let mut g = reload(&g, &w);
    for _ in 0..200 {
        g.tick(&w, 60)
    }
    assert_eq!(g.provinces[terni].owner, LAZIO);
}

#[test]
fn peace_sends_the_guests_home() {
    let (w, mut g) = setup();
    let near = crossing(&w, "TR");
    visit(&mut g, &w, near, LAZIO, 4);
    visit(&mut g, &w, near, ABRUZZO, 4);
    visit(&mut g, &w, seat(&w, "RI"), UMBRIA, 4);
    g.apply(&w, Command::Declare(UMBRIA)).unwrap();
    let men = |g: &Game, r| g.garrisons(r);
    let before = [LAZIO, UMBRIA].map(|r| men(&g, r) + 4);
    let peace = Offer {
        to: UMBRIA,
        give: vec![Term::Gold(4000)],
        pledges: vec![Pledge::Peace],
        ..Default::default()
    };
    g.apply(&w, Command::Propose(peace)).unwrap();
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
    let mut left = g.network.guests.iter().map(|v| v.region);
    assert_eq!((left.next(), left.next()), (Some(ABRUZZO), None));
    assert_eq!([LAZIO, UMBRIA].map(|r| men(&g, r)), before);
    reload(&g, &w);
}

#[test]
fn guests_are_paid_seen_and_saved() {
    let (w, mut g) = setup();
    let near = crossing(&w, "TR");
    let upkeep = g.budget(LAZIO).upkeep;
    visit(&mut g, &w, near, LAZIO, 10);
    assert!(g.budget(LAZIO).upkeep > upkeep);
    // Whoever has no eyes there does not learn of them.
    let shown = |r: usize| g.look(&w, r).network.guests.len();
    assert_eq!((shown(LAZIO), shown(UMBRIA), shown(19)), (1, 1, 0));

    assert_eq!(SAVE_VERSION, 12);
    let old = serde_json::to_value(&g).unwrap();
    // Older saves know no guests.
    let mut bare = old.clone();
    let network = bare["network"].as_object_mut().unwrap();
    network.remove("guests").unwrap();
    let mut before: Game = serde_json::from_value(bare).unwrap();
    before.migrate(&w).unwrap();
    assert!(before.network.guests.is_empty());
    // Damaged ones are refused.
    let bad = |change: &dyn Fn(&mut Guest)| {
        let mut g: Game = serde_json::from_value(old.clone()).unwrap();
        change(&mut g.network.guests[0]);
        g.migrate(&w).is_err()
    };
    assert!(!bad(&|_| ()));
    assert!(bad(&|v| v.region = 20));
    assert!(bad(&|v| v.region = UMBRIA));
    assert!(bad(&|v| v.province = usize::MAX));
    assert!(bad(&|v| v.junction = Some(usize::MAX)));
    assert!(bad(&|v| v.army = [0; 5]));
}

#[test]
fn a_neutral_country_has_guests_only_while_its_roads_are_open() {
    let (w, mut g) = setup();
    let (rieti, near) = (seat(&w, "RI"), crossing(&w, "TR"));
    let choose = |g: &mut Game, action| {
        g.region = UMBRIA;
        g.apply(&w, Command::Neutrality(action)).unwrap();
        g.region = LAZIO;
        reload(g, &w);
    };
    // Its own troops leave the friends they stood beside.
    visit(&mut g, &w, seat(&w, "SI"), UMBRIA, 2);
    let men = |g: &Game, r: usize| -> u32 {
        let own = g.provinces.iter().filter(|p| p.owner == r);
        own.map(|p| p.troops).sum()
    };
    let home = men(&g, UMBRIA);
    choose(&mut g, Action::Declare(true));
    assert!(g.network.guests.is_empty());
    assert_eq!(men(&g, UMBRIA), home + 2);
    // Open roads are open for everybody, also to stay. Nobody can attack them there.
    go(&w, &mut g, LAZIO, march(rieti, near, 5, false, false));
    assert_eq!(count(g.troops_of(&w, near, LAZIO)), 5);
    let home = men(&g, LAZIO);
    assert!(g.apply(&w, march(near, near, 5, true, true)).is_err());
    // Closed roads send them home, with whoever is still on the way.
    g.apply(&w, march(rieti, near, 3, false, false)).unwrap();
    choose(&mut g, Action::Roads(false));
    assert!(g.network.guests.is_empty());
    assert_eq!(men(&g, LAZIO), home + 5 - 3);
    g.tick(&w, g.orders[0].end - g.now);
    assert!(g.network.guests.is_empty());
    assert_eq!(men(&g, LAZIO), home + 5);
    // Nobody insists on a way through a neutral country.
    assert!(g.apply(&w, march(rieti, near, 3, false, true)).is_err());
}

#[test]
fn neutral_troops_never_insist_on_a_way() {
    let (w, mut g) = setup();
    g.apply(&w, Command::Neutrality(Action::Declare(false)))
        .unwrap();
    let (rieti, near) = (seat(&w, "RI"), crossing(&w, "TR"));
    let err = g.apply(&w, march(rieti, near, 3, false, true)).unwrap_err();
    assert!(err.contains("You are neutral"), "{err}");
    g.apply(&w, march(rieti, seat(&w, "RM"), 3, false, false))
        .unwrap();
}

#[test]
fn only_whoever_starts_a_war_pays_for_the_opening_peace() {
    let (w, mut g) = setup();
    g.peace = Peace {
        until: 20_000,
        ..Default::default()
    };
    // Umbria attacks Lazio. Its partner Toscana stands beside it and has stayed out of the war.
    g.region = UMBRIA;
    g.apply(&w, Command::Declare(LAZIO)).unwrap();
    g.region = LAZIO;
    assert!(g.broke_peace(UMBRIA) && !g.broke_peace(LAZIO));
    ally(&mut g, &[UMBRIA, TOSCANA]);
    let near = crossing(&w, "TR");
    post(&mut g, &w, near, 1);
    visit(&mut g, &w, near, TOSCANA, 1);
    assert_eq!(g.victims(&w, near, LAZIO), [UMBRIA]);
    // The weak troops of Umbria count for less than those of Toscana.
    let node = g.network.nodes[&near].clone();
    let fight = |g: &Game| {
        g.skirmish(&w, LAZIO, [12, 0, 0, 0, 0], near, &node, g.now)
            .1
    };
    let together = fight(&g);
    let mut calm = g.clone();
    calm.peace = Peace::default();
    assert!(together < fight(&calm));
    calm.network.guests.clear();
    assert!(together > fight(&calm));
    let road = w.path(seat(&w, "RI"), near, &vec![true; w.areas.len()]).0;
    let at = |g: &Game| g.journey(&w, LAZIO, &road, [12, 0, 0, 0, 0], 0.);
    let usual = at(&g);
    go(
        &w,
        &mut g,
        LAZIO,
        march(seat(&w, "RI"), near, 12, true, true),
    );
    assert!(g.diplomacy.at_war(LAZIO, TOSCANA));
    assert_eq!(g.military_owner(&w, near), LAZIO);
    assert!(!g.broke_peace(LAZIO));
    assert_eq!(at(&g), usual);
}

#[test]
fn uninvited_troops_are_thrown_out_without_a_penalty() {
    let (w, mut g) = setup();
    g.peace = Peace {
        until: 20_000,
        ..Default::default()
    };
    let rieti = seat(&w, "RI");
    visit(&mut g, &w, rieti, UMBRIA, 3);
    let mut invited = g.clone();
    invited.seat(UMBRIA, "Bea", false).unwrap();
    let mut offer = Offer {
        to: UMBRIA,
        ..Default::default()
    };
    offer.pledges.push(Pledge::Access);
    invited.apply(&w, Command::Propose(offer)).unwrap();
    invited.region = UMBRIA;
    let id = invited.diplomacy.proposals[0].id;
    invited.apply(&w, Command::Answer(id, true)).unwrap();
    invited.region = LAZIO;
    assert!(!g.breaks_peace(LAZIO, UMBRIA));
    assert!(g.breaks_peace(LAZIO, TOSCANA));
    assert!(invited.breaks_peace(LAZIO, UMBRIA));
    g.apply(&w, march(rieti, rieti, 9, true, false)).unwrap();
    assert!(g.diplomacy.at_war(LAZIO, UMBRIA));
    assert!(!g.broke_peace(LAZIO) && !g.broke_peace(UMBRIA));
}
