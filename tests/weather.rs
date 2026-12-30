//! Weather, its specialists and the rule that only troops on foot conquer.
use versalis::{
    camp::{Army, Kind, SCHOOL, Task, count, humans},
    game::{Command::*, Game, Mission::*},
    geo::World,
    network::Node,
    weather::*,
};
const LAZIO: usize = 11;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for p in &mut g.provinces {
        p.happiness = 50;
    }
    (w, g)
}
fn reload(g: &Game, w: &World) -> Game {
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    copy.migrate(w).unwrap();
    assert_eq!(g, &copy);
    copy
}
fn march(from: usize, to: usize, army: Army) -> versalis::game::Command {
    March {
        from,
        to,
        kind: Attack,
        army,
        trespass: false,
    }
}
fn arrive(w: &World, g: &mut Game) {
    let end = g.orders[0].end;
    g.tick(w, end - g.now);
}
/// A minute with this weather in a province.
fn find(g: &Game, province: usize, sky: Weather) -> i64 {
    (0..365 * 8)
        .map(|k| g.now + k * SLOT)
        .find(|&t| g.weather(province, t) == sky)
        .unwrap()
}

#[test]
fn campaigns_without_a_climate_stay_clear_and_others_are_repeatable() {
    let (w, mut g) = campaign();
    assert_eq!(g.climate, 0);
    assert!((0..110).all(|i| (0..80).all(|k| g.weather(i, k * SLOT) == Weather::Clear)));
    g.settle_climate(5);
    let climate = g.climate;
    assert_ne!(climate, 0);
    g.settle_climate(6);
    assert_eq!(g.climate, climate, "a campaign keeps its climate");
    let copy = reload(&g, &w);
    for i in 0..110 {
        for k in 0..80 {
            let t = k * SLOT;
            assert_eq!(g.weather(i, t), copy.weather(i, t));
            assert_eq!(g.weather(i, t), g.weather(i, t + SLOT - 1));
        }
    }
    // A new game gets other weather, not none.
    g.apply(&w, Reset(1)).unwrap();
    assert!(g.climate != 0 && g.climate != climate);
}

#[test]
fn every_season_has_its_weather() {
    let (w, mut g) = campaign();
    g.settle_climate(3);
    let share = |code: &str, days: std::ops::Range<i64>, sky: Weather| {
        let i = w.id(code);
        let n = days.end - days.start;
        let hits = (days.start * 8..days.end * 8)
            .filter(|&k| g.weather(i, k * SLOT) == sky)
            .count();
        hits as f64 / (n * 8) as f64
    };
    // Winter snow lies on the Alps, not on Sicily. Summers have none on the plains.
    assert!(share("BZ", 0..60, Weather::Snow) > 0.2);
    assert!(share("PA", 0..60, Weather::Snow) < 0.05);
    assert_eq!(share("MI", 150..240, Weather::Snow), 0.);
    // Fog belongs to the Po plain more than to the coast.
    assert!(share("MI", 0..365, Weather::Fog) > 2. * share("GE", 0..365, Weather::Fog));
    // Most of the time campaigns can go on as usual, but nobody can ignore the weather.
    for code in ["TO", "MI", "RM", "NA", "PA", "CA"] {
        let clear = share(code, 0..365, Weather::Clear);
        assert!((0.4..0.85).contains(&clear), "{code} {clear}");
        assert!(share(code, 0..365, Weather::Rain) > 0.08);
    }
}

#[test]
fn a_march_takes_as_long_as_its_preview_and_specialists_lose_less_time() {
    let (w, mut g) = campaign();
    let (rm, fr) = (w.id("RM"), w.id("FR"));
    let travel = versalis::passage::Travel::Troops {
        region: LAZIO,
        target: None,
    };
    let trip = g.march_route(&w, rm, fr, travel).0;
    let fair = g.journey(&w, LAZIO, &trip, [2, 0, 0, 0, 0], 0.);
    assert_eq!(
        fair,
        g.march_time(LAZIO, g.rules.marching(&trip), [2, 0, 0, 0, 0])
    );
    g.settle_climate(9);
    let t = find(&g, rm, Weather::Storm);
    g.tick(&w, t - g.now);
    let time = |army| g.journey(&w, LAZIO, &trip, army, 0.);
    let slow = time([2, 0, 0, 0, 0]);
    assert!(slow > fair);
    assert!(time([0, 0, 2, 0, 0]) > time([0, 2, 0, 0, 0]));
    // The slowest kind sets the pace of a mixed column.
    assert_eq!(
        time([1, 0, 1, 1, 1]).max(time([1, 0, 0, 0, 0])),
        time([1, 0, 1, 1, 1])
    );
    let share =
        |army: Army| time(army) as f64 / g.march_time(LAZIO, g.rules.marching(&trip), army) as f64;
    assert!(share([0, 0, 0, 2, 0]) < share([2, 0, 0, 0, 0]));
    assert!(share([0, 0, 0, 0, 2]) < share([0, 2, 0, 0, 0]));
    g.set_army(rm, [5, 0, 0, 0, 0]);
    let start = g.now;
    g.apply(
        &w,
        March {
            from: rm,
            to: fr,
            kind: Transfer,
            army: [2, 0, 0, 0, 0],
            trespass: false,
        },
    )
    .unwrap();
    assert_eq!(g.orders[0].end - start, slow);
    reload(&g, &w);
}

