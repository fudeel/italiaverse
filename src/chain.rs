//! Chains of orders. Troops can be told where to go once they have done what they are at now.
//! Every step waits for the one before it, and only then the road, the price and whoever holds
//! the place are looked at. Troops that cannot go on stay where they are, and say why.
use crate::{
    camp::Army,
    game::{Game, Mission, Order},
    geo::World,
    shipping::Trip,
    siege::Siege,
};
use serde::{Deserialize, Serialize};
type Outcome = Result<(), String>;

/// The most steps that can wait behind the order under way.
pub const MAX_STEPS: usize = 6;

/// Where troops go next.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Step {
    /// An intersection or the seat of a province.
    pub to: usize,
    /// Take the place if somebody else holds it by then. Without this the troops only move
    /// there, and nobody starts a war.
    #[serde(default)]
    pub attack: bool,
    /// Cross the closed areas on the way, whatever their owners think of it.
    #[serde(default)]
    pub trespass: bool,
}
/// A step as far as anybody can foresee it: its road and the minute it ends.
#[derive(Clone, Debug)]
pub struct Leg {
    /// Its place in the list.
    pub index: usize,
    pub step: Step,
    pub trip: Trip,
    pub closed: Vec<usize>,
    pub end: i64,
}
/// The world as troops will find it after their last step, if all that they attack falls and
/// nobody else moves. Its clock shows when they are done.
pub struct Outlook {
    pub game: Game,
    pub here: usize,
    pub legs: Vec<Leg>,
}

