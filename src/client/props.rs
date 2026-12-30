//! Low-poly scenery in map units: trees, farms, houses, landmarks, resource sites and the
//! small things that move between them. `web/scatter.js` decides where they stand and
//! `web/life.js` sets them in motion. Every shape is built here from a few flat facets.
use super::models::{Model, V};
use std::f32::consts::TAU;

/// Joints the vertex shader in `web/scene.js` knows how to move.
pub(super) mod joint {
    pub const LEFT_LEG: f32 = 1.;
    pub const RIGHT_LEG: f32 = 2.;
    pub const LEFT_ARM: f32 = 3.;
    pub const RIGHT_ARM: f32 = 4.;
    pub const MAST: f32 = 5.;
    pub const RECOIL: f32 = 7.;
    pub const LEAF: f32 = 8.;
    pub const CLOTH: f32 = 9.;
    pub const WINDOW: f32 = 10.;
    pub const BEAM: f32 = 11.;
    pub const DYED: f32 = 12.;
    pub const WHEEL: f32 = 13.;
    pub const LAMP: f32 = 14.;
    pub const BODY: f32 = 15.;
    pub const TRIM: f32 = 16.;
    pub const SPARK: f32 = 17.;
    pub const WING: f32 = 18.;
    pub const HELMET: f32 = 19.;
}
/// Adds the facets of one mesh.
type Draw<'a> = &'a dyn Fn(&mut Model);
const PLASTER: [u32; 5] = [0xf6e3bf, 0xf2cf9a, 0xeebb8f, 0xf7ecd6, 0xe9c88a];
const TILES: [u32; 4] = [0xd0683f, 0xc2573a, 0xdb7d4c, 0xb94f38];
const GLASS: u32 = 0x3d6f8f;
const STONE: u32 = 0xe4d3b0;
const BRICK: u32 = 0xc27a50;
const MARBLE: u32 = 0xf7f1e4;
const TRUNK: u32 = 0x7a5233;

/// The landmark that marks a city. Other towns get a parish church.
pub fn landmark(code: &str) -> Option<&'static str> {
    Some(match code {
        "RM" => "colosseum",
        "VR" => "arena",
        "MI" => "duomo",
        "TO" => "mole",
        "VE" => "campanile",
        "GE" | "RC" | "LI" => "lighthouse",
        "BO" => "towers",
        "FI" => "dome",
        "PI" => "leaning",
        "SI" | "PG" => "torre",
        "NA" => "maschio",
        "PA" | "TP" => "norman",
        "BA" | "LE" | "CT" => "basilica",
        "AO" | "AN" | "RN" | "BN" => "arch",
        "TN" | "TS" | "CB" | "AQ" | "PZ" | "CZ" | "CA" | "FE" => "keep",
        _ => return None,
    })
}
/// Repeatable jitter between 0 and 1.
fn chance(a: usize, b: usize) -> f32 {
    let mut h = (a as u32)
        .wrapping_mul(374761393)
        .wrapping_add((b as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) >> 8) as f32 / 16777216.
}
/// Lighten or darken a packed color.
pub(super) fn tone(c: u32, k: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, s| {
        out | ((((c >> s) & 255) as f32 * k).clamp(0., 255.) as u32) << s
    })
}

impl Model {
    pub(super) fn joint(&mut self, kind: f32, [x, y, z]: V) {
        self.rig = [kind, x, y, z]
    }
    pub(super) fn rigid(&mut self) {
        self.rig = [0.; 4]
    }
    /// A frustum with `n` sides and a closed top.
    pub(super) fn prism(&mut self, [x, y, z]: V, r: f32, end: f32, h: f32, n: usize, c: u32) {
        let at = |i: usize, r: f32, y: f32| {
            let (s, k) = (TAU * (i as f32 + 0.5) / n as f32).sin_cos();
            [x + s * r, y, z + k * r]
        };
        for i in 0..n {
            let shade = tone(c, 0.96 + 0.08 * chance(i, n));
            let (a, b) = (at(i, r, y), at(i + 1, r, y));
            if end <= 0.001 {
                self.triangle(a, b, [x, y + h, z], shade)
            } else {
                let (u, v) = (at(i, end, y + h), at(i + 1, end, y + h));
                self.quad(a, b, v, u, shade);
                self.triangle(u, v, [x, y + h, z], c)
            }
        }
    }
    /// A box whose top is scaled by `k`.
    pub(super) fn taper(&mut self, [x, y, z]: V, [w, h, d]: V, k: f32, c: u32) {
        let at = |i: usize, top: bool| {
            let s = if top { k * 0.5 } else { 0.5 };
            [
                x + w * s * if i == 0 || i == 3 { -1. } else { 1. },
                if top { y + h } else { y },
                z + d * s * if i < 2 { -1. } else { 1. },
            ]
        };
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(at(i, false), at(j, false), at(j, true), at(i, true), c)
        }
        self.quad(at(0, true), at(1, true), at(2, true), at(3, true), c)
    }
    /// A pitched roof with its ridge along x, and the wall under each end.
    pub(super) fn gable(&mut self, [x, y, z]: V, [w, h, d]: V, c: u32, wall: u32) {
        let (a, b, e) = (w * 0.5, d * 0.5, 0.12 * h.min(1.));
        for s in [-1., 1.] {
            self.quad(
                [x - a - e, y - e, z + s * (b + e)],
                [x + a + e, y - e, z + s * (b + e)],
                [x + a + e, y + h, z],
                [x - a - e, y + h, z],
                if s < 0. { tone(c, 0.94) } else { c },
            );
            self.triangle(
                [x + s * a, y, z - b],
                [x + s * a, y, z + b],
                [x + s * a, y + h * 0.92, z],
                wall,
            )
        }
    }
    /// A roof that slopes on all four sides to a ridge of length `ridge`.
    pub(super) fn hip(&mut self, [x, y, z]: V, [w, h, d]: V, ridge: f32, c: u32) {
        let (a, b, r) = (w * 0.5, d * 0.5, ridge * 0.5);
        for s in [-1., 1.] {
            self.quad(
                [x - a, y, z + s * b],
                [x + a, y, z + s * b],
                [x + r, y + h, z],
                [x - r, y + h, z],
                if s < 0. { tone(c, 0.94) } else { c },
            );
            self.triangle(
                [x + s * a, y, z - b],
                [x + s * a, y, z + b],
                [x + s * r, y + h, z],
                tone(c, 0.97),
            )
        }
    }
    /// An irregular boulder, crown of leaves or puff: twenty facets on a squashed ball.
    pub(super) fn blob(&mut self, [x, y, z]: V, [rx, ry, rz]: V, c: u32, seed: usize) {
        const G: f32 = 0.850_65;
        const L: f32 = 0.525_73;
        const P: [V; 12] = [
            [-L, G, 0.],
            [L, G, 0.],
            [-L, -G, 0.],
            [L, -G, 0.],
            [0., -L, G],
            [0., L, G],
            [0., -L, -G],
            [0., L, -G],
            [G, 0., -L],
            [G, 0., L],
            [-G, 0., -L],
            [-G, 0., L],
        ];
        const F: [[usize; 3]; 20] = [
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        let at = |i: usize| {
            let k = 0.86 + 0.28 * chance(i, seed);
            [
                x + P[i][0] * rx * k,
                y + P[i][1] * ry * k,
                z + P[i][2] * rz * k,
            ]
        };
        for (i, f) in F.iter().enumerate() {
            self.triangle(
                at(f[0]),
                at(f[1]),
                at(f[2]),
                tone(c, 0.93 + 0.14 * chance(i, seed + 7)),
            )
        }
    }
    /// Rows of windows on all four sides of a box. They light up at night.
    fn windows(&mut self, [x, y, z]: V, [w, h, d]: V, floors: usize, across: usize) {
        for f in 0..floors {
            let v = y + h * (f as f32 + 0.32) / floors as f32;
            for k in 0..across {
                let u = (k as f32 + 0.5) / across as f32 - 0.5;
                for s in [-1., 1.] {
                    self.rig = [joint::WINDOW, k as f32 + s, f as f32, 0.];
                    let (a, b) = (0.15, 0.24);
                    let q = z + s * (d * 0.5 + 0.02);
                    let p = x + u * w;
                    self.quad(
                        [p - a, v, q],
                        [p + a, v, q],
                        [p + a, v + b, q],
                        [p - a, v + b, q],
                        GLASS,
                    );
                    let q = x + s * (w * 0.5 + 0.02);
                    let p = z + u * d;
                    self.quad(
                        [q, v, p - a],
                        [q, v, p + a],
                        [q, v + b, p + a],
                        [q, v + b, p - a],
                        GLASS,
                    );
                }
            }
        }
        self.rigid()
    }
    fn house(&mut self, [x, z]: [f32; 2], [w, h, d]: V, wall: u32, roof: u32) {
        self.block([x, -0.2, z], [w, h + 0.2, d], wall);
        self.windows(
            [x, 0., z],
            [w, h, d],
            ((h / 0.62) as usize).max(1),
            (w / 0.62) as usize,
        );
        self.gable([x, h, z], [w, 0.34 * d, d], roof, wall);
        self.block(
            [x + w * 0.24, h, z - d * 0.22],
            [0.18, 0.62, 0.18],
            0xb98a68,
        )
    }
    /// A round tower with battlements.
    fn turret(&mut self, [x, y, z]: V, r: f32, h: f32, c: u32) {
        self.prism([x, y, z], r * 1.12, r, h, 8, c);
        self.prism([x, y + h, z], r * 1.22, r * 1.22, 0.26, 8, tone(c, 1.06));
        for i in 0..8 {
            let (s, k) = (TAU * i as f32 / 8.).sin_cos();
            self.block(
                [x + s * r * 1.08, y + h + 0.26, z + k * r * 1.08],
                [0.24, 0.24, 0.24],
                tone(c, 1.06),
            )
        }
    }
    fn dome(&mut self, [x, y, z]: V, r: f32, h: f32, c: u32) {
        for (a, b) in [(0., 0.32), (0.32, 0.64), (0.64, 1.)] {
            let at = |t: f32| (TAU * t / 4.).sin_cos();
            let ((s, k), (u, v)) = (at(a), at(b));
            self.prism([x, y + s * h, z], r * k, r * v, (u - s) * h, 8, c)
        }
    }
    /// Two rings of arches, with part of the outer wall fallen as in Rome.
    fn amphitheatre(&mut self, r: f32, floors: usize, broken: bool) {
        const N: usize = 18;
        self.prism([0., 0., 0.], r * 0.72, r * 0.72, 0.12, N, 0xd9b683);
        for i in 0..N {
            let at = |j: f32, r: f32, y: f32| {
                let (s, c) = (j * TAU / N as f32).sin_cos();
                [c * r, y, s * r * 0.84]
            };
            let levels = if broken && (3..10).contains(&i) {
                floors - 1
            } else {
                floors
            };
            let k = i as f32;
            for f in 0..levels {
                let (y, t) = (f as f32 * 0.66, 0.66);
                let c = tone(0xeccb96, 1. - 0.03 * (f % 2) as f32);
                for (r, c) in [(r, c), (r * 0.80, 0xcfa673)] {
                    self.quad(
                        at(k, r, y),
                        at(k + 0.42, r, y),
                        at(k + 0.42, r, y + t),
                        at(k, r, y + t),
                        c,
                    );
                    self.quad(
                        at(k, r, y + t * 0.68),
                        at(k + 1., r, y + t * 0.68),
                        at(k + 1., r, y + t),
                        at(k, r, y + t),
                        c,
                    );
                    self.quad(
                        at(k + 0.42, r * 0.97, y),
                        at(k + 1., r * 0.97, y),
                        at(k + 1., r * 0.97, y + t * 0.7),
                        at(k + 0.42, r * 0.97, y + t * 0.7),
                        0x8d6244,
                    )
                }
                self.quad(
                    at(k, r, y + t),
                    at(k + 1., r, y + t),
                    at(k + 1., r * 0.8, y + t),
                    at(k, r * 0.8, y + t),
                    0xf6deb0,
                );
            }
            // Seats slope down to the sand.
            self.quad(
                at(k, r * 0.8, 0.95),
                at(k + 1., r * 0.8, 0.95),
                at(k + 1., r * 0.52, 0.14),
                at(k, r * 0.52, 0.14),
                0xdcb884,
            )
        }
    }
}

