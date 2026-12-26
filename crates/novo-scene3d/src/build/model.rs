//! The only place the scene builder reads the project: plate, rails, ducts,
//! placements, part depths and device tags, through queries only.

use std::sync::Arc;

use novo_checks::standards::Colour;
use novo_core::{
    CabinetPlacement, Device, DeviceKind, Netlist, PotentialKind, Project, Rail as ModelRail,
    RailKind, StructureId, Value, WireId,
};
use novo_layout::enclosure::{Enclosure, Hinge};
use novo_layout::model::{enclosure_of, load, spec_of, spec_problem};
use novo_routing::Kind;
use novo_routing::model::{route_project, wire_connections};

use super::lineup::{self, Lineup, SectionScene};
use super::{
    Body, Depth, DoorSpec, DuctShape, GLAND_Z_MM, HingeSide, Inputs, Options, Shell, WireColour,
    WireInput, WireKind, from_layout,
};
use crate::appearance::{DeviceClass, KindHint};
use crate::scene::{Item, ItemId, ItemKind, Mark, Pose, Scene, Shape};
use glam::Vec3;

const DEPTH_KEY: &str = "depth_mm";

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        _ => None,
    }
}

/// The depth of a device from the first of its parts that has one.
pub fn device_depth(project: &Project, device: &Device) -> Depth {
    for part in &device.parts {
        if let Some(part) = project.get::<novo_core::Part>(*part)
            && let Some(d) = part.properties.get(DEPTH_KEY).and_then(number)
        {
            return Depth::from_part(Some(d));
        }
    }
    Depth::from_part(None)
}

/// Where the protective-earth terminals of a terminal strip sit along it, as
/// fractions of its length in reading order. Terminals take equal shares: the
/// widths of their parts are not used, so this shows which terminals are PE
/// and in what order, not their exact place. Neighbours merge into one run.
/// Empty for a device that is not a strip or has no PE terminal.
pub fn pe_runs(project: &Project, device: &Device) -> Vec<(f32, f32)> {
    if device.kind != DeviceKind::TerminalStrip {
        return Vec::new();
    }
    // One position per terminal; the levels of a multi-level terminal share it.
    let mut terminals: Vec<_> = project
        .terminals()
        .filter(|t| t.strip == device.id && t.level <= 1)
        .collect();
    terminals.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    let n = terminals.len();
    let mut runs: Vec<(f32, f32)> = Vec::new();
    for (i, t) in terminals.iter().enumerate() {
        if t.kind != novo_core::TerminalKind::ProtectiveEarth {
            continue;
        }
        let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        match runs.last_mut() {
            Some(last) if (last.1 - a).abs() < 1e-6 => last.1 = b,
            _ => runs.push((a, b)),
        }
    }
    runs
}

/// Depths, labels and ducts of an enclosure.
pub fn inputs(project: &Project, id: StructureId) -> Inputs {
    let mut inputs = Inputs::default();
    for p in project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == id)
    {
        if let Some(device) = project.get::<Device>(p.device) {
            inputs
                .depths
                .insert(p.device.raw(), device_depth(project, device));
            let hint = match device.kind {
                DeviceKind::General => KindHint::General,
                DeviceKind::TerminalStrip => KindHint::TerminalStrip,
                DeviceKind::Connector => KindHint::Connector,
                DeviceKind::Plc => KindHint::Plc,
            };
            inputs.classes.insert(
                p.device.raw(),
                DeviceClass::of(hint, device.tag.letter_code()),
            );
            let runs = pe_runs(project, device);
            if !runs.is_empty() {
                inputs.pe_runs.insert(p.device.raw(), runs);
            }
            if let Some(code) = device.tag.device_code() {
                inputs
                    .labels
                    .insert(p.device.raw(), Arc::from(format!("-{code}")));
            }
        }
    }
    for r in project.all::<ModelRail>().filter(|r| r.structure == id) {
        if r.kind == RailKind::Busbar {
            inputs.busbars.push(DuctShape {
                id: r.id.raw(),
                x: r.x,
                y: r.y,
                length: r.length,
                vertical: r.vertical,
                width: r.width,
                height: r.height,
            });
        }
        if r.kind == RailKind::Duct {
            inputs.ducts.push(DuctShape {
                id: r.id.raw(),
                x: r.x,
                y: r.y,
                length: r.length,
                vertical: r.vertical,
                width: r.width,
                height: r.height,
            });
        }
    }
    inputs
}

