use versalis::{
    camp::count,
    game::{Command::*, Game, Mission::*, SAVE_VERSION},
    geo::{World, distance},
    treaty::{Accord, Bond},
    works::{
        ASSAULT_MIN, CELL, KM, MARCH, OFF_ROAD, Structure, TOWER_RANGE, VOLLEY, VOLLEY_HITS, WALK,
        Work, assault, cell_at, center, line,
    },
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
/// A free square of a province about `far` map units from its seat.
fn square(w: &World, g: &Game, province: usize, far: f32) -> (i16, i16) {
    let (x, y) = w.places[province].seat;
    for step in 0..64 {
        let angle = step as f32 * 0.7;
        let c = cell_at((x + far * angle.cos(), y + far * angle.sin()));
        if w.province_at(center(c)) == Some(province)
            && g.works.on(c).is_none()
            && distance(center(c), (x, y)) >= CELL
        {
            return c;
        }
    }
    panic!("no free square in {}", w.places[province].city())
}
/// A square of a province within `reach` of a point.
fn near(w: &World, g: &Game, province: usize, p: (f32, f32), reach: f32) -> (i16, i16) {
    let r = reach as i16;
    let mut best = None;
    for dx in -r..=r {
        for dy in -r..=r {
            let c = (cell_at(p).0 + dx, cell_at(p).1 + dy);
            let d = distance(center(c), p);
            if d <= reach
                && w.province_at(center(c)) == Some(province)
                && g.works.on(c).is_none()
                && best.is_none_or(|(_, e)| d < e)
            {
                best = Some((c, d))
            }
        }
    }
    best.expect("no square nearby").0
}
fn tower(g: &mut Game, province: usize, cell: (i16, i16)) -> u32 {
    g.works.next += 1;
    let id = g.works.next;
    g.works.structures.push(Structure {
        id,
        kind: Work::Tower,
        cell,
        province,
        ready: g.now,
    });
    id
}
fn wall(g: &mut Game, province: usize, cell: (i16, i16), ready: i64) -> u32 {
    tower(g, province, cell);
    let s = g.works.structures.last_mut().unwrap();
    s.kind = Work::Wall;
    s.ready = ready;
    s.id
}

#[test]
fn workers_walk_out_build_a_watchtower_and_come_home() {
    let (w, mut g) = campaign();
    let rm = w.id("RM");
    let cell = square(&w, &g, rm, 9.);
    let gold = g.regions[LAZIO].gold;
    let stores = g.camps[rm].stores;
    assert_eq!(g.crew_room(rm), 4);
    g.apply(
        &w,
        Build {
            from: rm,
            kind: Work::Tower,
            cells: vec![cell],
            workers: 4,
        },
    )
    .unwrap();
    // One idle worker and the three builders leave the town hall.
    let camp = &g.camps[rm];
    assert_eq!((camp.workers, camp.idle(), camp.assigned[3]), (8, 0, 0));
    assert_eq!(g.away(rm), 4);
    assert_eq!(g.regions[LAZIO].gold, gold - 120);
    assert_eq!(camp.stores[1], stores[1] - 60 * 5);
    assert_eq!(camp.stores[2], stores[2] - 120 * 5);
    let crew = g.works.crews[0].clone();
    let site = g.works.on(cell).unwrap().clone();
    assert!(!site.standing(g.now));
    // The crew leaves the road where the square is closest and crosses open country three
    // times slower than it walks a road.
    let exit = crew.path[crew.exit];
    let arrive = crew.path[crew.exit + 1];
    assert_eq!(arrive.point(), center(cell));
    let open = distance(exit.point(), center(cell)) * KM * OFF_ROAD * WALK;
    assert_eq!(arrive.at - exit.at, (open.round() as i64).max(1));
    // Four workers build 960 worker-minutes in four hours.
    assert_eq!(site.ready, arrive.at + 240);
    assert_eq!(crew.path[crew.exit + 2].at, site.ready);
    // Halfway out the crew stands between its town and the square.
    let half = (crew.path[0].at + arrive.at) / 2;
    let p = crew.position(half);
    assert!(distance(p, w.places[rm].seat) > 0.1 && distance(p, center(cell)) > 0.1);
    g.apply(&w, Advance(site.ready - g.now)).unwrap();
    assert!(g.works.on(cell).unwrap().standing(g.now));
    assert!(g.log[0].message.starts_with("Watchtower complete"));
    let end = crew.end();
    g.apply(&w, Advance(end - g.now)).unwrap();
    assert!(g.works.crews.is_empty());
    assert_eq!((g.camps[rm].workers, g.camps[rm].idle()), (12, 4));
}

#[test]
fn squares_must_be_free_inside_your_borders_and_walls_must_touch() {
    let (w, mut g) = campaign();
    let (rm, pg) = (w.id("RM"), w.id("PG"));
    let build = |kind, cells, workers| Build {
        from: rm,
        kind,
        cells,
        workers,
    };
    let foreign = square(&w, &g, pg, 6.);
    assert!(
        g.apply(&w, build(Work::Tower, vec![foreign], 1))
            .unwrap_err()
            .contains("inside your borders")
    );
    let seeded = g
        .works
        .structures
        .iter()
        .find(|s| s.province == rm)
        .unwrap()
        .cell;
    assert!(
        g.apply(&w, build(Work::Tower, vec![seeded], 1))
            .unwrap_err()
            .contains("taken")
    );
    let a = square(&w, &g, rm, 8.);
    let gap = vec![a, (a.0 + 2, a.1)];
    assert!(
        g.apply(&w, build(Work::Wall, gap, 1))
            .unwrap_err()
            .contains("touching")
    );
    assert!(
        g.apply(&w, build(Work::Tower, vec![a], 5))
            .unwrap_err()
            .contains("workers")
    );
    // A line between two squares touches at every step, so it builds.
    let b = (a.0 + 3, a.1 + 1);
    let run = line(a, b);
    assert_eq!(run.len(), 4);
    assert!(run.windows(2).all(|p| (p[0].0 - p[1].0).abs() <= 1));
    if run.iter().all(|&c| w.province_at(center(c)) == Some(rm)) {
        g.apply(&w, build(Work::Wall, run.clone(), 2)).unwrap();
        assert_eq!(g.works.crews[0].sites.len(), 4);
        // Squares go up one after another.
        let ready: Vec<i64> = run.iter().map(|&c| g.works.on(c).unwrap().ready).collect();
        assert!(ready.windows(2).all(|p| p[1] > p[0]));
    }
}

#[test]
fn watchtowers_fire_on_enemy_columns_and_besiegers_in_range() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.works = Default::default();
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
    let entry = *g.orders[0].trip.as_ref().unwrap().stops.last().unwrap();
    let spot = near(&w, &g, tr, w.areas[entry].center, 3.);
    assert!(distance(center(spot), w.areas[entry].center) <= TOWER_RANGE);
    tower(&mut g, tr, spot);
    let end = g.orders[0].end;
    g.tick(&w, end - g.now);
    // The battle at the border lasts hours under the tower.
    let siege = g.sieges[0].clone();
    g.tick(&w, siege.until - g.now - 1);
    let s = &g.sieges[0];
    assert!(s.shot > 0 && s.shot % VOLLEY_HITS == 0);
    assert_eq!(s.men() + s.shot, 3000);
    assert!(
        g.log
            .iter()
            .any(|e| e.message.starts_with("Watchtowers fire on"))
    );
    // A small force is wiped out.
    g.sieges[0].army = [VOLLEY_HITS * 2, 0, 0];
    g.sieges[0].until = g.now + 1000;
    g.tick(&w, VOLLEY * 2);
    assert!(g.sieges.is_empty());
    assert!(g.log.iter().any(|e| e.message.contains("wiped out")));
}

