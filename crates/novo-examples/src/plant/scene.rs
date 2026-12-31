//! 3D scene data for the training plants (T22): the scene a viewer draws for a plant state.
//!
//! Pure functions from a plant state to a [`novo_scene3d::scene::Scene`]: nothing here draws,
//! opens a window or reads a clock. A viewer calls them every frame with the live plant and the
//! signals the PLC reads and writes, so what is on screen is always the plant the PLC is wired to.
//! Every sensor and actuator item carries a label with its name, its PLC address and its state,
//! and is tinted lit or dark by the same boolean that goes to (or comes from) the channel, so the
//! picture and the signal cannot disagree.
//!
//! World units are millimetres, as in the cabinet scene: x along the conveyor, y across it, z up.
//! The scenes are built from boxes and from the few cylinders in [`library`]; the viewer passes
//! that library to the renderer once.
//!
//! The generic scenes here are for PLC training (sorting conveyor, tank and pump, sliding door);
//! the full packaging and bottling scenes belong to the conveyor kit and reuse these helpers.

use std::sync::Arc;

use glam::Vec3;
use novo_scene3d::math::Aabb;
use novo_scene3d::mesh::{GeometryKey, MeshData, MeshLibrary, PartGeometry};
use novo_scene3d::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Scene, Shape};

use super::actuator::{Motor, Valve};
use super::flow::Line;
use super::process::Tank;

/// Item id ranges per kind of thing, so a click maps back to the plant part.
pub mod raw {
    pub const BELT: u64 = 100;
    pub const CLEAT: u64 = 150;
    pub const FRAME: u64 = 700;
    pub const STOPPER: u64 = 200;
    pub const BEAM: u64 = 300;
    pub const EYE: u64 = 310;
    pub const DIVERTER: u64 = 400;
    pub const BIN: u64 = 420;
    pub const MOTOR: u64 = 450;
    pub const PRODUCT: u64 = 10_000;
    pub const TANK: u64 = 500;
    pub const WATER: u64 = 501;
    pub const PUMP: u64 = 502;
    pub const PUMP_MOTOR: u64 = 504;
    pub const PUMP_BASE: u64 = 505;
    pub const STAND: u64 = 530;
    pub const TANK_POST: u64 = 540;
    pub const VALVE: u64 = 503;
    pub const PIPE: u64 = 510;
    pub const SWITCH_LOW: u64 = 520;
    pub const SWITCH_HIGH: u64 = 521;
    pub const TRANSMITTER: u64 = 522;
    pub const DOOR: u64 = 600;
    pub const DOOR_FRAME: u64 = 650;
    pub const SWITCH: u64 = 610;
    pub const BARRIER: u64 = 620;
    pub const PERSON: u64 = 630;
    pub const DRIVE: u64 = 640;
}

/// Colours (RGB). Lit is bright green (or red for a beam that is blocked), off is dark.
pub mod colour {
    pub const BELT_RUN: [u8; 3] = [58, 72, 92];
    pub const BELT_STOP: [u8; 3] = [72, 74, 80];
    pub const CLEAT: [u8; 3] = [100, 118, 142];
    pub const STEEL: [u8; 3] = [140, 146, 156];
    pub const STEEL_DARK: [u8; 3] = [92, 96, 106];
    pub const SHORT_PRODUCT: [u8; 3] = [226, 160, 70];
    pub const LONG_PRODUCT: [u8; 3] = [64, 168, 184];
    pub const BEAM_CLEAR: [u8; 3] = [60, 190, 100];
    pub const BEAM_BLOCKED: [u8; 3] = [232, 70, 60];
    pub const LIT: [u8; 3] = [70, 210, 110];
    pub const DARK: [u8; 3] = [70, 78, 74];
    pub const PUSH_OUT: [u8; 3] = [236, 170, 50];
    pub const PUSH_HOME: [u8; 3] = [150, 120, 60];
    pub const BIN: [u8; 3] = [120, 98, 76];
    pub const WATER: [u8; 3] = [20, 110, 230];
    pub const GLASS: [u8; 3] = [215, 222, 228];
    pub const PIPE_IDLE: [u8; 3] = [118, 122, 130];
    pub const PIPE_FLOW: [u8; 3] = [76, 150, 230];
    pub const VALVE_OPEN: [u8; 3] = [70, 210, 110];
    pub const VALVE_CLOSED: [u8; 3] = [232, 70, 60];
    pub const DOOR: [u8; 3] = [150, 190, 214];
    pub const WALL: [u8; 3] = [168, 160, 150];
    pub const PERSON: [u8; 3] = [236, 130, 90];
}

const KEY_DRUM: GeometryKey = GeometryKey(0x504c_4301);
const KEY_PUMP_BODY: GeometryKey = GeometryKey(0x504c_4302);
const KEY_PUMP_MOTOR: GeometryKey = GeometryKey(0x504c_4303);

const DRUM_R: f32 = 60.0;
const PUMP_BODY_R: f32 = 110.0;
const PUMP_BODY_LEN: f32 = 170.0;
const PUMP_MOTOR_R: f32 = 85.0;
const PUMP_MOTOR_LEN: f32 = 280.0;
/// Belt width is fixed so the drum mesh has one size.
const BELT_W: f32 = 500.0;

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
    /// Standing cylinders (no scene uses one yet; the mesh generator is tested for it).
    #[allow(dead_code)]
    Z,
}

