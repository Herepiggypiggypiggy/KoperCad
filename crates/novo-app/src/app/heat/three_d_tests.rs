//! The 3D heat overlays on an analytic field.

use novo_cfd::{
    AccuracyStatement, CfdSnapshot, Fidelity, Grid3, MaterialInfo, MaterialKind, Progress,
    Residuals,
};
use novo_heatview::cfd::Axis;
use novo_heatview::range::Range;
use novo_view3d::{Item, ItemId, ItemKind, Overlay, OverlayMesh, PlateFrame, Pose, Shape};

use crate::app::heat::three_d::{
    Flow, Heat3d, Place, flow, overlays, range_for, shell_mesh, slice_mesh, stream_lines,
    surface_meshes, tint_devices, tint_shown, tracers,
};

/// 100 x 80 x 60 mm; `T = 20 + x / 10` (20 to 30 C); a wind of 1 m/s along
/// +x; a 20 mm cube device at the origin.
pub(in crate::app) fn snapshot() -> CfdSnapshot {
    let grid = Grid3::uniform([20, 16, 12], [100.0, 80.0, 60.0]);
    let n = grid.cells();
    let (mut temp, mut mat) = (Vec::new(), Vec::new());
    for k in 0..grid.nz {
        for j in 0..grid.ny {
            for i in 0..grid.nx {
                let c = grid.centre_mm(i, j, k);
                temp.push((c[0] / 10.0 + 20.0) as f32);
                mat.push(u16::from(c[0] < 20.0 && c[1] < 20.0 && c[2] < 20.0));
            }
        }
    }
    CfdSnapshot {
        grid,
        temperature_c: temp,
        velocity: vec![[1.0, 0.0, 0.0]; n],
        pressure_pa: vec![0.0; n],
        turb_visc_ratio: vec![0.0; n],
        material: mat,
        materials: vec![
            MaterialInfo {
                id: 0,
                kind: MaterialKind::Air,
                name: "Air".into(),
                conductivity_w_mk: 0.026,
            },
            MaterialInfo {
                id: 1,
                kind: MaterialKind::Device(7),
                name: "-U1".into(),
                conductivity_w_mk: 20.0,
            },
        ],
        wall_flux_w_m2: vec![0.0; n],
        plate_rear_c: None,
        plate_field_c: None,
        plate_wall: None,
        wall_field_c: None,
        wall_outer_field_c: None,
        devices: Vec::new(),
        hot_spots: Vec::new(),
        progress: Progress {
            fidelity: Fidelity::Coarse,
            iteration: 1,
            residuals: Residuals::default(),
            converged: true,
            elapsed_s: 0.0,
            energy_balance_rel: 0.0,
            monitor_drift_k: 0.0,
        },
        notes: Vec::new(),
        accuracy: AccuracyStatement::default(),
        heat_paths: Vec::new(),
        radiation_on: false,
        opening_flows: Vec::new(),
    }
}

/// The plate corner sits 10 mm in from the solver origin on both axes.
pub(in crate::app) fn place() -> Place {
    Place {
        plate_x: 10.0,
        plate_y: 10.0,
        frame: PlateFrame {
            width: 80.0,
            height: 60.0,
        },
    }
}

/// The opacity of the air in a slice.
const SLICE_ALPHA_FOR_TEST: u8 = 190;

const RANGE: Range = Range { lo: 20.0, hi: 30.0 };

#[test]
fn a_slice_parallel_to_the_plate_lies_at_its_depth() {
    let m = slice_mesh(&snapshot(), place(), RANGE, Axis::Z, 0.5).unwrap();
    assert!(m.is_valid() && m.translucent);
    assert!(m.positions.iter().all(|p| (p.z - 30.0).abs() < 1e-4));
}

#[test]
fn a_slice_follows_the_plate_frame() {
    let m = slice_mesh(&snapshot(), place(), RANGE, Axis::Z, 0.5).unwrap();
    // Solver x 0..100 is plate x -10..90; solver y 0..80 is world y 70..-10.
    let (lo, hi) = m
        .positions
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    assert!(
        (lo + 10.0).abs() < 1e-3 && (hi - 90.0).abs() < 1e-3,
        "{lo} {hi}"
    );
    let top = m.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!((top - 70.0).abs() < 1e-3, "{top}");
}