#[test]
fn weather_changes_attackers_but_not_garrisons() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    let tr = w.id("TR");
    g.set_army(tr, [4, 0, 0, 0, 0]);
    let at = |army: Army, sky| g.battle_at(LAZIO, tr, army, find(&g, tr, sky));
    let clear = |army| at(army, Weather::Clear).attack;
    for sky in [Weather::Rain, Weather::Storm, Weather::Fog] {
        assert_eq!(
            at([5, 0, 0, 0, 0], sky).defense,
            at([5, 0, 0, 0, 0], Weather::Clear).defense
        );
        assert!(at([0, 0, 5, 0, 0], sky).attack < clear([0, 0, 5, 0, 0]));
        assert!(at([0, 0, 0, 5, 0], sky).attack > clear([0, 0, 0, 5, 0]));
    }
    assert!(clear([5, 0, 0, 0, 0]) > clear([0, 0, 0, 5, 0]));
    let rain = |army| at(army, Weather::Rain).attack;
    assert!(rain([0, 0, 0, 5, 0]) > rain([5, 0, 0, 0, 0]));
    assert!(rain([0, 0, 0, 0, 5]) > rain([0, 5, 0, 0, 0]));
    assert!(clear([0, 5, 0, 0, 0]) > clear([0, 0, 0, 0, 5]));
}

#[test]
fn a_battle_is_fought_in_the_weather_of_its_arrival() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(ri, [0, 0, 0, 12, 0]);
    g.set_army(tr, [3, 1, 0, 0, 0]);
    let t = find(&g, tr, Weather::Rain);
    g.tick(&w, t - g.now);
    g.set_army(ri, [0, 0, 0, 12, 0]);
    g.set_army(tr, [3, 1, 0, 0, 0]);
    g.apply(&w, march(ri, tr, [0, 0, 0, 10, 0])).unwrap();
    let preview = g.battle_at(LAZIO, tr, [0, 0, 0, 10, 0], g.orders[0].end);
    assert!(preview.won());
    arrive(&w, &mut g);
    let until = g.sieges[0].until;
    g.tick(&w, until - g.now);
    assert_eq!(g.sieges[0].army, preview.survivors);
}

#[test]
fn vehicles_hit_soldiers_on_foot_harder() {
    let (w, mut g) = campaign();
    let tr = w.id("TR");
    let attack = |g: &mut Game, garrison: Army, army: Army| {
        g.set_army(tr, garrison);
        g.battle(LAZIO, tr, army).attack
    };
    let tanks = [0, 10, 0, 0, 0];
    let on_foot = attack(&mut g, [6, 0, 0, 0, 0], tanks);
    let on_wheels = attack(&mut g, [0, 6, 0, 0, 0], tanks);
    assert_eq!(on_foot, on_wheels * 3 / 2);
    // Infantry fights both alike.
    let men = [10, 0, 0, 0, 0];
    assert_eq!(
        attack(&mut g, [6, 0, 0, 0, 0], men),
        attack(&mut g, [0, 6, 0, 0, 0], men)
    );
    // The same holds for a garrison with vehicles.
    g.set_army(tr, tanks);
    assert!(g.defense_at(tr, men) > g.defense_at(tr, tanks));
}

