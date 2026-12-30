use versalis::{
    diplomacy::Policy::{Pact, Stance, Visit},
    economy::Deal,
    field::Project::{Market, Relief, Water},
    game::{Command::*, Game, Mission, SAVE_VERSION},
    geo::World,
    logistics::{Action, Audience, Payment},
    politics::{Card, Form},
    treaty::{Offer, Pledge, Term},
    victory::{
        PROGRAM,
        Path::{self, *},
        TRACKS, Win,
    },
};

const DAY: i64 = 1440;
const LAZIO: usize = 11;

fn campaign(r: usize) -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, r);
    (w, g)
}
fn nights(w: &World, g: &mut Game, n: i64) {
    g.tick(w, n * DAY - g.now % DAY);
}
fn streak(g: &Game, r: usize, path: Path) -> u8 {
    g.victory.progress[r].streaks[TRACKS.iter().position(|&(p, _)| p == path).unwrap()]
}
fn reload(w: &World, g: &Game) -> Game {
    let mut loaded: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    loaded.migrate(w).unwrap();
    assert_eq!(&loaded, g);
    loaded
}
fn peaceful_win(w: &World, g: &Game, path: Path, r: usize) {
    assert!(g.diplomacy.wars.is_empty());
    assert!(
        g.provinces
            .iter()
            .zip(&w.places)
            .all(|(p, place)| p.owner == place.region)
    );
    assert_eq!(
        g.victory.result.as_ref().unwrap().wins,
        [Win {
            path,
            regions: 1 << r
        }]
    );
    assert!(g.victory.finished());
    assert_eq!(g.speed, 0);
    reload(w, g);
}

#[test]
fn diplomacy_from_starting_borders_stops_fast_forward_and_persists_for_every_seat() {
    let (w, mut g) = campaign(LAZIO);
    g.seat(LAZIO, "Host", true).unwrap();
    g.seat(2, "Guest", false).unwrap();
    for b in [7, 18, 1, 6, 17, 8, 9, 19] {
        g.apply(&w, ForeignPolicy(b, Stance(60))).unwrap();
        for _ in 0..2 {
            g.apply(&w, ForeignPolicy(b, Visit)).unwrap();
            g.tick(&w, DAY);
        }
    }
    nights(&w, &mut g, 4);
    for b in [8, 9, 19, 7] {
        g.apply(&w, ForeignPolicy(b, Pact)).unwrap();
    }
    let start = g.now;
    g.apply(&w, Speed(10000)).unwrap();
    g.tick(&w, DAY * 4);
    assert_eq!(streak(&g, LAZIO, Diplomacy), 4);
    let mut copy = reload(&w, &g);
    g.apply(&w, Advance(DAY * 50)).unwrap();
    for _ in 0..DAY + 2 {
        copy.tick(&w, 1);
    }
    assert_eq!(g, copy);
    assert_eq!(g.now, start + 5 * DAY);
    peaceful_win(&w, &g, Diplomacy, LAZIO);
    assert_eq!(g.view(2).victory.result, g.victory.result);
    assert!(g.view(2).log[0].message.contains("Diplomacy"));
    assert!(!g.view(2).victory.result.unwrap().won(2));
    let finished = g.clone();
    for cmd in [Speed(1), Advance(DAY), FundScience] {
        assert!(g.apply(&w, cmd).is_err());
    }
    g.tick(&w, DAY);
    assert_eq!(g, finished);
    g.apply(&w, FreePlay).unwrap();
    g.apply(&w, Advance(365 * DAY)).unwrap();
    assert_eq!(g.now, finished.now + 365 * DAY);
    assert_eq!(g.victory.result, finished.victory.result);
    reload(&w, &g);
    g.apply(&w, Reset(1)).unwrap();
    assert_eq!(g, Game::new(&w, 1));
}

#[test]
fn cultural_exchange_and_devoted_neighbors_without_annexations() {
    let (w, mut g) = campaign(LAZIO);
    g.apply(&w, Reform(Form::Council, vec![Card::Exchange]))
        .unwrap();
    for day in 0..6 {
        let start = day % 2 * 3;
        for &b in &[8, 9, 19, 7, 18, 1][start..start + 3] {
            g.apply(&w, ForeignPolicy(b, Visit)).unwrap();
        }
        g.tick(&w, DAY);
    }
    for day in 0..3 {
        for i in 0..g.provinces.len() {
            if g.owns(i) {
                if day == 0 {
                    g.apply(&w, Tax(i, 12)).unwrap();
                }
                if g.provinces[i].happiness < 86 {
                    g.apply(&w, Civic(i, Relief)).unwrap();
                }
            }
        }
        g.tick(&w, DAY);
    }
    g.tick(&w, 8 * DAY);
    peaceful_win(&w, &g, Culture, LAZIO);
}

