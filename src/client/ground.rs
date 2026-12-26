//! The ground of the 2D map: shallows along the coast, high land in layers, rivers, and small
//! signs for mountains, woods, fields and farms. All of it goes to the page as plain shapes, and
//! `web/brush.js` paints them, so the ground stays sharp at any zoom and needs no image. Signs of
//! one ink in one part of the map share a path, so that the brush can skip what a piece of the
//! map does not show.
use super::{effects, html, map::path};
use crate::{chart::*, geo::*};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

/// The side of one part of the map, in tenths of a map unit.
const TILE: i32 = 1100;
/// What the signs are drawn with, from the first to the last. `INKS` has the names that
/// `web/brush.js` colors.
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

/// All signs that show at one zoom, by the part of the map they are in, with its frame.
fn signs(list: &[Sign]) -> Vec<Value> {
    #[derive(Default)]
    struct Part {
        inks: [String; INKS.len()],
        frame: Option<[f32; 4]>,
    }
    let mut parts = BTreeMap::<_, Part>::new();
    for &[kind, x, y, size, look] in list {
        let part = parts
            .entry((y.div_euclid(TILE), x.div_euclid(TILE)))
            .or_default();
        let tenth = |v: i32| v as f32 / 10.;
        let (x, y, size) = (tenth(x), tenth(y), tenth(size));
        let [l, t, r, b] = part.frame.unwrap_or([x, y, x, y]);
        // No sign is higher than wide or reaches far below its foot.
        part.frame = Some([
            l.min(x - size),
            t.min(y - size),
            r.max(x + size),
            b.max(y + size * 0.3),
        ]);
        let mut pen = Pen {
            out: &mut part.inks,
            x,
            y,
            size,
        };
        pen.draw(kind, look)
    }
    parts
        .values()
        .map(|part| {
            let inks: Vec<_> = INKS
                .iter()
                .zip(&part.inks)
                .filter(|(_, d)| !d.is_empty())
                .collect();
            json!({"frame": part.frame, "inks": inks})
        })
        .collect()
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
/// The outlines of every band, one by one.
fn layers(bands: &[Vec<Vec<i32>>]) -> Vec<Vec<String>> {
    bands
        .iter()
        .map(|rings| rings.iter().map(|r| smooth(r)).collect())
        .collect()
}
/// The water as wide as it is, and never thinner than a line.
fn streams() -> Vec<String> {
    let bed = |river: &River| {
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
        path(&there.chain(back).collect::<Vec<_>>(), true)
    };
    rivers().iter().map(bed).collect()
}
/// The lines of the globe and a compass rose, in open water west of Sardinia: its bright half,
/// its dark half and its rings.
fn compass() -> (String, [String; 3]) {
    let mut lines = String::new();
    for k in -8..=9 {
        write!(lines, "M{} -1200V1200", k * 150).unwrap()
    }
    for k in -5..=5 {
        write!(lines, "M-1500 {}H1500", k * 200).unwrap()
    }
    let (x, y) = (-505., 210.);
    let mut rose = [String::new(), String::new(), String::new()];
    for (count, long, wide, turn) in [(4, 44., 9., 45.), (4, 66., 12., 0.)] {
        for k in 0..count {
            let (s, c) = (turn + 90. * k as f32).to_radians().sin_cos();
            for (half, side) in [-1., 1.].into_iter().enumerate() {
                let wing = [(0., 0.), (wide * side, -wide), (0., -long)]
                    .map(|(u, v): Point| (x + u * c - v * s, y + u * s + v * c));
                rose[half] += &path(&wing, true)
            }
        }
    }
    let north = [
        (-7., 0.),
        (-7., -16.),
        (-3.6, -16.),
        (3.4, -5.6),
        (3.4, -16.),
        (7., -16.),
        (7., 0.),
        (3.6, 0.),
        (-3.4, -10.4),
        (-3.4, 0.),
    ];
    rose[0] += &path(&north.map(|(u, v)| (x + u, y - 72. + v)), true);
    for r in [52., 47.] {
        let d = r * 2.;
        write!(
            rose[2],
            "M{} {y}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0",
            x - r
        )
        .unwrap()
    }
    (lines, rose)
}
/// Give the page the ground of the flat map to paint, or take it away for the 3D world.
pub fn lay(plain: bool) {
    if !plain {
        return html("chart", "");
    }
    let chart = chart();
    let (globe, rose) = compass();
    let abroad: Vec<_> = effects::abroad().iter().map(|r| path(r, true)).collect();
    html("base", "");
    html(
        "chart",
        &json!({
            "shallows": layers(&chart.shallows),
            "globe": globe,
            "rose": rose,
            "abroad": abroad,
            "heights": layers(&chart.heights),
            "rivers": streams(),
            "far": signs(&chart.far),
            "near": signs(&chart.near),
            "close": signs(&chart.close),
        })
        .to_string(),
    )
}
