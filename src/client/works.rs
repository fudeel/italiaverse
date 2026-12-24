//! What the buildings on the map make. A click on a building opens its card, and the pointer
//! shows the same in short. The markers and the 3D scene name buildings with the same keys.
use super::{
    art::{GOOD_ICONS, icon},
    command::{caption, head},
    ui::button,
    *,
};
use crate::{
    catalog::{GOODS, PRICES},
    network::Site,
};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Building {
    /// The houses and the market of a town.
    Town(usize),
    /// The fields around a town.
    Farms(usize),
    /// The army buildings of an industrial district.
    Works(usize),
    /// The mine, well or plant beside an intersection.
    Deposit(usize),
    /// A structure at an intersection, by its place in the list there.
    Site(usize, usize),
}
/// The resource sites in the order of the goods. Food and stone have none.
const PLANTS: [&str; 8] = [
    "",
    "Sawmill",
    "",
    "Oil well",
    "Iron mine",
    "Gold mine",
    "Electronics plant",
    "Silicon quarry",
];
/// One product in the grid of a card.
fn product(symbol: &str, name: &str, value: &str, note: &str) -> String {
    format!("<div title='{name}'>{symbol}<b>{value}</b><small>{note}</small></div>")
}

impl App {
    pub fn building(&self, key: &str) -> Option<Building> {
        let mut parts = key.split(':');
        let kind = parts.next()?;
        let id: usize = parts.next()?.parse().ok()?;
        let town = id < self.w.places.len();
        match kind {
            "town" if town => Some(Building::Town(id)),
            "farms" if town => Some(Building::Farms(id)),
            "works" if town => Some(Building::Works(id)),
            "deposit" => self.w.deposit(id).map(|_| Building::Deposit(id)),
            "site" if self.w.junction(id) || self.w.town(id) => {
                Some(Building::Site(id, parts.next()?.parse().ok()?))
            }
            _ => None,
        }
    }
    pub fn select_building(&mut self, b: Building) {
        self.open("");
        self.deselect();
        self.selected = match b {
            Building::Town(i) | Building::Farms(i) | Building::Works(i) => i,
            Building::Deposit(a) | Building::Site(a, _) => self.w.areas[a].province,
        };
        self.building = Some(b);
        self.redraw()
    }
    /// The icon, the name and the place of a building.
    fn sign(&self, b: Building) -> Option<(&'static str, String, String)> {
        let g = &self.g;
        let land = |i: usize| REGIONS[g.provinces[i].owner];
        let daily = |i: usize| format!("{} · Every day", land(i));
        let city = |i: usize| self.w.places[i].city();
        let at = |a: usize| format!("{} · {}", self.place(a), land(self.w.areas[a].province));
        Some(match b {
            Building::Town(i) => ("bank", city(i).into(), daily(i)),
            Building::Farms(i) => ("food", format!("Farms of {}", city(i)), daily(i)),
            Building::Works(i) => (
                "shield",
                format!("Army works of {}", city(i)),
                land(i).into(),
            ),
            Building::Deposit(a) => {
                let k = self.w.deposit(a)?;
                (GOOD_ICONS[k], PLANTS[k].into(), at(a))
            }
            Building::Site(a, n) => {
                let site = *g.sites_at(&self.w, a).get(n)?;
                let (symbol, name) = match site {
                    Site::Plot(_, b) => ("shield", format!("{} · Lv {}", site.name(), b.level)),
                    Site::Market => ("coins", site.name().into()),
                    Site::Fountains => ("heart", site.name().into()),
                    Site::Warehouse => ("layers", site.name().into()),
                    _ => ("shield", site.name().into()),
                };
                (symbol, name, at(a))
            }
        })
    }
    /// What a building makes, as a grid of products.
    fn output(&self, b: Building) -> String {
        let made = match b {
            Building::Town(i) => return self.town_output(i),
            Building::Farms(i) => self.supply(i, 0),
            Building::Works(i) => {
                let c = &self.g.camps[i];
                (0..PLOTS)
                    .filter_map(|slot| Some(self.structure(i, Site::Plot(slot, c.plots[slot]?))))
                    .collect()
            }
            Building::Deposit(a) => self.w.deposit(a).map_or(String::new(), |k| {
                let rate = format!("+{}", PRICES.deposit_per_day);
                product(&icon(GOOD_ICONS[k]), GOODS[k], &rate, "every day")
            }),
            Building::Site(a, n) => match self.g.sites_at(&self.w, a).get(n) {
                Some(Site::Warehouse) if !self.g.owns(self.w.areas[a].province) => {
                    product(&icon("layers"), "Storage", "Goods", "and trucks")
                }
                Some(Site::Warehouse) => {
                    let room = number(self.g.storage_room(a));
                    product(&icon("layers"), "Storage", &room, "spaces free")
                }
                Some(&site) => self.structure(self.w.areas[a].province, site),
                None => String::new(),
            },
        };
        format!("<div class='output'>{made}</div>")
    }
    /// The gold and the goods a town makes and uses in a day.
    pub fn town_output(&self, i: usize) -> String {
        let g = &self.g;
        let taxes = format!("{:+}", g.province_taxes(i));
        let spent = format!("{} spent", number(g.province_upkeep(i)));
        let mut s = product(&icon("coins"), "Gold", &taxes, &spent);
        for k in 0..SUPPLIES.len() {
            s += &self.supply(i, k)
        }
        format!("<div class='output' aria-label='Every day'>{s}</div>")
    }
    fn supply(&self, i: usize, k: usize) -> String {
        let g = &self.g;
        let made = g.camps[i].hourly(k, g.scale) * 24;
        let used = g.provinces[i].needs(i, g.scale)[k];
        product(
            &icon(GOOD_ICONS[k]),
            SUPPLIES[k],
            &format!("+{}", number(made)),
            &format!("{} used", number(used)),
        )
    }
    fn structure(&self, i: usize, site: Site) -> String {
        let g = &self.g;
        let owner = g.provinces[i].owner;
        match site {
            Site::Plot(slot, b) => match b.kind.unit() {
                Some(u) => {
                    let time = g.camps[i]
                        .quote(Task::Train(slot), g.levels[owner])
                        .map_or(0, |(_, m)| g.network.regions[owner].minutes(m, false));
                    let mut s = product(
                        &barracks::model(MODELS[u]),
                        site.name(),
                        &format!("{} {}", g.scale.batch()[u], UNITS[u]),
                        &format!("in {}", duration(time)),
                    );
                    if let Some(v) = b.kind.specialist()
                        && self.trains(owner, v)
                    {
                        let time = g.camps[i]
                            .quote(Task::Special(slot), g.levels[owner])
                            .map_or(0, |(_, m)| g.network.regions[owner].minutes(m, false));
                        s += &product(
                            &barracks::model(MODELS[v]),
                            "or",
                            &format!("{} {}", g.scale.batch()[v], UNITS[v]),
                            &format!("in {}", duration(time)),
                        )
                    }
                    s
                }
                None => {
                    let cover = format!("+{}", b.kind.bonus(g.scale) * b.level as u32);
                    product(&icon("shield"), site.name(), &cover, "defense")
                }
            },
            Site::Market => {
                product(&icon("jobs"), "Jobs", "+18", "jobs")
                    + &product(&icon("coins"), "Wealth", "+14", "wealth")
            }
            Site::Fountains => product(&icon("happy"), "Happiness", "+8", "happiness"),
            Site::Barricade => product(&icon("shield"), "Defense", "+15", "defense here"),
            Site::Trap => product(&icon("alert"), "Trap", "Stops", "one attacker"),
            Site::Warehouse => String::new(),
        }
    }
    /// The same card as for troops, with the way to run the building.
    pub fn building_card(&self, b: Building) -> Option<String> {
        let g = &self.g;
        let (symbol, name, place) = self.sign(b)?;
        let mut s = head(symbol, &name, &place) + &self.output(b);
        let go = match b {
            Building::Town(i) => Some((format!("pick:{i}"), "bank", "Open town")),
            Building::Farms(i) if g.owns(i) => {
                Some((format!("quick:workers:{i}"), "people", "Send workers"))
            }
            Building::Works(i) if g.owns(i) => {
                Some((format!("quick:build:{i}"), "shield", "Open army works"))
            }
            Building::Deposit(a) if g.controls_site(&self.w, a) => {
                Some((format!("node:{a}"), "plus", "Build here"))
            }
            Building::Site(a, _) if g.holds_town(&self.w, a) => {
                Some((self.site_link(a), "layers", "Open warehouse"))
            }
            Building::Site(a, _) if g.controls_site(&self.w, a) => {
                Some((format!("node:{a}"), "map", "Open"))
            }
            _ => None,
        };
        if let Some((cmd, k, label)) = go {
            write!(
                s,
                "<div class='duo'>{}</div>",
                button(&cmd, k, label, "secondary")
            )
            .unwrap()
        }
        Some(s)
    }
    pub fn building_note(&self, b: Building) -> Option<String> {
        let (symbol, name, place) = self.sign(b)?;
        Some(caption(symbol, &name, &place, "") + &self.output(b))
    }
}