#[test]
fn walls_stop_enemy_columns_until_they_break_through() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.works = Default::default();
    let probe = g.march_route(
        &w,
        ri,
        tr,
        versalis::passage::Travel::Troops {
            region: LAZIO,
            target: Some(tr),
        },
    );
    let stops = probe.0.stops;
    let (a, b) = (
        w.areas[stops[stops.len() - 2]].center,
        w.areas[stops[stops.len() - 1]].center,
    );
    let cell = (5..=10)
        .rev()
        .map(|k| {
            let f = k as f32 / 10.;
            cell_at((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f))
        })
        .find(|&c| w.province_at(center(c)) == Some(tr))
        .unwrap();
    let now = g.now;
    let id = wall(&mut g, tr, cell, now);
    // At peace the wall lets the column pass. The attack declares war, so it stops.
    let send = Send {
        from: ri,
        to: tr,
        kind: Attack,
        men: 3000,
    };
    let mut peace = g.clone();
    peace.works.structures[0].province = ri;
    peace.apply(&w, send.clone()).unwrap();
    assert!(peace.orders[0].halts.is_empty());
    g.apply(&w, send).unwrap();
    let o = g.orders[0].clone();
    assert_eq!(o.halts.len(), 1);
    let h = &o.halts[0];
    let strength = g.attack_strength(LAZIO, o.army);
    assert_eq!(h.until - h.from, assault(Work::Wall.integrity(), strength));
    assert_eq!(o.end - peace.orders[0].end, h.until - h.from);
    // The column waits at the wall, which falls when the breach is done.
    assert_eq!(o.position(&w, h.from + 1), (h.x, h.y));
    g.tick(&w, h.until - g.now - 1);
    assert!(g.works.get(id).is_some());
    g.tick(&w, 1);
    assert!(g.works.get(id).is_none());
    assert!(g.log.iter().any(|e| e.message.contains("razed a wall")));
}

