//! Offline cartography. Illustrative ridged relief, coastal soundings and paper grain.
//! Run with cargo run --release --bin terrain after changing the projection.
use std::{fs::File, io::BufWriter};
use versalis::{areas::contains, chart::*, geo::*};

const W: usize = 4800;
const H: usize = 4080;
const S: f32 = 2.4;
/// How high the chains of the peninsula and the islands stand beside the Alps.
const APENNINES: f32 = 0.27;
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) >> 8) as f32 / 8388608. - 1.
}
fn noise(x: f32, y: f32) -> f32 {
    let (a, b) = (x.floor() as i32, y.floor() as i32);
    let (x, y) = (x - a as f32, y - b as f32);
    let (x, y) = (x * x * (3. - 2. * x), y * y * (3. - 2. * y));
    (1. - y) * ((1. - x) * hash(a, b) + x * hash(a + 1, b))
        + y * ((1. - x) * hash(a, b + 1) + x * hash(a + 1, b + 1))
}
fn fold(mut x: f32, mut y: f32, n: usize, ridged: bool) -> f32 {
    let (mut total, mut weight) = (0., 1.);
    for _ in 0..n {
        let h = noise(x, y);
        total += weight * if ridged { 0.4 - h.abs() } else { h };
        (x, y) = (x * 1.72 + y * 1.13 + 27., y * 1.72 - x * 1.13 - 91.);
        weight *= 0.56
    }
    total
}
fn fill(mask: &mut [u8], rings: &[Vec<Point>], value: u8) {
    let mut rows: Vec<Vec<f32>> = vec![vec![]; H];
    for r in rings {
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            let (x, y) = (a.0 * S + W as f32 / 2., a.1 * S + H as f32 / 2.);
            let (u, v) = (b.0 * S + W as f32 / 2., b.1 * S + H as f32 / 2.);
            for (j, row) in rows
                .iter_mut()
                .enumerate()
                .take(y.max(v).ceil() as usize)
                .skip(y.min(v).ceil() as usize)
            {
                row.push(x + (j as f32 - y) * (u - x) / (v - y))
            }
        }
    }
    for (j, row) in rows.iter_mut().enumerate() {
        row.sort_by(f32::total_cmp);
        for p in row.as_chunks::<2>().0 {
            mask[j * W + (p[0].ceil() as usize).min(W)..j * W + (p[1].ceil() as usize).min(W)]
                .fill(value)
        }
    }
}
fn main() {
    let world = World::new(include_str!("../../data/italy.topo.json"));
    let mut mask = vec![0u8; W * H];
    for ring in countries() {
        fill(&mut mask, &[ring], 1)
    }
    for (id, place) in world.places.iter().enumerate() {
        fill(
            &mut mask,
            &place
                .rings
                .iter()
                .map(|r| world.ring(r))
                .collect::<Vec<_>>(),
            u8::try_from(id + 2).unwrap(),
        )
    }
    let mut dist: Vec<u16> = mask
        .iter()
        .map(|&m| if m == 0 { 2000 } else { 0 })
        .collect();
    for i in W + 1..W * H - 1 {
        dist[i] = dist[i]
            .min((dist[i - 1].min(dist[i - W]) + 3).min(dist[i - W - 1].min(dist[i - W + 1]) + 4))
    }
    for i in (1..W * H - W - 1).rev() {
        dist[i] = dist[i]
            .min((dist[i + 1].min(dist[i + W]) + 3).min(dist[i + W - 1].min(dist[i + W + 1]) + 4))
    }
    // Stylized chain axes. Only used for shading, never to calculate borders. Each has a width
    // and how high it stands beside the Alps: the Apennines are hills next to them.
    let mut ridges = vec![0f32; W * H];
    let mut peaks = vec![0f32; W * H];
    for (width, stature, chain) in [
        (
            27.,
            APENNINES,
            vec![
                (7.2, 44.1),
                (8.5, 44.5),
                (9.4, 44.6),
                (10.1, 44.3),
                (11.3, 44.),
                (12.1, 43.7),
                (12.9, 42.9),
                (13.5, 42.4),
                (14., 41.9),
                (14.6, 41.35),
                (15.4, 40.65),
                (16., 40.),
                (16.5, 39.3),
                (16.3, 38.5),
                (15.9, 38.),
            ],
        ),
        (
            22.,
            APENNINES,
            vec![(12.6, 42.5), (13.1, 41.9), (13.95, 41.55)],
        ),
        (
            17.,
            APENNINES,
            vec![(11.1, 43.3), (11.5, 42.8), (11.9, 42.55)],
        ),
        (
            22.,
            APENNINES,
            vec![(12.9, 37.9), (14.9, 37.85), (15.15, 37.6)],
        ),
        (28., APENNINES, vec![(9.2, 41.), (9.3, 40.), (9.4, 39.2)]),
        (28., 0.4, vec![(9.1, 42.75), (9., 41.6)]),
        (
            50.,
            1.,
            vec![
                (4., 44.),
                (6.9, 44.5),
                (7.2, 45.75),
                (9.5, 46.6),
                (12., 46.5),
                (14., 46.45),
                (19., 47.5),
            ],
        ),
        (
            55.,
            0.5,
            vec![
                (14., 45.5),
                (15.5, 44.7),
                (17.3, 43.5),
                (19.8, 42.6),
                (21., 40.),
            ],
        ),
    ] {
        for pair in chain.windows(2) {
            let (x, y) = project(pair[0].0, pair[0].1);
            let (u, v) = project(pair[1].0, pair[1].1);
            let (a, b) = (u - x, v - y);
            for j in (((y.min(v) - width * 2.) * S) as i32 + H as i32 / 2)
                ..(((y.max(v) + width * 2.) * S) as i32 + H as i32 / 2)
            {
                for i in (((x.min(u) - width * 2.) * S) as i32 + W as i32 / 2)
                    ..(((x.max(u) + width * 2.) * S) as i32 + W as i32 / 2)
                {
                    let (p, q) = (
                        (i - W as i32 / 2) as f32 / S - x,
                        (j - H as i32 / 2) as f32 / S - y,
                    );
                    let t = ((p * a + q * b) / (a * a + b * b)).clamp(0., 1.);
                    let f = 1. - ((p - t * a).powi(2) + (q - t * b).powi(2)) / (width * width * 2.);
                    let k = j as usize * W + i as usize;
                    ridges[k] = ridges[k].max(f);
                    peaks[k] = peaks[k].max(stature * f.max(0.).powi(2));
                }
            }
        }
    }
    let mut alt = vec![0f32; W * H];
    let mut paper = vec![0f32; W * H];
    for i in 0..W * H {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let n = fold(x / 125., y / 125., 6, false);
        paper[i] = n;
        if mask[i] != 0 {
            let h = fold(
                x / 67. + n * 0.18,
                y / 61. + 0.32 * noise(x / 43., y / 51.),
                7,
                true,
            );
            let r = (ridges[i] + n * 0.36).clamp(0., 1.);
            alt[i] = (0.17 + r * 1.5) * (h + 0.58);
        }
    }
    let asked = |name: &str| std::env::args().any(|a| a == name);
    if asked("--landscape") || asked("--chart") {
        let land = Land::new(&world, &mask, &alt, &peaks);
        if asked("--chart") {
            chart(&world, &land)
        } else {
            landscape(&world, &land)
        }
        return;
    }
    let mut bytes = vec![0; W * H];
    for i in W + 1..W * H - W - 1 {
        let x = (i % W) as i32;
        let y = (i / W) as i32;
        let n = paper[i];
        let grain = hash(x, y) + 0.4 * hash(x / 2, y / 2);
        bytes[i] = if mask[i] == 0 {
            let d = dist[i] as f32 / 3.;
            let coast = 1. / (1. + d / 38.);
            let edge = if d < 2. {
                32.
            } else if (d - 6.).abs() < 1. || (d - 14.).abs() < 1. || (d - 27.).abs() < 1. {
                10.
            } else if (d - 8.).abs() < 1.5 || (d - 16.).abs() < 1.5 || (d - 29.).abs() < 1.5 {
                -8.
            } else {
                0.
            };
            let wave = noise(x as f32 / 13., y as f32 / 2.5 + n * 3.);
            (21. + coast * 53. + n * 9. + grain * 5. + edge + wave * 2.7).clamp(0., 94.) as u8
        } else {
            let shade = (alt[i + W + 1] - alt[i - W - 1]) * 130. + (alt[i + 1] - alt[i - 1]) * 64.;
            let tone = 94. + n * 13. + grain * 11. + shade - alt[i] * 12. + ridges[i] * 10.;
            if mask[i] == 1 {
                95 + (tone * 0.38).clamp(0., 47.) as u8
            } else {
                143 + tone.clamp(0., 112.) as u8
            }
        };
    }
    let mut pal = vec![];
    for i in 0..256 {
        let rgb = if i < 95 {
            let v = i as f32;
            [6. + v * 0.26, 22. + v * 0.95, 46. + v * 1.05]
        } else if i < 143 {
            let v = (i - 95) as f32;
            [20. + v * 1.18, 38. + v * 1.48, 53. + v * 1.52]
        } else {
            let v = (i - 143) as f32;
            [23. + v * 1.58, 45. + v * 1.62, 66. + v * 1.52]
        };
        pal.extend(rgb.map(|v| v as u8))
    }
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create("web/relief.png").unwrap()),
        W as u32,
        H as u32,
    );
    enc.set_color(png::ColorType::Indexed);
    enc.set_palette(pal);
    enc.write_header()
        .unwrap()
        .write_image_data(&bytes)
        .unwrap();
}