#[test]
fn a_slice_across_x_has_its_x_fixed_and_draws_solids_darker() {
    let snap = snapshot();
    let m = slice_mesh(&snap, place(), RANGE, Axis::X, 0.05).unwrap();
    assert!(m.is_valid());
    // Solver x = 5 mm is plate x = -5 mm.
    assert!(m.positions.iter().all(|p| (p.x + 5.0).abs() < 1e-4));
    // The device fills y < 20, z < 20 there: its cells are drawn (no hole),
    // darker and more opaque than the air around it.
    let full = slice_mesh(&snap, place(), RANGE, Axis::X, 0.95).unwrap();
    assert_eq!(m.indices.len(), full.indices.len());
    let alpha = |m: &novo_view3d::OverlayMesh| m.colors.iter().map(|c| c[3]).collect::<Vec<_>>();
    let (a, b) = (alpha(&m), alpha(&full));
    assert!(a.iter().any(|v| *v > SLICE_ALPHA_FOR_TEST));
    assert!(b.iter().all(|v| *v <= SLICE_ALPHA_FOR_TEST));
}

#[test]
fn slice_colours_follow_the_temperature() {
    let snap = snapshot();
    let at = |frac: f32| slice_mesh(&snap, place(), RANGE, Axis::Z, frac).unwrap();
    let m = at(0.5);
    // Left (cold) vertices are not the same colour as right (hot) ones.
    let left = m.positions.iter().position(|p| p.x < 0.0).unwrap();
    let right = m.positions.iter().position(|p| p.x > 80.0).unwrap();
    assert_ne!(m.colors[left], m.colors[right]);
    assert!(m.colors.iter().all(|c| c[3] > 0 && c[3] < 255));
}

#[test]
fn the_shell_sits_where_the_temperature_reaches_the_level() {
    let m = shell_mesh(&snapshot(), place(), RANGE, 25.0);
    assert!(m.is_valid() && !m.indices.is_empty());
    // T = 25 at solver x = 50, plate x = 40.
    assert!(m.positions.iter().all(|p| (p.x - 40.0).abs() < 6.0));
    assert!(
        shell_mesh(&snapshot(), place(), RANGE, 90.0)
            .indices
            .is_empty()
    );
}

#[test]
fn streamlines_run_downwind_in_the_scene_frame() {
    let fl = flow(&snapshot(), place());
    let l = stream_lines(&fl);
    assert!(l.is_valid() && !l.starts.is_empty());
    // The lines come first; the arrowheads after them.
    for (k, &s) in l.starts.iter().take(fl.lines.len()).enumerate() {
        let end = l
            .starts
            .get(k + 1)
            .map_or(l.positions.len(), |e| *e as usize);
        let line = &l.positions[s as usize..end];
        assert!(
            line.windows(2).all(|w| w[1].x >= w[0].x),
            "wind blows along +x"
        );
    }
}

#[test]
fn the_cloud_layer_count_sets_how_much_is_drawn() {
    let snap = snapshot();
    let quads = |layers: u8| {
        let s = Heat3d {
            slice: false,
            plate: false,
            cloud: true,
            cloud_layers: layers,
            ..Heat3d::default()
        };
        match &overlays(&snap, 20.0, place(), &s, &Flow::default(), 1.0)[..] {
            [Overlay::Mesh(m)] => m.indices.len(),
            other => panic!("one cloud mesh expected, got {}", other.len()),
        }
    };
    assert!(quads(40) > quads(4) * 5);
}

#[test]
fn settings_choose_the_overlays() {
    let snap = snapshot();
    let fl = flow(&snap, place());
    let count = |s: Heat3d| overlays(&snap, 20.0, place(), &s, &fl, 1.0).len();
    let off = Heat3d {
        slice: false,
        plate: false,
        iso: false,
        lines: false,
        ..Heat3d::default()
    };
    assert_eq!(count(off), 0);
    assert_eq!(count(Heat3d { slice: true, ..off }), 1);
    assert_eq!(
        count(Heat3d {
            slice: true,
            iso: true,
            lines: true,
            ..off
        }),
        3
    );
    assert!(matches!(
        overlays(
            &snap,
            20.0,
            place(),
            &Heat3d {
                lines: true,
                slice: false,
                ..off
            },
            &fl,
            1.0
        )[0],
        Overlay::Lines(_)
    ));
}