#[test]
fn a_wall_finished_later_stops_a_column_already_on_the_road() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    g.works = Default::default();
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
    let before = g.orders[0].end;
    let stops = g.orders[0].trip.as_ref().unwrap().stops.clone();
    let (a, b) = (
        w.areas[stops[stops.len() - 2]].center,
        w.areas[stops[stops.len() - 1]].center,
    );
    let cell = (5..=10)
        .rev()
        .map(|k| {
            let f = k as f32 / 10.;
            cell_at((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f))
        })
        .find(|&c| w.province_at(center(c)) == Some(tr))
        .unwrap();
    let soon = g.now + 10;
    wall(&mut g, tr, cell, soon);
    g.tick(&w, 10);
    assert_eq!(g.orders[0].halts.len(), 1);
    assert!(g.orders[0].end > before);
}

#[test]
fn troops_leave_the_road_to_raze_a_watchtower_and_march_home() {
    let (w, mut g) = campaign();
    let (ri, tr) = (w.id("RI"), w.id("TR"));
    let target = g
        .works
        .structures
        .iter()
        .find(|s| s.province == tr)
        .unwrap()
        .clone();
    let garrison = g.provinces[ri].troops;
    g.apply(
        &w,
        Raze {
            from: ri,
            target: target.id,
            army: [2000, 0, 0],
        },
    )
    .unwrap();
    assert!(g.diplomacy.at_war(LAZIO, UMBRIA));
    assert_eq!(g.provinces[ri].troops, garrison - 2000);
    let s = g.works.sorties[0].clone();
    let (start, end) = s.assault().unwrap();
    let strength = g.attack_strength(LAZIO, [2000, 0, 0]);
    assert_eq!(end - start, assault(Work::Tower.integrity(), strength));
    assert_eq!(s.path[s.strike].point(), target.at());
    // Across country the column covers each kilometre three times slower than on the road.
    let pace = g.march_time(LAZIO, 6000, [2000, 0, 0]) as f32 / 6000.;
    let a = s.path[s.strike - 1];
    let open = distance(a.point(), target.at()) * KM * MARCH * OFF_ROAD * pace;
    assert!((s.path[s.strike].at - a.at - open.round() as i64).abs() <= 1);
    g.tick(&w, end - g.now);
    assert!(g.works.get(target.id).is_none());
    let shot = g.works.sorties[0].shot;
    assert!(shot > 0, "the tower fires on the assault");
    g.tick(&w, s.end() - g.now);
    assert!(g.works.sorties.is_empty());
    assert_eq!(g.provinces[ri].troops, garrison - shot);
    assert!(
        g.log
            .iter()
            .any(|e| e.message.contains("razed a watchtower"))
    );
}

