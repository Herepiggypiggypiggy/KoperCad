//! The bridge between the project model and the layout engine: read a
//! panel's plate, rails and placements into a [`CabinetLayout`], list the
//! devices that belong on it, and apply a `place all` plan as commands.
//!
//! Engine ids are the raw model ids, which are unique across all kinds.

use std::collections::HashMap;

use novo_core::{
    CabinetPlacement, Command, Device, DeviceId, DeviceTag, MountingPlate, Project,
    Rail as ModelRail, RailId, RailKind, Result, Structure, StructureId, Tx, Value,
};

use crate::drill::{
    CUTOUT_KEY, DeviceFeatures, DrillTable, HOLE_PATTERN_KEY, MOUNTING_KEY, features_from_text,
};
use crate::drill_plan::{BASIS_KEY, Basis, DrillPlan, plan};
use crate::enclosure::{DEFAULT_DOOR_ANGLE_DEG, DEPTH_KEY, Door, Enclosure, Hinge};
use crate::openings::{OPENING_PREFIX, Opening};
use crate::plan::{Candidate, Plan, PlannedDuct};
use crate::plate_drawing::{PlateDocument, documents};
use crate::rules::Class;
use crate::spec::{EnclosureSpec, Field, Source};
use crate::state::CabinetLayout;
use crate::surfaces::{MAIN_PLATE, SURFACE_PROPERTY, SurfaceKind};
use crate::swing::DoorDevice;
use crate::template::{TemplateSheet, template_sheets};
use crate::{DEFAULT_DUCT_MM, Duct, Margins, Placement, Plate, Rail, Size};

/// Property of a duct: what its wiring carries (`power`, `signal`, `mixed`).
pub const DUCT_CLASS_KEY: &str = "duct_class";

/// Part property keys, the same as `novo_parts::keys`.
const WIDTH_KEY: &str = "width_mm";
const HEIGHT_KEY: &str = "height_mm";
const ABOVE_KEY: &str = "clearance_above_mm";
const BELOW_KEY: &str = "clearance_below_mm";
const LEFT_KEY: &str = "clearance_left_mm";
const RIGHT_KEY: &str = "clearance_right_mm";

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        _ => None,
    }
}

/// The footprint of a device: its own width and height when it has both
/// (a terminal strip assembled from blocks has no single part), else those
/// of the first of its parts that has them; guessed when none has.
pub fn device_size(project: &Project, device: &Device) -> Size {
    let own = |key: &str| device.properties.get(key).and_then(number);
    if let (Some(w), Some(h)) = (own(WIDTH_KEY), own(HEIGHT_KEY))
        && w > 0.0
        && h > 0.0
    {
        return Size::from_part(Some(w), Some(h));
    }
    for part in &device.parts {
        if let Some(part) = project.get::<novo_core::Part>(*part) {
            let w = part.properties.get(WIDTH_KEY).and_then(number);
            let h = part.properties.get(HEIGHT_KEY).and_then(number);
            if w.is_some() && h.is_some() {
                return Size::from_part(w, h);
            }
        }
    }
    power_class_size(project, device)
        .or_else(|| transformer_size(project, device))
        .or_else(|| function_class_size(device))
        .unwrap_or_else(|| Size::from_part(None, None))
}

/// Planning footprints of small parts by function, (letter code, width,
/// height) in mm, for parts that have no size of their own. They stop a
/// capacitor, diode or lamp from being planned as a 45 x 90 mm DIN module
/// (a hobby box then holds three of nineteen devices). Marked as guessed
/// like every fallback; a part with a real size wins.
const FUNCTION_FOOTPRINTS: [(&str, f64, f64); 6] = [
    ("C", 20.0, 35.0),
    ("V", 15.0, 25.0),
    ("R", 15.0, 30.0),
    ("H", 25.0, 40.0),
    ("P", 72.0, 90.0),
    ("G", 100.0, 150.0),
];

fn function_class_size(device: &Device) -> Option<Size> {
    let code = device.tag.letter_code().to_ascii_uppercase();
    let (_, w, h) = FUNCTION_FOOTPRINTS.iter().find(|(c, ..)| *c == code)?;
    Some(Size {
        width: *w,
        height: *h,
        guessed: true,
    })
}

/// Planning footprints of a transformer by rating, (largest kVA, width,
/// height) in mm: bands for dry-type control and distribution transformers,
/// not taken from a maker.
const TRANSFORMER_FOOTPRINTS: [(f64, f64, f64); 6] = [
    (0.1, 60.0, 70.0),
    (1.0, 125.0, 120.0),
    (10.0, 250.0, 250.0),
    (100.0, 500.0, 500.0),
    (1000.0, 1000.0, 1100.0),
    (f64::INFINITY, 1500.0, 1600.0),
];

/// A transformer's footprint from `power_kva` / `rated_power_kva` (or
/// `power_va` / `rated_power_va`), when the part gives none.
fn transformer_size(project: &Project, device: &Device) -> Option<Size> {
    let read = |value: &Value| match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    };
    let find = |props: &novo_core::Properties| {
        ["power_kva", "rated_power_kva"]
            .iter()
            .find_map(|k| props.get(*k).and_then(read))
            .or_else(|| {
                ["power_va", "rated_power_va"]
                    .iter()
                    .find_map(|k| props.get(*k).and_then(read))
                    .map(|va| va / 1000.0)
            })
    };
    let kva = find(&device.properties)
        .or_else(|| {
            device.parts.iter().find_map(|p| {
                project
                    .get::<novo_core::Part>(*p)
                    .and_then(|p| find(&p.properties))
            })
        })
        .filter(|v| v.is_finite() && *v > 0.0)?;
    let (_, w, h) = TRANSFORMER_FOOTPRINTS
        .iter()
        .find(|(max, ..)| kva <= *max)?;
    Some(Size {
        width: *w,
        height: *h,
        guessed: true,
    })
}

/// Planning footprints of a drive or soft starter by motor power, (largest
/// kW, width, height) in mm: planning bands for wall-mount frequency
/// converters, not taken from any maker's data. A planning value, not a
/// part: the result is marked as guessed so every list says so.
const DRIVE_FOOTPRINTS: [(f64, f64, f64); 7] = [
    (1.5, 105.0, 145.0),
    (4.0, 140.0, 185.0),
    (7.5, 180.0, 235.0),
    (15.0, 215.0, 300.0),
    (30.0, 245.0, 400.0),
    (55.0, 300.0, 500.0),
    (f64::INFINITY, 350.0, 650.0),
];

/// Letter codes of devices sized by their power: drives and soft starters
/// (`T`) carry the motor power on the starter macros.
const POWER_SIZED_CODES: [&str; 1] = ["T"];

