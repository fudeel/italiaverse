use versalis::{
    catalog::item,
    diplomacy::{FRIEND, Policy},
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    politics::{Card, Form},
    treasury::TRIBUTE_DAYS,
    treaty::{Accord, Casus, MAX_NOTE, Offer, Pledge, TRUCE_DAYS, Term},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const ABRUZZO: usize = 12;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
fn midnight(w: &World, g: &mut Game) {
    g.tick(w, 1440 - g.now % 1440);
}
fn offer(to: usize) -> Offer {
    Offer {
        to,
        ..Default::default()
    }
}

#[test]
fn a_form_of_government_and_its_cards_change_the_budget_and_the_clock_of_reform() {
    let (w, mut g) = campaign();
    let before = g.budget(LAZIO);
    assert_eq!(before.total(), g.income(LAZIO));
    let power = g.regions[LAZIO].power;
    // Two military cards do not fit a regional council.
    let err = g
        .apply(&w, Reform(Form::Council, vec![Card::Shock, Card::Blitz]))
        .unwrap_err();
    assert!(err.contains("slots"), "{err}");
    let cards = vec![Card::TaxReform, Card::Exchange, Card::Conscription];
    g.apply(&w, Reform(Form::Republic, cards.clone())).unwrap();
    assert_eq!(
        g.regions[LAZIO].power,
        power - item("reform").power - 3 * item("policy_card").power
    );
    let after = g.budget(LAZIO);
    assert!(after.taxes > before.taxes, "{after:?} {before:?}");
    // The tax slider previews the same policy bonus at another rate.
    let rome = g.provinces.iter().position(|p| p.owner == LAZIO).unwrap();
    let rate = g.provinces[rome].taxes;
    assert_eq!(g.taxes_at(rome, rate), g.province_taxes(rome));
    assert!(g.taxes_at(rome, rate + 10) > g.province_taxes(rome));
    assert!(after.upkeep < before.upkeep);
    assert_eq!(g.income(LAZIO), after.total());
    // Influence grows by what the government screen says, with the cultural exchange card.
    let power = g.regions[LAZIO].power + g.influence_income(LAZIO);
    assert_eq!(g.influence(LAZIO).policies, 300);
    let gold = g.regions[LAZIO].gold + g.income(LAZIO);
    midnight(&w, &mut g);
    assert_eq!(g.regions[LAZIO].power, power);
    assert_eq!(g.regions[LAZIO].gold, gold);
    // A new form waits three days. Cards change at any time.
    assert!(g.apply(&w, Reform(Form::Junta, vec![])).is_err());
    g.apply(&w, Reform(Form::Republic, vec![Card::TaxReform]))
        .unwrap();
    // A technocracy needs eight provinces.
    g.tick(&w, 3 * 1440);
    let err = g.apply(&w, Reform(Form::Technocracy, vec![])).unwrap_err();
    assert!(err.contains("8 provinces"), "{err}");
}

#[test]
fn doctrines_change_battle_strength_and_march_time() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let army = g.camps[ri].army;
    let base = g.battle(LAZIO, tr, army);
    g.apply(&w, Reform(Form::Council, vec![Card::Shock]))
        .unwrap();
    assert_eq!(g.battle(LAZIO, tr, army).attack, base.attack * 110 / 100);
    g.apply(&w, Reform(Form::Council, vec![Card::Blitz]))
        .unwrap();
    assert_eq!(g.march_time(LAZIO, 1000, [100, 0, 0, 0, 0]), 850);
}