/// The scene of an enclosure, `None` while it has no plate. Build it again
/// after every edit and hand it to [`super::refresh`].
pub fn scene(project: &Project, id: StructureId, options: &Options) -> Option<Scene> {
    let layout = load(project, id)?;
    let mut scene = from_layout(&layout, &inputs(project, id), options);
    push_glands(project, id, options.shell.body, &mut scene);
    Some(scene)
}

/// Raw ids of the cable entry markers start here, clear of every other item.
const GLAND_ID_BASE: u64 = 1 << 49;
/// Thickness of a gland marker across the wall, mm.
const GLAND_THICKNESS_MM: f64 = 4.0;
/// Brass.
const GLAND_TINT: [u8; 3] = [196, 160, 72];

/// A marker for every cable entry in the wall where its wires end, so a cable that leaves the
/// plate ends at something. An entry that is not on the plate's edge has no wall to sit in.
fn push_glands(project: &Project, id: StructureId, body: Option<Body>, scene: &mut Scene) {
    let Some(plate) = project
        .get::<novo_core::Structure>(id)
        .and_then(|s| s.plate)
    else {
        return;
    };
    let (gx, gy) = body.map_or((0.0, 0.0), |b| wall_gaps(&plate, &b));
    let mut spots: Vec<(String, f64, f64, f64)> = novo_routing::entry::entries(project, id)
        .0
        .into_iter()
        .map(|e| (e.name.clone(), e.x, e.y, e.size.hole_mm()))
        .collect();
    if spots.is_empty()
        && let Some(p) = novo_routing::entry::entry_point(project, id)
    {
        spots.push(("entry".to_owned(), p.x, p.y, 20.0));
    }
    let frame = scene.frame;
    for (i, (name, x, y, dia)) in spots.into_iter().enumerate() {
        let dia = dia.clamp(8.0, 80.0);
        let t = GLAND_THICKNESS_MM;
        let m = 0.5;
        // Plate coordinates of the marker's centre and its box (x, y across the plate, z up).
        let (cx, cy, size) = if (y - plate.height).abs() < m {
            (x, plate.height + gy + 1.0, (dia, t, dia))
        } else if y.abs() < m {
            (x, -gy - 1.0, (dia, t, dia))
        } else if x.abs() < m {
            (-gx - 1.0, y, (t, dia, dia))
        } else if (x - plate.width).abs() < m {
            (plate.width + gx + 1.0, y, (t, dia, dia))
        } else {
            continue;
        };
        let mut item = Item::new(
            ItemId::new(ItemKind::Other, GLAND_ID_BASE + i as u64),
            Shape::Box,
            Pose::at(frame.world(cx, cy, GLAND_Z_MM - dia / 2.0)),
            Vec3::new(size.0 as f32, size.1 as f32, size.2 as f32),
        );
        item.tint = Some(GLAND_TINT);
        item.label = Some(std::sync::Arc::from(format!("Cable entry {name}")));
        scene.push(item);
    }
}

/// The shell of an enclosure: the depth from the plate surface to the inside
/// of the door and the door's hinge side, closed. The default shell while the
/// enclosure has no interior yet.
pub fn shell(project: &Project, id: StructureId) -> Shell {
    let Some(e) = enclosure_of(project, id) else {
        return Shell::default();
    };
    let mut shell = shell_of(&e);
    if let Some(spec) = spec_of(project, id)
        && let (Ok(_), Some(setback), Some(wall)) = (spec.interior(), spec.plate_setback, spec.wall)
        && let (Some(w), Some(h), Some(d)) = (spec.width, spec.height, spec.depth)
    {
        shell.body = Some(Body {
            width: w.value,
            height: h.value,
            depth: d.value,
            wall: wall.value,
            setback: setback.value,
        });
    }
    shell
}

/// One line when the chosen enclosure lacks a number for its shell; the
/// view then shows no body instead of a guessed size or depth.
pub fn shell_problem(project: &Project, id: StructureId) -> Option<String> {
    spec_problem(project, id)
}