#[test]
fn a_single_province_can_win_by_services_and_jobs_but_unemployment_resets_the_streak() {
    let (w, mut g) = campaign(1);
    let i = w.id("AO");
    assert_eq!(g.provinces.iter().filter(|p| p.owner == 1).count(), 1);
    g.apply(&w, Civic(i, Market)).unwrap();
    g.apply(&w, Civic(i, Water)).unwrap();
    g.apply(&w, Tax(i, 12)).unwrap();
    g.apply(&w, Civic(i, Relief)).unwrap();
    g.apply(
        &w,
        Workers {
            from: i,
            to: i,
            source: 5,
            role: 4,
            amount: 1,
        },
    )
    .unwrap();
    while g.provinces[i].happiness < 93 || g.provinces[i].jobs < 95 {
        g.apply(&w, Invest(i)).unwrap();
    }
    nights(&w, &mut g, 4);
    assert_eq!(streak(&g, 1, Prosperity), 4);
    g.provinces[i].jobs = 20;
    g.tick(&w, DAY);
    assert_eq!(streak(&g, 1, Prosperity), 0);
    g.provinces[i].jobs = 99;
    let start = g.now;
    g.tick(&w, 10 * DAY);
    assert_eq!(g.now, start + 5 * DAY);
    peaceful_win(&w, &g, Prosperity, 1);
}

/// The player of Lazio and another one trade on the market.
fn sale(w: &World, g: &mut Game, other: usize, good: usize, import: bool) {
    let (seller, buyer) = if import {
        (other, LAZIO)
    } else {
        (LAZIO, other)
    };
    g.region = seller;
    let offer = Action::Post {
        province: g.capital(seller),
        wanted: false,
        good,
        qty: 250,
        price: Payment {
            good: None,
            amount: 100,
        },
        audience: Audience::Market,
    };
    g.apply(w, Trade(offer)).unwrap();
    let listing = g.network.commerce.listings[0].id;
    g.region = buyer;
    let province = g.capital(buyer);
    g.apply(w, Trade(Action::Take { listing, province }))
        .unwrap();
    g.region = LAZIO;
}

#[test]
fn commerce_counts_actual_foreign_deliveries_both_ways_even_on_the_same_day() {
    let (w, mut g) = campaign(LAZIO);
    g.tick(&w, 5 * 60);
    for other in [LAZIO, 8, 9, 10, 12] {
        g.seat(other, "Player", other == LAZIO).unwrap()
    }
    for other in [8, 9, 10, 12] {
        sale(&w, &mut g, other, 0, true);
        sale(&w, &mut g, other, 1, false);
    }
    assert_eq!(g.victory.progress[LAZIO].goods, 0);
    let loads = g.network.commerce.loads.iter();
    let end = loads.map(|l| l.end).max().unwrap();
    g.tick(&w, end - g.now);
    let p = g.victory.progress[LAZIO];
    assert_eq!((p.goods, p.partners.count_ones()), (2000, 4));
    assert_eq!(g.victory.progress[9].goods, 500);
    let mut g = reload(&w, &g);
    g.region = 9;
    nights(&w, &mut g, 5);
    peaceful_win(&w, &g, Commerce, LAZIO);
}

#[test]
fn domestic_goods_never_count_and_elimination_clears_progress() {
    let (w, mut g) = campaign(LAZIO);
    let d = Deal {
        region: LAZIO,
        home: w.id("RM"),
        other: w.id("RI"),
        partner: LAZIO,
        good: 0,
        amount: 250,
        import: true,
    };
    let price = g.quote(&w, d).unwrap().net(d);
    g.apply(&w, Exchange(d, price, false)).unwrap();
    g.tick(&w, 5 * DAY);
    assert!(g.trade.shipments.is_empty());
    assert!(g.victory.progress.iter().all(|p| p.goods == 0));
    g.victory.progress[1].goods = 2000;
    g.change_owner(w.id("AO"), 0);
    assert_eq!(g.victory.progress[1], Default::default());
}

#[test]
fn science_uses_real_construction_funding_and_three_separate_stages() {
    let (w, mut g) = campaign(LAZIO);
    let i = w.id("RM");
    g.apply(&w, Civic(i, Market)).unwrap();
    g.apply(&w, Civic(i, Water)).unwrap();
    assert!(g.apply(&w, FundScience).is_err());
    g.tick(&w, 720);
    for (stage, project) in PROGRAM.iter().enumerate() {
        let start = g.regions[LAZIO].clone();
        g.apply(&w, FundScience).unwrap();
        assert_eq!(g.regions[LAZIO].gold, start.gold - project.gold);
        assert_eq!(g.regions[LAZIO].power, start.power - project.influence);
        let before = g.clone();
        assert!(g.apply(&w, FundScience).is_err());
        assert_eq!(before, g);
        nights(&w, &mut g, 1);
        assert_eq!(g.victory.progress[LAZIO].research.work, 1);
        g = reload(&w, &g);
        g.tick(&w, (project.nights as i64 - 1) * DAY);
        assert_eq!(g.victory.progress[LAZIO].research.completed, stage + 1);
    }
    assert_eq!(g.now, 9 * DAY);
    peaceful_win(&w, &g, Science, LAZIO);
}