/// The low-poly map and the 2D map have one texel per map unit.
const X: usize = 2000;
const Y: usize = 1700;
/// What both maps are drawn from. The first three have the size of the relief, `margin` one
/// value per map unit: how far roads, rivers, towns and the coast are.
struct Land<'a> {
    mask: &'a [u8],
    alt: &'a [f32],
    peaks: &'a [f32],
    inland: Vec<u16>,
    offshore: Vec<u16>,
    abroad: Vec<u16>,
    margin: Vec<u8>,
}
/// The place of a texel in the relief.
fn index(i: usize) -> usize {
    ((i / X) as f32 * S).round() as usize * W + ((i % X) as f32 * S).round() as usize
}
impl<'a> Land<'a> {
    fn new(world: &World, mask: &'a [u8], alt: &'a [f32], peaks: &'a [f32]) -> Self {
        let sea: Vec<bool> = mask.iter().map(|&m| m == 0).collect();
        let (inland, offshore) = (away(&sea, true), away(&sea, false));
        let abroad = away(&mask.iter().map(|&m| m > 1).collect::<Vec<_>>(), true);
        let margin = margins(world, &inland);
        Land {
            mask,
            alt,
            peaks,
            inland,
            offshore,
            abroad,
            margin,
        }
    }
    /// Broad plains, rolling hills, then peaks where the chains run.
    fn height(&self, i: usize) -> f32 {
        let k = index(i);
        let hill = self.alt[k].max(0.) * 26. + 5.;
        let peak = self.peaks[k] * (90. + self.alt[k].max(0.) * 95.);
        // Ranges abroad break up and sink with the distance from Italy.
        let peak = if self.mask[k] == 1 {
            let far = self.abroad[k] as f32 / 3. / S;
            let (x, y) = ((i % X) as f32, (i / X) as f32);
            peak * (0.55 + 1.3 * noise(x / 34., y / 34.)).clamp(0.1, 1.) / (1. + far / 70.)
        } else {
            peak
        };
        hill + peak
    }
    /// Signed map units to the coast, positive on land. Averaged over one map unit, so that its
    /// contour is smooth and precise.
    fn shore(&self, i: usize) -> f32 {
        let k = index(i);
        let (mut shore, mut n) = (0., 0.);
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                let j = k as i32 + dy * W as i32 + dx;
                if (0..self.mask.len() as i32).contains(&j) {
                    let j = j as usize;
                    shore += self.inland[j] as f32 - self.offshore[j] as f32;
                    n += 1.
                }
            }
        }
        shore / n / 3. / S
    }
}
/// The distance of every map unit from the next road, river, town or coast, up to 40.
fn margins(world: &World, inland: &[u16]) -> Vec<u8> {
    let mut flat = vec![40u8; X * Y];
    let mut disc = |(x, y): Point, r: f32| {
        let (x, y) = (x + 1000., y + 850.);
        for j in (y - r).floor().max(0.) as usize..=((y + r).ceil() as usize).min(Y - 1) {
            for i in (x - r).floor().max(0.) as usize..=((x + r).ceil() as usize).min(X - 1) {
                if distance((i as f32, j as f32), (x, y)) <= r.max(0.75) {
                    flat[j * X + i] = 0
                }
            }
        }
    };
    let mut line = |a: Point, b: Point, r: f32| {
        let steps = (distance(a, b) * 2.).ceil().max(1.) as usize;
        for j in 0..=steps {
            let t = j as f32 / steps as f32;
            disc((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), r)
        }
    };
    for (a, site) in world.areas.iter().enumerate() {
        for road in site.roads.iter().filter(|r| r.to > a && !r.ferry) {
            line(site.center, world.areas[road.to].center, 0.)
        }
        line(site.center, site.center, 2.)
    }
    for river in rivers() {
        for (pair, width) in river.points.windows(2).zip(&river.width) {
            line(pair[0], pair[1], width * 0.8)
        }
    }
    for (i, p) in world.places.iter().enumerate() {
        line(p.seat, p.seat, world.town_radius(i))
    }
    for (i, d) in flat.iter_mut().enumerate() {
        *d = (*d as f32).min(inland[index(i)] as f32 / 3. / S) as u8
    }
    for i in X..X * Y {
        flat[i] = flat[i].min(1 + flat[i - 1].min(flat[i - X]))
    }
    for i in (0..X * (Y - 1)).rev() {
        flat[i] = flat[i].min(1 + flat[i + 1].min(flat[i + X]))
    }
    flat
}