fn shell_of(e: &Enclosure) -> Shell {
    Shell {
        body: None,
        depth: (e.depth - e.plate_setback).max(0.0),
        door: e.door.map(|d| DoorSpec {
            hinge: match d.hinge {
                Hinge::Left => HingeSide::Left,
                Hinge::Right => HingeSide::Right,
            },
            open_deg: 0.0,
        }),
    }
}

/// How far the enclosure's door opens, in degrees; `None` without a door.
pub fn door_limit_deg(project: &Project, id: StructureId) -> Option<f64> {
    let door = enclosure_of(project, id)?.door?;
    Some(door.max_angle.clamp(0.0, 180.0))
}

/// How a wire colour is drawn: IEC 60757 colours as insulation, the
/// protective green-yellow and the grounded white with a blue stripe as two
/// colours. Red, blue and green-yellow are the palette's wire colours
/// (3d-look.md section 3).
pub fn insulation(colour: Colour) -> WireColour {
    let one = |body| WireColour { body, stripe: None };
    match colour {
        Colour::Black => one([0x1B, 0x1B, 0x1E]),
        Colour::Brown => one([0x6B, 0x42, 0x26]),
        Colour::Red => one([0xB3, 0x3A, 0x3A]),
        Colour::Orange => one([0xE0, 0x7B, 0x22]),
        Colour::Yellow => one([0xE3, 0xC9, 0x3A]),
        Colour::Green => one([0x3F, 0x9A, 0x47]),
        Colour::Blue => one([0x2F, 0x6F, 0xD0]),
        Colour::Violet => one([0x7A, 0x4F, 0xB0]),
        Colour::Grey => one([0x8C, 0x8F, 0x94]),
        Colour::White => one([0xEC, 0xEA, 0xE5]),
        Colour::Pink => one([0xE7, 0x9A, 0xB5]),
        Colour::Turquoise => one([0x2B, 0xB3, 0xB3]),
        Colour::GreenYellow => WireColour {
            body: [0x7F, 0xB0, 0x20],
            stripe: Some([0xE3, 0xD3, 0x4A]),
        },
        Colour::WhiteBlue => WireColour {
            body: [0xEC, 0xEA, 0xE5],
            stripe: Some([0x2F, 0x6F, 0xD0]),
        },
    }
}

/// The colour a wire has in the schematic: its own colour, else the name of
/// its cable core when that is a colour code, else the colour its potential
/// has on the 2D plate: protective earth green-yellow, neutral light blue,
/// 0 V black, positive DC red, and a wire that carries L1, L2 or L3 brown,
/// orange or grey (read from its potential, else from its pin names). Any
/// other wire stays plain. `None` when none of these applies or the text is
/// not a colour the standards checks know.
pub fn wire_colour(project: &Project, wire: WireId) -> Option<WireColour> {
    wire_colour_in(project, &project.netlist(), wire)
}

/// [`wire_colour`] with the netlist at hand, for many wires.
fn wire_colour_in(project: &Project, netlist: &Netlist, wire: WireId) -> Option<WireColour> {
    let w = project.wire(wire)?;
    let own = w.color.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let colour = match own {
        Some(text) => Colour::parse(text),
        None => {
            let named = project.core_of_wire(wire).and_then(|(cable, core)| {
                let core = project.cable(cable)?.cores.get(core)?;
                Colour::parse(&core.name)
            });
            named.or_else(|| {
                let potential = netlist.net(netlist.net_of_wire(w)?).potential()?;
                match project.potential(potential)?.kind {
                    PotentialKind::ProtectiveEarth => Some(Colour::GreenYellow),
                    PotentialKind::Neutral => Some(Colour::Turquoise),
                    PotentialKind::DcNegative => Some(Colour::Black),
                    PotentialKind::DcPositive => Some(Colour::Red),
                    PotentialKind::Line | PotentialKind::Pen | PotentialKind::Signal => None,
                }
            })
        }
    };
    if let Some(c) = colour {
        return Some(insulation(c));
    }
    // No colour of its own: the colour of the phase it carries (L1 brown, L2 orange, L3 grey),
    // the same as the 2D plate; a wire on no known potential stays plain.
    let look = novo_checks::potential_look::wire_look(project, netlist, w);
    match look.conductor {
        novo_routing::look::Conductor::L1 => Some(insulation(Colour::Brown)),
        novo_routing::look::Conductor::L2 => Some(insulation(Colour::Orange)),
        novo_routing::look::Conductor::L3 => Some(insulation(Colour::Grey)),
        novo_routing::look::Conductor::Ac => Some(insulation(Colour::Violet)),
        _ => None,
    }
}

