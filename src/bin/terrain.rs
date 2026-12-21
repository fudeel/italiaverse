//! Offline cartography. Illustrative ridged relief, coastal soundings and paper grain.
//! Run with cargo run --release --bin terrain after changing the projection or the borders,
//! and again with -- --landscape for the WebGL elevation map.
use std::{fs::File, io::BufWriter};
use versalis::geo::*;

const W: usize = 4800;
const H: usize = 4080;
const S: f32 = 2.4;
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
    let land: Vec<Vec<[f32; 2]>> =
        serde_json::from_str(include_str!("../../data/land.json")).unwrap();
    for ring in land {
        fill(
            &mut mask,
            &[ring
                .iter()
                .map(|[a, b]| project(*a / 1000., *b / 1000.))
                .collect()],
            1,
        )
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
    // Stylized chain axes. Only used for shading, never to calculate borders.
    let mut ridges = vec![0f32; W * H];
    for (width, chain) in [
        (
            27.,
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
        (22., vec![(12.6, 42.5), (13.1, 41.9), (13.95, 41.55)]),
        (17., vec![(11.1, 43.3), (11.5, 42.8), (11.9, 42.55)]),
        (22., vec![(12.9, 37.9), (14.9, 37.85), (15.15, 37.6)]),
        (28., vec![(9.2, 41.), (9.3, 40.), (9.4, 39.2)]),
        (28., vec![(9.1, 42.75), (9., 41.6)]),
        (
            50.,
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
                    let r = &mut ridges[j as usize * W + i as usize];
                    *r = r.max(f);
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
    if std::env::args().any(|a| a == "--landscape") {
        landscape(&world, &mask, &alt, &paper, &dist);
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

/// One texel per map unit. RGB stores elevation, province index (0 sea, 1
/// foreign), and grain or coastal distance. Never read by the simulation.
fn landscape(world: &World, mask: &[u8], alt: &[f32], paper: &[f32], sea: &[u16]) {
    const X: usize = 2000;
    const Y: usize = 1700;
    let index = |i: usize| {
        ((i / X) as f32 * S).round() as usize * W + ((i % X) as f32 * S).round() as usize
    };
    // Keep the baselines of roads, ports and shared borders level. The same
    // projected paths then work for hit tests and overlays at any bearing.
    let mut clearance = vec![32u8; X * Y];
    for (i, d) in clearance.iter_mut().enumerate().skip(X).take(X * (Y - 2)) {
        let k = index(i);
        if mask[k] == 0
            || [i - 1, i + 1, i - X, i + X]
                .iter()
                .any(|&j| mask[index(j)] != mask[k])
        {
            *d = 0;
        }
    }
    // Only trunk roads are raised as meshes. Roads between comuni are drawn flat when close.
    for (a, b) in world.trunks() {
        if world.ferry(a, b) {
            continue;
        }
        let (x, y) = world.areas[a].center;
        let (u, v) = world.areas[b].center;
        let steps = (distance((x, y), (u, v)) * 2.).ceil() as usize;
        for j in 0..=steps {
            let t = j as f32 / steps.max(1) as f32;
            let px = (1000. + x + (u - x) * t).round() as usize;
            let py = (850. + y + (v - y) * t).round() as usize;
            clearance[py * X + px] = 0
        }
    }
    for i in X..X * Y {
        clearance[i] = clearance[i].min(1 + clearance[i - 1].min(clearance[i - X]))
    }
    for i in (0..X * (Y - 1)).rev() {
        clearance[i] = clearance[i].min(1 + clearance[i + 1].min(clearance[i + X]))
    }
    let mut rgb = Vec::with_capacity(X * Y * 3);
    for (i, &margin) in clearance.iter().enumerate() {
        let k = index(i);
        let d = ((margin as f32 - 1.) / 8.).clamp(0., 1.);
        let height = (alt[k].max(0.) * 76. + 2.) * d * d * (3. - 2. * d);
        let detail = if mask[k] == 0 {
            sea[k] as f32 * 0.6
        } else {
            128. + paper[k] * 66.
        };
        rgb.extend([height.round() as u8, mask[k], detail as u8]);
    }
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create("web/landscape.png").unwrap()),
        X as u32,
        Y as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().unwrap().write_image_data(&rgb).unwrap()
}