#[test]
fn a_surprise_war_and_reconquest_have_bilateral_consequences() {
    let (w, mut g) = campaign();
    assert_eq!(g.casus_belli(&w, LAZIO, UMBRIA), Casus::Surprise);
    let predicted = g.reactions(LAZIO, UMBRIA);
    g.apply(&w, Declare(UMBRIA)).unwrap();
    assert!(g.diplomacy.at_war(LAZIO, UMBRIA));
    for (who, v) in predicted {
        assert_eq!(g.diplomacy.opinion[who][LAZIO], v)
    }
    assert!(g.apply(&w, Declare(UMBRIA)).is_err());
    // Marching at war provokes nobody again.
    let before = g.diplomacy.opinion;
    g.apply(
        &w,
        Send {
            from: w.id("RI"),
            to: w.id("TR"),
            kind: Attack,
            men: 1,
        },
    )
    .unwrap();
    assert_eq!(g.diplomacy.opinion, before);
    // Troops cross enemy land at war.
    assert!(
        g.open_areas(
            &w,
            versalis::passage::Travel::Troops {
                region: LAZIO,
                target: None
            }
        )[w.depot(w.id("PG"))]
    );

    let (w, mut g) = campaign();
    g.change_owner(w.id("RI"), ABRUZZO);
    assert_eq!(g.casus_belli(&w, LAZIO, ABRUZZO), Casus::Reconquest);
    g.apply(&w, Declare(ABRUZZO)).unwrap();
    assert!(g.diplomacy.opinion[ABRUZZO][LAZIO] <= -50);
}

#[test]
fn allies_join_the_defender_and_peace_brings_a_truce() {
    let (w, mut g) = campaign();
    g.apply(&w, Switch(UMBRIA)).unwrap();
    let mut alliance = offer(TOSCANA);
    alliance.pledges = vec![Pledge::Alliance];
    g.diplomacy.opinion[TOSCANA][UMBRIA] = FRIEND + 12;
    g.diplomacy.opinion[UMBRIA][TOSCANA] = FRIEND + 12;
    let score = g.acceptance(&w, UMBRIA, &alliance);
    assert!(score < 0, "{score}");
    g.apply(&w, Propose(alliance.clone())).unwrap();
    assert!(!g.diplomacy.allied(UMBRIA, TOSCANA));
    assert!(g.log[0].message.contains("declined"));
    alliance.give = vec![Term::Gold(400)];
    assert!(g.acceptance(&w, UMBRIA, &alliance) >= 0);
    let gold = g.regions[UMBRIA].gold;
    g.apply(&w, Propose(alliance)).unwrap();
    assert!(g.diplomacy.allied(UMBRIA, TOSCANA));
    assert_eq!(g.regions[UMBRIA].gold, gold - 400);
    // Allies open their land to each other.
    assert!(g.diplomacy.open_borders(TOSCANA, UMBRIA));

    g.apply(&w, Switch(LAZIO)).unwrap();
    assert_eq!(g.war_allies(LAZIO, UMBRIA), vec![TOSCANA]);
    g.apply(&w, Declare(UMBRIA)).unwrap();
    assert!(g.diplomacy.at_war(LAZIO, TOSCANA));
    assert_eq!(
        g.diplomacy.war(LAZIO, TOSCANA).unwrap().cause,
        Casus::Defense
    );

    // An AI government weighs the war score and the gold offered for peace.
    let mut peace = offer(UMBRIA);
    peace.pledges = vec![Pledge::Peace];
    assert!(g.acceptance(&w, LAZIO, &peace) < 0);
    let mut gift = offer(UMBRIA);
    gift.give = vec![Term::Gold(10)];
    let err = g.apply(&w, Propose(gift)).unwrap_err();
    assert!(err.contains("peace"), "{err}");
    peace.give = vec![Term::Gold(2000)];
    assert!(g.acceptance(&w, LAZIO, &peace) >= 0);
    g.apply(&w, Propose(peace)).unwrap();
    assert!(!g.diplomacy.at_war(LAZIO, UMBRIA));
    assert!(g.diplomacy.at_war(LAZIO, TOSCANA));
    let err = g.apply(&w, Declare(UMBRIA)).unwrap_err();
    assert!(err.contains("Truce"), "{err}");
    let blocked = g
        .apply(
            &w,
            Send {
                from: w.id("RI"),
                to: w.id("TR"),
                kind: Attack,
                men: 1,
            },
        )
        .unwrap_err();
    assert!(blocked.contains("Truce"), "{blocked}");
    g.tick(&w, (TRUCE_DAYS + 1) * 1440);
    assert!(g.declare_check(UMBRIA).is_ok());
}

