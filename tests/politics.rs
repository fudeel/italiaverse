use versalis::{
    diplomacy::{FRIEND, Policy},
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::World,
    politics::{CARD_COST, Card, FORM_COST, Form},
    treasury::{INTEREST, LOAN, TRIBUTE_DAYS},
    treaty::{Accord, Casus, Offer, Pledge, TRUCE_DAYS, Term},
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
fn a_form_of_government_and_its_cards_change_the_ledger_and_the_clock_of_reform() {
    let (w, mut g) = campaign();
    let before = g.ledger(LAZIO);
    assert_eq!(before.total(), g.income(LAZIO));
    let power = g.regions[LAZIO].power;
    // Two military cards do not fit a regional council.
    let err = g
        .apply(&w, Reform(Form::Council, vec![Card::Shock, Card::Blitz]))
        .unwrap_err();
    assert!(err.contains("slots"), "{err}");
    let cards = vec![Card::TaxReform, Card::Exchange, Card::Conscription];
    g.apply(&w, Reform(Form::Republic, cards.clone())).unwrap();
    assert_eq!(g.regions[LAZIO].power, power - FORM_COST - 3 * CARD_COST);
    let after = g.ledger(LAZIO);
    assert!(after.taxes > before.taxes, "{after:?} {before:?}");
    // The tax slider previews the same policy bonus at another rate.
    let rome = g.provinces.iter().position(|p| p.owner == LAZIO).unwrap();
    let rate = g.provinces[rome].taxes;
    assert_eq!(g.taxes_at(rome, rate), g.province_taxes(rome));
    assert!(g.taxes_at(rome, rate + 10) > g.province_taxes(rome));
    assert!(after.upkeep < before.upkeep);
    assert_eq!(g.income(LAZIO), after.total());
    // Influence grows by the daily rule plus the cultural exchange card.
    let power = g.regions[LAZIO].power;
    let gold = g.regions[LAZIO].gold + g.income(LAZIO);
    midnight(&w, &mut g);
    assert_eq!(g.regions[LAZIO].power, power + g.rules.influence_daily + 3);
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
fn doctrines_and_army_pay_change_battle_strength_and_march_time() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let army = g.camps[ri].army;
    let base = g.battle(LAZIO, tr, army);
    g.apply(&w, Maintenance(50)).unwrap();
    let cheap = g.battle(LAZIO, tr, army);
    assert_eq!(cheap.attack, base.attack * 75 / 100);
    assert!(g.ledger(LAZIO).upkeep < campaign().1.ledger(LAZIO).upkeep);
    assert!(g.apply(&w, Maintenance(49)).is_err());
    g.apply(&w, Maintenance(100)).unwrap();
    g.apply(&w, Reform(Form::Council, vec![Card::Shock]))
        .unwrap();
    assert_eq!(g.battle(LAZIO, tr, army).attack, base.attack * 110 / 100);
    g.apply(&w, Reform(Form::Council, vec![Card::Blitz]))
        .unwrap();
    assert_eq!(g.march_time(LAZIO, 1000, [100, 0, 0]), 850);
}

#[test]
fn a_surprise_war_costs_reputation_and_a_reconquest_does_not() {
    let (w, mut g) = campaign();
    assert_eq!(g.casus_belli(&w, LAZIO, UMBRIA), Casus::Surprise);
    let predicted = g.reactions(LAZIO, UMBRIA);
    g.apply(&w, Declare(UMBRIA)).unwrap();
    assert!(g.diplomacy.at_war(LAZIO, UMBRIA));
    assert_eq!(g.diplomacy.trust[LAZIO], 35);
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
            men: 500,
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
    assert_eq!(g.diplomacy.trust[LAZIO], 50);
    assert!(g.diplomacy.opinion[ABRUZZO][LAZIO] <= -50);
    // Reputation drifts back one point a day.
    let (w, mut g) = campaign();
    g.apply(&w, Declare(UMBRIA)).unwrap();
    midnight(&w, &mut g);
    assert_eq!(g.diplomacy.trust[LAZIO], 36);
}

#[test]
fn allies_join_the_defender_and_peace_brings_a_truce() {
    let (w, mut g) = campaign();
    g.apply(&w, Switch(UMBRIA)).unwrap();
    let mut alliance = offer(TOSCANA);
    alliance.pledges = vec![Pledge::Alliance];
    assert!(g.diplomacy.opinion[TOSCANA][UMBRIA] >= FRIEND);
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
                men: 100,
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
    let anna = g.view(&w, TOSCANA);
    assert_eq!(anna.region, TOSCANA);
    assert_eq!(anna.diplomacy.proposals.len(), 1);
    assert!(anna.log[0].notifies(TOSCANA));
    let umbria = g.view(&w, UMBRIA);
    assert!(umbria.diplomacy.proposals.is_empty());
    assert!(umbria.log.iter().all(|e| !e.message.contains("proposes")));
    // Only the receiver answers.
    assert!(g.apply(&w, Answer(id, true)).is_err());
    g.apply(&w, Switch(TOSCANA)).unwrap();
    g.apply(&w, Answer(id, true)).unwrap();
    assert!(g.diplomacy.open_borders(LAZIO, TOSCANA));
    assert!(
        g.diplomacy
            .bond(LAZIO, TOSCANA, Accord::NonAggression)
            .is_some()
    );
    assert!(g.view(&w, LAZIO).log[0].notifies(LAZIO));
    g.apply(&w, Switch(LAZIO)).unwrap();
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
    p.apply(&w, Switch(TOSCANA)).unwrap();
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
fn provinces_change_hands_in_a_peace_and_besiegers_go_home() {
    let (w, mut g) = campaign();
    g.works = Default::default();
    let (ri, tr, pg) = (w.id("RI"), w.id("TR"), w.id("PG"));
    g.seat(UMBRIA, "Uma", false).unwrap();
    let rieti = g.provinces[ri].troops;
    g.apply(
        &w,
        Send {
            from: ri,
            to: tr,
            kind: Attack,
            men: 3000,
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
    g.apply(&w, Switch(UMBRIA)).unwrap();
    g.apply(&w, Answer(id, true)).unwrap();
    assert_eq!(g.provinces[tr].owner, LAZIO);
    assert!(g.sieges.is_empty());
    assert_eq!(g.provinces[ri].troops, rieti);
    assert_eq!(g.provinces[tr].troops, 0);
    assert!(g.provinces[pg].troops >= perugia + garrison);
    assert!(g.diplomacy.truce(LAZIO, UMBRIA).is_some());
    assert_eq!(g.ledger(LAZIO).tribute_in, 20);
    assert_eq!(g.ledger(UMBRIA).tribute_out, 20);
    // Tribute is paid for ten midnights.
    for _ in 0..TRIBUTE_DAYS {
        assert_eq!(g.treasury.tributes.len(), 1);
        midnight(&w, &mut g);
    }
    assert!(g.treasury.tributes.is_empty());
}

#[test]
fn loans_cover_deficits_until_bankruptcy_writes_them_off() {
    let (w, mut g) = campaign();
    let gold = g.regions[LAZIO].gold;
    g.apply(&w, Borrow).unwrap();
    assert_eq!(g.regions[LAZIO].gold, gold + LOAN);
    assert_eq!(g.ledger(LAZIO).interest, INTEREST);
    g.apply(&w, Reform(Form::Council, vec![Card::CentralBank]))
        .unwrap();
    assert_eq!(g.ledger(LAZIO).interest, INTEREST / 2);
    g.apply(&w, Repay).unwrap();
    assert!(g.apply(&w, Repay).is_err());

    // A deficit takes an emergency loan.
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
    assert_eq!(g.treasury.loans[LAZIO], 1);
    assert_eq!(g.regions[LAZIO].gold, LOAN + net);

    // Without credit the region goes bankrupt.
    let limit = g.loan_limit(LAZIO);
    g.treasury.loans[LAZIO] = limit;
    g.regions[LAZIO].gold = 0;
    let rome = w.id("RM");
    let happy = g.provinces[rome].happiness;
    midnight(&w, &mut g);
    assert_eq!(g.treasury.loans[LAZIO], 0);
    assert_eq!(g.regions[LAZIO].gold, 0);
    assert!(g.treasury.tributes.is_empty());
    assert!(g.diplomacy.trust[LAZIO] <= 31);
    assert!(g.provinces[rome].happiness < happy);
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
            men: 500,
        },
    )
    .unwrap();
    g.apply(&w, Borrow).unwrap();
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
    for key in [
        "wars",
        "truces",
        "bonds",
        "proposals",
        "next_proposal",
        "trust",
    ] {
        d.remove(key);
    }
    let mut legacy: Game = serde_json::from_value(save).unwrap();
    legacy.migrate(&w).unwrap();
    assert_eq!(legacy.version, SAVE_VERSION);
    assert!(legacy.diplomacy.at_war(LAZIO, UMBRIA));
    assert_eq!(legacy.treasury.maintenance, [100; 20]);
    assert_eq!(legacy.diplomacy.trust[TOSCANA], 50);

    let mut corrupt = g.clone();
    corrupt.governments[LAZIO].cards = vec![Card::Shock, Card::Blitz, Card::Fortress];
    assert!(corrupt.migrate(&w).is_err());
}
