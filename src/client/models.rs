//! Shared geometry for the live 3D map and the software-rendered UI icons.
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
    vertices: Vec<f32>,
    capture: bool,
    rgba: Vec<u8>,
    depth: Vec<f32>,
    angle: f32,
    /// Flames and sparks light themselves.
    glow: bool,
}
impl Model {
    fn new(angle: f32) -> Self {
        Self {
            vertices: Vec::new(),
            capture: false,
            rgba: vec![0; 4 * N * N],
            depth: vec![-1000.; N * N],
            angle,
            glow: false,
        }
    }
    fn geometry() -> Self {
        Self {
            rgba: Vec::new(),
            depth: Vec::new(),
            capture: true,
            angle: 0.,
            glow: false,
            vertices: Vec::new(),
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
        if self.capture {
            for [x, y, z] in [a, b, c] {
                self.vertices.extend([x, y, z, color as f32])
            }
            if self.rgba.is_empty() {
                return;
            }
        }
        let [x, y, z] = self.project(a);
        let [u, v, w] = self.project(b);
        let [i, j, k] = self.project(c);
        let (u, v, w, i, j, k) = (u - x, v - y, w - z, i - x, j - y, k - z);
        let det = u * j - v * i;
        if det.abs() < 0.001 {
            return;
        }
        let (dx, dy) = ((v * k - w * j) / det, (w * i - u * k) / det);
        let light = if self.glow {
            1.08
        } else {
            (0.56
                + 0.58 * ((0.67 - dx * 0.55 - dy * 0.76) / (1. + dx * dx + dy * dy).sqrt()).max(0.))
            .min(1.22)
        };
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
    fn upload(&self, key: &str) {
        // The host copies this slice before returning. No WASM view survives
        // memory growth or the drop of this temporary model.
        unsafe {
            super::mesh(
                key.as_ptr(),
                key.len(),
                self.angle,
                self.vertices.as_ptr(),
                self.vertices.len(),
            )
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
    // Capped cylinders along the axle or along the truck bed, used for tires and stacked logs.
    fn cylinder(&mut self, [x, y, z]: V, r: f32, len: f32, axle: bool, side: u32, cap: u32) {
        let p = |i: usize, d: f32| {
            let (s, c) = (TAU * i as f32 / 16.).sin_cos();
            if axle {
                [x + s * r, y + c * r, z + d]
            } else {
                [x + d, y + c * r, z + s * r]
            }
        };
        let a = len / 2.;
        for i in 0..16 {
            self.quad(p(i, -a), p(i + 1, -a), p(i + 1, a), p(i, a), side);
            for d in [-a, a] {
                self.triangle(
                    p(i, d),
                    p(i + 1, d),
                    if axle { [x, y, z + d] } else { [x + d, y, z] },
                    cap,
                )
            }
        }
    }
    fn wheels(&mut self, axes: &[f32], width: f32, r: f32) {
        for &x in axes {
            for sign in [-1., 1.] {
                let z = sign * width;
                self.cylinder([x, r, z], r, 6., true, 0x101924, 0x1c2633);
                self.cylinder(
                    [x, r, z + sign * 3.1],
                    r * 0.61,
                    1.,
                    true,
                    0x526372,
                    0xc0ced9,
                );
                self.cylinder(
                    [x, r, z + sign * 3.7],
                    r * 0.32,
                    1.,
                    true,
                    0x647584,
                    0x263e52,
                );
            }
        }
    }
    fn truck(&mut self, k: usize) {
        let paint = [0x12c6ac, 0xff6534, 0xffab29, 0x283951][k];
        let white = 0xeff8ff;
        let glass = 0x12304e;
        let steel = 0x52728c;
        self.block([0., 6., 0.], [111., 6., 32.], 0x172b3b);
        self.block([-17., 12., 0.], [79., 4., 38.], steel);
        self.block([40., 11., 0.], [33., 27., 36.], paint);
        self.block(
            [39., 38., 0.],
            [30., 4., 36.],
            if k == 3 { 0x435670 } else { white },
        );
        self.block([56.6, 23., 0.], [1., 12., 33.], glass);
        self.block([57., 25., 0.], [1., 3., 32.], 0x437ca1);
        self.block([56., 12., 0.], [3., 8., 25.], 0x112230);
        for y in [13., 16., 19.] {
            self.block([58., y, 0.], [1., 1., 23.], steel)
        }
        self.block([56., 6., 0.], [5., 5., 37.], 0x93a7b9);
        self.block([54., 36., 0.], [6., 2., 38.], paint);
        for z in [-1., 1.] {
            self.block([44., 23., 18. * z], [19., 12., 1.], glass);
            self.block([45., 25., 18.5 * z], [15., 2., 1.], 0x529ac5);
            self.block([55., 23., 21. * z], [3., 8., 3.], 0x223946);
            self.block([29., 15., 18. * z], [2., 21., 1.], steel);
            self.block([58., 11., 14.5 * z], [2., 4., 6.], 0xfffbc1);
            self.block([-57., 10., 14. * z], [2., 4., 5.], 0xff3232);
            self.block([8., 4., 14. * z], [19., 8., 7.], 0x93a9b5);
            self.block([-18., 10., 19. * z], [72., 2., 1.], white);
        }
        self.wheels(&[-45., -28., 43.], 16.8, 8.);
        match k {
            0 => {
                // Insulated box, roof condenser and blue snowflake on each door.
                self.block([-18., 16., 0.], [73., 32., 38.], white);
                self.block([-18., 16., 0.], [73.5, 6., 39.], 0x1ec8ad);
                self.block([20., 30., 0.], [6., 17., 26.], steel);
                for i in 0..4 {
                    self.block([23., 32. + i as f32 * 3., 0.], [1., 1., 22.], DARK)
                }
                self.block([-54.6, 17., 0.], [1., 30., 1.], steel);
                for z in [-1., 1.] {
                    self.block([-34., 22., z * 19.4], [32., 22., 1.], 0x08afaa);
                    for i in 0..6 {
                        let (s, c) = (i as f32 * TAU / 6.).sin_cos();
                        self.quad(
                            [-34. - c, 33. + s, z * 20.],
                            [-34. + c, 33. - s, z * 20.],
                            [-34. + 8. * s + c, 33. + 8. * c - s, z * 20.],
                            [-34. + 8. * s - c, 33. + 8. * c + s, z * 20.],
                            white,
                        )
                    }
                    for x in [-8., -2., 4., 10.] {
                        self.block([x, 24., z * 19.3], [1., 20., 1.], 0xc3dce6)
                    }
                }
            }
            1 => {
                // Two strapped bunks of roundwood with visible end grain.
                for (j, (y, z)) in [
                    (22., -12.),
                    (22., 0.),
                    (22., 12.),
                    (32., -6.),
                    (32., 6.),
                    (42., 0.),
                ]
                .into_iter()
                .enumerate()
                {
                    let len = 76. - (j % 3) as f32;
                    self.cylinder(
                        [-18., y, z],
                        6.,
                        len,
                        false,
                        [0x9c4a21, 0xc97633, 0xe29b50][j % 3],
                        0xffc478,
                    );
                    self.cylinder([-18., y, z], 3., len + 0.5, false, 0xce7f41, 0xe09b55);
                }
                for x in [-45., -17., 12.] {
                    for side in [-1., 1.] {
                        self.block([x, 14., 19. * side], [3., 26., 3.], paint);
                        self.quad(
                            [x - 1.6, 32., 19. * side],
                            [x + 1.6, 32., 19. * side],
                            [x + 1.6, 48., 2. * side],
                            [x - 1.6, 48., 2. * side],
                            0x223b51,
                        )
                    }
                }
            }
            2 => {
                self.block([-17., 16., 0.], [73., 20., 38.], paint);
                for j in 0..15 {
                    self.cone(
                        [
                            -44. + (j % 5) as f32 * 13.,
                            33.,
                            -12. + (j / 5) as f32 * 12.,
                        ],
                        10.,
                        5.,
                        6. + (j * 7 % 8) as f32,
                        [0x7d919e, 0x9eabb0, 0xdbdad2][j % 3],
                    )
                }
                for z in [-1., 1.] {
                    for j in 0..6 {
                        self.block(
                            [-50. + 13. * j as f32, 16., z * 19.],
                            [3., 20., 3.],
                            0xdf6e1d,
                        )
                    }
                    self.block([-17., 35., z * 19.], [75., 3., 4.], paint);
                }
            }
            _ => {
                // Armored bullion carrier, inset vault door, reinforced cab and warning bar.
                self.block([-17., 16., 0.], [74., 29., 39.], 0x293d53);
                self.block([-17., 44., 0.], [75., 3., 40.], 0x536982);
                self.block([-17., 18., 0.], [75., 5., 40.], GOLD);
                self.block([39., 42., 0.], [7., 4., 25.], 0x1d385d);
                for z in [-1., 1.] {
                    self.block(
                        [39., 45., z * 8.],
                        [6., 4., 10.],
                        if z > 0. { 0x00ceff } else { 0xffb521 },
                    );
                    for x in [-49., -40., 4., 13.] {
                        self.block([x, 25., 20. * z], [3., 15., 2.], steel)
                    }
                    for (x, y) in [(-26., 26.), (-14., 26.), (-20., 33.)] {
                        self.block([x, y, 20. * z], [10., 6., 2.], GOLD);
                        self.block([x, y + 5., 21. * z], [9., 1., 1.], 0xffef99);
                    }
                }
                self.block([-20., 47., 0.], [22., 1., 12.], GOLD);
                self.block([-55., 18., 0.], [3., 24., 26.], steel);
                self.block([-57., 21., 0.], [2., 18., 20.], 0x1c344b);
                self.block([-58., 26., 0.], [2., 6., 6.], GOLD);
                self.block([58., 8., 0.], [3., 5., 40.], DARK);
            }
        }
    }
    fn city(&mut self, capital: bool) {
        self.block([0., 0., 0.], [90., 3., 76.], 0x25394a);
        if capital {
            // Travertine amphitheatre in front of the modern Rome skyline.
            self.cone([5., 3., 15.], 27., 27., 4., 0x926244);
            self.cone([5., 7., 15.], 16., 16., 1., 0xdcb683);
            for i in 0..24 {
                let point = |j: f32, radius: f32, y: f32| {
                    let (s, c) = (j * TAU / 24.).sin_cos();
                    [5. + c * radius, y, 15. + s * radius * 0.78]
                };
                let k = i as f32;
                let levels = if (4..15).contains(&i) { 2 } else { 3 };
                for j in 0..levels {
                    let y = 6. + j as f32 * 9.;
                    for (r, stone) in [(30., 0xe9bd83), (24., 0xc69367)] {
                        self.quad(
                            point(k, r, y),
                            point(k + 0.38, r, y),
                            point(k + 0.38, r, y + 9.),
                            point(k, r, y + 9.),
                            stone,
                        );
                        self.quad(
                            point(k, r, y + 6.5),
                            point(k + 1., r, y + 6.5),
                            point(k + 1., r, y + 9.),
                            point(k, r, y + 9.),
                            stone,
                        );
                    }
                    self.quad(
                        point(k, 30., y + 9.),
                        point(k + 1., 30., y + 9.),
                        point(k + 1., 24., y + 9.),
                        point(k, 24., y + 9.),
                        0xf6d8a2,
                    );
                }
            }
            self.block([-38., 3., 21.], [1.6, 64., 1.6], WHITE);
            for (j, color) in [0x00a574, 0xffffff, 0xef4446].into_iter().enumerate() {
                self.block([-34. + j as f32 * 7., 51., 21.], [7., 15., 1.5], color)
            }
        }
        for (i, (x, z, h)) in [
            (-25., -18., 53.),
            (0., -23., 68.),
            (25., -14., 36.),
            (-31., 5., 29.),
            (-7., 6., 42.),
            (22., 10., 55.),
            (-18., 27., 16.),
            (8., 28., 21.),
        ]
        .into_iter()
        .enumerate()
        {
            if capital && i > 2 {
                continue;
            }
            let h = if capital && i == 1 { 82. } else { h };
            let glass = [0x4583a2, 0x325774, 0x83aabc][i % 3];
            self.block([x, 3., z], [20., h, 17.], glass);
            for level in 1..(h / 6.) as i32 {
                self.block(
                    [x, level as f32 * 6., z],
                    [21., 1.7, 18.],
                    if i % 3 == 0 { 0xaecad6 } else { 0x76a5bf },
                );
                if level % 3 == 0 {
                    self.block(
                        [x + 3., level as f32 * 6. + 2., z + 8.6],
                        [7., 2., 1.],
                        0xffdf8b,
                    )
                }
            }
            for side in [-1., 1.] {
                for face in [-1., 1.] {
                    self.block([x + side * 9.5, 3., z + face * 8.], [2., h, 2.], 0xdde8ee)
                }
            }
            self.block([x, h + 3., z], [22., 2., 19.], 0xc3d8e6);
            self.block([x, h + 5., z], [9., 3., 7.], 0x7197aa);
            if i == 1 {
                self.block([x, h + 5., z], [1.5, 15., 1.5], 0xdbeeff);
                self.ball([x, h + 20., z], 1.7, 1.7, RED);
            }
        }
    }
    fn depot(&mut self, accent: u32) {
        self.block([0., 0., 0.], [95., 4., 76.], 0x3c5363);
        self.block([-3., 4., -7.], [79., 36., 46.], 0xd1dde3);
        self.block([-3., 34., -7.], [82., 7., 49.], accent);
        self.block([-3., 41., -7.], [84., 3., 51.], 0xe9f3f8);
        for x in [-28., -3., 22.] {
            self.block([x, 4., 17.], [20., 25., 2.], 0x314959);
            for y in [14., 19., 24.] {
                self.block([x, y, 18.], [18., 3., 1.], 0x728da0)
            }
            self.block([x, 4., 28.], [1., 0.5, 16.], WHITE);
            self.block([x, 44., -10.], [20., 1., 27.], 0x176088);
            self.block([x, 45., -10.], [0.8, 0.3, 27.], 0x9edaff);
        }
        for (x, y, z, c) in [
            (-29., 4., 30., 0xe88e36),
            (-29., 14., 30., 0xeba740),
            (26., 4., 31., accent),
        ] {
            self.block([x, y, z], [16., 10., 12.], c);
            self.block([x, y, z], [3., 10.5, 12.5], WHITE)
        }
    }
    fn vessel(&mut self) {
        self.block([0., 0., 0.], [103., 9., 34.], 0xda5342);
        self.block([0., 8., 0.], [110., 12., 38.], 0x18344e);
        self.block([0., 20., 0.], [109., 3., 39.], WHITE);
        self.block([-38., 23., 0.], [21., 30., 35.], 0xe4f6ff);
        self.block([-38., 44., 0.], [24., 5., 38.], 0x165278);
        self.block([-38., 51., 0.], [3., 16., 3.], 0xb8ced7);
        for i in 0..6 {
            for level in 0..2 {
                self.block(
                    [
                        -13. + 25. * (i % 3) as f32,
                        23. + level as f32 * 12.,
                        if i < 3 { -9. } else { 9. },
                    ],
                    [23., 11., 16.],
                    [0x00c5b7, 0xf79146, 0x5085ff][(i + level) % 3],
                )
            }
        }
    }
    fn suv(&mut self, color: u32) {
        self.block([0., 9., 0.], [85., 16., 39.], color);
        self.block([-8., 24., 0.], [58., 14., 36.], 0x203953);
        self.block([-8., 38., 0.], [60., 3., 38.], color);
        self.block([-8., 40., 0.], [8., 4., 27.], 0x28adfa);
        self.block([42., 14., 0.], [3., 7., 24.], DARK);
        for z in [-1., 1.] {
            self.block([42., 15., 14. * z], [4., 5., 6.], WHITE);
            self.block([-7., 22., 18. * z], [4., 18., 2.], color)
        }
        self.wheels(&[-27., 27.], 19., 10.);
    }
    fn armor(&mut self, artillery: bool) {
        self.block([0., 7., 0.], [86., 21., 45.], 0x71886e);
        self.wheels(&[-32., -11., 11., 32.], 23., 11.);
        self.block([-4., 28., 0.], [41., 15., 37.], 0x51674e);
        self.cone([-11., 43., 0.], 8., 8., 4., 0x70855a);
        self.cylinder(
            [32., 38., 0.],
            if artillery { 4. } else { 2. },
            51.,
            false,
            0x4f634a,
            DARK,
        );
        self.block([-14., 40., 10.], [1., 20., 1.], DARK);
    }
    fn station(&mut self, large: bool) {
        self.depot(0x566e60);
        let h = if large { 22. } else { 42. };
        self.block([-22., 42., -5.], [4., h, 4.], 0xadbcc8);
        self.block([-22., 42. + h, -5.], [32., 11., 8.], 0x31455a);
        self.block([-22., 47. + h, 0.], [30., 2., 2.], 0x52eeec);
        if large {
            self.ball([14., 44., -6.], 19., 22., WHITE)
        }
    }
    fn worker(&mut self, role: usize) {
        let shirt = [0xaed979, 0xd6442b, 0x6bb2cd, WHITE, 0x557759, 0x456483][role];
        let cap = [0xf1b546, 0x496c39, 0x2d5265, 0xe9a235, 0x425845, 0x354960][role];
        for x in [-7., 7.] {
            self.block([x, 0., 0.], [10., 40., 12.], 0x283c50);
            self.block([x, 0., 4.], [12., 8., 19.], DARK)
        }
        self.cone([0., 34., 0.], 15., 18., 28., shirt);
        self.block(
            [0., 31., 15.],
            [23., 26., 4.],
            if role >= 4 { 0x354638 } else { 0xff8935 },
        );
        self.block([0., 42., 18.], [18., 3., 2.], GOLD);
        self.ball([0., 70., 0.], 12., 14., SKIN);
        self.block([0., 64., 8.], [14., 7., 5.], WOOD);
        let brim = [24., 14., 16., 21., 14., 14.][role];
        self.cone([0., 77., 0.], brim, brim, 4., cap);
        self.cone([0., 80., 0.], 13., 10., 10., cap);
        for x in [-5., 5.] {
            self.block([x, 70., 11.], [3., 2., 2.], DARK);
        }
        for x in [-19., 19.] {
            self.cone([x, 38., 0.], 5., 7., 20., shirt);
            self.ball([x, 37., 0.], 5., 5., SKIN)
        }
        if role >= 4 {
            self.block([0., 71., 12.], [19., 5., 4.], 0x143552);
            self.block([0., 47., 20.], [38., 7., 6.], 0x212e39);
            self.block([20., 49., 20.], [12., 3., 3.], 0x283740);
            return;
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
    /// A thin spar between two points: two crossed strips, so it shows from every heading.
    fn rod(&mut self, a: V, b: V, r: f32, c: u32) {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let cross = |p: V, q: V| {
            [
                p[1] * q[2] - p[2] * q[1],
                p[2] * q[0] - p[0] * q[2],
                p[0] * q[1] - p[1] * q[0],
            ]
        };
        let unit = |p: V| {
            let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-6);
            p.map(|v| v * r / n)
        };
        let mut u = cross(d, [0., 1., 0.]);
        if u.iter().all(|v| v.abs() < 1e-4) {
            u = [1., 0., 0.]
        }
        let u = unit(u);
        let v = unit(cross(d, u));
        for o in [u, v] {
            let at = |p: V, k: f32| [p[0] + o[0] * k, p[1] + o[1] * k, p[2] + o[2] * k];
            self.quad(at(a, -1.), at(a, 1.), at(b, 1.), at(b, -1.), c)
        }
    }
    /// A surface of revolution through rings of (height, radius). `paint` colors each
    /// band by ring and segment, which draws stripes and bands.
    fn lathe(&mut self, [x, y, z]: V, rings: &[(f32, f32)], paint: impl Fn(usize, usize) -> u32) {
        const SEGMENTS: usize = 18;
        let at = |(h, r): (f32, f32), i: usize| {
            let (s, c) = (TAU * i as f32 / SEGMENTS as f32).sin_cos();
            [x + s * r, y + h, z + c * r]
        };
        for (j, pair) in rings.windows(2).enumerate() {
            for i in 0..SEGMENTS {
                let color = paint(j, i);
                self.quad(
                    at(pair[0], i),
                    at(pair[0], i + 1),
                    at(pair[1], i + 1),
                    at(pair[1], i),
                    color,
                )
            }
        }
    }
    /// A boat hull from the keel to the deck, pointed at the bow along +x.
    fn hull(&mut self, len: f32, beam: f32, depth: f32, bottom: u32, top: u32, deck: u32) {
        let outline = |y: f32, inset: f32| -> Vec<V> {
            let (h, b) = (len / 2. * (1. - inset * 0.35), beam / 2. * (1. - inset));
            [
                (-h, 0.84),
                (-h * 0.5, 1.),
                (h * 0.15, 1.),
                (h * 0.6, 0.74),
                (h, 0.),
            ]
            .iter()
            .map(|&(x, k)| [x, y, b * k])
            .collect()
        };
        let keel = outline(0., 0.55);
        let mid = outline(depth * 0.45, 0.12);
        let rim = outline(depth, 0.);
        let mirror = |p: V| [p[0], p[1], -p[2]];
        for (lo, hi, c) in [(&keel, &mid, bottom), (&mid, &rim, top)] {
            for k in 0..lo.len() - 1 {
                for m in [|p: V| p, mirror] {
                    self.quad(m(lo[k]), m(lo[k + 1]), m(hi[k + 1]), m(hi[k]), c)
                }
            }
            self.quad(lo[0], mirror(lo[0]), mirror(hi[0]), hi[0], c);
        }
        for k in 0..rim.len() - 1 {
            self.quad(rim[k], rim[k + 1], mirror(rim[k + 1]), mirror(rim[k]), deck)
        }
    }
    fn yacht(&mut self) {
        self.hull(96., 28., 12., 0x173a63, 0xf6f8fb, 0xc68a52);
        self.block([-31., 12., 0.], [22., 3., 18.], 0xe9eef2);
        self.block([4., 12., 0.], [32., 8., 17.], 0xf8fbff);
        self.block([4., 16., 0.], [33., 3., 17.6], 0x1b2c3f);
        self.block([-40., 12., 0.], [4., 9., 4.], 0xc0ccd6);
        let top = [8., 94., 0.];
        self.rod([8., 12., 0.], top, 0.9, 0xc9d3dc);
        self.rod([8., 25., 0.], [-36., 25., 0.], 0.8, 0x8796a3);
        self.triangle([8., 27., 0.], [8., 92., 0.], [-35., 27., 0.], 0xfffcf2);
        self.triangle([8., 27., 0.], [-35., 27., 0.], [-24., 33., 0.], 0x2e7fd9);
        self.triangle([9., 86., 0.], [46., 13., 0.], [13., 22., 0.], 0xf7f4ea);
        for z in [-13., 13.] {
            self.rod(top, [10., 12., z], 0.35, 0x52606c);
        }
        self.block([-49., 12., 0.], [2., 9., 1.], 0x52606c);
        self.block([-52., 18., 0.], [7., 4., 1.], RED);
    }
    fn motor_yacht(&mut self) {
        self.hull(108., 30., 15., 0x0f2d4f, 0xf7f9fc, 0xd9b48a);
        self.block([-48., 2., 0.], [12., 3., 26.], 0xd9b48a);
        self.block([-8., 15., 0.], [58., 12., 24.], 0xf7fafc);
        self.block([-8., 19., 0.], [59., 4.5, 24.8], 0x13263a);
        self.block([-14., 27., 0.], [40., 9., 20.], 0xf2f6fa);
        self.block([-14., 30., 0.], [41., 3.5, 20.6], 0x1d3c57);
        self.block([-18., 36., 0.], [26., 2., 18.], 0xe8edf2);
        self.block([30., 15., 0.], [16., 2., 16.], 0xf0e2c8);
        for z in [-8., 8.] {
            self.rod([-24., 38., z], [-18., 50., 0.], 0.9, 0xdfe6ec);
        }
        self.block([-18., 50., 0.], [6., 2., 6.], 0x9fb0bf);
        self.block([-56., 15., 0.], [2., 8., 1.], 0x52606c);
        self.block([-59., 20., 0.], [7., 4., 1.], 0x1f7a3a);
    }
    fn balloons(&mut self) {
        self.block([0., 0., 0.], [14., 11., 14.], 0xff4f7a);
        self.block([0., 0., 0.], [15., 11.5, 3.], GOLD);
        self.block([0., 0., 0.], [3., 11.5, 15.], GOLD);
        for (i, (x, y, z)) in [
            (-13., 66., -4.),
            (2., 86., 2.),
            (15., 70., 6.),
            (-4., 74., 13.),
            (6., 60., -12.),
            (-16., 84., 9.),
        ]
        .into_iter()
        .enumerate()
        {
            let c = [0xff3b5c, 0xffc83d, 0x3fa9ff, 0x9c5cff, 0x3ddc84, 0xff7ad9][i];
            self.rod([0., 12., 0.], [x, y - 10., z], 0.25, 0xf2f2f2);
            self.cone([x, y - 11., z], 1.2, 2.6, 2.5, c);
            self.ball([x, y, z], 8.5, 10., c);
            self.ball([x - 3., y + 4., z + 3.], 2., 2.2, 0xffffff);
        }
    }
    fn hot_air(&mut self) {
        let rings = [
            (0., 6.),
            (6., 13.),
            (16., 22.),
            (28., 27.),
            (40., 27.5),
            (50., 23.),
            (58., 15.),
            (63., 5.),
            (64., 0.),
        ];
        self.lathe([0., 30., 0.], &rings, |j, i| {
            if j == 3 {
                0x2f6fd6
            } else if i % 2 == 0 {
                0xe8402f
            } else {
                0xffd23f
            }
        });
        self.block([0., 8., 0.], [13., 10., 13.], 0x8a5a2b);
        self.block([0., 17., 0.], [14., 1.5, 14.], 0x5e3a19);
        for (x, z) in [(-6., -6.), (6., -6.), (-6., 6.), (6., 6.)] {
            self.rod([x, 18., z], [x * 0.8, 30., z * 0.8], 0.3, 0x3c2a1a);
        }
        self.glow = true;
        self.cone([0., 22., 0.], 2.5, 0.5, 7., 0xffb347);
        self.glow = false;
    }
    /// Heavy industry beside the barracks: a sawtooth hall, chimneys and a cooling tower.
    fn works(&mut self) {
        self.block([0., 0., 0.], [104., 3., 76.], 0x454b52);
        self.block([-12., 3., 12.], [62., 18., 38.], 0x8d7f74);
        for k in 0..4 {
            let x = -40. + k as f32 * 15.;
            self.quad(
                [x, 21., -7.],
                [x + 15., 21., -7.],
                [x + 15., 21., 31.],
                [x, 21., 31.],
                0x5a5f66,
            );
            self.quad(
                [x, 21., -7.],
                [x, 29., -7.],
                [x, 29., 31.],
                [x, 21., 31.],
                0x9fc7d9,
            );
            self.quad(
                [x, 29., -7.],
                [x + 15., 21., -7.],
                [x + 15., 21., 31.],
                [x, 29., 31.],
                0x6c727a,
            );
        }
        self.cylinder([30., 0., 24.], 12., 34., false, 0x55693f, 0x3f4f30);
        self.lathe(
            [-32., 3., -22.],
            &[(0., 17.), (18., 12.5), (34., 10.5), (44., 12.), (47., 12.5)],
            |_, _| 0xc4c0b8,
        );
        for (i, (x, z, h)) in [(14., -20., 72.), (28., -14., 62.), (40., -24., 54.)]
            .into_iter()
            .enumerate()
        {
            let rings = [(0., 6.), (h * 0.8, 4.4), (h * 0.86, 4.3), (h, 4.)];
            self.lathe([x, 3., z], &rings, |j, _| {
                if j == 1 {
                    0xf1ede6
                } else if i == 0 {
                    0xb3402f
                } else {
                    0x8c3b2e
                }
            });
        }
        for (x, z) in [(10., 2.), (-2., -30.)] {
            self.lathe([x, 3., z], &[(0., 7.), (16., 7.), (17., 0.)], |_, _| {
                0xa8b1b9
            });
        }
        self.rod([-20., 26., -22.], [14., 26., -20.], 1.3, 0x6e7781);
    }
    /// A stone watchtower with a timber gallery under a tiled roof, about one grid square wide.
    fn watchtower(&mut self) {
        let stone = 0xb3a58e;
        let band = 0x8d806c;
        self.block([0., 0., 0.], [34., 6., 34.], 0x7d7466);
        self.block([0., 6., 0.], [25., 58., 25.], stone);
        for y in [22., 44.] {
            self.block([0., y, 0.], [26.5, 2.5, 26.5], band)
        }
        for (x, z, w, d) in [
            (0., 12.6, 3., 1.2),
            (12.6, 0., 1.2, 3.),
            (0., -12.6, 3., 1.2),
            (-12.6, 0., 1.2, 3.),
        ] {
            self.block([x, 31., z], [w, 10., d], DARK)
        }
        self.block([0., 64., 0.], [34., 5., 34.], WOOD);
        for i in 0..4 {
            let t = -14. + i as f32 * 9.33;
            for (x, z) in [(t, 15.5), (t, -15.5), (15.5, t), (-15.5, t)] {
                self.block([x, 69., z], [4.5, 6., 4.5], stone)
            }
        }
        for (x, z) in [(-13., -13.), (13., -13.), (-13., 13.), (13., 13.)] {
            self.block([x, 69., z], [2.5, 17., 2.5], WOOD)
        }
        self.cone([0., 86., 0.], 23., 0., 21., 0xb04a2c);
        self.rod([0., 104., 0.], [0., 121., 0.], 0.8, DARK);
        self.block([5.5, 114., 0.], [10., 6., 0.8], GOLD);
        self.glow = true;
        self.cone([0., 69., 0.], 4.5, 1.5, 6., 0xffb347);
        self.glow = false;
    }
    /// A wall square: a squat stone bastion the ramparts to its neighbours run into.
    fn bastion(&mut self) {
        let stone = 0xd6c8ac;
        self.block([0., 0., 0.], [25., 38., 25.], stone);
        self.block([0., 38., 0.], [28., 3., 28.], 0xa8987c);
        for (x, z) in [(-10., -10.), (10., -10.), (-10., 10.), (10., 10.)] {
            self.block([x, 41., z], [7., 7., 7.], stone)
        }
    }
    /// A length of rampart between two wall squares, along +x.
    fn rampart(&mut self, len: f32) {
        let stone = 0xdccfb4;
        self.block([0., 0., 0.], [len, 30., 14.], stone);
        self.block([0., 30., 0.], [len, 2., 16.], 0xa8987c);
        let n = (len / 9.) as usize;
        for i in 0..n {
            let x = -len / 2. + (i as f32 + 0.5) * len / n as f32;
            for z in [-6.5, 6.5] {
                self.block([x, 32., z], [4.5, 6., 3.], stone)
            }
        }
    }
    /// A site under construction: rising courses, poles, beams, a hoist and stacked material.
    fn scaffold(&mut self, tall: bool) {
        let h = if tall { 72. } else { 32. };
        let pole = 0xc8a36a;
        self.block([0., 0., 0.], [32., 5., 32.], 0x8d806c);
        self.block(
            [0., 5., 0.],
            [24., if tall { 24. } else { 11. }, 24.],
            0xb3a58e,
        );
        let corners = [(-15., -15.), (15., -15.), (15., 15.), (-15., 15.)];
        for (x, z) in corners {
            self.rod([x, 0., z], [x, h, z], 1.3, pole)
        }
        for y in [h * 0.45, h * 0.92] {
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                self.rod([a.0, y, a.1], [b.0, y, b.1], 0.9, pole)
            }
        }
        if tall {
            self.rod([15., h, 15.], [-8., h + 13., -6.], 1.1, WOOD);
            self.rod([-8., h + 13., -6.], [-8., h - 10., -6.], 0.4, DARK);
            self.block([-8., h - 16., -6.], [6., 6., 6.], 0xa7a29c);
        }
        self.block([26., 0., 9.], [10., 7., 9.], 0xa7a29c);
        self.block([25., 7., 9.], [7., 4., 7.], 0xc4c0b8);
        for z in [-11., -15.] {
            self.cylinder([22., 2.2, z], 2.2, 17., false, WOOD, pole)
        }
    }
    /// A soft cluster of balls for smoke, smog and fog, grown around the middle of the texture.
    fn cloud(&mut self, lumps: &[(f32, f32, f32, f32)], k: f32, color: u32) {
        for &(x, y, z, r) in lumps {
            self.ball(
                [x * k, 38. + (y - 38.) * k, z * k],
                r * k,
                r * k * 0.86,
                color,
            )
        }
    }
    fn fire(&mut self) {
        self.glow = true;
        for (x, z, h, r, c) in [
            (0., 0., 52., 16., 0xff4a1a),
            (-14., 8., 34., 12., 0xff7b22),
            (13., -6., 40., 12., 0xff6018),
            (0., 0., 34., 11., 0xffa92e),
            (-3., 3., 20., 8., 0xffe680),
            (6., 9., 16., 6., 0xffd04a),
        ] {
            self.cone([x, 0., z], r, 0., h, c)
        }
        self.glow = false;
    }
    /// Blur color and coverage together so the silhouette dissolves at its edge.
    fn soften(&mut self, radius: usize) {
        let mut px: Vec<[f32; 4]> = self
            .rgba
            .chunks(4)
            .map(|p| {
                let a = p[3] as f32 / 255.;
                [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
            })
            .collect();
        let width = (2 * radius + 1) as f32;
        for _ in 0..3 {
            for (step, span) in [(1, N), (N, 1)] {
                for line in 0..N {
                    let start = line * span;
                    let mut sum = [0f32; 4];
                    let at = |i: isize| start + (i.clamp(0, N as isize - 1) as usize) * step;
                    for i in -(radius as isize)..=radius as isize {
                        let p = px[at(i)];
                        (0..4).for_each(|c| sum[c] += p[c]);
                    }
                    let mut out = vec![[0f32; 4]; N];
                    for (i, o) in out.iter_mut().enumerate() {
                        *o = sum.map(|v| v / width);
                        let (add, sub) = (
                            px[at(i as isize + radius as isize + 1)],
                            px[at(i as isize - radius as isize)],
                        );
                        (0..4).for_each(|c| sum[c] += add[c] - sub[c]);
                    }
                    for (i, o) in out.into_iter().enumerate() {
                        px[start + i * step] = o
                    }
                }
            }
        }
        for (p, q) in self.rgba.chunks_mut(4).zip(px) {
            let a = q[3].clamp(0., 1.);
            for c in 0..3 {
                p[c] = if a > 0.001 {
                    (q[c] / a).min(255.) as u8
                } else {
                    0
                }
            }
            p[3] = (a * 255.) as u8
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
/// Raised asphalt, verges and lane markings along the trunk roads. Fetch the
/// endpoints straight from the routing graph, skipping the dotted sea crossings.
/// Roads between comuni are drawn flat on the map when it is close.
pub fn road_mesh(world: &crate::geo::World, trunks: &[(usize, usize)]) {
    let mut m = Model::geometry();
    for &(i, j) in trunks {
        if world.ferry(i, j) {
            continue;
        }
        let (x, z) = world.areas[i].center;
        let (u, v) = world.areas[j].center;
        let len = (u - x).hypot(v - z).max(0.001);
        let (dx, dz) = ((u - x) / len, (v - z) / len);
        let p = |d: f32, w: f32, y| [x + d * dx - w * dz, y, z + d * dz + w * dx];
        for side in [-1., 1.] {
            let edge = |d| p(d, side * 0.68, 0.28);
            let verge = |d| p(d, side * 1.04, 0.0);
            m.quad(verge(0.), verge(len), edge(len), edge(0.), 0xc6b88b);
        }
        let mut strip = |start, end, w: f32, y, color| {
            m.quad(
                p(start, w, y),
                p(end, w, y),
                p(end, -w, y),
                p(start, -w, y),
                color,
            )
        };
        strip(0., len, 0.68, 0.28, 0x40515a);
        for k in 0..(len / 3.) as usize {
            let d = k as f32 * 3. + 0.7;
            strip(d, d + 1.6, 0.077, 0.32, 0xffedb5);
        }
    }
    m.upload("roads");
}

/// Small scenery meshes, reused in clusters across the map and in camp.
fn landscape_meshes() {
    let mut m = Model::geometry();
    for (x, z, h, tint) in [
        (0., 0., 6., 0x185c46),
        (-2.4, 1., 4.7, 0x307856),
        (2., -1., 4., 0x44875b),
    ] {
        m.block([x, -0.6, z], [0.46, 2., 0.46], WOOD);
        for (y, r, col) in [(0.8, 1.48, tint), (1.8, 1.15, tint + 0x0a1206)] {
            for i in 0..6 {
                let corner = |k: f32| {
                    let (s, c) = (k * TAU / 6.).sin_cos();
                    [x + c * r, y, z + s * r]
                };
                m.triangle(
                    corner(i as f32),
                    corner(i as f32 + 1.),
                    [x, h + y - 1.8, z],
                    col,
                );
            }
        }
    }
    m.upload("grove");
    let mut m = Model::geometry();
    for (x, z, h) in [(0., 0., 2.8), (-4., 2., 1.9), (1., 4., 1.7)] {
        m.block([x, -0.45, z], [3.4, h + 0.45, 2.4], 0xffedc9);
        for side in [-1., 1.] {
            let v = z + 1.45 * side;
            m.quad(
                [x - 1.9, h, v],
                [x + 1.9, h, v],
                [x + 1.9, h + 0.85, z],
                [x - 1.9, h + 0.85, z],
                0xc45630,
            );
            m.triangle(
                [x + 1.7 * side, h, z - 1.2],
                [x + 1.7 * side, h, z + 1.2],
                [x + 1.7 * side, h + 0.85, z],
                WHITE,
            );
            m.block([x + side, h * 0.4, z + 1.2], [0.6, 0.75, 0.15], 0x275369)
        }
    }
    m.upload("hamlet");
    let mut m = Model::geometry();
    for i in 0..7 {
        m.block(
            [i as f32 * 1.2 - 3.6, -0.3, 0.],
            [1., 1., 6.5],
            if i % 3 == 0 { 0xeeb641 } else { 0xb6b95b },
        );
    }
    m.upload("crops")
}
pub fn definitions() -> String {
    landscape_meshes();
    let mut out = String::new();
    let mut add = |key: &str, angle, draw: fn(&mut Model)| {
        let mut m = Model::new(angle);
        m.capture = true;
        draw(&mut m);
        m.upload(&format!("m{key}"));
        out += &format!(
            r#"<image id="m{key}" x="-64" y="-96.5" width="128" height="128" href="data:image/png;base64,{}"/>"#,
            m.encode()
        )
    };
    add("rome", 0.48, |m| m.city(true));
    add("town", 0.68, |m| m.city(false));
    add("suburb", 0.28, |m| {
        for (x, z, h) in [
            (-24., -16., 31.),
            (8., -20., 48.),
            (27., 9., 24.),
            (-8., 12., 18.),
        ] {
            m.block([x, 0., z], [25., h, 21.], 0xf1d6ac);
            for row in 0..(h / 8.) as usize {
                for face in [-1., 1.] {
                    for d in [-7., 0., 7.] {
                        m.block(
                            [x + d, 2. + 8. * row as f32, z + face * 10.5],
                            [3.6, 4.6, 1.],
                            0x275674,
                        )
                    }
                    for d in [-5., 5.] {
                        m.block(
                            [x + face * 12.5, 2. + 8. * row as f32, z + d],
                            [1., 4.6, 3.6],
                            0x38677a,
                        )
                    }
                }
            }
            for side in [-1., 1.] {
                let v = z + side * 12.;
                m.quad(
                    [x - 14., h, v],
                    [x + 14., h, v],
                    [x + 14., h + 8., z],
                    [x - 14., h + 8., z],
                    0xd46643,
                );
                m.triangle(
                    [x + side * 12.5, h, z - 10.5],
                    [x + side * 12.5, h, z + 10.5],
                    [x + side * 12.5, h + 8., z],
                    0xffe6bd,
                );
            }
        }
    });
    add("warehouse", 0.53, |m| m.depot(0x10a99b));
    add("bank", 0.44, |m| m.depot(0xe4a23a));
    add("soldier", -0.36, |m| m.worker(4));
    add("envoy", 0.6, |m| m.suv(0xeff4fa));
    add("ship", 0.50, Model::vessel);
    add("rival", 0.44, |m| m.worker(5));
    add("hall", 0.42, |m| m.city(false));
    add("farmer", -0.24, |m| m.worker(0));
    add("logger", -0.36, |m| m.worker(1));
    add("mason", -0.20, |m| m.worker(2));
    add("worker", -0.26, |m| m.worker(3));
    add("forest", 0.30, |m| {
        for (y, z) in [(5., 25.), (5., 35.), (14., 30.)] {
            m.cylinder([-19., y, z], 5., 43., false, 0x964d27, 0xffdb94);
            for x in [-35., -4.] {
                m.cylinder([x, y, z], 5.4, 2., false, 0x31405a, 0x31405a)
            }
        }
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
        // Tracked excavator and a jointed boom in front of the cut.
        m.block([0., 0., 34.], [34., 7., 16.], DARK);
        m.block([-2., 7., 34.], [26., 9., 15.], GOLD);
        m.block([-6., 16., 34.], [13., 12., 13.], 0x284458);
        m.block([-6., 28., 34.], [15., 2., 15.], GOLD);
        m.rod([6., 14., 34.], [24., 38., 34.], 3., GOLD);
        m.rod([24., 38., 34.], [36., 18., 34.], 2.5, GOLD);
        m.block([34., 11., 34.], [11., 8., 12.], DARK)
    });
    add("farm", 0.51, |m| {
        m.block([0., 0., 0.], [85., 5., 66.], 0x835630);
        for n in -3..=3 {
            m.block([n as f32 * 11., 4., 0.], [8., 8., 62.], 0xdbae46)
        }
        m.block([-18., 12., -12.], [31., 24., 25.], 0xdde8ee);
        m.block([-18., 36., -12.], [34., 3., 28.], 0x235579);
        m.block([-18., 12., 1.], [13., 16., 2.], 0xc74a35);
        m.cone([20., 12., -19.], 11., 11., 36., 0xced3cf);
        for y in [16., 30., 43.] {
            m.cone([20., y, -19.], 11.5, 11.5, 2., 0x7d8d9c)
        }
        m.cone([20., 48., -19.], 12., 1., 11., 0xbb4330);
        m.block([-14., 16., 22.], [28., 9., 13.], 0x3c9f49);
        m.block([-20., 25., 22.], [13., 9., 12.], 0x205573);
        m.block([-20., 34., 22.], [15., 2., 14.], 0xe9f9e3);
        for z in [14., 30.] {
            m.cylinder([-22., 19., z], 8., 5., true, DARK, GOLD);
            m.cylinder([-4., 17., z], 5., 4., true, DARK, GOLD);
        }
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
    add("barracks", 0.48, |m| {
        m.depot(0x608763);
        m.block([-38., 4., 32.], [2., 65., 2.], 0xb8bec3);
        m.block([-24., 51., 32.], [27., 17., 2.], 0x42624c);
        for y in [55., 61.] {
            m.block([-24., y, 33.], [14., 2., 1.], WHITE)
        }
    });
    add("stable", 0.38, |m| {
        m.depot(0x518ca1);
        m.block([0., 8., 29.], [30., 11., 15.], 0x607a5a);
        m.block([0., 19., 29.], [16., 9., 11.], 0x446450);
        m.block([15., 24., 29.], [17., 3., 3.], DARK);
        for z in [21., 37.] {
            for x in [-10., 0., 10.] {
                m.cylinder([x, 8., z], 5., 3., true, DARK, 0x47535a)
            }
        }
    });
    add("foundry", 0.55, |m| m.depot(0xe9a34b));
    add("tower", 0.32, |m| m.station(false));
    add("castle", 0.48, |m| m.station(true));
    add("yacht", 0.95, Model::yacht);
    add("cruiser", -0.62, Model::motor_yacht);
    add("balloons", 0.3, Model::balloons);
    add("hotair", 0.4, Model::hot_air);
    add("works", 0.62, Model::works);
    add("cavalry", 0.48, |m| m.armor(false));
    add("cannon", 0.58, |m| m.armor(true));
    add("watch", 0.6, Model::watchtower);
    add("wall", 0.6, Model::bastion);
    add("rampart", 0., |m| m.rampart(40.));
    add("rampartd", 0., |m| m.rampart(56.6));
    add("scaffold", 0.6, |m| m.scaffold(true));
    add("footing", 0.6, |m| m.scaffold(false));
    // Cache the real model from twelve headings. The map changes heading at each junction.
    for heading in 0..12 {
        for kind in 0..5 {
            let mut m = Model::new(TAU * heading as f32 / 12.);
            m.capture = heading == 0;
            if kind == 4 {
                m.vessel()
            } else {
                m.truck(kind)
            }
            if m.capture {
                m.upload(&format!("rig{kind}"))
            }
            out += &format!(
                r#"<image id="rig{kind}-{heading}" x="-64" y="-96.5" width="128" height="128" href="data:image/png;base64,{}"/>"#,
                m.encode()
            );
        }
    }
    out
}
/// Lumps of a smoke puff, a smog haze and a fog bank around the middle of the texture.
const PUFF: [(f32, f32, f32, f32); 7] = [
    (0., 38., 0., 16.),
    (-12., 32., 4., 12.),
    (12., 34., -3., 13.),
    (-4., 48., -5., 12.),
    (8., 46., 6., 11.),
    (-15., 42., -6., 9.),
    (15., 28., 5., 9.),
];
const HAZE: [(f32, f32, f32, f32); 7] = [
    (-26., 34., 0., 14.),
    (-8., 38., 5., 17.),
    (10., 37., -4., 17.),
    (28., 33., 2., 13.),
    (0., 45., 0., 13.),
    (-18., 44., -6., 10.),
    (20., 44., 7., 10.),
];
const BANK: [(f32, f32, f32, f32); 9] = [
    (-40., 33., 0., 13.),
    (-22., 37., 4., 17.),
    (0., 39., -2., 19.),
    (22., 36., 3., 17.),
    (40., 32., -2., 13.),
    (-10., 46., 0., 12.),
    (12., 47., 2., 12.),
    (-30., 29., 6., 10.),
    (30., 29., -6., 10.),
];
/// Translucent sprites for the weather layer: smoke, chimney fumes, smog, fog and fire.
pub fn sprites() -> String {
    let mut out = String::new();
    let mut add = |key: &str, base: bool, soft: usize, draw: &dyn Fn(&mut Model)| {
        let mut m = Model::new(0.4);
        draw(&mut m);
        if soft > 0 {
            m.soften(soft)
        }
        let y = if base { -96.5 } else { -64. };
        out += &format!(
            r#"<image id="w{key}" x="-64" y="{y}" width="128" height="128" href="data:image/png;base64,{}"/>"#,
            m.encode()
        )
    };
    add("smoke", false, 5, &|m| m.cloud(&PUFF, 1.75, 0x4a4542));
    add("ash", false, 5, &|m| m.cloud(&PUFF, 1.75, 0xb7b2aa));
    add("smog", false, 7, &|m| m.cloud(&HAZE, 1.45, 0x9a8963));
    add("fog", false, 8, &|m| m.cloud(&BANK, 1.1, 0xe9f0f5));
    add("fire", true, 2, &|m| m.fire());
    out
}
