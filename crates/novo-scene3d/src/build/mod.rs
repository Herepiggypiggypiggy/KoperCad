//! Scene builder: turns a cabinet (plate, rails, ducts, devices, door and
//! routed wires) into a [`Scene`]. Pure geometry over `novo-layout` types;
//! [`model`] reads the project into the inputs. Contract and axes:
//! `docs/design/3d-view.md` sections 4 and 5.
//!
//! Heights (mm, off the plate surface): a 35 x 7.5 rail stands 7.5 (crown on the plate, open side out); a device
//! on a rail has its back on the rail's top, 7.5, and off a rail at 0. A
//! missing device depth is 60 mm and a missing duct section 40 x 60 mm; both
//! are marked `GuessedSize` instead of being drawn as zero.

mod door_devices;
#[cfg(test)]
mod door_devices_tests;
pub mod lineup;
pub mod model;

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use glam::{Quat, Vec3};
use novo_layout::state::CabinetLayout;

use crate::appearance::DeviceClass;
use crate::scene::{
    Group, GroupId, Item, ItemId, ItemKind, Mark, PlateFrame, Pose, Profile, Scene, Shape, Wire,
};

/// Thickness of the mounting plate, behind the plate surface (z < 0).
pub const PLATE_THICKNESS_MM: f64 = 3.0;
/// Standard 35 x 7.5 mm top-hat rail.
pub const DIN_RAIL_WIDTH_MM: f64 = 35.0;
pub const DIN_RAIL_HEIGHT_MM: f64 = 7.5;
/// Section assumed for a duct whose width or height is unknown (width, height).
pub const DEFAULT_DUCT_MM: (f64, f64) = (40.0, 60.0);
/// Depth assumed for a device whose part has none.
pub const DEFAULT_DEPTH_MM: f64 = 60.0;
/// Height off the plate of a wire in free air.
pub const FREE_AIR_Z_MM: f64 = 15.0;
/// Thickness of the door panel.
pub const DOOR_THICKNESS_MM: f64 = 2.0;
/// Depth of the enclosure when nothing else says so.
pub const DEFAULT_ENCLOSURE_DEPTH_MM: f64 = 250.0;
/// Drawn diameter of a wire with no cross-section.
pub const WIRE_DIAMETER_MM: f64 = 3.0;
/// The hinge group of the door.
pub const DOOR_HINGE: GroupId = GroupId(1);

/// A device's depth, from its part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Depth {
    pub mm: f64,
    pub guessed: bool,
}

impl Depth {
    pub fn from_part(depth: Option<f64>) -> Depth {
        match depth {
            Some(d) if d > 0.0 => Depth {
                mm: d,
                guessed: false,
            },
            _ => Depth {
                mm: DEFAULT_DEPTH_MM,
                guessed: true,
            },
        }
    }
}

/// Which side the door is hinged on, seen from the front (from the door).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HingeSide {
    #[default]
    Left,
    Right,
}

/// The door as far as the model knows it. `open_deg` is 0 for closed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoorSpec {
    pub hinge: HingeSide,
    pub open_deg: f64,
}

/// The enclosure shell. The interior is taken to be as wide and high as the
/// plate; depth is from the plate surface to the inside of the door.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shell {
    pub depth: f64,
    pub door: Option<DoorSpec>,
    /// The real body of a chosen enclosure; `None` draws the box of the
    /// plate and `depth` as before.
    pub body: Option<Body>,
}

/// Outside of a chosen enclosure and the inside the door closes over, in
/// millimetres. The plate is taken to sit in the middle of the inside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub wall: f64,
    /// Back wall to plate surface.
    pub setback: f64,
}

/// A door on a real body stands this far off the body's front face, so the
/// two translucent faces never share a plane (they would flicker).
pub const BODY_DOOR_GAP_MM: f64 = 0.5;

impl Default for Shell {
    fn default() -> Shell {
        Shell {
            depth: DEFAULT_ENCLOSURE_DEPTH_MM,
            door: Some(DoorSpec {
                hinge: HingeSide::Left,
                open_deg: 0.0,
            }),
            body: None,
        }
    }
}