/// A cylinder in the item's local frame (see the note in `point`): axis X along the belt, Y across
/// it, Z standing. `len` is along the axis.
fn cylinder_mesh(axis: Axis, r: f32, len: f32) -> MeshData {
    const N: usize = 28;
    let point = |theta: f32, t: f32| -> ([f32; 3], [f32; 3]) {
        let (s, c) = theta.sin_cos();
        match axis {
            // The item frame is the viewer's: x across, y up (centred), z out from 0. An axis
            // name is the plant's: X along the belt, Y across it (the item's z), Z up (its y).
            Axis::X => ([t * len - len / 2.0, r * s, r + r * c], [0.0, s, c]),
            Axis::Y => ([r * c, r * s, t * len], [c, s, 0.0]),
            Axis::Z => ([r * c, t * len - len / 2.0, r + r * s], [c, 0.0, s]),
        }
    };
    let cap_normal = |t: f32| -> [f32; 3] {
        let sign = if t > 0.5 { 1.0 } else { -1.0 };
        match axis {
            Axis::X => [sign, 0.0, 0.0],
            Axis::Y => [0.0, 0.0, sign],
            Axis::Z => [0.0, sign, 0.0],
        }
    };
    let mut m = MeshData {
        positions: Vec::new(),
        normals: Vec::new(),
        indices: Vec::new(),
        edges: Vec::new(),
        bounds: Aabb::EMPTY,
        colors: Vec::new(),
    };
    // Side: two rings, smooth normals.
    for ring in 0..2 {
        for i in 0..N {
            let theta = std::f32::consts::TAU * i as f32 / N as f32;
            let (p, n) = point(theta, ring as f32);
            m.positions.push(p);
            m.normals.push(n);
        }
    }
    let mut tris: Vec<[u32; 3]> = Vec::new();
    for i in 0..N as u32 {
        let j = (i + 1) % N as u32;
        let (a, b, c, d) = (i, j, N as u32 + j, N as u32 + i);
        tris.push([a, b, c]);
        tris.push([a, c, d]);
    }
    // Caps: a centre vertex and a flat ring each.
    for end in 0..2 {
        let t = end as f32;
        let (centre, _) = point(0.0, t);
        let centre = match axis {
            Axis::X => [centre[0], 0.0, r],
            Axis::Y => [0.0, 0.0, centre[2]],
            Axis::Z => [0.0, centre[1], r],
        };
        let base = m.positions.len() as u32;
        m.positions.push(centre);
        m.normals.push(cap_normal(t));
        for i in 0..N {
            let theta = std::f32::consts::TAU * i as f32 / N as f32;
            let (p, _) = point(theta, t);
            m.positions.push(p);
            m.normals.push(cap_normal(t));
        }
        for i in 0..N as u32 {
            let j = (i + 1) % N as u32;
            tris.push([base, base + 1 + i, base + 1 + j]);
        }
    }
    // Wind every triangle so its face looks along its vertex normal.
    for t in &mut tris {
        let p = |k: u32| Vec3::from(m.positions[k as usize]);
        let face = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
        let normal = Vec3::from(m.normals[t[0] as usize]);
        if face.dot(normal) < 0.0 {
            t.swap(1, 2);
        }
        m.indices.extend_from_slice(t);
    }
    for ring in 0..2u32 {
        for i in 0..N as u32 {
            m.edges
                .push([ring * N as u32 + i, ring * N as u32 + (i + 1) % N as u32]);
        }
    }
    let mut b = Aabb::EMPTY;
    for p in &m.positions {
        b.extend(Vec3::from(*p));
    }
    m.bounds = b;
    m
}

/// The cylinders the scenes use (belt drums, pump and motor). Build once, pass to the viewer.
pub fn library() -> MeshLibrary {
    let mut lib = MeshLibrary::new();
    let part = |mesh: MeshData| PartGeometry { lods: vec![mesh] };
    lib.insert(
        KEY_DRUM,
        part(cylinder_mesh(Axis::Y, DRUM_R, BELT_W + 40.0)),
    );
    lib.insert(
        KEY_PUMP_BODY,
        part(cylinder_mesh(Axis::Y, PUMP_BODY_R, PUMP_BODY_LEN)),
    );
    lib.insert(
        KEY_PUMP_MOTOR,
        part(cylinder_mesh(Axis::X, PUMP_MOTOR_R, PUMP_MOTOR_LEN)),
    );
    lib
}

/// `library()` shared, for the viewer.
pub fn shared_library() -> Arc<MeshLibrary> {
    Arc::new(library())
}

pub(super) struct Builder {
    pub(super) scene: Scene,
}

impl Builder {
    pub(super) fn new(width_mm: f32, height_mm: f32) -> Self {
        Self {
            scene: Scene::new(PlateFrame {
                width: width_mm,
                height: height_mm,
            }),
        }
    }

    /// A box in plant coordinates: centre x and y, bottom z (up), then the size (along, across, up). Scenes that think in
    /// near edges use `nbx`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bx(
        &mut self,
        kind: ItemKind,
        raw: u64,
        c: (f32, f32, f32),
        size: (f32, f32, f32),
        tint: [u8; 3],
        label: Option<String>,
    ) -> &mut Item {
        self.item(kind, raw, Shape::Box, c, size, tint, label)
    }

    /// A box by its NEAR edge in y: the box runs from `y` to `y + size.1` (plant y across, away from the viewer).
    /// `bx` takes the centre, so this is the same box with `y` moved by half its depth.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn nbx(
        &mut self,
        kind: ItemKind,
        raw: u64,
        c: (f32, f32, f32),
        size: (f32, f32, f32),
        tint: [u8; 3],
        label: Option<String>,
    ) -> &mut Item {
        self.bx(kind, raw, (c.0, c.1 + size.1 / 2.0, c.2), size, tint, label)
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &mut self,
        kind: ItemKind,
        raw: u64,
        shape: Shape,
        c: (f32, f32, f32),
        size: (f32, f32, f32),
        tint: [u8; 3],
        label: Option<String>,
    ) -> &mut Item {
        // The plant is designed x along, y across, z up; the scene is y up with z out of the
        // plate (and an item's local box is centred in x and y, running 0..size in z).
        let mut it = Item::new(
            ItemId::new(kind, raw),
            shape,
            Pose::at(Vec3::new(c.0, c.2 + size.2 / 2.0, -c.1 - size.1 / 2.0)),
            Vec3::new(size.0, size.2, size.1),
        );
        it.tint = Some(tint);
        it.label = label.map(|l| Arc::from(l.as_str()));
        self.scene.push(it);
        self.scene.items.last_mut().expect("just pushed")
    }
}

/// Raw ids of the items that touch no other item (within `tol_mm`): a part that floats or stands loose.
#[cfg(test)]
pub(super) fn loose_items(scene: &Scene, tol_mm: f32) -> Vec<u64> {
    let boxes: Vec<_> = scene
        .items
        .iter()
        .map(|i| (i.id.raw, scene.world_bounds(i)))
        .collect();
    boxes
        .iter()
        .filter(|(id, a)| {
            // Standing on the floor (scene y up, the floor at 0) is support enough.
            a.min.y > tol_mm
                && !boxes.iter().any(|(other, b)| {
                    other != id
                        && a.min.x <= b.max.x + tol_mm
                        && b.min.x <= a.max.x + tol_mm
                        && a.min.y <= b.max.y + tol_mm
                        && b.min.y <= a.max.y + tol_mm
                        && a.min.z <= b.max.z + tol_mm
                        && b.min.z <= a.max.z + tol_mm
                })
        })
        .map(|(id, _)| *id)
        .collect()
}