#[test]
fn vehicles_beat_a_garrison_but_wait_for_soldiers_on_foot() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(ri, [4, 12, 0, 0, 0]);
    g.set_army(tr, [3, 0, 0, 0, 0]);
    let tanks = [0, 10, 0, 0, 0];
    assert!(g.battle(LAZIO, tr, tanks).won());
    g.apply(&w, march(ri, tr, tanks)).unwrap();
    let entry = *g.orders[0].trip.as_ref().unwrap().stops.last().unwrap();
    assert_eq!(g.siege_estimate(&w, LAZIO, entry, tanks), None);
    arrive(&w, &mut g);
    let until = g.sieges[0].until;
    g.tick(&w, until - g.now);
    assert_eq!(g.provinces[tr].troops, 0);
    assert!(g.sieges[0].waiting());
    // However long they stay, the city keeps its government.
    let mut g = reload(&g, &w);
    g.tick(&w, 5 * 1440);
    assert!(!g.owns(tr) && g.sieges[0].waiting() && g.sieges[0].taken == 0);
    assert_eq!(humans(g.sieges[0].army), 0);
    // Infantry that joins them starts the occupation then, with the full time.
    g.set_army(tr, [0; 5]);
    g.set_army(ri, [4, 0, 0, 0, 0]);
    g.apply(&w, march(ri, tr, [1, 0, 0, 0, 0])).unwrap();
    while g.sieges[0].waiting() {
        arrive(&w, &mut g);
    }
    let s = g.sieges[0].clone();
    assert_eq!(s.since, g.now);
    assert!(s.until > g.now && s.army[0] == 1);
    let left = s.occupation() * s.path.len() as i64;
    g.tick(&w, left);
    assert!(g.owns(tr));
    assert_eq!(g.camps[tr].army, s.army);
}

#[test]
fn defenders_can_still_drive_waiting_vehicles_away() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(ri, [0, 3, 0, 0, 0]);
    g.set_army(tr, [0; 5]);
    g.apply(&w, march(ri, tr, [0, 2, 0, 0, 0])).unwrap();
    arrive(&w, &mut g);
    assert!(g.sieges[0].waiting());
    g.set_army(tr, [20, 5, 5, 0, 0]);
    g.tick(&w, 1);
    assert!(g.sieges[0].fighting);
    let until = g.sieges[0].until;
    g.tick(&w, until - g.now);
    assert!(g.sieges.is_empty() && !g.owns(tr));
}

#[test]
fn a_mixed_army_that_wins_keeps_a_soldier_to_occupy() {
    let (w, mut g) = campaign();
    let tr = w.id("TR");
    for men in 1..12 {
        g.set_army(tr, [men, 2, 0, 0, 0]);
        for foot in [[1, 14, 0, 0, 0], [0, 14, 0, 1, 0]] {
            let b = g.battle(LAZIO, tr, foot);
            if b.won() {
                assert!(humans(b.survivors) > 0, "{men} {foot:?}");
                assert!(count(b.survivors) <= count(foot));
            }
        }
    }
    let ri = w.id("RI");
    g.set_army(ri, [2, 20, 0, 0, 0]);
    g.set_army(tr, [3, 0, 0, 0, 0]);
    assert!(humans(g.suggested_force(ri, tr).unwrap()) > 0);
}

#[test]
fn research_unlocks_the_weather_specialists() {
    let (w, mut g) = campaign();
    let i = w.id("RM");
    let slot = |g: &Game, kind| g.camps[i].slot(kind).unwrap();
    let special = Task::Special(slot(&g, Kind::Barracks));
    let err = g.apply(&w, Queue(i, special)).unwrap_err();
    assert!(err.contains("All-weather training"), "{err}");
    assert!(g.apply(&w, Study("amphibious".into())).is_err());
    // Like the rest of its level, it follows a first investment in science.
    assert!(g.apply(&w, Study("weathercraft".into())).is_err());
    for id in ["ballistics", "weathercraft"] {
        g.apply(&w, Study(id.into())).unwrap();
    }
    let before = g.camps[i].army;
    g.apply(&w, Queue(i, special)).unwrap();
    reload(&g, &w);
    g.apply(&w, Next).unwrap();
    let mut expected = before;
    expected[3] += 1;
    assert_eq!(g.camps[i].army, expected);
    // The Stables and the second study give the vehicles.
    let free = g.camps[i].plots.iter().position(|p| p.is_none()).unwrap();
    if g.camps[i].slot(Kind::Stable).is_none() {
        g.apply(&w, Queue(i, Task::Build(free, Kind::Stable)))
            .unwrap();
        g.apply(&w, Next).unwrap();
    }
    let boats = Task::Special(slot(&g, Kind::Stable));
    let err = g.apply(&w, Queue(i, boats)).unwrap_err();
    assert!(err.contains("Amphibious engineering"), "{err}");
    for id in ["engineering", "logistics", "amphibious"] {
        g.apply(&w, Study(id.into())).unwrap();
    }
    g.apply(&w, Queue(i, boats)).unwrap();
    g.apply(&w, Next).unwrap();
    assert_eq!(g.camps[i].army[4], 1);
    // They train at the level of their school.
    assert_eq!(SCHOOL, [0, 1, 2, 0, 1]);
}