/// How a wire was routed; the same split as the routing engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireKind {
    Ducted,
    FreeAir,
}

/// The insulation colour of a wire: a body colour and, for a bi-colour wire,
/// a stripe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireColour {
    pub body: [u8; 3],
    pub stripe: Option<[u8; 3]>,
}

/// A routed wire: the plate path of a route and the ids of the ducts it lies
/// in. A route of `novo-routing` converts 1:1. Paths are horizontal or
/// vertical runs, as the routing engine makes them.
#[derive(Debug, Clone, PartialEq)]
pub struct WireInput {
    pub id: u64,
    pub kind: WireKind,
    pub points: Vec<(f64, f64)>,
    /// The height above the plate of each point, mm, when it is known (the terminal's height at the
    /// ends, the duct's between): the wire then rises and falls from its terminals into the duct
    /// instead of lying at one height. Empty, or not one per point, draws it at duct height.
    pub heights: Vec<f64>,
    pub ducts: Vec<u64>,
    pub diameter_mm: Option<f64>,
    /// The index of the point that sits at a cable entry, if the wire leaves the cabinet there:
    /// that end is drawn at the height of the gland ([`GLAND_Z_MM`]).
    pub gland_end: Option<usize>,
    /// The wire's own colour; `None` draws it in the neutral grey of a wire
    /// whose colour is not known.
    pub colour: Option<WireColour>,
}

/// A duct on the plate. `(x, y)` is the start, as on the model's `Rail`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuctShape {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub length: f64,
    pub vertical: bool,
    /// Width across the plate and height off it; 0 while unknown.
    pub width: f64,
    pub height: f64,
}

/// Colour of a busbar (copper).
pub const BUSBAR_TINT: [u8; 3] = [200, 120, 60];

/// What the scene needs beyond the 2D layout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs {
    pub depths: BTreeMap<u64, Depth>,
    pub ducts: Vec<DuctShape>,
    /// Busbars: `width` x `height` is the bar section; drawn as a solid copper box.
    pub busbars: Vec<DuctShape>,
    /// Device labels, for example `-K1`.
    pub labels: BTreeMap<u64, Arc<str>>,
    /// Device family by id; drives the body colour.
    pub classes: BTreeMap<u64, DeviceClass>,
    /// Terminal strips with protective-earth terminals: the stretches of the
    /// strip they take as fractions from 0 to 1 in reading order.
    pub pe_runs: BTreeMap<u64, Vec<(f32, f32)>>,
}

/// Builder options.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    pub shell: Shell,
    pub wires: Vec<WireInput>,
}