#[test]
fn players_answer_deals_themselves_and_see_only_their_own_proposals() {
    let (w, mut g) = campaign();
    g.seat(LAZIO, "Host", true).unwrap();
    g.seat(TOSCANA, "Anna", false).unwrap();
    assert!(g.seat(TOSCANA, "Bob", false).is_err());
    assert!(g.seat(UMBRIA, "<script>", false).is_err());
    let mut borders = offer(TOSCANA);
    borders.pledges = vec![Pledge::Access, Pledge::NonAggression];
    g.apply(&w, Propose(borders.clone())).unwrap();
    assert!(g.diplomacy.bonds.is_empty());
    assert_eq!(g.diplomacy.proposals.len(), 1);
    assert!(g.apply(&w, Propose(borders)).is_err());
    let id = g.diplomacy.proposals[0].id;
    // The counterpart sees and is notified. A third government sees nothing.
    let anna = g.view(TOSCANA);
    assert_eq!(anna.region, TOSCANA);
    assert_eq!(anna.diplomacy.proposals.len(), 1);
    assert!(anna.log[0].notifies(TOSCANA));
    let umbria = g.view(UMBRIA);
    assert!(umbria.diplomacy.proposals.is_empty());
    assert!(umbria.log.iter().all(|e| !e.message.contains("proposes")));
    // Only the receiver answers.
    assert!(g.apply(&w, Answer(id, true)).is_err());
    // The host runs the command from Anna's existing seat.
    g.region = TOSCANA;
    g.apply(&w, Answer(id, true)).unwrap();
    assert!(g.diplomacy.open_borders(LAZIO, TOSCANA));
    assert!(
        g.diplomacy
            .bond(LAZIO, TOSCANA, Accord::NonAggression)
            .is_some()
    );
    assert!(g.view(LAZIO).log[0].notifies(LAZIO));
    g.region = LAZIO;
    let err = g.apply(&w, Declare(TOSCANA)).unwrap_err();
    assert!(err.contains("Non-aggression"), "{err}");
    // A player signs trade pacts by proposal only.
    assert!(g.apply(&w, ForeignPolicy(TOSCANA, Policy::Pact)).is_err());

    // Passage through a player's land waits for an answer, and a refusal starts the cooldown.
    let mut p = g.clone();
    p.diplomacy.bonds.clear();
    let areas = w.places[w.id("FI")].areas[..2].to_vec();
    p.apply(&w, Passage(TOSCANA, areas)).unwrap();
    let id = p.diplomacy.proposals[0].id;
    assert!(p.diplomacy.passage.is_empty());
    p.region = TOSCANA;
    p.apply(&w, Answer(id, false)).unwrap();
    assert!(p.diplomacy.requests[LAZIO][TOSCANA] > p.now);

    // Unanswered proposals lapse after a day.
    let mut gift = offer(TOSCANA);
    gift.give = vec![Term::Gold(10)];
    g.apply(&w, Propose(gift)).unwrap();
    g.tick(&w, 1440);
    assert!(g.diplomacy.proposals.is_empty());
    assert!(g.log.iter().any(|e| e.message.contains("expired")));
}