/// The label of a signal item: what it is, where it is wired and what it says now.
pub(super) fn signal_label(name: &str, address: &str, state: &str) -> String {
    format!("{name} {address} {state}")
}

pub(super) fn on_off(on: bool) -> &'static str {
    if on { "ON" } else { "off" }
}

pub(super) fn lit(on: bool) -> [u8; 3] {
    if on { colour::LIT } else { colour::DARK }
}

/// Belt geometry of a conveyor scene.
#[derive(Clone, Copy, Debug)]
pub struct BeltGeometry {
    /// Height of the belt surface above the floor, mm.
    pub top_mm: f32,
}

impl Default for BeltGeometry {
    fn default() -> Self {
        Self { top_mm: 700.0 }
    }
}

/// The signals of the sorting conveyor, as the PLC reads and writes them.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConveyorSignals {
    /// Photo-eye input as the PLC reads it (after sensor faults).
    pub eye: bool,
    /// Belt motor output.
    pub motor: bool,
    /// Pusher output.
    pub pusher: bool,
}

/// Addresses shown on the labels of the sorting conveyor.
pub const EYE_ADDRESS: &str = "%IX0.0";
pub const MOTOR_ADDRESS: &str = "%QX0.0";
pub const PUSHER_ADDRESS: &str = "%QX0.1";