#[test]
fn war_blocks_peaceful_paths_and_pauses_funded_research_without_double_charging() {
    let (w, mut g) = campaign(LAZIO);
    let i = w.id("RM");
    g.apply(&w, Civic(i, Market)).unwrap();
    g.apply(&w, Civic(i, Water)).unwrap();
    g.tick(&w, 720);
    g.apply(&w, FundScience).unwrap();
    nights(&w, &mut g, 1);
    let work = g.victory.progress[LAZIO].research;
    g.apply(&w, Declare(9)).unwrap();
    g.tick(&w, 5 * DAY);
    assert_eq!(work, g.victory.progress[LAZIO].research);
    let board = g.victory_board(&w);
    for path in [Diplomacy, Commerce, Culture, Prosperity, Science, Coalition] {
        assert!(!g.goals(&board, LAZIO, path).last().unwrap().met());
    }
    g.apply(
        &w,
        Propose(Offer {
            to: 9,
            pledges: vec![Pledge::Peace],
            give: vec![Term::Gold(1600)],
            ..Default::default()
        }),
    )
    .unwrap();
    g.tick(&w, DAY);
    assert_eq!(g.victory.progress[LAZIO].research.completed, 1);
}

#[test]
fn player_coalition_wins_together_and_restarts_on_membership_change() {
    use versalis::coalitions::Action as Group;
    let (w, mut g) = campaign(LAZIO);
    let allies = [0, 1, 3];
    for r in [LAZIO, 0, 1, 3] {
        g.seat(r, &format!("Member{r}"), r == LAZIO).unwrap();
    }
    g.apply(&w, VictoryFocus(Some(Coalition))).unwrap();
    for i in 0..g.provinces.len() {
        if ![2, 3].contains(&g.provinces[i].owner) {
            g.change_owner(i, [LAZIO, 0, 1][i % 3]);
        }
    }
    g.apply(
        &w,
        CoalitionOrder(Group::Create {
            name: "Central".into(),
            charter: "Peace".into(),
            open: false,
        }),
    )
    .unwrap();
    let id = g.membership(LAZIO).unwrap().id;
    for b in allies {
        if b == 3 {
            nights(&w, &mut g, 4);
            assert_eq!(streak(&g, LAZIO, Coalition), 4);
        }
        g.apply(&w, CoalitionOrder(Group::Invite(id, b))).unwrap();
        g.region = b;
        g.apply(&w, CoalitionOrder(Group::Respond(id, true)))
            .unwrap();
        g.region = LAZIO;
    }
    let mask = g.coalition(LAZIO);
    nights(&w, &mut g, 1);
    assert_eq!(streak(&g, LAZIO, Coalition), 1);
    let mut g = reload(&w, &g);
    g.tick(&w, DAY * 4);
    let result = g.victory.result.as_ref().unwrap();
    assert_eq!(
        result.wins,
        [Win {
            path: Coalition,
            regions: mask
        }]
    );
    assert!(allies.iter().all(|&b| result.won(b)));
    assert!(!result.won(2));
}

#[test]
fn points_weight_original_capitals_and_require_a_strict_majority() {
    let (w, mut g) = campaign(LAZIO);
    let mut points = 0;
    for (i, place) in w.places.iter().enumerate() {
        let value = if place.capital() { 6 } else { 1 };
        let owner = if points + value <= 105 {
            points += value;
            LAZIO
        } else {
            9
        };
        g.provinces[i].owner = owner;
    }
    let board = g.victory_board(&w);
    assert_eq!(board.total, 210);
    assert_eq!(board.regions[LAZIO].points, 105);
    g.tick(&w, DAY * 4);
    assert!(g.victory.result.is_none());
    let i = w
        .places
        .iter()
        .enumerate()
        .position(|(i, place)| !place.capital() && !g.owns(i))
        .unwrap();
    g.change_owner(i, LAZIO);
    g.tick(&w, DAY * 3);
    assert_eq!(
        g.victory.result.unwrap().wins,
        [Win {
            path: Dominance,
            regions: 1 << LAZIO
        }]
    );
}