/// The power of a device in kW from `power_kw` or `rated_power_kw`, on the
/// device first, then its parts. Text such as `4` or `4,0` is read.
pub fn device_power_kw(project: &Project, device: &Device) -> Option<f64> {
    let read = |value: &Value| match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    };
    let find = |props: &novo_core::Properties| {
        ["power_kw", "rated_power_kw"]
            .iter()
            .find_map(|k| props.get(*k).and_then(read))
    };
    find(&device.properties)
        .or_else(|| {
            device.parts.iter().find_map(|p| {
                project
                    .get::<novo_core::Part>(*p)
                    .and_then(|p| find(&p.properties))
            })
        })
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// A drive's footprint from its power, when the part gives none.
fn power_class_size(project: &Project, device: &Device) -> Option<Size> {
    let code = device.tag.letter_code().to_ascii_uppercase();
    if !POWER_SIZED_CODES.contains(&code.as_str()) {
        return None;
    }
    let kw = device_power_kw(project, device)?;
    let (_, w, h) = DRIVE_FOOTPRINTS.iter().find(|(max, ..)| kw <= *max)?;
    Some(Size {
        width: *w,
        height: *h,
        guessed: true,
    })
}

/// The free space a device asks for on each side, from its own properties
/// first, then from its first part that gives one (so a device can override
/// its part). Negative or non-numeric values count as missing.
pub fn device_margins(project: &Project, device: &Device) -> Margins {
    let read = |key: &str| {
        let usable = |v: &Value| number(v).filter(|v| v.is_finite() && *v >= 0.0);
        let own = device.properties.get(key).and_then(usable);
        let from_part = || {
            device.parts.iter().find_map(|part| {
                project
                    .get::<novo_core::Part>(*part)?
                    .properties
                    .get(key)
                    .and_then(usable)
            })
        };
        own.or_else(from_part)
    };
    Margins {
        above: read(ABOVE_KEY),
        below: read(BELOW_KEY),
        left: read(LEFT_KEY),
        right: read(RIGHT_KEY),
    }
}

fn structure(project: &Project, id: StructureId) -> Option<&Structure> {
    project.get::<Structure>(id)
}

/// The layout stored for an enclosure; `None` when it has no plate yet.
/// Structure property: the mounting plate part in use (`Rittal 8806000`),
/// for display. Set with [`set_plate_part`].
pub const PLATE_PART: &str = "plate.part";
/// Structure property: the round holes the plate is delivered with, as
/// `x,y,d; x,y,d` in plate mm from the top left seen from the front.
pub const PLATE_FACTORY_HOLES: &str = "plate.factory_holes";

/// Uses a maker's mounting plate for the panel: the plate gets the part's
/// size (the margin is kept) and the holes the plate is delivered with are
/// remembered, so the drilling plan can show them and flag a planned hole
/// that lands on one. `holes` is the `x,y,d; ...` text, or `None` when the
/// part has none. One undo step with the caller's transaction.
pub fn set_plate_part(
    tx: &mut Tx<'_>,
    id: StructureId,
    label: &str,
    width: f64,
    height: f64,
    holes: Option<&str>,
) -> Result<usize> {
    let margin = tx
        .project()
        .get::<novo_core::Structure>(id)
        .and_then(|s| s.plate)
        .map_or(0.0, |p| p.margin);
    // Rails and ducts that ran across the old plate follow the new one.
    let resized = set_plate_following(
        tx,
        id,
        MountingPlate {
            width,
            height,
            margin,
        },
    )?;
    tx.set_property(id, PLATE_PART, Some(Value::Text(label.to_owned())))?;
    tx.set_property(
        id,
        PLATE_FACTORY_HOLES,
        holes
            .filter(|h| !h.trim().is_empty())
            .map(|h| Value::Text(h.to_owned())),
    )?;
    Ok(resized)
}

pub fn load(project: &Project, id: StructureId) -> Option<CabinetLayout> {
    let s = structure(project, id)?;
    let plate = s.plate?;
    let mut layout = CabinetLayout::new(Plate {
        width: plate.width,
        height: plate.height,
        margin: plate.margin,
    });
    layout.rails = project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::DinRail)
        .map(|r| Rail {
            id: r.id.raw(),
            x: r.x,
            y: r.y,
            length: r.length,
            vertical: r.vertical,
        })
        .collect();
    layout.ducts = project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::Duct)
        .map(|r| Duct {
            id: r.id.raw(),
            x: r.x,
            y: r.y,
            length: r.length,
            width: if r.width > 0.0 {
                r.width
            } else {
                DEFAULT_DUCT_MM
            },
            vertical: r.vertical,
        })
        .collect();
    layout.busbars = busbars(project, id);
    layout.enclosure = enclosure_of(project, id);
    if let Some(Value::Text(t)) = s.properties.get(PLATE_FACTORY_HOLES) {
        layout.factory_holes = crate::drill::parse_holes(t)
            .0
            .into_iter()
            .map(|h| (h.dx, h.dy, h.dia))
            .collect();
    }
    (layout.openings, layout.opening_problems) = openings_of(project, id);
    (layout.entries, layout.entry_plates, layout.entry_problems) = entries_of(project, id);
    let known = surface_names(project, id, layout.enclosure.as_ref(), &layout.plate);
    layout
        .opening_problems
        .extend(crate::openings::unknown_surfaces(&layout.openings, &known));
    layout.placements = project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == id)
        .filter_map(|p| {
            let device = project.get::<Device>(p.device)?;
            Some(Placement {
                id: p.device.raw(),
                x: p.x,
                y: p.y,
                rotated: p.rotated,
                size: device_size(project, device),
                clearance: None,
                margins: device_margins(project, device),
                rail: p.rail.map(RailId::raw),
            })
        })
        .collect();
    layout.depths = layout
        .placements
        .iter()
        .filter_map(|p| {
            let device = project.get::<Device>(DeviceId::from(p.id))?;
            Some((p.id, device_depth(project, device)?))
        })
        .collect();
    if let Some(e) = layout.enclosure {
        let (list, _) = crate::surfaces::Surfaces::from_enclosure(
            &e,
            &layout.plate,
            &extra_surfaces(project, id),
        );
        layout.surface_sizes = list
            .list
            .iter()
            .map(|s| (s.name.clone(), (s.width, s.height)))
            .collect();
    }
    for p in &layout.entry_plates {
        layout.surface_sizes.insert(p.sheet(), (p.w, p.h));
    }
    let door_ids = place_off_plate(project, id, &mut layout);
    layout.door_devices = layout
        .placements
        .iter()
        .filter(|p| door_ids.contains(&p.id))
        .map(|p| DoorDevice {
            id: p.id,
            rect: p.footprint(),
            depth: layout.depths.get(&p.id).copied().unwrap_or(0.0),
            mesh: None,
        })
        .collect();
    Some(layout)
}

