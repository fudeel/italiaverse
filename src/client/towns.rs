//! Municipalities on the map. Players only choose provinces, so the comuni themselves stay out of
//! sight. Each local area is drawn as the union of its comuni, and a few of them hold the farms,
//! the logging camps and the mines of their province.
use super::{App, art, attr, html, map::path};
use crate::geo::{Point, World};
use std::fmt::Write;

/// From this zoom the map marks the production sites.
const SITES: f32 = 2.4;

/// The outline of every area: its comuni once they have loaded, else its Voronoi cell.
/// Harbors and the sea keep their own shapes.
fn shapes(w: &World) -> Vec<String> {
    let land: Vec<bool> = (0..w.areas.len())
        .map(|a| !w.comuni.is_empty() && w.places[w.areas[a].province].areas.contains(&a))
        .collect();
    (0..w.areas.len())
        .map(|a| {
            if land[a] {
                w.outline(a).iter().map(|r| path(r, true)).collect()
            } else {
                path(&w.areas[a].cell, true)
            }
        })
        .collect()
}
impl App {
    /// Load the municipalities: areas take their outlines from them and production finds its
    /// sites.
    pub fn municipalities(&mut self, data: &str) {
        self.w.municipalities(data);
        let defs: String = shapes(&self.w)
            .iter()
            .enumerate()
            .filter(|&(k, _)| self.w.land(k))
            .map(|(k, d)| format!(r#"<path id="a{k}" d="{d}"/>"#))
            .collect();
        html("shapes", &defs);
        self.worksites.clear();
        self.settle_worksites();
        self.follow_borders(true);
    }
    /// Find where every province works, again only for those that turned to another good.
    pub fn settle_worksites(&mut self) {
        let old = std::mem::take(&mut self.worksites);
        self.worksites = (0..self.w.places.len())
            .map(|i| {
                let k = self.g.product(&self.w, i);
                match old.get(i) {
                    Some(known) if known.0 == k => known.clone(),
                    _ => (k, self.w.worksites(i, k)),
                }
            })
            .collect();
        let round = |v: f32| (v * 100.).round() / 100.;
        let sites: Vec<_> = self
            .worksites
            .iter()
            .flat_map(|(k, sites)| sites.iter().map(move |&j| (j, k)))
            .map(|(j, k)| {
                let (x, z) = self.w.comuni[j].label;
                (round(x), round(z), k, j)
            })
            .collect();
        attr(
            "world",
            "data-sites",
            &serde_json::to_string(&sites).unwrap(),
        )
    }
    /// A sign over every production site in sight. The Region view keeps to the own land.
    pub fn worksite_markers(&self, s: &mut String) {
        let z = self.scale;
        if z < SITES || self.tracking.is_some() || self.placing.is_some() {
            return;
        }
        for (i, (k, sites)) in self.worksites.iter().enumerate() {
            let own = self.g.owns(i);
            if self.layer != 1 && !own {
                continue;
            }
            let waits = self.g.setup_left(i) > 0;
            for &j in sites.iter().filter(|&&j| self.shows(self.w.comuni[j].area)) {
                let (x, y): Point = self.project(self.w.comuni[j].label);
                // In 3D the sign floats over the buildings of the site.
                let lift = if self.inclined { -9. - 2.6 * z } else { 0. };
                let action = if self.layer == 1 {
                    format!("building:worksite:{j}")
                } else {
                    format!("pick:{i}")
                };
                let hue = if own { "#ffcf77" } else { "#a7c7ed" };
                write!(
                    s,
                    r##"<g class="town worksite" data-action="{action}" data-drop="pick:{i}" data-peek="worksite:{j}" data-waits="{waits}" transform="translate({x} {y}) scale({}) translate(0 {lift})"><circle r="10" fill="#0b2238" stroke="{hue}" stroke-width="1.7"/><use class="good" href="#i-{}" x="-6.5" y="-6.5" width="13" height="13"/></g>"##,
                    1. / z,
                    art::GOOD_ICONS[*k]
                )
                .unwrap()
            }
        }
    }
}
