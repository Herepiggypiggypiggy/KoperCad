//! Typical shapes for devices that have no maker model: a breaker has a
//! stepped front and a toggle, a contactor a body with terminal covers, a
//! terminal block its stepped ribs. They are drawn from the device family
//! (see `appearance::DeviceClass`) and the part's real width, height and
//! depth, so the silhouette and the room it takes are the part's, while the
//! details are typical, not the maker's. An imported maker model replaces
//! them (`mesh::MeshLibrary`).
//!
//! The geometry key carries the family and the size in half millimetres, so
//! the app can build what a scene needs from the scene alone
//! ([`ensure`]) and two devices of one size share one mesh.

use glam::Vec3;

use crate::appearance::DeviceClass;
use crate::mesh::{GeometryKey, MeshData, MeshLibrary, PartGeometry, unit_box};
use crate::scene::{PeStrip, Scene, Shape};

/// Top byte of a generated key. A maker key is a hash of a part id and a
/// file hash, so meeting this tag by accident is about one in 250.
const TAG: u64 = 0xD5;
const DIM_BITS: u32 = 14;
const DIM_MASK: u64 = (1 << DIM_BITS) - 1;
/// Largest side a generated shape handles, mm (half millimetres in 14 bits).
const MAX_MM: f32 = 8000.0;
/// Below this a side is too thin for details: the plain box does.
const MIN_MM: f32 = 3.0;
/// Most ribs a wide terminal block gets.
const MAX_RIBS: usize = 40;

const FAMILIES: [DeviceClass; 7] = [
    DeviceClass::Protection,
    DeviceClass::Switching,
    DeviceClass::Terminal,
    DeviceClass::Controller,
    DeviceClass::Drive,
    DeviceClass::Supply,
    DeviceClass::Connector,
];

/// The key of the typical shape for a family at a size (mm), or `None` when
/// the family has no typical shape or a side is out of range.
pub fn key(class: DeviceClass, size: Vec3) -> Option<GeometryKey> {
    let family = FAMILIES.iter().position(|c| *c == class)? as u64;
    let q = |v: f32| -> Option<u64> {
        (MIN_MM..=MAX_MM)
            .contains(&v)
            .then(|| (v * 2.0).round() as u64)
    };
    let (w, h, d) = (q(size.x)?, q(size.y)?, q(size.z)?);
    Some(GeometryKey(
        TAG << 56 | family << 48 | w << (2 * DIM_BITS) | h << DIM_BITS | d,
    ))
}

/// The family and size a generated key stands for.
pub fn spec(key: GeometryKey) -> Option<(DeviceClass, Vec3)> {
    if key.0 >> 56 != TAG {
        return None;
    }
    let class = *FAMILIES.get(((key.0 >> 48) & 0xFF) as usize)?;
    let mm = |shift: u32| ((key.0 >> shift) & DIM_MASK) as f32 / 2.0;
    Some((class, Vec3::new(mm(2 * DIM_BITS), mm(DIM_BITS), mm(0))))
}

/// Top byte of the key of a terminal strip with protective-earth
/// terminals: the rest is a hash of its size and where they are.
const PE_TAG: u64 = 0xD6;

/// Colours of a protective-earth terminal (IEC 60445 green-yellow).
pub const PE_YELLOW: [u8; 3] = [0xE6, 0xD2, 0x3C];
pub const PE_GREEN: [u8; 3] = [0x2E, 0x9B, 0x4A];