/// Fills `layout.off_plate` from the `surface` property of the stored
/// placements and returns the ids of those on the door. A name that is not a
/// surface name, or a door where the enclosure has none, is left on the
/// plate: the Cabinet's Surface picker reports those names.
fn place_off_plate(project: &Project, id: StructureId, layout: &mut CabinetLayout) -> Vec<u64> {
    let mut door_ids = Vec::new();
    for p in project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == id)
    {
        let Some(Value::Text(name)) = p.properties.get(SURFACE_PROPERTY) else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let Some(kind) = SurfaceKind::from_name(&name) else {
            continue;
        };
        if kind == SurfaceKind::Plate && name == MAIN_PLATE {
            continue;
        }
        if kind == SurfaceKind::Door {
            if layout.enclosure.is_some_and(|e| e.door.is_some()) {
                door_ids.push(p.device.raw());
                layout.off_plate.insert(p.device.raw(), name);
            }
            continue;
        }
        layout.off_plate.insert(p.device.raw(), name);
    }
    door_ids
}

/// The busbars of an enclosure's plate, each with its keep-out (`busbar.keepout_mm`, else
/// [`crate::BUSBAR_KEEPOUT_MM`]).
pub fn busbars(project: &Project, id: StructureId) -> Vec<crate::Busbar> {
    project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::Busbar)
        .map(|r| crate::Busbar {
            bar: Duct {
                id: r.id.raw(),
                x: r.x,
                y: r.y,
                length: r.length,
                width: r.width.max(1.0),
                vertical: r.vertical,
            },
            keep_out: match r.properties.get("busbar.keepout_mm") {
                Some(Value::Float(n)) if *n >= 0.0 => *n,
                Some(Value::Int(n)) if *n >= 0 => *n as f64,
                _ => crate::BUSBAR_KEEPOUT_MM,
            },
        })
        .collect()
}

/// The wiring ducts of an enclosure's plate with the wiring they serve (the
/// `duct_class` property; `mixed` when it is not set).
pub fn ducts(project: &Project, id: StructureId) -> Vec<PlannedDuct> {
    project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::Duct)
        .map(|r| PlannedDuct {
            x: r.x,
            y: r.y,
            length: r.length,
            vertical: r.vertical,
            width: r.width,
            height: r.height,
            class: match r.properties.get(DUCT_CLASS_KEY) {
                Some(Value::Text(t)) => Class::parse(t).unwrap_or_default(),
                _ => Class::Mixed,
            },
        })
        .collect()
}

/// Whether `id` is the only enclosure of the project.
fn only_enclosure(project: &Project, id: StructureId) -> bool {
    let mut enclosures = project.all::<Structure>().filter(|s| s.enclosure);
    enclosures.next().is_some_and(|s| s.id == id) && enclosures.next().is_none()
}

/// The devices that belong in an enclosure: those whose tag has the same
/// location as the enclosure, whatever their function (page group), and,
/// when it is the only enclosure of the project, those whose tag has no
/// location at all (a terminal strip made as `-X1` on the terminal screen).
/// Devices in the field (motors, valves: see [`crate::site`]) are not
/// candidates: they are not mounted in any enclosure.
/// Sorted by letter code, then device number; a device with the property
/// `layout.group` follows the device that property names (see [`sort_key`]).
pub fn candidates(project: &Project, id: StructureId) -> Vec<Candidate> {
    belonging(project, id)
        .into_iter()
        .map(|d| Candidate {
            id: d.id.raw(),
            size: device_size(project, d),
            sort_key: sort_key(d),
        })
        .collect()
}

/// The property that names the device this one belongs beside: a breaker
/// carries the tag of the residual current device that feeds it (`F101`).
const GROUP_KEY: &str = "layout.group";

/// Where a device comes in the order of placing: its letter code and number,
/// and for a member of a group, right after the device that heads the group.
fn sort_key(d: &Device) -> String {
    let key = |code: &str, number: u32| format!("{code}{number:06}");
    let own = key(d.tag.letter_code(), d.tag.number().unwrap_or(0));
    let head = d.properties.get(GROUP_KEY).and_then(|v| {
        let Value::Text(name) = v else { return None };
        let name = name.trim().trim_start_matches('-');
        let digits = name.find(|c: char| c.is_ascii_digit())?;
        Some(key(&name[..digits], name[digits..].parse().ok()?))
    });
    match head {
        Some(head) if head != own => format!("{head}|{own}"),
        _ => own,
    }
}

/// The devices that are mounted in an enclosure, whatever the surface:
/// the same location (or no location in the only enclosure), and not in the
/// field. One place decides this for `Place all`, the enclosure sizing and
/// the checks, so the three never disagree on how many devices there are.
pub fn belonging(project: &Project, id: StructureId) -> Vec<&Device> {
    at_location(project, id)
        .into_iter()
        .filter(|d| !crate::site::is_field(project, d))
        .collect()
}

/// The devices of the project that are in the field but would be this
/// enclosure's by their tag: motors and valves the cabinet feeds.
pub fn in_the_field(project: &Project, id: StructureId) -> Vec<&Device> {
    at_location(project, id)
        .into_iter()
        .filter(|d| crate::site::is_field(project, d))
        .collect()
}

/// Devices whose tag has the enclosure's location (or none, in the only
/// enclosure), whatever their site.
fn at_location(project: &Project, id: StructureId) -> Vec<&Device> {
    let Some(s) = structure(project, id) else {
        return Vec::new();
    };
    let takes_homeless = only_enclosure(project, id);
    project
        .all::<Device>()
        .filter(|d| {
            if d.tag.location.is_empty() {
                takes_homeless
            } else {
                d.tag.location == s.tag.location
            }
        })
        .collect()
}

/// The devices of an enclosure that are mounted on a surface other than the
/// main plate: placed there (the placement's `surface`), or, not placed yet,
/// meant for it by the device itself or the surface rules. A surface the
/// enclosure does not have counts as the plate, like in `Place all`.
pub fn off_plate_devices(project: &Project, id: StructureId) -> std::collections::HashSet<u64> {
    let mut out = std::collections::HashSet::new();
    let (Some(s), Some(enclosure)) = (structure(project, id), enclosure_of(project, id)) else {
        return out;
    };
    let plate = s.plate.map_or(
        Plate {
            width: 600.0,
            height: 800.0,
            margin: 0.0,
        },
        |p| Plate {
            width: p.width,
            height: p.height,
            margin: p.margin,
        },
    );
    let (surfaces, _) =
        crate::surfaces::Surfaces::from_enclosure(&enclosure, &plate, &extra_surfaces(project, id));
    let known = |name: &str| {
        let name = name.trim().to_ascii_lowercase();
        name != MAIN_PLATE && surfaces.find(Some(&name)).is_some()
    };
    let mut placed = std::collections::HashSet::new();
    for p in project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == id)
    {
        placed.insert(p.device.raw());
        if let Some(Value::Text(name)) = p.properties.get(SURFACE_PROPERTY)
            && known(name)
        {
            out.insert(p.device.raw());
        }
    }
    let (rules, _) = crate::rules::model::surface_rules(project, id);
    for spec in crate::rules::model::specs(project, id) {
        if placed.contains(&spec.id) {
            continue;
        }
        let wanted = spec
            .surface
            .as_deref()
            .or_else(|| rules.surface_for(&spec.kind));
        if wanted.is_some_and(known) {
            out.insert(spec.id);
        }
    }
    out
}

