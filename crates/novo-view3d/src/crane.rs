//! A single-girder overhead crane as a scene, driven by plain numbers (lane L4, hoist half).
//!
//! The 3D view of the cabinet stays as it is; this builds a separate scene of the machine: floor,
//! two runway beams, the girder on its end trucks, the trolley with its drum, the rope, the hook
//! block, an optional load and a flag at the height of every bound limit switch. A caller feeds it
//! the bridge and trolley position and the hook height from the simulation, and gets a scene to
//! hand to the ordinary [`crate::widget::View3d`]. Pure data, no model dependency.
//!
//! What it is: a picture of the numbers the hoist loop computed, in the proportions of a generic
//! crane. What it is not: a structural model, a clearance check against a building, or a rope
//! model (the rope has a fixed length: the swing is a simple pendulum model, no stretch, no slack).
//!
//! World axes follow the scene contract: x along the runway (bridge travel), y up, z across the
//! span (trolley travel). Millimetres in the scene, metres in the inputs.

use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Scene, Shape};
use glam::{Quat, Vec3};
use std::sync::Arc;

/// What the picture leaves out, shown next to it in the window.
pub const CRANE_PICTURE_LEAVES_OUT: &[&str] = &[
    "Generic crane proportions: the girder, trolley and hook block are not your crane's sizes",
    "The rope is a straight bar of fixed length: its swing is a simple pendulum model, not a measurement; stretch is not drawn, and slack rope appears as a heap beside the block only for a closed-loop winch in Drive run, at most 12 pieces of 600 mm, so a longer slack is drawn shorter than it is (the line above the picture gives slack rope and floor pick-up as numbers)",
    "Bridge and trolley follow a travel drive if you pick one (forward is +x for the bridge, +z for the trolley) and its end limits stand as upright flags, red forward and amber reverse; otherwise they stand where you set them. Your picks and the crane size are saved with the project",
    "No building, no clearance check, no structural model",
];

/// Size of the generic crane, in metres. Edited by the user; the defaults are a small workshop crane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraneLayout {
    /// Length of the runway (bridge travel), m.
    pub runway_m: f32,
    /// Distance between the runway beams (the girder length), m.
    pub span_m: f32,
    /// Height of the runway beam tops above the floor, m.
    pub rail_m: f32,
    /// Height of the hook block's top above the floor at the start position (hook height 0), m.
    pub hook_start_m: f32,
    /// A load under the hook (width, height, depth), m; `None` for a bare hook.
    pub load_m: Option<[f32; 3]>,
}

impl Default for CraneLayout {
    fn default() -> Self {
        Self {
            runway_m: 14.0,
            span_m: 10.0,
            rail_m: 8.0,
            hook_start_m: 3.0,
            load_m: Some([1.2, 0.8, 0.8]),
        }
    }
}

/// Which way a limit switch cuts, for its flag colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitFlag {
    Upper,
    Lower,
}

/// One limit switch of the hoist: its height above the hook start, m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitMark {
    pub height_m: f32,
    pub kind: LimitFlag,
}

/// One end limit of a travel axis: where along the runway (bridge) or across the span (trolley) it
/// sits, m. `Upper` is the forward end, `Lower` the reverse end, as for the hoist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelMark {
    pub position_m: f32,
    pub kind: LimitFlag,
}

/// The moving numbers of one frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CraneState {
    /// Solids of the user's own hoist unit that replace the generic hoist and hook; `None` keeps
    /// the generic ones.
    pub user: Option<crate::crane_user::UserCrane>,
    /// The two state lamps on the control box: brake and drive. `Off` when nothing reports.
    pub lamps: [Lamp; 2],
    /// Rope paid out beyond the hook while it rests on the ground, m. Above 0 a heap of loose rope
    /// lies next to the block; 0 is a taut rope.
    pub slack_m: f32,
    /// Bridge position along the runway, m.
    pub bridge_m: f32,
    /// Trolley position across the span, m.
    pub trolley_m: f32,
    /// Hook height above its start position, m (negative is down).
    pub hook_m: f32,
    /// Rope angle from the vertical along the runway (x) and across the span (z), radians; 0 is
    /// a hook hanging straight down. Positive leans towards +x and +z.
    pub swing_rad: [f32; 2],
    /// The hoist reports a condition (a limit stopped it, the brake slipped, ...): the block turns red.
    pub warning: bool,
    pub limits: Vec<LimitMark>,
    /// End limits of the bridge's travel axis, along the runway. A limit outside the runway is not drawn.
    pub bridge_limits: Vec<TravelMark>,
    /// End limits of the trolley's travel axis, across the span. A limit outside the span is not drawn.
    pub trolley_limits: Vec<TravelMark>,
}

/// Length of one end truck along the runway, mm.
pub fn truck_len_mm() -> f32 {
    size::TRUCK_LEN
}

/// A state lamp on the crane's control box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lamp {
    /// Nothing reports: the lamp is dark.
    #[default]
    Off,
    /// All well: brake released, drive running.
    Green,
    /// Held or waiting: brake applied while the drive is ready.
    Amber,
    /// Fault.
    Red,
}

impl Lamp {
    pub(crate) fn tint(self) -> [u8; 3] {
        match self {
            Lamp::Off => [48, 50, 56],
            Lamp::Green => [60, 200, 90],
            Lamp::Amber => [240, 170, 40],
            Lamp::Red => [230, 60, 50],
        }
    }
}

/// Sizes of the generic crane parts, mm. One place so the tests and the builder agree.
pub mod size {
    /// Runway beam: an I-beam this high and `BEAM_FLANGE` wide, under a crane rail `RAIL_H` high.
    pub const BEAM: f32 = 400.0;
    pub const BEAM_FLANGE: f32 = 300.0;
    pub const RAIL_H: f32 = 70.0;
    /// The runway beams stand on columns at most this far apart, and run this far past the ends
    /// of the bridge's travel.
    pub const COLUMN_PITCH: f32 = 6000.0;
    pub const RUNWAY_OVERHANG: f32 = 1500.0;
    pub const GIRDER_DEPTH: f32 = 800.0;
    pub const GIRDER_WIDTH: f32 = 560.0;
    /// End truck: length along the runway, wheelbase, wheel diameter and tread width.
    pub const TRUCK_LEN: f32 = 2400.0;
    pub const TRUCK_WHEELBASE: f32 = 1800.0;
    pub const TRUCK_WHEEL: f32 = 400.0;
    pub const TRUCK_WHEEL_W: f32 = 100.0;
    /// From the top of the runway beam to the top of the end truck, where the girder sits.
    pub const TRUCK_HEIGHT: f32 = 600.0;
    /// Trolley frame: across the girder (x), up, along it (z). It overhangs the girder on the
    /// rope side, so the drum hangs beside the girder.
    pub const TROLLEY: [f32; 3] = [1250.0, 500.0, 1100.0];
    /// Where the trolley frame's middle is across the girder, from the girder's centre line.
    pub const TROLLEY_SHIFT: f32 = 325.0;
    /// Trolley rails on the girder top (each side of the centre line) and the trolley wheels.
    /// How close the generic crane's trolley may come to either end of the girder, mm: the hoist drive's reach beyond the trolley, half the
    /// drum's length, the end truck's half thickness and a gap. Closer, the drum and the trolley
    /// ran into the end truck and its buffers and parts of them were cut away in the picture.
    pub const TROLLEY_END_CLEARANCE: f32 = 1000.0;
    pub const TROLLEY_GAUGE: f32 = 220.0;
    /// How far the trolley's travel motor reaches out sideways from the girder's centre line:
    /// gauge, motor offset and the motor's length with its end cap.
    pub const TROLLEY_DRIVE_REACH: f32 = 680.0;
    pub const TROLLEY_WHEEL: f32 = 200.0;
    pub const TROLLEY_WHEEL_W: f32 = 70.0;
    /// Rope drum: diameter, (unused), length.
    pub const DRUM: [f32; 3] = [500.0, 500.0, 900.0];
    pub const ROPE: f32 = 24.0;
    /// The block: width (x), height, depth (z). Two falls hang from it, `FALL_SPACING` apart in z.
    pub const BLOCK: [f32; 3] = [300.0, 520.0, 520.0];
    pub const FALL_SPACING: f32 = 260.0;
    pub const SHEAVE: f32 = 190.0;
    pub const HOOK: [f32; 3] = [160.0, 330.0, 70.0];
    pub const FLAG: [f32; 3] = [260.0, 40.0, 40.0];
    /// An upright flag of a travel end limit: along the travel, up, across.
    pub const TRAVEL_FLAG: [f32; 3] = [400.0, 1400.0, 60.0];
    /// The rope hangs beside the girder: this far from its centre line.
    pub const ROPE_OFFSET: f32 = 650.0;
    /// Gap between the hook tip and the top of the load (the sling).
    pub const SLING: f32 = 500.0;
}

