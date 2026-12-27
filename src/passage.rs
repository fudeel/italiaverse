//! Passage rights. Every local area belongs to the government of its province. Troops and
//! cargo cross foreign areas only where the owner granted passage. Owners answer a request
//! from their opinion of the guest, so the forecast and the reply always agree.
use crate::{
    areas::{Ground, Way},
    game::Game,
    geo::{REGIONS, World},
    shipping::Trip,
};
use serde::{Deserialize, Serialize};

pub const PASSAGE_DAYS: i64 = 7;
/// Owners accept when opinion and pact goodwill, less the area cost, reach this score.
pub const WELCOME: i16 = 0;
pub const PACT_BONUS: i16 = 20;
pub const AREA_PENALTY: i16 = 3;
pub const MAX_PASSAGE: usize = 24;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Passage {
    pub area: usize,
    pub owner: usize,
    pub guest: usize,
    /// The midnight when the right lapses.
    pub until: i64,
}

/// Who travels decides which local areas are open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Travel {
    /// Troops of a region. An attack may enter every area of the province it targets.
    Troops {
        region: usize,
        target: Option<usize>,
    },
    /// Goods cross the areas of both trading partners and any passage either one holds.
    Cargo { region: usize, partner: usize },
}

pub fn request_cost(areas: usize) -> (i64, i64) {
    (0, 6 + 2 * areas as i64)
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
        // Open borders and alliances open a whole land. Troops also cross enemy land at war. A
        // neutral country opens its roads to everybody or to nobody.
        let welcome: Vec<bool> = (0..20)
            .map(|owner| {
                guests.contains(&owner)
                    || self.neutral(owner).map_or_else(
                        || {
                            guests.iter().any(|&g| self.partners(g, owner))
                                || guests.iter().any(|&g| d.open_borders(owner, g))
                                || matches!(travel, Travel::Troops { region, .. } if d.at_war(owner, region))
                        },
                        |n| n.open,
                    )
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
        // Nobody owns the open sea. Goods come ashore wherever they may enter the city. Troops
        // need a port, or a hostile shore without one.
        for (a, area) in w.areas.iter().enumerate() {
            open[a] = match (area.ground, travel) {
                (Ground::Land, _) => continue,
                (Ground::Sea, _) => true,
                (_, Travel::Cargo { .. }) => open[w.depot(area.province)],
                (_, Travel::Troops { region, .. }) => {
                    let i = area.province;
                    self.may_board(region, i)
                        || target == Some(i)
                            && self.provinces[i].owner != region
                            && !self.has_port(i)
                }
            }
        }
        open
    }
    /// The way of troops who move to their own people or to friends. It stays on the land of both,
    /// and at sea between their ports, however long that takes. None if no road there leads to it.
    pub(crate) fn friendly_way(
        &self,
        w: &World,
        r: usize,
        from: usize,
        to: usize,
        open: &[bool],
    ) -> Option<Trip> {
        let friendly = |owner: usize| owner == r || self.friends(owner, r);
        if !friendly(self.area_owner(w, to)) && !friendly(self.military_owner(w, to)) {
            return None;
        }
        let land = |a: usize| {
            [from, to].contains(&a)
                || w.ground(a) == Ground::Sea
                || friendly(self.military_owner(w, a))
        };
        let areas: Vec<bool> = (0..open.len()).map(|a| open[a] && land(a)).collect();
        w.path_within(from, to, &areas)
    }
    /// Best road itinerary between two province seats and the closed areas it still needs.
    pub fn route(&self, w: &World, from: usize, to: usize, travel: Travel) -> (Trip, Vec<usize>) {
        let (a, b, open) = (w.depot(from), w.depot(to), self.open_areas(w, travel));
        if let Travel::Troops {
            region,
            target: None,
        } = travel
            && let Some(trip) = self.friendly_way(w, region, a, b, &open)
        {
            return (trip, vec![]);
        }
        w.path(a, b, &open)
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
            let sea = match travel {
                Travel::Troops { region, .. } => self.harbor_block(w, region, &trip, &closed),
                Travel::Cargo { .. } => self.neutral_block(w, &closed),
            };
            Err(sea.map_or_else(
                || {
                    format!(
                        "{} · {}",
                        t!("camp.no_permitted_route"),
                        self.closure(w, &closed)
                    )
                },
                |(_, why)| why,
            ))
        }
    }
    /// Closed areas grouped by the government that can open them, in route order. Harbors follow
    /// their city and need no passage of their own.
    pub fn closed_by_owner(&self, w: &World, closed: &[usize]) -> Vec<(usize, Vec<usize>)> {
        let mut groups: Vec<(usize, Vec<usize>)> = vec![];
        for &a in closed.iter().filter(|&&a| w.land(a)) {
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
                t!(
                    "passage.passage_needed_from",
                    REGIONS[*owner],
                    t!("count.local_areas", areas.len())
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    /// Provinces the player's troops in `from` can reach now: friendly seats and attack targets.
    pub fn reachable(&self, w: &World, from: usize) -> Vec<bool> {
        let r = self.region;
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
            for road in w.areas[a].roads.iter().filter(|x| x.way != Way::Retired) {
                let b = road.to;
                let p = w.areas[b].province;
                // An attack may enter any province that borders a reachable area, and land at any
                // harbor without a port.
                if self.provinces[p].owner != r
                    && (w.land(b) || w.harbor_of(b).is_some() && !self.has_port(p))
                {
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
    /// The owner's reply: opinion of the guest, pact goodwill, less a cost for every area.
    pub fn passage_score(&self, owner: usize, guest: usize, areas: usize) -> i16 {
        let d = &self.diplomacy;
        d.opinion[owner][guest]
            + if d.pact(owner, guest) { PACT_BONUS } else { 0 }
            + self.mods(guest).goodwill
            - AREA_PENALTY * areas.min(MAX_PASSAGE) as i16
    }
    pub fn passage_check(&self, w: &World, owner: usize, areas: &[usize]) -> Result<(), String> {
        let guest = self.region;
        if owner >= 20 || owner == guest || !self.active_region(owner) {
            return Err(t!("diplomacy.choose_another_active_government").into());
        }
        if self.neutral(owner).is_some() {
            return Err(t!("neutrality.roads_same_for_all", REGIONS[owner]));
        }
        if areas.is_empty() || areas.len() > MAX_PASSAGE {
            return Err(t!("passage.request_1_local_areas", MAX_PASSAGE));
        }
        if areas.iter().enumerate().any(|(i, &a)| {
            a >= w.areas.len()
                || !w.land(a)
                || areas[..i].contains(&a)
                || self.area_owner(w, a) != owner
        }) {
            return Err(t!("passage.choose_local_areas_held").into());
        }
        if areas
            .iter()
            .any(|&a| self.passage_until(w, a, guest).is_some())
        {
            return Err(t!("passage.passage_already_granted").into());
        }
        if let Some(reason) = self.diplomacy.block(owner, guest) {
            return Err(t!("passage.improve_relations_first", reason));
        }
        let next = self.diplomacy.requests[guest][owner];
        if next > self.now {
            return Err(t!(
                "passage.they_will_hear_new",
                (next - self.now + 59) / 60
            ));
        }
        if self.regions[guest].power < request_cost(areas.len()).1 {
            return Err(t!("game.not_enough_influence").into());
        }
        if self.human(owner) && self.diplomacy.pending(guest, owner).is_some() {
            return Err(t!("passage.wait_their_answer_last").into());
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
        let what = t!("count.local_areas", n);
        if self.human(owner) {
            // A player answers the request like any other proposal. Its price is the influence.
            let offer = crate::treaty::Offer {
                to: owner,
                passage: areas,
                ..Default::default()
            };
            self.offer_check(w, guest, &offer)?;
            return self.submit(w, offer);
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
                t!(
                    "passage.granted_passage_through_days",
                    REGIONS[owner],
                    REGIONS[guest],
                    what,
                    PASSAGE_DAYS
                ),
                place,
                &[guest],
            );
        } else {
            self.diplomacy.requests[guest][owner] = self.now + 1440;
            self.whisper(
                "branch",
                format!(
                    "{} · {}",
                    t!(
                        "passage.refused_passage_through",
                        REGIONS[owner],
                        REGIONS[guest],
                        what
                    ),
                    t!(
                        "diplomacy.their_opinion",
                        format_args!("{:+}", self.diplomacy.opinion[owner][guest])
                    )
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
                t!("passage.closed_its_roads", REGIONS[owner], REGIONS[guest]),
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
                t!(
                    "passage.passage_through_ended",
                    REGIONS[owner],
                    REGIONS[guest]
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
                || !w.land(p.area)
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
                    || o.junction.is_some_and(|a| {
                        !w.junction(a)
                            || !o.kind.armed()
                            || o.trip.as_ref().and_then(|t| t.stops.last()) != Some(&a)
                    })
                    || o.trip
                        .as_ref()
                        .is_some_and(|t| !w.valid_march(t, o.from, o.to))
            })
        {
            return Err("Invalid passage rights or march route".into());
        }
        Ok(())
    }
}
