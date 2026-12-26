//! The land of both maps, as `src/bin/terrain.rs` baked it.
use versalis::{chart::*, geo::*};

fn world() -> World {
    World::new(include_str!("../data/italy.topo.json"))
}
/// The elevation and the province of every map unit, from the file of the 3D map.
fn landscape() -> (Vec<u8>, usize) {
    let file = std::io::Cursor::new(&include_bytes!("../web/landscape.png")[..]);
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
    let width = reader.next_frame(&mut rgb).unwrap().width as usize;
    (rgb, width)
}

#[test]
fn the_apennines_stay_low_beside_the_alps() {
    let (rgb, width) = landscape();
    let (mut alps, mut south) = (0, 0);
    for (i, texel) in rgb.as_chunks::<3>().0.iter().enumerate() {
        let y = (i / width) as f32 - 850.;
        let &[height, province, _] = texel;
        if province < 2 {
            continue;
        }
        // The Po keeps the two ranges apart, at 45 degrees north.
        if y < project(12., 45.4).1 {
            alps = alps.max(height)
        } else if y > project(12., 44.2).1 {
            south = south.max(height)
        }
    }
    assert_eq!(alps, 255);
    assert!((100..=155).contains(&south), "{south}");
}

#[test]
fn signs_stand_where_they_belong() {
    let (rgb, width) = landscape();
    let province = |x: f32, y: f32| {
        let (i, j) = ((x + 1000.) as usize, (y + 850.) as usize);
        rgb[3 * (j * width + i) + 1]
    };
    let (w, chart) = (world(), chart());
    let mut kinds = [0; 12];
    for list in [&chart.near, &chart.close] {
        for &[kind, x, y, size, look] in list {
            let (x, y) = (x as f32 / 10., y as f32 / 10.);
            kinds[kind as usize] += 1;
            assert!(size > 0 && (0..100).contains(&look));
            let land = province(x, y);
            assert_eq!(land == 0, kind == WAVES, "{kind} at {x} {y}");
            // Snow lies on the Alps only.
            assert!(kind != PEAK || land == 1 || y < project(12., 44.).1);
            if ![WAVES, VOLCANO].contains(&kind) {
                let near = w.places.iter().map(|p| distance(p.seat, (x, y)));
                assert!(near.fold(f32::MAX, f32::min) > 8., "{kind} covers a town");
            }
        }
    }
    assert!(kinds.iter().all(|&n| n > 0), "{kinds:?}");
    assert_eq!(kinds[VOLCANO as usize], 2);
    assert_eq!((chart.shallows.len(), chart.heights.len()), (4, 4));
}