/// One conveyor with its products, stoppers, diverters and beam sensor at `eye_x_m`.
///
/// The belt carries moving cleats (so a running belt looks different from a stopped one), side
/// rails, legs and end drums. Short products are orange and low, long ones teal and tall. The
/// pusher is a housing with a rod that reaches across as it moves, and what it pushes off collects
/// in the bin on the far side: one box per product, up to a dozen.
pub fn conveyor_scene(line: &Line, eye_x_m: f64, sig: ConveyorSignals, geo: BeltGeometry) -> Scene {
    let length = (line.length_m() * 1000.0) as f32;
    let top = geo.top_mm;
    let w = BELT_W;
    let mut b = Builder::new(length, top + 400.0);
    let side = w / 2.0 + 25.0;
    for (i, sec) in line.sections.iter().enumerate() {
        let len = ((sec.end_m - sec.start_m) * 1000.0) as f32;
        let x0 = (sec.start_m * 1000.0) as f32;
        let tint = if sec.speed_m_s > 0.0 {
            colour::BELT_RUN
        } else {
            colour::BELT_STOP
        };
        b.bx(
            ItemKind::Other,
            raw::BELT + i as u64,
            (x0 + len / 2.0, 0.0, top - 30.0),
            (len, w, 30.0),
            tint,
            None,
        );
        // Cleats every 600 mm, carried along by the belt.
        let pitch = 600.0;
        let phase = ((sec.travelled_m * 1000.0) as f32).rem_euclid(pitch);
        let mut x = phase;
        let mut k = 0;
        while x < len {
            b.bx(
                ItemKind::Other,
                raw::CLEAT + (i as u64) * 40 + k,
                (x0 + x + 10.0, 0.0, top),
                (20.0, w - 30.0, 6.0),
                colour::CLEAT,
                None,
            );
            x += pitch;
            k += 1;
        }
    }
    // Frame: side rails and legs.
    for (n, y) in [-side, side].into_iter().enumerate() {
        b.bx(
            ItemKind::Other,
            raw::FRAME + n as u64,
            (length / 2.0, y, top - 140.0),
            (length, 50.0, 170.0),
            colour::STEEL,
            None,
        );
    }
    let legs = (length / 1500.0).ceil() as u32 + 1;
    for i in 0..legs {
        let x = 150.0 + (length - 300.0) * i as f32 / (legs - 1).max(1) as f32;
        for (n, y) in [-side, side].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                raw::FRAME + 10 + u64::from(i) * 2 + n as u64,
                (x, y, 0.0),
                (60.0, 50.0, top - 140.0),
                colour::STEEL_DARK,
                None,
            );
        }
    }
    // End drums.
    for (n, x) in [0.0, length].into_iter().enumerate() {
        b.item(
            ItemKind::Other,
            raw::FRAME + 60 + n as u64,
            Shape::Part(KEY_DRUM),
            (x, 0.0, top - 30.0 - 2.0 * DRUM_R + 20.0),
            (2.0 * DRUM_R, w + 40.0, 2.0 * DRUM_R),
            colour::STEEL,
            None,
        );
    }
    // Drive motor at the head end, behind the drum.
    b.bx(
        ItemKind::Device,
        raw::MOTOR,
        (length + 260.0, 0.0, top - 330.0),
        (300.0, 220.0, 220.0),
        lit(sig.motor),
        Some(signal_label("M1 belt", MOTOR_ADDRESS, on_off(sig.motor))),
    );
    // Stoppers.
    for (i, st) in line.stoppers.iter().enumerate() {
        let up = if st.extended { 90.0 } else { 0.0 };
        b.bx(
            ItemKind::Device,
            raw::STOPPER + i as u64,
            ((st.x_m * 1000.0) as f32 + 20.0, 0.0, top - 120.0 + up),
            (20.0, w * 0.5, 100.0),
            if st.extended {
                colour::PUSH_OUT
            } else {
                colour::PUSH_HOME
            },
            Some(format!(
                "Stopper {} {}",
                i + 1,
                if st.extended { "up" } else { "down" }
            )),
        );
    }
    // Photo-eye: emitter and reflector on posts at the sides, the beam across the belt.
    let ex = (eye_x_m * 1000.0) as f32;
    let beam_z = top + 140.0;
    let post_y = w / 2.0 + 120.0;
    b.bx(
        ItemKind::Device,
        raw::EYE,
        (ex, -post_y, beam_z - 50.0),
        (110.0, 110.0, 110.0),
        lit(sig.eye),
        Some(signal_label(
            "B1 photo-eye",
            EYE_ADDRESS,
            if sig.eye { "BLOCKED" } else { "clear" },
        )),
    );
    b.bx(
        ItemKind::Other,
        raw::EYE + 1,
        (ex, -post_y, 0.0),
        (30.0, 30.0, beam_z - 30.0),
        colour::STEEL_DARK,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::EYE + 2,
        (ex, post_y, beam_z - 30.0),
        (70.0, 70.0, 70.0),
        [230, 230, 235],
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::EYE + 3,
        (ex, post_y, 0.0),
        (30.0, 30.0, beam_z - 30.0),
        colour::STEEL_DARK,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::BEAM,
        (ex, 0.0, beam_z),
        (10.0, 2.0 * post_y - 70.0, 10.0),
        if sig.eye {
            colour::BEAM_BLOCKED
        } else {
            colour::BEAM_CLEAR
        },
        None,
    );
    // Pushers: housing on the near side, rod and plate reaching across, bin on the far side.
    for (i, d) in line.diverters.iter().enumerate() {
        let x = (d.x_m * 1000.0) as f32;
        let home_y = -(w / 2.0 + 70.0);
        let reach = d.extension as f32 * (w * 0.75);
        b.bx(
            ItemKind::Device,
            raw::DIVERTER + i as u64 * 4,
            (x, home_y - 90.0, top - 90.0),
            (140.0, 160.0, 150.0),
            if sig.pusher {
                colour::PUSH_OUT
            } else {
                colour::PUSH_HOME
            },
            Some(signal_label(
                "Y1 pusher",
                PUSHER_ADDRESS,
                on_off(sig.pusher),
            )),
        );
        if reach > 1.0 {
            b.bx(
                ItemKind::Other,
                raw::DIVERTER + i as u64 * 4 + 1,
                (x, home_y + reach / 2.0, top + 30.0),
                (30.0, reach, 30.0),
                colour::STEEL,
                None,
            );
            b.bx(
                ItemKind::Other,
                raw::DIVERTER + i as u64 * 4 + 2,
                (x, home_y + reach, top),
                (24.0, 40.0, 100.0),
                colour::PUSH_OUT,
                None,
            );
        }
        // The bin: floor and three walls, open towards the belt.
        let bin_y = w / 2.0 + 330.0;
        let (bw, bd) = (500.0, 420.0);
        let floor_z = top - 330.0;
        b.bx(
            ItemKind::Other,
            raw::BIN + i as u64 * 8,
            (x, bin_y, floor_z),
            (bw, bd, 20.0),
            colour::BIN,
            None,
        );
        b.bx(
            ItemKind::Other,
            raw::BIN + i as u64 * 8 + 1,
            (x, bin_y + bd / 2.0, floor_z),
            (bw, 20.0, 280.0),
            colour::BIN,
            None,
        );
        b.bx(
            ItemKind::Other,
            raw::BIN + i as u64 * 8 + 2,
            (x - bw / 2.0, bin_y, floor_z),
            (20.0, bd, 280.0),
            colour::BIN,
            None,
        );
        b.bx(
            ItemKind::Other,
            raw::BIN + i as u64 * 8 + 3,
            (x + bw / 2.0, bin_y, floor_z),
            (20.0, bd, 280.0),
            colour::BIN,
            None,
        );
        // What has been pushed off, one box each, in rows of four.
        for n in 0..d.diverted.min(12) {
            let (col, row) = ((n % 4) as f32, (n / 4) as f32);
            b.bx(
                ItemKind::Other,
                raw::BIN + 100 + u64::from(n),
                (
                    x - 150.0 + col * 100.0,
                    bin_y - 110.0 + row * 110.0,
                    floor_z + 20.0,
                ),
                (80.0, 90.0, 120.0),
                colour::LONG_PRODUCT,
                None,
            );
        }
    }
    // Products: short ones orange and low, long ones teal and tall.
    for p in line.products() {
        let long = p.length_m > 0.3;
        b.bx(
            ItemKind::Other,
            raw::PRODUCT + u64::from(p.id),
            ((p.centre_m() * 1000.0) as f32, 0.0, top),
            (
                (p.length_m * 1000.0) as f32,
                if long { w * 0.7 } else { w * 0.5 },
                if long { 220.0 } else { 120.0 },
            ),
            if long {
                colour::LONG_PRODUCT
            } else {
                colour::SHORT_PRODUCT
            },
            None,
        );
    }
    b.scene
}

/// The signals of the tank station.
#[derive(Clone, Copy, Debug, Default)]
pub struct TankSignals {
    /// Low-level switch input (on while the level is above it).
    pub low: bool,
    /// High-level switch input.
    pub high: bool,
    pub pump: bool,
    pub outlet: bool,
}

pub const LOW_ADDRESS: &str = "%IX0.0";
pub const HIGH_ADDRESS: &str = "%IX0.1";
pub const LEVEL_ADDRESS: &str = "%IW64";
pub const PUMP_ADDRESS: &str = "%QX0.0";
pub const OUTLET_ADDRESS: &str = "%QX0.1";

