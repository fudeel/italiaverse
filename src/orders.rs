//! Orders can change after they are given. A marching column halts at the nearest place where it
//! may stand, turns around or takes another road, always from where it is now. Envoys, workers
//! and sieges can be called off.
use crate::{
    camp::count,
    game::{Game, Mission, Order},
    geo::World,
    passage::Travel,
    shipping::Trip,
};
type Outcome = Result<(), String>;

/// A column that set out this recently is still forming up. Calling it off undoes the order.
pub const UNDO_MINUTES: i64 = 30;

/// A new course for a column on the road. The client previews exactly what the host commits.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub trip: Trip,
    pub closed: Vec<usize>,
    /// Backdated so the column keeps its place on the road.
    pub start: i64,
    pub end: i64,
}

impl World {
    /// The trip that follows these neighboring stops.
    fn along(&self, stops: Vec<usize>) -> Trip {
        let mut trip = Trip {
            elapsed: vec![0],
            km: 0,
            stops,
        };
        for leg in trip.stops.windows(2) {
            let road = self.road(leg[0], leg[1]).unwrap();
            trip.km += road.km;
            trip.elapsed
                .push(trip.elapsed.last().unwrap() + road.minutes());
        }
        trip
    }
}
impl Order {
    pub fn progress(&self, now: i64) -> f32 {
        ((now - self.start) as f32 / (self.end - self.start).max(1) as f32).clamp(0., 1.)
    }
    /// The road a column is on: the stop behind, the stop ahead and the fraction between them.
    pub fn leg(&self, now: i64) -> Option<([usize; 2], f32)> {
        let t = self.trip.as_ref()?;
        let (i, f) = t.leg_at(self.progress(now));
        Some(([t.stops[i], t.stops[i + 1]], f))
    }
    pub fn undoable(&self, now: i64) -> bool {
        now - self.start < UNDO_MINUTES
    }
    /// Where an armed march ends, as a local area.
    pub fn target(&self, w: &World) -> usize {
        let last = self.trip.as_ref().and_then(|t| t.stops.last().copied());
        self.junction
            .or(last.filter(|&a| self.kind == Mission::Transfer && w.junction(a)))
            .unwrap_or(w.depot(self.to))
    }
}

