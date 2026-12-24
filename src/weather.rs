//! Weather over the map. Fronts drift from west to east and change every three hours. Every
//! province has one sky, a pure function of the campaign's climate, the place and the time, so
//! the host, the previews and the forecast always agree and nothing about it is saved except
//! the climate number. The weather slows marching columns, changes the strength of attackers and
//! shortens the view. Garrisons fight from shelter.
use crate::{
    camp::{Army, BRANCHES},
    game::Game,
    geo::{Point, World, project},
    shipping::Trip,
    sight::{LOOKOUT, STANDARD},
};
use std::sync::LazyLock;

/// The weather may change every three hours.
pub const SLOT: i64 = 180;
const DAY: i64 = 1440;
/// Online campaigns saved before the weather existed all share this climate.
pub const OLD_CLIMATE: u64 = 1861;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Rain,
    Storm,
    Fog,
    Snow,
}
pub const WEATHERS: [Weather; 5] = [
    Weather::Clear,
    Weather::Rain,
    Weather::Storm,
    Weather::Fog,
    Weather::Snow,
];
impl Weather {
    pub fn name(self) -> &'static str {
        [
            t!("weather.clear"),
            t!("weather.rain"),
            t!("weather.storm"),
            t!("weather.fog"),
            t!("weather.snow"),
        ][self as usize]
    }
    /// Marching time of infantry, armor, artillery, rangers and amphibians, in percent.
    pub fn march(self) -> [i64; BRANCHES] {
        [
            [100, 100, 100, 100, 100],
            [115, 130, 140, 100, 90],
            [135, 150, 170, 110, 100],
            [115, 120, 120, 100, 115],
            [130, 140, 160, 100, 125],
        ][self as usize]
    }
    /// Strength of the same branches when they attack, in percent.
    pub fn strength(self) -> [u64; BRANCHES] {
        [
            [100, 100, 100, 100, 100],
            [95, 80, 80, 120, 125],
            [85, 65, 60, 110, 115],
            [100, 85, 70, 120, 90],
            [85, 80, 80, 120, 85],
        ][self as usize]
    }
    /// Time a ferry needs with troops on board, in percent.
    pub fn sailing(self) -> i64 {
        [100, 100, 150, 120, 110][self as usize]
    }
    /// Road intersections ahead that the same branches see. At zero they still see the place
    /// where they stand. Rangers find their way in any weather.
    pub fn sight(self) -> [usize; BRANCHES] {
        match self {
            Self::Clear | Self::Rain => [STANDARD, STANDARD, STANDARD, LOOKOUT, LOOKOUT],
            Self::Storm | Self::Fog | Self::Snow => [0, 0, 0, LOOKOUT, STANDARD],
        }
    }
    /// The best eyes of an army look out for all of it.
    pub fn view(self, army: Army) -> usize {
        army.into_iter()
            .zip(self.sight())
            .filter(|(n, _)| *n > 0)
            .map(|(_, range)| range)
            .max()
            .unwrap_or(0)
    }
    /// The slowest branch sets the pace of a column.
    pub fn pace(self, army: Army) -> i64 {
        army.into_iter()
            .zip(self.march())
            .filter(|(n, _)| *n > 0)
            .map(|(_, pct)| pct)
            .max()
            .unwrap_or(100)
    }
}

/// What shapes the weather of a province besides its position.
struct Terrain {
    seat: Point,
    /// Typical height of the land in meters. Mountains get their snow earlier.
    altitude: f64,
    /// How easily fog forms, from 0 on open coasts to 3 on the Po plain.
    fog: f64,
}
/// Rows follow the order of the provinces on the map.
static TERRAIN: LazyLock<Vec<Terrain>> = LazyLock::new(|| {
    include_str!("../data/climate.csv")
        .lines()
        .skip(1)
        .map(|row| {
            let mut cell = row.split(',');
            let code = cell.next().unwrap();
            let mut number = || cell.next().unwrap().parse().unwrap();
            let (altitude, fog) = (number(), number());
            let mut seat = include_str!("../data/seats.csv")
                .lines()
                .map(|s| s.split(','))
                .find(|s| s.clone().next() == Some(code))
                .unwrap()
                .skip(1)
                .map(|s| s.parse().unwrap());
            Terrain {
                seat: project(seat.next().unwrap(), seat.next().unwrap()),
                altitude,
                fog,
            }
        })
        .collect()
});

fn scramble(mut h: u64) -> u64 {
    h = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}