/// The routed wires that lie on the plate of `id`, ready for the scene. The
/// routes are the Cabinet's, so the 3D view and the wire list agree.
pub fn wires(project: &Project, id: StructureId) -> Vec<WireInput> {
    wires_with(project, id, &route_project(project))
}

/// [`wires`] from routes already made, so a screen that also reads lengths
/// routes the project once.
pub fn wires_with(
    project: &Project,
    id: StructureId,
    routed: &novo_routing::model::Routed,
) -> Vec<WireInput> {
    let Some((_, plan)) = routed.plans.iter().find(|(s, _)| *s == id) else {
        return Vec::new();
    };
    let netlist = project.netlist();
    let diameters: std::collections::HashMap<u64, Option<f64>> = wire_connections(project)
        .into_iter()
        .map(|c| (c.id, c.diameter_mm))
        .collect();
    // A wire with no section is drawn at the section its load and protective
    // device need (an estimate), so the drawing still shows which wires are
    // heavy. Worked out once, and only when some wire needs it.
    let mut sizes: Option<novo_checks::wire_size::WireSizes> = None;
    let mut needed = |wire: u64| -> Option<f64> {
        let sizes = sizes.get_or_insert_with(|| {
            let tables = novo_checks::calc::tables::TableSet::builtin();
            let diagram = novo_checks::single_line::single_line(
                project,
                &netlist,
                &tables,
                &std::collections::BTreeMap::new(),
            );
            let grouping = novo_checks::wire_size::grouping_from_ducts(project, &diagram, routed);
            novo_checks::wire_size::size_from(project, &diagram, &tables, &grouping)
        });
        let (mm2, _) = sizes.get(WireId::from(wire))?.drawn_mm2()?;
        novo_routing::model::wire_diameter_mm(Some(mm2))
    };
    // The drawn width of every wire: its own section, else the estimate above.
    let drawn: std::collections::HashMap<u64, Option<f64>> = plan
        .routes
        .iter()
        .map(|r| {
            (
                r.job,
                diameters
                    .get(&r.job)
                    .copied()
                    .flatten()
                    .or_else(|| needed(r.job)),
            )
        })
        .collect();
    // Wires that share a stretch of duct run side by side, each in its own lane, as on the
    // 2D plate.
    let ducted: Vec<(u64, Vec<(f64, f64)>)> = plan
        .routes
        .iter()
        .filter(|r| r.kind != Kind::FreeAir)
        .map(|r| (r.job, r.points.iter().map(|p| (p.x, p.y)).collect()))
        .collect();
    let width = |job: u64| {
        drawn
            .get(&job)
            .copied()
            .flatten()
            .unwrap_or(super::WIRE_DIAMETER_MM)
    };
    let shifts = novo_routing::look::lane_shifts_in(
        &ducted,
        &width,
        &novo_routing::model::duct_bands(project, id),
    );
    let plate = project
        .get::<novo_core::Structure>(id)
        .and_then(|s| s.plate);
    let body = shell(project, id).body;
    plan.routes
        .iter()
        .filter_map(|r| {
            let mut points: Vec<(f64, f64)> = {
                let pts: Vec<(f64, f64)> = r.points.iter().map(|p| (p.x, p.y)).collect();
                if r.kind == Kind::FreeAir {
                    pts
                } else {
                    novo_routing::look::shifted(&pts, r.job, &shifts)
                }
            };
            let mut heights: Vec<f64> =
                if r.points3.len() == r.points.len() && points.len() == r.points.len() {
                    r.points3.iter().map(|p| p.z).collect()
                } else {
                    Vec::new()
                };
            // A wire in no duct goes from terminal to terminal: the detours the router makes round
            // device clearances (a spur out and back) are not drawn, they read as wires that run
            // off towards nothing and turn back.
            if r.ducts.is_empty() {
                let n = points.len();
                points = trim_spurs(&points, SPUR_SLACK_MM);
                if points.len() != n {
                    heights.clear();
                }
                // Both ends on the same spot: nothing to draw.
                if let (Some(a), Some(b)) = (points.first(), points.last())
                    && (a.0 - b.0).abs() < 1.0
                    && (a.1 - b.1).abs() < 1.0
                    && points.len() <= 2
                {
                    return None;
                }
            }
            // A wire lies inside the plate's rectangle, whole tube: a lane of a bundle along the
            // plate's edge (the top and bottom ducts sit on it) was drawn up to 10 mm past it, out of
            // the cabinet, and a wire on the very edge half out.
            let radius = drawn
                .get(&r.job)
                .copied()
                .flatten()
                .unwrap_or(super::WIRE_DIAMETER_MM)
                / 2.0;
            if let Some(plate) = plate {
                let (w, h) = (plate.width, plate.height);
                for p in points.iter_mut() {
                    p.0 = p.0.clamp(radius.min(w / 2.0), (w - radius).max(w / 2.0));
                    p.1 = p.1.clamp(radius.min(h / 2.0), (h - radius).max(h / 2.0));
                }
            }
            // A cable that leaves by an entry ends at its gland in the wall: past the plate's edge
            // when the enclosure has a body, else at the edge, which is the wall of the plate-sized box.
            let mut gland_end = None;
            if routed.entry_legs.contains_key(&r.job)
                && let Some(end) = entry_end(project, id, routed, r.job, &points)
            {
                let at_start = points.first().copied() == Some(end);
                gland_end = Some(if at_start { 0 } else { points.len() - 1 });
                if let (Some(plate), Some(body)) = (plate, body)
                    && at_edge(&plate, end, radius + 0.5)
                {
                    let (gx, gy) = wall_gaps(&plate, &body);
                    let m = radius + 0.5;
                    let (dx, dy) = if (end.1 - plate.height).abs() < m {
                        (0.0, gy + radius)
                    } else if end.1.abs() < m {
                        (0.0, -gy - radius)
                    } else if end.0.abs() < m {
                        (-gx - radius, 0.0)
                    } else {
                        (gx + radius, 0.0)
                    };
                    if (dx, dy) != (0.0, 0.0) {
                        let z = if at_start {
                            heights.first().copied()
                        } else {
                            heights.last().copied()
                        };
                        let far = (end.0 + dx, end.1 + dy);
                        if at_start {
                            points.insert(0, far);
                            if let Some(z) = z {
                                heights.insert(0, z);
                            }
                            gland_end = Some(0);
                        } else {
                            points.push(far);
                            if let Some(z) = z {
                                heights.push(z);
                            }
                            gland_end = Some(points.len() - 1);
                        }
                    }
                }
            }
            Some(WireInput {
                id: r.job,
                kind: match r.kind {
                    Kind::Ducted => WireKind::Ducted,
                    Kind::FreeAir => WireKind::FreeAir,
                },
                points,
                heights,
                ducts: r.ducts.clone(),
                diameter_mm: drawn.get(&r.job).copied().flatten(),
                gland_end,
                colour: wire_colour_in(project, &netlist, WireId::from(r.job)),
            })
        })
        .collect()
}

