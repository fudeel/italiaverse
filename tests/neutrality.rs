use versalis::{
    catalog::{TREE, item},
    coalitions,
    diplomacy::Policy,
    espionage::{Operation, REVOLT},
    game::{Command::*, Game, Mission::*},
    geo::World,
    neutrality::{Action, Loss},
    passage::Travel,
    peace::Peace,
    treaty::{Accord, Offer, Pledge, Term},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const MARCHE: usize = 10;
const ABRUZZO: usize = 12;

/// Players in Lazio, Umbria and Toscana. Umbria is neutral with closed roads.
fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for (r, name) in [(LAZIO, "Ada"), (UMBRIA, "Bea"), (TOSCANA, "Ciro")] {
        g.seat(r, name, r == LAZIO).unwrap();
    }
    order(&w, &mut g, UMBRIA, Neutrality(Action::Declare(false))).unwrap();
    (w, g)
}
fn order(w: &World, g: &mut Game, r: usize, cmd: versalis::game::Command) -> Result<(), String> {
    g.region = r;
    let done = g.apply(w, cmd);
    g.region = LAZIO;
    done
}
fn offer(to: usize) -> Offer {
    Offer {
        to,
        ..Default::default()
    }
}
fn march(
    w: &World,
    from: &str,
    to: &str,
    kind: versalis::game::Mission,
    trespass: bool,
) -> versalis::game::Command {
    March {
        from: w.id(from),
        to: w.id(to),
        kind,
        army: [1, 0, 0, 0, 0],
        trespass,
    }
}

#[test]
fn nobody_attacks_a_neutral_country_and_it_attacks_nobody() {
    let (w, mut g) = campaign();
    assert!(g.neutral(UMBRIA).is_some());
    let err = g
        .apply(&w, march(&w, "RI", "TR", Attack, true))
        .unwrap_err();
    assert!(err.contains("Umbria is neutral"), "{err}");
    assert!(g.apply(&w, Declare(UMBRIA)).is_err());
    let err = order(&w, &mut g, UMBRIA, Declare(LAZIO)).unwrap_err();
    assert!(err.contains("You are neutral"), "{err}");
    assert!(order(&w, &mut g, UMBRIA, march(&w, "TR", "RI", Attack, true)).is_err());
    assert!(g.diplomacy.wars.is_empty() && g.orders.is_empty());
    // It moves its own troops and wins provinces over as before.
    order(&w, &mut g, UMBRIA, march(&w, "TR", "PG", Transfer, false)).unwrap();
    let campaign = Send {
        from: w.id("TR"),
        to: w.id("RI"),
        kind: Propaganda,
        men: 0,
    };
    order(&w, &mut g, UMBRIA, campaign).unwrap();
    assert!(g.neutral(UMBRIA).is_some());
    // The state survives a save and reaches every player.
    let mut loaded: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded, g);
    assert!(g.view(TOSCANA).neutral(UMBRIA).is_some());
}

#[test]
fn the_roads_are_open_to_everybody_or_to_nobody() {
    let (w, mut g) = campaign();
    let inside = w.depot(w.id("PG"));
    let open = |g: &Game, region| {
        let travel = Travel::Troops {
            region,
            target: None,
        };
        g.open_areas(&w, travel)[inside]
    };
    for r in (0..20).filter(|&r| r != UMBRIA) {
        assert!(!open(&g, r));
    }
    // Nobody marches through, not even without permission.
    g.change_owner(w.id("PU"), LAZIO);
    let through = |trespass| march(&w, "RI", "PU", Transfer, trespass);
    let err = g.apply(&w, through(true)).unwrap_err();
    assert!(err.contains("lets nobody through"), "{err}");
    // No favorites: neither a request nor a treaty opens them for one country.
    let areas = w.places[w.id("TR")].areas[..1].to_vec();
    let err = g.apply(&w, Passage(UMBRIA, areas)).unwrap_err();
    assert!(err.contains("open to everybody or to nobody"), "{err}");
    let borders = Offer {
        pledges: vec![Pledge::Access],
        ..offer(UMBRIA)
    };
    assert!(g.apply(&w, Propose(borders)).is_err());
    // Its own troops always cross it.
    assert!(open(&g, UMBRIA));
    order(&w, &mut g, UMBRIA, Neutrality(Action::Roads(true))).unwrap();
    for r in 0..20 {
        assert!(open(&g, r));
    }
    g.apply(&w, through(false)).unwrap();
    let trip = g.orders[0].trip.as_ref().unwrap();
    assert!(trip.stops.iter().any(|&a| g.area_owner(&w, a) == UMBRIA));
    assert!(order(&w, &mut g, UMBRIA, Neutrality(Action::Roads(true))).is_err());
}

