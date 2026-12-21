//! Conquest takes time. An attack halts in the first comune of its target province and fights
//! the garrison there. Once no defender is left, it occupies one comune after another along
//! the road to the seat: an hour each, six for the seat comune and twelve for the seat of a
//! regional capital. The province changes hands when its seat falls. Defenders who arrive
//! meanwhile stop the occupation until a new battle is won.
use crate::{
    camp::{Army, count, resize},
    game::{Game, MAX_MEN, Order, number},
    geo::{REGIONS, World},
    passage::Travel,
    shipping::Trip,
};
use serde::{Deserialize, Serialize};

/// Minutes to occupy an undefended comune.
pub const AREA_MINUTES: i64 = 60;
/// Minutes to occupy the seat comune of a province.
pub const SEAT_MINUTES: i64 = 6 * 60;
/// Minutes to occupy the seat of a regional capital.
pub const CAPITAL_MINUTES: i64 = 12 * 60;
/// A battle lasts two hours plus half an hour per 1,000 strength of the weaker side.
pub const FIGHT_MINUTES: i64 = 120;
pub const FIGHT_LIMIT: i64 = 12 * 60;

pub fn fight_minutes(attack: u32, defense: u32) -> i64 {
    (FIGHT_MINUTES + attack.min(defense) as i64 * 30 / 1000).min(FIGHT_LIMIT)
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
    pub army: Army,
    /// Comuni from the border to the seat. The first `taken` are occupied.
    pub path: Vec<usize>,
    pub taken: usize,
    /// A battle with the garrison is under way. Otherwise `path[taken]` is being occupied.
    pub fighting: bool,
    pub since: i64,
    pub until: i64,
    /// Soldiers lost to watchtowers.
    #[serde(default)]
    pub shot: u32,
}
impl Siege {
    /// The comune being fought over or occupied.
    pub fn area(&self) -> usize {
        self.path[self.taken]
    }
    pub fn men(&self) -> u32 {
        count(self.army)
    }
    /// Share of the current battle or occupation already done.
    pub fn progress(&self, now: i64) -> f32 {
        ((now - self.since) as f32 / (self.until - self.since).max(1) as f32).clamp(0., 1.)
    }
}

impl World {
    /// Minutes to occupy one comune once no defender is left.
    pub fn occupation(&self, area: usize) -> i64 {
        let p = self.areas[area].province;
        if self.depot(p) != area {
            AREA_MINUTES
        } else if self.places[p].capital() {
            CAPITAL_MINUTES
        } else {
            SEAT_MINUTES
        }
    }
    /// Comuni an invasion occupies, from where it crossed the border to the seat. Every
    /// province forms one road network, so the road never leaves the province.
    pub fn invasion(&self, entry: usize) -> Vec<usize> {
        let p = self.areas[entry].province;
        let open: Vec<bool> = self.areas.iter().map(|a| a.province == p).collect();
        self.path(entry, self.depot(p), &open).0.stops
    }
    /// The march up to the first comune of the target province.
    pub fn border(&self, trip: &Trip, to: usize) -> Trip {
        match trip
            .stops
            .iter()
            .position(|&a| self.areas[a].province == to)
        {
            Some(k) => trip.prefix(self, k + 1),
            None => trip.clone(),
        }
    }
}