impl Game {
    /// Troops are done with an order at `here`. The same men leave for their next step.
    pub(crate) fn go_on(
        &mut self,
        w: &World,
        r: usize,
        here: usize,
        army: Army,
        id: u32,
        then: Vec<Step>,
    ) {
        let done = then.iter().take_while(|s| s.to == here).count();
        let Some((&next, rest)) = then[done..].split_first() else {
            return;
        };
        // A full garrison may have sent some of them home.
        let present = self.troops_of(w, here, r);
        let army = std::array::from_fn(|u| army[u].min(present[u]));
        let attack = next.attack && !self.opponents(w, next.to, r).is_empty();
        let seat = std::mem::replace(&mut self.region, r);
        let left = self.road_march(w, [here, next.to], army, attack, next.trespass);
        self.region = seat;
        let place = Some(w.areas[here].province);
        let msg = match left {
            Ok(()) => {
                if let Some(o) = self.orders.iter_mut().max_by_key(|o| o.id) {
                    o.then = rest.to_vec();
                    // The card of the column stays open through the whole chain.
                    if id != 0 {
                        o.id = id
                    }
                }
                t!(
                    "orders.troops_go_on",
                    w.areas[here].name,
                    w.areas[next.to].name
                )
            }
            Err(why) => format!("{} · {why}", t!("orders.troops_stay", w.areas[here].name)),
        };
        self.whisper("flag", msg, place, &[r])
    }
    fn steps_check(&self, w: &World, steps: &[Step]) -> Outcome {
        if steps.len() > MAX_STEPS {
            return Err(t!("orders.no_more_steps", MAX_STEPS));
        }
        if steps.iter().any(|s| !w.stop(s.to)) {
            return Err(t!("orders.choose_road_intersection_or").into());
        }
        Ok(())
    }
    /// The whole list of what a column does after its order. An empty one ends the chain.
    pub(crate) fn chain(&mut self, w: &World, id: u32, steps: Vec<Step>) -> Outcome {
        self.steps_check(w, &steps)?;
        let r = self.region;
        let o = self
            .orders
            .iter_mut()
            .find(|o| o.id == id && o.region == r)
            .ok_or(t!("orders.order_already_complete"))?;
        if !o.kind.armed() || o.trip.is_none() {
            return Err(t!("orders.only_troops_can_change").into());
        }
        let old = std::mem::replace(&mut o.then, steps.clone());
        self.chained(w, &old, &steps);
        Ok(())
    }
    /// The same for the troops that besiege a province.
    pub(crate) fn chain_siege(&mut self, w: &World, province: usize, steps: Vec<Step>) -> Outcome {
        self.steps_check(w, &steps)?;
        let r = self.region;
        let s = self
            .sieges
            .iter_mut()
            .find(|s| s.province == province && s.region == r)
            .ok_or(t!("orders.siege_already_over"))?;
        let old = std::mem::replace(&mut s.then, steps.clone());
        self.chained(w, &old, &steps);
        Ok(())
    }
    fn chained(&mut self, w: &World, old: &[Step], new: &[Step]) {
        let msg = match new.last() {
            Some(s) if new.len() > old.len() => t!("orders.step_added", w.areas[s.to].name),
            _ => t!("orders.step_removed").into(),
        };
        let place = new.last().map(|s| w.areas[s.to].province);
        self.note("flag", msg, place)
    }
    /// What a column finds when it has done everything it was told to.
    pub fn after_order(&self, w: &World, o: &Order) -> Outlook {
        let entry = o.trip.as_ref().and_then(|t| t.stops.last().copied());
        let attack = o.kind == Mission::Attack;
        self.after(w, o.region, o.army, o.end, &o.then, |g| {
            g.settle(w, o.region, o.army, o.target(w), entry, attack)
        })
    }
    /// What besiegers find once the province is theirs and they have gone on from there.
    pub fn after_siege(&self, w: &World, s: &Siege) -> Outlook {
        let to = w.depot(s.province);
        let mut end = s.until.max(self.now);
        // The areas behind the one they are at take as long as they do now.
        let rest = s.path.len() - s.taken;
        let rest = rest - usize::from(!s.fighting);
        end += self.occupying(s.region, end, s.occupation(), rest);
        self.after(w, s.region, s.army, end, &s.then, |g| {
            g.provinces[s.province].owner = s.region;
            to
        })
    }
    fn after(
        &self,
        w: &World,
        r: usize,
        army: Army,
        start: i64,
        then: &[Step],
        first: impl FnOnce(&mut Game) -> usize,
    ) -> Outlook {
        let mut game = self.clone();
        game.region = r;
        game.now = start;
        let mut here = first(&mut game);
        let mut legs = vec![];
        for (index, &step) in then.iter().enumerate() {
            if step.to == here {
                continue;
            }
            let victims = game.victims(w, step.to, r);
            let attack = step.attack && !victims.is_empty();
            let (trip, closed) = game.next_road(w, here, step.to, attack);
            if attack && game.starts_war(r, &victims) {
                game.breach(r)
            }
            game.now += game.journey(w, r, &trip, army, 0.);
            let end = game.now;
            let entry = trip.stops.last().copied();
            here = game.settle(w, r, army, step.to, entry, attack);
            legs.push(Leg {
                index,
                step,
                trip,
                closed,
                end,
            })
        }
        Outlook { game, here, legs }
    }
    /// The road of a step and the areas that stay closed on it. An attack opens the land of
    /// its victim.
    pub fn next_road(&self, w: &World, from: usize, to: usize, attack: bool) -> (Trip, Vec<usize>) {
        let (trip, mut closed) = self.road_route(w, from, to, attack);
        let owner = self.military_owner(w, to);
        if attack && owner != self.region {
            closed.retain(|&a| self.area_owner(w, a) != owner)
        }
        (trip, closed)
    }
    /// Suppose that a place falls to troops who reach it now. The clock moves to the minute it
    /// does, as far as the garrison in sight tells.
    fn settle(
        &mut self,
        w: &World,
        r: usize,
        army: Army,
        to: usize,
        entry: Option<usize>,
        attack: bool,
    ) -> usize {
        let holder = self.military_owner(w, to);
        if !attack || holder == r || self.friends(holder, r) {
            return to;
        }
        let i = w.areas[to].province;
        if w.junction(to) {
            let node = self.network.nodes.entry(to).or_default();
            node.province = i;
            node.army = Army::default();
            node.occupier = Some(r)
        } else {
            let entry = entry.filter(|&a| w.areas[a].province == i).unwrap_or(to);
            self.now += self
                .siege_estimate_at(w, r, entry, army, self.now)
                .unwrap_or(0);
            self.provinces[i].owner = r
        }
        to
    }
    pub(crate) fn check_chains(&self, w: &World) -> Outcome {
        let orders = self.orders.iter().map(|o| &o.then);
        let sieges = self.sieges.iter().map(|s| &s.then);
        if orders
            .chain(sieges)
            .any(|steps| self.steps_check(w, steps).is_err())
        {
            return Err("Invalid chain of orders".into());
        }
        Ok(())
    }
}
impl World {
    /// Whether troops can be sent to a local area: an intersection or the seat of a province.
    pub fn stop(&self, a: usize) -> bool {
        self.areas
            .get(a)
            .is_some_and(|x| self.junction(a) || a == self.depot(x.province))
    }
}
