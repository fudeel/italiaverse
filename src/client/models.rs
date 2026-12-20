//! Small orthographic 3D renderer for the map miniatures. The browser only
//! composites cached textures. Triangle visibility and lighting are computed here.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::f32::consts::TAU;
type V = [f32; 3];
const N: usize = 256;
const GOLD: u32 = 0xffc457;
const SKIN: u32 = 0xe6a16c;
const WOOD: u32 = 0x66371c;
const DARK: u32 = 0x222633;
const WHITE: u32 = 0xffefd0;
const RED: u32 = 0xcc331c;
struct Model {
    rgba: Vec<u8>,
    depth: Vec<f32>,
    angle: f32,
}
impl Model {
    fn new(angle: f32) -> Self {
        Self {
            rgba: vec![0; 4 * N * N],
            depth: vec![-1000.; N * N],
            angle,
        }
    }
    fn project(&self, [x, y, z]: V) -> V {
        let (s, c) = self.angle.sin_cos();
        let d = x * s + z * c;
        [
            128. + (x * c - z * s) * 1.85,
            193. + (d * 0.41 - y * 0.912) * 1.85,
            d * 0.912 + y * 0.41,
        ]
    }
    fn triangle(&mut self, a: V, b: V, c: V, color: u32) {
        let [x, y, z] = self.project(a);
        let [u, v, w] = self.project(b);
        let [i, j, k] = self.project(c);
        let (u, v, w, i, j, k) = (u - x, v - y, w - z, i - x, j - y, k - z);
        let det = u * j - v * i;
        if det.abs() < 0.001 {
            return;
        }
        let (dx, dy) = ((v * k - w * j) / det, (w * i - u * k) / det);
        let light = (0.56
            + 0.58 * ((0.67 - dx * 0.55 - dy * 0.76) / (1. + dx * dx + dy * dy).sqrt()).max(0.))
        .min(1.22);
        let rgb = [16, 8, 0].map(|s| (((color >> s) & 255) as f32 * light).min(255.) as u8);
        for py in ((y + v.min(j).min(0.)).floor() as usize)
            ..((y + v.max(j).max(0.)).ceil() as usize).min(N)
        {
            for px in ((x + u.min(i).min(0.)).floor() as usize)
                ..((x + u.max(i).max(0.)).ceil() as usize).min(N)
            {
                let (sx, sy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let m = (sx * j - sy * i) / det;
                let n = (sy * u - sx * v) / det;
                if m >= -0.001 && n >= -0.001 && m + n <= 1.001 {
                    let t = z + m * w + n * k;
                    let l = py * N + px;
                    if t >= self.depth[l] {
                        self.depth[l] = t;
                        self.rgba[4 * l..4 * l + 3].copy_from_slice(&rgb);
                        self.rgba[4 * l + 3] = 255
                    }
                }
            }
        }
    }
    fn quad(&mut self, a: V, b: V, c: V, d: V, color: u32) {
        self.triangle(a, b, c, color);
        self.triangle(a, c, d, color)
    }
    fn block(&mut self, [x, y, z]: V, [w, h, d]: V, c: u32) {
        let (a, b, u, v, t) = (x - w / 2., x + w / 2., z - d / 2., z + d / 2., y + h);
        for q in [a, b] {
            self.quad([q, y, u], [q, y, v], [q, t, v], [q, t, u], c)
        }
        for q in [u, v] {
            self.quad([a, y, q], [b, y, q], [b, t, q], [a, t, q], c)
        }
        self.quad([a, t, u], [a, t, v], [b, t, v], [b, t, u], c)
    }
    fn cone(&mut self, [x, y, z]: V, r: f32, end: f32, h: f32, c: u32) {
        for i in 0..16 {
            let (s, t) = (TAU * i as f32 / 16.).sin_cos();
            let (u, v) = (TAU * (i + 1) as f32 / 16.).sin_cos();
            let a = [x + s * end, y + h, z + t * end];
            let b = [x + u * end, y + h, z + v * end];
            self.quad(
                [x + s * r, y, z + t * r],
                [x + u * r, y, z + v * r],
                b,
                a,
                c,
            );
            self.triangle(a, b, [x, y + h, z], c)
        }
    }
    fn ball(&mut self, [x, y, z]: V, r: f32, h: f32, c: u32) {
        for i in 0..10 {
            let (s, t) = (TAU * (i as f32 - 5.) / 20.).sin_cos();
            let (u, v) = (TAU * (i as f32 - 4.) / 20.).sin_cos();
            self.cone([x, y + s * h, z], t * r, v * r, (u - s) * h, c)
        }
    }
    fn town(&mut self, rome: bool) {
        for i in 0..37 {
            let t = i as f32 * 2.4;
            let r = 8. + (i as f32).sqrt() * 7.2;
            let (x, z) = (r * t.cos(), r * t.sin() * 0.8);
            let h = 8. + (i * 31 % 13) as f32;
            self.block(
                [x, 0., z],
                [13., h, 11.],
                [0xd69c62, 0xffdb9f, 0xf5c797][i % 3],
            );
            for x in [x - 3., x + 2.] {
                self.block([x, h - 6., z + 5.6], [2.5, 4., 1.], 0x482522)
            }
            for f in [-6.5, 6.5] {
                self.quad(
                    [x - 7., h, z + f],
                    [x + 7., h, z + f],
                    [x + 7., h + 6., z],
                    [x - 7., h + 6., z],
                    [0xb63215, 0xe76828, 0xbb431b, 0x9d2913][i % 4],
                )
            }
            for a in [-7., 7.] {
                self.triangle(
                    [x + a, h, z - 6.5],
                    [x + a, h, z + 6.5],
                    [x + a, h + 6., z],
                    0xe9a960,
                )
            }
        }
        for (x, z, h) in [(-27., -10., 46.), (23., -5., 57.), (32., 12., 32.)] {
            self.block([x, 0., z], [10., h, 10.], 0xfed299);
            self.block([x, h - 12., z], [12., 2., 12.], WHITE);
            self.block([x, h - 9., z + 5.], [4., 7., 1.], 0x452922);
            self.cone([x, h, z], 9., 0., 18., 0xa8391a)
        }
        let c = if rome { 0x73999c } else { 0xd24c24 };
        self.cone([0., 0., 1.], 19., 19., 35., WHITE);
        for a in 0..16 {
            let (s, t) = (a as f32 * TAU / 16.).sin_cos();
            self.cone([19. * s, 20., 1. + 19. * t], 1.7, 1.7, 15., 0xc08541)
        }
        self.cone([0., 35., 1.], 22., 21., 3., WHITE);
        self.ball([0., 39., 1.], 18., 24., c);
        self.cone([0., 61., 1.], 5., 4., 8., WHITE);
        self.cone([0., 69., 1.], 5., 0., 7., c);
        self.block([0., 74., 1.], [2., 10., 2.], GOLD);
        self.block([0., 79., 1.], [8., 2., 2.], GOLD)
    }
    fn person(&mut self, envoy: bool, coat: u32) {
        for x in [-8., 8.] {
            self.block(
                [x, 0., 0.],
                [10., 39., 12.],
                if envoy { DARK } else { WHITE },
            );
            self.block([x, 0., 0.], [11., 21., 13.], 0x271f1c);
            self.block([x, 0., 5.], [12., 8., 18.], DARK);
        }
        self.cone([0., 28., 0.], 19., 13., 13., coat);
        self.cone([0., 41., 0.], 13., 18., 23., coat);
        self.cone([0., 40., 0.], 15., 15., 5., GOLD);
        self.cone([0., 62., 0.], 11., 10., 5., WHITE);
        for x in [-18., 18.] {
            self.cone([x, 39., 0.], 5., 6., 21., coat);
            self.ball([x, 60., 0.], 6.5, 4., GOLD);
            self.ball([x, 39., 2.], 5., 6., SKIN)
        }
        self.quad(
            [-15., 62., 11.],
            [-10., 65., 13.],
            [13., 44., 11.],
            [8., 43., 13.],
            WHITE,
        );
        self.ball([0., 74., 0.], 11., 13., SKIN);
        self.ball([0., 72., 11.], 2.5, 3., SKIN);
        self.block([0., 69., 10.], [13., 2.5, 2.], 0x392012);
        for x in [-5., 5.] {
            self.block([x, 74., 10.], [3., 2., 2.], DARK)
        }
        if envoy {
            self.cone([0., 81., 0.], 19., 18., 3., DARK);
            self.ball([0., 85., 0.], 12., 8., DARK);
            self.block([19., 26., 6.], [21., 17., 9.], WOOD);
            self.block([19., 36., 11.], [20., 2., 1.], GOLD);
            self.cone([-18., 35., 7.], 4., 4., 24., WHITE);
            self.cone([-18., 45., 7.], 4.5, 4.5, 5., RED)
        } else {
            self.cone([0., 80., 0.], 15., 12., 3., DARK);
            self.cone([0., 82., 0.], 11., 13., 13., DARK);
            self.cone([0., 93., 0.], 13., 13., 3., GOLD);
            self.ball([-5., 99., 0.], 5., 9., RED);
            self.ball([0., 88., 12.], 3., 4., GOLD);
            self.block([20., 3., 5.], [4., 70., 4.], WOOD);
            self.block([20., 70., 5.], [3., 20., 3.], 0xa9bbc0);
            self.cone([20., 90., 5.], 2., 0., 14., WHITE)
        }
    }
    fn ship(&mut self) {
        for h in 0..7 {
            self.block(
                [0., h as f32 * 3., 0.],
                [72. + h as f32 * 6., 3.5, 19. + h as f32 * 2.],
                if h == 5 { GOLD } else { WOOD },
            )
        }
        for x in [-31., 2., 33.] {
            let top = if x == 2. { 94. } else { 77. };
            self.block([x, 20., 0.], [3., top - 19., 3.], WOOD);
            self.triangle(
                [x, top, 0.],
                [x, top - 10., 0.],
                [x - 19., top - 6., 3.],
                RED,
            );
            for j in 0..2 {
                let y = top - 16. - j as f32 * 24.;
                self.block([x, y, 1.], [33., 2., 2.], WOOD);
                self.quad(
                    [x - 14., y, 1.],
                    [x + 14., y, 1.],
                    [x + 15., y - 12., 8.],
                    [x - 16., y - 12., 8.],
                    WHITE,
                );
                self.quad(
                    [x - 16., y - 12., 8.],
                    [x + 15., y - 12., 8.],
                    [x + 14., y - 22., 1.],
                    [x - 14., y - 22., 1.],
                    0xf6d9a1,
                )
            }
        }
    }
    fn pennant(&mut self, x: f32, y: f32, z: f32, color: u32) {
        self.block([x, y, z], [1.6, 26., 1.6], WOOD);
        self.ball([x, y + 27., z], 2.2, 2., GOLD);
        self.quad(
            [x, y + 25., z],
            [x + 13., y + 26., z + 3.],
            [x + 13., y + 14., z + 3.],
            [x, y + 13., z],
            color,
        );
        self.triangle(
            [x + 13., y + 26., z + 3.],
            [x + 26., y + 17., z],
            [x + 13., y + 14., z + 3.],
            color,
        );
        self.block([x + 6., y + 16., z + 2.], [2., 8., 1.], GOLD);
        self.block([x + 6., y + 19., z + 2.], [8., 2., 1.], GOLD);
    }
    fn turret(&mut self, x: f32, z: f32, h: f32, r: f32) {
        let stone = 0xd6c6a5;
        self.cone([x, 0., z], r * 1.22, r, 14., 0x91826f);
        self.cone([x, 12., z], r, r, h - 12., stone);
        for y in [13., h * 0.52, h - 5.] {
            self.cone([x, y, z], r + 1., r + 1., 2., 0xb29878);
        }
        self.cone([x, h - 5., z], r, r + 4., 5., 0x877767);
        self.cone([x, h, z], r + 4., r + 4., 5., stone);
        self.cone([x, h + 5., z], r + 1., r + 1., 0.3, 0x645041);
        for i in 0..10 {
            let (a, b) = (i as f32 * TAU / 10.).sin_cos();
            self.block(
                [x + a * (r + 1.), h + 5., z + b * (r + 1.)],
                [r * 0.4, 6., r * 0.4],
                stone,
            );
            if i % 2 == 0 {
                self.block([x + a * r, h - 21., z + b * r], [3., 10., 3.], DARK)
            }
        }
    }
    fn gate(&mut self, x: f32, y: f32, z: f32, w: f32, h: f32) {
        self.block([x, y, z], [w + 5., h + 2., 2.], 0x675243);
        self.block([x, y, z + 1.5], [w, h, 2.], 0x382a22);
        for i in -2..=2 {
            self.block(
                [x + w * i as f32 / 5., y, z + 3.],
                [w * 0.17, h, 1.],
                0x995022,
            );
        }
        for f in [0.2, 0.74] {
            self.block([x, y + h * f, z + 4.], [w, 2.5, 1.], DARK)
        }
    }
    fn fortress(&mut self, castle: bool) {
        if castle {
            self.block([0., 0., 0.], [68., 33., 56.], 0xb79c79);
            self.block([0., 0., -13.], [43., 62., 41.], 0xe8cda5);
            self.block([0., 57., -13.], [48., 5., 46.], 0x968274);
            for x in [-12., 0., 12.] {
                self.block([x, 39., 8.], [5., 12., 2.], DARK)
            }
            for side in [-1., 1.] {
                self.turret(32. * side, -26., 51., 11.);
                self.turret(32. * side, 26., 38., 12.);
                for x in [-16., -8., 0., 8., 16.] {
                    self.block([x, 33., 27. * side], [5., 5., 5.], 0xe2c69a)
                }
            }
            self.cone([0., 62., -13.], 30., 4., 17., 0x9d331b);
            self.pennant(0., 77., -13., 0x14654f);
            self.gate(0., 1., 28., 21., 24.);
            for x in [-17., 17.] {
                self.block([x, 15., 29.], [6., 16., 1.], 0x196449)
            }
        } else {
            self.turret(0., 0., 65., 24.);
            self.gate(0., 1., 25., 16., 23.);
            self.pennant(-2., 71., -6., 0xc8321f);
            for x in [-15., 15.] {
                self.block([x, 32., 20.], [7., 22., 1.], 0xb52517);
                self.block([x, 36., 21.], [2., 14., 1.], GOLD);
            }
        }
    }
    fn hall(&mut self, x: f32, z: f32, w: f32, d: f32, h: f32, roof: u32) {
        self.block([x, 0., z], [w, h, d], 0xefd09a);
        self.block([x, 0., z], [w + 3., 6., d + 3.], 0xa68e6d);
        for side in [-1., 1.] {
            let a = x + side * w * 0.5;
            self.triangle(
                [a, h, z - d * 0.5],
                [a, h, z + d * 0.5],
                [a, h + 20., z],
                0xe0b475,
            );
            for v in [-0.31, 0., 0.31] {
                self.block([a, h * 0.5, z + d * v], [2., 10., 6.], DARK);
            }
            for i in 0..7 {
                let p = i as f32 / 7.;
                let q = (i + 1) as f32 / 7.;
                let top = h + 20.;
                let e = side * (d * 0.5 + 4.);
                let l = x - w * 0.5 - 3.;
                let r = x + w * 0.5 + 3.;
                self.quad(
                    [l, top - 21. * p, z + e * p],
                    [r, top - 21. * p, z + e * p],
                    [r, top - 21. * q, z + e * q],
                    [l, top - 21. * q, z + e * q],
                    if i % 2 == 0 { roof } else { roof + 0x100b04 },
                );
            }
            self.block([x, h - 3., z + d * side / 2.], [w + 3., 3., 5.], WOOD);
        }
        self.block([x, h + 19., z], [w + 7., 3., 3.], 0xc95629);
    }
    fn horse(&mut self, scale: f32, ox: f32, oz: f32, rider: bool) {
        let coat = 0x9c4722;
        let pos = |x: f32, y: f32, z: f32| [ox + x * scale, y * scale, oz + z * scale];
        for x in [-19., 19.] {
            for z in [-6., 6.] {
                let shift = if z > 0. { 4. } else { -4. };
                self.block(
                    pos(x + shift, 0., z),
                    [5. * scale, 30. * scale, 5. * scale],
                    coat,
                );
                self.block(
                    pos(x + shift, 0., z),
                    [6. * scale, 6. * scale, 6. * scale],
                    DARK,
                );
            }
        }
        for x in -2..=2 {
            self.ball(pos(9. * x as f32, 35., 0.), scale * 13., scale * 14., coat)
        }
        for i in 0..4 {
            self.ball(
                pos(19. + i as f32 * 3., 40. + i as f32 * 6., 0.),
                scale * 10.,
                scale * 10.,
                coat,
            );
            self.ball(
                pos(13. + i as f32 * 3., 44. + i as f32 * 6., 0.),
                scale * 6.,
                scale * 8.,
                0x322122,
            );
            self.ball(
                pos(-26. - i as f32 * 3., 38. - i as f32 * 6., 0.),
                scale * 5.,
                scale * 7.,
                DARK,
            )
        }
        self.ball(pos(37., 55., 0.), 10. * scale, 8. * scale, coat);
        self.ball(pos(44., 51., 0.), 6. * scale, 6. * scale, 0x513028);
        for z in [-5., 5.] {
            self.cone(pos(28., 62., z), 3. * scale, 0., 10. * scale, coat);
            self.ball(pos(33., 59., z * 1.6), 2. * scale, 2. * scale, DARK)
        }
        self.block(
            pos(-2., 34., 0.),
            [22. * scale, 15. * scale, 27. * scale],
            0x972721,
        );
        if rider {
            self.cone([-3., 45., 0.], 12., 13., 24., 0x254972);
            self.cone([-3., 50., 0.], 13., 13., 3., GOLD);
            self.ball([-3., 76., 0.], 9., 10., SKIN);
            self.cone([-3., 81., 0.], 12., 9., 10., 0x303a49);
            self.ball([-6., 94., 0.], 4., 8., RED);
            for z in [-12., 12.] {
                self.block([-3., 24., z], [8., 24., 6.], DARK);
                self.block([6., 59., z], [19., 7., 6.], 0x255080);
                self.ball([14., 62., z], 4., 5., GOLD)
            }
            self.block([16., 44., 13.], [1.8, 53., 1.8], WOOD);
            self.cone([16., 97., 13.], 3., 0., 9., WHITE);
        }
    }
    fn gun(&mut self, ox: f32, oz: f32, s: f32) {
        let p = |x: f32, y: f32, z: f32| [ox + x * s, y * s, oz + z * s];
        self.block(p(-7., 9., 0.), [68. * s, 11. * s, 23. * s], WOOD);
        for z in [-17., 17.] {
            for i in 0..24 {
                let (u, v) = (i as f32 * TAU / 24.).sin_cos();
                let (a, b) = ((i + 1) as f32 * TAU / 24.).sin_cos();
                self.quad(
                    p(19. * u, 20. + 19. * v, z),
                    p(19. * a, 20. + 19. * b, z),
                    p(14. * a, 20. + 14. * b, z),
                    p(14. * u, 20. + 14. * v, z),
                    0x392b24,
                );
                if i % 3 == 0 {
                    self.triangle(
                        p(18. * u, 20. + 18. * v, z),
                        p(18. * a, 20. + 18. * b, z),
                        p(0., 20., z),
                        0xcf792e,
                    )
                }
            }
            self.ball(p(0., 20., z), 5. * s, 5. * s, GOLD)
        }
        for x in -6..=11 {
            self.ball(
                p(x as f32 * 3.5, 30. + x as f32 * 0.84, 0.),
                if x == 10 || x == -5 { 12. * s } else { 10. * s },
                10. * s,
                if x == 9 || x == -4 { GOLD } else { 0x3e5554 },
            )
        }
        self.ball(p(45., 40., 0.), 6. * s, 6. * s, 0x121c20);
    }
    fn production(&mut self, k: usize) {
        match k {
            0 => {
                self.hall(0., -8., 75., 43., 42., 0xb43b1d);
                self.gate(0., 0., 14., 18., 28.);
                for x in [-27., 27.] {
                    self.block([x, 17., 14.], [10., 22., 2.], 0x155949);
                    self.block([x, 21., 16.], [2., 14., 1.], GOLD);
                    self.block([x, 27., 16.], [8., 2., 1.], GOLD);
                    for i in [-6., 0., 6.] {
                        self.block([x + i, 0., 29.], [2., 25., 2.], WOOD);
                        self.cone([x + i, 25., 29.], 2.5, 0., 7., 0xc9d9cf);
                    }
                }
                self.pennant(-20., 60., -8., 0x1f7155);
            }
            1 => {
                self.hall(0., -16., 82., 34., 33., 0x875028);
                for x in [-27., 0., 27.] {
                    self.block([x, 0., 2.], [21., 24., 2.], 0x38251a)
                }
                self.horse(0.7, -2., 20., false);
                for x in [-38., -20., 20., 38.] {
                    self.block([x, 0., 36.], [3., 17., 3.], WOOD)
                }
                for x in [-29., 29.] {
                    for y in [5., 12.] {
                        self.block([x, y, 36.], [23., 3., 2.], 0xca8e46)
                    }
                }
            }
            _ => {
                self.hall(-8., -10., 56., 42., 34., 0x484f5e);
                for x in [14., 30.] {
                    let h = if x > 15. { 77. } else { 63. };
                    self.cone([x, 0., -16.], 11., 7., h, 0x9d482e);
                    self.cone([x, h, -16.], 9., 9., 5., 0x5e4439);
                    self.cone([x, h + 5., -16.], 6., 6., 0.5, DARK);
                }
                self.block([-18., 0., 12.], [19., 22., 2.], DARK);
                self.block([-18., 0., 14.], [15., 13., 2.], 0xff751c);
                self.gun(7., 28., 0.65);
            }
        }
    }
    fn town_hall(&mut self) {
        self.hall(0., -5., 74., 44., 40., 0xae4124);
        for side in [-1., 1.] {
            for x in [17., 30.] {
                self.block([x * side, 13., 18.], [7., 16., 3.], 0x275141);
                self.block([x * side, 13., 20.], [8., 2., 3.], WHITE);
            }
        }
        self.block([0., 0., 12.], [24., 73., 25.], 0xf1d49e);
        self.block([0., 38., 12.], [26., 3., 28.], WHITE);
        self.block([0., 70., 12.], [27., 5., 28.], WHITE);
        self.cone([0., 75., 12.], 20., 1., 18., 0x2d756f);
        self.ball([0., 95., 12.], 3., 4., GOLD);
        self.ball([0., 56., 24.], 10., 10., 0x55391c);
        self.ball([0., 56., 27.], 8., 8., WHITE);
        self.block([0., 56., 35.], [2., 6., 1.], DARK);
        self.block([2., 55., 35.], [6., 2., 1.], DARK);
        self.gate(0., 0., 25., 14., 26.);
        self.pennant(-22., 55., -6., 0x197863);
    }
    fn worker(&mut self, role: usize) {
        let shirt = [0xaed979, 0xd6442b, 0x6bb2cd, WHITE][role];
        let cap = [0xf1b546, 0x496c39, 0x2d5265, 0xe9a235][role];
        for x in [-7., 7.] {
            self.block([x, 0., 0.], [10., 40., 12.], 0x6a4830);
            self.block([x, 0., 4.], [12., 8., 19.], DARK)
        }
        self.cone([0., 34., 0.], 15., 18., 28., shirt);
        self.block([0., 31., 15.], [23., 26., 4.], 0x86552c);
        self.block([0., 42., 18.], [18., 3., 2.], GOLD);
        self.ball([0., 70., 0.], 12., 14., SKIN);
        self.block([0., 64., 8.], [14., 7., 5.], WOOD);
        let brim = [24., 14., 16., 21.][role];
        self.cone([0., 77., 0.], brim, brim, 4., cap);
        self.cone([0., 80., 0.], 13., 10., 10., cap);
        for x in [-5., 5.] {
            self.block([x, 70., 11.], [3., 2., 2.], DARK);
        }
        for x in [-19., 19.] {
            self.cone([x, 38., 0.], 5., 7., 20., shirt);
            self.ball([x, 37., 0.], 5., 5., SKIN)
        }
        self.block([23., 4., 5.], [4., 73., 4.], WOOD);
        let steel = 0x9cacb8;
        match role {
            0 => {
                self.block([23., 70., 5.], [23., 5., 5.], WOOD);
                for x in [13., 23., 33.] {
                    self.cone([x, 74., 5.], 2.7, 0., 25., WHITE);
                }
                self.cone([-21., 10., 3.], 10., 8., 21., 0xe9a235);
                for x in [-26., -21., -16.] {
                    self.ball([x, 34., 4.], 4., 12., GOLD);
                }
            }
            1 => {
                self.block([25., 69., 5.], [16., 9., 8.], DARK);
                self.block([35., 64., 5.], [9., 19., 8.], steel);
                self.block([40., 62., 5.], [4., 23., 8.], WHITE);
            }
            2 => {
                self.block([23., 74., 5.], [22., 7., 7.], steel);
                for i in 0..5 {
                    self.block(
                        [33. + i as f32 * 3., 74. - i as f32 * 2., 5.],
                        [5., 7. - i as f32, 5.],
                        steel,
                    );
                }
                self.block([-24., 10., 5.], [18., 19., 20.], 0x858483);
                self.block([-30., 0., 7.], [21., 14., 21.], 0xa7a29c);
            }
            _ => self.block([23., 72., 5.], [25., 11., 8.], steel),
        }
    }
    fn encode(&self) -> String {
        let mut data = vec![];
        {
            let mut enc = png::Encoder::new(&mut data, N as u32, N as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.write_header()
                .unwrap()
                .write_image_data(&self.rgba)
                .unwrap()
        }
        STANDARD.encode(data)
    }
}
pub fn definitions() -> String {
    let mut out = String::new();
    let mut add = |key: &str, angle, draw: fn(&mut Model)| {
        let mut m = Model::new(angle);
        draw(&mut m);
        out += &format!(
            r#"<image id="m{key}" x="-64" y="-96.5" width="128" height="128" href="data:image/png;base64,{}"/>"#,
            m.encode()
        )
    };
    add("rome", 0.38, |m| m.town(true));
    add("town", 0.62, |m| m.town(false));
    add("soldier", -0.48, |m| m.person(false, 0x176347));
    add("envoy", 0.46, |m| m.person(true, 0x962733));
    add("ship", 0.50, Model::ship);
    add("rival", 0.44, |m| m.person(false, 0x264785));
    add("hall", 0.40, Model::town_hall);
    add("farmer", -0.24, |m| m.worker(0));
    add("logger", -0.36, |m| m.worker(1));
    add("mason", -0.20, |m| m.worker(2));
    add("worker", -0.26, |m| m.worker(3));
    add("forest", 0.30, |m| {
        for (x, z, h) in [
            (-29., -9., 53.),
            (0., -23., 66.),
            (28., -3., 50.),
            (4., 15., 49.),
        ] {
            m.block([x, 0., z], [7., 26., 7.], WOOD);
            for j in 0..3 {
                m.cone(
                    [x, 11. + j as f32 * h / 5., z],
                    21. - j as f32 * 3.,
                    1.,
                    h * 0.55,
                    [0x205738, 0x337346, 0x6da347][j],
                )
            }
        }
    });
    add("quarry", 0.57, |m| {
        for (x, z, h) in [
            (-28., 1., 28.),
            (3., -17., 48.),
            (29., -8., 32.),
            (12., 9., 24.),
            (-8., 20., 14.),
        ] {
            m.cone([x, 0., z], 23., 14., h, 0x92908a);
            m.block([x, h, z], [19., 4., 17.], 0xdacdb8)
        }
    });
    add("farm", 0.51, |m| {
        m.block([0., 0., 0.], [85., 5., 66.], 0x835630);
        for n in -3..=3 {
            m.block([n as f32 * 11., 4., 0.], [8., 8., 62.], 0xdbae46)
        }
        m.hall(-18., -12., 31., 24., 25., 0xac4827);
        for z in [4., 19.] {
            m.cone([23., 12., z], 10., 9., 16., 0xf0cd73)
        }
    });
    add("pond", 0.30, |m| {
        m.cone([0., 0., 0.], 53., 48., 6., 0x547052);
        m.cone([0., 6., 0.], 45., 42., 4., 0x379ba6);
        for n in 0..6 {
            m.block([-20., 11., n as f32 * 7.], [17., 3., 6.], WOOD)
        }
        for x in [-26., -14.] {
            m.block([x, 8., 6.], [3., 14., 3.], DARK)
        }
        m.cone([15., 10., -3.], 12., 17., 7., 0x754028);
        m.block([15., 16., -3.], [2., 32., 2.], WOOD);
        m.block([21., 31., -3.], [12., 15., 2.], WHITE)
    });
    add("barracks", 0.48, |m| m.production(0));
    add("stable", 0.38, |m| m.production(1));
    add("foundry", 0.55, |m| m.production(2));
    add("tower", 0.32, |m| m.fortress(false));
    add("castle", 0.48, |m| m.fortress(true));
    add("cavalry", 0.39, |m| m.horse(1., 0., 0., true));
    add("cannon", 0.6, |m| m.gun(0., 0., 1.15));
    out
}