/// The end of an entry leg that sits at the cabinet entry (the other end is a terminal or device
/// pin, which may also lie on the plate's edge and must not grow a leg to the wall). The entry is
/// the named one the engine chose for the wire, else the plate's single entry point; of the two
/// ends the one nearest to it is the entry end.
fn entry_end(
    project: &Project,
    id: StructureId,
    routed: &novo_routing::model::Routed,
    job: u64,
    points: &[(f64, f64)],
) -> Option<(f64, f64)> {
    let (first, last) = (points.first().copied()?, points.last().copied()?);
    let at = routed
        .entry_names
        .get(&job)
        .and_then(|name| {
            novo_routing::entry::entries(project, id)
                .0
                .into_iter()
                .find(|e| &e.name == name)
                .map(|e| (e.x, e.y))
        })
        .or_else(|| novo_routing::entry::entry_point(project, id).map(|p| (p.x, p.y)))?;
    let d = |p: (f64, f64)| (p.0 - at.0).hypot(p.1 - at.1);
    Some(if d(first) <= d(last) { first } else { last })
}

/// How far a ductless wire may leave the box of its two ends, mm.
const SPUR_SLACK_MM: f64 = 12.0;

/// Cuts the spurs out of a path: a stretch that leaves the box of the first and last point (grown
/// by `slack`) and comes back is replaced by a straight, axis-aligned join of the points on either
/// side of it.
fn trim_spurs(points: &[(f64, f64)], slack: f64) -> Vec<(f64, f64)> {
    let (Some(a), Some(b)) = (points.first().copied(), points.last().copied()) else {
        return points.to_vec();
    };
    if (a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0 {
        // Both ends on one spot: whatever the router did in between, it is a loop out and back.
        return vec![a, b];
    }
    let (x0, x1) = (a.0.min(b.0) - slack, a.0.max(b.0) + slack);
    let (y0, y1) = (a.1.min(b.1) - slack, a.1.max(b.1) + slack);
    let inside = |p: &(f64, f64)| p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1;
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    let mut i = 0;
    while i < points.len() {
        if inside(&points[i]) {
            out.push(points[i]);
            i += 1;
            continue;
        }
        // The stretch outside: from i to the next point inside.
        let mut j = i;
        while j < points.len() && !inside(&points[j]) {
            j += 1;
        }
        if let (Some(&from), Some(&to)) = (out.last(), points.get(j))
            && (from.0 - to.0).abs() > 0.05
            && (from.1 - to.1).abs() > 0.05
        {
            out.push((to.0, from.1));
        }
        i = j;
    }
    out.dedup_by(|p, q| (p.0 - q.0).abs() < 0.05 && (p.1 - q.1).abs() < 0.05);
    if out.len() < 2 {
        // Both ends on one spot.
        return vec![a, b];
    }
    out
}

/// The room between the plate and the inside of the wall, each side, mm: the plate is taken to
/// sit in the middle of the inside.
fn wall_gaps(plate: &novo_core::MountingPlate, body: &Body) -> (f64, f64) {
    let gap = |room: f64, side: f64| ((room - 2.0 * body.wall - side) / 2.0).max(0.0);
    (gap(body.width, plate.width), gap(body.height, plate.height))
}

/// Whether a plate point lies on the plate's edge.
fn at_edge(plate: &novo_core::MountingPlate, p: (f64, f64), margin: f64) -> bool {
    p.0.abs() < margin
        || p.1.abs() < margin
        || (p.0 - plate.width).abs() < margin
        || (p.1 - plate.height).abs() < margin
}

/// The builder options of an enclosure: its own shell, and its routed wires
/// when `with_wires`.
pub fn options(project: &Project, id: StructureId, with_wires: bool) -> Options {
    Options {
        shell: shell(project, id),
        wires: if with_wires {
            wires(project, id)
        } else {
            Vec::new()
        },
    }
}

/// The enclosures that have a plate, left to right: the sections of a lineup, in the natural order
/// of their location tags (`+CAB2` before `+CAB10`).
pub fn sections(project: &Project) -> Vec<StructureId> {
    let mut found: Vec<(String, StructureId)> = project
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .map(|s| (s.tag.to_string(), s.id))
        .collect();
    found.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, id)| id).collect()
}