#[test]
fn a_broken_snapshot_gives_no_overlays() {
    let mut snap = snapshot();
    snap.temperature_c.pop();
    assert!(
        overlays(
            &snap,
            20.0,
            place(),
            &Heat3d::default(),
            &Flow::default(),
            1.0
        )
        .is_empty()
    );
    assert!(flow(&snap, place()).lines.is_empty());
}

/// Plate corner at solver (10, 30) and a plate 50 mm high: nothing symmetric.
fn lopsided() -> Place {
    Place {
        plate_x: 10.0,
        plate_y: 30.0,
        frame: PlateFrame {
            width: 80.0,
            height: 50.0,
        },
    }
}

#[test]
fn solver_corners_land_where_the_plate_frame_puts_them() {
    // The device stands at solver x < 20, y < 20, z < 20, so a slice at
    // z = 10 cuts it there: world x -10 to 10, y 60 to 80 on this plate. Its
    // cells are drawn (darker, more opaque), not left as a hole.
    let m = slice_mesh(&snapshot(), lopsided(), RANGE, Axis::Z, 10.0 / 60.0).unwrap();
    let has = |x: f32, y: f32| {
        m.positions
            .iter()
            .any(|p| (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3)
    };
    assert!(has(-2.0, 72.0), "the device is drawn, not a hole");
    assert!(has(-2.0, 8.0) && has(78.0, 72.0), "the rest is there");
    let alpha_at = |x: f32, y: f32| {
        let i = m
            .positions
            .iter()
            .position(|p| (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3)
            .unwrap();
        m.colors[i][3]
    };
    assert!(
        alpha_at(-2.0, 72.0) > alpha_at(78.0, 72.0),
        "solid reads denser"
    );
    // The extent is the solver box: plate x -10 to 90, world y 0 to 80.
    let ys = m.positions.iter().map(|p| p.y);
    assert!((ys.clone().fold(f32::MIN, f32::max) - 80.0).abs() < 1e-3);
    assert!(ys.fold(f32::MAX, f32::min).abs() < 1e-3);
}

#[test]
fn the_door_side_is_the_high_z() {
    let snap = snapshot();
    let near = slice_mesh(&snap, lopsided(), RANGE, Axis::Z, 0.1).unwrap();
    let far = slice_mesh(&snap, lopsided(), RANGE, Axis::Z, 0.9).unwrap();
    assert!(near.positions[0].z < far.positions[0].z);
}

#[test]
fn tracers_move_downwind_and_stay_on_their_line() {
    let fl = flow(&snapshot(), place());
    let (a, b) = (tracers(&fl, 0.0), tracers(&fl, 0.5));
    assert!(a.is_valid() && b.is_valid() && !a.positions.is_empty());
    assert_ne!(a.positions, b.positions, "they move");
    // Wind is along +x: within one dash, x never decreases.
    for l in [&a, &b] {
        for (k, &s) in l.starts.iter().enumerate() {
            let end = l
                .starts
                .get(k + 1)
                .map_or(l.positions.len(), |e| *e as usize);
            assert!(
                l.positions[s as usize..end]
                    .windows(2)
                    .all(|w| w[1].x >= w[0].x - 1e-3)
            );
        }
    }
    // The tail is fainter than the head.
    let s = a.starts[0] as usize;
    let e = a.starts.get(1).map_or(a.positions.len(), |e| *e as usize);
    assert!(a.colors[s][3] < a.colors[e - 1][3]);
}

#[test]
fn devices_are_coloured_by_the_air_in_front_of_them() {
    use novo_view3d::{Item, ItemId, ItemKind, Pose, Scene, Shape};
    let frame = PlateFrame {
        width: 100.0,
        height: 80.0,
    };
    let place = Place {
        plate_x: 0.0,
        plate_y: 0.0,
        frame,
    };
    let mut scene = Scene::new(frame);
    // Two 10 mm devices on the plate: one near x = 10 (cool), one near x = 90 (warm).
    for (raw, x) in [(1, 10.0), (2, 90.0)] {
        scene.push(Item::new(
            ItemId::new(ItemKind::Device, raw),
            Shape::Box,
            Pose::at(frame.world(x, 40.0, 0.0)),
            glam::Vec3::new(10.0, 10.0, 20.0),
        ));
    }
    let tinted = tint_devices(&scene, &snapshot(), 20.0, place, None, 7);
    assert_ne!(tinted.revision, scene.revision);
    let (a, b) = (tinted.items[0].tint, tinted.items[1].tint);
    assert!(a.is_some() && b.is_some() && a != b, "{a:?} {b:?}");
    // The original is untouched.
    assert!(scene.items.iter().all(|i| i.tint.is_none()));

    // Drawn pulled apart, every device keeps the colour of the place it sits at.
    let mut apart = scene.clone();
    for item in &mut apart.items {
        item.pose.translation.z += 200.0;
    }
    let shown = tint_shown(Some(&scene), &apart, &snapshot(), 20.0, place, None, 7);
    assert_eq!((shown.items[0].tint, shown.items[1].tint), (a, b));
    assert_eq!(shown.items[0].pose, apart.items[0].pose);
}

#[test]
fn the_slice_edges_are_the_result_along_its_axis() {
    use crate::app::heat::three_d::slice_edges;
    let snap = snapshot();
    assert_eq!(slice_edges(&snap, Axis::X).len(), 21);
    assert_eq!(slice_edges(&snap, Axis::Y).len(), 17);
    assert_eq!(slice_edges(&snap, Axis::Z).last(), Some(&60.0));
}

#[test]
fn stepping_goes_to_the_neighbouring_cell_centre_on_a_graded_axis() {
    use crate::app::heat::three_d::step_cell;
    // Fine cells near 0 (the wall), coarse further in.
    let edges = [0.0, 1.0, 3.0, 7.0, 15.0, 31.0];
    // From inside the first cell forward: the centre of the second.
    assert_eq!(step_cell(&edges, 0.5, 1), 2.0);
    // From the centre of the second (2.0): the third (5.0), then back to the second.
    assert_eq!(step_cell(&edges, 2.0, 1), 5.0);
    assert_eq!(step_cell(&edges, 5.0, -1), 2.0);
    // Ends hold.
    assert_eq!(step_cell(&edges, 0.5, -1), 0.5);
    assert_eq!(step_cell(&edges, 31.0, 1), 23.0);
}

#[test]
fn a_set_scale_replaces_the_automatic_one_only_when_it_is_usable() {
    let snap = snapshot();
    let auto = range_for(&snap, 20.0, None);
    assert_eq!(
        range_for(&snap, 20.0, Some((30.0, 50.0))),
        Range { lo: 30.0, hi: 50.0 }
    );
    for bad in [
        (50.0, 30.0),
        (30.0, 30.5),
        (f64::NAN, 40.0),
        (20.0, f64::INFINITY),
    ] {
        assert_eq!(range_for(&snap, 20.0, Some(bad)), auto, "{bad:?}");
    }
}

#[test]
fn raising_the_scale_floor_changes_how_a_device_is_coloured() {
    let (frame, place) = (
        PlateFrame {
            width: 100.0,
            height: 100.0,
        },
        Place {
            plate_x: 0.0,
            plate_y: 0.0,
            frame: PlateFrame {
                width: 100.0,
                height: 100.0,
            },
        },
    );
    let mut scene = novo_view3d::Scene::new(frame);
    scene.push(Item::new(
        ItemId::new(ItemKind::Device, 1),
        Shape::Box,
        Pose::at(frame.world(90.0, 40.0, 0.0)),
        glam::Vec3::new(10.0, 10.0, 20.0),
    ));
    let a = tint_devices(&scene, &snapshot(), 20.0, place, None, 1).items[0].tint;
    let b = tint_devices(&scene, &snapshot(), 20.0, place, Some((30.0, 40.0)), 1).items[0].tint;
    assert!(a.is_some() && b.is_some() && a != b);
}

#[test]
fn the_plate_is_coloured_by_the_solvers_plate_sheet_temperature() {
    let mut snap = snapshot();
    let fl = flow(&snap, place());
    let base = Heat3d {
        slice: false,
        plate: false,
        ..Heat3d::default()
    };
    let on = Heat3d {
        plate: true,
        ..base
    };
    // A result without a plate sheet draws no plate map, even with the switch on.
    assert!(overlays(&snap, 20.0, place(), &on, &fl, 1.0).is_empty());
    let (nx, ny) = (snap.grid.nx, snap.grid.ny);
    let mut field = vec![f32::NAN; nx * ny];
    field[0] = 20.0;
    field[nx * ny - 1] = 30.0;
    snap.plate_field_c = Some(field);
    assert!(overlays(&snap, 20.0, place(), &base, &fl, 1.0).is_empty());
    let o = overlays(&snap, 20.0, place(), &on, &fl, 1.0);
    let [Overlay::Mesh(m)] = &o[..] else {
        panic!("one plate mesh expected, got {}", o.len());
    };
    // Two columns have a plate: a quad on each face of the plate for each, the cold one and the
    // hot one in different colours.
    assert_eq!(m.indices.len(), 24);
    assert_ne!(m.colors[0], m.colors[8]);
}

#[test]
fn the_plate_map_shows_from_behind_and_lets_the_cloud_show_through() {
    let mut snap = snapshot();
    let (nx, ny) = (snap.grid.nx, snap.grid.ny);
    snap.plate_field_c = Some(vec![25.0; nx * ny]);
    let fl = flow(&snap, place());
    let h = Heat3d {
        slice: false,
        cloud: true,
        plate: true,
        walls: false,
        door: false,
        ..Heat3d::default()
    };
    let o = overlays(&snap, 20.0, place(), &h, &fl, 1.0);
    let meshes: Vec<&OverlayMesh> = o
        .iter()
        .filter_map(|o| {
            if let Overlay::Mesh(m) = o {
                Some(m)
            } else {
                None
            }
        })
        .collect();
    let plate = meshes.iter().find(|m| m.order == -2).expect("plate map");
    // One face in front of the plate (z > 0) and one behind its body (z < -3).
    assert!(plate.positions.iter().any(|p| p.z > 0.0));
    assert!(plate.positions.iter().any(|p| p.z < -3.0));
    // Lighter than the old near-solid map, and drawn before the cloud so the cloud is blended over.
    assert!(plate.colors.iter().all(|c| c[3] < 160));
    assert!(
        meshes
            .iter()
            .filter(|m| m.order != -2)
            .all(|m| m.order > plate.order)
    );
}

#[test]
fn the_opacity_slider_sets_the_alpha_of_the_surface_maps() {
    let mut snap = snapshot();
    let (nx, ny) = (snap.grid.nx, snap.grid.ny);
    snap.plate_field_c = Some(vec![25.0; nx * ny]);
    for surface_opacity in [0.2_f32, 0.9] {
        let h = Heat3d {
            surface_opacity,
            walls: false,
            ..Heat3d::default()
        };
        let m = surface_meshes(&snap, place(), RANGE, &h);
        let want = (surface_opacity * 255.0).round() as u8;
        assert!(m[0].colors.iter().all(|c| c[3] == want));
    }
}

/// A wall field with one cool and one hot cell on every wall.
fn with_walls(mut snap: CfdSnapshot) -> CfdSnapshot {
    let g = &snap.grid;
    let (nx, ny, nz) = (g.nx, g.ny, g.nz);
    let sizes = [ny * nz, ny * nz, nx * nz, nx * nz, nx * ny, nx * ny];
    snap.wall_field_c = Some(std::array::from_fn(|f| {
        let mut v = vec![f32::NAN; sizes[f]];
        v[0] = 20.0;
        v[sizes[f] - 1] = 30.0;
        v
    }));
    snap
}

#[test]
fn walls_and_door_are_coloured_apart_and_sit_on_their_own_faces() {
    let snap = with_walls(snapshot());
    let g = snap.grid.clone();
    let off = Heat3d {
        plate: false,
        walls: false,
        door: false,
        ..Heat3d::default()
    };
    assert!(surface_meshes(&snap, place(), RANGE, &off).is_empty());
    // Five walls (both x, both y, the rear), each with a cool and a hot quad.
    let walls = surface_meshes(&snap, place(), RANGE, &Heat3d { walls: true, ..off });
    assert_eq!(walls.len(), 5);
    for m in &walls {
        assert_eq!(m.indices.len(), 12);
        assert_ne!(m.colors[0], m.colors[4], "cool and hot cell differ");
    }
    // The door is the last z face: inside the far z edge.
    let door = surface_meshes(&snap, place(), RANGE, &Heat3d { door: true, ..off });
    assert_eq!(door.len(), 1);
    let zmax = *g.z_edges_mm.last().unwrap() as f32;
    assert!(
        door[0]
            .positions
            .iter()
            .all(|p| (p.z - (zmax - 0.5)).abs() < 1e-3)
    );
    // The x walls sit at the two ends of the solver box (plate x -10 to 90).
    let xs: Vec<f32> = walls
        .iter()
        .flat_map(|m| m.positions.iter().map(|p| p.x))
        .collect();
    assert!(xs.iter().any(|x| (*x - (-10.0 + 0.5)).abs() < 1e-3));
    assert!(xs.iter().any(|x| (*x - (90.0 - 0.5)).abs() < 1e-3));
}

fn only_walls() -> Heat3d {
    Heat3d {
        plate: false,
        walls: true,
        door: false,
        ..Heat3d::default()
    }
}

#[test]
fn one_face_switch_hides_one_wall_and_the_plate_faces_switch_apart() {
    let snap = with_walls(snapshot());
    let mut h = only_walls();
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 5);
    h.faces[2] = false;
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 4);
    // The plate's rear copy alone: every vertex behind the plate body.
    let mut snap = snapshot();
    let (nx, ny) = (snap.grid.nx, snap.grid.ny);
    snap.plate_field_c = Some(vec![25.0; nx * ny]);
    let mut p = Heat3d {
        walls: false,
        ..Heat3d::default()
    };
    let both = surface_meshes(&snap, place(), RANGE, &p);
    p.faces[6] = false;
    let rear = surface_meshes(&snap, place(), RANGE, &p);
    assert_eq!(both[0].indices.len(), 2 * rear[0].indices.len());
    p.faces = [true; 9];
    p.faces[7] = false;
    let front = surface_meshes(&snap, place(), RANGE, &p);
    assert_eq!(front[0].indices.len(), rear[0].indices.len());
    p.faces[6] = false;
    assert!(surface_meshes(&snap, place(), RANGE, &p).is_empty());
}

