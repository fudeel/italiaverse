//! Passage rights. Every comune belongs to the government of its province. Troops and cargo
//! cross foreign comuni only where the owner granted passage. Owners answer a request
//! from their opinion of the guest, so the forecast and the reply always agree.
use crate::{
    game::Game,
    geo::{REGIONS, World},
    shipping::Trip,
};
use serde::{Deserialize, Serialize};

pub const PASSAGE_DAYS: i64 = 7;
/// Owners accept when opinion and pact goodwill, less a cost for the comuni, reach this score.
pub const WELCOME: i16 = 0;
pub const PACT_BONUS: i16 = 20;
/// Opinion each started group of `AREA_GROUP` comuni costs.
pub const AREA_PENALTY: i16 = 1;
pub const AREA_GROUP: usize = 4;
/// Enough for every comune of the largest province.
pub const MAX_PASSAGE: usize = 320;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Passage {
    pub area: usize,
    pub owner: usize,
    pub guest: usize,
    /// The midnight when the right lapses.
    pub until: i64,
}

/// Who travels decides which comuni are open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Travel {
    /// Troops of a region. An attack may enter every comune of the province it targets.
    Troops {
        region: usize,
        target: Option<usize>,
    },
    /// Goods cross the comuni of both trading partners and any passage either one holds.
    Cargo { region: usize, partner: usize },
}

/// Influence for a request: six, and one for every eight comuni started.
pub fn request_cost(areas: usize) -> (i64, i64) {
    (0, 6 + areas.div_ceil(8) as i64)
}
/// Opinion a request costs: one for every four comuni started.
pub fn penalty(areas: usize) -> i16 {
    AREA_PENALTY * areas.min(MAX_PASSAGE).div_ceil(AREA_GROUP) as i16
}
pub fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
pub fn municipalities(n: usize) -> String {
    format!(
        "{n} {}",
        if n == 1 {
            "municipality"
        } else {
            "municipalities"
        }
    )
}

