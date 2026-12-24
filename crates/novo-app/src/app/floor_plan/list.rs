//! The circuit list of the floor plans as CSV: one row per circuit with its
//! points and, where routes are drawn, its cable.

use novo_checks::plan::{self, cable, materials, rooms, route};
use novo_core::{Project, SymbolRole};
use novo_util::csv;

const HEAD: [&str; 11] = [
    "Circuit",
    "Description",
    "Sockets",
    "Lights",
    "Switches",
    "Points",
    "Cable to order m (estimate)",
    "To farthest point m (estimate)",
    "Breaker A",
    "Cable mm2",
    "Voltage drop % (estimate)",
];

pub(in crate::app) fn circuit_list(project: &Project) -> String {
    let runs = route::runs(project);
    let mut out = row(HEAD.map(str::to_owned));
    for c in plan::circuits(project) {
        let mut points: Vec<String> = c
            .points
            .iter()
            .filter_map(|&s| match project.symbol(s)?.role {
                SymbolRole::Device { device, .. } => project.device(device),
                _ => None,
            })
            .map(|d| d.tag.to_string().trim_start_matches('-').to_owned())
            .collect();
        points.sort_by_cached_key(|t| plan::natural(t));
        let run = runs.get(&c.device).filter(|r| r.drawn_m > 0.0);
        let metres = |m: Option<f64>| m.map_or_else(String::new, |m| format!("{m:.1}"));
        let fitted = cable::of(project, c.device, run);
        let plain = |v: Option<f64>| v.map_or_else(String::new, |v| v.to_string());
        out.push_str(&row([
            c.tag.trim_start_matches('-').to_owned(),
            c.name.clone(),
            c.sockets.to_string(),
            c.lights.to_string(),
            c.switches.to_string(),
            points.join(" "),
            metres(run.map(|r| r.total_m)),
            metres(run.and_then(|r| r.farthest_m)),
            plain(fitted.rated_a),
            plain(fitted.section_mm2),
            metres(fitted.drop_percent),
        ]));
    }
    out
}

/// What to buy, room by room.
pub(in crate::app) fn materials_list(project: &Project) -> String {
    let mut out = row(["Room", "Item", "Quantity", "Unit"].map(str::to_owned));
    for line in materials::list(project) {
        let quantity = if line.unit == "m" {
            format!("{:.1}", line.quantity)
        } else {
            format!("{:.0}", line.quantity)
        };
        out.push_str(&row([line.room, line.item, quantity, line.unit.into()]));
    }
    out
}

/// One row per room of every plan page.
pub(in crate::app) fn room_list(project: &Project) -> String {
    let mut out = row(ROOM_HEAD.map(str::to_owned));
    for r in rooms::summaries(project) {
        let page = project
            .page(r.page)
            .map_or_else(String::new, |p| p.name.clone());
        out.push_str(&row([
            page,
            r.name,
            format!("{:.1}", r.area_m2),
            r.sockets.to_string(),
            r.lights.to_string(),
            r.switches.to_string(),
        ]));
    }
    out
}

const ROOM_HEAD: [&str; 6] = [
    "Page",
    "Room",
    "Floor area m2",
    "Sockets",
    "Lights",
    "Switches",
];

fn row<const N: usize>(cells: [String; N]) -> String {
    let cells: Vec<String> = cells
        .into_iter()
        .map(|c| {
            let c = if csv::needs_guard(&c) {
                csv::guard(&c, true)
            } else {
                c
            };
            csv::field(&c, ',')
        })
        .collect();
    format!("{}\r\n", cells.join(","))
}