#[test]
fn saves_from_before_the_specialists_still_load() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.set_army(ri, [9, 0, 0, 0, 0]);
    g.set_army(tr, [0; 5]);
    g.apply(&w, march(ri, tr, [3, 0, 0, 0, 0])).unwrap();
    arrive(&w, &mut g);
    g.apply(&w, march(ri, tr, [2, 0, 0, 0, 0])).unwrap();
    /// Cut every army to the three branches older versions knew.
    fn age(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                m.remove("climate");
                for (k, v) in m {
                    match v.as_array_mut() {
                        Some(a) if k == "army" => a.truncate(3),
                        _ => age(v),
                    }
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(age),
            _ => (),
        }
    }
    let mut old = serde_json::to_value(&g).unwrap();
    age(&mut old);
    assert_eq!(old["orders"][0]["army"].as_array().unwrap().len(), 3);
    let mut loaded: Game = serde_json::from_value(old.clone()).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded, g);
    old["orders"][0]["army"] = serde_json::json!([1, 0]);
    assert!(serde_json::from_value::<Game>(old).is_err());
}

#[test]
fn a_masked_garrison_gives_the_same_forecast() {
    let (w, mut g) = campaign();
    g.settle_climate(8);
    let mi = w.id("MI");
    g.set_army(mi, [4, 6, 2, 1, 3]);
    let view = g.view(LAZIO);
    assert!(view.camps[mi].masked_defense.is_some());
    assert_eq!(view.climate, g.climate, "everyone sees the same forecast");
    for army in [[9, 0, 0, 0, 0], [0, 9, 0, 0, 9], [9, 9, 9, 9, 9], [30; 5]] {
        for k in 0..30 {
            let when = k * SLOT;
            let (seen, real) = (
                view.battle_at(LAZIO, mi, army, when),
                g.battle_at(LAZIO, mi, army, when),
            );
            assert_eq!((seen.attack, seen.defense), (real.attack, real.defense));
        }
    }
}

#[test]
fn intersections_follow_the_same_rules() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    let tr = w.id("TR");
    let a = *w.places[tr].areas.iter().find(|&&a| w.junction(a)).unwrap();
    let node = |army| Node {
        province: tr,
        army,
        ..Default::default()
    };
    let (clear, rain) = (find(&g, tr, Weather::Clear), find(&g, tr, Weather::Rain));
    let fight = |army, foe, when| g.skirmish(&w, LAZIO, army, a, &node(foe), when);
    let (tanks, men) = ([0, 10, 0, 0, 0], [10, 0, 0, 0, 0]);
    assert!(fight(tanks, men, clear).0 > fight(tanks, tanks, clear).0);
    assert!(fight(tanks, men, rain).0 < fight(tanks, men, clear).0);
    assert_eq!(fight(tanks, men, rain).1, fight(tanks, men, clear).1);
}

#[test]
fn bad_weather_shortens_the_view_of_troops() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    let tr = w.id("TR");
    let a = w.depot(tr);
    // Places Lazio sees only because of troops on foreign ground.
    let lit = |g: &mut Game, army: Army, sky: Weather| {
        g.now = find(g, tr, sky);
        let before = g.sight(&w, LAZIO);
        g.network.nodes.insert(
            a,
            Node {
                province: tr,
                army,
                occupier: Some(LAZIO),
                ..Default::default()
            },
        );
        let after = g.sight(&w, LAZIO);
        g.network.nodes.remove(&a);
        assert!(after.troops(a), "they always see where they stand");
        let count = |s: &versalis::sight::Sight| (0..w.areas.len()).filter(|&a| s.lit(a)).count();
        count(&after) - count(&before)
    };
    let (men, rangers, boats) = ([3, 0, 0, 0, 0], [0, 0, 0, 3, 0], [0, 0, 0, 0, 3]);
    for sky in [Weather::Fog, Weather::Storm] {
        let clear = lit(&mut g, men, Weather::Clear);
        assert!(lit(&mut g, men, sky) < clear);
        assert_eq!(lit(&mut g, men, Weather::Rain), clear);
        // Rangers see farther, whatever the weather. One of them helps everybody else.
        let scouts = lit(&mut g, rangers, Weather::Clear);
        assert!(scouts > clear);
        assert_eq!(lit(&mut g, rangers, sky), scouts);
        assert_eq!(lit(&mut g, [9, 9, 9, 1, 0], sky), scouts);
        assert_eq!(lit(&mut g, boats, Weather::Rain), scouts);
        assert_eq!(lit(&mut g, boats, sky), clear);
    }
    // Research still adds its share on top.
    g.network.regions[LAZIO].completed.push("optics".into());
    let eye = versalis::sight::Eye::Troops(men);
    assert_eq!(g.sight_range(LAZIO, eye, Weather::Fog), 1);
    assert_eq!(g.sight_range(LAZIO, eye, Weather::Clear), 2);
}

