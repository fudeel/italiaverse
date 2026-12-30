//! Shared geometry for the live 3D map and the software-rendered UI icons.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::f32::consts::TAU;
pub(super) type V = [f32; 3];
use super::props::{joint, tone};
const N: usize = 256;
const GOLD: u32 = 0xffc457;
const SKIN: u32 = 0xe6a16c;
const WOOD: u32 = 0x66371c;
const DARK: u32 = 0x222633;
const RED: u32 = 0xcc331c;
pub(super) struct Model {
    vertices: Vec<f32>,
    capture: bool,
    rgba: Vec<u8>,
    depth: Vec<f32>,
    angle: f32,
    /// Flames and sparks light themselves.
    glow: bool,
    /// The joint of the parts being drawn and its pivot, read by the shader in web/scene.js.
    pub(super) rig: [f32; 4],
    /// Offset and scale of the shapes being drawn, to reuse map scenery inside an icon.
    pub(super) frame: (V, f32),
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
            rig: [0.; 4],
            frame: ([0.; 3], 1.),
        }
    }
    pub(super) fn geometry() -> Self {
        Self {
            rgba: Vec::new(),
            depth: Vec::new(),
            capture: true,
            angle: 0.,
            glow: false,
            rig: [0.; 4],
            frame: ([0.; 3], 1.),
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
    pub(super) fn triangle(&mut self, a: V, b: V, c: V, color: u32) {
        let ([x, y, z], k) = self.frame;
        let place = |p: V| [x + p[0] * k, y + p[1] * k, z + p[2] * k];
        let [a, b, c] = [a, b, c].map(place);
        if self.capture {
            for [x, y, z] in [a, b, c] {
                self.vertices.extend([x, y, z, color as f32]);
                let [joint, x, y, z] = self.rig;
                let [x, y, z] = place([x, y, z]);
                self.vertices.extend([joint, x, y, z])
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
    pub(super) fn upload(&self, key: &str) {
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
    pub(super) fn quad(&mut self, a: V, b: V, c: V, d: V, color: u32) {
        self.triangle(a, b, c, color);
        self.triangle(a, c, d, color)
    }
    pub(super) fn block(&mut self, [x, y, z]: V, [w, h, d]: V, c: u32) {
        let (a, b, u, v, t) = (x - w / 2., x + w / 2., z - d / 2., z + d / 2., y + h);
        for q in [a, b] {
            self.quad([q, y, u], [q, y, v], [q, t, v], [q, t, u], c)
        }
        for q in [u, v] {
            self.quad([a, y, q], [b, y, q], [b, t, q], [a, t, q], c)
        }
        self.quad([a, t, u], [a, t, v], [b, t, v], [b, t, u], c)
    }
    pub(super) fn cone(&mut self, at: V, r: f32, end: f32, h: f32, c: u32) {
        self.prism(at, r, end, h, 8, c)
    }
    fn ball(&mut self, [x, y, z]: V, r: f32, h: f32, c: u32) {
        for i in 0..5 {
            let (s, t) = (TAU * (i as f32 - 2.5) / 10.).sin_cos();
            let (u, v) = (TAU * (i as f32 - 1.5) / 10.).sin_cos();
            self.cone([x, y + s * h, z], t * r, v * r, (u - s) * h, c)
        }
    }
    // Capped cylinders along the axle or along the truck bed, used for tires and stacked logs.
    pub(super) fn cylinder(
        &mut self,
        [x, y, z]: V,
        r: f32,
        len: f32,
        axle: bool,
        side: u32,
        cap: u32,
    ) {
        let p = |i: usize, d: f32| {
            let (s, c) = (TAU * i as f32 / 10.).sin_cos();
            if axle {
                [x + s * r, y + c * r, z + d]
            } else {
                [x + d, y + c * r, z + s * r]
            }
        };
        let a = len / 2.;
        for i in 0..10 {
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
            self.joint(joint::WHEEL, [x, r, 0.]);
            for sign in [-1., 1.] {
                let z = sign * width;
                self.cylinder([x, r, z], r, 7., true, 0x23282e, 0x2e353c);
                self.cylinder(
                    [x, r, z + sign * 3.6],
                    r * 0.52,
                    1.,
                    true,
                    0xc9d3d8,
                    0xe3e9ec,
                );
            }
        }
        self.rigid()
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
    pub(super) fn vessel(&mut self) {
        self.hull(122., 38., 20., 0xc2452f, 0x274b66, 0xd9c9a8);
        self.block([-38., 20., 0.], [22., 26., 28.], 0xfaf3e3);
        self.block([-38., 38., 0.], [23., 4., 29.], 0x3d6f8f);
        self.taper([-38., 46., 0.], [26., 6., 32.], 0.8, 0xe8e0cc);
        self.prism([-42., 52., 0.], 5., 4., 13., 8, 0xe0583c);
        for i in 0..6 {
            for level in 0..2 - i % 3 / 2 {
                self.block(
                    [
                        -11. + 21. * (i % 3) as f32,
                        20. + level as f32 * 11.,
                        if i < 3 { -8. } else { 8. },
                    ],
                    [19.5, 10.5, 14.5],
                    [0x2fb3a2, 0xf2a03f, 0x5b8ee0, 0xe5634c][(i + level) % 4],
                )
            }
        }
    }
    /// Low, grey and built around two pairs of heavy guns.
    fn siege_ship(&mut self) {
        self.hull(134., 33., 15., 0x55656f, 0x2f3b46, 0x9aa7ad);
        self.block([-14., 15., 0.], [44., 10., 21.], 0x8d9ba3);
        self.block([-12., 25., 0.], [22., 13., 16.], 0xaab6bb);
        self.block([-11.6, 31., 0.], [22.4, 3.6, 16.6], 0x1b2c3f);
        self.prism([-30., 25., 0.], 5., 4., 13., 8, 0x4c5860);
        for (x, bow) in [(29., 1.), (-49., -1.)] {
            self.taper([x, 15., 0.], [21., 10., 18.], 0.78, 0x71818a);
            for z in [-4.5, 4.5] {
                self.rod(
                    [x + 7. * bow, 20.5, z],
                    [x + 31. * bow, 26., z],
                    1.7,
                    0x38434b,
                )
            }
        }
        self.rod([-14., 38., 0.], [-14., 66., 0.], 1.1, 0x39444c);
        self.block([-20., 59., 0.], [11., 7., 1.], RED);
    }
    fn suv(&mut self, color: u32) {
        self.taper([0., 9., 0.], [88., 17., 40.], 0.94, color);
        self.taper([-6., 26., 0.], [58., 17., 36.], 0.78, 0x2c4a5c);
        self.block([-6., 42., 0.], [42., 3., 28.], color);
        self.block([43., 12., 0.], [4., 6., 34.], 0x4a5359);
        for z in [-1., 1.] {
            self.joint(joint::LAMP, [0.; 3]);
            self.block([43., 18., 13. * z], [3., 5., 7.], 0xfff2c0);
            self.rigid();
            // Pennants on the bonnet mark an official car.
            self.block([34., 25., 17. * z], [1.4, 20., 1.4], 0x7a5b3f);
            self.joint(joint::CLOTH, [34., 40., 17. * z]);
            self.quad(
                [34., 35., 17. * z],
                [18., 36., 17. * z],
                [18., 44., 17. * z],
                [34., 45., 17. * z],
                0x4fa7d8,
            );
            self.rigid();
        }
        self.wheels(&[-27., 27.], 18., 10.);
    }
    /// A tank, or a gun on tracks. It faces +x like everything that drives.
    pub(super) fn armor(&mut self, artillery: bool) {
        let (hull, light, track) = (0xc2ad74, 0xdac891, 0x4a4238);
        for z in [-19., 19.] {
            self.taper([0., 3., z], [88., 17., 13.], 0.86, track);
            for x in [-27., -9., 9., 27.] {
                self.joint(joint::WHEEL, [x, 9., 0.]);
                self.cylinder(
                    [x, 9., z + z.signum() * 6.8],
                    6.5,
                    1.6,
                    true,
                    0x59634f,
                    0xaab58f,
                )
            }
            self.rigid();
            self.block([0., 19., z], [90., 3., 15.], hull);
        }
        self.taper([0., 10., 0.], [82., 15., 28.], 0.9, hull);
        self.joint(joint::DYED, [0.; 3]);
        self.block([-37., 21., 0.], [12., 5., 34.], 0xd0583f);
        self.block([39., 14., 0.], [4., 8., 30.], 0xd0583f);
        self.rigid();
        if artillery {
            self.taper([-14., 24., 0.], [44., 24., 34.], 0.72, light);
            self.joint(joint::RECOIL, [0.; 3]);
            self.rod([2., 38., 0.], [62., 66., 0.], 4.2, hull);
            self.rod([54., 62.4, 0.], [64., 67., 0.], 5.8, 0x4c5744);
            self.rigid();
            self.block([-36., 24., 0.], [10., 12., 30.], 0xb98f55);
        } else {
            self.prism([-6., 25., 0.], 21., 15., 14., 6, light);
            self.joint(joint::DYED, [0.; 3]);
            self.prism([-8., 39.5, 0.], 12.5, 10., 3.5, 6, 0xd0583f);
            self.rigid();
            self.joint(joint::RECOIL, [0.; 3]);
            self.cylinder([32., 33., 0.], 2.9, 48., false, hull, 0x4c5744);
            self.cylinder([54., 33., 0.], 4.2, 7., false, 0x4c5744, 0x343b30);
            self.rigid();
        }
        self.rod([-22., 38., 9.], [-28., 66., 9.], 0.7, 0x3b4238);
    }
    /// A boat on eight wheels: a tall bow, a small turret and a propeller at the stern.
    fn amphibian(&mut self) {
        let (hull, light, dark) = (0x6e9c8f, 0x8fbaa9, 0x37443f);
        for z in [-18., 18.] {
            for x in [-31., -11., 11., 31.] {
                self.joint(joint::WHEEL, [x, 9.5, 0.]);
                self.cylinder([x, 9.5, z], 9.5, 8., true, dark, 0x9aa79f);
            }
            self.rigid();
        }
        self.taper([-2., 13., 0.], [84., 15., 32.], 1.12, hull);
        self.taper([44., 18., 0.], [14., 13., 26.], 1.3, light);
        self.block([-2., 28., 0.], [80., 3., 35.], light);
        self.joint(joint::DYED, [0.; 3]);
        self.block([-4., 21., 0.], [66., 4., 38.5], 0xd0583f);
        self.rigid();
        self.prism([4., 31., 0.], 14., 10., 10., 6, hull);
        self.joint(joint::DYED, [0.; 3]);
        self.prism([3., 41., 0.], 8.5, 6.5, 3., 6, 0xd0583f);
        self.rigid();
        self.joint(joint::RECOIL, [0.; 3]);
        self.cylinder([26., 37., 0.], 1.9, 30., false, dark, dark);
        self.rigid();
        // The splash board and the screw show that it swims.
        self.block([36., 31., 0.], [3., 9., 30.], 0xf2efe2);
        self.prism([-48., 12., 0.], 5., 5., 3., 6, 0xe2b04a);
        self.rod([-30., 31., 11.], [-36., 62., 11.], 0.7, dark);
    }
    /// A person with big hands and a big heart, facing +x. Roles 0 to 3 work, 4 to 6 serve:
    /// a soldier, a foreign one and a ranger in a rain cape.
    fn worker(&mut self, role: usize) {
        let shirt = [
            0x9cc75a, 0xd9553d, 0x6bb2cd, 0xf6ead0, 0xbfa871, 0x8d9bb0, 0x66805a, 0xb89a6a,
            0x4a6fa5,
        ][role];
        let trousers = [
            0x4d6b8a, 0x57483d, 0x5b6470, 0x4d6b8a, 0x9a8455, 0x66758c, 0x4c5a45, 0x39424f,
            0x2f3f5c,
        ][role];
        let boots = 0x4b3528;
        let soldier = (4..7).contains(&role);
        for (kind, z) in [(joint::LEFT_LEG, -8.), (joint::RIGHT_LEG, 8.)] {
            self.joint(kind, [0., 32., 0.]);
            self.taper([0., 6., z], [13., 28., 12.], 1.08, trousers);
            self.block([3., 0., z], [21., 9., 13.], boots);
        }
        self.joint(joint::BODY, [0.; 3]);
        self.taper([0., 31., 0.], [22., 29., 32.], 1.14, shirt);
        self.block([0., 31., 0.], [24., 5., 34.], boots);
        if soldier {
            // The vest and the scarf carry the color of the region.
            self.taper(
                [0., 38., 0.],
                [27., 18., 34.],
                1.04,
                [0x7d6b45, 0x56657d, 0x3e5641][role - 4],
            );
            self.block([-16., 36., 0.], [11., 24., 24.], 0x8a7350);
            self.joint(joint::HELMET, [0.; 3]);
            self.prism([0., 57., 0.], 15., 11., 6., 8, 0xd0583f);
            self.joint(joint::BODY, [0.; 3]);
        } else {
            self.block([12.5, 34., 0.], [3., 20., 20.], tone(shirt, 0.86));
        }
        self.ball([0., 74., 0.], 14., 15., SKIN);
        self.block([14., 71., 0.], [4., 5., 5.], tone(SKIN, 0.92));
        for z in [-5.5, 5.5] {
            self.block([12.6, 75., z], [2.4, 4., 2.8], 0x2b2320)
        }
        match role {
            0 => {
                self.prism([0., 80., 0.], 25., 23., 3., 10, 0xf0cd73);
                self.prism([0., 83., 0.], 14., 10., 9., 8, 0xe9c060);
            }
            1 => {
                self.prism([0., 79., 0.], 15.5, 11., 10., 8, 0x3f6b4b);
                self.taper([4., 60., 0.], [17., 11., 20.], 1.1, 0x7a4a2b);
            }
            2 | 3 => {
                self.prism([0., 79., 0.], 18., 17., 3., 8, 0xf2a93b);
                self.prism([0., 82., 0.], 15.5, 9., 9., 8, 0xf7bb4c);
            }
            6 => {
                // A hood and a cape against the weather, in the color of the region.
                self.taper([-3., 34., 0.], [30., 26., 42.], 0.72, 0x3e5641);
                self.joint(joint::HELMET, [0.; 3]);
                self.taper([-2., 55., 0.], [30., 7., 40.], 0.7, 0xd0583f);
                self.prism([-3., 72., 0.], 19., 17., 9., 8, 0x54704f);
                self.prism([-4., 81., 0.], 17., 5., 13., 8, 0x64835d);
                self.joint(joint::BODY, [0.; 3]);
            }
            7 => {
                // A long coat with the collar up, a hat and dark glasses.
                self.taper([0., 16., 0.], [27., 22., 38.], 0.86, tone(shirt, 0.92));
                self.block([0., 38., 0.], [25., 4., 34.], 0x5b4326);
                self.taper([-3., 56., 0.], [22., 10., 30.], 0.92, tone(shirt, 1.12));
                self.block([13.4, 74., 0.], [3., 5., 19.], 0x15181d);
                self.prism([0., 80., 0.], 23., 23., 2.6, 10, 0x2c323c);
                self.prism([0., 82.6, 0.], 14.5, 14., 4., 8, 0xa63a35);
                self.prism([0., 86., 0.], 14., 11., 8., 8, 0x39424f);
            }
            8 => {
                // An officer with a cap.
                self.block([13.2, 50., -7.], [2., 6., 5.], GOLD);
                self.block([13., 80., 0.], [13., 2., 21.], 0x1b2433);
                self.prism([0., 80., 0.], 15., 15.5, 5., 10, 0x2f3f5c);
                self.prism([0., 85., 0.], 19., 17., 5., 10, 0x4a6fa5);
                self.block([14.5, 82., 0.], [2., 5., 5.], GOLD);
            }
            _ => {
                self.joint(joint::HELMET, [0.; 3]);
                self.prism([-1., 77., 0.], 18.5, 15., 8., 8, 0xd0583f);
                self.prism([-1., 85., 0.], 15., 7., 6., 8, 0xe0735a);
                self.joint(joint::BODY, [0.; 3]);
            }
        }
        if soldier {
            for z in [-19., 19.] {
                self.rod([0., 54., z], [14., 41., z * 0.62], 5.4, shirt);
                self.ball([17., 42., z * 0.5], 5., 5., SKIN)
            }
            self.joint(joint::RECOIL, [0.; 3]);
            self.block([18., 42., 1.], [36., 5., 4.5], 0x3c342c);
            self.block([5., 38., 1.], [11., 8., 4.5], 0x7a5233);
            self.block([42., 43.5, 1.], [16., 2.6, 2.6], 0x59646b);
            self.block([22., 35., 1.], [4., 8., 3.6], 0x3c342c);
            self.rigid();
            return;
        }
        self.joint(joint::LEFT_ARM, [0., 56., -20.]);
        self.taper([1., 36., -20.], [10., 21., 9.], 1.12, shirt);
        self.ball([2., 33., -20.], 6., 6., SKIN);
        self.joint(joint::RIGHT_ARM, [0., 56., 20.]);
        self.rod([0., 54., 20.], [16., 42., 20.], 5.2, shirt);
        self.ball([18., 41., 20.], 6., 6., SKIN);
        if role == 7 {
            // What the spy came for.
            self.block([18., 18., 20.], [24., 18., 7.], 0x6b4427);
            self.block([18., 25., 20.], [25., 3., 8.], 0x4a2e1a);
            self.block([18., 36., 20.], [9., 3., 3.], 0x4a2e1a);
            return self.rigid();
        }
        if role == 8 {
            self.block([22., 40., 20.], [14., 5., 5.], 0x3b3f47);
            self.prism([30., 38., 20.], 5., 5., 9., 8, 0x59646b);
            self.glow = true;
            self.ball([36., 42.5, 20.], 4.5, 4.5, 0xffe9a0);
            self.glow = false;
            return self.rigid();
        }
        let steel = 0xb9c4c8;
        let tool = [20., 0., 20.];
        self.block([tool[0], 14., tool[2]], [3.6, 58., 3.6], WOOD);
        match role {
            0 => {
                self.block([20., 70., 20.], [4., 4., 22.], WOOD);
                for z in [11., 20., 29.] {
                    self.prism([20., 73., z], 2., 0.4, 17., 5, steel)
                }
            }
            1 => {
                self.block([22., 62., 20.], [16., 8., 5.], 0x59646b);
                self.taper([32., 57., 20.], [7., 18., 5.], 1., steel);
            }
            2 => {
                self.rod([4., 64., 20.], [20., 72., 20.], 3., 0x59646b);
                self.rod([20., 72., 20.], [38., 64., 20.], 3., 0x59646b);
            }
            _ => self.block([21., 66., 20.], [21., 11., 10.], 0x59646b),
        }
        self.rigid()
    }
    /// A thin spar between two points: two crossed strips, so it shows from every heading.
    pub(super) fn rod(&mut self, a: V, b: V, r: f32, c: u32) {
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
        const SEGMENTS: usize = 12;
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
    pub(super) fn hull(
        &mut self,
        len: f32,
        beam: f32,
        depth: f32,
        bottom: u32,
        top: u32,
        deck: u32,
    ) {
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
    /// The rendered icon as an SVG definition.
    fn image(&self, id: &str) -> String {
        format!(
            r#"<image id="{id}" x="-64" y="-96.5" width="128" height="128" href="data:image/png;base64,{}"/>"#,
            self.encode()
        )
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
    super::props::upload();
    let mut out = String::new();
    let mut add = |key: &str, angle, draw: fn(&mut Model)| {
        let mut m = Model::new(angle);
        m.capture = true;
        draw(&mut m);
        m.upload(&format!("m{key}"));
        out += &m.image(&format!("m{key}"))
    };
    add("soldier", 1.0, |m| m.worker(4));
    add("rival", 1.0, |m| m.worker(5));
    add("farmer", 1.0, |m| m.worker(0));
    add("logger", 1.0, |m| m.worker(1));
    add("mason", 1.0, |m| m.worker(2));
    add("worker", 1.0, |m| m.worker(3));
    add("cavalry", 0.55, |m| m.armor(false));
    add("cannon", 0.55, |m| m.armor(true));
    add("ranger", 1.0, |m| m.worker(6));
    add("spy", 1.0, |m| m.worker(7));
    add("guard", 1.0, |m| m.worker(8));
    add("amphibian", 0.55, Model::amphibian);
    add("envoy", 0.6, |m| m.suv(0xf6f1e4));
    add("ship", 0.5, Model::vessel);
    add("siegeship", 0.5, Model::siege_ship);
    add("yacht", 0.95, Model::yacht);
    add("cruiser", -0.62, Model::motor_yacht);
    add("balloons", 0.3, Model::balloons);
    add("hotair", 0.4, Model::hot_air);
    // Buildings share one look, and one scale, with the scenery on the map.
    for key in [
        "rome",
        "town",
        "suburb",
        "hall",
        "warehouse",
        "bank",
        "barracks",
        "stable",
        "foundry",
        "tower",
        "castle",
        "farm",
        "forest",
        "quarry",
        "barricade",
        "trap",
        "fountain",
        "pond",
        "works",
        "port",
        "ruins",
    ] {
        let angle = if matches!(key, "barricade" | "trap") {
            1.1
        } else {
            0.5
        };
        let mut m = Model::new(angle);
        m.capture = true;
        m.frame = ([0., 0., 0.], 15.);
        super::props::building(&mut m, key);
        m.upload(&format!("m{key}"));
        out += &m.image(&format!("m{key}"));
    }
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
            out += &m.image(&format!("rig{kind}-{heading}"));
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
