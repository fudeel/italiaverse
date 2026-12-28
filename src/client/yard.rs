//! What can be built. The panel on the right lists it for the intersection that is selected, or
//! for all of them. In that case the intersection follows on the map, with a long press. Each has
//! room for one thing, so the panel of one that is taken shows what stands there instead.
use super::*;
use crate::{
    catalog::{BUILDINGS, item},
    network::{Site, SiteAction},
};
use std::fmt::Write;

/// What the player can place at an intersection, by its name in the catalog.
const WORKS: [&str; 9] = [
    "barracks",
    "motor_pool",
    "arsenal",
    "radar",
    "bunker",
    "barricade",
    "trap",
    "market_hall",
    "fountains",
];

/// Where the buildings of a list are for.
#[derive(Clone, Copy, PartialEq)]
pub enum Lot {
    Crossing(usize),
    /// Any intersection of a province.
    Town(usize),
    /// Any intersection of the player.
    Anywhere,
}

impl App {
    /// The model, the name and the use of something to place.
    pub fn blueprint(&self, id: &str) -> Option<(&'static str, &'static str, String)> {
        Some(match id {
            "market_hall" => ("bank", t!("site.market_hall"), happiness::market()),
            "fountains" => (
                "fountain",
                t!("site.public_fountains"),
                t!("happiness.one_happiness", "+8"),
            ),
            "barricade" => (
                "barricade",
                t!("site.barricade"),
                t!("region.15_defense_at_crossing").into(),
            ),
            "trap" => (
                "trap",
                t!("site.trap"),
                t!("barracks.stops_one_attacker").into(),
            ),
            _ => {
                let kind = KINDS[BUILDINGS.iter().position(|v| *v == id)?];
                let use_of = barracks::purpose(kind, self.g.scale);
                (kind.model(), kind.name(), use_of)
            }
        })
    }
    /// A free intersection that can take a building, or why there is none. The selected province
    /// comes before the others.
    pub fn find_lot(&self, id: &str, lot: Lot) -> Result<usize, String> {
        let here = match lot {
            Lot::Crossing(a) => return self.placement_order(a, id).map(|_| a),
            Lot::Town(i) => i,
            Lot::Anywhere => self.selected,
        };
        let rest = (0..self.w.places.len()).filter(|&i| i != here && lot == Lot::Anywhere);
        let mut why = None;
        for i in std::iter::once(here)
            .chain(rest)
            .filter(|&i| self.g.owns(i))
        {
            // What a building needs is the same at all of a province.
            let mut areas = self.w.places[i].areas.iter().copied();
            let Some(a) = areas.find(|&a| self.free(a)) else {
                continue;
            };
            match self.placement_order(a, id) {
                Ok(_) => return Ok(a),
                Err(e) => why = why.or(Some(e)),
            }
        }
        Err(why.unwrap_or_else(|| t!("yard.none_free").into()))
    }
    /// Whether the player can build at an intersection.
    pub fn free(&self, a: usize) -> bool {
        self.g.controls_site(&self.w, a) && self.g.vacant(&self.w, a).is_ok()
    }
    /// What can be built there: first what can start now, then the rest with what is missing.
    pub fn works(&self, lot: Lot) -> String {
        let g = &self.g;
        let (mut ready, mut blocked) = (String::new(), String::new());
        for id in WORKS {
            // They serve the people, so they are not among the troops.
            if self.layer == TROOPS && matches!(id, "market_hall" | "fountains") {
                continue;
            }
            let Some((model, name, note)) = self.blueprint(id) else {
                continue;
            };
            let kind = BUILDINGS.iter().position(|v| *v == id).map(|k| KINDS[k]);
            // The panel of a province lists the buildings it has above these.
            if let (Lot::Town(i), Some(k)) = (lot, kind)
                && k != Kind::Tower
                && g.camps[i].slot(k).is_some()
            {
                continue;
            }
            let found = self.find_lot(id, lot);
            // Local goods come from the province of the intersection.
            let i = match (lot, &found) {
                (Lot::Crossing(a), _) => self.w.areas[a].province,
                (_, Ok(a)) => self.w.areas[*a].province,
                (Lot::Town(i), _) => i,
                _ => self.selected,
            };
            let price = match kind {
                Some(k) => self.quote_label(i, Task::Build(0, k)),
                None => {
                    let p = item(id);
                    let time = g.network.regions[g.region].minutes(p.minutes, true);
                    self.price_tag(i, p.gold, p.materials(), time)
                }
            };
            let (order, label) = match lot {
                Lot::Crossing(_) => ("site", t!("barracks.build")),
                _ => ("place", t!("yard.place")),
            };
            let (out, off, why) = match &found {
                Ok(_) => (&mut ready, "", String::new()),
                Err(why) => (
                    &mut blocked,
                    "disabled",
                    format!("<small class='missing'>{why}</small>"),
                ),
            };
            write!(
                out,
                "<div class='structure'>{}<div><b>{name}</b><small>{note}</small>{price}{why}</div><button type='button' class='tiny fill' data-action='{order}:{id}' {off}>{label}</button></div>",
                barracks::model(model)
            )
            .unwrap()
        }
        let mut s = String::new();
        for (title, list) in [(t!("yard.ready"), ready), (t!("yard.blocked"), blocked)] {
            if !list.is_empty() {
                write!(s, "<h3>{title}</h3>{list}").unwrap()
            }
        }
        s
    }
    /// How many buildings an intersection can take now.
    pub fn openings(&self, a: usize) -> usize {
        let works = WORKS.iter();
        works
            .filter(|id| self.placement_order(a, id).is_ok())
            .count()
    }
    /// The button of the Region view. A free intersection that is selected gets the building.
    pub fn open_yard(&mut self) {
        if let Some(a) = self.node.filter(|&a| self.free(a)) {
            return self.select_action("inspect-node", "", a);
        }
        self.open("");
        self.deselect();
        self.layer = 3;
        if !self.g.owns(self.selected) {
            self.selected = self.g.home(&self.w)
        }
        self.yard = true;
        self.show = true;
        self.redraw()
    }
    /// The list of the button, with what stands only in a main town at its end.
    pub fn yard_panel(&self) -> String {
        let i = self.selected;
        let mut s = format!(
            "<div class='scene'>{}<div><div><small>{}</small><h1>{}</h1></div></div></div><section class='details' data-scroll id='yard'><p class='tip'>{}</p>",
            barracks::model("worker"),
            REGIONS[self.g.region],
            t!("barracks.build"),
            t!("yard.choose_then_hold")
        );
        s += &self.works(Lot::Anywhere);
        let city = self.w.places[i].city();
        write!(s, "<h3>{} · {city}</h3>", t!("yard.in_town")).unwrap();
        s += &self.depot_row();
        if self.w.places[i].harbor.is_some() {
            s += &self.harbor_row(i)
        }
        s + "</section>"
    }
    /// The work under way at an intersection and the buildings that stand there.
    fn on_site(&self, a: usize) -> String {
        let g = &self.g;
        let i = self.w.areas[a].province;
        let camp = &g.camps[i];
        let mut s = String::new();
        if let Some(job) = g.network.nodes.get(&a).and_then(|n| n.job.as_ref()) {
            s += &self.job_bar(a, job)
        }
        for (k, job) in camp.queue.iter().enumerate() {
            let slot = job.task.site().filter(|_| job.task.construction());
            if slot.is_some_and(|slot| camp.sites[slot] == Some(a)) {
                s += &self.job_row(k)
            }
        }
        let civic = &g.provinces[i].civic;
        for (k, symbol) in [(Project::Market, "bank"), (Project::Water, "happy")] {
            if civic.sites[k as usize] == Some(a) {
                s += &self.civic_job(k, symbol).unwrap_or_default()
            }
        }
        for site in self.sites_here(a) {
            let model = barracks::model(site.model());
            let (name, id) = match site {
                Site::Plot(_, b) => (
                    format!("{} · {}", site.name(), t!("camp.grade", b.level)),
                    BUILDINGS[b.kind as usize],
                ),
                Site::Market => (site.name().into(), "market_hall"),
                Site::Fountains => (site.name().into(), "fountains"),
                Site::Barricade => (site.name().into(), "barricade"),
                Site::Trap => (site.name().into(), "trap"),
                Site::Warehouse => continue,
            };
            let note = self.blueprint(id).map_or(String::new(), |b| b.2);
            // A building has a page of its own. The others only stand there.
            let (manage, raze) = match site {
                Site::Plot(slot, _) => (
                    format!(
                        "<button type='button' class='tiny' data-action='manage-site:{slot}'>{}</button>",
                        t!("works.manage")
                    ),
                    String::new(),
                ),
                _ => (String::new(), self.razing(a, site)),
            };
            write!(
                s,
                "<div class='structure'>{model}<div><b>{name}</b><small>{note}</small></div>{manage}</div>{raze}"
            )
            .unwrap()
        }
        s
    }
    /// The way to make room for something else, folded away.
    fn razing(&self, a: usize, site: Site) -> String {
        format!(
            "<details class='roads'><summary>{}</summary><p class='tip'>{}</p>{}</details>",
            t!("barracks.demolish"),
            t!("barracks.you_get_nothing_back"),
            ui::button(
                &self.manage(a, site, SiteAction::Demolish),
                "close",
                t!("barracks.demolish"),
                "danger"
            )
        )
    }
    /// An intersection: what stands there or, while it is free, what can be built there.
    pub fn junction_panel(&self, a: usize) -> String {
        let g = &self.g;
        let area = &self.w.areas[a];
        let i = area.province;
        let mut s = format!(
            "<div class='scene'><div><div><small>{} · {}</small><h1>{}</h1></div></div></div><section class='details' data-scroll id='junction-{a}'>",
            self.w.places[i].city(),
            t!("region.intersection"),
            area.name
        );
        if self.layer == TROOPS {
            s += &self.crossing_troops(a)
        }
        if !g.owns(i) {
            let holder = REGIONS[g.military_owner(&self.w, a)];
            return s + &format!(
                "<p class='tip'>{}</p></section>",
                t!("yard.held_by", holder)
            );
        }
        if !g.controls_site(&self.w, a) {
            return s + &format!(
                "<p class='missing'>{}</p></section>",
                t!("region.enemies_hold_retake_use")
            );
        }
        let built = self.on_site(a);
        if !built.is_empty() {
            write!(s, "<h3>{}</h3>{built}", t!("yard.here")).unwrap()
        }
        if self.free(a) {
            s += &self.works(Lot::Crossing(a))
        } else {
            write!(s, "<p class='tip'>{}</p>", t!("yard.one_thing")).unwrap()
        }
        let city = self.w.places[i].city();
        s + &ui::button(&format!("pick:{i}"), "map", city, "secondary") + "</section>"
    }
}
