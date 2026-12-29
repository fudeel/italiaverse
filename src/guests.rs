//! Troops at a place that another government holds. They came without a fight: partners who help
//! to defend it, or whoever only wants to be there. An attack on the place meets everybody who
//! defends it, its holder and the holder's friends, and all of them are at war with the attacker
//! from then on. The attacker's own friends keep out of it.
use crate::{
    camp::{Army, BRANCHES, Force, count, points, resize},
    game::{Game, MAX_MEN, Order},
    geo::World,
    network::Node,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Guest {
    pub region: usize,
    pub province: usize,
    /// The intersection they stand at. Without one they are in the city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junction: Option<usize>,
    pub army: Army,
}
impl Guest {
    pub fn area(&self, w: &World) -> usize {
        self.junction.unwrap_or(w.depot(self.province))
    }
}

impl Game {
    /// Coalition partners and allies. They defend each other's places and never fight.
    pub fn friends(&self, a: usize, b: usize) -> bool {
        self.partners(a, b) || self.diplomacy.allied(a, b)
    }
    /// Whoever commands a place: the garrison of a city or the troops at an intersection.
    fn holder(&self, province: usize, junction: Option<usize>) -> usize {
        junction
            .and_then(|a| self.network.nodes.get(&a)?.occupier)
            .unwrap_or(self.provinces[province].owner)
    }
    pub fn guests_at<'a>(&'a self, w: &'a World, a: usize) -> impl Iterator<Item = &'a Guest> {
        self.network.guests.iter().filter(move |g| g.area(w) == a)
    }
    /// The troops of one government at a place, whoever holds it.
    pub fn troops_of(&self, w: &World, a: usize, r: usize) -> Army {
        if self.military_owner(w, a) == r {
            return self.at_node(w, a);
        }
        let mine = self.guests_at(w, a).find(|g| g.region == r);
        mine.map_or(Army::default(), |g| g.army)
    }
    /// Whether troops of a government stand on the land of another one without its permission.
    pub fn intrudes(&self, a: usize, b: usize) -> bool {
        let d = &self.diplomacy;
        let mut passage = d.passage.iter().filter(|p| p.until > self.now);
        let mut guests = self.network.guests.iter();
        let uninvited = |i: usize| self.provinces[i].owner == b && !self.admits(i, a);
        !self.friends(a, b)
            && !passage.any(|p| (p.owner, p.guest) == (b, a))
            && guests.any(|g| g.region == a && uninvited(g.province))
    }
    /// Everywhere a government has guests, by local area.
    pub fn lodgings(&self, w: &World, r: usize) -> Vec<usize> {
        let mine = self.network.guests.iter().filter(|g| g.region == r);
        mine.map(|g| g.area(w)).collect()
    }
    /// The governments that fight an attack of this one on a place. Its holder comes first. On
    /// its own land and on that of a friend, an attacker only fights the guests.
    pub fn opponents(&self, w: &World, a: usize, r: usize) -> Vec<usize> {
        self.rivals(w.areas[a].province, w.junction(a).then_some(a), r)
    }
    fn rivals(&self, province: usize, junction: Option<usize>, r: usize) -> Vec<usize> {
        let holder = self.holder(province, junction);
        let war = |g: usize| self.diplomacy.at_war(g, r);
        let mut here: Vec<usize> = self
            .network
            .guests
            .iter()
            .filter(|g| (g.province, g.junction) == (province, junction))
            .map(|g| g.region)
            .filter(|&g| g != r && !self.friends(g, r))
            .collect();
        if holder != r && !self.friends(holder, r) {
            here.retain(|&g| self.friends(g, holder) || war(g));
            here.insert(0, holder);
            return here;
        }
        if holder != r {
            here.retain(|&g| !self.friends(g, holder))
        }
        let enemies: Vec<usize> = here.iter().copied().filter(|&g| war(g)).collect();
        if holder == r && enemies.is_empty() {
            // Nobody has to put up with foreign troops at home.
            here.retain(|&g| self.hostility_check(r, g).is_ok())
        } else {
            here.retain(|&g| enemies.iter().any(|&e| e == g || self.friends(e, g)))
        }
        here
    }
    /// Whom an order to attack a place declares war on as it is given. Everybody else who
    /// defends the place joins once the fight begins.
    pub fn victims(&self, w: &World, a: usize, r: usize) -> Vec<usize> {
        let mut foes = self.opponents(w, a, r);
        if foes.first() == Some(&self.military_owner(w, a)) {
            foes.truncate(1)
        }
        foes
    }
    /// Whether an attacker lays siege to a city. Guests in a friendly one are fought at once.
    pub fn besieges(&self, w: &World, a: usize, r: usize) -> bool {
        let holder = self.military_owner(w, a);
        !w.junction(a) && holder != r && !self.friends(holder, r)
    }
    /// What the friends of a garrison add to it against an attacker, from the same shelter.
    pub(crate) fn backing(&self, i: usize, attacker: usize, when: i64) -> Force {
        let foes = self.rivals(i, None, attacker);
        let shelter = (110 + self.provinces[i].happiness / 5) as u64;
        let mut all = Force::default();
        for g in &self.network.guests {
            if (g.province, g.junction) == (i, None) && foes.contains(&g.region) {
                let f = Force::new(g.army, self.levels[g.region], [100; BRANCHES])
                    .tired(self.vigor(g.region, when));
                let [men, vehicles] =
                    [f.total(), f.vehicles].map(|v| v / points(self.scale) * shelter / 100);
                all.foot += men - vehicles;
                all.vehicles += vehicles
            }
        }
        all
    }
    /// Whether anybody defends a city against an attacker.
    pub fn defended(&self, i: usize, attacker: usize) -> bool {
        self.defenders(i, attacker) > 0
    }
    /// How many troops defend a city against an attacker, with the friends of the garrison.
    pub fn defenders(&self, i: usize, attacker: usize) -> u32 {
        let foes = self.rivals(i, None, attacker);
        let guests = self
            .network
            .guests
            .iter()
            .filter(|g| (g.province, g.junction) == (i, None) && foes.contains(&g.region));
        let own = if foes.contains(&self.provinces[i].owner) {
            self.provinces[i].troops
        } else {
            0
        };
        own + guests.map(|g| count(g.army)).sum::<u32>()
    }
    /// Give each group of guests that defends a place against an attacker what is left of it.
    pub(crate) fn spend_guests(
        &mut self,
        w: &World,
        a: usize,
        attacker: usize,
        left: impl Fn(Army) -> Army,
    ) {
        let foes = self.opponents(w, a, attacker);
        for g in &mut self.network.guests {
            if g.area(w) == a && foes.contains(&g.region) {
                g.army = left(g.army)
            }
        }
        self.network.guests.retain(|g| count(g.army) > 0)
    }
    /// Troops come to rest at a place without a fight, with their own or as guests.
    pub(crate) fn quarter(&mut self, w: &World, a: usize, r: usize, army: Army) {
        let province = w.areas[a].province;
        let junction = w.junction(a).then_some(a);
        if self.holder(province, junction) == r {
            return match junction {
                Some(a) => self.station(w, a, r, army),
                None => self.add_army(province, army),
            };
        }
        let guests = &mut self.network.guests;
        let mine = guests
            .iter_mut()
            .find(|g| (g.region, g.province, g.junction) == (r, province, junction));
        if let Some(g) = mine {
            for (v, n) in g.army.iter_mut().zip(army) {
                *v += n
            }
            if count(g.army) > MAX_MEN {
                g.army = resize(g.army, MAX_MEN)
            }
        } else if count(army) > 0 {
            guests.push(Guest {
                region: r,
                province,
                junction,
                army,
            })
        }
    }
    /// What stays of the troops of a government after some of them left.
    pub(crate) fn leave_behind(&mut self, w: &World, a: usize, r: usize, army: Army) {
        let province = w.areas[a].province;
        if self.military_owner(w, a) != r {
            for g in &mut self.network.guests {
                if g.region == r && g.area(w) == a {
                    g.army = army
                }
            }
            self.network.guests.retain(|g| count(g.army) > 0)
        } else if w.junction(a) {
            let n = self.network.nodes.get_mut(&a).unwrap();
            n.army = army;
            if count(army) == 0 {
                n.occupier = None;
                self.settle_guests()
            }
        } else {
            self.set_army(province, army)
        }
    }
    /// Guests whose government holds the place by now join its own troops there.
    pub(crate) fn settle_guests(&mut self) {
        for g in std::mem::take(&mut self.network.guests) {
            if self.holder(g.province, g.junction) != g.region {
                self.network.guests.push(g);
                continue;
            }
            let Some(a) = g.junction else {
                self.add_army(g.province, g.army);
                continue;
            };
            let node = self.network.nodes.entry(a).or_default();
            node.province = g.province;
            for (v, n) in node.army.iter_mut().zip(g.army) {
                *v += n
            }
        }
    }
    /// Peace sends the guests of two governments home from each other's places.
    pub(crate) fn dismiss_guests(&mut self, a: usize, b: usize) {
        for g in std::mem::take(&mut self.network.guests) {
            let holder = self.holder(g.province, g.junction);
            if [(a, b), (b, a)].contains(&(g.region, holder)) {
                self.retreat(g.region, g.province, g.army)
            } else {
                self.network.guests.push(g)
            }
        }
    }
    /// The guests who defend a place go to war with whoever attacks it. Its holder has been at
    /// war since the order was given.
    pub(crate) fn rouse(&mut self, w: &World, a: usize, attacker: usize) {
        let holder = self.military_owner(w, a);
        // They step into a war that is there already, so this breaks no opening peace.
        let peace = std::mem::take(&mut self.peace);
        for g in self.opponents(w, a, attacker) {
            if g != holder && !self.diplomacy.at_war(attacker, g) {
                self.aggression(w, attacker, Some(g), &[], w.areas[a].province)
            }
        }
        self.peace = peace
    }
    /// The troops of an order fight for a place, against all who defend it at once. Whoever
    /// survives stays in the order. A lost fight ends it.
    pub(crate) fn storm(&mut self, w: &World, o: &mut Order, a: usize) -> bool {
        let (r, province) = (o.region, w.areas[a].province);
        self.rouse(w, a, r);
        let foes = self.opponents(w, a, r);
        let holder = self.military_owner(w, a);
        let node = self.network.nodes.get(&a).cloned().unwrap_or(Node {
            province,
            ..Default::default()
        });
        let (attack, defense) = self.skirmish(w, r, o.army, a, &node, self.now);
        let held = foes.contains(&holder);
        let trap = held && node.trap;
        if trap {
            self.network.nodes.get_mut(&a).unwrap().trap = false
        }
        let losses = u32::from(trap);
        if o.men <= losses || attack <= defense {
            let msg = t!("network.attack_stopped_at", w.areas[a].name);
            self.record_to("shield", msg, Some(province), &[&foes[..], &[r]].concat());
            return false;
        }
        if held && let Some(n) = self.network.nodes.get_mut(&a) {
            n.army = Army::default();
            n.occupier = None;
            n.barricade = false
        }
        let beaten = |g: &Guest| g.area(w) == a && foes.contains(&g.region);
        self.network.guests.retain(|g| !beaten(g));
        let men = o.men - losses;
        let fallen = u64::from(men) * u64::from(defense) / u64::from(attack);
        o.men = men.saturating_sub(fallen as u32);
        o.army = crate::camp::keep_foot(o.army, resize(o.army, o.men));
        true
    }
    pub(crate) fn check_guests(&self, w: &World) -> Result<(), String> {
        let all = &self.network.guests;
        if all.iter().enumerate().any(|(k, g)| {
            g.region >= 20
                || g.province >= self.provinces.len()
                || g.junction
                    .is_some_and(|a| !w.junction(a) || w.areas[a].province != g.province)
                || !(1..=MAX_MEN).contains(&count(g.army))
                || self.holder(g.province, g.junction) == g.region
                || all[..k].iter().any(|v| {
                    (v.region, v.province, v.junction) == (g.region, g.province, g.junction)
                })
        }) {
            return Err("Invalid troops at a foreign place".into());
        }
        Ok(())
    }
}