#[test]
fn fog_hides_enemy_forces_and_works_but_allies_share_their_sight() {
    let (w, mut g) = campaign();
    let (pg, tr, fi) = (w.id("PG"), w.id("TR"), w.id("FI"));
    let view = g.view(&w, LAZIO);
    let owner = |g: &Game, s: &Structure| g.provinces[s.province].owner;
    assert!(
        view.works
            .structures
            .iter()
            .all(|s| owner(&g, s) == LAZIO || g.sees(&w, &g.sight(&w, LAZIO), s.at()))
    );
    assert!(view.works.structures.iter().all(|s| s.province != pg));
    assert!(view.works.structures.iter().any(|s| owner(&g, s) == LAZIO));
    // An Umbrian column deep in Umbria stays hidden from Lazio.
    g.apply(&w, Switch(UMBRIA)).unwrap();
    g.apply(
        &w,
        Send {
            from: pg,
            to: tr,
            kind: Transfer,
            men: 500,
        },
    )
    .unwrap();
    g.apply(&w, Switch(LAZIO)).unwrap();
    let seen = g.view(&w, LAZIO);
    assert!(seen.orders.is_empty());
    assert_eq!(g.view(&w, UMBRIA).orders.len(), 1);
    // An alliance shares sight and land.
    assert!(seen.works.structures.iter().all(|s| s.province != fi));
    g.diplomacy.bonds.push(Bond {
        a: TOSCANA,
        b: LAZIO,
        kind: Accord::Alliance,
        until: i64::MAX,
    });
    let allied = g.view(&w, LAZIO);
    assert!(allied.works.structures.iter().any(|s| s.province == fi));
    let s = g.sight(&w, LAZIO);
    assert!(g.sees(&w, &s, w.places[fi].seat));
    assert!(!g.sees(&w, &s, w.places[w.id("BA")].seat));
}

#[test]
fn a_lost_province_hands_over_its_towers_and_abandons_unfinished_works() {
    let (w, mut g) = campaign();
    let ri = w.id("RI");
    let cell = square(&w, &g, ri, 7.);
    g.apply(
        &w,
        Build {
            from: ri,
            kind: Work::Tower,
            cells: vec![cell],
            workers: 2,
        },
    )
    .unwrap();
    let out = g.works.crews[0].end();
    g.tick(&w, 20);
    g.change_owner(ri, UMBRIA);
    assert!(g.works.on(cell).is_none());
    assert!(g.works.crews[0].sites.is_empty());
    assert!(g.works.crews[0].end() < out);
    let seeded = g
        .works
        .structures
        .iter()
        .find(|s| s.province == ri)
        .unwrap();
    assert_eq!(g.structure_owner(seeded), UMBRIA);
    let end = g.works.crews[0].end();
    g.tick(&w, end - g.now);
    assert_eq!(g.camps[ri].workers, 12);
}

#[test]
fn saves_upgrade_with_a_watchtower_per_province_and_reject_corrupt_works() {
    let (w, g) = campaign();
    assert_eq!(SAVE_VERSION, 10);
    let seeded = g.works.structures.len();
    assert!(seeded >= w.places.len() - 3);
    let text = serde_json::to_string(&g).unwrap();
    let mut loaded: Game = serde_json::from_str(&text).unwrap();
    loaded.migrate(&w).unwrap();
    assert_eq!(loaded, g);
    let mut save = serde_json::to_value(&g).unwrap();
    save["version"] = 9.into();
    save.as_object_mut().unwrap().remove("works");
    let mut old: Game = serde_json::from_value(save).unwrap();
    old.migrate(&w).unwrap();
    assert_eq!(old.version, SAVE_VERSION);
    assert_eq!(old.works.structures.len(), seeded);
    let mut corrupt = g.clone();
    let copy = corrupt.works.structures[0].clone();
    corrupt.works.structures.push(copy);
    assert!(corrupt.migrate(&w).is_err());
    let mut stray = g.clone();
    stray.works.structures[0].province = (stray.works.structures[0].province + 1) % w.places.len();
    assert!(stray.migrate(&w).is_err());
    assert!(ASSAULT_MIN > 0 && count([1, 2, 3]) == 6);
}