const RAW_FLOOR: u64 = 1;
const RAW_BEAM: u64 = 2;
const RAW_GIRDER: u64 = 4;
const RAW_TRUCK: u64 = 5;
const RAW_TROLLEY: u64 = 7;
const RAW_DRUM: u64 = 8;
const RAW_ROPE: u64 = 9;
const RAW_BLOCK: u64 = 10;
const RAW_HOOK: u64 = 11;
const RAW_LOAD: u64 = 12;
const RAW_SLING: u64 = 13;
const RAW_ROPE2: u64 = 14;
const RAW_SHEAVE: u64 = 15;
const RAW_SLING2: u64 = 17;
const RAW_FLAG: u64 = 20;
const RAW_RUNWAY_RAIL: u64 = 30;
const RAW_WALKWAY: u64 = 32;
const RAW_TROLLEY_RAIL: u64 = 34;
const RAW_TRUCK_WHEEL: u64 = 40;
const RAW_TROLLEY_WHEEL: u64 = 50;
const RAW_TRUCK_DRIVE: u64 = 60;
const RAW_HOIST_DRIVE: u64 = 70;
const RAW_TROLLEY_DRIVE: u64 = 80;
const RAW_PANEL: u64 = 90;
const RAW_PLATE: u64 = 100;
const RAW_BUFFER: u64 = 110;
const RAW_MARK: u64 = 120;
const RAW_LAMP: u64 = 130;
const RAW_SLACK: u64 = 200;
/// The solids of a user's hoist unit (hoist, hook), one id each.
const RAW_USER_HOIST: u64 = 20_000;
const RAW_USER_HOOK: u64 = 21_000;
/// Longest straight piece of the slack rope heap and the most pieces drawn.
const SLACK_PIECE: f32 = 600.0;
const SLACK_PIECES_MAX: usize = 12;
const RAW_BRIDGE_FLAG: u64 = 1000;
const RAW_TROLLEY_FLAG: u64 = 2000;
const RAW_COLUMN: u64 = 3000;

/// Length of the rope from the drum's underside to the top of the block, mm.
pub fn rope_length_mm(layout: &CraneLayout, hook_m: f32) -> f32 {
    let (top, _) = block_top_mm(layout, hook_m);
    (drum_underside_mm(layout) - top).max(0.0)
}

/// Offsets of the block from straight under the drum for a swing, mm: `(dx, drop, dz)` where
/// `drop` is how far the block top hangs below the drum. The rope keeps its length.
pub fn swung_offset_mm(rope_mm: f32, swing_rad: [f32; 2]) -> (f32, f32, f32) {
    let dx = rope_mm * swing_rad[0].sin();
    let dz = rope_mm * swing_rad[1].sin();
    // Keep the horizontal reach inside the rope, so a wild angle cannot lift the block above the drum.
    let reach = (dx * dx + dz * dz).sqrt();
    let limit = rope_mm * 0.99;
    let k = if reach > limit && reach > 0.0 {
        limit / reach
    } else {
        1.0
    };
    let (dx, dz) = (dx * k, dz * k);
    let drop = (rope_mm * rope_mm - dx * dx - dz * dz).max(0.0).sqrt();
    (dx, drop, dz)
}

/// Where the hook block's top is in the world, mm, and whether the drum stops it there.
///
/// The block cannot rise above the underside of the drum: a hook height that asks for more is
/// clamped and reported, so a limit switch bound too high shows as a hook pressed against the drum.
/// Downwards the load (or the hook) rests on the floor and goes no lower.
pub fn block_top_mm(layout: &CraneLayout, hook_m: f32) -> (f32, bool) {
    let wanted = (layout.hook_start_m + hook_m) * 1000.0;
    // The lowest the block's top can be: the load (or else the hook) stands on the floor.
    let hook_h = crate::crane_parts::entry(crate::crane_parts::Part::Hook {
        h: crate::crane_parts::mm(size::HOOK[1]),
    })
    .size
    .y;
    let floor = size::BLOCK[1]
        + hook_h
        + layout
            .load_m
            .map_or(0.0, |[_, h, _]| size::SLING + h * 1000.0);
    // A rail lower than the block is tall leaves no room: the ceiling never drops below the floor.
    let ceiling = drum_underside_mm(layout).max(floor);
    let top = wanted.clamp(floor, ceiling);
    // Only the drum stops the block with a warning; resting on the floor is normal (the rope goes slack).
    (top, wanted - top > 0.5)
}

/// Height of the drum's underside, mm: the highest the block's top can be.
pub fn drum_underside_mm(layout: &CraneLayout) -> f32 {
    girder_bottom_mm(layout) + size::GIRDER_DEPTH * 0.25 - size::DRUM[1] * 0.5
}

fn girder_bottom_mm(layout: &CraneLayout) -> f32 {
    layout.rail_m * 1000.0 + size::TRUCK_HEIGHT
}

/// An axis-aligned box from its lowest corner and its extents (x, y up, z), mm.
pub(crate) fn boxed(raw: u64, kind: ItemKind, min: Vec3, extent: Vec3, tint: [u8; 3]) -> Item {
    // The scene's local box is centred in x and y and runs from 0 to size.z along local z; turning
    // local z to world y makes local y the world's negative z.
    let pose = Pose {
        translation: Vec3::new(min.x + extent.x * 0.5, min.y, min.z + extent.z * 0.5),
        rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    };
    let mut item = Item::new(
        ItemId::new(kind, raw),
        Shape::Box,
        pose,
        Vec3::new(extent.x, extent.z, extent.y),
    );
    item.tint = Some(tint);
    item
}

const STEEL: [u8; 3] = [120, 130, 145];
const RAIL_STEEL: [u8; 3] = [150, 156, 166];
const GIRDER: [u8; 3] = [60, 110, 170];
const YELLOW: [u8; 3] = [235, 190, 40];
const BLOCK_OK: [u8; 3] = [235, 150, 40];
const BLOCK_WARN: [u8; 3] = [220, 60, 50];
const FLOOR: [u8; 3] = [70, 72, 78];
const LOAD: [u8; 3] = [150, 120, 90];
const UPPER_FLAG: [u8; 3] = [220, 60, 50];
const LOWER_FLAG: [u8; 3] = [230, 180, 50];
const WHEEL: [u8; 3] = [104, 110, 120];
const ROPE_STEEL: [u8; 3] = [78, 80, 86];
const SLACK_ROPE: [u8; 3] = [150, 152, 160];
const MOTOR: [u8; 3] = [48, 62, 92];
const GEARBOX: [u8; 3] = [92, 98, 108];
const MARKING: [u8; 3] = [226, 190, 40];
const CONCRETE: [u8; 3] = [150, 150, 146];
const PANEL: [u8; 3] = [196, 200, 204];

use crate::crane_parts::{Part, item as part_item, mm, stretched};
use std::f32::consts::FRAC_PI_2;