#[test]
fn the_real_weather_goes_before_the_simulated_one() {
    let (w, mut g) = campaign();
    let (rm, tr) = (w.id("RM"), w.id("TR"));
    g.settle_climate(4);
    g.begin(515_598);
    let simulated = g.clone();
    let hour = g.date(g.now) / 60;
    let mut report = Report {
        from: hour - 1,
        ..Default::default()
    };
    let list = [
        Weather::Snow,
        Weather::Cloudy,
        Weather::Rain,
        Weather::Storm,
    ];
    let hours: Vec<_> = (hour - 1..).zip(list).collect();
    report.learn(rm, &hours);
    g.report = Some(report);
    // Every hour has its own sky, and the minutes of the campaign find the one of their date.
    for (k, sky) in (-1..).zip(list) {
        let when = g.now - g.now % 60 + k * 60;
        assert_eq!(g.weather(rm, when), sky);
        assert_eq!(g.weather(rm, when + 59), sky);
        assert_eq!(g.weather_on(&w, w.depot(rm), when), sky);
    }
    assert_eq!((g.slot(), simulated.slot()), (60, SLOT));
    // Whatever the report does not know is simulated, on the same date.
    for when in [g.now - 200, g.now + 300, g.now + 5000] {
        assert_eq!(g.weather(rm, when), simulated.weather(rm, when));
        assert_eq!(g.weather(tr, when), simulated.weather(tr, when));
    }
    let copy = reload(&g, &w);
    assert_eq!(
        copy.view(LAZIO).report,
        g.report,
        "players forecast with it"
    );
}

#[test]
fn columns_march_through_the_real_weather() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    g.begin(515_598);
    let trip = {
        g.apply(&w, march(w.id("RI"), w.id("TR"), [1, 0, 0, 0, 0]))
            .unwrap();
        g.orders[0].trip.clone().unwrap()
    };
    let hour = g.date(g.now) / 60;
    let under = |sky: fn(i64) -> Weather| {
        let mut g = g.clone();
        let mut report = Report {
            from: hour,
            ..Default::default()
        };
        let hours: Vec<_> = (0..200).map(|k| (hour + k, sky(k))).collect();
        for k in 0..stations().len() {
            report.learn(k, &hours)
        }
        g.report = Some(report);
        g.journey(&w, LAZIO, &trip, [1, 0, 0, 0, 0], 0.)
    };
    let fair = g.march_time(LAZIO, g.rules.marching(&trip), [1, 0, 0, 0, 0]);
    assert_eq!(under(|_| Weather::Clear), fair);
    assert_eq!(
        under(|_| Weather::Cloudy),
        fair,
        "gray skies change nothing"
    );
    let snow = under(|_| Weather::Snow);
    assert!((snow - fair * 130 / 100).abs() <= 2, "{snow} {fair}");
    // Snow for one hour only costs a part of it.
    let shower = under(|k| {
        if k == 1 {
            Weather::Snow
        } else {
            Weather::Clear
        }
    });
    assert!(shower > fair && shower < fair + 20, "{shower} {fair}");
}

#[test]
fn stations_cover_land_and_sea() {
    let (w, mut g) = campaign();
    g.settle_climate(4);
    let places = stations();
    let near = |(lon, lat): (f32, f32), x: f32, y: f32| (lon - x).hypot(lat - y) < 0.01;
    assert!(near(places[w.id("TO")], 7.68, 45.07) && places.len() > w.places.len());
    // Each point at sea answers for the lanes around it.
    let mut report = Report::default();
    for k in w.places.len()..places.len() {
        report.learn(k, &[(8, WEATHERS[k % 5])]);
    }
    g.report = Some(report);
    let mut seen = [false; 5];
    for a in (0..w.areas.len()).filter(|&a| w.areas[a].ground == versalis::areas::Ground::Sea) {
        seen[g.weather_on(&w, a, 480) as usize] = true
    }
    assert_eq!(seen, [true; 5]);
}