impl Game {
    /// Older saves have no order numbers.
    pub fn number_orders(&mut self) {
        for i in 0..self.orders.len() {
            if self.orders[i].id == 0 {
                self.orders[i].id = self.network.key()
            }
        }
    }
    pub fn order(&self, id: u32) -> Option<&Order> {
        self.orders.iter().find(|o| o.id == id)
    }
    fn own_order(&self, id: u32) -> Result<usize, String> {
        self.orders
            .iter()
            .position(|o| o.id == id && o.region == self.region)
            .ok_or_else(|| t!("orders.order_already_complete").into())
    }
    /// Whether troops of a region may stop in a local area, whoever holds it. Only their own
    /// garrisons can be full.
    fn may_stand(&self, w: &World, r: usize, a: usize, men: u32) -> bool {
        w.stop(a)
            && self.shut_by(w, a).is_none_or(|b| b == r)
            && (w.junction(a) || {
                let i = w.areas[a].province;
                self.provinces[i].owner != r || self.room(i) >= men
            })
    }
    /// Continue on a trip whose first leg is the road under the column.
    fn course(&self, w: &World, o: &Order, trip: Trip, closed: Vec<usize>, along: f32) -> Course {
        let done = along * trip.elapsed[1] as f32 / *trip.elapsed.last().unwrap() as f32;
        let time = self.journey(w, o.region, &trip, o.army, done);
        let start = self.now - (done * time as f32) as i64;
        Course {
            trip,
            closed,
            start,
            end: (start + time).max(self.now + 1),
        }
    }
    /// The quickest way from the road to another destination, ahead or back.
    pub fn redirection(&self, w: &World, o: &Order, to: usize, attack: bool) -> Option<Course> {
        let ([behind, ahead], f) = o.leg(self.now)?;
        let p = w.areas[to].province;
        let mut open = self.open_way(w, o.region, to, attack);
        // The way already taken stays open. A harbor ahead may have closed.
        let mut passed = true;
        for &a in &o.trip.as_ref()?.stops {
            passed &= a != ahead;
            open[a] |= passed || w.land(a)
        }
        let ways = [([behind, ahead], f), ([ahead, behind], 1. - f)];
        // Own land and that of friends comes first here too, whether the column turns or not.
        let safe = ways
            .iter()
            .filter(|_| !attack)
            .filter_map(|&([a, b], along)| {
                let mut open = open.clone();
                open[b] = true;
                let rest = self.friendly_way(w, o.region, b, to, &open)?;
                let stops = [vec![a], rest.stops].concat();
                Some(self.course(w, o, w.along(stops), vec![], along))
            });
        if let Some(course) = safe.min_by_key(|c| c.end) {
            return Some(course);
        }
        ways.into_iter()
            .map(|([a, b], along)| {
                let (rest, mut closed) = w.path(b, to, &open);
                let mut stops = [vec![a], rest.stops].concat();
                if attack && self.besieges(w, to, o.region) {
                    // A city attack halts at the first local area of the province.
                    if let Some(k) = stops[1..].iter().position(|&s| w.within(s, p)) {
                        stops.truncate(k + 2)
                    }
                    closed.retain(|x| stops.contains(x));
                }
                self.course(w, o, w.along(stops), closed, along)
            })
            .min_by_key(|c| (!c.closed.is_empty(), c.end))
    }
    /// Where a halted column stops: the nearest intersection or city on its road, else the
    /// nearest garrison with room.
    pub fn halting(&self, w: &World, o: &Order) -> Option<Course> {
        let t = o.trip.as_ref()?;
        let (i, f) = t.leg_at(o.progress(self.now));
        let stand = |&a: &usize| self.may_stand(w, o.region, a, o.men);
        let forward = t.stops[i + 1..]
            .iter()
            .position(stand)
            .map(|k| (t.stops[i..=i + 1 + k].to_vec(), f));
        let back = t.stops[..=i].iter().rposition(stand).map(|k| {
            let stops = t.stops[k..=i + 1].iter().rev().copied().collect();
            (stops, 1. - f)
        });
        let near = [forward, back]
            .into_iter()
            .flatten()
            .map(|(stops, along)| self.course(w, o, w.along(stops), vec![], along))
            .min_by_key(|c| c.end);
        near.or_else(|| {
            (0..self.provinces.len())
                .filter(|&i| self.provinces[i].owner == o.region)
                .map(|i| w.depot(i))
                .filter(stand)
                .filter_map(|a| self.redirection(w, o, a, false))
                .filter(|c| c.closed.is_empty())
                .min_by_key(|c| c.end)
        })
    }
    fn follow(&mut self, w: &World, k: usize, c: Course, to: usize) {
        let o = &mut self.orders[k];
        o.from = w.areas[c.trip.stops[0]].province;
        o.to = w.areas[to].province;
        o.junction = w.junction(to).then_some(to);
        o.start = c.start;
        o.end = c.end;
        o.trip = Some(c.trip);
        // A new order starts a new chain.
        o.then.clear();
        self.orders.sort_by_key(|o| o.end);
    }
    /// Stop a column where it can stand, or call envoys back.
    pub(crate) fn halt(&mut self, w: &World, id: u32) -> Outcome {
        let k = self.own_order(id)?;
        let o = self.orders[k].clone();
        let r = o.region;
        let undo = o.undoable(self.now) && self.returnable(w, &o);
        if !o.kind.armed() || undo {
            self.orders.remove(k);
            if undo {
                let (gold, power) = self.scale.mission_cost(o.kind, o.men);
                let limit = self.trade.gold_limit(r);
                self.regions[r].gold = (self.regions[r].gold + gold).min(limit);
                self.regions[r].power += power;
            }
            if o.kind.armed() {
                let origin = o.trip.as_ref().map_or(w.depot(o.from), |t| t.stops[0]);
                if o.lodged {
                    self.quarter(w, origin, r, o.army)
                } else if w.junction(origin) {
                    self.station(w, origin, r, o.army)
                } else {
                    self.add_army(o.from, o.army)
                }
            }
            let msg = t!("orders.called_off", o.kind.title());
            self.note("flag", msg, Some(o.to));
            return Ok(());
        }
        let Some(c) = self.halting(w, &o) else {
            self.orders.remove(k);
            self.retreat(r, o.from, o.army);
            self.note("flag", t!("orders.troops_sent_home").into(), Some(o.from));
            return Ok(());
        };
        let to = *c.trip.stops.last().unwrap();
        self.orders[k].kind = Mission::Transfer;
        self.orders[k].defender = None;
        self.follow(w, k, c, to);
        let msg = t!("orders.troops_halt_at", w.areas[to].name);
        self.note("shield", msg, Some(w.areas[to].province));
        Ok(())
    }
    /// Whether troops that are still forming up can step back to where they set out.
    fn returnable(&self, w: &World, o: &Order) -> bool {
        if !o.kind.armed() {
            return true;
        }
        let a = o.trip.as_ref().map_or(w.depot(o.from), |t| t.stops[0]);
        o.lodged
            || self.military_owner(w, a) == o.region
            || w.junction(a)
                && count(self.at_node(w, a)) == 0
                && self.diplomacy.at_war(o.region, self.military_owner(w, a))
    }
    /// Send a marching column somewhere else from where it is now.
    pub(crate) fn redirect(
        &mut self,
        w: &World,
        id: u32,
        to: usize,
        attack: bool,
        trespass: bool,
    ) -> Outcome {
        let k = self.own_order(id)?;
        let o = self.orders[k].clone();
        if !o.kind.armed() {
            return Err(t!("orders.only_troops_can_change").into());
        }
        if w.areas
            .get(to)
            .is_none_or(|x| !w.junction(to) && to != w.depot(x.province))
        {
            return Err(t!("orders.choose_road_intersection_or").into());
        }
        let r = o.region;
        let p = w.areas[to].province;
        let victims = self.victims(w, to, r);
        if attack && victims.is_empty() {
            return Err(t!("camp.ownership_changed_review_target").into());
        }
        if o.target(w) == to && (o.kind == Mission::Attack) == attack {
            return Err(t!("orders.already_way_there").into());
        }
        if attack {
            for &b in &victims {
                self.hostility_check(r, b)?
            }
        } else if self.holds_town(w, to) && self.room(p) < o.men {
            return Err(t!("camp.garrison_full").into());
        }
        let c = if attack {
            let after = self.facing(r, &victims);
            after
                .order(id)
                .and_then(|o| after.redirection(w, o, to, attack))
        } else {
            self.redirection(w, &o, to, attack)
        }
        .ok_or(t!("orders.column_cannot_change_course"))?;
        if let Some((_, why)) = self.harbor_block(w, r, &c.trip, &c.closed) {
            return Err(why);
        }
        if !trespass && !c.closed.is_empty() {
            return Err(format!(
                "{} · {}",
                t!("logistics.passage_needed"),
                self.closure(w, &c.closed)
            ));
        }
        // A column already supplied for an attack changes target for free.
        if attack && o.kind != Mission::Attack {
            self.pay(self.scale.mission_cost(Mission::Attack, o.men))?
        }
        self.open_fire(w, if attack { &victims } else { &[] }, &c.closed, p);
        // The declaration can move the order when allies join the war.
        let k = self.own_order(id)?;
        self.orders[k].kind = if attack {
            Mission::Attack
        } else {
            Mission::Transfer
        };
        self.orders[k].defender = victims.first().copied().filter(|_| attack);
        self.follow(w, k, c, to);
        let msg = t!("orders.troops_redirected", w.areas[to].name);
        self.note("swords", msg, Some(p));
        Ok(())
    }
    /// Call all troops at rest to one place. Those without an open road stay where they are.
    pub(crate) fn gather(&mut self, w: &World, to: usize) -> Outcome {
        let r = self.region;
        if to >= w.areas.len() || self.military_owner(w, to) != r {
            return Err(t!("orders.choose_place_you_control").into());
        }
        let garrisons = (0..self.provinces.len())
            .filter(|&i| self.owns(i))
            .map(|i| w.depot(i));
        let posts = self.network.nodes.keys().copied();
        let posts = posts.filter(|&a| w.junction(a) && self.military_owner(w, a) == r);
        let mut sent = 0;
        let all = garrisons.chain(posts).chain(self.lodgings(w, r));
        for a in all.collect::<Vec<_>>() {
            let army = self.troops_of(w, a, r);
            if a != to && count(army) > 0 && self.road_march(w, [a, to], army, false, false).is_ok()
            {
                sent += 1
            }
        }
        if sent == 0 {
            return Err(t!("orders.no_other_troops_can").into());
        }
        let msg = t!("orders.troops_gather_at", w.areas[to].name);
        self.note("flag", msg, Some(w.areas[to].province));
        Ok(())
    }
    /// Lift a siege. The troops march back to the nearest place they hold.
    pub(crate) fn withdraw(&mut self, w: &World, province: usize) -> Outcome {
        let r = self.region;
        let k = self
            .sieges
            .iter()
            .position(|s| s.province == province && s.region == r)
            .ok_or(t!("orders.siege_already_over"))?;
        let s = self.sieges.remove(k);
        let (here, men) = (s.area(), s.men());
        let open = self.open_areas(
            w,
            Travel::Troops {
                region: r,
                target: Some(province),
            },
        );
        let home = (0..self.provinces.len())
            .filter(|&i| self.owns(i) && self.room(i) >= men)
            .map(|i| w.path(here, w.depot(i), &open))
            .filter(|(_, closed)| closed.is_empty())
            .min_by_key(|(t, _)| *t.elapsed.last().unwrap());
        match home {
            Some((trip, _)) => {
                let to = w.areas[*trip.stops.last().unwrap()].province;
                self.column(
                    w,
                    r,
                    [province, to],
                    Mission::Transfer,
                    s.army,
                    Some(trip),
                    None,
                )
            }
            None => self.retreat(r, s.from, s.army),
        }
        let msg = t!("orders.siege_lifted", w.places[province].city());
        self.record_to("flag", msg, Some(province), &[s.defender, r]);
        Ok(())
    }
    /// Workers on the road turn around. They reach home after the time they have been away.
    pub(crate) fn recall(&mut self, from: usize, to: usize, end: i64) -> Outcome {
        let now = self.now;
        let r = self.region;
        let k = self
            .parties
            .iter()
            .position(|p| (p.region, p.from, p.to, p.end) == (r, from, to, end))
            .ok_or(t!("orders.these_workers_have_already"))?;
        if !self.owns(from) || self.worker_room(from) < self.parties[k].amount {
            return Err(t!("orders.no_room_them_at").into());
        }
        let p = &mut self.parties[k];
        let time = p.end - p.start;
        (p.from, p.to) = (to, from);
        p.end = (now + now - p.start).max(now + 1);
        p.start = p.end - time;
        self.note(
            "people",
            t!("orders.workers_called_back").into(),
            Some(from),
        );
        Ok(())
    }
}
