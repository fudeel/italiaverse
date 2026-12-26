//! The Italian calendar of the campaigns: their first day, their midnights and their breaks.
use versalis::{
    calendar::{italian, moment},
    game::{Command::*, Game, START},
    geo::World,
    weather::winter,
};
const LAZIO: usize = 11;
const DAY: i64 = 1440;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
fn at(text: &str) -> i64 {
    italian(moment(text).unwrap())
}

#[test]
fn a_campaign_begins_today_and_its_days_end_at_midnight() {
    let (w, mut g) = campaign();
    let today = at("2026-12-26T15:18:00Z");
    g.begin(today);
    assert_eq!(g.date(g.now), today);
    assert_eq!(g.now, 16 * 60 + 18);
    assert!(g.log.iter().all(|e| g.date(e.at) == today));
    assert!(g.can_choose_victory(), "nobody has played yet");
    // The first day turns over at midnight in Italy, like in a campaign without a date.
    let (gold, night) = (g.regions[LAZIO].gold, DAY - g.now);
    g.tick(&w, night - 1);
    assert_eq!(g.regions[LAZIO].gold, gold);
    assert_eq!(g.date(g.now + 1) % DAY, 0);
    g.tick(&w, 1);
    assert_ne!(g.regions[LAZIO].gold, gold);
    assert!(!g.can_choose_victory());
    let copy: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(copy, g);
}

#[test]
fn sites_open_as_soon_in_every_campaign() {
    let (w, mut dated) = campaign();
    let mut plain = dated.clone();
    dated.begin(at("2026-07-01T06:00:00Z"));
    assert_eq!(dated.now, START, "eight o'clock in Italy");
    plain.tick(&w, 3 * DAY);
    dated.tick(&w, 3 * DAY);
    assert_eq!(plain.regions, dated.regions);
    assert_eq!(plain.camps, dated.camps);
}

#[test]
fn seasons_follow_the_date() {
    let (_, mut g) = campaign();
    g.begin(at("2026-07-15T10:00:00Z"));
    assert!(winter(g.date(g.now)) < 0.02);
    g.begin(at("2027-01-15T10:00:00Z"));
    assert!(winter(g.date(g.now)) > 0.98);
}

#[test]
fn a_break_leaves_the_past_where_it_was() {
    let (w, mut g) = campaign();
    let start = at("2026-12-26T15:00:00Z");
    g.begin(start);
    g.tick(&w, 60);
    g.apply(&w, Speed(1)).unwrap();
    g.record("flag", "Before the break".into(), None);
    let (now, old) = (g.now, g.date(g.log[0].at));
    let later = start + 5 * DAY + 90;
    g.resume(later);
    assert_eq!(g.now, now, "no time passed in the campaign");
    assert_eq!(g.date(g.now), later);
    assert_eq!(g.date(g.log[0].at), old);
    // A campaign that ran ahead of the calendar comes back to it.
    g.tick(&w, 9 * DAY);
    g.resume(later + 10);
    assert_eq!(g.date(g.now), later + 10);
}

#[test]
fn campaigns_from_before_the_calendar_keep_theirs() {
    let (_, g) = campaign();
    let mut old = serde_json::to_value(&g).unwrap();
    for key in ["epoch", "began"] {
        assert!(old.as_object_mut().unwrap().remove(key).is_some());
    }
    assert!(old.get("report").is_none(), "saved only where it is used");
    let loaded: Game = serde_json::from_value(old).unwrap();
    assert_eq!(loaded, g);
    assert_eq!(loaded.date(START), START, "1 January 2026 at eight");
}