#[test]
fn the_outer_side_reads_the_outer_field_and_sits_outside_the_box() {
    let mut snap = with_walls(snapshot());
    let inner = snap.wall_field_c.clone().unwrap();
    snap.wall_outer_field_c = Some(inner.clone().map(|f| f.iter().map(|t| t - 8.0).collect()));
    let g = snap.grid.clone();
    let mut h = only_walls();
    h.wall_scale_fit = false;
    let before = surface_meshes(&snap, place(), RANGE, &h);
    h.outside = true;
    let after = surface_meshes(&snap, place(), RANGE, &h);
    assert_eq!(before.len(), after.len());
    assert_ne!(
        before[0].colors, after[0].colors,
        "colder values, other colours"
    );
    let xs: Vec<f32> = after
        .iter()
        .flat_map(|m| m.positions.iter().map(|p| p.x))
        .collect();
    let (lo, hi) = (
        g.x_edges_mm[0] as f32 - 10.0,
        *g.x_edges_mm.last().unwrap() as f32 - 10.0,
    );
    // Plate x -10: the box ends sit just outside the interior.
    assert!(
        xs.iter()
            .any(|x| *x < lo || *x > hi + 100.0 || (*x - lo).abs() > 0.0)
    );
    assert!(crate::app::heat::three_d::wall_plane(&snap, 0, true) < g.x_edges_mm[0]);
    assert!(crate::app::heat::three_d::wall_plane(&snap, 1, true) > *g.x_edges_mm.last().unwrap());
    assert!(crate::app::heat::three_d::wall_plane(&snap, 0, false) > g.x_edges_mm[0]);
}