/// The floor, a little larger than the area of `runway` by `span` millimetres, with the safety
/// markings: a yellow line along the outside of each runway and across both ends, 4 mm proud of
/// the floor so they never z-fight with it.
pub(crate) fn push_floor(scene: &mut Scene, runway: f32, span: f32) {
    let mut push = |item: Item| scene.push(item);
    // Floor, a little larger than the runway.
    push(boxed(
        RAW_FLOOR,
        ItemKind::Plate,
        Vec3::new(-3000.0, -60.0, -3000.0),
        Vec3::new(runway + 6000.0, 60.0, span + 6000.0),
        FLOOR,
    ));
    {
        let (w, t) = (150.0, 4.0);
        let (x_lo, x_hi) = (-2000.0, runway + 2000.0);
        let (z_lo, z_hi) = (-1500.0, span + 1500.0);
        let bars = [
            (Vec3::new(x_lo, 0.0, z_lo), Vec3::new(x_hi - x_lo, t, w)),
            (Vec3::new(x_lo, 0.0, z_hi - w), Vec3::new(x_hi - x_lo, t, w)),
            (Vec3::new(x_lo, 0.0, z_lo), Vec3::new(w, t, z_hi - z_lo)),
            (Vec3::new(x_hi - w, 0.0, z_lo), Vec3::new(w, t, z_hi - z_lo)),
        ];
        for (k, (min, ext)) in bars.into_iter().enumerate() {
            push(boxed(
                RAW_MARK + k as u64,
                ItemKind::Plate,
                min,
                ext,
                MARKING,
            ));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pieces the crane model's scene (`crane_model_motion`) draws the same way as the generic crane:
// the ropes, the load, the slack heap and the flags. They are written out here rather than shared
// with `build` so the generic crane's scene stays exactly as it was.

/// One of the two falls of rope from `a` (on the drum) to `b` (the top of the hook parts).
pub(crate) fn push_fall(scene: &mut Scene, k: usize, a: Vec3, b: Vec3) {
    let d = b - a;
    let len = d.length().max(1.0);
    scene.push(stretched(
        if k == 0 { RAW_ROPE } else { RAW_ROPE2 },
        ItemKind::Other,
        Part::Bar {
            r: mm(size::ROPE * 0.5),
        },
        a,
        Quat::from_rotation_arc(Vec3::Z, d / len),
        ROPE_STEEL,
        Vec3::new(size::ROPE, size::ROPE, len),
    ));
}

/// A load of `load` metres (width, height, depth) on two slings under a hook whose tip is at
/// (`x`, `tip_y`, `z`).
pub(crate) fn push_load(scene: &mut Scene, x: f32, tip_y: f32, z: f32, load: [f32; 3]) {
    let [w, h, d] = load.map(|v| v * 1000.0);
    let load_top = tip_y - size::SLING;
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let from = Vec3::new(x, tip_y + 30.0, z);
        let to = Vec3::new(x + s * w * 0.4, load_top, z);
        let dir = to - from;
        let len = dir.length().max(1.0);
        scene.push(stretched(
            if k == 0 { RAW_SLING } else { RAW_SLING2 },
            ItemKind::Other,
            Part::Bar {
                r: mm(size::ROPE * 0.3),
            },
            from,
            Quat::from_rotation_arc(Vec3::Z, dir / len),
            ROPE_STEEL,
            Vec3::new(size::ROPE * 0.6, size::ROPE * 0.6, len),
        ));
    }
    scene.push(boxed(
        RAW_LOAD,
        ItemKind::Other,
        Vec3::new(x - w * 0.5, load_top - h, z - d * 0.5),
        Vec3::new(w, h, d),
        LOAD,
    ));
}

/// The heap of slack rope on the floor beside a block at (`x`, `z`).
pub(crate) fn push_slack(scene: &mut Scene, slack_m: f32, x: f32, z: f32) {
    let total = slack_m * 1000.0;
    let n = ((total / SLACK_PIECE).ceil() as usize).clamp(1, SLACK_PIECES_MAX);
    let each = (total / n as f32).min(SLACK_PIECE);
    for k in 0..n {
        let forward = k % 2 == 0;
        scene.push(stretched(
            RAW_SLACK + k as u64,
            ItemKind::Other,
            Part::Bar { r: mm(size::ROPE) },
            Vec3::new(
                x + 700.0 + if forward { 0.0 } else { each },
                size::ROPE,
                z - 400.0 + k as f32 * 45.0,
            ),
            if forward {
                Quat::from_rotation_y(FRAC_PI_2)
            } else {
                Quat::from_rotation_y(-FRAC_PI_2)
            },
            SLACK_ROPE,
            Vec3::new(size::ROPE * 2.0, size::ROPE * 2.0, each),
        ));
    }
}

fn flag_tint(kind: LimitFlag) -> [u8; 3] {
    match kind {
        LimitFlag::Upper => UPPER_FLAG,
        LimitFlag::Lower => LOWER_FLAG,
    }
}

/// The flag of a hoist limit switch: `at` is its left edge (x), the middle of its height (y) and
/// the middle of its depth (z).
pub(crate) fn push_hoist_flag(scene: &mut Scene, k: usize, kind: LimitFlag, at: Vec3) {
    scene.push(boxed(
        RAW_FLAG + k as u64,
        ItemKind::Other,
        Vec3::new(at.x, at.y - size::FLAG[1] * 0.5, at.z - size::FLAG[2] * 0.5),
        Vec3::new(size::FLAG[0], size::FLAG[1], size::FLAG[2]),
        flag_tint(kind),
    ));
}

/// The upright flag of a travel end limit standing on `base` (x and z are the middle of its
/// footprint along the travel, y its foot). A bridge flag lies along x, a trolley flag along z.
pub(crate) fn push_travel_flag(
    scene: &mut Scene,
    bridge: bool,
    k: usize,
    kind: LimitFlag,
    base: Vec3,
) {
    let [along, up, across] = size::TRAVEL_FLAG;
    let (raw, min, ext) = if bridge {
        (
            RAW_BRIDGE_FLAG + k as u64,
            Vec3::new(base.x - along * 0.5, base.y, base.z),
            Vec3::new(along, up, across),
        )
    } else {
        (
            RAW_TROLLEY_FLAG + k as u64,
            Vec3::new(base.x - across * 0.5, base.y, base.z - along * 0.5),
            Vec3::new(across, up, along),
        )
    };
    scene.push(boxed(raw, ItemKind::Other, min, ext, flag_tint(kind)));
}

/// What the parts of one frame read: the layout, the state and the sizes taken from them.
#[derive(Clone, Copy)]
struct Cx<'a> {
    l: &'a CraneLayout,
    state: &'a CraneState,
    runway: f32,
    span: f32,
    rail: f32,
    bridge: f32,
    trolley: f32,
    girder_bottom: f32,
    girder_top: f32,
    t_wheel_y: f32,
    rope_x: f32,
    drum_bottom: f32,
    drum_cy: f32,
    half_len: f32,
}

impl<'a> Cx<'a> {
    fn new(l: &'a CraneLayout, state: &'a CraneState) -> Self {
        let runway = l.runway_m * 1000.0;
        let span = l.span_m * 1000.0;
        let rail = l.rail_m * 1000.0;
        let bridge = state.bridge_m.clamp(0.0, l.runway_m) * 1000.0;
        let trolley = state.trolley_m.clamp(0.0, l.span_m) * 1000.0;
        let girder_bottom = girder_bottom_mm(l);
        let girder_top = girder_bottom + size::GIRDER_DEPTH;
        let t_wheel_y = girder_top + size::RAIL_H + size::TROLLEY_WHEEL * 0.5;
        let rope_x = bridge + size::ROPE_OFFSET;
        let drum_bottom = drum_underside_mm(l);
        Cx {
            l,
            state,
            runway,
            span,
            rail,
            bridge,
            trolley,
            girder_bottom,
            girder_top,
            t_wheel_y,
            rope_x,
            drum_bottom,
            drum_cy: drum_bottom + size::DRUM[1] * 0.5,
            half_len: size::DRUM[2] * 0.5,
        }
    }
}

/// Where the hook block hangs.
struct Hook {
    x: f32,
    z: f32,
    bottom: f32,
}

pub mod jib;

/// The scene for one frame.
pub fn build(layout: &CraneLayout, state: &CraneState) -> Scene {
    build_generic(layout, state)
}

/// The bridge crane scene (also what the jib picture takes its hoist parts from).
fn build_generic(layout: &CraneLayout, state: &CraneState) -> Scene {
    let cx = Cx::new(layout, state);
    let mut scene = new_scene(&cx);
    push_static(&mut scene, &cx);
    push_machine(&mut scene, &cx);
    scene.revision = 1;
    scene
}

fn new_scene(cx: &Cx<'_>) -> Scene {
    Scene::new(PlateFrame {
        width: cx.runway,
        height: cx.rail,
    })
}

/// The parts that stand still: floor, runway beams, rails and columns.
fn push_static(scene: &mut Scene, cx: &Cx<'_>) {
    push_floor(scene, cx.runway, cx.span);
    runway_beams(scene, cx);
}

/// One bridge with its trolley, hoist, hook, load and limit flags.
fn push_machine(scene: &mut Scene, cx: &Cx<'_>) {
    end_trucks(scene, cx);
    control_box(scene, cx);
    girder(scene, cx);
    trolley(scene, cx);
    drum(scene, cx);
    let hook = hook_block(scene, cx);
    load(scene, cx, &hook);
    slack_rope(scene, cx, &hook);
    limit_flags(scene, cx);
    travel_limits(scene, cx);
}

/// The moving parts of one bridge alone, as items (no floor, no beams): what
/// [`crate::crane_runway`] puts on a shared runway once per crane.
pub(crate) fn machine_items(layout: &CraneLayout, state: &CraneState) -> Vec<Item> {
    let cx = Cx::new(layout, state);
    let mut scene = new_scene(&cx);
    push_machine(&mut scene, &cx);
    scene.items
}

/// The standing parts alone (floor, beams, rails, columns).
pub(crate) fn static_items(layout: &CraneLayout, state: &CraneState) -> Vec<Item> {
    let cx = Cx::new(layout, state);
    let mut scene = new_scene(&cx);
    push_static(&mut scene, &cx);
    scene.items
}

fn runway_beams(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    // Along +x, +y, and the quarter turns that lay a part's long z axis on them.
    let z_to_x = Quat::from_rotation_y(FRAC_PI_2);
    let z_to_y = Quat::from_rotation_x(-FRAC_PI_2);
    let runway = cx.runway;
    let span = cx.span;
    let rail = cx.rail;
    // Runway beams along x at both ends of the span, with a crane rail on top and columns under
    // them. They run past the bridge's travel so an end truck at the end still has beam under it.
    let beam_len = runway + 2.0 * size::RUNWAY_OVERHANG;
    let x0 = -size::RUNWAY_OVERHANG;
    for (k, z) in [0.0, span].into_iter().enumerate() {
        push(part_item(
            RAW_BEAM + k as u64 * 100,
            other,
            Part::Beam {
                h: mm(size::BEAM),
                b: mm(size::BEAM_FLANGE),
                len: mm(beam_len),
            },
            Vec3::new(x0, rail - size::BEAM * 0.5, z),
            z_to_x,
            STEEL,
        ));
        push(part_item(
            RAW_RUNWAY_RAIL + k as u64,
            other,
            Part::Rail { len: mm(beam_len) },
            Vec3::new(x0, rail, z),
            z_to_x,
            RAIL_STEEL,
        ));
        let col_h = (rail - size::BEAM).max(0.0);
        if col_h > 200.0 {
            let n = (beam_len / size::COLUMN_PITCH).ceil().max(1.0) as usize;
            for c in 0..=n {
                let x = x0 + beam_len * c as f32 / n as f32;
                push(part_item(
                    RAW_COLUMN + (k * 100 + c) as u64,
                    other,
                    Part::Beam {
                        h: 300,
                        b: 300,
                        len: mm(col_h),
                    },
                    Vec3::new(x, 0.0, z),
                    z_to_y,
                    CONCRETE,
                ));
            }
        }
    }
}

fn end_trucks(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    let span = cx.span;
    let rail = cx.rail;
    let bridge = cx.bridge;
    // End trucks (frame, wheels, drive, buffers) and the girder across the span.
    let contact = rail + size::RAIL_H;
    let wheel_r = size::TRUCK_WHEEL * 0.5;
    let half_base = size::TRUCK_WHEELBASE * 0.5;
    let truck = Part::Truck {
        len: mm(size::TRUCK_LEN),
        wheelbase: mm(size::TRUCK_WHEELBASE),
        dia: mm(size::TRUCK_WHEEL),
    };
    let truck_wheel = Part::Wheel {
        dia: mm(size::TRUCK_WHEEL),
        w: mm(size::TRUCK_WHEEL_W),
    };
    for (k, z) in [0.0, span].into_iter().enumerate() {
        let side = if k == 0 { -1.0 } else { 1.0 };
        push(part_item(
            RAW_TRUCK + k as u64 * 100,
            other,
            truck,
            Vec3::new(bridge, contact, z),
            Quat::IDENTITY,
            YELLOW,
        ));
        for (w, dx) in [-half_base, half_base].into_iter().enumerate() {
            // A wheel turns once per circumference of travel: top forward, so about -z when
            // the bridge goes towards +x.
            let spin = Quat::from_rotation_z(-(bridge + dx) / wheel_r);
            push(part_item(
                RAW_TRUCK_WHEEL + (k * 2 + w) as u64,
                other,
                truck_wheel,
                Vec3::new(bridge + dx, contact + wheel_r, z),
                spin,
                WHEEL,
            ));
        }
        // The drive: gearbox on the outer side of one wheel, motor reaching back along the truck.
        let gx = bridge + half_base;
        let gz = z + side * 200.0;
        push(part_item(
            RAW_TRUCK_DRIVE + k as u64 * 2,
            other,
            Part::Gearbox {
                w: 280,
                h: 250,
                l: 200,
            },
            Vec3::new(gx, contact + wheel_r, gz),
            Quat::from_rotation_y(FRAC_PI_2),
            GEARBOX,
        ));
        push(part_item(
            RAW_TRUCK_DRIVE + k as u64 * 2 + 1,
            other,
            Part::Motor { dia: 230, len: 460 },
            Vec3::new(gx - 110.0, contact + wheel_r, gz),
            Quat::from_rotation_y(-FRAC_PI_2),
            MOTOR,
        ));
        // Buffers on both ends of the truck.
        for (b, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            push(part_item(
                RAW_BUFFER + (k * 2 + b) as u64,
                other,
                Part::Buffer { dia: 120, len: 170 },
                Vec3::new(
                    bridge + s * (size::TRUCK_LEN * 0.5 + 8.0),
                    contact + wheel_r + 210.0,
                    z,
                ),
                Quat::from_rotation_y(s * FRAC_PI_2),
                BLOCK_WARN,
            ));
        }
    }
}

fn control_box(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    let state = cx.state;
    let bridge = cx.bridge;
    let contact = cx.rail + size::RAIL_H;
    let wheel_r = size::TRUCK_WHEEL * 0.5;
    // A control box on the outside of the first end truck.
    push(part_item(
        RAW_PANEL,
        other,
        Part::Panel {
            w: 420,
            h: 520,
            d: 220,
        },
        Vec3::new(bridge - 350.0, contact + wheel_r + 90.0, -130.0),
        Quat::from_rotation_y(std::f32::consts::PI),
        PANEL,
    ));
    // Two state lamps on top of the control box: brake (left) and drive (right).
    for (k, lamp) in state.lamps.iter().enumerate() {
        push(boxed(
            RAW_LAMP + k as u64,
            other,
            Vec3::new(
                bridge - 350.0 + (k as f32 - 0.5) * 160.0 - 45.0,
                contact + wheel_r + 90.0 + 520.0,
                -130.0 - 110.0 - 45.0,
            ),
            Vec3::new(90.0, 90.0, 90.0),
            lamp.tint(),
        ));
    }
}

fn girder(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    let span = cx.span;
    let bridge = cx.bridge;
    let girder_bottom = cx.girder_bottom;
    let girder_top = cx.girder_top;
    push(part_item(
        RAW_GIRDER,
        other,
        Part::BoxGirder {
            w: mm(size::GIRDER_WIDTH),
            d: mm(size::GIRDER_DEPTH),
            len: mm(span),
        },
        Vec3::new(bridge, girder_bottom, 0.0),
        Quat::IDENTITY,
        GIRDER,
    ));
    // A walkway along the girder on the side away from the drum, with its handrail.
    push(part_item(
        RAW_WALKWAY,
        other,
        Part::Walkway {
            w: 700,
            len: mm(span),
        },
        Vec3::new(bridge - size::GIRDER_WIDTH * 0.5, girder_top - 100.0, span),
        Quat::from_rotation_y(std::f32::consts::PI),
        YELLOW,
    ));
}

fn trolley(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    // Along +x, +y, and the quarter turns that lay a part's long z axis on them.
    let z_to_x = Quat::from_rotation_y(FRAC_PI_2);
    let span = cx.span;
    let bridge = cx.bridge;
    let trolley = cx.trolley;
    let girder_top = cx.girder_top;
    let t_wheel_y = cx.t_wheel_y;
    // Trolley rails on the girder top, the frame, its four wheels and a drive.
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        push(part_item(
            RAW_TROLLEY_RAIL + k as u64,
            other,
            Part::Rail {
                len: mm((span - 300.0).max(1.0)),
            },
            Vec3::new(bridge + s * size::TROLLEY_GAUGE, girder_top, 150.0),
            Quat::IDENTITY,
            RAIL_STEEL,
        ));
    }
    let t_wheel_r = size::TROLLEY_WHEEL * 0.5;
    push(part_item(
        RAW_TROLLEY,
        other,
        Part::Frame {
            x: mm(size::TROLLEY[0]),
            y: mm(size::TROLLEY[1]),
            z: mm(size::TROLLEY[2]),
        },
        Vec3::new(bridge + size::TROLLEY_SHIFT, t_wheel_y, trolley),
        Quat::IDENTITY,
        YELLOW,
    ));
    let t_wheel = Part::Wheel {
        dia: mm(size::TROLLEY_WHEEL),
        w: mm(size::TROLLEY_WHEEL_W),
    };
    for (k, (sx, sz)) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        // Axle along x; going towards +z the top moves towards +z, a turn about +x.
        let spin = z_to_x * Quat::from_rotation_z(trolley / t_wheel_r);
        push(part_item(
            RAW_TROLLEY_WHEEL + k as u64,
            other,
            t_wheel,
            Vec3::new(
                bridge + sx * size::TROLLEY_GAUGE,
                t_wheel_y,
                trolley + sz * 400.0,
            ),
            spin,
            WHEEL,
        ));
    }
    push(part_item(
        RAW_TROLLEY_DRIVE,
        other,
        Part::Gearbox {
            w: 120,
            h: 130,
            l: 110,
        },
        Vec3::new(
            bridge - size::TROLLEY_GAUGE - 120.0,
            t_wheel_y,
            trolley - 400.0,
        ),
        Quat::IDENTITY,
        GEARBOX,
    ));
    push(part_item(
        RAW_TROLLEY_DRIVE + 1,
        other,
        Part::Motor { dia: 120, len: 260 },
        Vec3::new(
            bridge - size::TROLLEY_GAUGE - 190.0,
            t_wheel_y,
            trolley - 400.0,
        ),
        Quat::from_rotation_y(-FRAC_PI_2),
        MOTOR,
    ));
}