#[test]
fn a_new_neutral_country_leaves_its_friends() {
    let (w, mut g) = campaign();
    g.diplomacy.pacts = vec![(TOSCANA, UMBRIA), (TOSCANA, LAZIO)];
    let create = coalitions::Action::Create {
        name: "Centro".into(),
        charter: String::new(),
        open: true,
    };
    order(&w, &mut g, TOSCANA, CoalitionOrder(create)).unwrap();
    let id = g.membership(TOSCANA).unwrap().id;
    g.apply(&w, CoalitionOrder(coalitions::Action::Apply(id)))
        .unwrap();
    let accept = coalitions::Action::Review(id, LAZIO, true);
    order(&w, &mut g, TOSCANA, CoalitionOrder(accept)).unwrap();
    assert!(g.partners(TOSCANA, LAZIO));
    let ends = g.neutrality_ends(TOSCANA);
    // The pact with neutral Umbria may stay.
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!(ends[0].contains("Centro") && ends[1].contains("Lazio"));
    order(&w, &mut g, TOSCANA, Neutrality(Action::Declare(true))).unwrap();
    assert!(g.membership(TOSCANA).is_none());
    assert_eq!(g.diplomacy.pacts, [(TOSCANA, UMBRIA)]);
    // A country at war makes peace first.
    order(&w, &mut g, LAZIO, Declare(ABRUZZO)).unwrap();
    let err = g.apply(&w, Neutrality(Action::Declare(true))).unwrap_err();
    assert!(err.contains("Make peace first"), "{err}");
}

#[test]
fn help_for_others_ends_neutrality_for_good() {
    let help: [(Offer, Option<Loss>); 6] = [
        (
            Offer {
                take: vec![Term::Gold(100)],
                ..offer(UMBRIA)
            },
            Some(Loss::Aid),
        ),
        (
            Offer {
                pledges: vec![Pledge::Pact],
                ..offer(UMBRIA)
            },
            Some(Loss::Pact),
        ),
        (
            Offer {
                pledges: vec![Pledge::Alliance],
                ..offer(UMBRIA)
            },
            Some(Loss::Alliance),
        ),
        // Gifts from others and a promise of peace are no help.
        (
            Offer {
                give: vec![Term::Gold(100)],
                ..offer(UMBRIA)
            },
            None,
        ),
        (
            Offer {
                pledges: vec![Pledge::NonAggression],
                ..offer(UMBRIA)
            },
            None,
        ),
        (
            Offer {
                give: vec![Term::Gold(100)],
                take: vec![Term::Influence(5)],
                ..offer(UMBRIA)
            },
            Some(Loss::Aid),
        ),
    ];
    for (deal, loss) in help {
        let (w, mut g) = campaign();
        g.apply(&w, Propose(deal.clone())).unwrap();
        // Sending asks for nothing. The neutral side sees what an answer costs before it accepts.
        assert!(g.neutral(UMBRIA).is_some());
        let id = g.diplomacy.proposals[0].id;
        let mut view = g.view(UMBRIA);
        view.region = UMBRIA;
        assert_eq!(view.breaks_neutrality(&Answer(id, true)), loss, "{deal:?}");
        assert_eq!(view.breaks_neutrality(&Answer(id, false)), None);
        order(&w, &mut g, UMBRIA, Answer(id, true)).unwrap();
        assert_eq!(g.neutral(UMBRIA).is_none(), loss.is_some(), "{deal:?}");
        if loss.is_some() {
            let err = order(&w, &mut g, UMBRIA, Neutrality(Action::Declare(true))).unwrap_err();
            assert!(err.contains("rest of the game"), "{err}");
            g.migrate(&w).unwrap();
            // Now it can be attacked, unless it is an ally.
            assert_eq!(
                g.hostility_check(LAZIO, UMBRIA).is_ok(),
                loss != Some(Loss::Alliance)
            );
        }
    }
}