fn tree(m: &mut Model, x: f32, z: f32, k: f32, seed: usize, kind: &str) {
    m.rigid();
    let leaf = |m: &mut Model| m.joint(joint::LEAF, [x, 0., z]);
    match kind {
        "pine" => {
            m.prism([x, -0.4, z], 0.2 * k, 0.16 * k, 1.3 * k + 0.4, 5, TRUNK);
            leaf(m);
            for (j, (y, r, h)) in [(0.75, 1.30, 1.75), (1.75, 1.02, 1.65), (2.75, 0.72, 1.7)]
                .into_iter()
                .enumerate()
            {
                m.prism(
                    [x, y * k, z],
                    r * k,
                    0.,
                    h * k,
                    6,
                    [0x2f6f49, 0x3b8353, 0x4b9860][j],
                )
            }
        }
        "oak" => {
            m.prism([x, -0.4, z], 0.24 * k, 0.17 * k, 1.5 * k + 0.4, 5, TRUNK);
            leaf(m);
            let c = [0x79ac42, 0x689b3b, 0x8dbb4e][seed % 3];
            m.blob([x, 2.1 * k, z], [1.18 * k, 1.05 * k, 1.1 * k], c, seed);
            m.blob(
                [x + 0.55 * k, 2.75 * k, z - 0.3 * k],
                [0.72 * k, 0.66 * k, 0.72 * k],
                tone(c, 1.1),
                seed + 1,
            );
        }
        "cypress" => {
            m.prism([x, -0.4, z], 0.12 * k, 0.12 * k, 0.8, 5, TRUNK);
            leaf(m);
            m.prism([x, 0.35 * k, z], 0.30 * k, 0.50 * k, 0.9 * k, 6, 0x33693f);
            m.prism([x, 1.25 * k, z], 0.50 * k, 0., 3.1 * k, 6, 0x3e7a49);
        }
        "parasol" => {
            m.rod([x, -0.3, z], [x + 0.25 * k, 2.6 * k, z], 0.17 * k, 0x8a5f3c);
            m.rod(
                [x + 0.12 * k, 1.7 * k, z],
                [x - 0.5 * k, 2.6 * k, z + 0.3 * k],
                0.09 * k,
                0x8a5f3c,
            );
            leaf(m);
            m.blob(
                [x + 0.1 * k, 2.95 * k, z],
                [1.6 * k, 0.52 * k, 1.45 * k],
                0x5a9447,
                seed,
            );
            m.blob(
                [x + 0.2 * k, 3.25 * k, z],
                [1.0 * k, 0.42 * k, 0.95 * k],
                0x6fa753,
                seed + 3,
            );
        }
        "olive" => {
            m.rod([x, -0.3, z], [x + 0.2 * k, 1.0 * k, z], 0.2 * k, 0x86705a);
            leaf(m);
            m.blob(
                [x + 0.15 * k, 1.45 * k, z],
                [0.95 * k, 0.72 * k, 0.9 * k],
                0x9db27c,
                seed,
            );
        }
        _ => {
            for i in 0..5 {
                let (a, b) = (i as f32, i as f32 + 1.);
                m.rod(
                    [x + a * a * 0.018 * k, a * 0.62 * k, z],
                    [x + b * b * 0.018 * k, b * 0.62 * k, z],
                    (0.19 - a * 0.012) * k,
                    0x9a744c,
                )
            }
            leaf(m);
            let top = [x + 0.45 * k, 3.15 * k, z];
            for i in 0..8 {
                let (s, c) = (TAU * i as f32 / 8.).sin_cos();
                let at = |d: f32, y: f32, w: f32| {
                    [
                        top[0] + (c * d - s * w) * k,
                        top[1] + y * k,
                        top[2] + (s * d + c * w) * k,
                    ]
                };
                let green = [0x5c9a45, 0x6cab50][i % 2];
                m.quad(
                    at(0., 0., -0.1),
                    at(0., 0., 0.1),
                    at(0.8, 0.28, 0.24),
                    at(0.8, 0.28, -0.24),
                    green,
                );
                m.triangle(
                    at(0.8, 0.28, 0.24),
                    at(0.8, 0.28, -0.24),
                    at(1.65, -0.45, 0.),
                    green,
                )
            }
        }
    }
    m.rigid()
}
/// The same tree with a quarter of the facets, for when it is a few pixels tall.
fn sapling(m: &mut Model, x: f32, z: f32, k: f32, seed: usize, kind: &str) {
    m.joint(joint::LEAF, [x, 0., z]);
    // Two pyramids, base to base.
    let gem = |m: &mut Model, y: f32, [r, up, down]: V, c: u32| {
        let at = |i: usize| {
            let (s, q) = (TAU * i as f32 / 5.).sin_cos();
            [x + s * r * k, y * k, z + q * r * k]
        };
        for i in 0..5 {
            let c = tone(c, 0.94 + 0.12 * chance(i, seed));
            m.triangle(at(i), at(i + 1), [x, (y + up) * k, z], c);
            m.triangle(at(i), at(i + 1), [x, (y - down) * k, z], tone(c, 0.9));
        }
    };
    match kind {
        "pine" => {
            m.prism([x, 0.6 * k, z], 1.28 * k, 0., 2.6 * k, 5, 0x35784e);
            m.prism([x, 2.1 * k, z], 0.92 * k, 0., 2.35 * k, 5, 0x458f59);
        }
        "cypress" => m.prism([x, 0.1 * k, z], 0.5 * k, 0., 4.2 * k, 5, 0x3b7446),
        "oak" => {
            let c = [0x79ac42, 0x689b3b, 0x8dbb4e][seed % 3];
            m.rod([x, -0.3, z], [x, 1.4 * k, z], 0.2 * k, TRUNK);
            gem(m, 2.15, [1.2, 1.25, 0.95], c)
        }
        "olive" => gem(m, 1.35, [0.98, 0.8, 1.2], 0x9db27c),
        _ => {
            m.rod([x, -0.3, z], [x, 2.7 * k, z], 0.16 * k, 0x8a5f3c);
            gem(m, 2.95, [1.55, 0.72, 0.4], 0x649e4d)
        }
    }
    m.rigid()
}
/// Woods and fields. Each mesh is a small cluster, so a few thousand copies fill Italy.
fn nature(add: &mut dyn FnMut(&str, Draw)) {
    for (key, plan) in [
        (
            "pine",
            &[(0., 0., 1.05), (-2.1, 1.2, 0.8), (1.7, 1.6, 0.72)][..],
        ),
        ("oak", &[(0., 0., 1.), (2.1, 1.1, 0.74), (-1.5, 1.7, 0.62)]),
        (
            "cypress",
            &[(0., 0., 1.05), (1.15, 0.5, 0.85), (-1.0, 0.9, 0.72)],
        ),
        ("parasol", &[(0., 0., 1.), (2.1, 1.4, 0.75)]),
        ("olive", &[(0., 0., 1.), (2., 0.5, 0.85), (0.6, 2., 0.9)]),
        ("palm", &[(0., 0., 1.), (1.4, 1., 0.75)]),
    ] {
        add(key, &|m| {
            for (i, &(x, z, k)) in plan.iter().enumerate() {
                tree(m, x, z, k, i * 5 + key.len(), key)
            }
        });
        if key != "palm" {
            add(&format!("{key}-far"), &|m| {
                for (i, &(x, z, k)) in plan.iter().enumerate() {
                    sapling(m, x, z, k, i * 5 + key.len(), key)
                }
            })
        }
    }
    add("vines-far", &|m| {
        m.joint(joint::LEAF, [0.; 3]);
        for i in 0..5 {
            let c = [0x74a03d, 0x86b04a][i % 2];
            m.taper([0., 0.1, i as f32 * 0.95 - 1.9], [4.4, 0.75, 0.42], 0.92, c)
        }
        m.rigid()
    });
    add("bush", &|m| {
        m.joint(joint::LEAF, [0.; 3]);
        m.blob([0., 0.25, 0.], [0.7, 0.5, 0.6], 0x7aa84a, 3);
        m.blob([0.8, 0.18, 0.4], [0.45, 0.36, 0.45], 0x8fb858, 4);
    });
    add("rock", &|m| {
        m.blob([0., 0.35, 0.], [0.95, 0.85, 0.8], 0xaba397, 11);
        m.blob([0.95, 0.15, 0.5], [0.5, 0.45, 0.5], 0x9a9287, 12);
        m.blob([-0.7, 0.1, 0.7], [0.42, 0.34, 0.4], 0xb8b0a2, 13);
    });
    add("vines", &|m| {
        for i in 0..5 {
            let z = i as f32 * 0.95 - 1.9;
            for x in [-2.1, 0., 2.1] {
                m.block([x, -0.2, z], [0.09, 0.95, 0.09], TRUNK)
            }
            m.joint(joint::LEAF, [0.; 3]);
            for j in 0..4 {
                let x = j as f32 * 1.08 - 1.62;
                m.blob(
                    [x, 0.55, z],
                    [0.66, 0.32, 0.26],
                    [0x74a03d, 0x86b04a][(i + j) % 2],
                    i * 4 + j,
                )
            }
            m.rigid()
        }
    });
    add("crops", &|m| {
        for i in 0..6 {
            let z = i as f32 * 0.72 - 1.8;
            let c = [0xf0cd5d, 0xe3b94b, 0xf5d872][i % 3];
            m.joint(joint::LEAF, [0.; 3]);
            m.taper([0., -0.15, z], [4.4, 0.72, 0.52], 0.9, c);
            m.rigid();
        }
    });
    add("hay", &|m| {
        for (x, z, turn) in [(0., 0., false), (1.6, 0.5, true), (0.5, 1.5, false)] {
            m.cylinder([x, 0.42, z], 0.48, 0.75, turn, 0xe2b957, 0xf2d584)
        }
    });
    add("sheep", &|m| {
        for (i, (x, z)) in [(0., 0.), (1.3, 0.7), (-1.1, 0.9), (0.4, 1.7)]
            .into_iter()
            .enumerate()
        {
            m.blob([x, 0.42, z], [0.42, 0.32, 0.3], 0xfbf7ec, i);
            m.block([x + 0.42, 0.36, z], [0.2, 0.22, 0.2], 0x4b423c);
            for (u, v) in [(-0.2, -0.13), (-0.2, 0.13), (0.2, -0.13), (0.2, 0.13)] {
                m.block([x + u, 0., z + v], [0.07, 0.25, 0.07], 0x4b423c)
            }
        }
    });
    add("trulli", &|m| {
        for (x, z, k) in [(0., 0., 1.), (1.7, 0.4, 0.8), (0.5, 1.6, 0.75)] {
            m.prism([x, -0.2, z], 0.85 * k, 0.8 * k, 0.95 * k + 0.2, 9, 0xfaf6ea);
            m.prism([x, 0.95 * k, z], 0.95 * k, 0.12 * k, 1.35 * k, 9, 0x9c978d);
            m.blob([x, 2.36 * k, z], [0.14, 0.14, 0.14], 0xffffff, 1);
        }
        m.joint(joint::WINDOW, [0.; 3]);
        m.block([0., 0., 0.82], [0.32, 0.6, 0.1], GLASS);
        m.rigid();
    });
    add("farmstead", &|m| {
        m.house([0., 0.], [2.3, 1.15, 1.5], PLASTER[1], TILES[0]);
        m.house([-1.5, 1.6], [1.6, 0.8, 1.1], 0xc98a63, TILES[1]);
        m.prism([1.75, 0., 0.9], 0.45, 0.45, 1.7, 8, 0xd7d9d2);
        m.prism([1.75, 1.7, 0.9], 0.5, 0., 0.5, 8, TILES[3]);
        m.cylinder([0.9, 0.35, 1.9], 0.38, 0.6, true, 0xe2b957, 0xf2d584);
        tree(m, -2.1, -0.4, 0.75, 4, "cypress");
    });
    add("volcano", &|m| {
        // A broken cone in three steps, lava in the crater and down one side.
        const N: usize = 11;
        let rings = [(7.4, -0.6), (5., 1.7), (3.1, 4.3), (1.7, 6.6)];
        let at = |i: usize, j: usize| {
            let (r, y) = rings[j];
            let i = i % N;
            let (s, c) = (TAU * (i as f32 + 0.35 * chance(i, j)) / N as f32).sin_cos();
            let k = 0.9 + 0.2 * chance(i, j + 9);
            [s * r * k, y * (0.92 + 0.14 * chance(i, j + 20)), c * r * k]
        };
        for j in 0..3 {
            for i in 0..N {
                let c = tone(
                    [0x7c8a58, 0x7b6a5a, 0x5b4d47][j],
                    0.92 + 0.16 * chance(i, j + 40),
                );
                m.triangle(at(i, j), at(i + 1, j), at(i + 1, j + 1), c);
                m.triangle(at(i, j), at(i + 1, j + 1), at(i, j + 1), tone(c, 0.95))
            }
        }
        for i in 0..N {
            m.triangle(at(i, 3), at(i + 1, 3), [0., 5.2, 0.], 0x3d3231)
        }
        m.joint(joint::LAMP, [0.; 3]);
        m.prism([0., 5.4, 0.], 1.05, 0.9, 0.12, 7, 0xff7a2e);
        let mut last = [1.2f32, 6.5, 0.9];
        for (x, y, z) in [(1.9, 5.2, 1.7), (2.6, 3.7, 1.9), (3.9, 2.1, 2.8)] {
            m.rod(last, [x, y, z], 0.26, 0xff8f37);
            last = [x, y, z]
        }
        m.rigid();
    });
}
/// Streets. The footprint of a house fits a circle of 1.2 units.
fn town(add: &mut dyn FnMut(&str, Draw)) {
    add("house", &|m| {
        m.house([0., 0.], [1.9, 1.05, 1.45], PLASTER[0], TILES[0])
    });
    add("villa", &|m| {
        m.block([0., -0.2, 0.], [1.7, 1.75, 1.6], PLASTER[2]);
        m.windows([0., 0., 0.], [1.7, 1.5, 1.6], 2, 2);
        m.hip([0., 1.55, 0.], [2., 0.6, 1.9], 0.5, TILES[1]);
        m.block([0.98, -0.1, 0.], [0.4, 0.85, 1.1], PLASTER[3]);
        m.hip([1., 0.75, 0.], [0.6, 0.2, 1.3], 0.1, TILES[2]);
    });
    add("terrace", &|m| {
        for (i, x) in [-0.72, 0., 0.72].into_iter().enumerate() {
            let h = [1.35, 1.65, 1.2][i];
            m.block([x, -0.2, 0.], [0.72, h + 0.2, 1.35], PLASTER[[1, 3, 4][i]]);
            m.windows([x, 0., 0.], [0.72, h, 1.35], 2, 1);
            m.gable(
                [x, h, 0.],
                [0.72, 0.42, 1.35],
                TILES[i],
                PLASTER[[1, 3, 4][i]],
            );
        }
    });
    add("palazzo", &|m| {
        m.block([0., -0.2, 0.], [1.8, 2.35, 1.7], PLASTER[4]);
        m.windows([0., 0., 0.], [1.8, 2.1, 1.7], 3, 3);
        m.block([0., 1.42, 0.], [1.9, 0.09, 1.8], MARBLE);
        m.block([0., 2.12, 0.], [2.02, 0.13, 1.92], MARBLE);
        m.hip([0., 2.25, 0.], [2., 0.5, 1.9], 0.7, TILES[2]);
    });
    // Walls and a roof are enough from far away.
    for (key, [w, h, d], wall, roof) in [
        ("house-far", [1.9, 1.05, 1.45], PLASTER[0], TILES[0]),
        ("villa-far", [1.9, 1.55, 1.6], PLASTER[2], TILES[1]),
        ("terrace-far", [2.16, 1.42, 1.35], PLASTER[3], TILES[1]),
        ("palazzo-far", [1.9, 2.25, 1.8], PLASTER[4], TILES[2]),
    ] {
        add(key, &|m| {
            m.taper([0., -0.2, 0.], [w, h + 0.2, d], 1., wall);
            m.hip([0., h, 0.], [w + 0.1, 0.5, d + 0.1], w * 0.55, roof)
        })
    }
    add("office", &|m| {
        m.block([0., -0.2, 0.], [1.7, 3.5, 1.6], 0xdfe7ea);
        for f in 0..5 {
            m.rig = [joint::WINDOW, f as f32, 1., 0.];
            m.block([0., 0.3 + f as f32 * 0.6, 0.], [1.74, 0.34, 1.64], 0x5f9db8)
        }
        m.rigid();
        m.block([0.3, 3.3, 0.], [0.7, 0.35, 0.8], 0xb9c7cd);
    });
    add("highrise", &|m| {
        m.taper([0., -0.2, 0.], [1.6, 5.9, 1.6], 0.82, 0x79b4c8);
        for f in 0..8 {
            let k = 1. - 0.18 * (f as f32 * 0.68 + 0.5) / 5.9;
            m.rig = [joint::WINDOW, f as f32, 2., 0.];
            m.block(
                [0., 0.35 + f as f32 * 0.66, 0.],
                [1.62 * k, 0.32, 1.62 * k],
                0x4c88a3,
            )
        }
        m.rigid();
        m.block([0., 5.7, 0.], [1.2, 0.25, 1.2], 0xe8f1f3);
        m.block([0.2, 5.9, 0.], [0.12, 1.4, 0.12], 0xe8f1f3);
    });
    add("church", &|m| {
        m.block([0.2, -0.2, 0.], [2.3, 1.6, 1.3], PLASTER[3]);
        m.gable([0.2, 1.4, 0.], [2.3, 0.7, 1.3], TILES[1], PLASTER[3]);
        m.block([-1.05, -0.2, 1.05], [0.75, 3.3, 0.75], PLASTER[1]);
        m.block([-1.05, 2.35, 1.05], [0.62, 0.45, 0.8], 0x6b4a38);
        m.hip([-1.05, 3.1, 1.05], [0.92, 0.85, 0.92], 0., TILES[0]);
        m.joint(joint::WINDOW, [0.; 3]);
        m.prism([1.36, 0.85, 0.], 0.26, 0.26, 0.05, 6, GLASS);
        m.rigid();
        m.block([1.38, 0., 0.], [0.06, 0.7, 0.4], 0x7a4a30);
    });
}
/// One landmark for each famous city, within a circle of three units.
fn landmarks(add: &mut dyn FnMut(&str, Draw)) {
    add("colosseum", &|m| m.amphitheatre(2.75, 4, true));
    add("arena", &|m| m.amphitheatre(2.5, 2, false));
    add("duomo", &|m| {
        m.block([0., -0.2, 0.], [4.6, 2.3, 2.4], MARBLE);
        m.gable([0., 2.1, 0.], [4.6, 1.1, 2.4], 0xe9ddc9, MARBLE);
        m.block([0.4, -0.2, 0.], [1.3, 2.7, 3.6], MARBLE);
        for x in [-2.2, -1.2, -0.2, 0.9, 2.2] {
            for z in [-1.25, 1.25] {
                m.block([x, 0., z], [0.24, 2.6, 0.24], 0xfffaf0);
                m.prism([x, 2.6, z], 0.17, 0., 1.1, 4, 0xfffaf0)
            }
        }
        m.prism([0.4, 2.6, 0.], 0.62, 0.42, 1.1, 8, MARBLE);
        m.prism([0.4, 3.7, 0.], 0.38, 0., 2.6, 6, 0xfffaf0);
        m.blob([0.4, 6.3, 0.], [0.16, 0.24, 0.16], 0xffd25e, 1);
        m.windows([0., 0.3, 0.], [4.6, 1.5, 2.4], 1, 5);
    });
    add("mole", &|m| {
        m.block([0., -0.2, 0.], [2.9, 1.9, 2.9], 0xe5cfa8);
        m.windows([0., 0., 0.], [2.9, 1.7, 2.9], 2, 4);
        m.block([0., 1.7, 0.], [2.3, 1., 2.3], MARBLE);
        m.taper([0., 2.7, 0.], [2.2, 2.1, 2.2], 0.32, 0x8c9aa2);
        m.block([0., 4.8, 0.], [0.7, 0.75, 0.7], MARBLE);
        m.prism([0., 5.5, 0.], 0.32, 0., 2.9, 6, 0xb9c4c8);
    });
    add("campanile", &|m| {
        m.block([-1.3, -0.2, -0.6], [1.05, 5.2, 1.05], BRICK);
        m.block([-1.3, 5., -0.6], [1.2, 0.9, 1.2], MARBLE);
        m.hip([-1.3, 5.9, -0.6], [1.2, 1.7, 1.2], 0., 0x6faa94);
        m.block([0.9, -0.2, 0.5], [3., 1.6, 2.3], 0xf2dcb4);
        for (x, z, r) in [
            (0.9, 0.5, 0.72),
            (-0.1, 0.5, 0.5),
            (1.9, 0.5, 0.5),
            (0.9, 1.3, 0.45),
            (0.9, -0.3, 0.45),
        ] {
            m.prism([x, 1.4, z], r, r, 0.3, 8, MARBLE);
            m.dome([x, 1.7, z], r, r * 1.05, 0x93b5b5)
        }
        m.windows([0.9, 0., 0.5], [3., 1.4, 2.3], 1, 4);
    });
    add("lighthouse", &|m| {
        m.blob([0., 0., 0.], [2.1, 0.8, 1.8], 0xa79c8c, 5);
        m.block([0., 0.4, 0.], [1.3, 2.9, 1.3], 0xf3e4c4);
        m.block([0., 3.3, 0.], [1.7, 0.2, 1.7], MARBLE);
        m.block([0., 3.5, 0.], [0.95, 1.9, 0.95], 0xf3e4c4);
        m.block([0., 5.4, 0.], [1.3, 0.18, 1.3], MARBLE);
        m.joint(joint::LAMP, [0.; 3]);
        m.prism([0., 5.55, 0.], 0.34, 0.34, 0.6, 8, 0xffe08a);
        m.rigid();
        m.prism([0., 6.15, 0.], 0.5, 0., 0.5, 8, TILES[3]);
        m.house([1.6, 1.], [1.2, 0.8, 0.9], PLASTER[3], TILES[0]);
    });
    add("towers", &|m| {
        m.taper([-0.7, -0.2, 0.], [1.05, 7.4, 1.05], 0.82, BRICK);
        m.block([-0.7, 7.2, 0.], [0.95, 0.5, 0.95], tone(BRICK, 1.12));
        m.block([-0.7, 7.7, 0.], [0.5, 0.5, 0.5], tone(BRICK, 0.9));
        // Garisenda leans on nothing.
        let (a, b) = (0.55, 0.45);
        let at = |x: f32, y: f32, z: f32| [1.05 + x + y * 0.09, y, z + 0.5];
        for (p, q) in [
            ((-a, -a), (a, -a)),
            ((a, -a), (a, a)),
            ((a, a), (-a, a)),
            ((-a, a), (-a, -a)),
        ] {
            let k = b / a;
            m.quad(
                at(p.0, -0.2, p.1),
                at(q.0, -0.2, q.1),
                at(q.0 * k, 3.9, q.1 * k),
                at(p.0 * k, 3.9, p.1 * k),
                tone(BRICK, 0.94),
            );
        }
        m.quad(
            at(-b, 3.9, -b),
            at(b, 3.9, -b),
            at(b, 3.9, b),
            at(-b, 3.9, b),
            tone(BRICK, 1.1),
        );
        m.house([0.2, -1.9], [2.4, 1.2, 1.3], PLASTER[2], TILES[1]);
    });
    add("dome", &|m| {
        m.block([-0.9, -0.2, 0.], [3.2, 2.2, 1.7], MARBLE);
        m.gable([-0.9, 2., 0.], [3.2, 0.7, 1.7], TILES[1], MARBLE);
        m.prism([1.2, -0.2, 0.], 1.75, 1.75, 2.1, 8, MARBLE);
        m.prism([1.2, 1.9, 0.], 1.35, 1.35, 0.9, 8, 0xeadfc8);
        m.dome([1.2, 2.8, 0.], 1.42, 1.95, 0xcf5f38);
        m.prism([1.2, 4.7, 0.], 0.26, 0.2, 0.6, 8, MARBLE);
        m.prism([1.2, 5.3, 0.], 0.24, 0., 0.45, 8, 0xffd25e);
        m.block([-2., -0.2, 1.7], [0.8, 4.6, 0.8], 0xf3dfce);
        for y in [1.2, 2.4, 3.6] {
            m.block([-2., y, 1.7], [0.86, 0.12, 0.86], 0x7fa08c)
        }
        m.block([-2., 4.4, 1.7], [0.96, 0.18, 0.96], MARBLE);
    });
    add("leaning", &|m| {
        for f in 0..8 {
            let (y, x) = (f as f32 * 0.68, f as f32 * 0.075);
            m.prism(
                [x, y, 0.],
                0.72,
                0.72,
                0.5,
                10,
                if f % 2 == 0 { 0xfffaf0 } else { 0xeee3cd },
            );
            m.prism([x + 0.05, y + 0.5, 0.], 0.84, 0.84, 0.18, 10, MARBLE)
        }
        m.prism([0.62, 5.5, 0.], 0.52, 0.52, 0.6, 10, MARBLE);
        m.prism([-1.9, -0.2, 1.1], 1.15, 1.15, 1.5, 10, MARBLE);
        m.dome([-1.9, 1.3, 1.1], 1.15, 1.35, 0xd9a183);
    });
    add("torre", &|m| {
        m.block([0.7, -0.2, 0.], [3., 2.2, 1.6], BRICK);
        m.windows([0.7, 0., 0.], [3., 2., 1.6], 2, 4);
        for i in 0..6 {
            m.block([-0.6 + i as f32 * 0.52, 2., 0.72], [0.28, 0.3, 0.16], BRICK)
        }
        m.block([-1.2, -0.2, 0.3], [0.8, 6., 0.8], tone(BRICK, 1.05));
        m.block([-1.2, 5.8, 0.3], [1.12, 0.75, 1.12], MARBLE);
        m.block([-1.2, 6.55, 0.3], [0.5, 0.6, 0.5], MARBLE);
    });
    add("maschio", &|m| {
        m.block([0., -0.2, 0.], [3.4, 2.1, 2.4], 0xc9ad84);
        for (x, z) in [
            (-1.7, -1.2),
            (1.7, -1.2),
            (-1.7, 1.2),
            (0., 1.25),
            (1.7, 1.2),
        ] {
            m.turret([x, -0.2, z], 0.62, 3.3, 0x9a8a76)
        }
        m.block([0.85, 0., 1.28], [0.75, 2.4, 0.2], MARBLE);
        flag(m, [0., 1.9, 0.], 2.4);
    });
    add("norman", &|m| {
        m.block([0., -0.2, 0.], [4.2, 2., 1.8], 0xe9c98f);
        m.windows([0., 0., 0.], [4.2, 1.8, 1.8], 1, 5);
        for x in [-1.1, 0.1, 1.3] {
            m.prism([x, 1.8, 0.], 0.58, 0.58, 0.4, 8, 0xe9c98f);
            m.dome([x, 2.2, 0.], 0.6, 0.72, 0xd9553d)
        }
        m.block([-2.1, -0.2, 1.], [0.85, 4., 0.85], 0xdfba7e);
        m.dome([-2.1, 3.8, 1.], 0.45, 0.6, 0xd9553d);
        tree(m, 1.9, 1.7, 0.85, 1, "palm");
    });
    add("basilica", &|m| {
        m.block([0., -0.2, 0.], [3.8, 2.7, 1.6], MARBLE);
        m.gable([0., 2.5, 0.], [3.8, 0.7, 1.6], 0xd9b98a, MARBLE);
        for s in [-1., 1.] {
            m.block([1.5, -0.2, s * 1.15], [0.9, 4.2, 0.9], 0xf0e2c6);
            m.hip([1.5, 4., s * 1.15], [1., 0.45, 1.], 0., TILES[0]);
            m.block([-0.4, -0.2, s * 1.1], [2.8, 1.5, 0.7], 0xf0e2c6);
        }
        m.joint(joint::WINDOW, [0.; 3]);
        m.block([1.92, 1.5, 0.], [0.05, 0.6, 0.6], GLASS);
        m.rigid();
    });
    add("arch", &|m| {
        for z in [-0.95, 0.95] {
            m.block([0., -0.2, z], [1.4, 2.5, 0.95], STONE)
        }
        m.block([0., 2.1, 0.], [1.5, 1.1, 2.95], STONE);
        m.block([0., 3.2, 0.], [1.75, 0.22, 3.2], MARBLE);
        m.block([0., 3.4, 0.], [1.2, 0.5, 2.3], STONE);
        for z in [-1.5, -0.42, 0.42, 1.5] {
            m.prism([0.8, 0., z], 0.14, 0.12, 2.1, 6, MARBLE)
        }
    });
    add("keep", &|m| {
        m.blob([0., -0.35, 0.], [3., 0.8, 2.6], 0x9fa077, 6);
        m.block([0., 0., 0.], [2.8, 1.7, 2.3], STONE);
        for (x, z) in [(-1.4, -1.1), (1.4, -1.1), (-1.4, 1.1), (1.4, 1.1)] {
            m.turret([x, 0., z], 0.48, 2.4, tone(STONE, 0.95))
        }
        m.block([-0.2, 1.7, -0.2], [1.25, 1.9, 1.25], tone(STONE, 1.05));
        m.hip([-0.2, 3.6, -0.2], [1.5, 0.75, 1.5], 0., TILES[1]);
        m.block([1.42, 0.2, 0.], [0.1, 0.95, 0.6], 0x7a4a30);
        m.windows([-0.2, 1.7, -0.2], [1.25, 1.8, 1.25], 2, 2);
        flag(m, [-0.2, 4.2, -0.2], 1.3);
    });
}
fn flag(m: &mut Model, [x, y, z]: V, h: f32) {
    m.block([x, y, z], [0.09, h, 0.09], 0x7a5b3f);
    // Green, white and red strips ripple together.
    m.rig = [16., x, y + h, z];
    for (i, c) in [0x2f9e62, 0xfdfaf0, 0xd8483c].into_iter().enumerate() {
        let (a, b) = (x + i as f32 * 0.38, x + (i + 1) as f32 * 0.38);
        m.quad(
            [a, y + h - 0.75, z],
            [b, y + h - 0.75, z],
            [b, y + h, z],
            [a, y + h, z],
            c,
        )
    }
    m.rigid();
}
/// Production sites, keyed by the goods order: food, wood, stone, oil, iron, gold, electronics
/// and silicon.
fn sites(add: &mut dyn FnMut(&str, Draw)) {
    add("site0", &|m| {
        m.house([-1.5, -1.3], [1.9, 1.05, 1.4], 0xc4482f, 0xfaf3e3);
        m.prism([0.15, 0., -1.6], 0.42, 0.42, 2.1, 8, 0xe3e7e2);
        m.prism([0.15, 2.1, -1.6], 0.46, 0., 0.5, 8, TILES[0]);
        for i in 0..5 {
            let z = -0.2 + i as f32 * 0.6;
            m.joint(joint::LEAF, [0.; 3]);
            m.taper(
                [0.1, -0.1, z],
                [4.6, 0.62, 0.42],
                0.9,
                [0xf0cd5d, 0xe3b94b, 0x8fbf4e][i % 3],
            );
            m.rigid()
        }
        // A tractor crosses the field.
        m.block([1.5, 0.35, -0.9], [0.9, 0.4, 0.5], 0x2f8f56);
        m.block([1.25, 0.7, -0.9], [0.42, 0.45, 0.46], 0x24404f);
        for (x, r) in [(1.15, 0.36), (1.85, 0.24)] {
            m.cylinder([x, r, -0.9], r, 0.72, true, 0x25292e, 0xf2b13a)
        }
    });
    add("site1", &|m| {
        for (y, z) in [
            (0.28, 0.6),
            (0.28, 1.15),
            (0.28, 1.7),
            (0.78, 0.88),
            (0.78, 1.42),
            (1.25, 1.15),
        ] {
            m.cylinder([0.4, y, z], 0.27, 2.2, false, 0xa9713f, 0xf0c98e)
        }
        m.house([-0.5, -0.9], [1.9, 0.9, 1.2], 0xb27a4a, 0x7d8f58);
        for (x, z) in [(1.4, -0.7), (-1.7, 0.7), (-1.2, 1.7)] {
            m.prism([x, 0., z], 0.3, 0.26, 0.3, 7, 0xd9a867)
        }
        tree(m, 1.7, -1.6, 0.8, 1, "pine");
    });
    add("site2", &|m| {
        // Terraces cut into pale rock, blocks ready to go and the crane that lifts them.
        m.block([-0.7, 0., -1.2], [3., 1.7, 1.1], 0xcfc7b4);
        m.block([-0.9, 0., -0.5], [2.6, 1.05, 0.7], 0xe0d9c8);
        m.block([-1.1, 0., 0.1], [2.1, 0.5, 0.7], 0xeee8da);
        m.blob([0.9, 0.5, -1.4], [0.9, 1.1, 0.8], 0xb8b0a2, 24);
        for (x, y, z) in [
            (-1.4, 0., 1.2),
            (-0.6, 0., 1.35),
            (-1., 0.46, 1.25),
            (0.2, 0., 1.1),
        ] {
            m.block([x, y, z], [0.7, 0.46, 0.55], 0xf4efe4)
        }
        m.block([1.5, 0., 0.7], [0.9, 0.35, 0.9], 0x3c342c);
        m.joint(joint::BEAM, [1.5, 1.9, 0.7]);
        m.block([1.5, 0.35, 0.7], [0.26, 2., 0.26], 0xf2a93b);
        m.rod([1.7, 2.25, 0.7], [-0.4, 2.55, 0.7], 0.1, 0xf2a93b);
        m.rod([-0.3, 2.5, 0.7], [-0.3, 1.3, 0.7], 0.04, 0x3c342c);
        m.block([-0.3, 1., 0.7], [0.42, 0.3, 0.36], 0xf4efe4);
        m.rigid();
    });
    add("site3", &|m| {
        m.block([0., 0., 0.], [3., 0.18, 1.1], 0x8b8f8c);
        for z in [-0.3, 0.3] {
            m.rod([-0.45, 0.1, z], [0., 1.75, 0.], 0.09, 0x3f5a68);
            m.rod([0.45, 0.1, z], [0., 1.75, 0.], 0.09, 0x3f5a68)
        }
        m.joint(joint::BEAM, [0., 1.8, 0.]);
        m.block([0.05, 1.72, 0.], [2.7, 0.22, 0.24], 0xe0583c);
        m.taper([1.42, 1.32, 0.], [0.42, 0.85, 0.3], 0.7, 0xe0583c);
        m.block([-1.2, 1.45, 0.], [0.5, 0.45, 0.5], 0x37424a);
        m.rigid();
        m.block([1.5, 0., 0.], [0.12, 1.2, 0.12], 0x37424a);
        for (x, z) in [(-1.1, -1.3), (0.2, -1.4)] {
            m.prism([x, 0., z], 0.55, 0.55, 1., 9, 0xd8dcda);
            m.prism([x, 0.35, z], 0.57, 0.57, 0.2, 9, 0xe0583c)
        }
    });
    add("site4", &|m| {
        m.blob([-0.5, 0.45, -0.5], [1.6, 1.4, 1.2], 0x8d6b5b, 21);
        m.blob([0.9, 0.3, -0.7], [1., 0.95, 0.9], 0xa26a4d, 22);
        m.block([-0.1, 0., 0.45], [1.1, 1.1, 0.4], 0x7a5233);
        m.block([-0.1, 0., 0.62], [0.7, 0.8, 0.12], 0x2b2320);
        for z in [1.1, 1.45] {
            m.block([0.3, 0., z], [2.4, 0.07, 0.07], 0x6d6f72)
        }
        m.taper([0.9, 0.18, 1.28], [0.75, 0.5, 0.62], 1.2, 0x59646b);
        m.blob([0.9, 0.72, 1.28], [0.36, 0.22, 0.3], 0xb5623c, 23);
    });
    add("site5", &|m| {
        m.blob([-0.3, 0.4, -0.3], [1.5, 1.25, 1.2], 0x9b917f, 31);
        m.blob([1.1, 0.25, 0.3], [0.85, 0.7, 0.8], 0xaaa08c, 32);
        for (i, (x, y, z)) in [
            (-0.9, 1.0, 0.45),
            (0.1, 1.35, 0.3),
            (0.5, 0.75, 0.75),
            (1.4, 0.7, 0.8),
            (-0.2, 0.5, 1.0),
            (1.0, 0.95, -0.1),
        ]
        .into_iter()
        .enumerate()
        {
            m.blob([x, y, z], [0.3, 0.26, 0.28], 0xffcb3d, 33 + i)
        }
        m.block([-1.4, 0., 1.1], [0.8, 0.4, 0.55], 0x7a5233);
        m.blob([-1.4, 0.45, 1.1], [0.36, 0.2, 0.26], 0xffcb3d, 40);
    });
    add("site6", &|m| {
        m.block([0., 0., 0.], [2.8, 1.15, 1.7], 0xe8edee);
        m.block([0., 0.45, 0.], [2.84, 0.3, 1.74], 0x3f9bb0);
        for x in [-0.95, 0., 0.95] {
            m.taper([x, 1.15, 0.], [0.7, 0.32, 1.4], 0.6, 0x9fc6d2)
        }
        m.block([1.15, 1.1, -0.5], [0.14, 1.2, 0.14], 0x9aa7ad);
        m.joint(joint::MAST, [1.15, 0., -0.5]);
        m.prism([1.15, 2.2, -0.5], 0.16, 0.62, 0.32, 8, 0xffffff);
        m.block([1.15, 2.45, -0.5], [0.08, 0.4, 0.08], 0xe0583c);
        m.rigid();
        m.block([-1.7, 0., 0.9], [0.5, 0.5, 0.5], 0xe29b46);
    });
    add("site7", &|m| {
        m.blob([0., 0., 0.], [1.7, 0.45, 1.4], 0x8f8d99, 41);
        for (i, (x, z, h, r)) in [
            (0., 0., 2.2, 0.5),
            (0.8, 0.3, 1.5, 0.36),
            (-0.7, 0.35, 1.7, 0.4),
            (0.25, 0.85, 1.05, 0.3),
            (-0.35, -0.7, 1.3, 0.34),
            (1.2, -0.5, 0.9, 0.26),
        ]
        .into_iter()
        .enumerate()
        {
            let c = [0x8fd3ee, 0xb7e6f5, 0x7ab7e4][i % 3];
            m.prism([x, 0.1, z], r * 0.8, r, h * 0.7, 6, c);
            m.prism([x, 0.1 + h * 0.7, z], r, 0., h * 0.4, 6, tone(c, 1.08))
        }
    });
}
/// Things in motion: clouds, gulls, boats, cars, smoke and sparks.
fn motion(add: &mut dyn FnMut(&str, Draw)) {
    add("cloud", &|m| {
        for (i, (x, y, z, r)) in [
            (0., 0., 0., 4.2),
            (-4.6, -0.5, 0.8, 3.1),
            (4.9, -0.4, -0.5, 3.3),
            (1.8, 1.1, 2., 2.9),
            (-2., 1.2, -1.6, 2.8),
            (8.2, -0.9, 0.4, 1.9),
            (-7.6, -1., 0.2, 1.8),
        ]
        .into_iter()
        .enumerate()
        {
            m.blob([x, y, z], [r, r * 0.62, r * 0.85], 0xfcfdff, 50 + i)
        }
    });
    add("gull", &|m| {
        m.taper([0., -0.12, 0.], [1.1, 0.24, 0.3], 0.7, 0xffffff);
        m.block([0.62, -0.02, 0.], [0.22, 0.09, 0.1], 0xf2a33a);
        for s in [-1., 1.] {
            m.joint(joint::WING, [0., 0.1, s * 0.12]);
            m.quad(
                [0.3, 0.1, s * 0.12],
                [-0.25, 0.1, s * 0.12],
                [-0.3, 0.1, s * 0.95],
                [0.16, 0.1, s * 0.95],
                0xf4f6f8,
            );
            m.triangle(
                [0.16, 0.1, s * 0.95],
                [-0.3, 0.1, s * 0.95],
                [-0.42, 0.1, s * 1.7],
                0x6d7780,
            );
        }
        m.rigid();
    });
    add("sail", &|m| {
        m.hull(3., 1.05, 0.5, 0xb7462f, 0xf5ead3, 0xc98f55);
        m.rod([0.1, 0.4, 0.], [0.1, 3.5, 0.], 0.07, 0x8a5f3c);
        m.triangle(
            [0., 0.9, 0.],
            [0., 3.3, 0.05],
            [-1.35, 0.95, 0.35],
            0xfffdf6,
        );
        m.triangle([0.2, 3.1, 0.], [1.4, 0.75, 0.], [0.25, 0.85, 0.3], 0xf7b64c);
    });
    // A sea mark, where lanes cross.
    add("buoy", &|m| {
        m.prism([0., -0.25, 0.], 0.62, 0.72, 0.6, 8, 0xd8402f);
        m.prism([0., 0.35, 0.], 0.72, 0.3, 0.3, 8, 0xf4efe2);
        m.prism([0., 0.6, 0.], 0.3, 0.15, 1.3, 6, 0xd8402f);
        m.prism([0., 1.15, 0.], 0.235, 0.21, 0.3, 6, 0xf4efe2);
        m.joint(joint::LAMP, [0.; 3]);
        m.prism([0., 1.9, 0.], 0.2, 0.12, 0.34, 6, 0xffe08a);
        m.rigid();
    });
    add("car", &|m| {
        m.joint(joint::DYED, [0.; 3]);
        m.block([0., 0.14, 0.], [1.05, 0.26, 0.5], 0xe05a43);
        m.rigid();
        m.taper([-0.05, 0.4, 0.], [0.62, 0.22, 0.44], 0.8, 0x2c4a5c);
        for x in [-0.32, 0.32] {
            m.block([x, 0.02, 0.], [0.2, 0.2, 0.54], 0x25292e)
        }
        m.joint(joint::LAMP, [0.; 3]);
        m.block([0.53, 0.2, 0.], [0.03, 0.1, 0.42], 0xfff2c0);
        m.rigid();
    });
    add("puff", &|m| {
        m.joint(joint::DYED, [0.; 3]);
        m.blob([0.; 3], [1.; 3], 0xffffff, 61);
        m.rigid()
    });
    add("spark", &|m| {
        m.joint(joint::SPARK, [0.; 3]);
        m.blob([0.; 3], [1.; 3], 0xffffff, 62);
        m.rigid()
    });
    // Units and sieges carry their region's color. One unit here is one screen pixel.
    add("mbanner", &|m| {
        m.block([0., 0., 0.], [3., 96., 3.], 0x6b4a30);
        m.blob([0., 97., 0.], [3.4, 3.4, 3.4], 0xffd25e, 2);
        for i in 0..6 {
            let (a, b) = (2. + i as f32 * 8., 2. + (i + 1) as f32 * 8.);
            // A swallowtail.
            let low = if i == 5 { [62., 72.] } else { [62., 62.] };
            let high = if i == 5 { [94., 84.] } else { [94., 94.] };
            m.joint(joint::CLOTH, [0., 80., 0.]);
            m.quad(
                [a, low[0], 0.],
                [b, low[1], 0.],
                [b, high[1], 0.],
                [a, high[0], 0.],
                0xd0583f,
            );
            // Pale hems keep the cloth apart from any country behind it.
            m.joint(joint::TRIM, [0., 80., 0.]);
            for (edge, out) in [(low, -4.), (high, 4.)] {
                m.quad(
                    [a, edge[0], 0.],
                    [b, edge[1], 0.],
                    [b, edge[1] + out, 0.],
                    [a, edge[0] + out, 0.],
                    0xfff3d6,
                )
            }
        }
        m.rigid();
    });
    // The ground a force holds, one unit across.
    add("mring", &|m| {
        m.joint(joint::DYED, [0.; 3]);
        let at = |i: usize, r: f32, y: f32| {
            let a = i as f32 * TAU / 20.;
            [r * a.cos(), y, r * a.sin()]
        };
        for i in 0..20 {
            m.quad(
                at(i, 0.88, 0.),
                at(i + 1, 0.88, 0.),
                at(i + 1, 1., 0.),
                at(i, 1., 0.),
                0xffffff,
            )
        }
        m.rigid()
    });
}
/// Buildings drawn in map units on a pad of six by five, then scaled into the icon space.
fn pad(m: &mut Model, c: u32) {
    m.taper([0., -0.05, 0.], [6.2, 0.22, 5.], 0.97, c)
}
/// The stone front of a port, its jetty and a breakwater reaching out along x.
fn quay(m: &mut Model) {
    m.block([-1.6, -0.6, 0.], [3.9, 0.8, 5.4], 0xcfc0a0);
    m.block([0.3, -0.6, 0.], [0.25, 0.86, 5.4], 0xa8987c);
    m.block([2., -0.1, -0.9], [3.4, 0.22, 0.7], 0xb98552);
    for x in [1., 2.2, 3.4] {
        m.block([x, -0.6, -0.9], [0.16, 0.6, 0.6], 0x8a5f3c)
    }
    m.taper([2.2, -0.6, 2.3], [3.9, 0.76, 1.1], 0.72, 0xa79f92);
}
/// The town icons of the interface, a sample of the streets on the map.
fn streets(m: &mut Model, kind: &str) {
    let put = |m: &mut Model, x: f32, z: f32, k: f32, draw: &dyn Fn(&mut Model)| {
        let (o, s) = m.frame;
        m.frame = ([o[0] + x * s, o[1], o[2] + z * s], s * k);
        draw(m);
        m.frame = (o, s)
    };
    let (a, b, c, d) = (PLASTER[0], PLASTER[1], PLASTER[2], PLASTER[4]);
    match kind {
        "rome" => {
            put(m, 0.6, 0.9, 0.98, &|m| m.amphitheatre(2.6, 4, true));
            m.house([-2.9, 1.8], [1.6, 1.4, 1.4], b, TILES[0]);
            m.house([-2.7, -0.4], [1.7, 1.9, 1.5], c, TILES[1]);
            m.house([2.9, -2.], [1.7, 1.5, 1.4], a, TILES[2]);
            m.block([-0.9, 0., -2.3], [1.9, 2.2, 1.5], MARBLE);
            m.prism([-0.9, 2.2, -2.3], 0.85, 0.85, 0.7, 8, MARBLE);
            m.dome([-0.9, 2.9, -2.3], 0.9, 1.2, 0x9db9bd);
            m.prism([-0.9, 4.1, -2.3], 0.16, 0., 0.8, 6, 0xffd25e);
            for (x, z) in [(1.4, -2.6), (3.2, 0.2), (-3.4, 3.)] {
                tree(m, x, z, 0.85, 3, "cypress")
            }
        }
        "town" => {
            m.taper([-1.5, 0., -1.5], [1.6, 5., 1.6], 0.84, 0x79b4c8);
            m.block([0.9, 0., -1.9], [1.7, 3.3, 1.5], 0xdfe7ea);
            for f in 0..5 {
                m.block(
                    [0.9, 0.3 + f as f32 * 0.6, -1.9],
                    [1.74, 0.32, 1.54],
                    0x5f9db8,
                );
                m.block(
                    [-1.5, 0.5 + f as f32 * 0.9, -1.5],
                    [1.5, 0.34, 1.5],
                    0x4c88a3,
                )
            }
            m.house([2.6, 0.2], [1.6, 1.5, 1.5], c, TILES[0]);
            m.house([0.5, 0.8], [1.8, 1.9, 1.4], b, TILES[1]);
            m.house([-2.4, 1.1], [1.7, 1.3, 1.5], a, TILES[2]);
            m.house([-0.6, 2.5], [1.5, 1.1, 1.3], d, TILES[0]);
            m.house([1.9, 2.4], [1.6, 1.1, 1.3], a, TILES[3]);
            tree(m, -3.2, 2.7, 0.8, 1, "oak");
            tree(m, 3.4, -1.4, 0.9, 1, "cypress");
        }
        _ => {
            m.block([0.2, 0., -0.8], [2.3, 1.5, 1.4], PLASTER[3]);
            m.gable([0.2, 1.5, -0.8], [2.3, 0.7, 1.4], TILES[1], PLASTER[3]);
            m.block([-1.2, 0., -1.3], [0.9, 3.4, 0.9], b);
            m.hip([-1.2, 3.4, -1.3], [1.1, 0.9, 1.1], 0., TILES[0]);
            m.house([2.5, 0.6], [1.7, 1.2, 1.5], c, TILES[0]);
            m.house([-2.5, 0.9], [1.7, 1.4, 1.5], a, TILES[2]);
            m.house([0.3, 1.9], [1.8, 1.1, 1.4], d, TILES[3]);
            tree(m, 2.3, -1.5, 0.95, 2, "cypress");
            tree(m, -1.4, 2.8, 0.7, 1, "oak");
        }
    }
}
pub(super) fn building(m: &mut Model, key: &str) {
    let wood = 0x9a6a41;
    let crate_box = |m: &mut Model, x: f32, y: f32, z: f32, k: f32| {
        m.block([x, y, z], [k, k, k], 0xd9a867);
        m.block([x, y + k * 0.4, z], [k * 1.04, k * 0.2, k * 1.04], wood)
    };
    match key {
        "rome" | "town" | "suburb" => {
            m.prism([0., -0.05, 0.], 4.6, 4.4, 0.12, 12, 0xcdb98c);
            streets(m, key)
        }
        "hall" => {
            pad(m, 0xd9c79b);
            m.block([0., 0., -0.4], [4.2, 2.4, 2.4], PLASTER[1]);
            m.windows([0., 0.1, -0.4], [4.2, 2.2, 2.4], 2, 5);
            m.hip([0., 2.4, -0.4], [4.5, 0.8, 2.7], 2.4, TILES[1]);
            m.block([0., 0., -0.2], [1.1, 4.1, 1.1], PLASTER[3]);
            m.prism([0., 3.2, 0.36], 0.34, 0.34, 0.02, 10, 0xffffff);
            m.hip([0., 4.1, -0.2], [1.4, 0.8, 1.4], 0., TILES[0]);
            m.block([0., 0., 1.], [1.8, 0.9, 0.7], MARBLE);
            flag(m, [2.3, 0., 1.5], 3.);
        }
        "warehouse" => {
            pad(m, 0xc9bb93);
            for (x, c) in [(-1.3, 0xd98a56), (1.3, 0xe39b63)] {
                m.block([x, 0., -0.4], [2.5, 1.9, 3.], c);
                m.gable([x, 1.9, -0.4], [2.5, 0.9, 3.], 0x4f9d94, c);
                m.block([x, 0., 1.12], [1.5, 1.4, 0.1], 0x2f6d6a);
                m.block([x, 0.6, 1.16], [1.5, 0.12, 0.1], 0xf0d9a4);
            }
            crate_box(m, -2.4, 0., 1.9, 0.75);
            crate_box(m, -1.5, 0., 2., 0.6);
            crate_box(m, -2.3, 0.75, 1.9, 0.5);
            crate_box(m, 2.3, 0., 1.9, 0.7);
        }
        "bank" => {
            pad(m, 0xd9c79b);
            m.block([0., 0., -1.], [4.6, 2., 1.8], PLASTER[2]);
            m.windows([0., 0.6, -1.], [4.6, 1.3, 1.8], 1, 5);
            m.hip([0., 2., -1.], [4.9, 0.7, 2.1], 3., TILES[0]);
            // Market stalls under striped awnings.
            for (i, x) in [-1.9, 0., 1.9].into_iter().enumerate() {
                let c = [0xe0583c, 0x3f9d8c, 0xf0a93c][i];
                m.block([x, 0., 1.1], [1.3, 0.6, 0.8], wood);
                for (k, u) in [-0.4, 0., 0.4].into_iter().enumerate() {
                    m.blob(
                        [x + u, 0.7, 1.1],
                        [0.2, 0.18, 0.2],
                        [0xf2b632, 0xc4412f, 0x7fae3f][(i + k) % 3],
                        k,
                    )
                }
                for k in 0..4 {
                    let (a, b) = (x - 0.8 + k as f32 * 0.4, x - 0.4 + k as f32 * 0.4);
                    m.quad(
                        [a, 1.25, 1.85],
                        [b, 1.25, 1.85],
                        [b, 1.7, 0.55],
                        [a, 1.7, 0.55],
                        if k % 2 == 0 { c } else { 0xfff6e2 },
                    )
                }
                for u in [-0.75, 0.75] {
                    m.block([x + u, 0., 1.75], [0.08, 1.3, 0.08], wood)
                }
            }
        }
        // The sea lies ahead, along x.
        "port" => {
            quay(m);
            m.block([-2.3, 0.2, -1.2], [1.7, 1.5, 2.6], 0xe39b63);
            m.gable([-2.3, 1.7, -1.2], [1.7, 0.8, 2.6], 0x4f9d94, 0xe39b63);
            m.house([-2.4, 1.7], [1.5, 1.6, 1.4], PLASTER[1], TILES[1]);
            // A crane swings over the ship at the jetty.
            for z in [-0.35, 0.35] {
                m.rod([0.1, 0.2, z], [0.35, 3., 0.], 0.11, 0xe8a531);
                m.rod([0.7, 0.2, z], [0.35, 3., 0.], 0.11, 0xe8a531)
            }
            m.rod([-0.9, 2.7, 0.], [2.6, 3.9, 0.], 0.13, 0xe8a531);
            m.block([-0.9, 2.3, 0.], [0.6, 0.55, 0.5], 0x59646b);
            m.rod([2.5, 3.85, 0.], [2.5, 1.9, 0.], 0.03, 0x39444c);
            crate_box(m, 2.5, 1.35, 0., 0.55);
            let (o, s) = m.frame;
            m.frame = (
                [o[0] + 2.7 * s, o[1] - 0.12 * s, o[2] + 0.25 * s],
                s * 0.021,
            );
            m.vessel();
            m.frame = (o, s);
            // The light at the end of the breakwater.
            m.prism([3.6, 0.15, 2.3], 0.5, 0.32, 1.5, 8, 0xfff6e2);
            m.prism([3.6, 1.65, 2.3], 0.33, 0.26, 0.8, 8, 0xd8402f);
            m.prism([3.6, 2.45, 2.3], 0.4, 0.4, 0.1, 8, 0x59646b);
            m.joint(joint::LAMP, [0.; 3]);
            m.prism([3.6, 2.55, 2.3], 0.22, 0.22, 0.35, 8, 0xffe08a);
            m.rigid();
            m.prism([3.6, 2.9, 2.3], 0.36, 0., 0.35, 8, 0xd8402f);
            crate_box(m, -0.7, 0.2, 1.7, 0.6);
            crate_box(m, -0.75, 0.2, -1.6, 0.7);
            flag(m, [-1., 0.2, 2.3], 3.2);
        }
        // What is left of a port after an attack.
        "ruins" => {
            quay(m);
            for (x, z, w, h, d) in [
                (-3., -1.2, 0.25, 1.3, 2.4),
                (-2.2, -2.4, 1.6, 0.8, 0.25),
                (-1.5, -0.6, 0.25, 0.5, 1.),
                (-2.5, 2.2, 1.2, 1., 0.25),
            ] {
                m.block([x, 0.2, z], [w, h, d], 0x7d6a5a)
            }
            m.rod([0.2, 0.2, 0.3], [2.4, 0.9, -0.7], 0.13, 0x9a7430);
            m.rod([0.3, 0.2, -0.4], [1.2, 1.5, 0.2], 0.11, 0x9a7430);
            for (k, (x, z, r)) in [
                (-2.2, -1.3, 0.7),
                (-1.1, 0.6, 0.45),
                (-2., 1.5, 0.55),
                (0.2, -1.5, 0.4),
                (3.5, 2.3, 0.6),
            ]
            .into_iter()
            .enumerate()
            {
                m.blob(
                    [x, 0.25, z],
                    [r, r * 0.6, r * 0.9],
                    [0x5b5048, 0x8a7c6c][k % 2],
                    30 + k,
                )
            }
            let (o, s) = m.frame;
            m.frame = ([o[0] + 2.9 * s, o[1] - 0.3 * s, o[2] + 0.6 * s], s * 0.017);
            m.hull(122., 38., 20., 0x6e4a3e, 0x3b3f45, 0x7f7462);
            m.frame = (o, s);
        }
        "barracks" => {
            pad(m, 0xb9b07c);
            m.house([-0.6, -1.], [3.9, 1.5, 1.7], PLASTER[4], 0x6f8f56);
            // Tents and a palisade around the yard.
            for x in [-1.9, 0.1] {
                m.gable([x, 0.1, 1.3], [1.5, 1.05, 1.3], 0xa9b47a, 0x7d8a55)
            }
            for i in 0..9 {
                m.prism([-2.9 + i as f32 * 0.32, 0., 2.35], 0.12, 0.1, 0.75, 5, wood);
                m.prism([-2.9 + i as f32 * 0.32, 0.75, 2.35], 0.1, 0., 0.2, 5, wood)
            }
            m.block([1.7, 0., 1.3], [0.7, 0.8, 0.12], 0xf0e0b8);
            m.prism([1.7, 0.35, 1.38], 0.22, 0.22, 0.02, 8, 0xd8483c);
            flag(m, [2.5, 0., -0.4], 3.7);
        }
        "stable" => {
            pad(m, 0xaeb29a);
            m.block([-0.2, 0., -0.9], [5., 1.8, 2.2], 0x8aa0a4);
            for x in [-1.8, -0.2, 1.4] {
                m.block([x, 0., 0.24], [1.3, 1.35, 0.1], 0x3f5560);
                m.taper([x, 1.8, -0.9], [1.6, 0.5, 2.2], 0.7, 0x5f7f88)
            }
            let (o, s) = m.frame;
            m.frame = ([o[0] + 0.3 * s, o[1] + 0.15 * s, o[2] + 1.5 * s], s * 0.026);
            m.armor(false);
            m.frame = (o, s);
        }
        "foundry" => {
            pad(m, 0xa99c88);
            m.block([-0.7, 0., -0.7], [3.4, 1.7, 2.4], BRICK);
            m.gable([-0.7, 1.7, -0.7], [3.4, 0.9, 2.4], 0x6b6660, BRICK);
            m.prism([1.6, 0., -1.2], 0.62, 0.42, 4.2, 8, tone(BRICK, 0.92));
            m.prism([1.6, 4.2, -1.2], 0.52, 0.52, 0.25, 8, 0x5b4d47);
            m.joint(joint::LAMP, [0.; 3]);
            m.block([-0.7, 0., 0.52], [1.2, 1., 0.1], 0xff8f37);
            m.rigid();
            for (x, y) in [(1.2, 0.2), (1.7, 0.2), (1.45, 0.62)] {
                m.cylinder([x, y + 0.05, 1.3], 0.2, 1.6, true, 0x4c5560, 0x343b40)
            }
            crate_box(m, -2.3, 0., 1.5, 0.7);
        }
        "tower" => {
            pad(m, 0xb9b07c);
            for (x, z) in [(-0.9, -0.9), (0.9, -0.9), (-0.9, 0.9), (0.9, 0.9)] {
                m.rod([x, 0., z], [x * 0.62, 3.4, z * 0.62], 0.15, wood)
            }
            for z in [-0.8, 0.8] {
                m.rod([-0.85, 0.3, z], [0.7, 2., z * 0.8], 0.09, wood);
                m.rod([0.85, 0.3, z], [-0.7, 2., z * 0.8], 0.09, wood)
            }
            m.block([0., 3.3, 0.], [2., 0.2, 2.], 0xb98552);
            m.block([0., 3.5, 0.], [1.3, 0.9, 1.3], 0xd9c08e);
            m.hip([0., 4.4, 0.], [2., 0.7, 2.], 0., 0x5f7f88);
            m.block([0., 5., 0.], [0.12, 0.8, 0.12], 0x59646b);
            m.joint(joint::MAST, [0., 0., 0.]);
            m.quad(
                [0.1, 5.4, -0.7],
                [0.3, 5.1, -0.5],
                [0.3, 5.1, 0.5],
                [0.1, 5.4, 0.7],
                0xf4f6f8,
            );
            m.quad(
                [0.1, 5.4, -0.7],
                [0.1, 5.4, 0.7],
                [0.3, 6., 0.5],
                [0.3, 6., -0.5],
                0xffffff,
            );
            m.rigid();
            crate_box(m, 1.9, 0., 1.5, 0.6);
        }
        "castle" => {
            pad(m, 0xaeb07c);
            for (x, z, w, d) in [
                (0., -1.7, 4.4, 0.45),
                (0., 1.7, 4.4, 0.45),
                (-2.2, 0., 0.45, 3.4),
                (2.2, 0., 0.45, 3.4),
            ] {
                m.block([x, 0., z], [w, 1.4, d], STONE)
            }
            for (x, z) in [(-2.2, -1.7), (2.2, -1.7), (-2.2, 1.7), (2.2, 1.7)] {
                m.turret([x, 0., z], 0.55, 2.1, tone(STONE, 0.95))
            }
            m.block([0., 0., 1.8], [1., 1.1, 0.5], 0x7a4a30);
            m.block([-0.5, 0., -0.3], [1.8, 2.6, 1.6], tone(STONE, 1.05));
            m.windows([-0.5, 0.6, -0.3], [1.8, 2., 1.6], 2, 2);
            m.prism([-0.5, 2.6, -0.3], 1., 1., 0.25, 8, 0x5f7f88);
            m.joint(joint::MAST, [-0.5, 0., -0.3]);
            m.dome([-0.5, 2.85, -0.3], 0.95, 1.2, 0xf4f6f8);
            m.rigid();
            flag(m, [1., 0., -0.3], 3.9);
        }
        "farm" => {
            pad(m, 0xa8793f);
            m.house([-1.5, -1.2], [2.2, 1.2, 1.5], 0xd9553d, 0xfaf3e3);
            m.prism([0.6, 0., -1.4], 0.5, 0.5, 2.3, 8, 0xe3e7e2);
            m.prism([0.6, 2.3, -1.4], 0.55, 0., 0.6, 8, TILES[0]);
            for i in 0..5 {
                let z = 0.25 + i as f32 * 0.5;
                m.joint(joint::LEAF, [0.; 3]);
                m.taper(
                    [-0.1, 0.1, z],
                    [5.4, 0.55, 0.36],
                    0.9,
                    [0xf0cd5d, 0xe3b94b][i % 2],
                );
                m.rigid()
            }
            tree(m, 2.3, -1.4, 0.9, 1, "oak");
        }
        "forest" => {
            m.prism([0., -0.05, 0.], 3.2, 3., 0.15, 10, 0x7ba04c);
            for (x, z, k) in [
                (-1.6, -0.6, 1.25),
                (0.2, -1.4, 1.5),
                (1.8, -0.3, 1.15),
                (-0.2, 0.3, 1.05),
            ] {
                tree(m, x, z, k, 2, "pine")
            }
            for (y, z) in [(0.3, 1.5), (0.3, 2.1), (0.8, 1.8)] {
                m.cylinder([-0.6, y, z], 0.29, 2.4, false, 0xa9713f, 0xf0c98e)
            }
            m.prism([1.7, 0., 1.6], 0.34, 0.3, 0.35, 7, 0xd9a867);
        }
        "quarry" => {
            m.prism([0., -0.05, 0.], 3.2, 3., 0.15, 10, 0xb5a98c);
            m.blob([-0.9, 1., -1.], [1.7, 1.7, 1.3], 0xb8b0a2, 21);
            m.blob([1.1, 0.7, -1.1], [1.3, 1.2, 1.1], 0xa79f92, 22);
            for (x, y, z) in [
                (-1.7, 0., 1.),
                (-0.9, 0., 1.4),
                (-1.3, 0.55, 1.2),
                (-0.2, 0., 0.9),
            ] {
                m.block([x, y, z], [0.72, 0.55, 0.6], 0xe6dcc6)
            }
            m.block([1.5, 0., 1.2], [1.4, 0.35, 0.9], 0x3c342c);
            m.block([1.4, 0.35, 1.2], [1.1, 0.6, 0.8], 0xf2a93b);
            m.block([1.2, 0.95, 1.2], [0.6, 0.6, 0.7], 0x3d6f8f);
            m.joint(joint::BEAM, [1.8, 0.7, 1.2]);
            m.rod([1.8, 0.7, 1.2], [2.6, 1.9, 1.2], 0.14, 0xf2a93b);
            m.rod([2.6, 1.9, 1.2], [3.1, 0.8, 1.2], 0.12, 0xf2a93b);
            m.block([3.05, 0.5, 1.2], [0.5, 0.4, 0.5], 0x59646b);
            m.rigid();
        }
        "barricade" => {
            for z in [-1.7, 0., 1.7] {
                // Crossed stakes tied to a long beam.
                for s in [-1., 1.] {
                    m.rod(
                        [-0.8, 0., z + s * 0.2],
                        [0.7, 1.9, z - s * 0.2],
                        0.15,
                        0xb98552,
                    );
                    m.rod([0.8, 0., z + s * 0.2], [-0.7, 1.9, z - s * 0.2], 0.15, wood)
                }
            }
            m.cylinder([0., 1.05, 0.], 0.2, 5., true, 0xa9713f, 0xf0c98e);
            for z in [-2.4, -0.85, 0.85, 2.4] {
                m.taper([0.9, 0., z], [0.7, 0.5, 1.1], 0.8, 0xd9c08e);
                m.taper([0.8, 0.45, z], [0.6, 0.4, 0.9], 0.8, 0xc9ad78)
            }
        }
        "trap" => {
            m.prism([0., -0.02, 0.], 2.2, 2., 0.12, 9, 0x7a5a3c);
            m.prism([0., 0.1, 0.], 1.5, 1.4, 0.03, 9, 0x3b2a1e);
            for i in 0..9 {
                let (x, z) = ((i % 3) as f32 - 1., (i / 3) as f32 - 1.);
                m.prism(
                    [x * 0.75, 0.05, z * 0.75],
                    0.13,
                    0.,
                    1.2 + 0.4 * chance(i, 5),
                    5,
                    0xe6dcc6,
                )
            }
            for i in 0..10 {
                let (s, c) = (TAU * i as f32 / 10.).sin_cos();
                m.blob([c * 1.95, 0.12, s * 1.95], [0.36, 0.26, 0.32], 0x9a9287, i)
            }
        }
        "fountain" => {
            m.prism([0., 0., 0.], 2.8, 2.7, 0.55, 8, STONE);
            m.prism([0., 0.55, 0.], 2.35, 2.35, 0.04, 8, 0x4fc3cf);
            m.prism([0., 0.5, 0.], 0.6, 0.35, 1.5, 8, MARBLE);
            m.prism([0., 1.9, 0.], 0.5, 1.4, 0.45, 8, MARBLE);
            m.prism([0., 2.35, 0.], 1.15, 1.15, 0.04, 8, 0x4fc3cf);
            m.prism([0., 2.35, 0.], 0.3, 0.05, 1.5, 6, 0xc9f3f5);
            for i in 0..6 {
                let (s, c) = (TAU * i as f32 / 6.).sin_cos();
                m.rod(
                    [c * 1.3, 2.3, s * 1.3],
                    [c * 1.75, 0.6, s * 1.75],
                    0.1,
                    0xc9f3f5,
                )
            }
        }
        "pond" => {
            m.prism([0., -0.1, 0.], 3.4, 3.1, 0.35, 11, 0x8aa651);
            m.prism([0., 0.24, 0.], 2.7, 2.7, 0.04, 11, 0x4fc3cf);
            for i in 0..5 {
                m.block([-1.4, 0.4, i as f32 * 0.5], [1.1, 0.14, 0.42], 0xb98552)
            }
            for (x, z) in [(-1.8, 2.), (-1., 2.), (-1.8, 0.4), (-1., 0.4)] {
                m.block([x, 0., z], [0.14, 0.7, 0.14], wood)
            }
            let (o, s) = m.frame;
            m.frame = ([o[0] + 0.9 * s, o[1] + 0.25 * s, o[2] - 0.4 * s], s * 0.75);
            m.hull(2.6, 1., 0.5, 0xb7462f, 0xf5ead3, 0xc98f55);
            m.rod([0., 0.4, 0.], [0., 2.4, 0.], 0.06, wood);
            m.triangle([0., 0.7, 0.], [0., 2.3, 0.], [-1., 0.8, 0.2], 0xfffdf6);
            m.frame = (o, s);
            for (x, z) in [(2.3, 1.5), (-2.4, -1.5), (1.9, -1.9)] {
                m.joint(joint::LEAF, [x, 0., z]);
                m.prism([x, 0.2, z], 0.2, 0., 1.1, 4, 0x5c9a45);
                m.prism([x + 0.3, 0.2, z + 0.2], 0.16, 0., 0.8, 4, 0x79ac42);
                m.rigid()
            }
        }
        _ => {
            // Works: a sawtooth hall, three chimneys and a cooling tower.
            pad(m, 0x9c9584);
            m.block([-0.8, 0., 0.7], [3.8, 1.5, 2.2], 0xb98a68);
            for k in 0..4 {
                let x = -2.7 + k as f32 * 0.95;
                m.quad(
                    [x, 1.5, -0.4],
                    [x, 2.2, -0.4],
                    [x, 2.2, 1.8],
                    [x, 1.5, 1.8],
                    0xa8d3df,
                );
                m.quad(
                    [x, 2.2, -0.4],
                    [x + 0.95, 1.5, -0.4],
                    [x + 0.95, 1.5, 1.8],
                    [x, 2.2, 1.8],
                    0x6f7f84,
                );
                m.triangle([x, 1.5, 1.8], [x + 0.95, 1.5, 1.8], [x, 2.2, 1.8], 0xb98a68)
            }
            for (y, r, end, h) in [(0., 1.25, 0.86, 1.5), (1.5, 0.86, 0.98, 1.1)] {
                m.prism([-1.7, y, -1.4], r, end, h, 10, 0xe6e0d4)
            }
            for (x, z, h) in [(0.6, -1.3, 4.6), (1.5, -0.9, 3.9), (2.3, -1.5, 3.3)] {
                m.prism([x, 0., z], 0.4, 0.28, h, 8, 0xc4583f);
                m.prism([x, h * 0.72, z], 0.34, 0.33, h * 0.12, 8, 0xfaf3e3)
            }
            m.cylinder([2.1, 0.7, 1.1], 0.6, 1.5, false, 0xd8dcda, 0xb9c4c8);
        }
    }
}
/// Send every scenery mesh to the browser.
pub fn upload() {
    let mut add = |key: &str, draw: Draw| {
        let mut m = Model::geometry();
        draw(&mut m);
        m.upload(key)
    };
    nature(&mut add);
    town(&mut add);
    landmarks(&mut add);
    sites(&mut add);
    motion(&mut add);
}
