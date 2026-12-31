//! Room at the cable entries: how full a gland plate is, lock nuts that hang over its edge, and
//! the room a cable needs to bend behind its gland. Pure, like [`crate::entry_work`].
//!
//! The nut sizes are the typical figures of [`crate::entry_work::dims`]. The bend radius is a
//! planning value, a multiple of the cable's outside diameter; the cable maker's data sheet
//! decides it. Both are estimates and the sentences say so.

use crate::entries::{Assignment, CableNeed, Entry, Side};
use crate::entry_work::{EntryPlate, footprint_mm};
use crate::state::CabinetLayout;

/// Inside bend radius as a multiple of the outside diameter, unless the enclosure states one.
/// A planning value for a fixed cable, not taken from a standard.
pub const BEND_FACTOR: f64 = 6.0;

/// Structure property that replaces [`BEND_FACTOR`] on one enclosure.
pub const BEND_FACTOR_KEY: &str = "bend_radius_factor";

/// How much of a gland plate its entries take.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateUse {
    pub plate: String,
    /// Entries on the plate.
    pub entries: usize,
    /// Area of the lock nuts (each a square of its width across the corners) over the plate's.
    pub fill: f64,
}

/// The use of every gland plate, in the order of `plates`.
pub fn plate_use(plates: &[EntryPlate], entries: &[Entry]) -> Vec<PlateUse> {
    plates
        .iter()
        .map(|p| {
            let on: Vec<&Entry> = entries
                .iter()
                .filter(|e| e.plate.as_deref() == Some(p.name.as_str()))
                .collect();
            let taken: f64 = on.iter().map(|e| footprint_mm(e.size).powi(2)).sum();
            PlateUse {
                plate: p.name.clone(),
                entries: on.len(),
                fill: taken / (p.w * p.h),
            }
        })
        .collect()
}

/// Lock nuts that hang over the edge of their gland plate. A hole outside the plate is reported
/// by the drill table already.
pub fn overhangs(plates: &[EntryPlate], entries: &[Entry]) -> Vec<String> {
    let mut out = Vec::new();
    for e in entries {
        let Some(p) = plates.iter().find(|p| e.plate.as_deref() == Some(&p.name)) else {
            continue;
        };
        let (x, y) = (e.x - p.x, e.y - p.y);
        if x < 0.0 || y < 0.0 || x > p.w || y > p.h {
            continue;
        }
        let room = x.min(y).min(p.w - x).min(p.h - y);
        // To a tenth, so that a nut that just fits is not reported for rounding noise.
        let over = ((footprint_mm(e.size) / 2.0 - room) * 10.0).round() / 10.0;
        if over > 0.0 {
            out.push(format!(
                "Entry {}: the lock nut hangs {:.0} mm over the edge of gland plate {} \
                 (typical nut size).",
                e.name,
                over.ceil(),
                p.name
            ));
        }
    }
    out
}

/// Straight room a cable of `od_mm` needs behind its entry before it has turned: the inside bend
/// radius and the cable itself, to its outer side.
pub fn bend_room_mm(od_mm: f64, factor: f64) -> f64 {
    factor * od_mm + od_mm
}

/// What the entries tab says about room: a line per gland plate, then every problem.
pub fn notes(
    layout: &CabinetLayout,
    needs: &[CableNeed],
    assignment: &Assignment,
    factor: f64,
) -> (Vec<String>, Vec<String>) {
    let use_lines = plate_use(&layout.entry_plates, &layout.entries)
        .into_iter()
        .map(|u| {
            format!(
                "Gland plate {}: {} {}, lock nuts take {:.0} % of it (typical nut sizes).",
                u.plate,
                u.entries,
                if u.entries == 1 { "gland" } else { "glands" },
                u.fill * 100.0
            )
        })
        .collect();
    let mut problems = overhangs(&layout.entry_plates, &layout.entries);
    problems.extend(bend_problems(layout, needs, assignment, factor));
    (use_lines, problems)
}

/// Cables whose entry is on an edge of the mounting plate and has less straight room in front of
/// it, up to the first device, than their bend needs. Floor and roof entries turn in the depth
/// of the enclosure and are not judged.
pub fn bend_problems(
    layout: &CabinetLayout,
    needs: &[CableNeed],
    assignment: &Assignment,
    factor: f64,
) -> Vec<String> {
    let devices: Vec<_> = layout.on_plate().iter().map(|p| p.footprint()).collect();
    let (width, height) = (layout.plate.width, layout.plate.height);
    let mut out = Vec::new();
    for a in &assignment.assigned {
        let Some(e) = layout.entries.iter().find(|e| e.name == a.entry) else {
            continue;
        };
        let Some(cable) = needs.iter().find(|n| n.tag == a.cable) else {
            continue;
        };
        let Some(od) = cable.od_mm else {
            continue;
        };
        let half = od / 2.0;
        // Room from the entry to the first device in its path, else to the far plate edge.
        let room = devices
            .iter()
            .filter_map(|d| {
                let across_x = d.x < e.x + half && d.x + d.w > e.x - half;
                let across_y = d.y < e.y + half && d.y + d.h > e.y - half;
                match e.side {
                    Side::Bottom if across_x => Some(e.y - (d.y + d.h)),
                    Side::Top if across_x => Some(d.y - e.y),
                    Side::Left if across_y => Some(d.x - e.x),
                    Side::Right if across_y => Some(e.x - (d.x + d.w)),
                    _ => None,
                }
            })
            .fold(f64::INFINITY, f64::min);
        let edge = match e.side {
            Side::Bottom => e.y,
            Side::Top => height - e.y,
            Side::Left => width - e.x,
            Side::Right => e.x,
            Side::Floor | Side::Roof => continue,
        };
        let room = room.min(edge).max(0.0);
        let need = bend_room_mm(od, factor);
        if room < need {
            out.push(format!(
                "Cable {} at entry {}: {:.0} mm to bend in, {:.0} mm needed (planning radius \
                 {factor} x {od:.1} mm plus the cable's own {od:.1} mm{}; check the cable's data \
                 sheet).",
                a.cable,
                e.name,
                room.floor(),
                need.ceil(),
                if cable.od_estimated {
                    ", estimated diameter"
                } else {
                    ""
                }
            ));
        }
    }
    out
}
