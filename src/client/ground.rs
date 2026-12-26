//! The ground of the 2D map: shallows along the coast, high land in layers, rivers, and small
//! signs for mountains, woods, fields and farms. The browser draws all of it as plain shapes, so
//! it stays sharp at any zoom and needs no image. Signs of one ink in one part of the map share
//! a path, which keeps the page short and lets the browser skip what is off the screen.
use super::{effects, html, map::path};
use crate::{chart::*, geo::*};
use std::{collections::BTreeMap, fmt::Write};

/// The side of one part of the map, in tenths of a map unit.
const TILE: i32 = 1100;
/// What the signs are drawn with, from the first to the last. `INKS` has the names that
/// `style.css` colors.
#[derive(Clone, Copy)]
enum Ink {
    Wheat,
    Grass,
    Soil,
    Furrow,
    Vine,
    Slope,
    Shade,
    Rock,
    Cliff,
    Snow,
    Wood,
    Leaf,
    Wall,
    Roof,
    Smoke,
    Wave,
}
const INKS: [&str; 16] = [
    "wheat", "grass", "soil", "furrow", "vine", "slope", "shade", "rock", "cliff", "snow", "wood",
    "leaf", "wall", "roof", "smoke", "wave",
];

/// One sign on its place. Its shapes are measured in its own width, upwards from its foot.
struct Pen<'a> {
    out: &'a mut [String; INKS.len()],
    x: f32,
    y: f32,
    size: f32,
}
impl Pen<'_> {
    fn point(&self, (x, y): Point) -> Point {
        (self.x + x * self.size, self.y - y * self.size)
    }
    fn shape(&mut self, ink: Ink, points: &[Point]) {
        for (i, &p) in points.iter().enumerate() {
            let (x, y) = self.point(p);
            let step = if i == 0 { "M" } else { " " };
            write!(self.out[ink as usize], "{step}{x:.1} {y:.1}").unwrap()
        }
        self.out[ink as usize].push('Z')
    }
    fn line(&mut self, ink: Ink, a: Point, b: Point) {
        let ((x, y), (u, v)) = (self.point(a), self.point(b));
        write!(self.out[ink as usize], "M{x:.1} {y:.1}L{u:.1} {v:.1}").unwrap()
    }
    fn dot(&mut self, ink: Ink, at: Point, rx: f32, ry: f32) {
        let (x, y) = self.point((at.0 - rx, at.1));
        let (rx, ry) = (rx * self.size, ry * self.size);
        let d = rx * 2.;
        write!(
            self.out[ink as usize],
            "M{x:.1} {y:.1}a{rx:.2} {ry:.2} 0 1 0 {d:.2} 0a{rx:.2} {ry:.2} 0 1 0 -{d:.2} 0"
        )
        .unwrap()
    }
    fn pine(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.shape(Ink::Wood, &[(x - w, y), (x, y + h), (x + w, y)]);
        self.shape(Ink::Leaf, &[(x - w, y), (x, y + h), (x - w * 0.1, y)])
    }
    fn tree(&mut self, x: f32, y: f32, r: f32) {
        self.dot(Ink::Wood, (x, y + r), r, r);
        self.dot(Ink::Leaf, (x - r * 0.22, y + r * 1.24), r * 0.66, r * 0.62)
    }
    fn cypress(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.dot(Ink::Wood, (x, y + h * 0.5), w, h * 0.5);
        self.dot(Ink::Leaf, (x - w * 0.3, y + h * 0.54), w * 0.5, h * 0.4)
    }
    fn draw(&mut self, kind: i32, look: i32) {
        // No two neighbours are quite the same.
        let turn = if look % 2 == 0 { 1. } else { -1. };
        let bend = (look % 7 - 3) as f32 * 0.018;
        match kind {
            PEAK => {
                let top = (bend, 0.62);
                let notch = [(0.13, 0.4), (0.23, 0.33)];
                let left = [(-0.5, 0.), (-0.3, 0.25), (-0.2, 0.31), top];
                let foot = [
                    (0.5, 0.),
                    (0.12, 0.),
                    (0.19, 0.13),
                    (0.03, 0.22),
                    (0.1, 0.36),
                ];
                self.shape(Ink::Rock, &[&left[..], &notch, &foot[..1]].concat());
                self.shape(Ink::Cliff, &[&[top][..], &notch, &foot].concat());
                let cap = [
                    (0.07, 0.31),
                    (0.01, 0.4),
                    (-0.06, 0.29),
                    (-0.12, 0.38),
                    (-0.2, 0.31),
                ];
                self.shape(Ink::Snow, &[&[top, notch[0]][..], &cap].concat())
            }
            MOUNT => {
                let top = (bend, 0.4);
                let left = [(-0.5, 0.), (-0.33, 0.13), (-0.16, 0.29)];
                let right = [(0.12, 0.31), (0.3, 0.16), (0.5, 0.)];
                self.shape(Ink::Slope, &[&left[..], &[top], &right].concat());
                let fold = [(0.08, 0.), (0.14, 0.09), (0.0, 0.19), (0.05, 0.29)];
                self.shape(Ink::Shade, &[&[top][..], &right, &fold].concat())
            }
            HILL => {
                let round = |x: f32, r: f32, h: f32| {
                    [-1., -0.86, -0.5, 0., 0.5, 0.86, 1.]
                        .map(|t: f32| (x + r * t, h * (1. - t * t).max(0.).sqrt()))
                };
                let hill = round(0., 0.46, 0.26);
                self.shape(Ink::Slope, &hill);
                self.shape(
                    Ink::Shade,
                    &[&hill[3..], &[(0.2, 0.), (0.16, 0.13)]].concat(),
                )
            }
            PINES => {
                self.pine(-0.27 * turn, 0.08, 0.17, 0.42);
                self.pine(0.29 * turn, 0.05, 0.16, 0.38);
                self.pine(0.02, 0., 0.19, 0.5)
            }
            WOOD => {
                self.tree(-0.25 * turn, 0.1, 0.17);
                self.tree(0.24 * turn, 0.08, 0.19);
                self.tree(-0.02, 0., 0.2)
            }
            GROVE => {
                self.cypress(-0.28 * turn, 0.06, 0.085, 0.52);
                self.cypress(-0.08 * turn, 0., 0.08, 0.44);
                self.tree(0.24 * turn, 0.02, 0.17)
            }
            TREES => match look % 3 {
                0 => self.tree(0., 0., 0.26),
                1 => {
                    self.tree(-0.22, 0.05, 0.2);
                    self.tree(0.2, 0., 0.23)
                }
                _ => self.cypress(0., 0., 0.13, 0.7),
            },
            FIELD | VINES => {
                let ink = match look % 5 {
                    _ if kind == VINES => Ink::Grass,
                    0 | 1 => Ink::Wheat,
                    2 | 3 => Ink::Grass,
                    _ => Ink::Soil,
                };
                let at = |u: f32, v: f32| (turn * (-0.46 + 0.68 * u + 0.24 * v), 0.03 + 0.52 * v);
                self.shape(ink, &[at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)]);
                for k in 1..5 {
                    let u = k as f32 / 5.;
                    if kind == VINES {
                        self.line(Ink::Vine, at(u, 0.12), at(u, 0.88))
                    } else {
                        self.line(Ink::Furrow, at(u, 0.06), at(u, 0.94))
                    }
                }
            }
            VOLCANO => {
                let slope = [(-0.5, 0.), (-0.26, 0.2), (-0.12, 0.46)];
                let rim = [(0., 0.42), (0.12, 0.46)];
                let foot = [(0.26, 0.2), (0.5, 0.), (0.1, 0.)];
                self.shape(Ink::Rock, &[&slope[..], &rim, &foot[..2]].concat());
                self.shape(Ink::Cliff, &[&rim[..], &foot, &[(0.13, 0.2)]].concat());
                self.shape(
                    Ink::Roof,
                    &[
                        (-0.12, 0.46),
                        (-0.05, 0.3),
                        (0., 0.36),
                        (0.06, 0.25),
                        (0.12, 0.46),
                        (0., 0.42),
                    ],
                );
                for (x, y, r) in [(0.02, 0.56, 0.06), (0.1, 0.67, 0.085), (0.23, 0.78, 0.11)] {
                    self.dot(Ink::Smoke, (x, y), r, r * 0.8)
                }
            }
            FARM => {
                self.tree(-0.32 * turn, 0.02, 0.15);
                let x = 0.12 * turn;
                let wall = [
                    (x - 0.22, 0.),
                    (x - 0.22, 0.2),
                    (x + 0.22, 0.2),
                    (x + 0.22, 0.),
                ];
                self.shape(Ink::Wall, &wall);
                self.shape(
                    Ink::Roof,
                    &[
                        (x - 0.3, 0.18),
                        (x - 0.1, 0.4),
                        (x + 0.12, 0.4),
                        (x + 0.3, 0.18),
                    ],
                )
            }
            _ => {
                let (x, y) = self.point((-0.5, 0.1));
                let (a, b) = (self.size * 0.125, self.size * 0.13);
                let step = a * 2.;
                write!(
                    self.out[Ink::Wave as usize],
                    "M{x:.1} {y:.1}q{a:.2} -{b:.2} {step:.2} 0t{step:.2} 0 {step:.2} 0"
                )
                .unwrap()
            }
        }
    }
}