fn drum(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    // Along +x, +y, and the quarter turns that lay a part's long z axis on them.
    let z_to_x = Quat::from_rotation_y(FRAC_PI_2);
    let state = cx.state;
    let bridge = cx.bridge;
    let trolley = cx.trolley;
    let t_wheel_y = cx.t_wheel_y;
    let rope_x = cx.rope_x;
    let drum_cy = cx.drum_cy;
    let half_len = cx.half_len;
    // The drum hangs beside the girder between two cheeks of the trolley, driven by a gearbox
    // and motor on the outside of one cheek.
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (lo_x, hi_x) = (
            bridge + size::GIRDER_WIDTH * 0.5 + 20.0,
            rope_x + size::DRUM[0] * 0.5 + 60.0,
        );
        let z = trolley + s * (half_len + 25.0);
        push(boxed(
            RAW_PLATE + k as u64,
            other,
            Vec3::new(lo_x, drum_cy - 330.0, z - 14.0),
            Vec3::new(hi_x - lo_x, t_wheel_y + 180.0 - (drum_cy - 330.0), 28.0),
            YELLOW,
        ));
    }
    if let Some(u) = state.user.as_ref().filter(|u| !u.hoist.is_empty()) {
        // The user's drum, motor and gearbox, centred where the generic drum sits.
        let anchor = Vec3::new(rope_x, drum_cy, trolley);
        for (k, part) in u.hoist.iter().enumerate() {
            push(crate::crane_user::item(
                RAW_USER_HOIST + k as u64,
                part,
                anchor,
                part.role.tint(),
            ));
        }
    } else {
        // Turning the drum: the rope pays out 1 mm per mm of hook travel, per fall, and the block
        // hangs on two falls, so the drum turns twice as far as one fall's length.
        let drum_spin = Quat::from_rotation_z(-2.0 * state.hook_m * 1000.0 / (size::DRUM[0] * 0.5));
        push(part_item(
            RAW_DRUM,
            other,
            Part::Drum {
                dia: mm(size::DRUM[0]),
                len: mm(size::DRUM[2]),
            },
            Vec3::new(rope_x, drum_cy, trolley),
            drum_spin,
            STEEL,
        ));
        push(part_item(
            RAW_HOIST_DRIVE,
            other,
            Part::Gearbox {
                w: 320,
                h: 320,
                l: 260,
            },
            Vec3::new(rope_x, drum_cy, trolley + half_len + 25.0 + 14.0 + 145.0),
            Quat::from_rotation_y(FRAC_PI_2),
            GEARBOX,
        ));
        push(part_item(
            RAW_HOIST_DRIVE + 1,
            other,
            Part::Motor { dia: 300, len: 560 },
            Vec3::new(
                rope_x + 130.0,
                drum_cy,
                trolley + half_len + 25.0 + 14.0 + 145.0,
            ),
            z_to_x,
            MOTOR,
        ));
    }
}