/// The sections side by side in one scene, `None` for fewer than two. Each section is built
/// like the single view; with `with_wires` the routed wires of every section are drawn (routed
/// once for the whole project).
pub fn lineup(project: &Project, with_wires: bool) -> Option<Lineup> {
    let ids = sections(project);
    if ids.len() < 2 {
        return None;
    }
    let routed = with_wires.then(|| route_project(project));
    let mut parts = Vec::new();
    let mut limits = Vec::new();
    let mut built = Vec::new();
    for id in ids {
        let wires = routed
            .as_ref()
            .map(|r| wires_with(project, id, r))
            .unwrap_or_default();
        let options = Options {
            shell: shell(project, id),
            wires,
        };
        let Some(scene) = scene(project, id, &options) else {
            continue;
        };
        let tag = project
            .get::<novo_core::Structure>(id)
            .map(|s| s.tag.to_string())
            .unwrap_or_default();
        limits.push(door_limit_deg(project, id));
        built.push(id);
        parts.push(SectionScene {
            tag: Arc::from(tag),
            scene,
        });
    }
    (parts.len() >= 2).then(|| {
        let mut l = lineup::assemble(parts);
        for (s, limit) in l.sections.iter_mut().zip(limits) {
            s.door_max_deg = limit;
        }
        if let Some(r) = &routed {
            transit_wires(project, r, &built, &mut l);
        }
        l
    })
}