#[test]
fn coalitions_visits_and_aid_end_neutrality_too() {
    let (w, mut g) = campaign();
    let create = coalitions::Action::Create {
        name: "Centro".into(),
        charter: String::new(),
        open: true,
    };
    g.apply(&w, CoalitionOrder(create)).unwrap();
    let id = g.membership(LAZIO).unwrap().id;
    g.apply(&w, CoalitionOrder(coalitions::Action::Invite(id, UMBRIA)))
        .unwrap();
    let start = g.clone();
    let join = CoalitionOrder(coalitions::Action::Respond(id, true));
    g.region = UMBRIA;
    assert_eq!(g.breaks_neutrality(&join), Some(Loss::Coalition));
    order(&w, &mut g, UMBRIA, join).unwrap();
    assert!(g.partners(LAZIO, UMBRIA) && g.neutral(UMBRIA).is_none());
    g.migrate(&w).unwrap();
    // Money for the government or for the towns of another country is help.
    let aid = Send {
        from: w.id("TR"),
        to: w.id("RI"),
        kind: Aid,
        men: 0,
    };
    for cmd in [ForeignPolicy(MARCHE, Policy::Visit), aid] {
        let mut g = start.clone();
        g.region = UMBRIA;
        assert_eq!(g.breaks_neutrality(&cmd), Some(Loss::Aid));
        order(&w, &mut g, UMBRIA, cmd).unwrap();
        assert!(g.neutral(UMBRIA).is_none());
        assert_eq!(g.neutrality_lost(UMBRIA), Some(g.now));
    }
}

#[test]
fn neutral_countries_trade_with_each_other() {
    let (w, mut g) = campaign();
    order(&w, &mut g, TOSCANA, Neutrality(Action::Declare(true))).unwrap();
    let pact = Offer {
        give: vec![Term::Gold(50)],
        pledges: vec![Pledge::Pact],
        ..offer(TOSCANA)
    };
    order(&w, &mut g, UMBRIA, Propose(pact)).unwrap();
    let id = g.diplomacy.proposals[0].id;
    order(&w, &mut g, TOSCANA, Answer(id, true)).unwrap();
    assert!(g.neutral(UMBRIA).is_some() && g.neutral(TOSCANA).is_some());
    assert!(g.diplomacy.pact(UMBRIA, TOSCANA));
    // One of them gives neutrality up. The other one keeps its own, so the pact ends.
    order(&w, &mut g, TOSCANA, Neutrality(Action::Renounce)).unwrap();
    assert!(g.neutral(UMBRIA).is_some() && g.neutral(TOSCANA).is_none());
    assert!(!g.diplomacy.pact(UMBRIA, TOSCANA));
}