/// Hook block, hook and the two falls of rope.
fn hook_block(scene: &mut Scene, cx: &Cx<'_>) -> Hook {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    // Along +x, +y, and the quarter turns that lay a part's long z axis on them.
    let z_to_x = Quat::from_rotation_y(FRAC_PI_2);
    let l = cx.l;
    let state = cx.state;
    let trolley = cx.trolley;
    let rope_x = cx.rope_x;
    let drum_bottom = cx.drum_bottom;
    // Hook block, hook, load and the two falls of rope.
    let (still_top, clamped) = block_top_mm(l, state.hook_m);
    let warn = state.warning || clamped;
    let block_tint = if warn { BLOCK_WARN } else { BLOCK_OK };
    // The block hangs from the drum on a rope of constant length and may swing out of plumb.
    let rope_mm = (drum_bottom - still_top).max(0.0);
    let (dx, drop, dz) = swung_offset_mm(rope_mm, state.swing_rad);
    let top = drum_bottom - drop;
    let (hook_x, hook_z) = (rope_x + dx, trolley + dz);
    let half_fall = size::FALL_SPACING * 0.5;
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let a = Vec3::new(rope_x, drum_bottom, trolley + s * half_fall);
        let b = Vec3::new(hook_x, top, hook_z + s * half_fall);
        let d = b - a;
        let len = d.length().max(1.0);
        push(stretched(
            if k == 0 { RAW_ROPE } else { RAW_ROPE2 },
            other,
            Part::Bar {
                r: mm(size::ROPE * 0.5),
            },
            a,
            Quat::from_rotation_arc(Vec3::Z, d / len),
            ROPE_STEEL,
            Vec3::new(size::ROPE, size::ROPE, len),
        ));
    }
    let hook_bottom = if let Some(u) = state.user.as_ref().filter(|u| !u.hook.is_empty()) {
        // The user's block and hook hang from the rope's end at the size the file gives.
        let anchor = Vec3::new(hook_x, top, hook_z);
        for (k, part) in u.hook.iter().enumerate() {
            let tint = if warn && part.role == crate::crane_model::PartRole::HookBlock {
                BLOCK_WARN
            } else {
                part.role.tint()
            };
            push(crate::crane_user::item(
                RAW_USER_HOOK + k as u64,
                part,
                anchor,
                tint,
            ));
        }
        top - u.hook_height
    } else {
        push(part_item(
            RAW_BLOCK,
            other,
            Part::Block {
                w: mm(size::BLOCK[0]),
                h: mm(size::BLOCK[1]),
                d: mm(size::BLOCK[2]),
            },
            Vec3::new(hook_x, top, hook_z),
            Quat::IDENTITY,
            block_tint,
        ));
        // The two sheaves in the block turn with the rope (the picture shows the rope moving).
        let sheave_spin = Quat::from_rotation_z(2.0 * state.hook_m * 1000.0 / (size::SHEAVE * 0.5));
        for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            push(part_item(
                RAW_SHEAVE + k as u64,
                other,
                Part::Sheave {
                    dia: mm(size::SHEAVE),
                    w: 70,
                },
                Vec3::new(hook_x, top - size::BLOCK[1] * 0.31, hook_z + s * half_fall),
                z_to_x * sheave_spin,
                WHEEL,
            ));
        }
        let hook_part = Part::Hook {
            h: mm(size::HOOK[1]),
        };
        let hook_top = top - size::BLOCK[1];
        let hook_bottom = hook_top - crate::crane_parts::entry(hook_part).size.y;
        push(part_item(
            RAW_HOOK,
            other,
            hook_part,
            Vec3::new(hook_x, hook_top, hook_z),
            Quat::IDENTITY,
            STEEL,
        ));
        hook_bottom
    };
    Hook {
        x: hook_x,
        z: hook_z,
        bottom: hook_bottom,
    }
}

fn load(scene: &mut Scene, cx: &Cx<'_>, h: &Hook) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    let l = cx.l;
    let hook_x = h.x;
    let hook_z = h.z;
    let hook_bottom = h.bottom;
    if let Some([w, h, d]) = l.load_m {
        let (w, h, d) = (w * 1000.0, h * 1000.0, d * 1000.0);
        let load_top = hook_bottom - size::SLING;
        // Two sling legs from the hook to lifting lugs near the ends of the load.
        for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let from = Vec3::new(hook_x, hook_bottom + 30.0, hook_z);
            let to = Vec3::new(hook_x + s * w * 0.4, load_top, hook_z);
            let dir = to - from;
            let len = dir.length().max(1.0);
            push(stretched(
                if k == 0 { RAW_SLING } else { RAW_SLING2 },
                other,
                Part::Bar {
                    r: mm(size::ROPE * 0.3),
                },
                from,
                Quat::from_rotation_arc(Vec3::Z, dir / len),
                ROPE_STEEL,
                Vec3::new(size::ROPE * 0.6, size::ROPE * 0.6, len),
            ));
        }
        push(boxed(
            RAW_LOAD,
            ItemKind::Other,
            Vec3::new(hook_x - w * 0.5, load_top - h, hook_z - d * 0.5),
            Vec3::new(w, h, d),
            LOAD,
        ));
    }
}

fn slack_rope(scene: &mut Scene, cx: &Cx<'_>, h: &Hook) {
    let mut push = |item: Item| scene.push(item);
    let other = ItemKind::Other;
    // Along +x, +y, and the quarter turns that lay a part's long z axis on them.
    let z_to_x = Quat::from_rotation_y(FRAC_PI_2);
    let state = cx.state;
    let hook_x = h.x;
    let hook_z = h.z;
    // Slack rope: loose pieces lie in a zigzag on the floor beside the block, at most 600 mm of
    // rope each, the pieces together as long as the rope paid out. Drawn twice as thick as the
    // rope so the heap reads from a distance.
    if state.slack_m > 0.0 {
        let total = state.slack_m * 1000.0;
        let n = ((total / SLACK_PIECE).ceil() as usize).clamp(1, SLACK_PIECES_MAX);
        let each = (total / n as f32).min(SLACK_PIECE);
        for k in 0..n {
            let forward = k % 2 == 0;
            push(stretched(
                RAW_SLACK + k as u64,
                other,
                Part::Bar { r: mm(size::ROPE) },
                Vec3::new(
                    hook_x + 700.0 + if forward { 0.0 } else { each },
                    size::ROPE,
                    hook_z - 400.0 + k as f32 * 45.0,
                ),
                if forward {
                    z_to_x
                } else {
                    Quat::from_rotation_y(-FRAC_PI_2)
                },
                SLACK_ROPE,
                Vec3::new(size::ROPE * 2.0, size::ROPE * 2.0, each),
            ));
        }
    }
}

fn limit_flags(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let l = cx.l;
    let state = cx.state;
    let trolley = cx.trolley;
    let rope_x = cx.rope_x;
    // A flag at the height of each bound limit switch, on the far side of the rope's path.
    for (k, mark) in state.limits.iter().enumerate() {
        let y = (l.hook_start_m + mark.height_m) * 1000.0;
        let tint = match mark.kind {
            LimitFlag::Upper => UPPER_FLAG,
            LimitFlag::Lower => LOWER_FLAG,
        };
        push(boxed(
            RAW_FLAG + k as u64,
            ItemKind::Other,
            Vec3::new(
                rope_x + size::BLOCK[0] * 0.5 + 60.0,
                y - size::FLAG[1] * 0.5,
                trolley - size::FLAG[2] * 0.5,
            ),
            Vec3::new(size::FLAG[0], size::FLAG[1], size::FLAG[2]),
            tint,
        ));
    }
}

fn travel_limits(scene: &mut Scene, cx: &Cx<'_>) {
    let mut push = |item: Item| scene.push(item);
    let l = cx.l;
    let state = cx.state;
    let rail = cx.rail;
    let bridge = cx.bridge;
    let girder_top = cx.girder_top;
    // Travel end limits stand on the runway beam (bridge) and on the girder (trolley), upright so
    // they are not taken for the horizontal hoist flags.
    let tint_of = |kind: LimitFlag| match kind {
        LimitFlag::Upper => UPPER_FLAG,
        LimitFlag::Lower => LOWER_FLAG,
    };
    for (k, mark) in state.bridge_limits.iter().enumerate() {
        if !(0.0..=l.runway_m).contains(&mark.position_m) {
            continue;
        }
        push(boxed(
            RAW_BRIDGE_FLAG + k as u64,
            ItemKind::Other,
            Vec3::new(
                mark.position_m * 1000.0 - size::TRAVEL_FLAG[0] * 0.5,
                rail,
                -size::BEAM_FLANGE * 0.5 - size::TRAVEL_FLAG[2],
            ),
            Vec3::new(
                size::TRAVEL_FLAG[0],
                size::TRAVEL_FLAG[1],
                size::TRAVEL_FLAG[2],
            ),
            tint_of(mark.kind),
        ));
    }
    for (k, mark) in state.trolley_limits.iter().enumerate() {
        if !(0.0..=l.span_m).contains(&mark.position_m) {
            continue;
        }
        push(boxed(
            RAW_TROLLEY_FLAG + k as u64,
            ItemKind::Other,
            // Beside the girder, outside the trolley's travel motor, from the girder's underside up: on the girder's
            // centre line the trolley drove through it.
            Vec3::new(
                bridge - size::TROLLEY_DRIVE_REACH - size::TRAVEL_FLAG[2] - 60.0,
                girder_top - size::GIRDER_DEPTH,
                mark.position_m * 1000.0 - size::TRAVEL_FLAG[0] * 0.5,
            ),
            Vec3::new(
                size::TRAVEL_FLAG[2],
                size::TRAVEL_FLAG[1],
                size::TRAVEL_FLAG[0],
            ),
            tint_of(mark.kind),
        ));
    }
}