/// The key of a terminal strip with protective-earth terminals at `runs`
/// (fractions of its long side). The same size and runs give the same key.
pub fn pe_key(size: Vec3, runs: &[(f32, f32)]) -> GeometryKey {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u32| {
        for b in v.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for v in [size.x, size.y, size.z] {
        eat((v * 2.0).round() as u32);
    }
    for &(a, b) in runs {
        eat((a * 4096.0).round() as u32);
        eat((b * 4096.0).round() as u32);
    }
    GeometryKey(PE_TAG << 56 | (h & ((1 << 56) - 1)))
}

/// The terminal strip shape for `strip`, when it has protective-earth
/// terminals and a size the shapes handle; also registers it in `scene`.
pub fn add_pe_strip(scene: &mut Scene, size: Vec3, runs: Vec<(f32, f32)>) -> Option<GeometryKey> {
    let ok = |v: f32| (MIN_MM..=MAX_MM).contains(&v);
    if runs.is_empty() || !(ok(size.x) && ok(size.y) && ok(size.z)) {
        return None;
    }
    let k = pe_key(size, &runs);
    scene.pe_strips.insert(k, PeStrip { size, runs });
    Some(k)
}

/// Turns the typical shapes back into plain boxes (the layer is off).
pub fn strip(scene: &mut Scene) {
    let pe = std::mem::take(&mut scene.pe_strips);
    let mut changed = false;
    for item in &mut scene.items {
        if matches!(item.shape, Shape::Part(k) if spec(k).is_some() || pe.contains_key(&k)) {
            item.shape = Shape::Box;
            changed = true;
        }
    }
    if changed {
        scene.revision += 1;
    }
}

/// Builds into `library` the typical shapes `scene` asks for and it lacks.
/// Returns whether it added any.
pub fn ensure(library: &mut MeshLibrary, scene: &Scene) -> bool {
    let mut added = false;
    for item in &scene.items {
        if let Shape::Part(k) = item.shape
            && library.get(k).is_none()
            && let Some((class, size)) = spec(k)
        {
            library.insert(k, geometry(class, size));
            added = true;
        } else if let Shape::Part(k) = item.shape
            && library.get(k).is_none()
            && let Some(strip) = scene.pe_strips.get(&k)
        {
            library.insert(k, pe_geometry(strip));
            added = true;
        }
    }
    added
}

/// The detailed mesh and the plain box, as the renderer's two detail levels.
pub fn geometry(class: DeviceClass, size: Vec3) -> PartGeometry {
    let mut plain = unit_box();
    for p in &mut plain.positions {
        p[0] *= size.x;
        p[1] *= size.y;
        p[2] *= size.z;
    }
    plain.bounds = crate::math::Aabb::EMPTY;
    for p in &plain.positions {
        plain.bounds.extend(Vec3::from_array(*p));
    }
    PartGeometry {
        lods: vec![mesh(class, size), plain],
    }
}

/// The detailed mesh and the plain box of a terminal strip with
/// protective-earth terminals.
pub fn pe_geometry(strip: &PeStrip) -> PartGeometry {
    let mut g = geometry(DeviceClass::Terminal, strip.size);
    g.lods[0] = boxes(&terminal_blocks(
        strip.size.x,
        strip.size.y,
        strip.size.z,
        &strip.runs,
    ));
    g
}

/// One block: centre (x, y), width, height, from z0 to z1.
struct Block {
    cx: f32,
    cy: f32,
    sx: f32,
    sy: f32,
    z0: f32,
    z1: f32,
    /// Colour of its own (protective-earth terminals), else the device's.
    rgb: Option<[u8; 3]>,
}

fn boxes(blocks: &[Block]) -> MeshData {
    let list: Vec<(Vec3, Vec3, Option<[u8; 3]>)> = blocks
        .iter()
        .map(|b| {
            (
                Vec3::new(b.cx - b.sx / 2.0, b.cy - b.sy / 2.0, b.z0),
                Vec3::new(b.cx + b.sx / 2.0, b.cy + b.sy / 2.0, b.z1),
                b.rgb,
            )
        })
        .collect();
    MeshData::from_painted_boxes(&list)
}

/// How many modules of `unit` mm fit across `width`, at least one and at
/// most `most`.
fn across(width: f32, unit: f32, most: usize) -> usize {
    ((width / unit).round() as usize).clamp(1, most)
}

/// The typical mesh of a family: x width and y height centred, z from the
/// mounting face to the front, filling exactly `size`.
pub fn mesh(class: DeviceClass, size: Vec3) -> MeshData {
    let (w, h, d) = (size.x, size.y, size.z);
    let b = |cx: f32, cy: f32, sx: f32, sy: f32, z0: f32, z1: f32| Block {
        cx,
        cy,
        sx,
        sy,
        z0: z0 * d,
        z1: z1 * d,
        rgb: None,
    };
    let blocks = match class {
        // Modular breaker: one body, a stepped front per pole of about 17.5
        // mm with terminal cages and screw heads top and bottom, and the
        // handles joined by a bridge.
        DeviceClass::Protection => {
            let n = across(w, 17.5, 6);
            let pw = w / n as f32;
            let mut v = vec![b(0.0, 0.0, w, h, 0.0, 0.62)];
            for i in 0..n {
                let cx = -w / 2.0 + pw * (i as f32 + 0.5);
                v.push(b(cx, 0.0, pw * 0.96, h * 0.62, 0.62, 0.9));
                for s in [-1.0, 1.0] {
                    v.push(b(cx, s * h * 0.42, pw * 0.76, h * 0.14, 0.62, 0.8));
                    v.push(b(cx, s * h * 0.455, pw * 0.3, h * 0.05, 0.8, 0.86));
                }
                v.push(b(cx, 0.0, pw * 0.5, h * 0.1, 0.9, 1.0));
            }
            if n > 1 {
                v.push(b(0.0, h * 0.05, w - pw * 0.4, h * 0.025, 0.9, 0.95));
            }
            v
        }
        // Contactor: base, main body, terminal covers with a screw per pole
        // (about 15 mm), the label window, the aux block and the indicator.
        DeviceClass::Switching => {
            let n = across(w, 15.0, 5);
            let cover = w * 0.8;
            let pw = cover / n as f32;
            let mut v = vec![
                b(0.0, 0.0, w, h, 0.0, 0.55),
                b(0.0, 0.0, w * 0.92, h * 0.74, 0.55, 0.86),
                b(0.0, h * 0.43, cover, h * 0.14, 0.55, 0.72),
                b(0.0, -h * 0.43, cover, h * 0.14, 0.55, 0.72),
            ];
            for i in 0..n {
                let cx = -cover / 2.0 + pw * (i as f32 + 0.5);
                for s in [-1.0, 1.0] {
                    v.push(b(cx, s * h * 0.465, pw * 0.4, h * 0.045, 0.72, 0.8));
                }
            }
            v.push(b(0.0, h * 0.18, w * 0.4, h * 0.14, 0.86, 0.95));
            v.push(b(0.0, -h * 0.12, w * 0.4, h * 0.2, 0.86, 1.0));
            v.push(b(w * 0.28, h * 0.02, w * 0.12, h * 0.07, 0.86, 0.93));
            v
        }
        DeviceClass::Terminal => terminal_blocks(w, h, d, &[]),
        // PLC: housing, the front door, terminal covers with a screw per
        // 10 mm, a row of status lights and the label strip.
        DeviceClass::Controller => {
            let n = across(w * 0.9, 10.0, 8);
            let pw = w * 0.9 / n as f32;
            let mut v = vec![
                b(0.0, 0.0, w, h, 0.0, 0.8),
                b(0.0, 0.0, w * 0.96, h * 0.9, 0.8, 0.92),
                b(0.0, h * 0.42, w * 0.9, h * 0.12, 0.92, 1.0),
                b(0.0, -h * 0.42, w * 0.9, h * 0.12, 0.92, 1.0),
                b(0.0, h * 0.22, w * 0.3, h * 0.05, 0.92, 0.97),
            ];
            for i in 0..n {
                let cx = -w * 0.45 + pw * (i as f32 + 0.5);
                v.push(b(cx, h * 0.465, pw * 0.4, h * 0.03, 1.0 - 0.01, 1.0));
            }
            for i in 0..4 {
                v.push(b(
                    -w * 0.36,
                    h * (0.1 - 0.08 * i as f32),
                    w * 0.05,
                    h * 0.03,
                    0.92,
                    0.96,
                ));
            }
            v
        }
        // Drive: housing, front panel, display and keypad, a fan grille and
        // the lower terminal cover.
        DeviceClass::Drive => {
            let mut v = vec![
                b(0.0, 0.0, w, h, 0.0, 0.75),
                b(0.0, h * 0.1, w * 0.86, h * 0.6, 0.75, 0.9),
                b(0.0, h * 0.2, w * 0.5, h * 0.16, 0.9, 1.0),
                b(0.0, -h * 0.4, w * 0.92, h * 0.18, 0.75, 0.88),
            ];
            for i in 0..3 {
                v.push(b(
                    (i as f32 - 1.0) * w * 0.17,
                    h * 0.02,
                    w * 0.12,
                    h * 0.05,
                    0.9,
                    0.96,
                ));
            }
            for i in 0..5 {
                v.push(b(
                    (i as f32 - 2.0) * w * 0.12,
                    -h * 0.17,
                    w * 0.03,
                    h * 0.1,
                    0.9,
                    0.94,
                ));
            }
            v
        }
        // Power supply: housing, terminal bands with a screw per 12 mm, vent
        // ribs across the front and the adjustment knob.
        DeviceClass::Supply => {
            let n = across(w * 0.9, 12.0, 8);
            let pw = w * 0.9 / n as f32;
            let mut v = vec![
                b(0.0, 0.0, w, h, 0.0, 0.85),
                b(0.0, h * 0.43, w * 0.9, h * 0.14, 0.85, 1.0),
                b(0.0, -h * 0.43, w * 0.9, h * 0.14, 0.85, 1.0),
                b(w * 0.2, h * 0.1, w * 0.2, h * 0.1, 0.85, 0.95),
            ];
            for i in 0..n {
                let cx = -w * 0.45 + pw * (i as f32 + 0.5);
                for s in [-1.0, 1.0] {
                    v.push(b(cx, s * h * 0.465, pw * 0.4, h * 0.03, 0.99, 1.0));
                }
            }
            for i in 0..5 {
                v.push(b(
                    -w * 0.1,
                    h * (-0.22 + 0.08 * i as f32),
                    w * 0.5,
                    h * 0.025,
                    0.85,
                    0.9,
                ));
            }
            v
        }
        // Connector: the base and its shroud.
        DeviceClass::Connector | DeviceClass::Generic => vec![
            b(0.0, 0.0, w, h, 0.0, 0.5),
            b(0.0, 0.0, w * 0.7, h * 0.7, 0.5, 1.0),
        ],
    };
    boxes(&blocks)
}

/// Whether the rib at fraction `f` of the long side lies in one of `runs`.
fn in_runs(runs: &[(f32, f32)], f: f32) -> bool {
    runs.iter().any(|&(a, b)| f >= a - 1e-4 && f <= b + 1e-4)
}

/// A terminal block: base, stepped body and the screw tier, one rib per
/// 6 mm of the wider side up to a limit, so a wide strip reads as terminals.
/// A rib inside `pe_runs` (fractions of the long side, in reading order:
/// left to right, top to bottom) is a protective-earth terminal: a yellow
/// body with a green band across it, the colours of the conductor.
fn terminal_blocks(w: f32, h: f32, d: f32, pe_runs: &[(f32, f32)]) -> Vec<Block> {
    let along_x = w >= h;
    let long = if along_x { w } else { h };
    let ribs = ((long / 6.0).round() as usize).clamp(1, MAX_RIBS);
    let pitch = long / ribs as f32;
    let gap = (pitch * 0.06).min(0.5);
    let mut out = vec![Block {
        cx: 0.0,
        cy: 0.0,
        sx: w,
        sy: h,
        z0: 0.0,
        z1: d * 0.5,
        rgb: None,
    }];
    for i in 0..ribs {
        let at = -long / 2.0 + pitch * (i as f32 + 0.5);
        let across = |f: f32| if along_x { h * f } else { w * f };
        // Along x the strip reads left to right; down a vertical strip the
        // first terminal is the top one, and +y is up.
        let frac = (i as f32 + 0.5) / ribs as f32;
        let pe = in_runs(pe_runs, if along_x { frac } else { 1.0 - frac });
        // `shift` moves a piece along the strip from the middle of the rib.
        let place = |len: f32, shift: f32, wide: f32, z0: f32, z1: f32, rgb| {
            let (cx, cy, sx, sy) = if along_x {
                (at + shift, 0.0, len, wide)
            } else {
                (0.0, at + shift, wide, len)
            };
            Block {
                cx,
                cy,
                sx,
                sy,
                z0: z0 * d,
                z1: z1 * d,
                rgb,
            }
        };
        let rib = pitch - 2.0 * gap;
        if pe {
            // Yellow, green, yellow along the rib: the green band runs over
            // the top and both sides of the body.
            let band = rib * 0.4;
            let side = (rib - band) / 2.0;
            let y = Some(PE_YELLOW);
            out.push(place(
                side,
                -(band + side) / 2.0,
                across(0.84),
                0.5,
                0.78,
                y,
            ));
            out.push(place(band, 0.0, across(0.84), 0.5, 0.78, Some(PE_GREEN)));
            out.push(place(side, (band + side) / 2.0, across(0.84), 0.5, 0.78, y));
            out.push(place(rib * 0.7, 0.0, across(0.5), 0.78, 1.0, y));
        } else {
            out.push(place(rib, 0.0, across(0.84), 0.5, 0.78, None));
            out.push(place(rib * 0.7, 0.0, across(0.5), 0.78, 1.0, None));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size() -> Vec3 {
        Vec3::new(18.0, 90.0, 70.0)
    }

    #[test]
    fn a_key_returns_its_family_and_size() {
        for class in FAMILIES {
            let k = key(class, Vec3::new(17.5, 90.0, 68.5)).unwrap();
            assert_eq!(spec(k), Some((class, Vec3::new(17.5, 90.0, 68.5))));
        }
    }

    #[test]
    fn sizes_are_shared_and_generic_has_no_shape() {
        let a = key(DeviceClass::Protection, size());
        assert_eq!(a, key(DeviceClass::Protection, size()));
        assert_ne!(a, key(DeviceClass::Switching, size()));
        assert!(key(DeviceClass::Generic, size()).is_none());
        assert!(key(DeviceClass::Protection, Vec3::new(1.0, 90.0, 70.0)).is_none());
        assert!(key(DeviceClass::Protection, Vec3::new(18.0, 9000.0, 70.0)).is_none());
    }

    #[test]
    fn a_maker_key_is_not_taken_for_a_generated_one() {
        assert!(spec(GeometryKey(0x1234_5678_9abc_def0)).is_none());
    }

    #[test]
    fn every_family_fills_its_size_exactly() {
        for class in FAMILIES {
            let m = mesh(class, size());
            let e = m.bounds.size();
            assert!((e - size()).abs().max_element() < 1e-3, "{class:?} {e}");
            assert!(m.bounds.min.x < 0.0 && m.bounds.min.z.abs() < 1e-4);
            assert!(m.triangles() > 12, "{class:?} is more than a box");
            assert!(m.triangles() < 600, "{class:?} stays light");
        }
    }

    #[test]
    fn real_sizes_keep_their_envelope_and_stay_light() {
        // Typical catalogue sizes: a 4-pole breaker, a contactor, a PLC, a
        // 24 V supply and a small drive.
        for (class, size) in [
            (DeviceClass::Protection, Vec3::new(72.0, 90.0, 70.0)),
            (DeviceClass::Switching, Vec3::new(45.0, 85.0, 90.0)),
            (DeviceClass::Controller, Vec3::new(110.0, 100.0, 75.0)),
            (DeviceClass::Supply, Vec3::new(90.0, 125.0, 120.0)),
            (DeviceClass::Drive, Vec3::new(70.0, 150.0, 120.0)),
        ] {
            let m = mesh(class, size);
            assert!(
                (m.bounds.size() - size).abs().max_element() < 1e-3,
                "{class:?} {}",
                m.bounds.size()
            );
            assert!(m.triangles() < 700, "{class:?} {}", m.triangles());
        }
    }

    #[test]
    fn a_breaker_has_a_front_per_pole() {
        let one = mesh(DeviceClass::Protection, Vec3::new(17.5, 90.0, 70.0)).triangles();
        let four = mesh(DeviceClass::Protection, Vec3::new(70.0, 90.0, 70.0)).triangles();
        assert!(four > 3 * one, "{one} against {four}");
    }

    #[test]
    fn a_wide_terminal_strip_gets_ribs_up_to_the_limit() {
        let few = mesh(DeviceClass::Terminal, Vec3::new(6.0, 50.0, 40.0)).triangles();
        let many = mesh(DeviceClass::Terminal, Vec3::new(120.0, 50.0, 40.0)).triangles();
        let capped = mesh(DeviceClass::Terminal, Vec3::new(2000.0, 50.0, 40.0)).triangles();
        assert!(few < many && many < capped);
        assert!(capped <= (1 + 2 * MAX_RIBS) * 12);
    }

    #[test]
    fn the_second_detail_level_is_the_plain_box() {
        let g = geometry(DeviceClass::Switching, size());
        assert_eq!(g.lods.len(), 2);
        assert_eq!(g.lods[1].triangles(), 12);
        assert!((g.lods[1].bounds.size() - size()).abs().max_element() < 1e-3);
    }

    fn scene_with(class: DeviceClass) -> Scene {
        use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose};
        let mut s = Scene::new(PlateFrame {
            width: 100.0,
            height: 100.0,
        });
        let mut dev = Item::new(
            ItemId::new(ItemKind::Device, 1),
            Shape::Box,
            Pose::IDENTITY,
            size(),
        );
        if let Some(k) = key(class, size()) {
            dev.shape = Shape::Part(k);
        }
        s.push(dev);
        s
    }

    #[test]
    fn ensure_builds_what_is_missing_once_and_strip_restores_boxes() {
        let mut s = scene_with(DeviceClass::Protection);
        let mut lib = MeshLibrary::new();
        assert!(ensure(&mut lib, &s));
        assert!(!ensure(&mut lib, &s), "nothing left to build");
        let Shape::Part(k) = s.items[0].shape else {
            panic!("a part")
        };
        assert!(lib.get(k).is_some());
        let before = s.revision;
        strip(&mut s);
        assert_eq!(s.items[0].shape, Shape::Box);
        assert!(s.revision > before, "the renderer must re-upload");
    }

    #[test]
    fn a_maker_part_survives_strip() {
        let mut s = scene_with(DeviceClass::Generic);
        s.items[0].shape = Shape::Part(GeometryKey(42));
        strip(&mut s);
        assert_eq!(s.items[0].shape, Shape::Part(GeometryKey(42)));
    }

    fn strip_of(size: Vec3, runs: Vec<(f32, f32)>) -> (Scene, GeometryKey) {
        let mut scene = Scene::new(crate::scene::PlateFrame {
            width: 100.0,
            height: 100.0,
        });
        let k = add_pe_strip(&mut scene, size, runs).unwrap();
        (scene, k)
    }

    #[test]
    fn protective_earth_ribs_are_yellow_with_a_green_band_and_the_rest_plain() {
        // 8 ribs of 6 mm; the third and fourth are PE.
        let size = Vec3::new(48.0, 40.0, 40.0);
        let (_, k) = strip_of(size, vec![(0.25, 0.5)]);
        assert_eq!(k.0 >> 56, PE_TAG);
        let strip = PeStrip {
            size,
            runs: vec![(0.25, 0.5)],
        };
        let g = pe_geometry(&strip);
        let m = &g.lods[0];
        assert!(m.is_coloured());
        let count = |rgb: [u8; 3]| {
            m.colors
                .iter()
                .filter(|c| c[..3] == rgb && c[3] == 255)
                .count()
        };
        // Two PE ribs: 2 x (2 yellow body pieces + the top tier) and 2 green bands.
        assert_eq!(count(PE_GREEN), 2 * 24);
        assert_eq!(count(PE_YELLOW), 2 * 3 * 24);
        // Everything else keeps the device's colour.
        let own = m.colors.iter().filter(|c| c[3] == 0).count();
        assert_eq!(own, m.positions.len() - 2 * 4 * 24);
        // Same envelope as the plain strip, and the far level is a box.
        assert!((m.bounds.size() - size).abs().max_element() < 1e-3);
        assert_eq!(g.lods[1].triangles(), 12);
    }

    #[test]
    fn the_green_is_where_the_terminals_are_along_a_horizontal_and_a_vertical_strip() {
        let green_centres = |size: Vec3, runs: Vec<(f32, f32)>| -> Vec<Vec3> {
            let g = pe_geometry(&PeStrip { size, runs });
            let m = &g.lods[0];
            let mut c: Vec<Vec3> = Vec::new();
            for (p, col) in m.positions.iter().zip(&m.colors) {
                if col[..3] == PE_GREEN {
                    c.push(Vec3::from_array(*p));
                }
            }
            c
        };
        // First terminal of eight on a horizontal strip: the left end.
        let left = green_centres(Vec3::new(48.0, 20.0, 40.0), vec![(0.0, 0.125)]);
        assert!(!left.is_empty() && left.iter().all(|p| p.x < -24.0 + 6.0));
        // First terminal of a vertical strip is the top one.
        let top = green_centres(Vec3::new(20.0, 48.0, 40.0), vec![(0.0, 0.125)]);
        assert!(!top.is_empty() && top.iter().all(|p| p.y > 24.0 - 6.0));
    }

    #[test]
    fn a_pe_key_follows_size_and_runs_and_never_meets_a_family_key() {
        let a = pe_key(Vec3::new(30.0, 60.0, 50.0), &[(0.2, 0.6)]);
        assert_eq!(a, pe_key(Vec3::new(30.0, 60.0, 50.0), &[(0.2, 0.6)]));
        assert_ne!(a, pe_key(Vec3::new(30.0, 60.0, 50.0), &[(0.2, 0.8)]));
        assert_ne!(a, pe_key(Vec3::new(30.0, 60.5, 50.0), &[(0.2, 0.6)]));
        assert!(spec(a).is_none());
    }

    #[test]
    fn ensure_builds_the_pe_strip_and_strip_turns_it_back_into_a_box() {
        let (mut scene, k) = strip_of(Vec3::new(30.0, 60.0, 50.0), vec![(0.0, 1.0)]);
        scene.push(crate::scene::Item::new(
            crate::scene::ItemId::new(crate::scene::ItemKind::Device, 1),
            Shape::Part(k),
            crate::scene::Pose::IDENTITY,
            Vec3::new(30.0, 60.0, 50.0),
        ));
        let mut library = MeshLibrary::new();
        assert!(ensure(&mut library, &scene));
        assert!(library.get(k).unwrap().lods[0].is_coloured());
        assert!(!ensure(&mut library, &scene), "built once");
        strip(&mut scene);
        assert_eq!(scene.items[0].shape, Shape::Box);
    }

    #[test]
    fn no_run_or_a_size_the_shapes_cannot_handle_gives_no_pe_strip() {
        let mut scene = Scene::new(crate::scene::PlateFrame {
            width: 1.0,
            height: 1.0,
        });
        assert!(add_pe_strip(&mut scene, Vec3::new(30.0, 60.0, 50.0), vec![]).is_none());
        assert!(add_pe_strip(&mut scene, Vec3::new(1.0, 60.0, 50.0), vec![(0.0, 1.0)]).is_none());
    }
}