/// Height above the plate surface at which a transit wire is drawn, mm.
const TRANSIT_Z_MM: f32 = 25.0;
/// Raw ids of transit wires start here, clear of every section's own wire ids.
const TRANSIT_ID_BASE: u64 = 1 << 50;
/// Wires of one pair of sections lie this far apart, in multiples of the wire diameter.
/// Drawn much thicker than the wire itself: the lineup is metres wide, a true 3 mm wire would be
/// under a pixel.
const TRANSIT_DIAMETER_MM: f32 = 14.0;
/// Blue, so a wire between sections is told from the plate wires.
const TRANSIT_TINT: [u8; 3] = [70, 170, 255];
const TRANSIT_LANE: f32 = 2.2;

/// Draws the connections between sections that the wiring engine routed through the side walls
/// (`Routed::transits`): from the passage in the plate's edge of the first section, through the
/// side wall and across every section between, to the passage of the last. The engine decides
/// the path; this only turns it into the lineup's world. Wires of the same pair of sections lie
/// side by side so they stay apart.
fn transit_wires(
    project: &Project,
    routed: &novo_routing::model::Routed,
    built: &[StructureId],
    l: &mut Lineup,
) {
    let index_of = |id: StructureId| built.iter().position(|b| *b == id);
    let mut lane: std::collections::BTreeMap<(usize, usize), usize> = Default::default();
    for (conn, t) in &routed.transits {
        let (Some(a), Some(b)) = (index_of(t.ends[0]), index_of(t.ends[1])) else {
            continue;
        };
        let mut chain = vec![a];
        chain.extend(t.between.iter().filter_map(|s| index_of(*s)));
        chain.push(b);
        let toward_higher = b > a;
        let n = lane.entry((a.min(b), a.max(b))).or_default();
        let dz = *n as f32 * TRANSIT_LANE * TRANSIT_DIAMETER_MM;
        *n += 1;
        let mut points = Vec::new();
        let last = chain.len() - 1;
        for (k, &i) in chain.iter().enumerate() {
            let (Some(plate), Some(ext)) = (
                project
                    .get::<novo_core::Structure>(built[i])
                    .and_then(|s| s.plate),
                l.sections.get(i),
            ) else {
                points.clear();
                break;
            };
            let y_plate =
                novo_routing::lineup::link_y(project, built[i]).unwrap_or(plate.height / 2.0);
            let y = ext.origin.y + plate.height as f32 - y_plate as f32;
            let z = ext.origin.z + TRANSIT_Z_MM + dz;
            // The wire runs along +x when it goes toward higher sections.
            let (near, far) = if toward_higher {
                (ext.x0, ext.x1)
            } else {
                (ext.x1, ext.x0)
            };
            if k == 0 {
                // Its own plate's passage: the plate edge facing the other section.
                let edge = if toward_higher {
                    plate.width as f32
                } else {
                    0.0
                };
                points.push(Vec3::new(ext.origin.x + edge, y, z));
            } else {
                points.push(Vec3::new(near, y, z));
            }
            if k == last {
                let edge = if toward_higher {
                    0.0
                } else {
                    plate.width as f32
                };
                points.push(Vec3::new(ext.origin.x + edge, y, z));
            } else {
                points.push(Vec3::new(far, y, z));
            }
        }
        if points.len() < 2 {
            continue;
        }
        l.scene.wires.push(crate::scene::Wire {
            id: ItemId::new(ItemKind::Wire, TRANSIT_ID_BASE + conn),
            points,
            radius: TRANSIT_DIAMETER_MM / 2.0,
            tint: Some(TRANSIT_TINT),
            stripe: None,
            mark: Mark::None,
            label: None,
        });
    }
}