#[test]
fn old_deals_never_end_neutrality_by_surprise() {
    let (w, mut g) = campaign();
    let aid = Offer {
        give: vec![Term::Gold(50)],
        ..offer(LAZIO)
    };
    // Toscana offers gold, then becomes neutral. The deal is gone.
    order(&w, &mut g, TOSCANA, Propose(aid)).unwrap();
    assert_eq!(g.diplomacy.proposals.len(), 1);
    order(&w, &mut g, TOSCANA, Neutrality(Action::Declare(false))).unwrap();
    assert!(g.diplomacy.proposals.is_empty());
    // A tribute to a country that is not neutral has to run out first.
    let mut g = campaign().1;
    let tribute = Offer {
        take: vec![Term::Tribute(10)],
        pledges: vec![Pledge::NonAggression],
        ..offer(TOSCANA)
    };
    g.apply(&w, Propose(tribute)).unwrap();
    let id = g.diplomacy.proposals[0].id;
    order(&w, &mut g, TOSCANA, Answer(id, true)).unwrap();
    assert!(
        g.diplomacy
            .bond(LAZIO, TOSCANA, Accord::NonAggression)
            .is_some()
    );
    let err = order(&w, &mut g, TOSCANA, Neutrality(Action::Declare(false))).unwrap_err();
    assert!(err.contains("tribute to Lazio"), "{err}");
}

#[test]
fn a_player_who_leaves_leaves_no_neutral_country_behind() {
    let (w, mut g) = campaign();
    g.unseat(UMBRIA);
    assert!(g.neutral(UMBRIA).is_none());
    assert!(g.hostility_check(LAZIO, UMBRIA).is_ok());
    g.seat(UMBRIA, "Dora", false).unwrap();
    order(&w, &mut g, UMBRIA, Neutrality(Action::Declare(true))).unwrap();
    // What is lost stays lost, whoever plays.
    order(&w, &mut g, UMBRIA, Neutrality(Action::Renounce)).unwrap();
    g.unseat(UMBRIA);
    g.seat(UMBRIA, "Elio", false).unwrap();
    assert!(order(&w, &mut g, UMBRIA, Neutrality(Action::Declare(true))).is_err());
}
#[test]
fn one_caught_spy_ends_neutrality_and_the_others_take_land_unseen() {
    let (w, mut g) = campaign();
    g = Game {
        peace: Peace {
            until: 10_000,
            ..Default::default()
        },
        ..g
    };
    g.regions[UMBRIA].gold = 50_000;
    g.regions[UMBRIA].power = 5_000;
    let done = &mut g.network.regions[UMBRIA].completed;
    done.extend(
        TREE.iter()
            .filter(|t| t.track == "Secret operations")
            .map(|t| t.id.clone()),
    );
    let i = w.id("SI");
    g.provinces[i].influence[UMBRIA] = REVOLT;
    order(&w, &mut g, UMBRIA, Spy(i, Operation::Revolt)).unwrap();
    let fate = |caught: bool| {
        (1..500)
            .map(|seed| {
                let mut g = g.clone();
                g.settle_cipher(seed);
                g.tick(&w, item("spy_revolt").minutes);
                g
            })
            .find(|next| (next.network.regions[UMBRIA].spies < 2) == caught)
            .unwrap()
    };
    let good = fate(false);
    assert_eq!(good.provinces[i].owner, UMBRIA);
    assert!(good.neutral(UMBRIA).is_some());
    assert!(!good.diplomacy.at_war(UMBRIA, TOSCANA));
    assert!(!good.broke_peace(UMBRIA) && good.peace_left().is_some());

    let mut bad = fate(true);
    assert_eq!(bad.provinces[i].owner, TOSCANA);
    assert!(bad.neutral(UMBRIA).is_none());
    assert_eq!(bad.neutrality_lost(UMBRIA), Some(bad.now));
    // Everybody hears that it is over, and it cannot come back.
    assert!(
        bad.log
            .iter()
            .any(|e| e.visible(LAZIO) && e.message.contains("One of its spies was caught"))
    );
    assert!(order(&w, &mut bad, UMBRIA, Neutrality(Action::Declare(true))).is_err());
    bad.hostility_check(LAZIO, UMBRIA).unwrap();
}
