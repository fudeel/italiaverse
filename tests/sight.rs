use versalis::{
    areas::{Ground, Way},
    camp::{Army, Building, Kind},
    game::{Command::*, Game, Mission::*},
    geo::World,
    network::Site,
    sight::{Eye, LOOKOUT, STANDARD, View},
    weather::Weather,
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const LOMBARDIA: usize = 2;

fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let g = Game::new(&w, LAZIO);
    (w, g)
}
/// Local areas at most `far` road intersections away from another.
fn within(w: &World, a: usize, far: usize) -> Vec<usize> {
    let mut seen = vec![a];
    for _ in 0..far {
        for k in 0..seen.len() {
            for road in w.areas[seen[k]]
                .roads
                .iter()
                .filter(|r| r.way != Way::Retired)
            {
                if !seen.contains(&road.to) {
                    seen.push(road.to)
                }
            }
        }
    }
    seen
}
/// Reputation of Lazio in a province, whatever the conditions there.
fn repute(g: &mut Game, i: usize, value: u32) {
    let p = &mut g.provinces[i];
    p.influence[LAZIO] = 0;
    p.influence[LAZIO] = value - p.support(LAZIO);
    assert_eq!(p.support(LAZIO), value);
}
/// A province far from everything Lazio owns.
fn milan(w: &World) -> usize {
    w.id("MI")
}

#[test]
fn a_region_sees_its_own_land_and_one_intersection_beyond() {
    let (w, g) = campaign();
    let sight = g.sight(&w, LAZIO);
    for (a, area) in w.areas.iter().enumerate() {
        if g.owns(area.province) && area.ground != Ground::Sea {
            assert_eq!(sight.view(a), View::Troops, "{}", area.name);
        }
    }
    // Town halls and garrisons see one intersection ahead, and nothing sees farther.
    let mut near = vec![];
    for i in 0..w.places.len() {
        if g.owns(i) {
            near.extend(within(&w, w.depot(i), STANDARD));
            if g.has_port(i) {
                near.extend(within(&w, w.places[i].harbor.unwrap(), STANDARD))
            }
            for &a in &w.places[i].areas {
                if !g.sites_at(&w, a).is_empty() {
                    near.extend(within(&w, a, LOOKOUT))
                }
            }
        }
    }
    for (a, area) in w.areas.iter().enumerate() {
        if !g.owns(area.province) || area.ground == Ground::Sea {
            assert_eq!(sight.lit(a), near.contains(&a), "{}", area.name);
        }
    }
    assert!(!sight.lit(w.depot(milan(&w))));
}

#[test]
fn marching_troops_carry_their_sight_along() {
    let (w, mut g) = campaign();
    let (rieti, terni) = (w.id("RI"), w.id("TR"));
    g.set_army(rieti, [6, 0, 0, 0, 0]);
    g.set_army(terni, [0; 5]);
    g.apply(
        &w,
        Send {
            from: rieti,
            to: terni,
            kind: Attack,
            men: 6,
        },
    )
    .unwrap();
    let end = g.orders[0].end;
    let stop = *g.orders[0].trip.as_ref().unwrap().stops.last().unwrap();
    g.tick(&w, end - g.now - 1);
    assert_eq!(g.whereabouts(&w, &g.orders[0]), stop);
    let sight = g.sight(&w, LAZIO);
    for a in within(&w, stop, STANDARD) {
        assert!(sight.troops(a), "{}", w.areas[a].name)
    }
}