fn line_item(
    id: ItemId,
    profile: Profile,
    (x, y): (f64, f64),
    length: f64,
    vertical: bool,
    section: (f64, f64),
    frame: &PlateFrame,
) -> Item {
    // The item's local X runs along the line; the origin is the middle of the
    // back face, so the centre of the line on the plate surface.
    let (cx, cy) = if vertical {
        (x, y + length / 2.0)
    } else {
        (x + length / 2.0, y)
    };
    let rotation = if vertical {
        Quat::from_rotation_z(FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    Item::new(
        id,
        Shape::Profile(profile),
        Pose {
            translation: frame.world(cx, cy, 0.0),
            rotation,
        },
        Vec3::new(length as f32, section.0 as f32, section.1 as f32),
    )
}

/// Builds the scene of one cabinet. Item order is fixed (shell, plate,
/// rails, ducts, devices, door), each group by id; wires follow in the given
/// order. Ids are unique per kind, which is asserted in debug builds.
pub fn from_layout(layout: &CabinetLayout, inputs: &Inputs, options: &Options) -> Scene {
    let plate = &layout.plate;
    let frame = PlateFrame {
        width: plate.width as f32,
        height: plate.height as f32,
    };
    let mut scene = Scene::new(frame);
    let depth = options.shell.depth.max(0.0);
    let centre = |z: f64| frame.world(plate.width / 2.0, plate.height / 2.0, z);

    // Back of the body to the front of the door, plate surface at z = 0.
    let mut shell = match options.shell.body {
        Some(b) => Item::new(
            ItemId::new(ItemKind::Enclosure, 0),
            Shape::Box,
            Pose::at(centre(-(b.setback + b.wall))),
            Vec3::new(
                b.width as f32,
                b.height as f32,
                (depth + b.setback + b.wall) as f32,
            ),
        ),
        None => Item::new(
            ItemId::new(ItemKind::Enclosure, 0),
            Shape::Box,
            Pose::at(centre(0.0)),
            Vec3::new(frame.width, frame.height, depth as f32),
        ),
    };
    shell.translucent = true;
    scene.push(shell);
    scene.push(Item::new(
        ItemId::new(ItemKind::Plate, 0),
        Shape::Box,
        Pose::at(centre(-PLATE_THICKNESS_MM)),
        Vec3::new(frame.width, frame.height, PLATE_THICKNESS_MM as f32),
    ));

    let mut rails: Vec<_> = layout.rails.iter().collect();
    rails.sort_by_key(|r| r.id);
    for r in rails {
        scene.push(line_item(
            ItemId::new(ItemKind::Rail, r.id),
            Profile::TopHat35x7_5,
            (r.x, r.y),
            r.length,
            r.vertical,
            (DIN_RAIL_WIDTH_MM, DIN_RAIL_HEIGHT_MM),
            &frame,
        ));
    }

    let mut ducts = inputs.ducts.clone();
    ducts.sort_by_key(|d| d.id);
    for d in &ducts {
        let guessed = d.width <= 0.0 || d.height <= 0.0;
        let section = if guessed {
            DEFAULT_DUCT_MM
        } else {
            (d.width, d.height)
        };
        let mut item = line_item(
            ItemId::new(ItemKind::Duct, d.id),
            Profile::SlottedChannel,
            (d.x, d.y),
            d.length,
            d.vertical,
            section,
            &frame,
        );
        if guessed {
            item.mark = Mark::GuessedSize;
        }
        scene.push(item);
    }

    let mut busbars = inputs.busbars.clone();
    busbars.sort_by_key(|d| d.id);
    for b in &busbars {
        let section = (b.width.max(1.0), b.height.max(1.0));
        let mut item = line_item(
            ItemId::new(ItemKind::Rail, b.id),
            Profile::Channel,
            (b.x, b.y),
            b.length,
            b.vertical,
            section,
            &frame,
        );
        item.shape = Shape::Box;
        item.tint = Some(BUSBAR_TINT);
        item.class_tint = item.tint;
        item.label = Some(Arc::from("Busbar"));
        scene.push(item);
    }

    let report = layout.report();
    let swung = door_devices::swing_marked(layout);
    let mut devices: Vec<_> = layout
        .placements
        .iter()
        .filter(|p| !layout.off_plate.contains_key(&p.id))
        .collect();
    devices.sort_by_key(|p| p.id);
    for p in devices {
        let d = inputs
            .depths
            .get(&p.id)
            .copied()
            .unwrap_or_else(|| Depth::from_part(None));
        let z0 = match p.rail {
            Some(r) if layout.rails.iter().any(|x| x.id == r) => DIN_RAIL_HEIGHT_MM,
            _ => 0.0,
        };
        let f = p.footprint();
        let mut item = Item::new(
            ItemId::new(ItemKind::Device, p.id),
            Shape::Box,
            Pose {
                translation: frame.world(f.x + f.w / 2.0, f.y + f.h / 2.0, z0),
                // R turns the part clockwise seen from the door.
                rotation: if p.rotated {
                    Quat::from_rotation_z(-FRAC_PI_2)
                } else {
                    Quat::IDENTITY
                },
            },
            // Local extents are the unrotated part; the pose turns them.
            Vec3::new(p.size.width as f32, p.size.height as f32, d.mm as f32),
        );
        item.mark = if report.collisions.iter().any(|c| c.0 == p.id || c.1 == p.id) {
            Mark::Collision
        } else if report.outside.contains(&p.id) {
            Mark::Outside
        } else if report.too_close.iter().any(|c| c.0 == p.id || c.1 == p.id) {
            Mark::TooClose
        } else if p.size.guessed || d.guessed {
            Mark::GuessedSize
        } else {
            Mark::None
        };
        if swung.contains(&p.id) {
            item.mark = Mark::Collision;
        }
        item.label = inputs.labels.get(&p.id).cloned();
        item.tint = inputs.classes.get(&p.id).map(|c| c.tint());
        item.class_tint = item.tint;
        item.needs = Some({
            use novo_layout::Side;
            let n = |side| p.need(side) as f32;
            [
                n(Side::Left),
                n(Side::Right),
                n(Side::Above),
                n(Side::Below),
            ]
        });
        if let Some(class) = inputs.classes.get(&p.id)
            && let Some(k) = crate::device_shape::key(*class, item.size)
        {
            item.shape = Shape::Part(k);
            if let Some(runs) = inputs.pe_runs.get(&p.id)
                && let Some(k) =
                    crate::device_shape::add_pe_strip(&mut scene, item.size, runs.clone())
            {
                item.shape = Shape::Part(k);
            }
        }
        scene.push(item);
    }

    if let Some(door) = options.shell.door {
        // On a real body the door covers the whole front, flush with the
        // outside of the box.
        let (door_w, door_h, gap) = options
            .shell
            .body
            .map_or((plate.width, plate.height, 0.0), |b| {
                (b.width, b.height, BODY_DOOR_GAP_MM)
            });
        let left = plate.width / 2.0 - door_w / 2.0;
        let (pivot_x, angle) = match door.hinge {
            // Seen from the front +X is to the right. A left-hinged door
            // swings out (+Z) with a negative turn about +Y.
            HingeSide::Left => (left, -door.open_deg.to_radians()),
            HingeSide::Right => (left + door_w, door.open_deg.to_radians()),
        };
        let mut item = Item::new(
            ItemId::new(ItemKind::Door, 0),
            Shape::Box,
            Pose::at(centre(depth + gap)),
            Vec3::new(door_w as f32, door_h as f32, DOOR_THICKNESS_MM as f32),
        );
        item.translucent = true;
        item.group = Some(DOOR_HINGE);
        scene.push(item);
        scene.groups.push(Group {
            id: DOOR_HINGE,
            pivot: Vec3::new(pivot_x as f32, 0.0, (depth + gap) as f32),
            axis: Vec3::Y,
            angle: angle as f32,
        });
    }

    door_devices::push(&mut scene, layout, inputs, depth, &swung);

    for w in &options.wires {
        push_wire(&mut scene, w, &ducts);
    }
    debug_assert!(unique_ids(&scene), "duplicate id in the scene");
    scene
}

fn unique_ids(scene: &Scene) -> bool {
    let mut seen = std::collections::HashSet::new();
    scene.items.iter().map(|i| i.id).all(|id| seen.insert(id))
        && scene.wires.iter().map(|w| w.id).all(|id| seen.insert(id))
}

/// Height above the plate of the centre of a cable gland in the wall, mm.
pub const GLAND_Z_MM: f64 = 35.0;

/// Wire points are squared: a wire changes height only in a vertical drop, never on a tilted run.
/// The drop happens at the first point, the last point (a terminal or a gland), or the start of a
/// middle run.
fn squared(points: Vec<(f64, f64, f64)>) -> Vec<(f64, f64, f64)> {
    let mut out: Vec<(f64, f64, f64)> = Vec::with_capacity(points.len() + 4);
    let n = points.len();
    for (i, p) in points.iter().copied().enumerate() {
        if let Some(a) = out.last().copied() {
            let moved = (a.0 - p.0).abs() > 0.05 || (a.1 - p.1).abs() > 0.05;
            if moved && (a.2 - p.2).abs() > 0.05 {
                // The last segment drops at its end, on the last terminal or gland.
                if i == n - 1 && n > 2 {
                    out.push((p.0, p.1, a.2));
                } else {
                    out.push((a.0, a.1, p.2));
                }
            }
        }
        out.push(p);
    }
    out
}

/// Height of a wire: halfway up the shallowest duct it lies in, else free air.
fn wire_height(w: &WireInput, ducts: &[DuctShape]) -> f64 {
    match w.kind {
        WireKind::FreeAir => FREE_AIR_Z_MM,
        WireKind::Ducted => w
            .ducts
            .iter()
            .filter_map(|id| ducts.iter().find(|d| d.id == *id))
            .map(|d| {
                if d.height > 0.0 {
                    d.height
                } else {
                    DEFAULT_DUCT_MM.1
                }
            })
            .reduce(f64::min)
            .map_or(FREE_AIR_Z_MM, |h| h / 2.0),
    }
}

/// A wire is a path of points at one height with a tube radius.
fn push_wire(scene: &mut Scene, w: &WireInput, ducts: &[DuctShape]) {
    let z = wire_height(w, ducts);
    let dia = w
        .diameter_mm
        .filter(|d| *d > 0.0)
        .unwrap_or(WIRE_DIAMETER_MM);
    let frame = scene.frame;
    let heights = matches!(w.kind, WireKind::Ducted) && w.heights.len() == w.points.len();
    let raw: Vec<(f64, f64, f64)> = w
        .points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let zi = if w.gland_end == Some(i) {
                GLAND_Z_MM
            } else if heights {
                w.heights[i]
            } else {
                z
            };
            (x, y, zi)
        })
        .collect();
    let points: Vec<Vec3> = squared(raw)
        .into_iter()
        .map(|(x, y, zz)| frame.world(x, y, zz))
        .collect();
    scene.wires.push(Wire {
        id: ItemId::new(ItemKind::Wire, w.id),
        points,
        radius: (dia / 2.0) as f32,
        tint: w.colour.map(|c| c.body),
        stripe: w.colour.and_then(|c| c.stripe),
        // A wire in free air found no duct: flag it like the routing engine does.
        mark: if w.kind == WireKind::FreeAir {
            Mark::Outside
        } else {
            Mark::None
        },
        label: None,
    });
}

