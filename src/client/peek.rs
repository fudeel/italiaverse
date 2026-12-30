//! What the pointer rests on. Troops show the road to where they are going, buildings what
//! they make. The bridge sends the key of a marker and places the note beside the pointer.
use super::{command::caption, hud::TROOPS, works::Building, *};

#[derive(Clone, Copy, PartialEq)]
pub enum Peek {
    Column(u32),
    /// The besieged province.
    Siege(usize),
    /// Workers on their way between two towns.
    Crew(usize, usize),
    /// Troops of a region at rest in a local area.
    Army(usize, usize),
    City(usize),
    Crossing(usize),
    Building(Building),
    /// Siege ships at sea.
    Raid(u32),
}
impl App {
    pub fn peek_at(&mut self, key: &str) {
        let (kind, data) = key.split_once(':').unwrap_or_default();
        let id = data.parse::<usize>();
        let peek = match (kind, id) {
            ("column", Ok(id)) => Some(Peek::Column(id as u32)),
            ("siege", Ok(i)) => Some(Peek::Siege(i)),
            ("raid", Ok(id)) => Some(Peek::Raid(id as u32)),
            // Selected troops show their own road to that place instead.
            ("army", _) if self.source().is_none() => {
                // `army:42` is whoever holds the place, `army:42:7` the troops of one region.
                let (a, r) = data.split_once(':').unwrap_or((data, ""));
                let a = a.parse().ok().filter(|&a| a < self.w.areas.len());
                a.map(|a| {
                    let holder = self.g.military_owner(&self.w, a);
                    let r = r.parse().ok().filter(|&r: &usize| r < 20);
                    Peek::Army(a, r.unwrap_or(holder))
                })
            }
            ("city", Ok(i)) if i < self.w.places.len() => Some(Peek::City(i)),
            ("node", Ok(a)) if self.w.junction(a) => Some(Peek::Crossing(a)),
            ("crew", _) => data
                .split_once(':')
                .and_then(|(a, b)| Some(Peek::Crew(a.parse().ok()?, b.parse().ok()?))),
            _ => self.building(key).map(Peek::Building),
        };
        if peek != self.peek {
            self.peek = peek;
            self.peek_view();
            self.route_view()
        }
    }
    pub fn peek_view(&self) {
        let note = self.peek.and_then(|p| Some((p, self.peek_note(p)?)));
        // What a click would select comes first, in the color of its outline on the map.
        let note = note.map(|(p, note)| {
            let (class, name) = self.kind(p);
            format!("<em class='{class}'>{name}</em>{note}")
        });
        html("peek", &note.unwrap_or_default())
    }
    fn kind(&self, peek: Peek) -> (&'static str, &'static str) {
        let g = &self.g;
        let owner = match peek {
            Peek::Column(id) => g.order(id).map(|o| o.region),
            Peek::Siege(i) => g.sieges.iter().find(|s| s.province == i).map(|s| s.region),
            Peek::Army(_, r) => Some(r),
            Peek::Raid(id) => {
                let raid = g.harbors.raids.iter().find(|x| x.id == id);
                raid.map(|x| x.region)
            }
            Peek::Crew(..) => return ("crossing", t!("word.workers")),
            Peek::City(_) => return ("city", t!("selection.city")),
            Peek::Crossing(_) => return ("crossing", t!("region.intersection")),
            Peek::Building(_) => return ("building", t!("peek.building")),
        };
        match owner.map_or("", |r| self.side(r)) {
            "ours" => ("ours", t!("peek.your_troops")),
            "friend" => ("friend", t!("peek.friendly_troops")),
            "foe" => ("foe", t!("peek.enemy_troops")),
            _ => ("theirs", t!("peek.their_troops")),
        }
    }
    pub fn crew(&self, from: usize, to: usize) -> Option<&Party> {
        self.g.parties.iter().find(|a| (a.from, a.to) == (from, to))
    }
    fn peek_note(&self, peek: Peek) -> Option<String> {
        let g = &self.g;
        let whose = |r: usize| {
            if r == g.region {
                String::new()
            } else {
                format!("{} · ", REGIONS[r])
            }
        };
        Some(match peek {
            Peek::Column(id) => {
                let o = g.order(id)?;
                let detail = t!("peek.left", whose(o.region), duration(o.end - g.now));
                let mut s = caption(o.kind.icon(), &self.errand(o), &detail, "");
                if o.kind.armed() {
                    s += &self.roll(o.army, o.region)
                }
                s
            }
            Peek::Siege(i) => {
                let siege = g.sieges.iter().find(|s| s.province == i)?;
                let (k, title, detail) = self.siege_head(siege);
                caption(k, &title, &detail, "") + &self.roll(siege.army, siege.region)
            }
            Peek::Crew(from, to) => {
                let a = self.crew(from, to)?;
                let title = t!("peek.going", self.w.places[to].city());
                let left = duration(a.end - g.now);
                let men = t!("count.workers", a.amount as usize);
                caption(
                    "people",
                    &title,
                    &format!("{men} · {}", t!("time.left", left)),
                    "",
                )
            }
            Peek::Army(a, owner) => {
                let i = self.w.areas[a].province;
                let city = !self.w.junction(a) && owner == g.provinces[i].owner;
                let hidden = city && g.camps[i].masked_defense.is_some();
                let army = g.troops_of(&self.w, a, owner);
                let men = if city {
                    g.provinces[i].troops
                } else {
                    count(army)
                };
                let title = t!("peek.waiting", self.place(a));
                let detail = t!("peek.troops", whose(owner), number(men as i64));
                let mut s = caption("shield", &title, &detail, "");
                if !hidden {
                    s += &self.roll(army, owner)
                }
                s
            }
            Peek::City(i) => {
                let owner = REGIONS[g.provinces[i].owner];
                let detail = if self.layer == TROOPS && self.sight.troops(self.w.depot(i)) {
                    let men = number(g.provinces[i].troops as i64);
                    format!("{owner} · {}", t!("barracks.troops", men))
                } else {
                    owner.into()
                };
                caption("bank", self.w.places[i].city(), &detail, "")
            }
            Peek::Crossing(a) => {
                let owner = REGIONS[g.military_owner(&self.w, a)];
                caption("map", &self.w.areas[a].name, owner, "")
            }
            Peek::Building(b) => return self.building_note(b),
            Peek::Raid(id) => {
                let x = g.harbors.raids.iter().find(|x| x.id == id)?;
                let left = duration(x.end - g.now);
                let detail = t!("peek.left", whose(x.region), left);
                caption("anchor", &self.raid_text(x), &detail, "")
            }
        })
    }
}
