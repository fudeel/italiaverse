//! Conquest takes time. An attack halts in the first local area of its target province and
//! fights the garrison there. Once no defender is left, it occupies one area after another
//! along the road to the seat, six hours each. Everything takes twice as long in a capital, less
//! time for an attacker the people like and more for one they do not. The
//! province changes hands when its seat falls. Defenders who arrive meanwhile stop the
//! occupation until a new battle is won. Only soldiers on foot occupy land: vehicles alone can
//! beat the garrison, but then they hold their ground until infantry or rangers join them.
use crate::{
    camp::{Army, count, humans, resize},
    game::{Game, MAX_MEN, Order, number},
    geo::{REGIONS, World},
    passage::Travel,
    peace::MORE_PCT,
    shipping::Trip,
};
use serde::{Deserialize, Serialize};

/// Minutes to occupy an undefended local area.
pub const AREA_MINUTES: i64 = 6 * 60;
/// A battle lasts two hours plus half an hour per 20 strength of the weaker side.
pub const FIGHT_MINUTES: i64 = 120;
pub const FIGHT_LIMIT: i64 = 12 * 60;

pub fn fight_minutes(attack: u32, defense: u32, scale: crate::game::Scale) -> i64 {
    let step = if scale == crate::game::Scale::Units {
        20
    } else {
        1000
    };
    (FIGHT_MINUTES + attack.min(defense) as i64 * 30 / step).min(FIGHT_LIMIT)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Siege {
    /// The attacking government.
    pub region: usize,
    /// The government it fights now. A change of owner provokes a new reaction.
    pub defender: usize,
    pub province: usize,
    /// Where the first column set out.
    pub from: usize,
    #[serde(deserialize_with = "crate::camp::roll_call")]
    pub army: Army,
    /// Local areas from the border to the seat. The first `taken` are occupied.
    pub path: Vec<usize>,
    pub taken: usize,
    /// A battle with the garrison is under way. Otherwise `path[taken]` is being occupied.
    pub fighting: bool,
    /// Capture the local resistance on arrival. Later damage cannot shorten this siege.
    #[serde(default = "normal_duration")]
    pub duration_pct: i64,
    pub since: i64,
    pub until: i64,
    /// The number of the order that opened it. The troops keep it when they go on.
    #[serde(default)]
    pub id: u32,
    /// Where the troops go once the province is theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<crate::chain::Step>,
}
fn normal_duration() -> i64 {
    100
}
fn adjusted(minutes: i64, pct: i64) -> i64 {
    ((minutes * pct + 99) / 100).max(1)
}
impl Siege {
    /// The local area being fought over or occupied.
    pub fn area(&self) -> usize {
        self.path[self.taken]
    }
    pub fn men(&self) -> u32 {
        count(self.army)
    }
    /// Minutes this siege needs to occupy one undefended local area.
    pub fn occupation(&self) -> i64 {
        adjusted(crate::catalog::CONQUEST.area_minutes, self.duration_pct)
    }
    /// Vehicles alone hold their ground once no defender is left. They cannot occupy it.
    pub fn waiting(&self) -> bool {
        !self.fighting && humans(self.army) == 0
    }
    /// Share of the current battle or occupation already done.
    pub fn progress(&self, now: i64) -> f32 {
        if self.waiting() {
            return 0.;
        }
        ((now - self.since) as f32 / (self.until - self.since).max(1) as f32).clamp(0., 1.)
    }
}

impl World {
    /// Areas an invasion occupies, from where it crossed the border to the seat. Every
    /// province forms one road network, so the road never leaves the province.
    pub fn invasion(&self, entry: usize) -> Vec<usize> {
        let p = self.areas[entry].province;
        let open: Vec<bool> = (0..self.areas.len()).map(|a| self.within(a, p)).collect();
        self.path(entry, self.depot(p), &open).0.stops
    }
    /// The march up to the first local area of the target province.
    pub fn border(&self, trip: &Trip, to: usize) -> Trip {
        match trip.stops.iter().position(|&a| self.within(a, to)) {
            Some(k) => trip.prefix(self, k + 1),
            None => trip.clone(),
        }
    }
}

impl Game {
    /// Road and closed areas of a march. An attack halts in the first area of its target.
    pub fn march_route(
        &self,
        w: &World,
        from: usize,
        to: usize,
        travel: Travel,
    ) -> (Trip, Vec<usize>) {
        let (trip, mut closed) = self.route(w, from, to, travel);
        match travel {
            Travel::Troops {
                target: Some(t), ..
            } if t == to => {
                let border = w.border(&trip, to);
                closed.retain(|a| border.stops.contains(a));
                (border, closed)
            }
            _ => (trip, closed),
        }
    }
    /// Minutes from crossing the border to the fall of the seat if nobody reinforces either
    /// side, or None when the battle would be lost.
    pub fn siege_estimate(
        &self,
        w: &World,
        region: usize,
        entry: usize,
        army: Army,
    ) -> Option<i64> {
        self.siege_estimate_at(w, region, entry, army, self.now)
    }
    /// The same for a column that arrives at `when`. Vehicles alone never take the seat.
    pub fn siege_estimate_at(
        &self,
        w: &World,
        region: usize,
        entry: usize,
        army: Army,
        when: i64,
    ) -> Option<i64> {
        if humans(army) == 0 {
            return None;
        }
        let to = w.areas[entry].province;
        let pct = self.conquest_pct(to, region);
        let fight = if self.defended(to, region) {
            let b = self.battle_at(region, to, army, when);
            if !b.won() {
                return None;
            }
            adjusted(fight_minutes(b.attack, b.defense, self.scale), pct)
        } else {
            0
        };
        let area = adjusted(crate::catalog::CONQUEST.area_minutes, pct);
        let fight = self.delayed(region, when, fight, MORE_PCT);
        let areas = w.invasion(entry).len();
        Some(fight + self.occupying(region, when + fight, area, areas))
    }
    /// Minutes to occupy some areas one after another from a moment on.
    pub(crate) fn occupying(&self, region: usize, when: i64, area: i64, areas: usize) -> i64 {
        (0..areas).fold(0, |spent, _| {
            spent + self.delayed(region, when + spent, area, MORE_PCT)
        })
    }
    /// The siege a government lays to a province, if any.
    pub fn siege(&self, province: usize, region: usize) -> Option<&Siege> {
        self.sieges
            .iter()
            .find(|s| s.province == province && s.region == region)
    }
    /// The next stage: a battle while the garrison holds, otherwise the next occupation.
    fn schedule(&self, s: &mut Siege) {
        s.since = self.now;
        s.fighting = self.defended(s.province, s.region);
        if s.waiting() {
            s.until = self.now;
            return;
        }
        let time = if s.fighting {
            let b = self.battle(s.region, s.province, s.army);
            adjusted(
                fight_minutes(b.attack, b.defense, self.scale),
                s.duration_pct,
            )
        } else {
            s.occupation()
        };
        s.until = self.now + self.delayed(s.region, self.now, time, MORE_PCT);
    }
    /// Combat or occupation hurts the province and the name of the attacker once per battle.
    fn scar(&mut self, province: usize, attacker: usize) {
        let p = &mut self.provinces[province];
        let points = &mut p.influence[attacker];
        *points = points.saturating_sub(crate::reputation::WAR_COST);
        p.happiness = p.happiness.saturating_sub(15);
        p.wealth = p.wealth.saturating_sub(8);
    }
    /// An attack reaches its target. A second column of the same government joins the siege.
    pub(crate) fn invade(&mut self, w: &World, o: Order) {
        let to = o.to;
        let name = w.places[to].city();
        if let Some(k) = self
            .sieges
            .iter()
            .position(|s| s.province == to && s.region == o.region)
        {
            let mut s = self.sieges[k].clone();
            let idle = s.waiting();
            for (v, n) in s.army.iter_mut().zip(o.army) {
                *v += n
            }
            if count(s.army) > MAX_MEN {
                s.army = resize(s.army, MAX_MEN)
            }
            if s.then.is_empty() {
                s.then = o.then
            }
            // The first soldiers on foot begin the occupation the vehicles were waiting for.
            if idle {
                self.schedule(&mut s)
            }
            self.sieges[k] = s;
            let msg = t!("siege.troops_joined_siege", number(o.men as i64), name);
            return self.record("swords", msg, Some(to));
        }
        // Marches sent before version 7 reach the seat itself.
        let entry = o
            .trip
            .as_ref()
            .and_then(|t| t.stops.last().copied())
            .filter(|&a| w.areas[a].province == to)
            .unwrap_or(w.depot(to));
        let mut s = Siege {
            region: o.region,
            defender: self.provinces[to].owner,
            province: to,
            from: o.from,
            army: o.army,
            path: w.invasion(entry),
            taken: 0,
            fighting: false,
            duration_pct: self.conquest_pct(to, o.region),
            since: self.now,
            until: self.now,
            id: o.id,
            then: o.then,
        };
        // Friends of the garrison who are there fight beside it.
        self.rouse(w, w.depot(to), s.region);
        self.schedule(&mut s);
        let defender = s.defender;
        let msg = if s.fighting {
            format!(
                "{} · {}",
                t!("siege.battle", name),
                t!(
                    "siege.attack_defenders",
                    REGIONS[s.region],
                    number(self.defenders(to, s.region) as i64)
                )
            )
        } else if s.waiting() {
            self.scar(to, s.region);
            format!(
                "{} · {}",
                t!("siege.vehicles_reached_undefended", REGIONS[s.region], name),
                t!("siege.only_troops_foot_can")
            )
        } else {
            self.scar(to, s.region);
            format!(
                "{} · {}",
                t!("siege.entered_undefended", REGIONS[s.region], name),
                t!("siege.occupy", t!("count.areas", s.path.len()))
            )
        };
        let attacker = s.region;
        self.sieges.push(s);
        self.record_to("swords", msg, Some(to), &[defender, attacker]);
    }
    /// Defenders who reach a province under occupation stop it: the battle resumes now.
    pub(crate) fn contest(&mut self, w: &World) {
        for k in 0..self.sieges.len() {
            let (i, r) = (self.sieges[k].province, self.sieges[k].region);
            let owner = self.provinces[i].owner;
            if owner == self.sieges[k].defender {
                self.rouse(w, w.depot(i), r)
            }
            let s = &self.sieges[k];
            if !s.fighting && owner != r && self.defended(i, r) {
                let mut s = s.clone();
                self.schedule(&mut s);
                let msg = format!(
                    "{} · {}",
                    t!("siege.defenders_reached", w.places[s.province].city()),
                    t!("siege.battle_resumes")
                );
                self.record("swords", msg, Some(s.province));
                self.sieges[k] = s;
            }
        }
    }
    /// Resolve every battle and occupation due now, earliest first.
    pub(crate) fn siege_events(&mut self, w: &World) {
        while let Some(k) = (0..self.sieges.len())
            .filter(|&k| self.due(&self.sieges[k]))
            .min_by_key(|&k| (self.sieges[k].until, k))
        {
            let s = self.sieges.remove(k);
            if let Some(s) = self.siege_step(w, s) {
                self.sieges.insert(k, s)
            }
        }
    }
    /// Vehicles without infantry wait until the province changes hands.
    fn due(&self, s: &Siege) -> bool {
        if s.waiting() {
            self.provinces[s.province].owner != s.defender
        } else {
            s.until <= self.now
        }
    }
    fn siege_step(&mut self, w: &World, mut s: Siege) -> Option<Siege> {
        let to = s.province;
        let name = w.places[to].city();
        let owner = self.provinces[to].owner;
        if owner == s.region {
            self.add_army(to, s.army);
            let msg = t!(
                "siege.besiegers_joined_garrison",
                number(s.men() as i64),
                name
            );
            self.record("flag", msg, Some(to));
            self.go_on(w, s.region, w.depot(to), s.army, s.id, s.then);
            return None;
        }
        if owner != s.defender {
            // A friend was faster. The troops join him in the city.
            if self.friends(s.region, owner) {
                self.quarter(w, w.depot(to), s.region, s.army);
                let msg = t!(
                    "guests.besiegers_joined_friends",
                    number(s.men() as i64),
                    REGIONS[owner],
                    name
                );
                self.record_to("flag", msg, Some(to), &[s.region, owner]);
                self.go_on(w, s.region, w.depot(to), s.army, s.id, s.then);
                return None;
            }
            // A new owner protected by a truce or a treaty ends the siege.
            if let Err(why) = self.hostility_check(s.region, owner) {
                self.retreat(s.region, s.from, s.army);
                let msg = format!("{} · {why}", t!("orders.siege_lifted", name));
                self.record_to("flag", msg, Some(to), &[s.region]);
                return None;
            }
            self.aggression(w, s.region, Some(owner), &[], to);
            s.defender = owner;
        }
        if s.fighting {
            let result = self.battle_at(s.region, to, s.army, s.since);
            self.scar(to, s.region);
            if !result.won() {
                self.spend_guests(w, w.depot(to), s.region, |army| result.held(army));
                self.set_army(to, result.survivors);
                self.war_score(owner, s.region, crate::treaty::BATTLE_SCORE);
                let msg = t!("siege.repelled_attack", name);
                self.record_to("swords", msg, Some(to), &[owner, s.region]);
                return None;
            }
            self.spend_guests(w, w.depot(to), s.region, |_| Army::default());
            self.set_army(to, Army::default());
            s.army = result.survivors;
            self.war_score(s.region, owner, crate::treaty::BATTLE_SCORE);
            let mut msg = format!(
                "{} · {}",
                t!("siege.won_battle", REGIONS[s.region], name),
                t!("siege.troops_left", number(s.men() as i64))
            );
            if humans(s.army) == 0 {
                msg += &format!(" · {}", t!("siege.only_troops_foot_can"))
            }
            self.record_to("swords", msg, Some(to), &[owner, s.region]);
            self.schedule(&mut s);
            return Some(s);
        }
        if self.defended(to, s.region) || s.waiting() {
            self.schedule(&mut s);
            return Some(s);
        }
        s.taken += 1;
        if s.taken < s.path.len() {
            let msg = format!(
                "{} · {}",
                t!(
                    "siege.occupied",
                    REGIONS[s.region],
                    w.areas[s.path[s.taken - 1]].name
                ),
                t!("siege.areas", s.taken, s.path.len(), name)
            );
            self.record("flag", msg, Some(to));
            self.schedule(&mut s);
            return Some(s);
        }
        let capital = if self.is_capital(to) { 2 } else { 1 };
        self.war_score(s.region, owner, crate::treaty::CAPTURE_SCORE * capital);
        self.change_owner(to, s.region);
        self.add_army(to, s.army);
        self.record_to(
            "flag",
            t!("siege.captured", REGIONS[s.region], name),
            Some(to),
            &[owner, s.region],
        );
        self.go_on(w, s.region, w.depot(to), s.army, s.id, s.then);
        None
    }
    pub(crate) fn check_sieges(&self, w: &World) -> Result<(), String> {
        let n = self.provinces.len();
        if self.sieges.iter().any(|s| {
            s.region >= 20
                || s.defender >= 20
                || s.province >= n
                || s.from >= n
                || count(s.army) == 0
                || count(s.army) > MAX_MEN
                || s.taken >= s.path.len()
                || s.until < s.since
                || !(1..=1000).contains(&s.duration_pct)
                || s.path
                    .iter()
                    .any(|&a| a >= w.areas.len() || w.areas[a].province != s.province)
                || *s.path.last().unwrap() != w.depot(s.province)
        }) {
            return Err("Invalid siege".into());
        }
        Ok(())
    }
}
