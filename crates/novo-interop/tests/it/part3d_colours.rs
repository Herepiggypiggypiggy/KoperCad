//! Colours of a STEP file reach the mesh: whole solids and single faces.

use std::sync::atomic::AtomicBool;

use novo_interop::part3d::cache::{MeshCache, cache_key, cached_part_geometry};
use novo_interop::part3d::{PartGeometry, Quality, geometry_from_step};

/// The orange block; a Windows checkout may turn the line ends into CR LF.
fn orange_plate() -> String {
    include_str!("../data/step-pack/block-orange-plate.stp").replace("\r\n", "\n")
}

fn build(step: &str) -> PartGeometry {
    geometry_from_step(
        step.as_bytes(),
        None,
        Quality::Normal,
        &AtomicBool::new(false),
        None,
    )
    .unwrap()
}

/// The orange block with one face (the one at z = 30) styled green.
fn green_top() -> String {
    orange_plate().replace(
        "ENDSEC;\nEND-ISO-10303-21;",
        "#9020=STYLED_ITEM('',(#9021),#187);\n#9021=PRESENTATION_STYLE_ASSIGNMENT((#9022));\n\
         #9022=SURFACE_STYLE_USAGE(.BOTH.,#9023);\n#9023=SURFACE_SIDE_STYLE('',(#9024));\n\
         #9024=SURFACE_STYLE_FILL_AREA(#9025);\n#9025=FILL_AREA_STYLE('',(#9026));\n\
         #9026=FILL_AREA_STYLE_COLOUR('',#9027);\n#9027=COLOUR_RGB('',0,0.6,0);\n\
         ENDSEC;\nEND-ISO-10303-21;",
    )
}

fn colours(g: &PartGeometry) -> Vec<[u8; 4]> {
    let mut c = g.detail().colors.clone();
    c.sort();
    c.dedup();
    c
}

#[test]
fn a_solid_colour_reaches_every_vertex() {
    let g = build(&orange_plate());
    let m = g.detail();
    assert!(m.is_coloured());
    assert_eq!(m.colors.len(), m.positions.len());
    assert_eq!(colours(&g), vec![[255, 128, 0, 255]]);
    // The cheapest level has the colour too.
    let last = g.lods.last().unwrap();
    assert_eq!(last.colors.len(), last.positions.len());
    assert_eq!(last.colors[0], [255, 128, 0, 255]);
}

#[test]
fn a_face_colour_beats_the_solid_colour_on_that_face_only() {
    let g = build(&green_top());
    assert_eq!(colours(&g), vec![[0, 153, 0, 255], [255, 128, 0, 255]]);
    let m = g.detail();
    // The green vertices are the 4 corners of one face.
    let green: Vec<_> = (0..m.positions.len())
        .filter(|&i| m.colors[i] == [0, 153, 0, 255])
        .collect();
    assert_eq!(green.len(), 4);
    let flat = (0..3).any(|k| {
        let v0 = m.positions[green[0]][k];
        green.iter().all(|&i| (m.positions[i][k] - v0).abs() < 1e-3)
    });
    assert!(flat, "the green vertices are one face");
    // The other five faces are orange.
    assert_eq!(m.colors.len() - green.len(), 20);
    // The mesh is the same shape as without colours.
    let plain = build(&orange_plate().replace("STYLED_ITEM", "NOTSTYLED_ITEM"));
    assert_eq!(plain.detail().triangle_count(), m.triangle_count());
    assert!(!plain.detail().is_coloured());
}

#[test]
fn colours_survive_a_budget_that_forces_simplification() {
    use novo_interop::part3d::mesh::{MeshBudget, levels_painted};
    // A 40 x 40 grid of triangles, left half red, right half blue.
    let n = 40usize;
    let mut pos = Vec::new();
    for y in 0..=n {
        for x in 0..=n {
            pos.push([x as f64, y as f64, ((x * y) % 3) as f64 * 0.01]);
        }
    }
    let mut tris = Vec::new();
    let mut rgb = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let a = (y * (n + 1) + x) as u32;
            let (b, c, d) = (a + 1, a + n as u32 + 1, a + n as u32 + 2);
            for t in [[a, b, d], [a, d, c]] {
                tris.push(t);
                rgb.push(if x < n / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                });
            }
        }
    }
    let lods = levels_painted(pos, tris, &rgb, MeshBudget { max_triangles: 200 });
    let m = &lods[0];
    assert!(m.triangle_count() <= 260, "{}", m.triangle_count());
    let red = m.colors.iter().filter(|c| c[0] == 255).count();
    let blue = m.colors.iter().filter(|c| c[2] == 255).count();
    assert!(red > 0 && blue > 0);
    // A red vertex never sits in the blue half.
    for (p, c) in m.positions.iter().zip(&m.colors) {
        if c[0] == 255 {
            assert!(p[0] <= 20.5, "{p:?}");
        } else {
            assert!(p[0] >= 19.5, "{p:?}");
        }
    }
    // Each level has colours for every vertex.
    assert!(lods.iter().all(|l| l.colors.len() == l.positions.len()));
}

#[test]
fn the_cache_keeps_colours() {
    let dir = std::env::temp_dir().join(format!("kopercad-colour-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = MeshCache::at(&dir);
    let step = green_top();
    let cancel = AtomicBool::new(false);
    let first = cached_part_geometry(
        &cache,
        "colour-test",
        None,
        Quality::Normal,
        || Ok(step.clone().into_bytes()),
        &cancel,
        None,
    );
    assert!(first.detail().is_coloured());
    // A second call must not read the file: it comes from disk.
    let second = cached_part_geometry(
        &cache,
        "colour-test",
        None,
        Quality::Normal,
        || Err(std::io::Error::other("read again")),
        &cancel,
        None,
    );
    assert_eq!(second.detail().colors, first.detail().colors);
    assert_eq!(second.lods.len(), first.lods.len());
    let _ = cache_key("x", None, Quality::Normal);
    let _ = std::fs::remove_dir_all(&dir);
}