/// Smooth random field between 0 and 1. It uses sums and products only, which give the same
/// bits on the host and in the browser.
fn noise(seed: u64, at: [f64; 3]) -> f64 {
    let base = at.map(f64::floor);
    let [u, v, w]: [f64; 3] = std::array::from_fn(|k| {
        let t = at[k] - base[k];
        t * t * (3. - 2. * t)
    });
    let corner = |k: usize| {
        let h = (0..3).fold(seed, |h, axis| {
            let step = (k >> axis & 1) as i64;
            scramble(h ^ (base[axis] as i64 + step) as u64)
        });
        (h >> 32) as f64 / u32::MAX as f64
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let face = |k: usize| {
        mix(
            mix(corner(k), corner(k + 1), u),
            mix(corner(k + 2), corner(k + 3), u),
            v,
        )
    };
    mix(face(0), face(4), w)
}
/// 1 in the middle of January and 0 in the middle of July. Campaigns start on 1 January.
pub fn winter(when: i64) -> f64 {
    let day = (when.div_euclid(DAY) - 15).rem_euclid(365) as f64;
    (day - 182.5).abs() / 182.5
}
/// The sky over a point of the map.
fn sky(climate: u32, (x, y): Point, altitude: f64, basin: f64, when: i64) -> Weather {
    if climate == 0 {
        return Weather::Clear;
    }
    let seed = u64::from(climate);
    let when = when.div_euclid(SLOT) * SLOT;
    let days = when as f64 / DAY as f64;
    let (x, y) = (f64::from(x), f64::from(y));
    // Fronts travel a little more than two degrees of latitude a day.
    let front = 0.7 * noise(seed, [(x - days * 230.) / 230., y / 230., days / 2.5])
        + 0.3 * noise(seed ^ 1, [(x - days * 230.) / 90., y / 90., days]);
    let cold = winter(when);
    let hour = when.rem_euclid(DAY) / 60;
    let north = -y / 100.;
    let night = if (9..18).contains(&hour) { 0. } else { 1. };
    let warmth = 23.5 - 0.7 * north - 18. * cold - 0.0065 * altitude - 3. * night
        + 6. * (noise(seed ^ 2, [x / 400., y / 400., days / 5.]) - 0.5);
    let wet = front + 0.03 * cold + altitude * 0.00003;
    if wet > 0.6 {
        return if warmth < 1. {
            Weather::Snow
        } else if wet > 0.73 {
            Weather::Storm
        } else {
            Weather::Rain
        };
    }
    // Fog needs calm air. It thickens before dawn and burns off during the morning.
    let dawn = match hour {
        3..=8 => 0.1,
        0..=2 | 21..=23 => 0.04,
        9..=11 => 0.,
        _ => -0.25,
    };
    let still = noise(seed ^ 3, [x / 160., y / 160., days]);
    if still + dawn + 0.09 * basin + 0.12 * (cold - 0.5) > 0.86 {
        Weather::Fog
    } else {
        Weather::Clear
    }
}

impl Game {
    /// Give a campaign its climate. One that already has weather keeps it.
    pub fn settle_climate(&mut self, seed: u64) {
        if self.climate == 0 {
            self.climate = scramble(seed) as u32 | 1
        }
    }
    /// The weather in a province at a minute of the campaign. Known in advance, so it is also
    /// the forecast.
    pub fn weather(&self, province: usize, when: i64) -> Weather {
        let t = &TERRAIN[province];
        sky(self.climate, t.seat, t.altitude, t.fog, when)
    }
    /// The weather in a local area: the sky of its province, or the one over the open sea.
    pub fn weather_on(&self, w: &World, area: usize, when: i64) -> Weather {
        let a = &w.areas[area];
        if a.ground == crate::areas::Ground::Sea {
            return sky(self.climate, a.center, 0., 0., when);
        }
        self.weather(a.province, when)
    }
    /// Minutes until the weather may change.
    pub fn weather_change(&self) -> i64 {
        SLOT - self.now.rem_euclid(SLOT)
    }
    /// Minutes a column needs for a trip from now on, through the weather it will meet on the
    /// way. With part of the first leg already behind it, the time still covers the whole trip
    /// at the average pace of the rest.
    pub fn journey(&self, w: &World, region: usize, trip: &Trip, army: Army, done: f32) -> i64 {
        let fair = self.march_time(region, self.rules.marching(trip), army);
        let done = f64::from(done);
        if self.climate == 0 || done > 0.999 {
            return fair;
        }
        let total = (*trip.elapsed.last().unwrap()).max(1);
        // Hundredths of a minute keep short legs exact.
        let start = (done * (fair * 100) as f64) as i64;
        let (mut covered, mut spent) = (start, 0);
        for (leg, stops) in trip.elapsed[1..].iter().zip(trip.stops.windows(2)) {
            let end = fair * 100 * leg / total;
            let ferry = w.ferry(stops[0], stops[1]);
            while covered < end {
                let clock = self.now * 100 + spent;
                let sky = self.weather_on(w, stops[1], clock.div_euclid(100));
                let pace = if ferry { sky.sailing() } else { sky.pace(army) };
                let need = ((end - covered) * pace + 99) / 100;
                let slot = SLOT * 100 - clock.rem_euclid(SLOT * 100);
                if need <= slot {
                    covered = end;
                    spent += need
                } else {
                    covered += (slot * 100 / pace).max(1);
                    spent += slot
                }
            }
        }
        ((spent as f64 / 100. / (1. - done)) as i64).max(1)
    }
}

#[test]
fn terrain_follows_the_map() {
    let w = crate::geo::fixture();
    let codes: Vec<_> = include_str!("../data/climate.csv")
        .lines()
        .skip(1)
        .map(|r| r.split(',').next().unwrap())
        .collect();
    assert_eq!(
        codes,
        w.places.iter().map(|p| p.code.as_str()).collect::<Vec<_>>()
    );
    for (t, p) in TERRAIN.iter().zip(&w.places) {
        assert_eq!(t.seat, p.seat)
    }
}