/// A tank with a fill pump, a fill pipe, an outlet pipe with a valve, two level switches and a
/// level transmitter. The tank is drawn square with the true floor area; the water is a box as
/// high as the level.
pub fn tank_scene(tank: &Tank, pump: &Motor, outlet: &Valve, sig: TankSignals) -> Scene {
    let side = (tank.area_m2.sqrt() * 1000.0) as f32;
    let height = (tank.height_m * 1000.0) as f32;
    let base = 300.0;
    let mut b = Builder::new(side * 3.0, height + base);
    // Stand: four legs.
    for (n, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        b.bx(
            ItemKind::Other,
            raw::STAND + n as u64,
            (sx * (side / 2.0 - 40.0), sy * (side / 2.0 - 40.0), 0.0),
            (70.0, 70.0, base),
            colour::STEEL_DARK,
            None,
        );
    }
    // Water first, so the glass (translucent) draws over it.
    let level = (tank.level_m() * 1000.0) as f32;
    if level > 1.0 {
        b.bx(
            ItemKind::Other,
            raw::WATER,
            (0.0, 0.0, base + 10.0),
            (side - 30.0, side - 30.0, level),
            colour::WATER,
            None,
        );
    }
    // The tank wall is drawn as a rim and four corner posts, so the water stays visible.
    for (n, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        b.bx(
            ItemKind::Other,
            raw::TANK_POST + n as u64,
            (sx * (side / 2.0 - 15.0), sy * (side / 2.0 - 15.0), base),
            (30.0, 30.0, height),
            colour::GLASS,
            None,
        );
    }
    b.bx(
        ItemKind::Device,
        raw::TANK,
        (0.0, 0.0, base + height - 40.0),
        (side, side, 40.0),
        colour::GLASS,
        Some(format!("Tank {:.2} m", tank.level_m())),
    );
    // Level switches on the +x wall and the transmitter on top.
    let low_z = base + 0.2 * height;
    let high_z = base + 0.8 * height;
    b.bx(
        ItemKind::Device,
        raw::SWITCH_LOW,
        (side / 2.0 + 50.0, -side / 4.0, low_z),
        (100.0, 110.0, 70.0),
        lit(sig.low),
        Some(signal_label(
            "S1 low level",
            LOW_ADDRESS,
            if sig.low {
                "level above"
            } else {
                "level below"
            },
        )),
    );
    b.bx(
        ItemKind::Device,
        raw::SWITCH_HIGH,
        (side / 2.0 + 50.0, -side / 4.0, high_z),
        (100.0, 110.0, 70.0),
        lit(sig.high),
        Some(signal_label(
            "S2 high level",
            HIGH_ADDRESS,
            if sig.high { "FULL" } else { "not full" },
        )),
    );
    b.bx(
        ItemKind::Device,
        raw::TRANSMITTER,
        (-side / 4.0, side / 4.0, base + height),
        (110.0, 110.0, 180.0),
        colour::LIT,
        Some(signal_label(
            "LT level",
            LEVEL_ADDRESS,
            &format!("{:.2} m", tank.level_m()),
        )),
    );
    // Pump to the left of the tank: body, motor, base plate.
    let px = -side / 2.0 - 800.0;
    b.bx(
        ItemKind::Other,
        raw::PUMP_BASE,
        (px + 60.0, 0.0, 0.0),
        (620.0, 300.0, 40.0),
        colour::STEEL_DARK,
        None,
    );
    b.item(
        ItemKind::Device,
        raw::PUMP,
        Shape::Part(KEY_PUMP_BODY),
        (px + 250.0, 0.0, 40.0),
        (2.0 * PUMP_BODY_R, PUMP_BODY_LEN, 2.0 * PUMP_BODY_R),
        lit(pump.is_running()),
        Some(signal_label("M1 pump", PUMP_ADDRESS, on_off(sig.pump))),
    );
    b.item(
        ItemKind::Other,
        raw::PUMP_MOTOR,
        Shape::Part(KEY_PUMP_MOTOR),
        (px - 10.0, 0.0, 50.0),
        (PUMP_MOTOR_LEN, 2.0 * PUMP_MOTOR_R, 2.0 * PUMP_MOTOR_R),
        colour::STEEL,
        None,
    );
    // Fill pipe: up from the pump, across and into the tank wall.
    let flow = if pump.speed() > 0.05 {
        colour::PIPE_FLOW
    } else {
        colour::PIPE_IDLE
    };
    let pipe_z = base + 0.5 * height + 600.0;
    let pipe_z = pipe_z.min(base + height - 150.0);
    b.bx(
        ItemKind::Other,
        raw::PIPE,
        (px + 250.0, 0.0, 150.0),
        (60.0, 60.0, pipe_z - 150.0),
        flow,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::PIPE + 1,
        ((px + 250.0 - side / 2.0) / 2.0, 0.0, pipe_z),
        (-(px + 250.0) - side / 2.0 + 60.0, 60.0, 60.0),
        flow,
        None,
    );
    // Outlet pipe with the valve, on the +x side near the floor of the tank.
    let out_z = base + 80.0;
    let water = if outlet.opening() > 0.05 && tank.level_m() > 0.01 {
        colour::PIPE_FLOW
    } else {
        colour::PIPE_IDLE
    };
    b.bx(
        ItemKind::Other,
        raw::PIPE + 2,
        (side / 2.0 + 450.0, side / 4.0, out_z),
        (900.0, 60.0, 60.0),
        water,
        None,
    );
    b.bx(
        ItemKind::Device,
        raw::VALVE,
        (side / 2.0 + 200.0, side / 4.0, out_z - 40.0),
        (140.0, 140.0, 140.0),
        if outlet.is_open() {
            colour::VALVE_OPEN
        } else if outlet.is_closed() {
            colour::VALVE_CLOSED
        } else {
            [236, 170, 50]
        },
        Some(signal_label(
            "Y1 outlet valve",
            OUTLET_ADDRESS,
            if sig.outlet { "OPEN" } else { "closed" },
        )),
    );
    b.scene
}

/// The signals of the sliding door.
#[derive(Clone, Copy, Debug, Default)]
pub struct DoorSignals {
    pub closed: bool,
    pub open: bool,
    /// Light barrier input: blocked = a person in the way.
    pub barrier: bool,
    /// Drive output: open command.
    pub drive: bool,
}

pub const CLOSED_ADDRESS: &str = "%IX0.0";
pub const OPEN_ADDRESS: &str = "%IX0.1";
pub const BARRIER_ADDRESS: &str = "%IX0.3";
pub const DRIVE_ADDRESS: &str = "%QX0.0";