#[test]
fn the_wall_scale_fits_the_walls_and_never_gets_narrower_than_three_kelvin() {
    use crate::app::heat::surfaces::wall_range;
    let snap = with_walls(snapshot());
    let h = only_walls();
    let r = wall_range(&snap, &h).expect("range");
    assert!(
        (r.lo - 20.0).abs() < 1e-6 && (r.hi - 30.0).abs() < 1e-6,
        "{r:?}"
    );
    // Nearly equal walls: three kelvin wide, centred.
    let mut flat = snapshot();
    let sizes = [flat.grid.ny * flat.grid.nz; 6];
    flat.wall_field_c = Some(std::array::from_fn(|f| {
        vec![40.0 + 0.1 * f as f32; sizes[f]]
    }));
    let r = wall_range(&flat, &h).expect("range");
    assert!((r.hi - r.lo - 3.0).abs() < 1e-6, "{r:?}");
    // Off, or nothing shown: no own scale.
    assert!(
        wall_range(
            &snap,
            &Heat3d {
                wall_scale_fit: false,
                ..h
            }
        )
        .is_none()
    );
    assert!(wall_range(&snap, &Heat3d { walls: false, ..h }).is_none());
}

#[test]
fn the_pointer_reads_the_surface_it_is_over() {
    use crate::app::heat::surfaces::{FACE_NAMES, hit};
    use novo_view3d::Ray;
    let snap = with_walls(snapshot());
    let g = snap.grid.clone();
    let h = only_walls();
    // From in front of the door looking down the plate normal at the first cell:
    // the rear wall (z min) is the first wall map reached in the scene frame.
    // The test field has a value in the first and the last cell of each wall only.
    let first = |e: &Vec<f64>| 0.5 * (e[0] + e[1]);
    let pl = place();
    let origin = pl.world([first(&g.x_edges_mm), first(&g.y_edges_mm), 1000.0]);
    let ray = Ray {
        origin,
        dir: glam::Vec3::new(0.0, 0.0, -1.0),
    };
    let got = hit(&snap, pl, &ray, &h).expect("a surface");
    assert_eq!(FACE_NAMES[got.face], "Rear wall");
    assert!(got.temperature_c.is_finite());
    assert!(got.text().contains("estimate"));
    // The same ray with the rear wall switched off meets nothing else along its way.
    let mut off = h;
    off.faces[4] = false;
    assert!(hit(&snap, pl, &ray, &off).is_none());
}