impl Game {
    /// Road and closed comuni of a march. An attack halts in the first comune of its target.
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
        let to = w.areas[entry].province;
        let fight = if self.provinces[to].troops > 0 {
            let b = self.battle(region, to, army);
            if !b.won() {
                return None;
            }
            fight_minutes(b.attack, b.defense)
        } else {
            0
        };
        Some(
            fight
                + w.invasion(entry)
                    .iter()
                    .map(|&a| w.occupation(a))
                    .sum::<i64>(),
        )
    }
    /// The siege a government lays to a province, if any.
    pub fn siege(&self, province: usize, region: usize) -> Option<&Siege> {
        self.sieges
            .iter()
            .find(|s| s.province == province && s.region == region)
    }
    /// The next stage: a battle while the garrison holds, otherwise the next occupation.
    fn schedule(&self, w: &World, s: &mut Siege) {
        s.since = self.now;
        s.fighting = self.provinces[s.province].troops > 0;
        s.until = self.now
            + if s.fighting {
                let b = self.battle(s.region, s.province, s.army);
                fight_minutes(b.attack, b.defense)
            } else {
                w.occupation(s.area())
            };
    }
    /// Combat or occupation hurts the province once per battle.
    fn scar(&mut self, province: usize) {
        let p = &mut self.provinces[province];
        p.happiness = p.happiness.saturating_sub(15);
        p.wealth = p.wealth.saturating_sub(8);
    }
    /// An attack reaches its target. A second column of the same government joins the siege.
    pub(crate) fn invade(&mut self, w: &World, o: Order) {
        let to = o.to;
        let name = w.places[to].city();
        if let Some(s) = self
            .sieges
            .iter_mut()
            .find(|s| s.province == to && s.region == o.region)
        {
            for (v, n) in s.army.iter_mut().zip(o.army) {
                *v += n
            }
            if count(s.army) > MAX_MEN {
                s.army = resize(s.army, MAX_MEN)
            }
            s.shot += o.shot;
            let msg = format!("{} troops joined the siege of {name}", number(o.men as i64));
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
            since: self.now,
            until: self.now,
            shot: o.shot,
        };
        self.schedule(w, &mut s);
        let defender = s.defender;
        let msg = if s.fighting {
            format!(
                "Battle for {name} · {} attack {} defenders",
                REGIONS[s.region],
                number(self.provinces[to].troops as i64)
            )
        } else {
            self.scar(to);
            format!(
                "{} entered undefended {name} · {} to occupy",
                REGIONS[s.region],
                crate::passage::municipalities(s.path.len())
            )
        };
        let attacker = s.region;
        self.sieges.push(s);
        self.record_to("swords", msg, Some(to), &[defender, attacker]);
    }
    /// Defenders who reach a province under occupation stop it: the battle resumes now.
    pub(crate) fn contest(&mut self, w: &World) {
        for k in 0..self.sieges.len() {
            let s = &self.sieges[k];
            let p = &self.provinces[s.province];
            if !s.fighting && p.troops > 0 && p.owner != s.region {
                let mut s = s.clone();
                self.schedule(w, &mut s);
                let msg = format!(
                    "Defenders reached {} · the battle resumes",
                    w.places[s.province].city()
                );
                self.record("swords", msg, Some(s.province));
                self.sieges[k] = s;
            }
        }
    }
    /// Resolve every battle and occupation due now, earliest first.
    pub(crate) fn siege_events(&mut self, w: &World) {
        while let Some(k) = (0..self.sieges.len())
            .filter(|&k| self.sieges[k].until <= self.now)
            .min_by_key(|&k| (self.sieges[k].until, k))
        {
            let s = self.sieges.remove(k);
            if let Some(s) = self.siege_step(w, s) {
                self.sieges.insert(k, s)
            }
        }
    }
    fn siege_step(&mut self, w: &World, mut s: Siege) -> Option<Siege> {
        let to = s.province;
        let name = w.places[to].city();
        let owner = self.provinces[to].owner;
        if owner == s.region {
            self.add_army(to, s.army);
            let msg = format!(
                "{} besiegers joined the garrison of {name}",
                number(s.men() as i64)
            );
            self.record("flag", msg, Some(to));
            return None;
        }
        if owner != s.defender {
            // A new owner protected by a truce or a treaty ends the siege.
            if let Err(why) = self.hostility_check(s.region, owner) {
                self.retreat(s.region, s.from, s.army);
                let msg = format!("Siege of {name} lifted · {why}");
                self.record_to("flag", msg, Some(to), &[s.region]);
                return None;
            }
            self.aggression(w, s.region, Some(owner), &[], to);
            s.defender = owner;
        }
        if s.fighting {
            let result = self.battle(s.region, to, s.army);
            self.scar(to);
            if !result.won() {
                self.set_army(to, result.survivors);
                self.war_score(owner, s.region, crate::treaty::BATTLE_SCORE);
                let msg = format!("{name} repelled an attack");
                self.record_to("swords", msg, Some(to), &[owner, s.region]);
                return None;
            }
            self.set_army(to, [0; 3]);
            s.army = result.survivors;
            self.war_score(s.region, owner, crate::treaty::BATTLE_SCORE);
            let msg = format!(
                "{} won the battle for {name} · {} troops left",
                REGIONS[s.region],
                number(s.men() as i64)
            );
            self.record_to("swords", msg, Some(to), &[owner, s.region]);
            self.schedule(w, &mut s);
            return Some(s);
        }
        if self.provinces[to].troops > 0 {
            self.schedule(w, &mut s);
            return Some(s);
        }
        s.taken += 1;
        if s.taken < s.path.len() {
            let msg = format!(
                "{} occupied {} · {} of {} municipalities of {name}",
                REGIONS[s.region],
                w.areas[s.path[s.taken - 1]].name,
                s.taken,
                s.path.len()
            );
            self.record("flag", msg, Some(to));
            self.schedule(w, &mut s);
            return Some(s);
        }
        let capital = if w.places[to].capital() { 2 } else { 1 };
        self.war_score(s.region, owner, crate::treaty::CAPTURE_SCORE * capital);
        self.change_owner(to, s.region);
        self.add_army(to, s.army);
        self.record_to(
            "flag",
            format!("{} captured {name}", REGIONS[s.region]),
            Some(to),
            &[owner, s.region],
        );
        self.unified(s.region);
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