/// A sliding door: leaf on a top rail beside a wall, two end switches on the header, the drive
/// motor, a light barrier across the opening and, when the barrier is blocked, a person standing
/// in it. `position` is `0.0` closed to `1.0` open, `travel_mm` how far the leaf slides.
pub fn door_scene(position: f64, travel_mm: f32, sig: DoorSignals) -> Scene {
    let leaf_w = 1200.0_f32;
    let half = leaf_w / 2.0;
    let wall_h = 2400.0;
    let mut b = Builder::new(leaf_w + travel_mm + 2000.0, wall_h);
    // Wall left of the opening and wall right of it (the leaf slides in front of the right one).
    b.bx(
        ItemKind::Other,
        raw::DOOR_FRAME,
        (-half - 700.0, 0.0, 0.0),
        (1400.0, 120.0, wall_h),
        colour::WALL,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::DOOR_FRAME + 1,
        (half + (travel_mm + 400.0) / 2.0, 0.0, 0.0),
        (travel_mm + 400.0, 120.0, wall_h),
        colour::WALL,
        None,
    );
    // Header over the opening, top rail, floor guide.
    b.bx(
        ItemKind::Other,
        raw::DOOR_FRAME + 2,
        (0.0, 0.0, 2150.0),
        (leaf_w, 120.0, wall_h - 2150.0),
        colour::WALL,
        None,
    );
    let rail_len = leaf_w + travel_mm + 200.0;
    b.bx(
        ItemKind::Other,
        raw::DOOR_FRAME + 3,
        (-half - 100.0 + rail_len / 2.0, 100.0, 2110.0),
        (rail_len, 40.0, 40.0),
        colour::STEEL,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::DOOR_FRAME + 4,
        (-half - 100.0 + rail_len / 2.0, 100.0, 0.0),
        (rail_len, 30.0, 15.0),
        colour::STEEL_DARK,
        None,
    );
    // The leaf: a glass panel with a frame, sliding in +x.
    let lx = position as f32 * travel_mm;
    let leaf = b.bx(
        ItemKind::Door,
        raw::DOOR,
        (lx, 100.0, 30.0),
        (leaf_w, 30.0, 2080.0),
        colour::DOOR,
        None,
    );
    leaf.translucent = true;
    b.bx(
        ItemKind::Other,
        raw::DOOR + 1,
        (lx - half + 25.0, 100.0, 30.0),
        (50.0, 40.0, 2080.0),
        colour::STEEL,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::DOOR + 2,
        (lx + half - 25.0, 100.0, 30.0),
        (50.0, 40.0, 2080.0),
        colour::STEEL,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::DOOR + 3,
        (lx, 100.0, 2060.0),
        (leaf_w, 40.0, 50.0),
        colour::STEEL,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::DOOR + 4,
        (lx, 100.0, 30.0),
        (leaf_w, 40.0, 50.0),
        colour::STEEL,
        None,
    );
    // End switches on the header side, where the leaf's left edge ends up closed and open.
    b.bx(
        ItemKind::Device,
        raw::SWITCH,
        (-half - 40.0, -90.0, 2250.0),
        (70.0, 60.0, 70.0),
        lit(sig.closed),
        Some(signal_label(
            "B1 closed",
            CLOSED_ADDRESS,
            if sig.closed { "ON" } else { "off" },
        )),
    );
    b.bx(
        ItemKind::Device,
        raw::SWITCH + 1,
        (-half + travel_mm + 40.0, -90.0, 2250.0),
        (70.0, 60.0, 70.0),
        lit(sig.open),
        Some(signal_label(
            "B2 open",
            OPEN_ADDRESS,
            if sig.open { "ON" } else { "off" },
        )),
    );
    // Drive motor above the right wall.
    b.bx(
        ItemKind::Device,
        raw::DRIVE,
        (half + travel_mm + 100.0, 60.0, 2200.0),
        (360.0, 160.0, 160.0),
        lit(sig.drive),
        Some(signal_label(
            "M1 door drive",
            DRIVE_ADDRESS,
            if sig.drive { "OPENING" } else { "closing" },
        )),
    );
    // Light barrier across the opening, 300 mm in front of the door.
    let bar_y = -300.0;
    b.bx(
        ItemKind::Device,
        raw::BARRIER,
        (-half - 70.0, bar_y, 800.0),
        (50.0, 50.0, 90.0),
        lit(sig.barrier),
        Some(signal_label(
            "B3 light barrier",
            BARRIER_ADDRESS,
            if sig.barrier { "BLOCKED" } else { "clear" },
        )),
    );
    b.bx(
        ItemKind::Other,
        raw::BARRIER + 1,
        (-half - 70.0, bar_y, 0.0),
        (30.0, 30.0, 800.0),
        colour::STEEL_DARK,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::BARRIER + 2,
        (half + 70.0, bar_y, 800.0),
        (50.0, 50.0, 90.0),
        [230, 230, 235],
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::BARRIER + 3,
        (half + 70.0, bar_y, 0.0),
        (30.0, 30.0, 800.0),
        colour::STEEL_DARK,
        None,
    );
    b.bx(
        ItemKind::Other,
        raw::BARRIER + 4,
        (0.0, bar_y, 840.0),
        (leaf_w + 100.0, 10.0, 10.0),
        if sig.barrier {
            colour::BEAM_BLOCKED
        } else {
            colour::BEAM_CLEAR
        },
        None,
    );
    if sig.barrier {
        b.bx(
            ItemKind::Other,
            raw::PERSON,
            (0.0, bar_y, 0.0),
            (320.0, 200.0, 1000.0),
            colour::PERSON,
            None,
        );
        b.bx(
            ItemKind::Other,
            raw::PERSON + 1,
            (0.0, bar_y, 1020.0),
            (200.0, 200.0, 220.0),
            colour::PERSON,
            None,
        );
    }
    b.scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::flow::{Diverter, End, Stopper};

    fn find(s: &Scene, raw: u64) -> &Item {
        s.items.iter().find(|i| i.id.raw == raw).expect("item")
    }

    fn has(s: &Scene, raw: u64) -> bool {
        s.items.iter().any(|i| i.id.raw == raw)
    }

    #[test]
    fn a_product_is_drawn_where_its_centre_is_and_looks_like_its_length() {
        // 0.2 m product after 4 s at 0.5 m/s: front 2.0 m, centre 1.9 m = 1900 mm; short = orange.
        let mut line = Line::new(&[10.0], End::Stop);
        line.sections[0].speed_m_s = 0.5;
        line.try_spawn(0.2, 1.0, 1, 0.0);
        for _ in 0..400 {
            line.step(0.01);
        }
        let s = conveyor_scene(
            &line,
            2.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        let p = find(&s, raw::PRODUCT + 1);
        assert!((p.pose.translation.x - 1900.0).abs() < 0.01);
        assert_eq!(p.size.x, 200.0);
        assert_eq!(
            p.pose.translation.y - p.size.y / 2.0,
            700.0,
            "stands on the belt surface"
        );
        assert_eq!(p.tint, Some(colour::SHORT_PRODUCT));
        // A long one is taller and teal.
        let mut line = Line::new(&[10.0], End::Stop);
        line.try_spawn(0.5, 2.0, 1, 0.0);
        let s = conveyor_scene(
            &line,
            2.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        let p = find(&s, raw::PRODUCT + 1);
        assert_eq!(p.tint, Some(colour::LONG_PRODUCT));
        assert!(p.size.y > 200.0, "long products are tall");
    }

    #[test]
    fn the_eye_and_its_beam_show_the_signal_not_the_product() {
        let line = Line::new(&[4.0], End::Stop);
        let s = conveyor_scene(
            &line,
            1.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        assert_eq!(find(&s, raw::BEAM).tint, Some(colour::BEAM_CLEAR));
        let sig = ConveyorSignals {
            eye: true,
            ..Default::default()
        };
        let s = conveyor_scene(&line, 1.0, sig, BeltGeometry::default());
        assert_eq!(find(&s, raw::BEAM).tint, Some(colour::BEAM_BLOCKED));
        let label = find(&s, raw::EYE).label.as_deref().unwrap();
        assert!(
            label.contains("%IX0.0") && label.contains("BLOCKED"),
            "{label}"
        );
    }

    #[test]
    fn cleats_move_with_the_belt_and_stop_with_it() {
        let mut line = Line::new(&[3.0], End::Stop);
        let cleat_x = |l: &Line| {
            let s = conveyor_scene(l, 1.0, ConveyorSignals::default(), BeltGeometry::default());
            find(&s, raw::CLEAT).pose.translation.x
        };
        let before = cleat_x(&line);
        line.step(1.0); // belt stopped: nothing moves
        assert_eq!(cleat_x(&line), before);
        line.sections[0].speed_m_s = 0.1;
        line.step(1.0); // 0.1 m = 100 mm
        assert!((cleat_x(&line) - before - 100.0).abs() < 0.01);
    }

    #[test]
    fn the_pusher_rod_reaches_across_while_the_pusher_is_out() {
        let mut line = Line::new(&[6.0], End::Sink);
        line.diverters.push(Diverter::new(4.0));
        let rod = |l: &Line| {
            let s = conveyor_scene(l, 2.0, ConveyorSignals::default(), BeltGeometry::default());
            s.items
                .iter()
                .find(|i| i.id.raw == raw::DIVERTER + 1)
                .map(|i| i.size.z)
        };
        assert_eq!(rod(&line), None, "home: no rod");
        line.diverters[0].active = true;
        line.step(0.15); // half way: 0.15 / 0.3
        let half = rod(&line).unwrap();
        line.step(0.3);
        let full = rod(&line).unwrap();
        assert!((full - 500.0 * 0.75).abs() < 0.01);
        assert!((half - full / 2.0).abs() < 0.01);
    }

    #[test]
    fn the_bin_fills_with_what_was_pushed_off() {
        let mut line = Line::new(&[6.0], End::Sink);
        line.diverters.push(Diverter::new(4.0));
        line.diverters[0].diverted = 3;
        let s = conveyor_scene(
            &line,
            2.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        let boxes = s
            .items
            .iter()
            .filter(|i| (raw::BIN + 100..raw::BIN + 112).contains(&i.id.raw))
            .count();
        assert_eq!(boxes, 3);
    }

    #[test]
    fn belt_and_stopper_show_their_state() {
        let mut line = Line::new(&[2.0, 2.0], End::Stop);
        line.sections[0].speed_m_s = 0.5;
        line.stoppers.push(Stopper {
            x_m: 3.0,
            extended: true,
        });
        let s = conveyor_scene(
            &line,
            1.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        assert_eq!(find(&s, raw::BELT).tint, Some(colour::BELT_RUN));
        assert_eq!(find(&s, raw::BELT + 1).tint, Some(colour::BELT_STOP));
        let up = find(&s, raw::STOPPER).pose.translation.y;
        line.stoppers[0].extended = false;
        let s = conveyor_scene(
            &line,
            1.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        assert!((up - find(&s, raw::STOPPER).pose.translation.y - 90.0).abs() < 1e-3);
    }

    #[test]
    fn two_belt_sections_tile_the_line() {
        let line = Line::new(&[2.0, 3.0], End::Stop);
        let s = conveyor_scene(
            &line,
            1.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        let a = find(&s, raw::BELT);
        let b = find(&s, raw::BELT + 1);
        assert_eq!(a.pose.translation.x, 1000.0);
        assert_eq!(b.pose.translation.x, 3500.0);
        assert_eq!(a.size.x + b.size.x, 5000.0);
    }

    #[test]
    fn motor_label_names_the_address_and_state() {
        let line = Line::new(&[3.0], End::Stop);
        let sig = ConveyorSignals {
            motor: true,
            ..Default::default()
        };
        let s = conveyor_scene(&line, 1.0, sig, BeltGeometry::default());
        let m = find(&s, raw::MOTOR);
        assert_eq!(m.tint, Some(colour::LIT));
        assert_eq!(m.label.as_deref(), Some("M1 belt %QX0.0 ON"));
    }

    #[test]
    fn no_item_with_a_label_is_a_product_or_belt() {
        // Labels sit on signal devices only, so one can never cover a product.
        let mut line = Line::new(&[6.0], End::Sink);
        line.sections[0].speed_m_s = 0.5;
        line.try_spawn(0.2, 1.0, 1, 0.0);
        line.step(0.5);
        let s = conveyor_scene(
            &line,
            2.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        for it in &s.items {
            if it.label.is_some() {
                assert_eq!(it.id.kind, ItemKind::Device, "{}", it.id.raw);
            }
        }
    }

    #[test]
    fn water_is_as_high_as_the_level() {
        // 4 m2 tank: side 2000 mm; level 0.75 m: 750 mm of water; none in an empty tank.
        let tank = Tank::new(4.0, 2.0, 0.0).with_level(0.75);
        let s = tank_scene(
            &tank,
            &Motor::new(1.0, 1.0),
            &Valve::new(1.0, 1.0),
            TankSignals::default(),
        );
        assert_eq!(find(&s, raw::WATER).size.y, 750.0);
        assert_eq!(find(&s, raw::TANK).size.x, 2000.0);
        let empty = Tank::new(4.0, 2.0, 0.0);
        let s = tank_scene(
            &empty,
            &Motor::new(1.0, 1.0),
            &Valve::new(1.0, 1.0),
            TankSignals::default(),
        );
        assert!(!has(&s, raw::WATER));
    }

    #[test]
    fn tank_signals_light_their_devices_and_labels_carry_addresses() {
        let tank = Tank::new(1.0, 2.0, 0.0).with_level(1.0);
        let mut pump = Motor::new(1.0, 1.0);
        let mut valve = Valve::new(1.0, 1.0);
        let off = tank_scene(&tank, &pump, &valve, TankSignals::default());
        assert_eq!(find(&off, raw::PUMP).tint, Some(colour::DARK));
        assert_eq!(find(&off, raw::VALVE).tint, Some(colour::VALVE_CLOSED));
        pump.step(0.5, true);
        valve.step(1.0, true);
        let sig = TankSignals {
            low: true,
            high: false,
            pump: true,
            outlet: true,
        };
        let on = tank_scene(&tank, &pump, &valve, sig);
        assert_eq!(find(&on, raw::PUMP).tint, Some(colour::LIT));
        assert_eq!(find(&on, raw::VALVE).tint, Some(colour::VALVE_OPEN));
        assert_eq!(find(&on, raw::SWITCH_LOW).tint, Some(colour::LIT));
        assert_eq!(find(&on, raw::SWITCH_HIGH).tint, Some(colour::DARK));
        for (r, addr) in [
            (raw::PUMP, "%QX0.0"),
            (raw::VALVE, "%QX0.1"),
            (raw::SWITCH_LOW, "%IX0.0"),
            (raw::SWITCH_HIGH, "%IX0.1"),
            (raw::TRANSMITTER, "%IW64"),
        ] {
            assert!(find(&on, r).label.as_deref().unwrap().contains(addr), "{r}");
        }
    }

    #[test]
    fn door_slides_by_position_times_travel_and_shows_its_signals() {
        let s = door_scene(0.5, 1000.0, DoorSignals::default());
        assert_eq!(find(&s, raw::DOOR).pose.translation.x, 500.0);
        let sig = DoorSignals {
            open: true,
            drive: true,
            ..Default::default()
        };
        let s = door_scene(1.0, 1000.0, sig);
        assert_eq!(find(&s, raw::DOOR).pose.translation.x, 1000.0);
        assert_eq!(find(&s, raw::SWITCH + 1).tint, Some(colour::LIT));
        assert_eq!(find(&s, raw::SWITCH).tint, Some(colour::DARK));
        assert_eq!(find(&s, raw::DRIVE).tint, Some(colour::LIT));
        assert!(
            find(&s, raw::SWITCH + 1)
                .label
                .as_deref()
                .unwrap()
                .contains("%IX0.1")
        );
    }

    #[test]
    fn a_person_stands_in_the_door_only_while_the_barrier_is_blocked() {
        let s = door_scene(0.0, 1000.0, DoorSignals::default());
        assert!(!has(&s, raw::PERSON));
        assert_eq!(find(&s, raw::BARRIER + 4).tint, Some(colour::BEAM_CLEAR));
        let sig = DoorSignals {
            barrier: true,
            ..Default::default()
        };
        let s = door_scene(0.0, 1000.0, sig);
        assert!(has(&s, raw::PERSON));
        assert_eq!(find(&s, raw::BARRIER + 4).tint, Some(colour::BEAM_BLOCKED));
    }

    #[test]
    fn scene_bounds_cover_the_belt() {
        let line = Line::new(&[3.0], End::Stop);
        let s = conveyor_scene(
            &line,
            1.0,
            ConveyorSignals::default(),
            BeltGeometry::default(),
        );
        let b = s.bounds();
        assert!(b.min.x <= 1.0 && b.max.x >= 3000.0 - 1.0);
    }

    #[test]
    fn cylinder_meshes_are_closed_and_wound_outwards() {
        for (axis, r, len) in [
            (Axis::X, 85.0, 280.0),
            (Axis::Y, 60.0, 540.0),
            (Axis::Z, 100.0, 500.0),
        ] {
            let m = cylinder_mesh(axis, r, len);
            assert_eq!(m.indices.len() % 3, 0);
            assert!(m.indices.iter().all(|i| (*i as usize) < m.positions.len()));
            // Every triangle faces the way its vertex normal points.
            for t in m.indices.chunks(3) {
                let p = |k: u32| Vec3::from(m.positions[k as usize]);
                let face = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
                assert!(face.dot(Vec3::from(m.normals[t[0] as usize])) > 0.0);
            }
            // Bounds: diameter across, `len` along the axis, resting on z = 0 for X and Y.
            let size = m.bounds.max - m.bounds.min;
            let (across, along) = (2.0 * r, len);
            let expect = match axis {
                Axis::X => Vec3::new(along, across, across),
                Axis::Y => Vec3::new(across, across, along),
                Axis::Z => Vec3::new(across, along, across),
            };
            assert!(
                (size - expect).abs().max_element() < 1.0,
                "{size:?} vs {expect:?}"
            );
        }
    }

    #[test]
    fn the_library_holds_the_three_cylinders() {
        assert_eq!(library().len(), 3);
    }

    #[test]
    fn every_item_of_every_scene_has_its_own_id() {
        let mut line = Line::new(&[6.0], End::Sink);
        line.diverters.push(Diverter::new(4.0));
        line.diverters[0].diverted = 12;
        line.diverters[0].active = true;
        line.step(0.5);
        line.try_spawn(0.2, 1.0, 1, 0.0);
        let tank = Tank::new(1.0, 2.0, 0.0).with_level(1.0);
        let scenes = [
            conveyor_scene(
                &line,
                2.0,
                ConveyorSignals::default(),
                BeltGeometry::default(),
            ),
            tank_scene(
                &tank,
                &Motor::new(1.0, 1.0),
                &Valve::new(1.0, 1.0),
                TankSignals::default(),
            ),
            door_scene(
                0.5,
                1000.0,
                DoorSignals {
                    barrier: true,
                    ..Default::default()
                },
            ),
        ];
        for s in scenes {
            let mut ids: Vec<_> = s.items.iter().map(|i| i.id).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "duplicate item ids");
        }
    }
}