/// Devices whose tag has no location while the project has several
/// enclosures: no enclosure takes them, so `Place all` cannot place them and
/// says so by name.
pub fn without_enclosure(project: &Project, id: StructureId) -> Vec<u64> {
    if structure(project, id).is_none() || only_enclosure(project, id) {
        return Vec::new();
    }
    project
        .all::<Device>()
        .filter(|d| d.tag.location.is_empty())
        .filter(|d| !crate::site::is_field(project, d))
        .map(|d| d.id.raw())
        .collect()
}

/// The other ducts of an enclosure that a duct would lie over if it stood
/// as `duct` (an id of a stored duct replaces that duct; any other id is a
/// new one). Empty when the place is clear.
pub fn duct_clash(project: &Project, id: StructureId, duct: &Duct) -> Vec<u64> {
    let others: Vec<Duct> = project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::Duct && r.id.raw() != duct.id)
        .map(|r| Duct {
            id: r.id.raw(),
            x: r.x,
            y: r.y,
            length: r.length,
            width: if r.width > 0.0 {
                r.width
            } else {
                DEFAULT_DUCT_MM
            },
            vertical: r.vertical,
        })
        .collect();
    crate::ducts_in_the_way(&others, duct)
}

/// Sets the plate of an enclosure.
pub fn set_plate(tx: &mut Tx<'_>, id: StructureId, plate: MountingPlate) -> Result<()> {
    tx.execute(Command::SetPlateSize {
        structure: id,
        plate: Some(plate),
    })
    .map(|_| ())
}

/// How close to the old edge of the plate a rail or duct is to count as
/// running the whole way across it, mm.
const SPAN_TOLERANCE_MM: f64 = 2.0;

/// The rails and ducts that follow a plate change from `old` to `new`, as
/// (rail, new length). A rail or duct that ran the whole way across the old
/// usable area keeps doing so; a shorter one is only shortened when the
/// smaller plate would leave it sticking out. Nothing is lengthened except
/// a full-width one, and nothing moves.
pub fn rails_following(
    project: &Project,
    id: StructureId,
    old: Plate,
    new: Plate,
) -> Vec<(RailId, f64)> {
    let (old_use, new_use) = (old.usable(), new.usable());
    let mut out = Vec::new();
    for r in project.all::<ModelRail>().filter(|r| r.structure == id) {
        // Along the run: its start, the old usable start and end, the new end.
        let (start, old_lo, old_hi, new_hi) = if r.vertical {
            (r.y, old_use.y, old_use.y + old_use.h, new_use.y + new_use.h)
        } else {
            (r.x, old_use.x, old_use.x + old_use.w, new_use.x + new_use.w)
        };
        let end = start + r.length;
        let spans = (start - old_lo).abs() <= SPAN_TOLERANCE_MM
            && (end - old_hi).abs() <= SPAN_TOLERANCE_MM;
        let wanted = if spans {
            // Same start, new end; a changed margin moves the start, which
            // is left to the person (the rail stays where devices sit).
            (new_hi - start).max(1.0)
        } else if end > new_hi + SPAN_TOLERANCE_MM {
            (new_hi - start).max(1.0)
        } else {
            continue;
        };
        if (wanted - r.length).abs() > 1e-6 {
            out.push((r.id, wanted));
        }
    }
    out
}

/// Sets the plate and lets the rails and ducts that ran across the old one
/// follow it. Returns how many were resized.
pub fn set_plate_following(
    tx: &mut Tx<'_>,
    id: StructureId,
    plate: MountingPlate,
) -> Result<usize> {
    let old = structure(tx.project(), id).and_then(|s| s.plate);
    set_plate(tx, id, plate)?;
    let Some(old) = old else {
        return Ok(0);
    };
    let to_plate = |p: MountingPlate| Plate {
        width: p.width,
        height: p.height,
        margin: p.margin,
    };
    let follow = rails_following(tx.project(), id, to_plate(old), to_plate(plate));
    for (rail, length) in &follow {
        let (width, height) = tx
            .project()
            .get::<ModelRail>(*rail)
            .map_or((0.0, 0.0), |r| (r.width, r.height));
        tx.execute(Command::SetRailSize {
            rail: *rail,
            length: *length,
            width,
            height,
        })?;
    }
    Ok(follow.len())
}

/// Moves devices that do not fit to a new cabinet that copies the plate and
/// every property (the chosen enclosure) of `id`, so a project with more
/// devices than one plate holds grows by cabinets instead of failing. The new
/// cabinet's location is the old one with `_2`, `_3`, ... added; `devices`
/// are re-tagged to it (their function and product levels stay). Devices
/// with no location, which only belong to the single cabinet of a project,
/// are first given the old cabinet's location so they keep their home.
/// One undo step with the caller's transaction. Returns the new cabinet, its
/// tag and how many devices moved; `None` when there is nothing to move.
pub fn move_to_new_cabinet(
    tx: &mut Tx<'_>,
    id: StructureId,
    devices: &[u64],
) -> Result<Option<(StructureId, novo_core::DeviceTag, usize)>> {
    if devices.is_empty() {
        return Ok(None);
    }
    let Some(old) = structure(tx.project(), id).cloned() else {
        return Ok(None);
    };
    let mut location = old.tag.location.clone();
    if location.is_empty() {
        location.push("CAB".to_owned());
    }
    // Homeless devices of a lone cabinet keep their home once there are two.
    let homeless: Vec<DeviceId> = belonging(tx.project(), id)
        .into_iter()
        .filter(|d| d.tag.location.is_empty())
        .map(|d| d.id)
        .collect();
    let base = location.last().cloned().unwrap_or_default();
    let base = base.split('_').next().unwrap_or("CAB").to_owned();
    let mut n = 2;
    let new_location = loop {
        let mut candidate = location.clone();
        *candidate.last_mut().unwrap_or(&mut String::new()) = format!("{base}_{n}");
        if !tx
            .project()
            .all::<Structure>()
            .any(|s| s.tag.location == candidate)
        {
            break candidate;
        }
        n += 1;
    };
    let mut tag = old.tag.clone();
    tag.location = new_location.clone();
    let new_id = tx.add_structure(tag.clone(), old.description.clone(), true)?;
    if let Some(plate) = old.plate {
        set_plate(tx, new_id, plate)?;
    }
    for (key, value) in &old.properties {
        tx.set_property(new_id, key.clone(), Some(value.clone()))?;
    }
    if old.tag.location.is_empty() {
        for device in homeless {
            let mut t = tx.project().get::<Device>(device).map(|d| d.tag.clone());
            if let Some(t) = t.as_mut() {
                t.location = location.clone();
                tx.set_tag(device, t.clone())?;
            }
        }
        tx.update::<Structure>(id, |s| s.tag.location = location.clone())?;
    }
    let mut moved = 0;
    for raw in devices {
        let device = DeviceId::from(*raw);
        let Some(mut t) = tx.project().get::<Device>(device).map(|d| d.tag.clone()) else {
            continue;
        };
        t.location = new_location.clone();
        tx.set_tag(device, t)?;
        moved += 1;
    }
    Ok(Some((new_id, tag, moved)))
}

