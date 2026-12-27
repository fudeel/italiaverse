//! Deterministic road and ferry itineraries between local areas. The server and the map use the
//! same leg durations.
use crate::{
    areas::Way,
    catalog::some_good,
    economy::{Deal, GOODWILL, Quote, Trade},
    game::{Game, MAX_FUNDS},
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Trip {
    /// Local areas from departure to arrival.
    pub stops: Vec<usize>,
    /// Unscaled minutes from departure at each stop.
    pub elapsed: Vec<i64>,
    pub km: u32,
}
/// While an open route exists, any closed area costs more than every detour.
const TOLL: i64 = 1 << 40;
/// Without one, the suggested corridor weighs each permission against three hours of travel.
const DETOUR: i64 = 180;
impl World {
    /// Fastest road itinerary between two province seats, ignoring passage rights.
    pub fn itinerary(&self, from: usize, to: usize) -> Trip {
        self.path(self.depot(from), self.depot(to), &[]).0
    }
    /// Fastest itinerary through open areas. An empty mask opens every area. Without an open
    /// route, returns a balanced corridor and the closed areas it would need to cross.
    pub fn path(&self, from: usize, to: usize, open: &[bool]) -> (Trip, Vec<usize>) {
        let best = self.search(from, to, open, TOLL);
        if best.1.is_empty() {
            best
        } else {
            self.search(from, to, open, DETOUR)
        }
    }
    /// Fastest itinerary that never leaves these areas, if there is one.
    pub fn path_within(&self, from: usize, to: usize, areas: &[bool]) -> Option<Trip> {
        let (trip, left) = self.search(from, to, areas, TOLL);
        left.is_empty().then_some(trip)
    }
    fn search(&self, from: usize, to: usize, open: &[bool], toll: i64) -> (Trip, Vec<usize>) {
        let closed = |i: usize| !open.is_empty() && !open[i];
        let mut cost = vec![i64::MAX; self.areas.len()];
        let mut previous = vec![from; self.areas.len()];
        cost[from] = 0;
        let mut queue = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((c, i))) = queue.pop() {
            if c != cost[i] {
                continue;
            }
            if i == to {
                break;
            }
            for road in self.areas[i].roads.iter().filter(|r| r.way != Way::Retired) {
                let j = road.to;
                // A closed harbor is no matter of permission. Use one only without another way.
                let toll = match (closed(j), self.land(j)) {
                    (false, _) => 0,
                    (true, true) => toll,
                    (true, false) => TOLL,
                };
                let next = c + road.minutes() + toll;
                if next < cost[j] {
                    cost[j] = next;
                    previous[j] = i;
                    queue.push(Reverse((next, j)));
                }
            }
        }
        let mut stops = vec![to];
        let mut i = to;
        while i != from {
            i = previous[i];
            stops.push(i);
        }
        stops.reverse();
        let mut trip = Trip {
            elapsed: vec![0],
            stops,
            km: 0,
        };
        for leg in trip.stops.windows(2) {
            let road = self.road(leg[0], leg[1]).unwrap();
            trip.km += road.km;
            trip.elapsed
                .push(trip.elapsed.last().unwrap() + road.minutes());
        }
        let blocked = trip.stops.iter().copied().filter(|&a| closed(a)).collect();
        (trip, blocked)
    }
    /// Saved trips must follow existing roads between the two seats.
    pub fn valid_trip(&self, t: &Trip, from: usize, to: usize) -> bool {
        self.valid_road(t, self.depot(from), |a| a == self.depot(to))
    }
    /// Attacks halt in a local area of their target.
    pub fn valid_attack(&self, t: &Trip, from: usize, to: usize) -> bool {
        self.valid_road(t, self.depot(from), |a| self.within(a, to))
    }
    pub fn valid_path(&self, t: &Trip, a: usize, b: usize) -> bool {
        self.valid_road(t, a, |last| last == b)
    }
    pub fn valid_march(&self, t: &Trip, from: usize, to: usize) -> bool {
        t.stops.first().is_some_and(|&a| {
            self.areas.get(a).is_some_and(|x| x.province == from)
                && self.valid_road(t, a, |b| self.within(b, to))
        })
    }
    fn valid_road(&self, t: &Trip, from: usize, end: impl Fn(usize) -> bool) -> bool {
        let mut km = 0;
        t.stops.len() >= 2
            && t.stops.len() == t.elapsed.len()
            && t.stops.iter().all(|&a| a < self.areas.len())
            && t.stops[0] == from
            && end(*t.stops.last().unwrap())
            && t.elapsed[0] == 0
            && t.stops.windows(2).zip(t.elapsed.windows(2)).all(|(a, e)| {
                self.road(a[0], a[1]).is_some_and(|r| {
                    km += r.km;
                    e[1] == e[0] + r.minutes()
                })
            })
            && km == t.km
    }
}
impl Trip {
    /// The first `n` stops of the trip.
    pub fn prefix(&self, w: &World, n: usize) -> Trip {
        let stops = self.stops[..n].to_vec();
        let km = stops
            .windows(2)
            .filter_map(|l| w.road(l[0], l[1]))
            .map(|r| r.km)
            .sum();
        Trip {
            stops,
            elapsed: self.elapsed[..n].to_vec(),
            km,
        }
    }
    pub fn duration(&self, pct: u32) -> i64 {
        (self.elapsed.last().unwrap() * pct as i64 / 100).max(1)
    }
    /// Voyages by sea, each from one shore to another.
    pub fn crossings(&self, w: &World) -> usize {
        let sea: Vec<bool> = self.stops.windows(2).map(|a| w.ferry(a[0], a[1])).collect();
        (0..sea.len())
            .filter(|&i| sea[i] && (i == 0 || !sea[i - 1]))
            .count()
    }
    /// Index of the current leg and the fraction along it at a share of the journey.
    pub fn leg_at(&self, progress: f32) -> (usize, f32) {
        let times = &self.elapsed;
        let t = progress * *times.last().unwrap() as f32;
        let i = times
            .partition_point(|&v| v as f32 <= t)
            .saturating_sub(1)
            .min(times.len() - 2);
        (
            i,
            ((t - times[i] as f32) / (times[i + 1] - times[i]) as f32).clamp(0., 1.),
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Shipment {
    pub id: u32,
    pub deal: Deal,
    pub quote: Quote,
    pub start: i64,
    pub end: i64,
    pub trip: Trip,
    /// Own trucks that are free again once this cargo arrives.
    #[serde(default)]
    pub trucks: u32,
}
impl Shipment {
    pub fn progress(&self, now: i64) -> f32 {
        ((now - self.start) as f32 / (self.end - self.start) as f32).clamp(0., 1.)
    }
    /// Index of the current segment and the fraction along it, measured from the goods origin.
    pub fn segment(&self, now: i64, gold: bool) -> (usize, f32) {
        let progress = self.progress(now);
        self.trip
            .leg_at(if gold { 1. - progress } else { progress })
    }
    pub fn visible(&self, r: usize) -> bool {
        r == self.deal.region || r == self.deal.partner
    }
}
impl Deal {
    pub fn buyer(self) -> usize {
        if self.import {
            self.region
        } else {
            self.partner
        }
    }
    pub fn seller(self) -> usize {
        if self.import {
            self.partner
        } else {
            self.region
        }
    }
}
impl Quote {
    /// Exporters pay expenses from proceeds. Domestic moves incur freight only.
    pub fn proceeds(self, d: Deal) -> i64 {
        if d.domestic() {
            0
        } else if d.import {
            self.value
        } else {
            self.net(d)
        }
    }
    pub fn payment(self, d: Deal) -> i64 {
        if d.import || d.domestic() {
            -self.net(d)
        } else {
            self.value
        }
    }
}
impl Trade {
    pub fn incoming(&self, i: usize) -> [i64; 3] {
        let mut sums = [0; 3];
        for s in &self.shipments {
            if s.deal.endpoints().1 == i {
                sums[s.deal.good] += s.deal.amount
            }
        }
        sums
    }
    pub fn receivable(&self, r: usize) -> i64 {
        self.shipments
            .iter()
            .filter(|s| s.deal.seller() == r)
            .map(|s| s.quote.proceeds(s.deal))
            .sum()
    }
    pub fn gold_limit(&self, r: usize) -> i64 {
        MAX_FUNDS - self.receivable(r)
    }
}
impl Game {
    pub(crate) fn launch(&mut self, w: &World, d: Deal, q: Quote, trip: Trip, trucks: u32) {
        let (from, to) = d.endpoints();
        let end = self.now + trip.duration(self.rules.travel_pct);
        let id = self.trade.next_shipment;
        self.trade.next_shipment += 1;
        self.camps[from].stores[d.good] -= 5 * d.amount;
        let payment = q.payment(d);
        self.regions[d.buyer()].gold -= payment;
        self.trade.today[d.buyer()] -= payment;
        self.trade.shipments.push(Shipment {
            id,
            deal: d,
            quote: q,
            start: self.now,
            end,
            trip,
            trucks,
        });
        self.whisper(
            "truck",
            format!(
                "{} · {} → {}",
                t!("shipping.dispatched", d.amount, some_good(d.good)),
                w.places[from].city(),
                w.places[to].city()
            ),
            Some(from),
            &[d.region, d.partner],
        );
    }

    pub(crate) fn unload(&mut self, w: &World) {
        if !self.trade.shipments.iter().any(|s| s.end <= self.now) {
            return;
        }
        for s in std::mem::take(&mut self.trade.shipments) {
            if s.end > self.now {
                self.trade.shipments.push(s);
                continue;
            }
            let d = s.deal;
            let (src, dst) = d.endpoints();
            let proceeds = s.quote.proceeds(d);
            self.camps[dst].stores[d.good] += 5 * d.amount;
            self.regions[d.seller()].gold += proceeds;
            self.trade.today[d.seller()] += proceeds;
            let mut note = String::new();
            if !d.domestic() {
                note = format!(" · {}", t!("shipping.gold", REGIONS[d.seller()], proceeds));
            }
            if self.provinces[dst].owner != d.buyer() {
                note += &format!(
                    " · {}",
                    t!(
                        "shipping.cargo_seized_by",
                        REGIONS[self.provinces[dst].owner]
                    )
                );
            } else if self.provinces[src].owner == d.seller()
                && self.diplomacy.block(d.region, d.partner).is_none()
                && self.goodwill_available(d)
            {
                for (a, b) in [(d.region, d.partner), (d.partner, d.region)] {
                    self.trade.partners[a] |= 1 << b;
                    self.adjust_opinion(a, b, GOODWILL);
                }
                note += &format!(" · {}", t!("shipping.goodwill", GOODWILL));
            }
            // Count each fulfilled foreign shipment, independently of daily goodwill.
            if !d.domestic()
                && self.provinces[src].owner == d.seller()
                && self.provinces[dst].owner == d.buyer()
            {
                self.victory.delivery(d.region, d.partner, d.amount as u64);
            }
            self.record_event(
                "truck",
                format!(
                    "{} · {} → {}{note}",
                    t!("shipping.delivered", d.amount, some_good(d.good)),
                    w.places[src].city(),
                    w.places[dst].city()
                ),
                Some(dst),
                Some([d.region, d.partner]),
            );
            // Both partners hear of the delivery, and whoever seized it.
            let parties = crate::game::bits(&[d.region, d.partner, self.provinces[dst].owner]);
            self.log[0].to = crate::game::bits(&[d.region, d.partner]);
            self.log[0].only = parties;
        }
    }
}
