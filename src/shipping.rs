//! Deterministic road and ferry itineraries. The server and the map use the same leg durations.
use crate::{
    camp::SUPPLIES,
    economy::{Deal, GOODWILL, Quote, Trade},
    game::{Game, MAX_FUNDS},
    geo::{FERRIES, REGIONS, World, distance},
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Trip {
    pub stops: Vec<usize>,
    /// Unscaled minutes from departure at each stop.
    pub elapsed: Vec<i64>,
    pub km: u32,
}
impl World {
    pub fn ferry(&self, a: usize, b: usize) -> bool {
        let pair = (self.places[a].code.as_str(), self.places[b].code.as_str());
        FERRIES
            .iter()
            .any(|&(u, v)| pair == (u, v) || pair == (v, u))
    }
    fn leg(&self, a: usize, b: usize) -> (u32, i64) {
        let km = (distance(self.places[a].seat, self.places[b].seat) * 1.12)
            .round()
            .max(1.) as u32;
        let minutes = if self.ferry(a, b) {
            45 + 2 * km as i64
        } else {
            10 + km as i64
        };
        (km, minutes)
    }
    pub fn itinerary(&self, from: usize, to: usize) -> Trip {
        let mut cost = vec![i64::MAX; self.places.len()];
        let mut previous = vec![from; self.places.len()];
        cost[from] = 0;
        let mut queue = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((time, i))) = queue.pop() {
            if time != cost[i] {
                continue;
            }
            if i == to {
                break;
            }
            for &j in &self.places[i].neighbors {
                let t = time + self.leg(i, j).1;
                if t < cost[j] {
                    cost[j] = t;
                    previous[j] = i;
                    queue.push(Reverse((t, j)));
                }
            }
        }
        let mut stops = vec![to];
        let mut i = to;
        let mut km = 0;
        while i != from {
            km += self.leg(previous[i], i).0;
            i = previous[i];
            stops.push(i);
        }
        stops.reverse();
        Trip {
            elapsed: stops.iter().map(|&i| cost[i]).collect(),
            stops,
            km,
        }
    }
}
impl Trip {
    pub fn duration(&self, pct: u32) -> i64 {
        (self.elapsed.last().unwrap() * pct as i64 / 100).max(1)
    }
    pub fn crossings(&self, w: &World) -> usize {
        self.stops
            .windows(2)
            .filter(|a| w.ferry(a[0], a[1]))
            .count()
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
}
impl Shipment {
    pub fn progress(&self, now: i64) -> f32 {
        ((now - self.start) as f32 / (self.end - self.start) as f32).clamp(0., 1.)
    }
    /// Index of the current segment and the fraction along it, measured from the goods origin.
    pub fn segment(&self, now: i64, gold: bool) -> (usize, f32) {
        let times = &self.trip.elapsed;
        let progress = self.progress(now);
        let t = if gold { 1. - progress } else { progress } * *times.last().unwrap() as f32;
        let i = times
            .partition_point(|&v| v as f32 <= t)
            .saturating_sub(1)
            .min(times.len() - 2);
        (
            i,
            ((t - times[i] as f32) / (times[i + 1] - times[i]) as f32).clamp(0., 1.),
        )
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
    pub(crate) fn launch(&mut self, w: &World, d: Deal, q: Quote) {
        let (from, to) = d.endpoints();
        let trip = w.itinerary(from, to);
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
        });
        self.record(
            "truck",
            format!(
                "{} {} dispatched · {} → {}",
                d.amount,
                SUPPLIES[d.good],
                w.places[from].city(),
                w.places[to].city()
            ),
            Some(from),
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
                note = format!(" · {} +{proceeds} gold", REGIONS[d.seller()]);
            }
            if self.provinces[dst].owner != d.buyer() {
                note += &format!(" · cargo seized by {}", REGIONS[self.provinces[dst].owner]);
            } else if self.provinces[src].owner == d.seller()
                && self.diplomacy.block(d.region, d.partner).is_none()
                && self.goodwill_available(d)
            {
                for (a, b) in [(d.region, d.partner), (d.partner, d.region)] {
                    self.trade.partners[a] |= 1 << b;
                    self.diplomacy.adjust(a, b, GOODWILL);
                }
                note += " · goodwill +3";
            }
            self.record_event(
                "truck",
                format!(
                    "{} {} delivered · {} → {}{note}",
                    d.amount,
                    SUPPLIES[d.good],
                    w.places[src].city(),
                    w.places[dst].city()
                ),
                Some(dst),
                Some([d.region, d.partner]),
            );
        }
    }
}