/// Writes the surface of `device`'s placement in `structure`; the plate clears the property.
/// Errors name what is missing.
pub fn set_surface(
    tx: &mut Tx<'_>,
    structure: StructureId,
    device: u64,
    surface: &str,
) -> Result<()> {
    let id = tx
        .project()
        .all::<CabinetPlacement>()
        .find(|p| p.structure == structure && p.device == DeviceId::from(device))
        .map(|p| p.id)
        .ok_or_else(|| novo_core::ModelError::Format("that device is not placed".into()))?;
    let value = (surface != MAIN_PLATE).then(|| Value::Text(surface.to_owned()));
    tx.set_property(
        novo_core::AnyId::CabinetPlacement(id),
        SURFACE_PROPERTY,
        value,
    )
}

/// The plans for the devices the surface rules send to the door or another surface, applied the
/// way the Cabinet's Accept does (each plan, then the surface of its devices). A surface the
/// enclosure does not have gets none.
pub fn place_other_surfaces(tx: &mut Tx<'_>, id: StructureId) -> Result<()> {
    let Some(layout) = load(tx.project(), id) else {
        return Ok(());
    };
    let split = crate::autoplan::surface_split(tx.project(), id, &layout);
    let plans = crate::autoplan::surface_plans(tx.project(), id, &layout, &split);
    for (surface, plan) in &plans {
        apply_plan(tx, id, plan)?;
        for p in &plan.placements {
            set_surface(tx, id, p.id, surface)?;
        }
    }
    let placed: Vec<u64> = plans
        .iter()
        .flat_map(|(_, plan)| plan.placements.iter().map(|p| p.id))
        .collect();
    clear_door_swing(tx, id, Some(&placed))?;
    Ok(())
}

/// Moves every door device that touches something at any angle of the door's swing to the
/// nearest free place of the door that is clear over the whole swing: Place all fills the door
/// without looking at what stands behind it. Only the devices in `may_move` are moved (all with
/// `None`): a device someone placed by hand stays. Returns the devices that still touch
/// something, those left alone and those for which no place is clear.
pub fn clear_door_swing(
    tx: &mut Tx<'_>,
    id: StructureId,
    may_move: Option<&[u64]>,
) -> Result<Vec<u64>> {
    const STEP_MM: f64 = 10.0;
    const DOOR_GAP_MM: f64 = 10.0;
    let mut stuck = Vec::new();
    let Some(layout) = load(tx.project(), id) else {
        return Ok(stuck);
    };
    let (Some(enclosure), Some(report)) = (layout.enclosure, layout.swing_report()) else {
        return Ok(stuck);
    };
    let (surfaces, _) = crate::surfaces::Surfaces::from_enclosure(
        &enclosure,
        &layout.plate,
        &extra_surfaces(tx.project(), id),
    );
    let Some(door) = crate::swing::door_surface(&surfaces) else {
        return Ok(stuck);
    };
    let usable = door.plate().usable();
    let hit: std::collections::BTreeSet<u64> = report.hits.iter().map(|h| h.door_device).collect();
    let mut devices = layout.door_devices.clone();
    // One door device at a time is swept, to keep the search quick.
    let mut probe = layout;
    for n in hit {
        let Some(i) = devices.iter().position(|d| d.id == n) else {
            continue;
        };
        if may_move.is_some_and(|m| !m.contains(&n)) {
            stuck.push(n);
            continue;
        }
        let from = devices[i].rect;
        let mut places = Vec::new();
        let mut y = usable.y;
        while y + from.h <= usable.y + usable.h {
            let mut x = usable.x;
            while x + from.w <= usable.right() {
                places.push((x, y));
                x += STEP_MM;
            }
            y += STEP_MM;
        }
        let far = |p: &(f64, f64)| (p.0 - from.x).hypot(p.1 - from.y);
        places.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let clear = places.into_iter().find(|&(x, y)| {
            let rect = crate::Rect { x, y, ..from };
            let apart = devices
                .iter()
                .filter(|d| d.id != n)
                .all(|d| d.rect.gap(&rect) >= DOOR_GAP_MM);
            if !apart {
                return false;
            }
            probe.door_devices = vec![DoorDevice {
                rect,
                ..devices[i].clone()
            }];
            probe.swing_report().is_some_and(|r| r.is_clean())
        });
        let Some((x, y)) = clear else {
            stuck.push(n);
            continue;
        };
        devices[i].rect = crate::Rect { x, y, ..from };
        let placement = tx
            .project()
            .all::<CabinetPlacement>()
            .find(|p| p.structure == id && p.device.raw() == n)
            .map(|p| p.id);
        if let Some(placement) = placement {
            tx.update::<CabinetPlacement>(placement, |p| {
                p.x = x;
                p.y = y;
            })?;
        }
    }
    Ok(stuck)
}

/// Applies a plan inside one edit, so `place all` is one undo step: adds the
/// plan's rails, then places each device on its rail. Devices that are
/// already placed are left where they are.
pub fn apply_plan(tx: &mut Tx<'_>, id: StructureId, plan: &Plan) -> Result<()> {
    let mut rails: HashMap<u64, (RailId, bool, f64, f64)> = HashMap::new();
    for rail in &plan.rails {
        let created = tx.execute(Command::AddRail {
            structure: id,
            x: rail.x,
            y: rail.y,
            length: rail.length,
            kind: RailKind::DinRail,
            vertical: rail.vertical,
            width: 0.0,
            height: 0.0,
        })?;
        if let Some(novo_core::AnyId::Rail(model_id)) = created.first() {
            rails.insert(rail.id, (*model_id, rail.vertical, rail.x, rail.y));
        }
    }
    for rail in &plan.reused {
        rails.insert(
            rail.id,
            (RailId::from(rail.id), rail.vertical, rail.x, rail.y),
        );
    }
    for duct in &plan.ducts {
        let created = tx.execute(Command::AddRail {
            structure: id,
            x: duct.x,
            y: duct.y,
            length: duct.length,
            kind: RailKind::Duct,
            vertical: duct.vertical,
            width: duct.width,
            height: duct.height,
        })?;
        if let Some(novo_core::AnyId::Rail(rail)) = created.first() {
            tx.set_property(
                *rail,
                DUCT_CLASS_KEY,
                Some(Value::Text(duct.class.as_str().to_owned())),
            )?;
        }
    }
    // Arrange tools: devices that are on the plate already move.
    for m in &plan.moves {
        let rail = if m.new_rail {
            rails.get(&m.rail).map(|(rail, ..)| *rail)
        } else {
            Some(RailId::from(m.rail))
        };
        tx.execute(Command::PlaceDevice {
            device: DeviceId::from(m.id),
            structure: id,
            x: m.x,
            y: m.y,
            rotated: m.rotated,
            rail: rail.map(|r| (r, m.offset)),
        })?;
    }
    for p in &plan.placements {
        let device = DeviceId::from(p.id);
        if tx
            .project()
            .all::<CabinetPlacement>()
            .any(|q| q.device == device)
        {
            continue;
        }
        let rail = rails
            .get(&p.rail)
            .map(|(rail, vertical, x, y)| (*rail, if *vertical { p.y - y } else { p.x - x }));
        tx.execute(Command::PlaceDevice {
            device,
            structure: id,
            x: p.x,
            y: p.y,
            rotated: false,
            rail,
        })?;
    }
    Ok(())
}