/// Devices whose back-to-front extent reaches the inside of the door, with
/// the overshoot in millimetres: the 2D answer to "does the door close".
pub fn reaching_door(scene: &Scene) -> Vec<(u64, f64)> {
    let Some(door) = scene.get(ItemId::new(ItemKind::Door, 0)) else {
        return Vec::new();
    };
    let inner = door.pose.translation.z as f64;
    let mut out: Vec<(u64, f64)> = scene
        .items
        .iter()
        // Devices on the door stand on it, they do not reach it.
        .filter(|i| i.id.kind == ItemKind::Device && i.group != Some(DOOR_HINGE))
        .filter_map(|i| {
            let over = (i.pose.translation.z + i.size.z) as f64 - inner;
            (over >= 0.0).then_some((i.id.raw, over))
        })
        .collect();
    out.sort_by_key(|v| v.0);
    out
}

/// Replaces `current` with `next` and bumps the revision counters the
/// renderer watches: `revision` when items changed, `pose_revision` when only
/// a hinge angle did. An identical scene changes nothing.
pub fn refresh(current: &mut Scene, mut next: Scene) {
    let items_same = current.frame == next.frame
        && current.items == next.items
        && current.wires == next.wires
        && current.groups.len() == next.groups.len()
        && current
            .groups
            .iter()
            .zip(&next.groups)
            .all(|(a, b)| a.id == b.id && a.pivot == b.pivot && a.axis == b.axis);
    let angles_same = items_same
        && current
            .groups
            .iter()
            .zip(&next.groups)
            .all(|(a, b)| a.angle == b.angle);
    next.revision = current.revision + u64::from(!items_same);
    next.pose_revision = current.pose_revision + u64::from(items_same && !angles_same);
    *current = next;
}

#[cfg(test)]
mod tests;
