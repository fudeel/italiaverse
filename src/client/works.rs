//! What the buildings on the map make. A click on a building opens its card, and the pointer
//! shows the same in short. The markers and the 3D scene name buildings with the same keys.
use super::{
    art::{GOOD_ICONS, icon},
    command::{caption, head},
    ui::button,
    *,
};
use crate::{
    areas::Way,
    catalog::item,
    harbor::{Action, MAX_SHIPS, Phase, Raid, shelling_minutes},
    network::Site,
};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Building {
    /// The houses and the market of a town.
    Town(usize),
    /// The fields around a town.
    Farms(usize),
    /// A farm, a logging camp, a mine or a plant in one municipality.
    Worksite(usize),
    /// A structure at an intersection, by its place in the list there.
    Site(usize, usize),
    /// The harbor of a coastal city, with a port or without one.
    Port(usize),
}
/// The production sites in the order of the goods.
fn plant(k: usize) -> &'static str {
    [
        t!("works.farm"),
        t!("works.logging_camp"),
        t!("works.quarry"),
        t!("works.oil_well"),
        t!("works.iron_mine"),
        t!("works.gold_mine"),
        t!("works.electronics_plant"),
        t!("works.silicon_quarry"),
    ][k]
}
/// One product in the grid of a card.
fn product(symbol: &str, name: &str, value: &str, note: &str) -> String {
    format!("<div title='{name}'>{symbol}<b>{value}</b><small>{note}</small></div>")
}