/// One texel per map unit. RGB stores elevation, province index (0 sea, 1 foreign) and the
/// signed distance to the coast. Never read by the simulation.
fn landscape(world: &World, land: &Land) {
    // A hill south of a town may not stand between it and a camera facing north.
    let mut sight = vec![f32::MAX; X * Y];
    for (i, p) in world.places.iter().enumerate() {
        let r = world.town_radius(i);
        let (x, y) = (p.seat.0 + 1000., p.seat.1 + 850.);
        for j in 0..30 {
            for k in -(r as i32 + 3)..=(r as i32 + 3) {
                let (px, py) = ((x + k as f32) as usize, y as usize + j);
                let edge = ((k as f32).abs() - r).max(0.) * 1.5;
                let limit = &mut sight[py.min(Y - 1) * X + px];
                *limit = limit.min((j as f32 - r * 0.6).max(0.) * 0.62 + edge)
            }
        }
    }
    let mut rgb = Vec::with_capacity(X * Y * 3);
    // Keep the baselines of roads, rivers, towns and the coast level. The same projected
    // paths then work for hit tests and overlays at any bearing. Hills may cross a border.
    for (i, &margin) in land.margin.iter().enumerate() {
        let d = ((margin as f32 - 2.) / 6.).clamp(0., 1.);
        let height = (land.height(i) * d * (0.4 + 0.6 * d)).min(sight[i] * 255. / 16.);
        rgb.extend([
            height.round().min(255.) as u8,
            land.mask[index(i)],
            encode_shore(land.shore(i)),
        ]);
    }
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create("web/landscape.png").unwrap()),
        X as u32,
        Y as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_compression(png::Compression::High);
    enc.write_header().unwrap().write_image_data(&rgb).unwrap()
}
/// Chamfer distance in thirds of a pixel from every pixel to the nearest one in `from`.
fn away(cells: &[bool], from: bool) -> Vec<u16> {
    let mut dist: Vec<u16> = cells
        .iter()
        .map(|&c| if c == from { 0 } else { 3000 })
        .collect();
    for i in W + 1..W * H - 1 {
        dist[i] = dist[i]
            .min((dist[i - 1].min(dist[i - W]) + 3).min(dist[i - W - 1].min(dist[i - W + 1]) + 4))
    }
    for i in (1..W * H - W - 1).rev() {
        dist[i] = dist[i]
            .min((dist[i + 1].min(dist[i + W]) + 3).min(dist[i + W - 1].min(dist[i + W + 1]) + 4))
    }
    dist
}
/// Map units to one byte: linear and fine within 4 units of the shore, then compressed.
/// `shore` in web/terrain.js reverses this.
fn encode_shore(d: f32) -> u8 {
    let m = if d.abs() < 4. {
        d.abs() * 16.
    } else {
        64. + 63. * (1. - (-(d.abs() - 4.) / 40.).exp())
    };
    (128. + m.copysign(d)).round() as u8
}