/// The box around the hook block alone (a close-up: the sheaves, the block and the top of the
/// hook), centred on the block at its place.
pub fn block_bounds(layout: &CraneLayout, state: &CraneState) -> crate::math::Aabb {
    let (top, _) = block_top_mm(layout, state.hook_m);
    let rope_x = state.bridge_m.clamp(0.0, layout.runway_m) * 1000.0 + size::ROPE_OFFSET;
    let z = state.trolley_m.clamp(0.0, layout.span_m) * 1000.0;
    let pad = 500.0;
    crate::math::Aabb::new(
        Vec3::new(rope_x - pad, top - size::BLOCK[1] - 250.0, z - pad),
        Vec3::new(rope_x + pad, top + 250.0, z + pad),
    )
}

/// The box around the drum, the rope, the hook block and the load: what a camera frames to look at
/// the hook rather than at the whole crane.
pub fn hook_bounds(layout: &CraneLayout, state: &CraneState) -> crate::math::Aabb {
    let (top, _) = block_top_mm(layout, state.hook_m);
    let rope_x = state.bridge_m.clamp(0.0, layout.runway_m) * 1000.0 + size::ROPE_OFFSET;
    let z = state.trolley_m.clamp(0.0, layout.span_m) * 1000.0;
    let hook_h = crate::crane_parts::entry(crate::crane_parts::Part::Hook {
        h: crate::crane_parts::mm(size::HOOK[1]),
    })
    .size
    .y;
    let hanging = state
        .user
        .as_ref()
        .filter(|u| !u.hook.is_empty())
        .map_or(size::BLOCK[1] + hook_h, |u| u.hook_height);
    let bottom = top
        - hanging
        - layout
            .load_m
            .map_or(0.0, |[_, h, _]| size::SLING + h * 1000.0);
    let pad = 1500.0 + rope_length_mm(layout, state.hook_m) * 0.3;
    crate::math::Aabb::new(
        Vec3::new(rope_x - pad, bottom.min(top) - 300.0, z - pad),
        Vec3::new(
            rope_x + pad,
            drum_underside_mm(layout) + size::DRUM[1] * 1.3,
            z + pad,
        ),
    )
}

/// The box around the crane without its floor and the columns under the runway: what a camera
/// frames to see the machine.
pub fn machine_bounds(scene: &Scene) -> crate::math::Aabb {
    let mut b = crate::math::Aabb::EMPTY;
    let machine = |i: &&Item| {
        i.id.kind != ItemKind::Plate && !(RAW_COLUMN..RAW_COLUMN + 1000).contains(&i.id.raw)
    };
    for it in scene.items.iter().filter(machine) {
        b = b.union(&scene.world_bounds(it));
    }
    if b.is_empty() { scene.bounds() } else { b }
}

/// The scene as the shared handle the widget takes.
pub fn shared(layout: &CraneLayout, state: &CraneState) -> Arc<Scene> {
    Arc::new(build(layout, state))
}

/// Whether every part that rides with the trolley (body, drum, drives, cheeks, wheels, rope and
/// block) stays clear of the trolley's end-limit flags in `scene`, a built generic crane. `None`
/// when the scene has no such flag. The girder and the walkway stand still and are not asked.
/// The flag is a picture of where the model's end limit is (model), not a safety device.
pub fn trolley_clear_of_limit_flags(scene: &Scene) -> Option<bool> {
    flags_clear_of(scene, rides_with_trolley)
}

/// Whether the trolley and what it carries stay clear of the two end trucks and their buffers in
/// `scene`, a built generic crane: the trolley stops short of the girder's ends.
pub fn trolley_clear_of_end_trucks(scene: &Scene) -> bool {
    let trucks = |raw: u64| {
        [RAW_TRUCK, RAW_TRUCK + 100].contains(&raw) || (RAW_BUFFER..RAW_BUFFER + 4).contains(&raw)
    };
    let hit = |a: &novo_scene3d::math::Aabb, b: &novo_scene3d::math::Aabb| {
        a.min.x < b.max.x
            && a.max.x > b.min.x
            && a.min.y < b.max.y
            && a.max.y > b.min.y
            && a.min.z < b.max.z
            && a.max.z > b.min.z
    };
    !scene
        .items
        .iter()
        .filter(|i| rides_with_trolley(i.id.raw))
        .any(|a| {
            let x = scene.world_bounds(a);
            scene
                .items
                .iter()
                .filter(|i| trucks(i.id.raw))
                .any(|b| hit(&x, &scene.world_bounds(b)))
        })
}

/// The ids of the parts of a generic crane that ride with the trolley.
fn rides_with_trolley(raw: u64) -> bool {
    {
        [
            RAW_TROLLEY,
            RAW_DRUM,
            RAW_ROPE,
            RAW_BLOCK,
            RAW_HOOK,
            RAW_SHEAVE,
        ]
        .contains(&raw)
            || (RAW_TROLLEY_WHEEL..RAW_TROLLEY_WHEEL + 10).contains(&raw)
            || (RAW_HOIST_DRIVE..RAW_HOIST_DRIVE + 2).contains(&raw)
            || (RAW_TROLLEY_DRIVE..RAW_TROLLEY_DRIVE + 2).contains(&raw)
            || (RAW_PLATE..RAW_PLATE + 2).contains(&raw)
    }
}