#[test]
fn peaceful_unification_stops_on_arrival_and_precedes_other_paths() {
    let (w, mut g) = campaign(LAZIO);
    let to = w.id("TR");
    for i in 0..g.provinces.len() {
        if i != to {
            g.change_owner(i, LAZIO);
        }
    }
    nights(&w, &mut g, 2);
    g.apply(
        &w,
        Send {
            from: w.id("RI"),
            to,
            kind: Mission::Aid,
            men: 0,
        },
    )
    .unwrap();
    let end = g.orders[0].end;
    g.tick(&w, 40 * DAY);
    assert_eq!(g.now, end);
    assert_eq!(
        g.victory.result.as_ref().unwrap().wins,
        [Win {
            path: Unification,
            regions: 1 << LAZIO
        }]
    );
    assert!(g.log[0].message.contains("unified Italy"));
    reload(&w, &g);
}

#[test]
fn unification_only_keeps_long_campaigns_playable_past_dominance_and_the_deadline() {
    let (w, mut g) = campaign(LAZIO);
    g.seat(9, "Host", true).unwrap();
    g.seat(LAZIO, "Guest", false).unwrap();
    g.apply(&w, VictoryFocus(Some(Unification))).unwrap();
    assert!(g.apply(&w, FundScience).is_err());
    let last = w.id("TR");
    for i in 0..g.provinces.len() {
        if i != last {
            g.change_owner(i, LAZIO);
        }
    }
    g.tick(&w, 366 * DAY);
    assert!(g.victory.result.is_none());
    assert_eq!(streak(&g, LAZIO, Dominance), 0);
    assert!(g.apply(&w, VictoryFocus(None)).is_err());
    g = reload(&w, &g);
    g.apply(
        &w,
        Send {
            from: w.id("RI"),
            to: last,
            kind: Mission::Aid,
            men: 0,
        },
    )
    .unwrap();
    g.apply(&w, Next).unwrap();
    assert!(g.victory.finished());
    assert!(g.player(9).unwrap().host);
    assert!(!g.victory.result.as_ref().unwrap().won(9));
    reload(&w, &g);
}

#[test]
fn year_end_uses_the_real_rankings_and_no_region_wins_by_waiting_before_then() {
    let (w, mut g) = campaign(LAZIO);
    let deadline = g.victory.deadline;
    g.tick(&w, deadline - g.now - 1);
    assert!(g.victory.result.is_none());
    g.tick(&w, 10 * DAY);
    assert_eq!(g.now, deadline);
    let result = g.victory.result.as_ref().unwrap();
    assert_eq!(result.wins[0].path, Score);
    let leading = g.score(g.ranking()[0]);
    for r in 0..20 {
        assert_eq!(result.won(r), g.score(r) == leading);
    }
    reload(&w, &g);
}

#[test]
fn exact_score_ties_share_the_win_and_simultaneous_paths_beat_score() {
    let (w, mut g) = campaign(LAZIO);
    g.now = g.victory.deadline - DAY;
    let a = w.id("AO");
    let mut shared = g.clone();
    for i in 0..g.provinces.len() {
        if g.provinces[i].owner == 9 {
            g.change_owner(i, 2);
        }
    }
    let b = w.id("PG");
    g.change_owner(b, 9);
    g.provinces[b] = g.provinces[a].clone();
    g.provinces[b].owner = 9;
    for r in [1, 9] {
        g.regions[r].gold = 10_000_000;
    }
    g.tick(&w, DAY);
    assert_eq!(
        g.victory.result.unwrap().wins,
        [Win {
            path: Score,
            regions: (1 << 1) | (1 << 9)
        }]
    );
    for r in [LAZIO, 9] {
        let p = &mut shared.victory.progress[r];
        p.goods = 2000;
        p.partners = 0b1111;
        p.streaks[TRACKS
            .iter()
            .position(|&(path, _)| path == Commerce)
            .unwrap()] = 2;
    }
    shared.tick(&w, DAY);
    let result = shared.victory.result.unwrap();
    assert_eq!(result.wins.len(), 2);
    assert!(result.won(LAZIO) && result.won(9));
    assert!(result.wins.iter().all(|w| w.path == Commerce));
}

#[test]
fn legacy_saves_get_a_full_year_and_invalid_results_are_rejected() {
    let (w, mut g) = campaign(LAZIO);
    g.now = DAY * 700 + 456;
    let mut old = serde_json::to_value(&g).unwrap();
    old["version"] = 8.into();
    old.as_object_mut().unwrap().remove("victory");
    let mut migrated: Game = serde_json::from_value(old).unwrap();
    migrated.migrate(&w).unwrap();
    assert_eq!(migrated.version, SAVE_VERSION);
    assert_eq!(migrated.victory.deadline, DAY * 1065);
    assert!(migrated.victory.result.is_none());
    let mut invalid = migrated.clone();
    invalid.victory.progress[0].research.completed = 30;
    assert!(invalid.migrate(&w).is_err());
    migrated.tick(&w, DAY * 365);
    migrated.victory.result.as_mut().unwrap().wins[0].regions = 1 << 23;
    assert!(migrated.migrate(&w).is_err());
}