impl App {
    /// Whether the view on the map is about a building: Region about everything that can be
    /// built, Troops about what attacks or defends and Economy about what trades.
    pub fn concerns(&self, site: Site) -> bool {
        match self.layer {
            3 => true,
            TROOPS => site.military(),
            1 => matches!(site, Site::Market | Site::Warehouse),
            _ => false,
        }
    }
    pub fn building(&self, key: &str) -> Option<Building> {
        let mut parts = key.split(':');
        let kind = parts.next()?;
        let id: usize = parts.next()?.parse().ok()?;
        let town = id < self.w.places.len();
        match kind {
            "town" if town => Some(Building::Town(id)),
            "farms" if town => Some(Building::Farms(id)),
            "port" if town && self.w.places[id].harbor.is_some() => Some(Building::Port(id)),
            "worksite" if id < self.w.comuni.len() => Some(Building::Worksite(id)),
            "site" if self.w.junction(id) || self.w.town(id) => {
                Some(Building::Site(id, parts.next()?.parse().ok()?))
            }
            _ => None,
        }
    }
    pub fn select_building(&mut self, b: Building) {
        // Production belongs to the whole province, so its sites lead to the choice of goods.
        if let Building::Worksite(j) = b {
            let i = self.w.comuni[j].province;
            return self.select_action("quick", &format!("stock:{i}"), i);
        }
        self.open("");
        self.deselect();
        self.selected = match b {
            Building::Town(i) | Building::Farms(i) | Building::Port(i) => i,
            Building::Worksite(j) => self.w.comuni[j].province,
            Building::Site(a, _) => self.w.areas[a].province,
        };
        self.building = Some(b);
        // A port chosen from a list may lie far off.
        if let Building::Port(i) = b
            && let Some((x, y)) = self.harbor_spot(i)
        {
            let (dx, dy) = (x - self.center.0, y - self.center.1);
            let (w, h) = (self.width / self.scale, self.height / self.scale);
            if dx.abs() > w * 0.4 || !(-h * 0.38..h * 0.1).contains(&dy) {
                self.center = (x, y + h * 0.16);
                self.view()
            }
        }
        self.redraw()
    }
    /// The icon, the name and the place of a building.
    fn sign(&self, b: Building) -> Option<(&'static str, String, String)> {
        let g = &self.g;
        let land = |i: usize| REGIONS[g.provinces[i].owner];
        let daily = |i: usize| format!("{} · {}", land(i), t!("works.every_day"));
        let city = |i: usize| self.w.places[i].city();
        let at = |a: usize| format!("{} · {}", self.place(a), land(self.w.areas[a].province));
        Some(match b {
            Building::Town(i) => ("bank", city(i).into(), daily(i)),
            Building::Farms(i) => ("food", t!("works.farms", city(i)), daily(i)),
            Building::Port(i) => ("anchor", t!("harbor.port_of", city(i)), land(i).into()),
            Building::Worksite(j) => {
                let c = &self.w.comuni[j];
                if !self.reads(c.province) {
                    return None;
                }
                let k = g.product(&self.w, c.province);
                let name = t!("works.plant_in", plant(k), c.name);
                let place = format!("{} · {}", self.w.places[c.province].name, land(c.province));
                (GOOD_ICONS[k], name, place)
            }
            Building::Site(a, n) => {
                let site = *g.sites_at(&self.w, a).get(n)?;
                let (symbol, name) = match site {
                    Site::Plot(_, b) => (
                        "shield",
                        format!("{} · {}", site.name(), t!("camp.grade", b.level)),
                    ),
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
        let closed = |i: usize| !self.reads(i);
        let made = match b {
            Building::Town(i) | Building::Farms(i) if closed(i) => self.unread(),
            Building::Town(i) => return self.town_output(i),
            Building::Port(i) => self.port_state(i),
            Building::Farms(i) => self.supply(i, 0),
            Building::Worksite(j) => {
                let i = self.w.comuni[j].province;
                let k = self.g.product(&self.w, i);
                let rate = format!("+{}", number(self.w.yields(i, k)));
                let note = match self.g.setup_left(i) {
                    0 => t!("works.every_day_note").into(),
                    t => t!("production.starts_in", duration(t)),
                };
                product(&icon(GOOD_ICONS[k]), good(k), &rate, &note)
            }
            Building::Site(a, n) => match self.g.sites_at(&self.w, a).get(n) {
                // What lies in it is for the Economy view, and only for its owner.
                Some(Site::Warehouse)
                    if self.layer != 1 || !self.g.owns(self.w.areas[a].province) =>
                {
                    product(
                        &icon("layers"),
                        t!("works.storage"),
                        t!("word.goods"),
                        t!("works.trucks"),
                    )
                }
                Some(Site::Warehouse) => {
                    let room = number(self.g.storage_room(a));
                    product(
                        &icon("layers"),
                        t!("works.storage"),
                        &room,
                        t!("works.spaces_free"),
                    )
                }
                Some(&site) => self.structure(self.w.areas[a].province, site),
                None => String::new(),
            },
        };
        format!("<div class='output'>{made}</div>")
    }
    /// What only friends and spies know about a town.
    fn unread(&self) -> String {
        product(
            &icon("lock"),
            t!("works.every_day"),
            "?",
            t!("espionage.needs_spy"),
        )
    }
    /// The gold and the goods a town makes and uses in a day.
    pub fn town_output(&self, i: usize) -> String {
        let g = &self.g;
        let taxes = format!("{:+}", g.province_taxes(i));
        let spent = t!("works.spent", number(g.province_upkeep(i)));
        let mut s = product(&icon("coins"), t!("word.gold"), &taxes, &spent);
        for k in 0..3 {
            s += &self.supply(i, k)
        }
        let k = g.product(&self.w, i);
        if k >= 3 {
            let made = format!("+{}", number(g.produced(&self.w, i, k)));
            let note = t!("works.every_day_note");
            s += &product(&icon(GOOD_ICONS[k]), good(k), &made, note)
        }
        format!(
            "<div class='output' aria-label='{}'>{s}</div>",
            t!("works.every_day")
        )
    }
    fn supply(&self, i: usize, k: usize) -> String {
        let g = &self.g;
        let made = g.hourly(&self.w, i, k) * 24;
        let used = g.used(i, k);
        product(
            &icon(GOOD_ICONS[k]),
            good(k),
            &format!("+{}", number(made)),
            &t!("works.used", number(used)),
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
                        .map_or(0, |(_, m)| g.work_minutes(owner, m, false));
                    let mut s = product(
                        &barracks::model(MODELS[u]),
                        site.name(),
                        &units(g.scale.batch()[u], u),
                        &t!("works.in", duration(time)),
                    );
                    if let Some(v) = b.kind.specialist()
                        && self.trains(owner, v)
                    {
                        let time = g.camps[i]
                            .quote(Task::Special(slot), g.levels[owner])
                            .map_or(0, |(_, m)| g.work_minutes(owner, m, false));
                        s += &product(
                            &barracks::model(MODELS[v]),
                            t!("works.or"),
                            &units(g.scale.batch()[v], v),
                            &t!("works.in", duration(time)),
                        )
                    }
                    s
                }
                None => {
                    let cover = format!("+{}", b.kind.bonus(g.scale) * b.level as u32);
                    product(&icon("shield"), site.name(), &cover, t!("works.defense"))
                }
            },
            Site::Market => {
                product(
                    &icon("jobs"),
                    t!("word.jobs"),
                    "+18",
                    &t!("word.lower", t!("word.jobs")),
                ) + &product(
                    &icon("coins"),
                    t!("word.wealth"),
                    "+14",
                    &t!("word.lower", t!("word.wealth")),
                )
            }
            Site::Fountains => product(
                &icon("happy"),
                t!("word.happiness"),
                "+8",
                &t!("word.lower", t!("word.happiness")),
            ),
            Site::Barricade => product(
                &icon("shield"),
                t!("word.defense"),
                "+15",
                t!("works.defense_here"),
            ),
            Site::Trap => product(
                &icon("alert"),
                t!("site.trap"),
                t!("works.stops"),
                t!("works.one_attacker"),
            ),
            Site::Warehouse => String::new(),
        }
    }
    /// The same card as for troops, with the way to run the building.
    pub fn building_card(&self, b: Building) -> Option<String> {
        let g = &self.g;
        let (symbol, name, place) = self.sign(b)?;
        let mut s = head(symbol, &name, &place) + &self.output(b);
        if let Building::Port(i) = b {
            return Some(s + &self.port_work(i));
        }
        if let Building::Site(a, n) = b
            && self.layer == 3
            && g.holds_town(&self.w, a)
            && g.sites_at(&self.w, a).get(n) == Some(&Site::Warehouse)
        {
            s += &self.garage(self.w.areas[a].province)
        }
        let go = match b {
            Building::Town(i) => Some((format!("pick:{i}"), "bank", t!("works.open_town"))),
            Building::Farms(i) if g.owns(i) => Some((
                format!("quick:workers:{i}"),
                "people",
                t!("works.send_workers"),
            )),
            Building::Site(a, _) if self.layer == 1 && g.holds_town(&self.w, a) => {
                Some((self.site_link(a), "layers", t!("works.open_warehouse")))
            }
            Building::Site(a, n) if self.layer != 1 && g.controls_site(&self.w, a) => {
                let cmd = match g.sites_at(&self.w, a).get(n) {
                    Some(Site::Plot(slot, _)) => format!("site-details:{a}:{slot}"),
                    _ => format!("inspect-node:{a}"),
                };
                Some((cmd, "map", t!("works.manage")))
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
    /// How a port stands: its state, the siege ships in it and the lanes that start there.
    fn port_state(&self, i: usize) -> String {
        let port = self.g.port(i);
        let (state, note) = match port {
            Some(p) if p.raze.is_some() => (t!("works.burning"), t!("works.torn_down")),
            Some(p) if p.standing => (t!("works.port_open"), t!("works.no_enemy_lands")),
            Some(p) if p.ruined => (t!("works.ruins"), t!("works.enemies_can_land")),
            _ => (t!("word.none"), t!("works.enemies_can_land")),
        };
        let mut s = product(&icon("anchor"), t!("works.port"), state, note);
        // Other governments keep the number of their ships to themselves.
        if matches!(self.layer, 3 | TROOPS) && self.g.owns(i) && self.g.has_port(i) {
            let ships = t!("word.of", port.map_or(0, |p| p.ships), MAX_SHIPS);
            let key = barracks::model("siegeship");
            s += &product(
                &key,
                t!("works.siege_ships"),
                &ships,
                t!("works.siege_ships_note"),
            )
        }
        if let Some(h) = self.w.places[i].harbor {
            let lanes = self.w.areas[h]
                .roads
                .iter()
                .filter(|r| r.way != Way::Road && r.way != Way::Retired)
                .count();
            let note = t!("works.sea_lanes_note", lanes);
            s += &product(
                &icon("map"),
                t!("works.sea_lanes"),
                &lanes.to_string(),
                &note,
            )
        }
        s
    }
    /// What the player can do with a port: build it and its ships, and in the Troops view also
    /// send them, or bring it down.
    fn port_work(&self, i: usize) -> String {
        if self.g.owns(i) {
            self.own_port(i)
        } else if self.layer == TROOPS {
            self.foreign_port(i)
        } else {
            String::new()
        }
    }
    fn harbor_button(&self, action: Action, symbol: &str, label: &str, class: &str) -> String {
        let json = serde_json::to_string(&Command::Harbor(action)).unwrap();
        // The orders of a harbor hold numbers only.
        format!(
            "<button type='button' class='{class}' data-action='act:{json}'>{}<span>{label}</span></button>",
            icon(symbol)
        )
    }
    /// A port or a siege ship to build, with its price and what is missing.
    fn harbor_offer(&self, i: usize, id: &str) -> String {
        let (mesh, name, detail, action) = if id == "port" {
            let text = t!("works.troops_sail_from_here");
            ("port", t!("works.port"), text, Action::Build(i))
        } else {
            let text = t!("works.shells_enemy_ports_from");
            ("siegeship", t!("works.siege_ship"), text, Action::Ship(i))
        };
        let g = &self.g;
        let p = item(id);
        let why = g.harbor_plan(&self.w, i, id).err();
        let button = self.harbor_button(action, "plus", t!("barracks.build"), "tiny fill");
        let time = g.work_minutes(g.region, p.minutes, true);
        format!(
            "<div class='structure'>{}<div><b>{name}</b><small>{detail}</small>{}{}</div>{}</div>",
            barracks::model(mesh),
            self.price_tag(i, p.gold, p.materials(), time),
            why.as_ref().map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            )),
            if why.is_some() {
                button.replacen("<button", "<button disabled", 1)
            } else {
                button
            }
        )
    }
    /// The port among the buildings of a city.
    pub fn harbor_row(&self, i: usize) -> String {
        let g = &self.g;
        let job = g.port(i).and_then(|p| p.job.as_ref());
        if !g.has_port(i) && job.is_none() {
            return self.harbor_offer(i, "port");
        }
        let ships = g.port(i).map_or(0, |p| p.ships);
        let detail = match job {
            Some(j) => format!(
                "{} · {}",
                t!("region.under_construction"),
                duration(j.end - g.now)
            ),
            None if self.layer == TROOPS => t!("count.siege_ships", ships as usize),
            None => t!("works.no_enemy_lands").into(),
        };
        format!(
            "<div class='structure'>{}<div><b>{}</b><small>{detail}</small></div><button class='tiny fill' data-action='building:port:{i}'>{}</button></div>",
            barracks::model(if g.has_port(i) { "port" } else { "ruins" }),
            t!("works.port"),
            t!("word.open")
        )
    }
    fn own_port(&self, i: usize) -> String {
        let g = &self.g;
        let war = self.layer == TROOPS;
        let mut s = String::new();
        if let Some(x) = g.port(i).and_then(|p| p.raze).filter(|_| war) {
            write!(
                s,
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("works.troops_tear_down", REGIONS[x.region]),
                t!("works.left_drive_them_out", duration(x.end - g.now))
            )
            .unwrap()
        }
        for x in g.harbors.raids.iter().filter(|x| war && x.to == i) {
            write!(
                s,
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("works.against_port", self.raid_text(x)),
                t!("works.left", duration(x.end - g.now))
            )
            .unwrap()
        }
        if let Some(job) = g.port(i).and_then(|p| p.job.as_ref()) {
            let name = if job.id == "port" {
                t!("works.port")
            } else {
                t!("works.siege_ship")
            };
            write!(
                s,
                "<div class='job'><div><b>{name}</b><small>{}</small><div class='track'><i style='width:{}%'></i></div></div></div><div class='duo'>{}{}</div>",
                duration(job.end - g.now),
                (g.now - job.start) * 100 / (job.end - job.start).max(1),
                self.harbor_button(Action::Cancel(i, job.key), "close", t!("word.cancel"), "secondary"),
                self.harbor_button(
                    Action::Rush(i, job.key),
                    "token",
                    &format!("{} · {}", t!("word.finish"), job.paid.rush_tokens),
                    "primary"
                )
            )
            .unwrap()
        } else if !g.has_port(i) {
            s += &self.harbor_offer(i, "port")
        } else if war || self.layer == 3 {
            write!(s, "<h3>{}</h3>", t!("barracks.new_units")).unwrap();
            s += &self.harbor_offer(i, "siege_ship")
        }
        if !war {
            return s;
        }
        for x in g.harbors.raids.iter().filter(|x| x.from == i) {
            if x.region == g.region {
                s += &self.raid_row(x)
            }
        }
        let ships = g.port(i).map_or(0, |p| p.ships);
        if ships > 0 {
            let targets = self.targets(i, ships);
            if targets.is_empty() {
                s += &format!("<p class='tip'>{}</p>", t!("works.no_enemy_port_within"))
            } else {
                s += &format!("<h3>{}</h3>", t!("works.ports_shell"))
            }
            for (to, time) in targets.into_iter().take(3) {
                let owner = g.provinces[to].owner;
                let war = g.diplomacy.at_war(g.region, owner);
                write!(
                    s,
                    "<button class='row' data-action='building:port:{to}'>{}<div><b>{}</b><small>{}{}</small></div><strong>{}</strong>{}</button>",
                    icon("anchor"),
                    self.w.places[to].city(),
                    REGIONS[owner],
                    if war {
                        format!(" · {}", t!("works.at_war"))
                    } else {
                        String::new()
                    },
                    duration(time),
                    icon("right")
                )
                .unwrap()
            }
        }
        s
    }
    /// Enemy ports the ships of a port can sail to, those of wars under way and close ones first.
    fn targets(&self, from: usize, ships: u32) -> Vec<(usize, i64)> {
        let g = &self.g;
        let mut list: Vec<(usize, i64)> = (0..self.w.places.len())
            .filter(|&to| g.has_port(to) && !g.owns(to))
            .filter_map(|to| Some((to, g.raid_plan(&self.w, from, to, ships).ok()?.1)))
            .collect();
        list.sort_by_key(|&(to, time)| {
            (!g.diplomacy.at_war(g.region, g.provinces[to].owner), time)
        });
        list
    }
    fn raid_row(&self, x: &Raid) -> String {
        let left = duration(x.end - self.g.now);
        let recall = if x.phase == Phase::Returning {
            String::new()
        } else {
            self.harbor_button(
                Action::Recall(x.id),
                "stop",
                t!("command.call_back"),
                "tiny",
            )
        };
        format!(
            "<div class='oprow'><span><b>{}</b><br><small>{}</small></span>{recall}</div>",
            self.raid_text(x),
            t!("time.left", left)
        )
    }
    /// What siege ships are doing, in one line.
    pub fn raid_text(&self, x: &Raid) -> String {
        let ships = t!("count.siege_ships", x.ships as usize);
        let city = |i: usize| self.w.places[i].city();
        match x.phase {
            Phase::Sailing => t!("works.bound", ships, city(x.to)),
            Phase::Shelling => t!("works.shelling", ships, city(x.to)),
            Phase::Returning => t!("works.sailing_home", ships, city(x.from)),
        }
    }
    /// The ways to bring down a foreign port, or to use it.
    fn foreign_port(&self, i: usize) -> String {
        let g = &self.g;
        let r = g.region;
        let owner = g.provinces[i].owner;
        let city = self.w.places[i].city();
        let mut s = String::new();
        if !g.has_port(i) {
            write!(
                s,
                "<p class='tip'>{}</p>",
                t!("works.no_port_protects_shore", city)
            )
            .unwrap();
            return s;
        }
        if g.may_board(r, i) {
            return format!("<p class='tip'>{}</p>", t!("works.troops_may_use_port"));
        }
        let raids: Vec<_> = g
            .harbors
            .raids
            .iter()
            .filter(|x| x.to == i && x.region == r)
            .collect();
        if let Some(x) = g.port(i).and_then(|p| p.raze) {
            write!(
                s,
                "<p class='tip'>{}</p>",
                t!(
                    "works.troops_tear_down_left",
                    REGIONS[x.region],
                    duration(x.end - g.now)
                )
            )
            .unwrap()
        } else {
            match g.raze_plan(&self.w, i) {
                Ok((_, time)) => {
                    let label = format!("{} · {}", t!("works.tear_down"), duration(time));
                    let button = self.harbor_button(Action::Raze(i), "swords", &label, "danger");
                    write!(s, "<div class='duo'>{button}</div>").unwrap()
                }
                Err(why) if raids.is_empty() => write!(
                    s,
                    "<p class='tip'>{}</p>",
                    t!("works.no_troops_can_land", why)
                )
                .unwrap(),
                Err(_) => (),
            }
        }
        let bound = !raids.is_empty();
        for x in raids {
            s += &self.raid_row(x)
        }
        // The nearest own port with ships comes first.
        let mut fleets: Vec<(usize, u32, i64)> = (0..self.w.places.len())
            .filter(|&k| g.owns(k))
            .filter_map(|k| {
                let ships = g.port(k)?.ships;
                let (_, time) = g.raid_plan(&self.w, k, i, ships).ok()?;
                Some((k, ships, time))
            })
            .collect();
        fleets.sort_by_key(|f| f.2);
        if fleets.is_empty() {
            let any = g
                .harbors
                .ports
                .iter()
                .any(|(&k, p)| g.owns(k) && p.ships > 0);
            let missing = match g.hostility_check(r, owner) {
                Err(why) if any => why,
                _ if any || bound => String::new(),
                _ => t!("works.siege_ships_can_shell").into(),
            };
            if !missing.is_empty() {
                write!(s, "<p class='tip'>{missing}.</p>").unwrap()
            }
            return s;
        }
        s += &self.war_note(owner);
        s += &self.peace_note(&[owner]);
        for (from, ships, time) in fleets.into_iter().take(3) {
            let price = g.scale.mission_cost(Mission::Attack, ships).0;
            let label = format!(
                "{} · {} · {}",
                t!("works.shell_from", ships, self.w.places[from].city()),
                duration(time + shelling_minutes(ships)),
                t!("treaty.gold", price)
            );
            let order = Action::Bombard { from, to: i, ships };
            write!(
                s,
                "<div class='duo'>{}</div>",
                self.harbor_button(order, "anchor", &label, "danger")
            )
            .unwrap()
        }
        s
    }
    pub fn building_note(&self, b: Building) -> Option<String> {
        let (symbol, name, place) = self.sign(b)?;
        Some(caption(symbol, &name, &place, "") + &self.output(b))
    }
}