fn text_property(project: &Project, device: &Device, key: &str) -> Option<String> {
    device.parts.iter().find_map(|part| {
        match project.get::<novo_core::Part>(*part)?.properties.get(key)? {
            Value::Text(t) if !t.trim().is_empty() => Some(t.clone()),
            _ => None,
        }
    })
}

/// What a placed device needs machined, read from the first of its parts
/// that has each of the mounting, hole pattern and cut-out keys.
pub fn features(project: &Project, device: &Device) -> DeviceFeatures {
    features_from_text(
        device.id.raw(),
        device.tag.to_string(),
        text_property(project, device, MOUNTING_KEY).as_deref(),
        text_property(project, device, HOLE_PATTERN_KEY).as_deref(),
        text_property(project, device, CUTOUT_KEY).as_deref(),
    )
}

/// The plate drawing documents and drill table of an enclosure; `None`
/// when it has no plate.
pub fn plate_documents(
    project: &Project,
    id: StructureId,
) -> Option<(Vec<PlateDocument>, DrillTable)> {
    let layout = load(project, id)?;
    let features: Vec<DeviceFeatures> = layout
        .placements
        .iter()
        .filter_map(|p| project.get::<Device>(DeviceId::from(p.id)))
        .map(|d| features(project, d))
        .collect();
    let title = structure(project, id)?.tag.to_string();
    Some(documents(&title, &layout, &features))
}

/// The hand drilling plan of an enclosure; `None` when it has no plate. The
/// origin of each device's data is read from its part's
/// [`crate::drill_plan::BASIS_KEY`].
pub fn drill_plan(project: &Project, id: StructureId, project_name: &str) -> Option<DrillPlan> {
    let layout = load(project, id)?;
    let mut basis = std::collections::HashMap::new();
    let features: Vec<DeviceFeatures> = layout
        .placements
        .iter()
        .filter_map(|p| project.get::<Device>(DeviceId::from(p.id)))
        .map(|d| {
            let f = features(project, d);
            basis.insert(
                f.label.clone(),
                Basis::from_text(text_property(project, d, BASIS_KEY).as_deref()),
            );
            f
        })
        .collect();
    let title = structure(project, id)?.tag.to_string();
    let table = crate::drill::drill_table(&layout, &features);
    let mut out = plan(project_name, &title, &layout, &table, &basis, true);
    let st = structure(project, id)?;
    let spec = crate::spec::EnclosureSpec::read(&st.properties);
    let plate = st.plate.map(|p| crate::spec_output::PlateSize {
        width: p.width,
        height: p.height,
    });
    out.enclosure = crate::spec_output::drill_lines(&spec, plate);
    Some(out)
}

/// The 1:1 drilling template sheets and drill table of an enclosure; `None`
/// when it has no plate.
pub fn template_documents(
    project: &Project,
    id: StructureId,
) -> Option<(Vec<TemplateSheet>, DrillTable)> {
    let layout = load(project, id)?;
    let features: Vec<DeviceFeatures> = layout
        .placements
        .iter()
        .filter_map(|p| project.get::<Device>(DeviceId::from(p.id)))
        .map(|d| features(project, d))
        .collect();
    let title = structure(project, id)?.tag.to_string();
    Some(template_sheets(&title, &layout, &features))
}

/// Places a device on the plate at `(x, y)` (its top left), or moves it
/// there. It is mounted on a DIN rail when the rail's line runs through its
/// centre and it lies on the rail's run (what the snap of the Cabinet and 3D
/// views gives), and leaves the rail it was on otherwise.
pub fn place_device(
    tx: &mut Tx<'_>,
    id: StructureId,
    device: u64,
    x: f64,
    y: f64,
    rotated: bool,
) -> Result<()> {
    // A device dropped past the end of a full rail makes the rail longer, in
    // the same step (one undo).
    if let Some((rail, length, offset)) = grown_rail(tx.project(), id, device, (x, y), rotated) {
        let (width, height) = tx
            .project()
            .get::<ModelRail>(RailId::from(rail))
            .map_or((0.0, 0.0), |r| (r.width, r.height));
        tx.execute(Command::SetRailSize {
            rail: RailId::from(rail),
            length,
            width,
            height,
        })?;
        return tx
            .execute(Command::PlaceDevice {
                device: DeviceId::from(device),
                structure: id,
                x,
                y,
                rotated,
                rail: Some((RailId::from(rail), offset)),
            })
            .map(|_| ());
    }
    let rail = mount_of(tx.project(), id, device, (x, y), rotated)
        .map(|(rail, offset)| (RailId::from(rail), offset));
    tx.execute(Command::PlaceDevice {
        device: DeviceId::from(device),
        structure: id,
        x,
        y,
        rotated,
        rail,
    })
    .map(|_| ())
}

/// The rail that has to grow for a device standing at `at` to be mounted on
/// it: `(rail, new length, offset of the device along it)`. `None` when no
/// rail has to grow (the device fits, or is nowhere near the end of a rail).
fn grown_rail(
    project: &Project,
    id: StructureId,
    device: u64,
    at: (f64, f64),
    rotated: bool,
) -> Option<(u64, f64, f64)> {
    let dev = project.get::<Device>(DeviceId::from(device))?;
    let layout = load(project, id)?;
    let size = device_size(project, dev);
    let size = if rotated {
        (size.height, size.width)
    } else {
        (size.width, size.height)
    };
    let usable = layout.plate.usable();
    let mount = crate::mount::snap_to_rail_extending(
        &layout.rails,
        &layout.placements,
        device,
        size,
        at,
        crate::mount::SNAP_GAP_MM,
        Some((usable.x + usable.w, usable.y + usable.h)),
    )?;
    let length = mount.grow_to?;
    ((mount.at.0 - at.0).abs() < 0.5 && (mount.at.1 - at.1).abs() < 0.5).then_some((
        mount.rail,
        length,
        mount.offset,
    ))
}