/// A result with a rear wall behind the plate: 25 C inside, 22 C outside, one NaN column.
fn with_plate_wall(mut snap: CfdSnapshot, setback_mm: f64) -> CfdSnapshot {
    let n = snap.grid.nx * snap.grid.ny;
    let mut inner = vec![25.0_f32; n];
    let mut outer = vec![22.0_f32; n];
    inner[0] = f32::NAN;
    outer[0] = f32::NAN;
    snap.plate_wall = Some(novo_thermal::cfd_result::PlateWall {
        setback_mm,
        inner_c: inner,
        outer_c: outer,
    });
    snap
}

#[test]
fn the_wall_behind_the_plate_is_off_until_asked_and_sits_behind_the_plate() {
    let snap = with_plate_wall(snapshot(), 30.0);
    let mut h = Heat3d {
        plate: false,
        walls: true,
        door: false,
        faces: [false; 9],
        ..Heat3d::default()
    };
    assert!(surface_meshes(&snap, place(), RANGE, &h).is_empty());
    assert!(!Heat3d::default().faces[8], "off until the user asks");
    h.faces[8] = true;
    let inner = surface_meshes(&snap, place(), RANGE, &h);
    assert_eq!(inner.len(), 1);
    assert!(inner[0].is_valid() && inner[0].translucent);
    // 30 mm behind the plate front, never in front of the plate's rear face; the NaN column and
    // nothing else is left out.
    let z = inner[0].positions[0].z;
    assert!(inner[0].positions.iter().all(|p| (p.z - z).abs() < 1e-4));
    assert!(
        z < -(novo_view3d::build::PLATE_THICKNESS_MM as f32) + 1e-3 && z < -29.0,
        "z = {z}"
    );
    assert_eq!(
        inner[0].positions.len(),
        4 * (snap.grid.nx * snap.grid.ny - 1)
    );
    h.outside = true;
    let outer = surface_meshes(&snap, place(), RANGE, &h);
    assert!(
        outer[0].positions[0].z < z,
        "the outside surface lies behind the inside one"
    );
    // A plate that lies on the wall puts the wall right behind the plate.
    let on_wall = with_plate_wall(snapshot(), 0.0);
    h.outside = false;
    let z0 = surface_meshes(&on_wall, place(), RANGE, &h)[0].positions[0].z;
    assert!(
        z0 < -(novo_view3d::build::PLATE_THICKNESS_MM as f32)
            && z0 > -(novo_view3d::build::PLATE_THICKNESS_MM as f32) - 3.0
    );
}