/// [`trolley_clear_of_limit_flags`] for any crane scene: `moving` says which item ids ride with
/// the trolley.
pub(crate) fn flags_clear_of(scene: &Scene, moving: impl Fn(u64) -> bool) -> Option<bool> {
    let flags: Vec<_> = scene
        .items
        .iter()
        .filter(|i| (RAW_TROLLEY_FLAG..RAW_TROLLEY_FLAG + 100).contains(&i.id.raw))
        .collect();
    if flags.is_empty() {
        return None;
    }
    let hit = |a: &novo_scene3d::math::Aabb, b: &novo_scene3d::math::Aabb| {
        a.min.x < b.max.x
            && a.max.x > b.min.x
            && a.min.y < b.max.y
            && a.max.y > b.min.y
            && a.min.z < b.max.z
            && a.max.z > b.min.z
    };
    Some(!flags.iter().any(|f| {
        let fb = scene.world_bounds(f);
        scene
            .items
            .iter()
            .filter(|i| moving(i.id.raw))
            .any(|i| hit(&scene.world_bounds(i), &fb))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(scene: &Scene, raw: u64) -> &Item {
        scene
            .items
            .iter()
            .find(|i| i.id.raw == raw)
            .unwrap_or_else(|| panic!("no item {raw}"))
    }

    #[test]
    fn a_box_item_covers_the_world_box_it_was_made_from() {
        let it = boxed(
            1,
            ItemKind::Other,
            Vec3::new(100.0, 200.0, 300.0),
            Vec3::new(10.0, 20.0, 30.0),
            [1, 2, 3],
        );
        let s = Scene::new(PlateFrame {
            width: 1.0,
            height: 1.0,
        });
        let b = s.world_bounds(&it);
        for (got, want) in [
            (b.min, Vec3::new(100.0, 200.0, 300.0)),
            (b.max, Vec3::new(110.0, 220.0, 330.0)),
        ] {
            assert!((got - want).length() < 1e-3, "{got} vs {want}");
        }
    }

    #[test]
    fn the_hook_block_rises_one_millimetre_per_millimetre_of_hook_height() {
        let l = CraneLayout::default();
        let at = |h: f32| {
            let s = build(
                &l,
                &CraneState {
                    hook_m: h,
                    ..Default::default()
                },
            );
            let b = s.world_bounds(item(&s, RAW_BLOCK));
            b.max.y
        };
        assert!((at(0.0) - l.hook_start_m * 1000.0).abs() < 1e-2);
        assert!((at(1.5) - at(0.0) - 1500.0).abs() < 1e-2);
        assert!((at(0.0) - at(-0.5) - 500.0).abs() < 1e-2);
    }

    #[test]
    fn the_rope_runs_from_the_drum_to_the_top_of_the_block() {
        let l = CraneLayout::default();
        let s = build(
            &l,
            &CraneState {
                hook_m: 1.0,
                ..Default::default()
            },
        );
        let rope = s.world_bounds(item(&s, RAW_ROPE));
        let block = s.world_bounds(item(&s, RAW_BLOCK));
        assert!((rope.min.y - block.max.y).abs() < 1.0);
        assert!((rope.max.y - drum_underside_mm(&l)).abs() < 1.0);
    }

    #[test]
    fn a_hook_height_above_the_drum_is_held_there_and_reported() {
        let l = CraneLayout::default();
        let (top, clamped) = block_top_mm(&l, 100.0);
        assert!(clamped);
        assert!((top - drum_underside_mm(&l)).abs() < 1e-3);
        let (_, clamped) = block_top_mm(&l, 0.5);
        assert!(!clamped);
        // And below the floor: the load rests on it, no warning.
        let (top, clamped) = block_top_mm(&l, -100.0);
        assert!(!clamped);
        let s = build(
            &l,
            &CraneState {
                hook_m: -100.0,
                ..Default::default()
            },
        );
        assert!(s.world_bounds(item(&s, RAW_LOAD)).min.y >= -0.5);
        assert!(top > size::BLOCK[1]);
        let l = CraneLayout { load_m: None, ..l };
        let s = build(
            &l,
            &CraneState {
                hook_m: -100.0,
                ..Default::default()
            },
        );
        assert!(s.world_bounds(item(&s, RAW_HOOK)).min.y >= -0.5);
    }

    #[test]
    fn the_block_close_up_is_small_and_holds_the_block() {
        let l = CraneLayout::default();
        let st = CraneState {
            hook_m: 0.5,
            ..Default::default()
        };
        let near = block_bounds(&l, &st);
        let far = hook_bounds(&l, &st);
        let s = build(&l, &st);
        let b = s.world_bounds(item(&s, RAW_BLOCK));
        assert!(near.min.x <= b.min.x && near.max.x >= b.max.x);
        assert!(near.min.y <= b.min.y && near.max.y >= b.max.y);
        assert!(near.min.z <= b.min.z && near.max.z >= b.max.z);
        assert!(near.max.y - near.min.y < (far.max.y - far.min.y) * 0.5);
    }

    #[test]
    fn the_sheaves_stay_inside_the_hook_block_while_they_turn() {
        let l = CraneLayout::default();
        for hook_m in [0.0, 0.37, 1.1, 2.9] {
            let s = build(
                &l,
                &CraneState {
                    hook_m,
                    ..Default::default()
                },
            );
            let b = s.world_bounds(item(&s, RAW_BLOCK));
            for k in 0..2 {
                let w = s.world_bounds(item(&s, RAW_SHEAVE + k));
                assert!(
                    w.min.z >= b.min.z - 0.5 && w.max.z <= b.max.z + 0.5,
                    "{w:?} {b:?}"
                );
                assert!(w.min.x >= b.min.x - 0.5 && w.max.x <= b.max.x + 0.5);
                assert!(w.min.y >= b.min.y - 0.5 && w.max.y <= b.max.y + 0.5);
            }
        }
    }

    #[test]
    fn a_clamped_hook_turns_the_block_red_like_a_warning() {
        let l = CraneLayout::default();
        let tint = |hook_m: f32, warning: bool| {
            let s = build(
                &l,
                &CraneState {
                    hook_m,
                    warning,
                    ..Default::default()
                },
            );
            item(&s, RAW_BLOCK).tint
        };
        assert_eq!(tint(0.0, false), Some(BLOCK_OK));
        assert_eq!(tint(0.0, true), Some(BLOCK_WARN));
        assert_eq!(tint(100.0, false), Some(BLOCK_WARN));
    }

    #[test]
    fn bridge_and_trolley_move_the_girder_and_the_trolley() {
        let l = CraneLayout::default();
        let s = build(
            &l,
            &CraneState {
                bridge_m: 6.0,
                trolley_m: 2.5,
                ..Default::default()
            },
        );
        let girder = s.world_bounds(item(&s, RAW_GIRDER));
        assert!(((girder.min.x + girder.max.x) * 0.5 - 6000.0).abs() < 1e-2);
        assert!((girder.max.z - girder.min.z - l.span_m * 1000.0).abs() < 1e-2);
        let trolley = s.world_bounds(item(&s, RAW_TROLLEY));
        assert!(((trolley.min.z + trolley.max.z) * 0.5 - 2500.0).abs() < 1e-2);
        // The rope follows the trolley.
        let block = s.world_bounds(item(&s, RAW_BLOCK));
        assert!(((block.min.z + block.max.z) * 0.5 - 2500.0).abs() < 1e-2);
    }

    #[test]
    fn positions_outside_the_runway_are_held_at_its_ends() {
        let l = CraneLayout::default();
        let s = build(
            &l,
            &CraneState {
                bridge_m: -4.0,
                trolley_m: 99.0,
                ..Default::default()
            },
        );
        let girder = s.world_bounds(item(&s, RAW_GIRDER));
        assert!(((girder.min.x + girder.max.x) * 0.5).abs() < 1e-2);
        let trolley = s.world_bounds(item(&s, RAW_TROLLEY));
        assert!(((trolley.min.z + trolley.max.z) * 0.5 - l.span_m * 1000.0).abs() < 1e-2);
    }

    #[test]
    fn travel_limits_stand_on_the_beam_and_on_the_girder_and_outside_ones_are_skipped() {
        let l = CraneLayout::default();
        let s = build(
            &l,
            &CraneState {
                bridge_m: 4.0,
                bridge_limits: vec![
                    TravelMark {
                        position_m: 9.0,
                        kind: LimitFlag::Upper,
                    },
                    TravelMark {
                        position_m: l.runway_m + 1.0,
                        kind: LimitFlag::Lower,
                    },
                ],
                trolley_limits: vec![TravelMark {
                    position_m: 2.5,
                    kind: LimitFlag::Lower,
                }],
                ..Default::default()
            },
        );
        let b = s.world_bounds(item(&s, RAW_BRIDGE_FLAG));
        assert!(((b.min.x + b.max.x) * 0.5 - 9000.0).abs() < 1e-2);
        assert!((b.min.y - l.rail_m * 1000.0).abs() < 1e-2);
        assert_eq!(item(&s, RAW_BRIDGE_FLAG).tint, Some(UPPER_FLAG));
        assert!(
            s.items.iter().all(|i| i.id.raw != RAW_BRIDGE_FLAG + 1),
            "a limit beyond the runway is not drawn"
        );
        let t = s.world_bounds(item(&s, RAW_TROLLEY_FLAG));
        assert!(((t.min.z + t.max.z) * 0.5 - 2500.0).abs() < 1e-2);
        // Beside the girder (centre line 4000), not on it.
        assert!(t.max.x < 4000.0 - size::TROLLEY_DRIVE_REACH);
        assert_eq!(item(&s, RAW_TROLLEY_FLAG).tint, Some(LOWER_FLAG));
    }

    #[test]
    fn the_trolley_drives_past_its_end_limit_flag_without_touching_it() {
        let l = CraneLayout::default();
        for at in [0.5, 2.5, l.span_m - 0.5, 10.15, 9.0, 9.5, 10.5, 11.0] {
            let s = build(
                &l,
                &CraneState {
                    bridge_m: 4.0,
                    trolley_m: at,
                    trolley_limits: vec![TravelMark {
                        position_m: if at > 8.9 { 10.0 } else { at },
                        kind: LimitFlag::Lower,
                    }],
                    ..Default::default()
                },
            );
            assert_eq!(
                trolley_clear_of_limit_flags(&s),
                Some(true),
                "a moving part passes through the flag at {at} m"
            );
        }
    }

    #[test]
    fn every_limit_gets_a_flag_at_its_height() {
        let l = CraneLayout::default();
        let s = build(
            &l,
            &CraneState {
                limits: vec![
                    LimitMark {
                        height_m: 2.0,
                        kind: LimitFlag::Upper,
                    },
                    LimitMark {
                        height_m: -1.0,
                        kind: LimitFlag::Lower,
                    },
                ],
                ..Default::default()
            },
        );
        let up = s.world_bounds(item(&s, RAW_FLAG));
        let down = s.world_bounds(item(&s, RAW_FLAG + 1));
        assert!(((up.min.y + up.max.y) * 0.5 - (l.hook_start_m + 2.0) * 1000.0).abs() < 1e-2);
        assert!(((down.min.y + down.max.y) * 0.5 - (l.hook_start_m - 1.0) * 1000.0).abs() < 1e-2);
        assert_eq!(item(&s, RAW_FLAG).tint, Some(UPPER_FLAG));
        assert_eq!(item(&s, RAW_FLAG + 1).tint, Some(LOWER_FLAG));
    }

    #[test]
    fn the_load_hangs_below_the_hook_and_goes_when_switched_off() {
        let mut l = CraneLayout::default();
        let s = build(&l, &CraneState::default());
        let hook = s.world_bounds(item(&s, RAW_HOOK));
        let load = s.world_bounds(item(&s, RAW_LOAD));
        assert!(load.max.y < hook.min.y);
        l.load_m = None;
        let s = build(&l, &CraneState::default());
        assert!(s.items.iter().all(|i| i.id.raw != RAW_LOAD));
    }

    #[test]
    fn the_hook_box_holds_the_block_the_load_and_the_drum() {
        let l = CraneLayout::default();
        let st = CraneState {
            hook_m: 1.0,
            ..Default::default()
        };
        let s = build(&l, &st);
        let hb = hook_bounds(&l, &st);
        for raw in [RAW_BLOCK, RAW_LOAD, RAW_DRUM, RAW_HOOK] {
            let b = s.world_bounds(item(&s, raw));
            assert!(
                hb.min.y <= b.min.y && hb.max.y >= b.max.y,
                "item {raw} outside the hook box"
            );
        }
        // It is far smaller than the crane.
        let all = s.bounds();
        assert!(hb.max.x - hb.min.x < (all.max.x - all.min.x) * 0.5);
    }

    #[test]
    fn a_swing_moves_the_block_along_the_travel_direction_and_keeps_the_rope_length() {
        let l = CraneLayout::default();
        let rope = rope_length_mm(&l, 0.0);
        let at = |swing: [f32; 2]| {
            let s = build(
                &l,
                &CraneState {
                    swing_rad: swing,
                    ..Default::default()
                },
            );
            let b = s.world_bounds(item(&s, RAW_BLOCK));
            (
                (b.min.x + b.max.x) * 0.5,
                b.max.y,
                (b.min.z + b.max.z) * 0.5,
            )
        };
        let (x0, y0, z0) = at([0.0, 0.0]);
        let (x1, y1, z1) = at([0.2, 0.0]);
        let (x2, _, z2) = at([0.0, -0.2]);
        assert!((x1 - x0 - rope * 0.2_f32.sin()).abs() < 1.0);
        assert!((z1 - z0).abs() < 1e-2);
        assert!(y1 > y0, "a swung block hangs higher");
        assert!((x2 - x0).abs() < 1e-2);
        assert!((z2 - z0 + rope * 0.2_f32.sin()).abs() < 1.0);
        // The distance from the drum to the block top is the rope length at any angle.
        let drum = drum_underside_mm(&l);
        let reach = ((x1 - x0).powi(2) + (drum - y1).powi(2)).sqrt();
        assert!((reach - rope).abs() < 1.0, "{reach} vs {rope}");
    }

    #[test]
    fn a_wild_swing_never_lifts_the_block_above_the_drum() {
        let (dx, drop, dz) = swung_offset_mm(2000.0, [1.5, 1.5]);
        assert!(drop > 0.0 && drop.is_finite());
        assert!((dx * dx + drop * drop + dz * dz).sqrt() <= 2001.0);
        let (_, drop, _) = swung_offset_mm(0.0, [0.5, 0.5]);
        assert_eq!(drop, 0.0);
    }

    #[test]
    fn a_very_low_rail_does_not_panic() {
        let l = CraneLayout {
            rail_m: 0.1,
            ..Default::default()
        };
        let (top, _) = block_top_mm(&l, 1.0);
        assert!(top.is_finite());
        let _ = build(&l, &CraneState::default());
    }

    #[test]
    fn the_block_hangs_on_two_falls_that_end_at_its_top() {
        let l = CraneLayout::default();
        let s = build(&l, &CraneState::default());
        let a = s.world_bounds(item(&s, RAW_ROPE));
        let b = s.world_bounds(item(&s, RAW_ROPE2));
        // Same height, one fall each side of the trolley's line, a fall spacing apart.
        assert!((a.min.y - b.min.y).abs() < 1e-2 && (a.max.y - b.max.y).abs() < 1e-2);
        let (za, zb) = ((a.min.z + a.max.z) * 0.5, (b.min.z + b.max.z) * 0.5);
        assert!((zb - za - size::FALL_SPACING).abs() < 1.0, "{za} {zb}");
    }

    #[test]
    fn wheels_turn_with_the_travel_of_the_bridge_the_trolley_and_the_hook() {
        let l = CraneLayout::default();
        let angle = |s: &Scene, raw: u64| {
            let (axis, a) = item(s, raw).pose.rotation.to_axis_angle();
            (axis, a)
        };
        let at = |bridge: f32, trolley: f32, hook: f32| {
            build(
                &l,
                &CraneState {
                    bridge_m: bridge,
                    trolley_m: trolley,
                    hook_m: hook,
                    ..Default::default()
                },
            )
        };
        let (a, b) = (at(1.0, 2.0, 0.0), at(1.5, 2.0, 0.0));
        let turn = |s: &Scene| item(s, RAW_TRUCK_WHEEL).pose.rotation;
        assert!(
            turn(&a).angle_between(turn(&b)) > 0.1,
            "a truck wheel turns"
        );
        let (a, b) = (at(1.0, 2.0, 0.0), at(1.0, 2.5, 0.0));
        let turn = |s: &Scene| item(s, RAW_TROLLEY_WHEEL).pose.rotation;
        assert!(
            turn(&a).angle_between(turn(&b)) > 0.1,
            "a trolley wheel turns"
        );
        let (a, b) = (at(1.0, 2.0, 0.0), at(1.0, 2.0, 0.5));
        let turn = |s: &Scene| item(s, RAW_DRUM).pose.rotation;
        assert!(turn(&a).angle_between(turn(&b)) > 0.1, "the drum turns");
        // Still: nothing turns on its own.
        let (a, b) = (at(1.0, 2.0, 0.0), at(1.0, 2.0, 0.0));
        assert_eq!(angle(&a, RAW_TRUCK_WHEEL), angle(&b, RAW_TRUCK_WHEEL));
    }

    #[test]
    fn a_wheel_turns_one_round_per_circumference_of_travel() {
        let l = CraneLayout::default();
        let r = size::TRUCK_WHEEL * 0.5;
        let circ = std::f32::consts::TAU * r;
        let rot = |bridge_m: f32| {
            let s = build(
                &l,
                &CraneState {
                    bridge_m,
                    ..Default::default()
                },
            );
            item(&s, RAW_TRUCK_WHEEL).pose.rotation
        };
        // One circumference further on is the same orientation.
        assert!(rot(2.0).angle_between(rot(2.0 + circ / 1000.0)) < 1e-2);
    }

    #[test]
    fn the_crane_items_are_meshes_the_view_can_build_from_the_scene_alone() {
        let s = build(&CraneLayout::default(), &CraneState::default());
        let mut lib = crate::mesh::MeshLibrary::new();
        crate::crane_parts::ensure(&mut lib, &s);
        for it in &s.items {
            if let Shape::Part(k) = it.shape {
                assert!(lib.get(k).is_some(), "item {} has no mesh", it.id.raw);
            }
        }
        assert!(lib.len() >= 10);
        // A bounded drawing cost: the whole crane stays under a quarter million triangles.
        let tris: usize = s
            .items
            .iter()
            .filter_map(|i| match i.shape {
                Shape::Part(k) => lib.get(k).map(|g| g.lods[0].triangles()),
                _ => Some(12),
            })
            .sum();
        assert!(tris < 250_000, "{tris} triangles");
    }

    #[test]
    fn the_whole_crane_has_bounds_and_unique_ids() {
        let s = build(&CraneLayout::default(), &CraneState::default());
        assert!(!s.bounds().is_empty());
        let mut ids: Vec<_> = s.items.iter().map(|i| (i.id.kind, i.id.raw)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn state_lamps_take_their_colour_from_the_state() {
        let tint = |lamps: [Lamp; 2], k: u64| {
            let st = CraneState {
                lamps,
                ..Default::default()
            };
            let s = build(&CraneLayout::default(), &st);
            s.items
                .iter()
                .find(|i| i.id.raw == RAW_LAMP + k)
                .and_then(|i| i.tint)
        };
        assert_eq!(tint([Lamp::Off; 2], 0), Some(Lamp::Off.tint()));
        assert_eq!(tint([Lamp::Green, Lamp::Red], 0), Some(Lamp::Green.tint()));
        assert_eq!(tint([Lamp::Green, Lamp::Red], 1), Some(Lamp::Red.tint()));
        assert_ne!(Lamp::Amber.tint(), Lamp::Green.tint());
    }

    #[test]
    fn slack_rope_lies_on_the_floor_only_when_there_is_slack() {
        let pieces = |slack_m: f32| {
            let st = CraneState {
                slack_m,
                ..Default::default()
            };
            let s = build(&CraneLayout::default(), &st);
            s.items
                .iter()
                .filter(|i| (RAW_SLACK..RAW_SLACK + 100).contains(&i.id.raw))
                .count()
        };
        assert_eq!(pieces(0.0), 0);
        assert_eq!(pieces(0.3), 1);
        assert_eq!(pieces(3.0), 5);
        assert_eq!(pieces(100.0), SLACK_PIECES_MAX);
    }

    #[test]
    fn at_either_end_stop_the_trolley_does_not_touch_the_end_trucks_or_their_buffers() {
        let l = CraneLayout::default();
        let m = size::TROLLEY_END_CLEARANCE / 1000.0;
        let trucks = |raw: u64| {
            [RAW_TRUCK, RAW_TRUCK + 100].contains(&raw)
                || (RAW_BUFFER..RAW_BUFFER + 4).contains(&raw)
        };
        let moving = |raw: u64| {
            [
                RAW_TROLLEY,
                RAW_DRUM,
                RAW_ROPE,
                RAW_BLOCK,
                RAW_HOOK,
                RAW_SHEAVE,
            ]
            .contains(&raw)
                || (RAW_TROLLEY_WHEEL..RAW_TROLLEY_WHEEL + 4).contains(&raw)
                || (RAW_HOIST_DRIVE..RAW_HOIST_DRIVE + 2).contains(&raw)
                || (RAW_TROLLEY_DRIVE..RAW_TROLLEY_DRIVE + 2).contains(&raw)
                || (RAW_PLATE..RAW_PLATE + 2).contains(&raw)
        };
        for at in [m, l.span_m - m] {
            let s = build(
                &l,
                &CraneState {
                    bridge_m: 4.0,
                    trolley_m: at,
                    ..Default::default()
                },
            );
            for a in s.items.iter().filter(|i| moving(i.id.raw)) {
                for b in s.items.iter().filter(|i| trucks(i.id.raw)) {
                    let (x, y) = (s.world_bounds(a), s.world_bounds(b));
                    let hit = x.min.x < y.max.x
                        && x.max.x > y.min.x
                        && x.min.y < y.max.y
                        && x.max.y > y.min.y
                        && x.min.z < y.max.z
                        && x.max.z > y.min.z;
                    assert!(
                        !hit,
                        "part {} runs into part {} at {at} m",
                        a.id.raw, b.id.raw
                    );
                }
            }
        }
    }
}