#[test]
fn radar_posts_see_two_intersections_and_research_adds_more() {
    let (w, mut g) = campaign();
    let army = Eye::Troops([1, 0, 0, 0, 0]);
    let hall = Eye::Building(None);
    let radar = |kind| Eye::Building(Some(Site::Plot(0, Building { kind, level: 1 })));
    let ranges = |g: &Game| {
        [army, hall, radar(Kind::Barracks), radar(Kind::Tower)]
            .map(|eye| g.sight_range(LAZIO, eye, Weather::Clear))
    };
    assert_eq!(ranges(&g), [1, 1, 1, 2]);
    let learn = |g: &mut Game, id: &str| {
        g.network.regions[LAZIO].completed.push(id.into());
    };
    learn(&mut g, "optics");
    assert_eq!(ranges(&g), [2, 1, 1, 2]);
    learn(&mut g, "reconnaissance");
    assert_eq!(ranges(&g), [3, 1, 1, 3]);
    // Research of one region helps nobody else.
    assert_eq!(g.sight_range(UMBRIA, army, Weather::Clear), 1);

    // A radar post beside a road looks out from there, not from the town.
    let (w2, mut g) = (w, campaign().1);
    let rome = w2.id("RM");
    let a = *w2.places[rome]
        .areas
        .iter()
        .find(|&&a| {
            w2.junction(a)
                && !within(&w2, a, 2)
                    .iter()
                    .all(|&b| g.owns(w2.areas[b].province))
        })
        .unwrap();
    let slot = (0..g.camps[rome].plots.len())
        .find(|&s| g.camps[rome].plots[s].is_none())
        .unwrap();
    g.camps[rome].sites[slot] = Some(a);
    g.camps[rome].plots[slot] = Some(Building {
        kind: Kind::Tower,
        level: 1,
    });
    let sight = g.sight(&w2, LAZIO);
    for b in within(&w2, a, 2) {
        assert!(sight.lit(b), "{}", w2.areas[b].name)
    }
}

#[test]
fn a_good_reputation_shows_buildings_above_ninety_and_troops_from_ninety_five() {
    let (w, mut g) = campaign();
    let mi = milan(&w);
    g.set_army(mi, [9, 4, 2, 0, 0]);
    g.camps[mi].plots[0] = Some(Building {
        kind: Kind::Tower,
        level: 2,
    });
    let expected = [
        (90, View::Dark),
        (91, View::Buildings),
        (94, View::Buildings),
        (95, View::Troops),
        (100, View::Troops),
    ];
    for (value, view) in expected {
        repute(&mut g, mi, value);
        assert_eq!(g.insight(mi, LAZIO), view, "at {value}%");
        let sight = g.sight(&w, LAZIO);
        for &a in &w.places[mi].areas {
            assert_eq!(sight.view(a), view, "at {value}%");
        }
        let seen = g.look(&w, LAZIO);
        assert_eq!(seen.camps[mi].plots[0].is_some(), view != View::Dark);
        let troops = view == View::Troops;
        assert_eq!(seen.provinces[mi].troops, if troops { 15 } else { 0 });
        let army: Army = if troops {
            [9, 4, 2, 0, 0]
        } else {
            Army::default()
        };
        assert_eq!(seen.camps[mi].army, army);
        assert_eq!(seen.camps[mi].masked_defense.is_none(), troops);
        // The totals that everybody may compare stay right.
        assert_eq!(seen.garrisons(LOMBARDIA), g.garrisons(LOMBARDIA));
    }
}

#[test]
fn the_host_keeps_troops_out_of_sight_from_a_player() {
    let (w, mut g) = campaign();
    let (mi, bg) = (milan(&w), w.id("BG"));
    g.set_army(mi, [9, 0, 0, 0, 0]);
    // A column of another region, far from Lazio.
    g.region = LOMBARDIA;
    g.apply(
        &w,
        Send {
            from: mi,
            to: bg,
            kind: Transfer,
            men: 5,
        },
    )
    .unwrap();
    g.region = LAZIO;
    let mine = g.look(&w, LAZIO);
    assert!(mine.orders.is_empty());
    assert_eq!(mine.provinces[mi].troops, 0);
    assert_eq!(mine.garrisons(LOMBARDIA), g.garrisons(LOMBARDIA));
    let theirs = g.look(&w, LOMBARDIA);
    assert_eq!(theirs.orders.len(), 1);
    assert_eq!(theirs.provinces[mi].troops, 4);
    assert_eq!(theirs.camps[mi].army, [4, 0, 0, 0, 0]);
    // The people of Milan and Bergamo report the column once they trust Lazio.
    repute(&mut g, mi, 95);
    repute(&mut g, bg, 95);
    assert_eq!(g.look(&w, LAZIO).orders.len(), 1);
    // A player's own world never changes.
    for i in 0..w.places.len() {
        if g.owns(i) {
            assert_eq!(mine.camps[i], g.camps[i]);
            assert_eq!(mine.provinces[i], g.provinces[i]);
        }
    }
    // What a player may know also tells how far that player sees.
    assert_eq!(mine.sight(&w, LAZIO), {
        repute(&mut g, mi, 50);
        repute(&mut g, bg, 50);
        g.sight(&w, LAZIO)
    });
}