#[test]
fn a_deal_for_a_player_costs_gold_whatever_the_answer() {
    let (w, mut g) = campaign();
    g.seat(LAZIO, "Host", true).unwrap();
    g.seat(TOSCANA, "Anna", false).unwrap();
    let cost = item("deal").gold;
    assert!(cost > 0);
    let gold = |g: &Game, r: usize| g.regions[r].gold;
    let (host, anna) = (gold(&g, LAZIO), gold(&g, TOSCANA));
    let mut gift = offer(TOSCANA);
    gift.give = vec![Term::Gold(10)];
    g.apply(&w, Propose(gift.clone())).unwrap();
    assert_eq!((gold(&g, LAZIO), gold(&g, TOSCANA)), (host - cost, anna));
    // A second deal waits for the answer and costs nothing.
    let before = g.clone();
    assert!(g.apply(&w, Propose(gift.clone())).is_err());
    assert_eq!(g, before);
    // The price does not come back after a refusal, and answering is free.
    let id = g.diplomacy.proposals[0].id;
    g.region = TOSCANA;
    g.apply(&w, Answer(id, false)).unwrap();
    assert_eq!((gold(&g, LAZIO), gold(&g, TOSCANA)), (host - cost, anna));
    // Nor when the sender withdraws it.
    g.region = LAZIO;
    g.apply(&w, Propose(gift.clone())).unwrap();
    let id = g.diplomacy.proposals[0].id;
    g.apply(&w, Retract(id)).unwrap();
    assert_eq!(gold(&g, LAZIO), host - 2 * cost);
    // The gold on offer has to be there besides the price.
    g.regions[LAZIO].gold = cost + 9;
    let before = g.clone();
    let err = g.apply(&w, Propose(gift.clone())).unwrap_err();
    assert!(err.contains(&format!("costs {cost} gold")), "{err}");
    assert_eq!(g, before);
    g.regions[LAZIO].gold = cost + 10;
    g.apply(&w, Propose(gift)).unwrap();
    let id = g.diplomacy.proposals[0].id;
    g.region = TOSCANA;
    g.apply(&w, Answer(id, true)).unwrap();
    assert_eq!((gold(&g, LAZIO), gold(&g, TOSCANA)), (0, anna + 10));
    // A request for passage has its own price in influence.
    g.region = LAZIO;
    let areas = w.places[w.id("FI")].areas[..2].to_vec();
    g.apply(&w, Passage(TOSCANA, areas)).unwrap();
    assert_eq!(g.diplomacy.proposals.len(), 1);
    // Computer governments answer for free.
    let mut gift = offer(UMBRIA);
    gift.give = vec![Term::Gold(10)];
    g.regions[LAZIO].gold = 10;
    g.apply(&w, Propose(gift)).unwrap();
    assert_eq!(gold(&g, LAZIO), 0);
}

#[test]
fn a_deal_carries_a_few_words_that_only_the_two_players_read() {
    let (w, mut g) = campaign();
    g.seat(LAZIO, "Host", true).unwrap();
    g.seat(TOSCANA, "Anna", false).unwrap();
    let mut gift = offer(TOSCANA);
    gift.give = vec![Term::Gold(10)];
    let before = g.clone();
    for note in ["è".repeat(MAX_NOTE + 1), "a\u{7}b".into()] {
        let mut o = gift.clone();
        o.note = note;
        assert!(g.apply(&w, Propose(o)).is_err());
        assert_eq!(g, before);
    }
    // The words are optional. An empty note leaves no trace in the save.
    gift.note = " \n ".into();
    g.apply(&w, Propose(gift.clone())).unwrap();
    let save = serde_json::to_value(&g).unwrap();
    assert!(save["diplomacy"]["proposals"][0]["offer"]["note"].is_null());
    let id = g.diplomacy.proposals[0].id;
    g.apply(&w, Retract(id)).unwrap();

    let secret = "Insieme contro il <b>Piemonte</b>";
    gift.note = "  Insieme\n contro il <b>Piemonte</b> ".into();
    g.apply(&w, Propose(gift.clone())).unwrap();
    assert_eq!(g.diplomacy.proposals[0].offer.note, secret);
    for r in 0..20 {
        let sent = serde_json::to_string(&g.look(&w, r)).unwrap();
        assert_eq!(sent.contains(secret), [LAZIO, TOSCANA].contains(&r), "{r}");
    }
    assert!(g.log.iter().all(|e| !e.message.contains(secret)));
    // They are saved with the game, and too many of them are not a valid save.
    let text = serde_json::to_string(&g).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.migrate(&w).unwrap();
    assert_eq!(back, g);
    back.diplomacy.proposals[0].offer.note = "è".repeat(MAX_NOTE + 1);
    assert!(back.migrate(&w).is_err());
    // Whoever takes the region next does not read them.
    g.unseat(TOSCANA);
    assert!(g.diplomacy.proposals[0].offer.note.is_empty());

    // A computer government gets the terms alone.
    let mut gift = offer(UMBRIA);
    gift.give = vec![Term::Gold(10)];
    gift.note = "x".repeat(MAX_NOTE + 1);
    g.apply(&w, Propose(gift)).unwrap();
}