/// All signs that show at one zoom.
fn signs(list: &[Sign]) -> String {
    let mut parts = BTreeMap::<_, [String; INKS.len()]>::new();
    for &[kind, x, y, size, look] in list {
        let out = parts
            .entry((y.div_euclid(TILE), x.div_euclid(TILE)))
            .or_default();
        let tenth = |v: i32| v as f32 / 10.;
        let mut pen = Pen {
            out,
            x: tenth(x),
            y: tenth(y),
            size: tenth(size),
        };
        pen.draw(kind, look)
    }
    let mut out = String::new();
    for part in parts.values() {
        for (ink, d) in INKS.iter().zip(part).filter(|(_, d)| !d.is_empty()) {
            write!(out, r#"<path class="{ink}" d="{d}"/>"#).unwrap()
        }
    }
    out
}

/// A closed line through the middles of its sides, bent at its corners.
fn smooth(ring: &[i32]) -> String {
    let points = ring.as_chunks::<2>().0;
    let half = |k: usize| {
        let ([a, b], [u, v]) = (points[k], points[(k + 1) % points.len()]);
        ((a + u) as f32 / 20., (b + v) as f32 / 20.)
    };
    let (x, y) = half(points.len() - 1);
    let mut d = format!("M{x:.1} {y:.1}");
    for (k, [a, b]) in points.iter().enumerate() {
        let (u, v) = half(k);
        let (a, b) = (*a as f32 / 10., *b as f32 / 10.);
        write!(d, "Q{a:.1} {b:.1} {u:.1} {v:.1}").unwrap()
    }
    d + "Z"
}
fn layers(class: &str, bands: &[Vec<Vec<i32>>]) -> String {
    let mut out = String::new();
    for (k, rings) in bands.iter().enumerate() {
        let d: String = rings.iter().map(|r| smooth(r)).collect();
        write!(out, r#"<path class="{class} {class}{k}" d="{d}"/>"#).unwrap()
    }
    out
}
/// The water as wide as it is, and never thinner than a line.
fn streams() -> String {
    let mut d = String::new();
    for river in rivers() {
        let last = river.points.len() - 1;
        // A lake narrows to nothing at both ends. Rivers would be too broad beside the signs.
        let slim = if river.width[0] == 0. { 1. } else { 0.55 };
        let bank = |k: usize, side: f32| {
            let (a, b) = (
                river.points[k.saturating_sub(1)],
                river.points[(k + 1).min(last)],
            );
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let r = side * river.width[k] * slim / dx.hypot(dy).max(0.01);
            (river.points[k].0 - dy * r, river.points[k].1 + dx * r)
        };
        let there = (0..=last).map(|k| bank(k, 1.));
        let back = (0..=last).rev().map(|k| bank(k, -1.));
        d += &path(&there.chain(back).collect::<Vec<_>>(), true)
    }
    format!(r#"<path class="river" d="{d}"/>"#)
}
/// The lines of the globe and a compass rose, in open water west of Sardinia.
fn compass() -> String {
    let mut lines = String::new();
    for k in -8..=9 {
        write!(lines, "M{} -1200V1200", k * 150).unwrap()
    }
    for k in -5..=5 {
        write!(lines, "M-1500 {}H1500", k * 200).unwrap()
    }
    let mut rose = String::new();
    for (count, long, wide, turn) in [(4, 44., 9., 45.), (4, 66., 12., 0.)] {
        for k in 0..count {
            let turn = turn + 90. * k as f32;
            write!(rose, r##"<g transform="rotate({turn})"><path d="M0 0L-{wide} -{wide}L0 -{long}Z"/><path class="dim" d="M0 0L{wide} -{wide}L0 -{long}Z"/></g>"##).unwrap()
        }
    }
    format!(
        r##"<path class="globe" d="{lines}"/><g class="rose" transform="translate(-505 210)"><circle r="52"/><circle r="47"/>{rose}<text y="-72">N</text></g>"##
    )
}
/// Put the ground under and over the land of the provinces, or take it away for the 3D world.
pub fn lay(plain: bool) {
    if !plain {
        return html("chart", "");
    }
    let chart = chart();
    let land: String = effects::abroad().iter().map(|r| path(r, true)).collect();
    html(
        "base",
        &format!(
            r##"<linearGradient id="soils" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="380" y2="640"><stop offset="0" stop-color="#637d72"/><stop offset="1" stop-color="#9a8f6c"/></linearGradient>{}{}<path class="abroad" d="{land}" fill="url(#soils)"/>"##,
            layers("shallow", &chart.shallows),
            compass()
        ),
    );
    html(
        "chart",
        &format!(
            r#"{}{}<g id="far">{}</g><g id="near">{}</g><g id="close">{}</g>"#,
            layers("height", &chart.heights),
            streams(),
            signs(&chart.far),
            signs(&chart.near),
            signs(&chart.close)
        ),
    )
}