/// The ground of the 2D map as `data/chart.json`: outlines of the shallows and the high land,
/// and where the signs for mountains, woods, fields and waves stand. `src/client/ground.rs`
/// draws them. A sign is its kind, place, width and look, in tenths of a map unit.
fn chart(world: &World, land: &Land) {
    // The view from afar reaches over the sides of the relief, where only the outlines are known.
    let abroad = countries();
    let beyond = |x: f32, y: f32| x.abs() > 940. || y.abs() > 800.;
    let texel = |x: f32, y: f32| {
        let (i, j) = ((x + 1000.).max(0.) as usize, (y + 850.).max(0.) as usize);
        j.min(Y - 1) * X + i.min(X - 1)
    };
    let id = |x: f32, y: f32| {
        if beyond(x, y) {
            u8::from(abroad.iter().any(|r| contains(r, (x, y))))
        } else {
            land.mask[index(texel(x, y))]
        }
    };
    let mass = Grid::new(|x, y| {
        let (mut sum, mut n) = (0., 0.);
        for v in -2..=2 {
            for u in -2..=2 {
                let (x, y) = (x + u as f32 * 3., y + v as f32 * 3.);
                n += 1.;
                if !beyond(x, y) && id(x, y) > 0 {
                    sum += land.height(texel(x, y)).min(255.)
                }
            }
        }
        sum / n * ((land.shore(texel(x, y)) - 1.) / 5.).clamp(0., 1.)
    });
    let chain = Grid::new(|x, y| {
        let k = index(texel(x, y));
        // The noise that breaks up the ranges abroad does so here too.
        land.peaks[k] * if land.mask[k] == 1 { 0.75 } else { 1. }
    });
    let depth = Grid::new(|x, y| {
        if beyond(x, y) {
            let sides = abroad.iter().flat_map(|r| r.windows(2));
            let off = sides.map(|s| aside((x, y), s[0], s[1])).fold(99., f32::min);
            if id(x, y) > 0 { off } else { -off }
        } else {
            land.shore(texel(x, y))
        }
    });
    let ring = |points: Vec<Point>| {
        simplify(&points, 0.45)
            .iter()
            .flat_map(|p| [(p.0 * 10.).round() as i32, (p.1 * 10.).round() as i32])
            .collect::<Vec<_>>()
    };
    let bands = |grid: &Grid, levels: &[f32], least: usize| {
        levels
            .iter()
            .map(|&level| {
                let rings = grid.contour(level).into_iter().filter(|r| r.len() >= least);
                rings.map(&ring).filter(|r| r.len() > 6).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let towns: Vec<_> = world.places.iter().map(|p| p.seat).collect();
    let clear = |x: f32, y: f32, room: f32| towns.iter().all(|&t| distance(t, (x, y)) > room);
    let coast = |x: f32, y: f32| depth.at(x, y);
    let margin = |x: f32, y: f32| land.margin[texel(x, y)] as f32;
    // How much a place wants to be wooded or tilled.
    let taste = |x: f32, y: f32, size: f32| 0.5 + 0.5 * noise(x / size + 7.3, y / size - 2.1);
    // Signs of one size, the highest first, so that peaks find room before hills and woods.
    let plant = |scale: f32, roads: bool| {
        let mut signs = Signs::default();
        for (lon, lat, size) in [(14.43, 40.82, 8.), (15., 37.75, 12.)] {
            let (x, y) = project(lon, lat);
            signs.add(VOLCANO, (x, y + size * 0.3), size * scale, 0.8, None)
        }
        let mut spots = vec![];
        let step = 2.6 * scale;
        for j in 0..(SIDES.1 * 2. / step) as i32 {
            for i in 0..(SIDES.0 * 2. / step) as i32 {
                let x = (i as f32 + 0.5 + 0.45 * hash(i, j)) * step - SIDES.0;
                let y = (j as f32 + 0.5 + 0.45 * hash(j + 811, i)) * step - SIDES.1;
                let here = id(x, y);
                // Beyond the neighbours nobody looks closely.
                if here == 0 || here == 1 && roads && outside(x, y) > 0. {
                    continue;
                }
                spots.push((chain.at(x, y), mass.at(x, y), x, y, here))
            }
        }
        spots.sort_by(|a, b| (b.0, b.1).partial_cmp(&(a.0, a.1)).unwrap());
        for &(high, m, x, y, _) in &spots {
            let (kind, size) = if high > 0.36 {
                (PEAK, 7.8 + high * 7.)
            } else if high > 0.09 {
                (MOUNT, 6.4 + high * 8.)
            } else if m > 30. {
                (HILL, 5.6)
            } else {
                continue;
            };
            let size = size * scale * (0.95 + 0.2 * hash(x as i32, y as i32 + 5));
            if coast(x, y) < size * 0.55
                || roads && (margin(x, y) < 2.5 || !clear(x, y - size * 0.2, 9. + size * 0.4))
                || kind == HILL && taste(x, y, 30.) < 0.58
            {
                continue;
            }
            signs.add(
                kind,
                (x, y),
                size,
                if kind == PEAK { 0.62 } else { 0.42 },
                None,
            )
        }
        for &(_, m, x, y, here) in &spots {
            let (y, north) = (y + scale, y < -330.);
            let size = 4.6 * scale * (0.9 + 0.14 * hash(y as i32, x as i32));
            let wild = 0.62 * taste(x, y, 36.) + 0.38 * taste(x + 90., y, 12.);
            let wood = wild + if m > 16. { 0.1 } else { -0.05 };
            if wood < if here == 1 { 0.73 } else { 0.6 }
                || coast(x, y) < size * 0.6
                || roads && (margin(x, y) < 2.8 || !clear(x, y, 9. + size * 0.4))
            {
                continue;
            }
            let kind = if m > 60. || north && wild > 0.6 {
                PINES
            } else if y > 40. && taste(x, y + 40., 50.) > 0.5 {
                GROVE
            } else {
                WOOD
            };
            signs.add(kind, (x, y), size, 0.62, None)
        }
        signs
    };
    let mut far = plant(3.4, false);
    let mut near = plant(1.35, true);
    // Tilled plains, vineyards and farms, for whoever looks closely.
    let mut close = Signs {
        taken: near.taken.clone(),
        ..Default::default()
    };
    let plain = |x: f32, y: f32| {
        id(x, y) > 1 && mass.at(x, y) < 40. && margin(x, y) >= 2.6 && clear(x, y, 9.)
    };
    // Fields lie in rows, slanted one way in one part of the country and the other in the next.
    let (wide, deep) = (3.35, 2.6);
    for j in -200..260 {
        for i in -200..200 {
            let y = j as f32 * deep;
            let turn = if taste(0., y, 60.) > 0.5 { 1. } else { -1. };
            let x = i as f32 * wide + turn * (j % 40) as f32 * 1.06;
            let look = hash(i + 61, j) * 0.5 + 0.5;
            if plain(x, y) && coast(x, y) > 3.5 && taste(x, y, 34.) > 0.5 && look > 0.16 {
                let kind = if taste(x + 400., y, 17.) > 0.7 {
                    VINES
                } else {
                    FIELD
                };
                // An even look slants to the right.
                let look = (look * 49.) as i32 * 2 + i32::from(turn < 0.);
                close.add(kind, (x, y), 4.4, 0.5, Some(look))
            }
        }
    }
    for j in -190..250 {
        for i in -170..170 {
            let look = hash(i, j + 61);
            let x = (i as f32 + 0.4 * hash(i, j)) * 2.7;
            let y = (j as f32 + 0.4 * hash(j, i)) * 2.7;
            let (kind, size) = if look > 0.6 {
                (FARM, 2.9)
            } else {
                (TREES, 2.4)
            };
            if look > -0.3 && plain(x, y) && coast(x, y) > 3. {
                close.add(kind, (x, y), size, 0.62, None)
            }
        }
    }
    for (signs, step, size) in [(&mut far, 74., 17.), (&mut near, 27., 6.5)] {
        for j in 0..(SIDES.1 * 2. / step) as i32 {
            for i in 0..(SIDES.0 * 2. / step) as i32 {
                let x = (i as f32 + 0.5 + 0.4 * hash(i + 17, j)) * step - SIDES.0;
                let y = (j as f32 + 0.5 + 0.4 * hash(j, i + 90)) * step - SIDES.1;
                if coast(x, y) < -size * 0.9 && (step > 50. || outside(x, y) <= 0.) {
                    signs.add(WAVES, (x, y), size, 0.4, None)
                }
            }
        }
    }
    let json = serde_json::json!({
        "shallows": bands(&depth, &[-44., -25., -12., -4.5], 4),
        "heights": bands(&mass, &[27., 52., 105., 165.], 12),
        "far": far.sorted(),
        "near": near.sorted(),
        "close": close.sorted(),
    });
    std::fs::write("data/chart.json", json.to_string() + "\n").unwrap();
    println!(
        "{} signs from afar, {} nearby and {} close up",
        far.list.len(),
        near.list.len(),
        close.list.len()
    )
}
/// The outlines of the countries around Italy.
fn countries() -> Vec<Vec<Point>> {
    let land: Vec<Vec<[f32; 2]>> =
        serde_json::from_str(include_str!("../../data/land.json")).unwrap();
    let place = |[a, b]: &[f32; 2]| project(a / 1000., b / 1000.);
    land.iter().map(|r| r.iter().map(place).collect()).collect()
}
/// The distance of a point from a line between two others.
fn aside(p: Point, a: Point, b: Point) -> f32 {
    let (u, v) = (b.0 - a.0, b.1 - a.1);
    let t = ((p.0 - a.0) * u + (p.1 - a.1) * v) / (u * u + v * v).max(1e-6);
    let t = t.clamp(0., 1.);
    distance(p, (a.0 + u * t, a.1 + v * t))
}
/// Half the width and the height of the 2D map. A wide window shows more than the relief has.
const SIDES: Point = (1440., 900.);
/// How far a place lies outside the part of the map that the player looks at closely.
fn outside(x: f32, y: f32) -> f32 {
    (x.abs() - 500.).max(-600. - y).max(y - 700.)
}
/// Signs that keep out of each other's way. A sign stands on its place and is `tall` times as
/// high as it is wide.
#[derive(Default)]
struct Signs {
    list: Vec<Sign>,
    taken: Vec<[f32; 4]>,
}
impl Signs {
    fn add(&mut self, kind: i32, (x, y): Point, size: f32, tall: f32, look: Option<i32>) {
        // Fields may touch, everything else keeps its distance.
        let half = size * if look.is_some() { 0.36 } else { 0.46 };
        let mine = [x - half, y - size * tall, x + half, y];
        let apart =
            |t: &[f32; 4]| t[0] >= mine[2] || t[2] <= mine[0] || t[1] >= mine[3] || t[3] <= mine[1];
        if self.taken.iter().all(apart) {
            self.taken.push(mine);
            let tenth = |v: f32| (v * 10.).round() as i32;
            let any = (hash(tenth(x), tenth(y)) * 50. + 50.) as i32 % 100;
            let look = look.unwrap_or(any);
            self.list
                .push([kind, tenth(x), tenth(y), tenth(size), look])
        }
    }
    /// From north to south, so that what stands in front is drawn last.
    fn sorted(&self) -> Vec<Sign> {
        let mut list = self.list.clone();
        list.sort_by_key(|s| s[2]);
        list
    }
}
/// A value every four map units, for contours.
struct Grid(Vec<f32>);
impl Grid {
    const STEP: f32 = 4.;
    const N: usize = (SIDES.0 * 2. / Self::STEP) as usize + 1;
    const M: usize = (SIDES.1 * 2. / Self::STEP) as usize + 1;
    fn new(value: impl Fn(f32, f32) -> f32) -> Self {
        let place = |k: usize| Self::place(k % Self::N, k / Self::N);
        Grid(
            (0..Self::N * Self::M)
                .map(|k| value(place(k).0, place(k).1))
                .collect(),
        )
    }
    fn place(i: usize, j: usize) -> Point {
        (
            i as f32 * Self::STEP - SIDES.0,
            j as f32 * Self::STEP - SIDES.1,
        )
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let i = ((x + SIDES.0) / Self::STEP).round() as usize;
        let j = ((y + SIDES.1) / Self::STEP).round() as usize;
        self.0[j.min(Self::M - 1) * Self::N + i.min(Self::N - 1)]
    }
    /// The closed lines around everything above a level, by marching squares. The outermost row
    /// counts as below, so every line closes.
    fn contour(&self, level: f32) -> Vec<Vec<Point>> {
        let value = |i: usize, j: usize| {
            if i == 0 || j == 0 || i == Self::N - 1 || j == Self::M - 1 {
                level - 1.
            } else {
                self.0[j * Self::N + i] + 1e-4
            }
        };
        // An edge is its first corner and whether it runs down. Lines keep the land to one side,
        // so each edge leads to one other.
        type Edge = (usize, usize, bool);
        let mut next = std::collections::BTreeMap::<Edge, Edge>::new();
        for j in 0..Self::M - 1 {
            for i in 0..Self::N - 1 {
                let (top, left) = ((i, j, false), (i, j, true));
                let (bottom, right) = ((i, j + 1, false), (i + 1, j, true));
                let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let case = corners
                    .iter()
                    .enumerate()
                    .map(|(b, &(i, j))| usize::from(value(i, j) > level) << b)
                    .sum::<usize>();
                let pairs: &[(Edge, Edge)] = match case {
                    1 => &[(left, top)],
                    2 => &[(top, right)],
                    3 => &[(left, right)],
                    4 => &[(right, bottom)],
                    5 => &[(left, top), (right, bottom)],
                    6 => &[(top, bottom)],
                    7 => &[(left, bottom)],
                    8 => &[(bottom, left)],
                    9 => &[(bottom, top)],
                    10 => &[(top, right), (bottom, left)],
                    11 => &[(bottom, right)],
                    12 => &[(right, left)],
                    13 => &[(right, top)],
                    14 => &[(top, left)],
                    _ => &[],
                };
                next.extend(pairs.iter().copied())
            }
        }
        let point = |(i, j, down): Edge| {
            let (u, v) = if down { (i, j + 1) } else { (i + 1, j) };
            let (a, b) = (value(i, j), value(u, v));
            let t = ((level - a) / (b - a)).clamp(0.02, 0.98);
            let (p, q) = (Self::place(i, j), Self::place(u, v));
            (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
        };
        let mut rings = vec![];
        while let Some((&start, _)) = next.first_key_value() {
            let (mut ring, mut edge) = (vec![], start);
            while let Some(to) = next.remove(&edge) {
                ring.push(point(edge));
                edge = to
            }
            rings.push(ring)
        }
        rings
    }
}
/// Leave out the points of a closed line that lie within `slack` of the line without them.
fn simplify(ring: &[Point], slack: f32) -> Vec<Point> {
    fn walk(line: &[Point], slack: f32, out: &mut Vec<Point>) {
        let (a, b) = (line[0], line[line.len() - 1]);
        let length = distance(a, b).max(1e-3);
        let off = |p: Point| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)).abs() / length;
        let far = (1..line.len() - 1).max_by(|&i, &j| off(line[i]).total_cmp(&off(line[j])));
        match far {
            Some(k) if off(line[k]) > slack => {
                walk(&line[..=k], slack, out);
                walk(&line[k..], slack, out)
            }
            _ => out.push(a),
        }
    }
    let mut out = vec![];
    let half = ring.len() / 2;
    if half > 0 {
        walk(&ring[..=half], slack, &mut out);
        let mut back = ring[half..].to_vec();
        back.push(ring[0]);
        walk(&back, slack, &mut out)
    }
    out
}