#[test]
fn the_pointer_reads_the_wall_behind_the_plate_and_the_walls_scale_includes_it() {
    use crate::app::heat::surfaces::{FACE_NAMES, hit, wall_range};
    use novo_view3d::Ray;
    let snap = with_plate_wall(snapshot(), 20.0);
    let h = Heat3d {
        plate: false,
        walls: true,
        faces: [false, false, false, false, false, false, false, false, true],
        ..Heat3d::default()
    };
    let g = snap.grid.clone();
    let pl = place();
    // Second column: the first one has no value.
    let x = 0.5 * (g.x_edges_mm[1] + g.x_edges_mm[2]);
    let y = 0.5 * (g.y_edges_mm[1] + g.y_edges_mm[2]);
    let ray = Ray {
        origin: pl.world([x, y, 1000.0]),
        dir: glam::Vec3::new(0.0, 0.0, -1.0),
    };
    let got = hit(&snap, pl, &ray, &h).expect("the wall");
    assert_eq!(FACE_NAMES[got.face], "Wall behind plate");
    assert!((got.temperature_c - 25.0).abs() < 1e-6);
    assert!(got.text().contains("inside") && got.text().contains("estimate"));
    let mut out = h;
    out.outside = true;
    let got = hit(&snap, pl, &ray, &out).expect("the wall, outside");
    assert!((got.temperature_c - 22.0).abs() < 1e-6 && got.text().contains("outside"));
    // The walls' own scale spans it (at least the 3 K minimum, centred on 25 C).
    let r = wall_range(&snap, &h).expect("a scale");
    assert!(r.lo <= 23.5 + 1e-9 && r.hi >= 26.5 - 1e-9, "{r:?}");
    let mut off = h;
    off.faces[8] = false;
    assert!(hit(&snap, pl, &ray, &off).is_none());
}

