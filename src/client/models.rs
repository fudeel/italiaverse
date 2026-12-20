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
                self.block([x + side * 9.5, 3., z + 8.], [2., h, 2.], 0xdde8ee)
            }
            self.block([x, h + 3., z], [22., 2., 19.], 0xf3fbff);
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
    add("rome", 0.48, |m| m.city(true));
    add("town", 0.68, |m| m.city(false));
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
        m.block([-18., 12., -12.], [31., 24., 25.], 0xdde8ee);
        m.block([-18., 36., -12.], [34., 3., 28.], 0x235579);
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
    add("barracks", 0.48, |m| m.depot(0x608763));
    add("stable", 0.38, |m| m.depot(0x518ca1));
    add("foundry", 0.55, |m| m.depot(0xe9a34b));
    add("tower", 0.32, |m| m.station(false));
    add("castle", 0.48, |m| m.station(true));
    add("cavalry", 0.48, |m| m.armor(false));
    add("cannon", 0.58, |m| m.armor(true));
    // Cache the real model from twelve headings. The map changes heading at each junction.
    for heading in 0..12 {
        for kind in 0..5 {
            let mut m = Model::new(TAU * heading as f32 / 12.);
            if kind == 4 {
                m.vessel()
            } else {
                m.truck(kind)
            }
            out += &format!(
                r#"<image id="rig{kind}-{heading}" x="-64" y="-96.5" width="128" height="128" href="data:image/png;base64,{}"/>"#,
                m.encode()
            );
        }
    }
    out
}
