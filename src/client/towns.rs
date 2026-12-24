//! Municipalities on the map. Each local area is drawn as the union of its comuni, and from
//! `TOWNS` pixels per map unit the comuni show their borders, their names and a note under the
//! pointer. Borders and names cover the view and a margin around it, and follow the camera.
use super::{App, html, map::path};
use crate::geo::{Point, REGIONS, World};
use std::fmt::Write;

/// From this zoom the map shows municipal borders, names and hover targets.
pub const TOWNS: f32 = 6.;

/// The outline of every area: its comuni once they have loaded, else its Voronoi cell.
/// Harbors and the sea keep their own shapes.
pub fn shapes(w: &World) -> Vec<String> {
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
/// One target per comune. It picks and takes drops for its province, and its note names it.
pub fn targets(w: &World) {
    let mut s = String::new();
    for (j, c) in w.comuni.iter().enumerate() {
        let d: String = w.comune_shape(j).iter().map(|r| path(r, true)).collect();
        let p = c.province;
        write!(
            s,
            r#"<path d="{d}" data-action="pick:{p}" data-drop="pick:{p}" data-peek="comune:{j}"/>"#
        )
        .unwrap()
    }
    html("comuni", &s)
}
impl App {
    /// Load the municipalities: areas take their outlines from them and the map gains targets.
    pub fn municipalities(&mut self, data: &str) {
        self.w.municipalities(data);
        self.shapes = shapes(&self.w);
        let defs: String = self
            .shapes
            .iter()
            .enumerate()
            .filter(|&(k, _)| self.w.land(k))
            .map(|(k, d)| format!(r#"<path id="a{k}" d="{d}"/>"#))
            .collect();
        html("shapes", &defs);
        self.follow_borders(true);
        targets(&self.w);
    }
    /// Whether a point of the screen-aligned map lies in the view or the margin around it.
    fn near(&self, (x, y): Point) -> bool {
        let z = self.scale;
        let (cx, cy) = self.center;
        (x - cx).abs() < self.width / z && (y - cy).abs() < self.height / z
    }
    /// Borders between comuni in and around the view, where the player may see the land.
    /// Borders between local areas are drawn by `veil` with the areas themselves.
    pub fn town_lines(&self) {
        let w = &self.w;
        let mut d = String::new();
        if self.scale >= TOWNS && self.tracking.is_none() {
            for arc in &w.comune_arcs {
                let [a, b] = arc.sides[..] else { continue };
                let (a, b) = (&w.comuni[a], &w.comuni[b]);
                if a.area == b.area
                    && self.shows(a.area)
                    && arc.points.iter().any(|&p| self.near(self.project(p)))
                {
                    d += &path(&arc.points, false)
                }
            }
        }
        html(
            "townlines",
            &if d.is_empty() {
                d
            } else {
                format!(r#"<path d="{d}"/>"#)
            },
        );
    }
    /// Names of the comuni in and around the view, larger ones first. A name that would spill
    /// far over its comune waits until the camera comes closer.
    pub fn town_names(&self, boxes: &mut Vec<(f32, f32, f32, f32)>, names: &mut String) {
        let z = self.scale;
        if z < TOWNS {
            return;
        }
        self.named.set(self.center);
        let w = &self.w;
        let mut near: Vec<(usize, Point)> = (0..w.comuni.len())
            .filter(|&j| w.comuni[j].size > 0. && self.shows(w.comuni[j].area))
            .map(|j| (j, self.project(w.comuni[j].label)))
            .filter(|&(_, p)| self.near(p))
            .collect();
        near.sort_by(|a, b| w.comuni[b.0].size.total_cmp(&w.comuni[a.0].size));
        for (j, (x, y)) in near.into_iter().take(500) {
            let c = &w.comuni[j];
            let width = c.name.chars().count() as f32 * 5.4 + 6.;
            let (tx, ty) = (x * z, y * z);
            if c.size.sqrt() * z < width * 0.55
                || boxes.iter().any(|&(a, b, w, h)| {
                    (a - tx).abs() < (w + width) * 0.5 && (b - ty).abs() < (h + 13.) * 0.5
                })
            {
                continue;
            }
            boxes.push((tx, ty, width, 13.));
            write!(
                names,
                r#"<text class="comune" transform="translate({x} {y}) scale({})" y="3.5">{}</text>"#,
                1. / z,
                c.name
            )
            .unwrap();
        }
    }
    /// Panning far enough brings other comuni into view, so their names and borders follow.
    pub fn pan_names(&self) {
        let (x, y) = self.named.get();
        let z = self.scale;
        if z >= TOWNS
            && ((self.center.0 - x).abs() > self.width / z * 0.4
                || (self.center.1 - y).abs() > self.height / z * 0.4)
        {
            self.labels()
        }
    }
    /// The note under the pointer: the comune, its local area, its province and who holds it.
    pub fn comune_note(&self, j: usize) -> Option<String> {
        let c = self.w.comuni.get(j)?;
        let p = &self.w.places[c.province];
        let owner = self.g.provinces[c.province].owner;
        let detail = format!(
            "{} · {} · {}",
            self.w.areas[c.area].name, p.name, REGIONS[owner]
        );
        Some(super::command::caption("map", &c.name, &detail, ""))
    }
}