#[test]
fn provinces_change_hands_in_a_peace_and_besiegers_go_home() {
    let (w, mut g) = campaign();
    let (ri, tr, pg) = (w.id("RI"), w.id("TR"), w.id("PG"));
    g.seat(UMBRIA, "Uma", false).unwrap();
    let rieti = g.provinces[ri].troops;
    g.apply(
        &w,
        Send {
            from: ri,
            to: tr,
            kind: Attack,
            men: 3,
        },
    )
    .unwrap();
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    assert_eq!(g.sieges.len(), 1);
    let garrison = g.provinces[tr].troops;
    let perugia = g.provinces[pg].troops;
    let mut peace = offer(UMBRIA);
    peace.pledges = vec![Pledge::Peace];
    peace.take = vec![Term::Province(tr), Term::Tribute(20)];
    g.apply(&w, Propose(peace)).unwrap();
    let id = g.diplomacy.proposals[0].id;
    g.region = UMBRIA;
    g.apply(&w, Answer(id, true)).unwrap();
    assert_eq!(g.provinces[tr].owner, LAZIO);
    assert!(g.sieges.is_empty());
    assert_eq!(g.provinces[ri].troops, rieti);
    assert_eq!(g.provinces[tr].troops, 0);
    assert!(g.provinces[pg].troops >= perugia + garrison);
    assert!(g.diplomacy.truce(LAZIO, UMBRIA).is_some());
    assert_eq!(g.budget(LAZIO).tribute_in, 20);
    assert_eq!(g.budget(UMBRIA).tribute_out, 20);
    // Tribute is paid for ten midnights.
    for _ in 0..TRIBUTE_DAYS {
        assert_eq!(g.treasury.tributes.len(), 1);
        midnight(&w, &mut g);
    }
    assert!(g.treasury.tributes.is_empty());
}

#[test]
fn deficits_stop_at_zero_and_removed_controls_are_rejected() {
    let (w, mut g) = campaign();
    for cmd in [r#""Borrow""#, r#""Repay""#, r#"{"Maintenance":50}"#] {
        assert!(serde_json::from_str::<versalis::game::Command>(cmd).is_err());
    }
    let before = g.income(LAZIO);
    g.apply(&w, Reform(Form::Council, vec![Card::CentralBank]))
        .unwrap();
    assert!(g.income(LAZIO) > before);
    g.regions[LAZIO].gold = 0;
    g.treasury.tributes.push(versalis::treasury::Tribute {
        from: LAZIO,
        to: UMBRIA,
        gold: 400,
        until: g.now + 100 * 1440,
    });
    let net = g.income(LAZIO);
    assert!(net < 0);
    midnight(&w, &mut g);
    assert_eq!(g.regions[LAZIO].gold, 0);
}

#[test]
fn legacy_attacks_join_a_war_and_new_state_survives_reload() {
    let (w, mut g) = campaign();
    g.apply(
        &w,
        Send {
            from: w.id("RI"),
            to: w.id("TR"),
            kind: Attack,
            men: 1,
        },
    )
    .unwrap();
    g.apply(&w, Reform(Form::Federation, vec![Card::Envoys]))
        .unwrap();
    g.seat(TOSCANA, "Anna", false).unwrap();
    let text = serde_json::to_string(&g).unwrap();
    let mut loaded: Game = serde_json::from_str(&text).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded, g);

    let mut save = serde_json::to_value(&g).unwrap();
    save["version"] = 7.into();
    for key in ["governments", "treasury", "players"] {
        save.as_object_mut().unwrap().remove(key);
    }
    let d = save["diplomacy"].as_object_mut().unwrap();
    for key in ["wars", "truces", "bonds", "proposals", "next_proposal"] {
        d.remove(key);
    }
    let mut legacy: Game = serde_json::from_value(save).unwrap();
    legacy.migrate(&w).unwrap();
    assert_eq!(legacy.version, SAVE_VERSION);
    assert!(legacy.diplomacy.at_war(LAZIO, UMBRIA));
    assert!(legacy.treasury.tributes.is_empty());

    let mut corrupt = g.clone();
    corrupt.governments[LAZIO].cards = vec![Card::Shock, Card::Blitz, Card::Fortress];
    assert!(corrupt.migrate(&w).is_err());
}