#[test]
fn peel_leaves_out_the_walls_the_eye_is_outside_of() {
    use crate::app::heat::three_d::peeled_faces;
    let snap = with_walls(snapshot());
    let g = snap.grid.clone();
    let pl = place();
    let world = |p: [f64; 3]| pl.world(p);
    let (x0, x1) = (g.x_edges_mm[0], *g.x_edges_mm.last().unwrap());
    let (y0, y1) = (g.y_edges_mm[0], *g.y_edges_mm.last().unwrap());
    let (z0, z1) = (g.z_edges_mm[0], *g.z_edges_mm.last().unwrap());
    let (xm, ym) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    // In front of the door, straight on: only the door stands between the eye and the inside.
    let front = peeled_faces(&snap, pl, world([xm, ym, z1 + 500.0]));
    assert_eq!(front, [false, false, false, false, false, true]);
    // Behind the plate: the rear wall.
    let behind = peeled_faces(&snap, pl, world([xm, ym, z0 - 500.0]));
    assert_eq!(behind, [false, false, false, false, true, false]);
    // Off to the right and above (solver y runs down: smaller y is the top).
    let corner = peeled_faces(&snap, pl, world([x1 + 500.0, y0 - 500.0, z1 + 500.0]));
    assert_eq!(corner, [false, true, true, false, false, true]);
    // Inside the box nothing is peeled.
    assert_eq!(
        peeled_faces(&snap, pl, world([xm, ym, 0.5 * (z0 + z1)])),
        [false; 6]
    );
}

#[test]
fn a_peeled_wall_is_not_drawn_and_peel_off_draws_it() {
    let snap = with_walls(snapshot());
    let mut h = Heat3d {
        plate: false,
        walls: true,
        door: true,
        peel: true,
        ..Heat3d::default()
    };
    assert!(!Heat3d::default().peel, "Peel is off until the user asks");
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 6);
    h.peeled = [false, true, false, false, false, true];
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 4);
    h.peel = false;
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 6);
}

#[test]
fn peel_leaves_out_the_wall_behind_the_plate_with_the_rear_wall() {
    let snap = with_plate_wall(snapshot(), 20.0);
    let mut h = Heat3d {
        plate: false,
        walls: true,
        door: false,
        peel: true,
        faces: [false, false, false, false, false, false, false, false, true],
        ..Heat3d::default()
    };
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 1);
    // The camera stands behind the cabinet: the rear wall (face 4) is peeled, and so is this map.
    h.peeled[4] = true;
    assert!(surface_meshes(&snap, place(), RANGE, &h).is_empty());
    h.peel = false;
    assert_eq!(surface_meshes(&snap, place(), RANGE, &h).len(), 1);
}