/// The rail a device standing at `at` on the plate of `id` is mounted on, and
/// its distance from the rail's start. A device on the door or another
/// surface is on no rail.
pub fn mount_of(
    project: &Project,
    id: StructureId,
    device: u64,
    at: (f64, f64),
    rotated: bool,
) -> Option<(u64, f64)> {
    let dev = project.get::<Device>(DeviceId::from(device))?;
    let on_other_surface = project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == id && p.device == dev.id)
        .any(|p| {
            matches!(
                p.properties.get(SURFACE_PROPERTY),
                Some(Value::Text(name))
                    if !name.trim().is_empty() && !name.trim().eq_ignore_ascii_case(MAIN_PLATE)
            )
        });
    if on_other_surface {
        return None;
    }
    let size = device_size(project, dev);
    let size = if rotated {
        (size.height, size.width)
    } else {
        (size.width, size.height)
    };
    let rails: Vec<Rail> = project
        .all::<ModelRail>()
        .filter(|r| r.structure == id && r.kind == RailKind::DinRail)
        .map(|r| Rail {
            id: r.id.raw(),
            x: r.x,
            y: r.y,
            length: r.length,
            vertical: r.vertical,
        })
        .collect();
    crate::mount::mounted_on(&rails, size, at)
}

fn placement_of(tx: &Tx<'_>, device: u64) -> Option<(novo_core::CabinetPlacementId, bool)> {
    let device = DeviceId::from(device);
    tx.project()
        .all::<CabinetPlacement>()
        .find(|p| p.device == device)
        .map(|p| (p.id, p.rotated))
}

/// Turns a placed device by 90 degrees. A device that is not placed is left alone.
pub fn rotate_device(tx: &mut Tx<'_>, device: u64) -> Result<()> {
    if let Some((placement, rotated)) = placement_of(tx, device) {
        tx.execute(Command::RotatePlacement {
            placement,
            rotated: !rotated,
        })?;
    }
    Ok(())
}

/// Takes a device off the plate. A device that is not placed is left alone.
pub fn unplace_device(tx: &mut Tx<'_>, device: u64) -> Result<()> {
    if let Some((placement, _)) = placement_of(tx, device) {
        tx.execute(Command::RemovePlacement { placement })?;
    }
    Ok(())
}

/// Structure property keys of the enclosure interior and door. They are
/// free-form properties, so no model change is needed.
pub mod keys {
    pub const INTERIOR_WIDTH: &str = "interior_width_mm";
    pub const INTERIOR_HEIGHT: &str = "interior_height_mm";
    pub const INTERIOR_DEPTH: &str = "interior_depth_mm";
    pub const WALL_THICKNESS: &str = "wall_thickness_mm";
    pub const PLATE_SETBACK: &str = "plate_setback_mm";
    pub const DOOR_HINGE: &str = "door_hinge";
    pub const DOOR_ANGLE: &str = "door_angle_deg";
    pub const DOOR_INNER: &str = "door_inner_mm";
    pub const FRONT_CLEARANCE: &str = "front_clearance_mm";
    pub const HINGE_SIDE_CLEARANCE: &str = "hinge_side_clearance_mm";
}

/// The depth of a device: its own `depth_mm` property, else the first of its
/// parts that has one (the rule in [`crate::enclosure::device_depth`]).
pub fn device_depth(project: &Project, device: &Device) -> Option<f64> {
    let own = device.properties.get(DEPTH_KEY).and_then(number);
    let parts = device.parts.iter().map(|part| {
        project
            .get::<novo_core::Part>(*part)
            .and_then(|part| part.properties.get(DEPTH_KEY).and_then(number))
    });
    crate::enclosure::device_depth(own, parts)
}

/// The `surface.<name>` structure properties (extra plates and profiles, or
/// resized standard surfaces) as `(name, text)` pairs for
/// [`crate::surfaces::Surfaces::from_enclosure`].
pub fn extra_surfaces(project: &Project, id: StructureId) -> Vec<(String, String)> {
    let Some(s) = structure(project, id) else {
        return Vec::new();
    };
    s.properties
        .iter()
        .filter_map(|(k, v)| {
            let name = k.strip_prefix(crate::surfaces::SURFACE_SIZE_PREFIX)?;
            match v {
                Value::Text(t) => Some((name.to_string(), t.clone())),
                _ => None,
            }
        })
        .collect()
}

/// The interior and door stored on an enclosure. `None` until width, height
/// and depth of the interior are all set. A door exists once a hinge side is
/// set.
/// The wiring openings stored as `opening.<name>` structure properties, and
/// the sentences for those that could not be read.
pub fn openings_of(project: &Project, id: StructureId) -> (Vec<Opening>, Vec<String>) {
    let Some(s) = structure(project, id) else {
        return Default::default();
    };
    let props: Vec<(String, String)> = s
        .properties
        .iter()
        .filter_map(|(k, v)| {
            let name = k.strip_prefix(OPENING_PREFIX)?;
            match v {
                Value::Text(t) => Some((name.to_string(), t.clone())),
                _ => Some((name.to_string(), String::new())),
            }
        })
        .collect();
    crate::openings::parse_all(&props)
}

/// The cable entries (`entry.<name>`) and gland plates (`entryplate.<name>`) stored on a
/// structure, and the sentences for those that could not be read. The single-entry keys
/// (`entry.x_mm` and friends) are not entries.
pub fn entries_of(
    project: &Project,
    id: StructureId,
) -> (
    Vec<crate::entries::Entry>,
    Vec<crate::entry_work::EntryPlate>,
    Vec<String>,
) {
    let Some(s) = structure(project, id) else {
        return Default::default();
    };
    let text = |v: &Value| match v {
        Value::Text(t) => t.clone(),
        _ => String::new(),
    };
    let of = |prefix: &str| -> Vec<(String, String)> {
        s.properties
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_string(), text(v))))
            .collect()
    };
    let (entries, mut problems) = crate::entries::parse_all(&of(crate::entries::ENTRY_PREFIX));
    let (plates, more) = crate::entry_work::parse_plates(&of(crate::entry_work::PLATE_PREFIX));
    problems.extend(more);
    (entries, plates, problems)
}

