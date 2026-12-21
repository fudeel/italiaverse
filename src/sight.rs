//! Fog of war. A government sees its own provinces and those of its allies, and the land around
//! its garrisons, columns, work crews and structures, watchtowers farthest. Elsewhere the map
//! stays, but the troops, crews and works of other governments are hidden: the host leaves
//! them out of what it sends that player.
use crate::{
    game::Game,
    geo::{Point, World, distance},
};

/// Sight in map units, about a kilometre each.
pub const TOWER_SIGHT: f32 = 14.;
pub const GARRISON_SIGHT: f32 = 8.;
pub const COLUMN_SIGHT: f32 = 7.;
pub const ENVOY_SIGHT: f32 = 3.;
pub const CREW_SIGHT: f32 = 4.;
/// A structure being built sees as far as its crew.
pub const SITE_SIGHT: f32 = 3.;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    /// The governments whose land and forces are seen, one bit each.
    pub friends: u32,
    /// Points that see around them, with their range.
    pub eyes: Vec<(Point, f32)>,
}
impl Sight {
    pub fn friend(&self, r: usize) -> bool {
        self.friends & 1 << r != 0
    }
}
impl Game {
    /// A government and its allies share what they see.
    pub fn sight(&self, w: &World, r: usize) -> Sight {
        let mut friends = 1 << r;
        for a in self.diplomacy.allies(r) {
            friends |= 1 << a
        }
        let mut s = Sight {
            friends,
            eyes: vec![],
        };
        let friend = |r: usize| friends & 1 << r != 0;
        let now = self.now;
        for (i, p) in self.provinces.iter().enumerate() {
            if friend(p.owner) && p.troops > 0 {
                s.eyes.push((w.places[i].seat, GARRISON_SIGHT))
            }
        }
        for o in self.orders.iter().filter(|o| friend(o.region)) {
            let range = if o.kind.armed() {
                COLUMN_SIGHT
            } else {
                ENVOY_SIGHT
            };
            s.eyes.push((o.position(w, now), range))
        }
        for siege in self.sieges.iter().filter(|x| friend(x.region)) {
            s.eyes.push((w.areas[siege.area()].center, COLUMN_SIGHT))
        }
        for x in self.works.sorties.iter().filter(|x| friend(x.region)) {
            s.eyes.push((x.position(now), COLUMN_SIGHT))
        }
        for c in &self.works.crews {
            if friend(self.provinces[c.home].owner) {
                s.eyes.push((c.position(now), CREW_SIGHT))
            }
        }
        for x in &self.works.structures {
            if friend(self.provinces[x.province].owner) {
                let range = if x.standing(now) {
                    x.kind.sight()
                } else {
                    SITE_SIGHT
                };
                s.eyes.push((x.at(), range))
            }
        }
        s
    }
    /// Is a point in the government's land or in sight?
    pub fn sees(&self, w: &World, s: &Sight, p: Point) -> bool {
        s.eyes.iter().any(|&(e, r)| distance(e, p) <= r)
            || w.province_at(p)
                .is_some_and(|i| s.friend(self.provinces[i].owner))
    }
    /// Leave out the forces and works of other governments that lie in fog.
    pub fn fog(&self, w: &World, g: &mut Game, r: usize) {
        let s = self.sight(w, r);
        let now = self.now;
        let owner = |i: usize| self.provinces[i].owner;
        g.orders
            .retain(|o| s.friend(o.region) || self.sees(w, &s, o.position(w, now)));
        g.works
            .crews
            .retain(|c| s.friend(owner(c.home)) || self.sees(w, &s, c.position(now)));
        g.works
            .sorties
            .retain(|x| s.friend(x.region) || self.sees(w, &s, x.position(now)));
        g.works
            .structures
            .retain(|x| s.friend(owner(x.province)) || self.sees(w, &s, x.at()));
    }
}