impl Game {
    pub fn area_owner(&self, w: &World, area: usize) -> usize {
        self.provinces[w.areas[area].province].owner
    }
    /// A grant holds until it lapses, the province changes hands or relations close.
    pub fn passage_valid(&self, w: &World, p: &Passage) -> bool {
        p.until > self.now
            && p.owner != p.guest
            && p.area < w.areas.len()
            && self.area_owner(w, p.area) == p.owner
            && self.diplomacy.block(p.owner, p.guest).is_none()
    }
    /// When the passage the guest holds through this area lapses.
    pub fn passage_until(&self, w: &World, area: usize, guest: usize) -> Option<i64> {
        self.diplomacy
            .passage
            .iter()
            .find(|p| p.area == area && p.guest == guest && self.passage_valid(w, p))
            .map(|p| p.until)
    }
    pub fn open_areas(&self, w: &World, travel: Travel) -> Vec<bool> {
        let (guests, target) = match travel {
            Travel::Troops { region, target } => ([region, region], target),
            Travel::Cargo { region, partner } => ([region, partner], None),
        };
        let d = &self.diplomacy;
        // Open borders and alliances open a whole land. Troops also cross enemy land at war.
        let welcome: Vec<bool> = (0..20)
            .map(|owner| {
                guests.contains(&owner)
                    || guests.iter().any(|&g| d.open_borders(owner, g))
                    || matches!(travel, Travel::Troops { region, .. } if d.at_war(owner, region))
            })
            .collect();
        let mut open: Vec<bool> = w
            .areas
            .iter()
            .map(|a| Some(a.province) == target || welcome[self.provinces[a.province].owner])
            .collect();
        for p in &self.diplomacy.passage {
            if guests.contains(&p.guest) && self.passage_valid(w, p) {
                open[p.area] = true
            }
        }
        open
    }
    /// Best road itinerary between two province seats and the closed comuni it still needs.
    pub fn route(&self, w: &World, from: usize, to: usize, travel: Travel) -> (Trip, Vec<usize>) {
        w.path(w.depot(from), w.depot(to), &self.open_areas(w, travel))
    }
    pub fn passable(
        &self,
        w: &World,
        from: usize,
        to: usize,
        travel: Travel,
    ) -> Result<Trip, String> {
        let (trip, closed) = self.route(w, from, to, travel);
        if closed.is_empty() {
            Ok(trip)
        } else {
            Err(format!("No permitted route · {}", self.closure(w, &closed)))
        }
    }
    /// Closed comuni grouped by the government that can open them, in route order.
    pub fn closed_by_owner(&self, w: &World, closed: &[usize]) -> Vec<(usize, Vec<usize>)> {
        let mut groups: Vec<(usize, Vec<usize>)> = vec![];
        for &a in closed {
            let owner = self.area_owner(w, a);
            match groups.iter_mut().find(|g| g.0 == owner) {
                Some(group) => group.1.push(a),
                None => groups.push((owner, vec![a])),
            }
        }
        groups
    }
    pub fn closure(&self, w: &World, closed: &[usize]) -> String {
        self.closed_by_owner(w, closed)
            .iter()
            .map(|(owner, areas)| {
                format!(
                    "passage needed from {} for {}",
                    REGIONS[*owner],
                    municipalities(areas.len())
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    /// Provinces the garrison of `from` can reach now: friendly seats and attack targets.
    pub fn reachable(&self, w: &World, from: usize) -> Vec<bool> {
        let r = self.provinces[from].owner;
        let open = self.open_areas(
            w,
            Travel::Troops {
                region: r,
                target: None,
            },
        );
        let mut seen = vec![false; w.areas.len()];
        let mut queue = vec![w.depot(from)];
        seen[w.depot(from)] = true;
        let mut out = vec![false; self.provinces.len()];
        while let Some(a) = queue.pop() {
            for road in &w.areas[a].roads {
                let b = road.to;
                let p = w.areas[b].province;
                // An attack may enter any province that borders a reachable comune.
                if self.provinces[p].owner != r {
                    out[p] = true
                }
                if open[b] && !seen[b] {
                    seen[b] = true;
                    queue.push(b)
                }
            }
        }
        for (i, p) in w.places.iter().enumerate() {
            if self.provinces[i].owner == r && seen[p.areas[0]] {
                out[i] = true
            }
        }
        out[from] = false;
        out
    }
    /// The owner's reply: opinion of the guest, pact goodwill, less a cost for every comune.
    pub fn passage_score(&self, owner: usize, guest: usize, areas: usize) -> i16 {
        let d = &self.diplomacy;
        d.opinion[owner][guest]
            + if d.pact(owner, guest) { PACT_BONUS } else { 0 }
            + self.mods(guest).goodwill
            - penalty(areas)
    }
    pub fn passage_check(&self, w: &World, owner: usize, areas: &[usize]) -> Result<(), String> {
        let guest = self.region;
        if owner >= 20 || owner == guest || !self.active_region(owner) {
            return Err("Choose another active government".into());
        }
        if areas.is_empty() || areas.len() > MAX_PASSAGE {
            return Err(format!("Request 1 to {MAX_PASSAGE} municipalities"));
        }
        if areas.iter().enumerate().any(|(i, &a)| {
            a >= w.areas.len() || areas[..i].contains(&a) || self.area_owner(w, a) != owner
        }) {
            return Err("Choose municipalities held by that government".into());
        }
        if areas
            .iter()
            .any(|&a| self.passage_until(w, a, guest).is_some())
        {
            return Err("Passage already granted".into());
        }
        if let Some(reason) = self.diplomacy.block(owner, guest) {
            return Err(format!("{reason}. Improve relations first"));
        }
        let next = self.diplomacy.requests[guest][owner];
        if next > self.now {
            return Err(format!(
                "They will hear a new request in {}h",
                (next - self.now + 59) / 60
            ));
        }
        if self.regions[guest].power < request_cost(areas.len()).1 {
            return Err("Not enough influence".into());
        }
        if self.human(owner) && self.diplomacy.pending(guest, owner).is_some() {
            return Err("Wait for their answer to your last proposal".into());
        }
        Ok(())
    }
    pub(crate) fn request_passage(
        &mut self,
        w: &World,
        owner: usize,
        areas: Vec<usize>,
    ) -> Result<(), String> {
        self.passage_check(w, owner, &areas)?;
        let guest = self.region;
        let n = areas.len();
        self.pay(request_cost(n))?;
        let place = Some(w.areas[areas[0]].province);
        let what = municipalities(n);
        if self.human(owner) {
            // A player answers the request like any other proposal.
            let offer = crate::treaty::Offer {
                to: owner,
                passage: areas,
                ..Default::default()
            };
            return self.propose(w, offer);
        }
        if self.passage_score(owner, guest, n) >= WELCOME {
            let until = (self.now / 1440 + 1 + PASSAGE_DAYS) * 1440;
            let d = &mut self.diplomacy;
            d.passage
                .retain(|p| p.guest != guest || !areas.contains(&p.area));
            for area in areas {
                d.passage.push(Passage {
                    area,
                    owner,
                    guest,
                    until,
                })
            }
            self.record_to(
                "branch",
                format!(
                    "{} granted {} passage through {what} for {PASSAGE_DAYS} days",
                    REGIONS[owner], REGIONS[guest]
                ),
                place,
                &[guest],
            );
        } else {
            self.diplomacy.requests[guest][owner] = self.now + 1440;
            self.whisper(
                "branch",
                format!(
                    "{} refused {} passage through {what} · their opinion {:+}",
                    REGIONS[owner], REGIONS[guest], self.diplomacy.opinion[owner][guest]
                ),
                place,
                &[guest],
            );
        }
        Ok(())
    }
    /// Relations that close trade also close the roads. Report each pair once.
    pub(crate) fn close_hostile_passage(&mut self) {
        let d = &self.diplomacy;
        let mut ended: Vec<(usize, usize)> = vec![];
        let kept = d
            .passage
            .iter()
            .copied()
            .filter(|p| {
                let open = d.block(p.owner, p.guest).is_none();
                if !open && !ended.contains(&(p.owner, p.guest)) {
                    ended.push((p.owner, p.guest))
                }
                open
            })
            .collect();
        self.diplomacy.passage = kept;
        for (owner, guest) in ended {
            self.record_to(
                "branch",
                format!("{} closed its roads to {}", REGIONS[owner], REGIONS[guest]),
                None,
                &[guest],
            )
        }
    }
    /// Drop lapsed and captured grants at midnight.
    pub(crate) fn review_passage(&mut self, w: &World) {
        let mut ended: Vec<(usize, usize)> = vec![];
        for p in std::mem::take(&mut self.diplomacy.passage) {
            if self.passage_valid(w, &p) {
                self.diplomacy.passage.push(p)
            } else if !ended.contains(&(p.owner, p.guest)) {
                ended.push((p.owner, p.guest))
            }
        }
        for (owner, guest) in ended {
            self.record(
                "branch",
                format!(
                    "Passage through {} for {} ended",
                    REGIONS[owner], REGIONS[guest]
                ),
                None,
            )
        }
    }
    pub(crate) fn check_routes(&self, w: &World) -> Result<(), String> {
        let d = &self.diplomacy;
        let n = self.provinces.len();
        if d.passage.iter().enumerate().any(|(i, p)| {
            p.area >= w.areas.len()
                || p.owner >= 20
                || p.guest >= 20
                || p.owner == p.guest
                || d.passage[..i]
                    .iter()
                    .any(|q| q.area == p.area && q.guest == p.guest)
        }) || d.requests.iter().flatten().any(|&t| t < 0)
            || self.orders.iter().any(|o| {
                o.from >= n
                    || o.to >= n
                    || o.region >= 20
                    || o.trip.as_ref().is_some_and(|t| {
                        !if o.kind == crate::game::Mission::Attack {
                            w.valid_attack(t, o.from, o.to)
                        } else {
                            w.valid_trip(t, o.from, o.to)
                        }
                    })
            })
        {
            return Err("Invalid passage rights or march route".into());
        }
        Ok(())
    }
}