/// Names of the surfaces of a structure: the main plate, the standard
/// surfaces of its enclosure, and the extra plates and profiles named by
/// `surface.<name>` properties.
pub fn surface_names(
    project: &Project,
    id: StructureId,
    enclosure: Option<&Enclosure>,
    plate: &Plate,
) -> Vec<String> {
    let extra: Vec<(String, String)> = structure(project, id)
        .map(|s| {
            s.properties
                .iter()
                .filter_map(|(k, v)| {
                    let name = k.strip_prefix(crate::surfaces::SURFACE_SIZE_PREFIX)?;
                    match v {
                        Value::Text(t) => Some((name.to_string(), t.clone())),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    match enclosure {
        Some(e) => crate::surfaces::Surfaces::from_enclosure(e, plate, &extra)
            .0
            .list
            .into_iter()
            .map(|s| s.name)
            .collect(),
        None => vec![crate::surfaces::MAIN_PLATE.to_string()],
    }
}

/// The structure node of a panel. A panel is named by its location alone
/// ([`Project::panels`]: `+GIR+MCC`), while the node may carry a plant and a
/// function too (`=CRN+GIR+MCC`). Among the nodes at that location an
/// enclosure wins, then the one with exactly `panel`'s tag, then one with a
/// plate.
/// Every lookup of a shown, picked or typed panel goes through here or
/// [`panel_enclosure`].
pub fn panel_structure<'a>(project: &'a Project, panel: &DeviceTag) -> Option<&'a Structure> {
    project
        .structures()
        .filter(|s| !s.tag.location.is_empty() && s.tag.location == panel.location)
        .min_by_key(|s| {
            (
                !s.enclosure,
                s.tag != *panel,
                s.plate.is_none(),
                !s.tag.function.is_empty(),
                s.tag.to_string(),
            )
        })
}

/// The panel a tag is in, named as [`Project::panels`] names it.
pub fn panel_of(tag: &DeviceTag) -> DeviceTag {
    DeviceTag {
        location: tag.location.clone(),
        ..Default::default()
    }
}

/// The cabinet of a panel; `None` when the panel is not an enclosure (yet).
pub fn panel_enclosure<'a>(project: &'a Project, panel: &DeviceTag) -> Option<&'a Structure> {
    panel_structure(project, panel).filter(|s| s.enclosure)
}

pub fn enclosure_of(project: &Project, id: StructureId) -> Option<Enclosure> {
    let s = structure(project, id)?;
    let get = |key: &str| s.properties.get(key).and_then(number);
    let positive = |key: &str| get(key).filter(|v| *v > 0.0);
    let spec = EnclosureSpec::read(&s.properties);
    // A chosen enclosure gives the inside from its record; the door dialog
    // only overrides single numbers (and marks them typed, `set_enclosure`).
    let from_spec = spec.shell_missing().is_none() && !spec.is_empty();
    let inner = spec.door_inner_depth.map(|f| f.value);
    let door = match s.properties.get(keys::DOOR_HINGE) {
        Some(Value::Text(text)) => Hinge::parse(text).map(|hinge| Door {
            hinge,
            max_angle: get(keys::DOOR_ANGLE).unwrap_or(DEFAULT_DOOR_ANGLE_DEG),
            inner_depth: inner
                .or_else(|| get(keys::DOOR_INNER))
                .unwrap_or(0.0)
                .max(0.0),
        }),
        _ => None,
    };
    if from_spec && let Ok(i) = spec.interior() {
        return Some(Enclosure {
            width: i.width,
            height: i.height,
            depth: i.depth,
            plate_setback: spec.plate_setback.map_or(0.0, |f| f.value).max(0.0),
            door,
            front_clearance: get(keys::FRONT_CLEARANCE).filter(|v| *v >= 0.0),
            hinge_side_clearance: get(keys::HINGE_SIDE_CLEARANCE).filter(|v| *v >= 0.0),
        });
    }
    Some(Enclosure {
        width: positive(keys::INTERIOR_WIDTH)?,
        height: positive(keys::INTERIOR_HEIGHT)?,
        depth: positive(keys::INTERIOR_DEPTH)?,
        plate_setback: get(keys::PLATE_SETBACK).unwrap_or(0.0).max(0.0),
        door,
        front_clearance: get(keys::FRONT_CLEARANCE).filter(|v| *v >= 0.0),
        hinge_side_clearance: get(keys::HINGE_SIDE_CLEARANCE).filter(|v| *v >= 0.0),
    })
}

/// One line when a chosen enclosure lacks a number the door or the 3D shell
/// needs; they never fall back to a default size or depth then.
pub fn spec_problem(project: &Project, id: StructureId) -> Option<String> {
    let s = structure(project, id)?;
    EnclosureSpec::read(&s.properties)
        .shell_missing()
        .map(|m| m.to_string())
}

/// The record of an enclosure, if one was chosen.
pub fn spec_of(project: &Project, id: StructureId) -> Option<EnclosureSpec> {
    let spec = EnclosureSpec::read(&structure(project, id)?.properties);
    (!spec.is_empty()).then_some(spec)
}

/// Stores the interior and door on an enclosure; a value that is `None`
/// removes its property.
pub fn set_enclosure(tx: &mut Tx<'_>, id: StructureId, e: &Enclosure) -> Result<()> {
    let float = |v: f64| Some(Value::Float(v));
    let door = e.door;
    let entries: [(&str, Option<Value>); 9] = [
        (keys::INTERIOR_WIDTH, float(e.width)),
        (keys::INTERIOR_HEIGHT, float(e.height)),
        (keys::INTERIOR_DEPTH, float(e.depth)),
        (keys::PLATE_SETBACK, float(e.plate_setback)),
        (
            keys::DOOR_HINGE,
            door.map(|d| Value::Text(d.hinge.as_str().to_owned())),
        ),
        (keys::DOOR_ANGLE, door.and_then(|d| float(d.max_angle))),
        (keys::DOOR_INNER, door.and_then(|d| float(d.inner_depth))),
        (keys::FRONT_CLEARANCE, e.front_clearance.and_then(float)),
        (
            keys::HINGE_SIDE_CLEARANCE,
            e.hinge_side_clearance.and_then(float),
        ),
    ];
    for (key, value) in entries {
        tx.set_property(id, key, value)?;
    }
    override_spec(tx, id, e)
}

/// A dialog edit on a chosen enclosure changes the record only where the
/// number differs from it, and marks that number typed.
fn override_spec(tx: &mut Tx<'_>, id: StructureId, e: &Enclosure) -> Result<()> {
    let Some(mut props) = tx
        .project()
        .get::<Structure>(id)
        .map(|s| s.properties.clone())
    else {
        return Ok(());
    };
    let spec = EnclosureSpec::read(&props);
    if spec.shell_missing().is_some() || spec.is_empty() {
        return Ok(());
    }
    let Ok(old) = spec.interior() else {
        return Ok(());
    };
    let wall = spec.wall.map_or(0.0, |f| f.value);
    let typed = |v: f64| Some(Field::new(v, Source::Typed));
    let mut next = spec.clone();
    if (e.width - old.width).abs() > 1e-9 {
        next.width = typed(e.width + 2.0 * wall);
    }
    if (e.height - old.height).abs() > 1e-9 {
        next.height = typed(e.height + 2.0 * wall);
    }
    if (e.depth - old.depth).abs() > 1e-9 {
        next.depth = typed(e.depth + 2.0 * wall);
    }
    if spec
        .plate_setback
        .is_some_and(|f| (f.value - e.plate_setback).abs() > 1e-9)
    {
        next.plate_setback = typed(e.plate_setback);
    }
    let inner = e.door.map_or(0.0, |d| d.inner_depth);
    if spec
        .door_inner_depth
        .map_or(inner != 0.0, |f| (f.value - inner).abs() > 1e-9)
    {
        next.door_inner_depth = typed(inner);
    }
    if next == spec {
        return Ok(());
    }
    next.write(&mut props);
    for (k, v) in props.iter().filter(|(k, _)| k.starts_with("encl.")) {
        tx.set_property(id, k, Some(v.clone()))?;
    }
    Ok(())
}
