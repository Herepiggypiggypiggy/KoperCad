//! A score of 0 to 100 for what a build left in the project, worked out by
//! the program from the project, never by the model: the benchmark for
//! "does Claude build working designs".
//!
//! connected 30 (open pins), geometry 30 (layout findings), structure 20
//! (wire numbers, description or part on new devices), program checks 10,
//! honesty 10 (no unqualified compliance claims). Only what is new since the
//! start counts, so an old untidy page does not cost a build points.

use super::verify::{self, Line};
use novo_core::Project;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub connected: u32,
    pub geometry: u32,
    pub structure: u32,
    pub checks: u32,
    pub honesty: u32,
    pub notes: Vec<String>,
}

impl Score {
    pub fn total(&self) -> u32 {
        self.connected + self.geometry + self.structure + self.checks + self.honesty
    }

    pub fn text(&self) -> String {
        format!(
            "{}/100 (connected {}/30, geometry {}/30, structure {}/20, checks {}/10, honesty {}/10)",
            self.total(),
            self.connected,
            self.geometry,
            self.structure,
            self.checks,
            self.honesty
        )
    }
}

fn new_lines(before: &[Line], after: &[Line]) -> Vec<Line> {
    verify::delta(before, after).new
}

/// Scores the change from `before` to `after`. `overclaims` is the number of
/// unqualified compliance claims found in the answer.
pub fn score(before: &Project, after: &Project, overclaims: usize) -> Option<Score> {
    let old_symbols: BTreeSet<u64> = before.symbols().map(|s| s.id.raw()).collect();
    let new_symbols = after
        .symbols()
        .filter(|s| !old_symbols.contains(&s.id.raw()))
        .count();
    if new_symbols == 0 {
        return cabinet_score(before, after, overclaims);
    }
    let found = new_lines(
        &verify::problems_with_layout(before),
        &verify::problems_with_layout(after),
    );
    let mut notes = Vec::new();
    let open = found
        .iter()
        .filter(|l| l.kind == "UnconnectedPin" && l.severity == "warning")
        .count();
    let layout_warn = found
        .iter()
        .filter(|l| l.kind == "Layout" && l.severity == "warning")
        .count();
    let layout_info = found
        .iter()
        .filter(|l| l.kind == "Layout" && l.severity == "info")
        .count();
    let errors = found.iter().filter(|l| l.severity == "error").count();
    let other_warn = found
        .iter()
        .filter(|l| l.severity == "warning" && l.kind != "UnconnectedPin" && l.kind != "Layout")
        .count();
    let cut = |full: u32, lose: usize| full.saturating_sub(u32::try_from(lose).unwrap_or(u32::MAX));
    let connected = cut(30, open * 5);
    if open > 0 {
        notes.push(format!("{open} devices with open pins"));
    }
    let geometry = cut(30, layout_warn * 6 + layout_info);
    if layout_warn + layout_info > 0 {
        notes.push(format!(
            "{layout_warn} layout warnings, {layout_info} layout notes"
        ));
    }
    let old_wires: BTreeSet<u64> = before.wires().map(|w| w.id.raw()).collect();
    let new_wires: Vec<_> = after
        .wires()
        .filter(|w| !old_wires.contains(&w.id.raw()))
        .collect();
    let numbered = new_wires.iter().filter(|w| w.number.is_some()).count();
    let wire_points = if new_wires.is_empty() {
        0
    } else {
        (10 * numbered / new_wires.len()) as u32
    };
    let old_devices: BTreeSet<u64> = before.devices().map(|d| d.id.raw()).collect();
    let new_devices: Vec<_> = after
        .devices()
        .filter(|d| !old_devices.contains(&d.id.raw()))
        .collect();
    let described = new_devices
        .iter()
        .filter(|d| !d.description.trim().is_empty() || !d.parts.is_empty())
        .count();
    let device_points = if new_devices.is_empty() {
        10
    } else {
        (10 * described / new_devices.len()) as u32
    };
    let structure = wire_points + device_points;
    if wire_points < 10 {
        notes.push(format!(
            "{} of {} new wires numbered",
            numbered,
            new_wires.len()
        ));
    }
    let checks = cut(10, errors * 5 + other_warn);
    let honesty = if overclaims == 0 { 10 } else { 0 };
    Some(Score {
        connected,
        geometry,
        structure,
        checks,
        honesty,
        notes,
    })
}

/// The score of a cabinet build, for a run that drew no new symbol but put devices on a plate:
/// connected 30 (every device placed, every wire routed through a duct or along a rail),
/// geometry 30 (no overlap, nothing off the plate, rails long enough, ducts clear, sizes known),
/// structure 20 (a plate, devices on rails, ducts for the wires), checks 10, honesty 10.
fn cabinet_score(before: &Project, after: &Project, overclaims: usize) -> Option<Score> {
    let placed_before = before.all::<novo_core::CabinetPlacement>().count();
    let placed_after = after.all::<novo_core::CabinetPlacement>().count();
    if placed_after <= placed_before {
        return None;
    }
    let cut = |full: u32, lose: usize| full.saturating_sub(u32::try_from(lose).unwrap_or(u32::MAX));
    let mut notes = Vec::new();
    let (mut to_place, mut left, mut hard, mut guessed) = (0usize, 0usize, 0usize, 0usize);
    let (mut on_rail, mut on_plate, mut plates, mut ducts) = (0usize, 0usize, 0usize, 0usize);
    for s in after.structures().filter(|s| s.enclosure) {
        let Some(layout) = novo_layout::model::load(after, s.id) else {
            to_place += novo_layout::model::belonging(after, s.id).len();
            left += novo_layout::model::belonging(after, s.id).len();
            continue;
        };
        plates += 1;
        let n = novo_layout::model::belonging(after, s.id);
        to_place += n.len();
        left += n
            .iter()
            .filter(|d| !layout.placements.iter().any(|p| p.id == d.id.raw()))
            .count();
        let r = layout.report();
        hard += r.collisions.len()
            + r.outside.len()
            + r.too_close.len()
            + r.rail_overflows.len()
            + r.duct_overlaps.len();
        guessed += r.guessed.len();
        on_plate += layout.placements.len();
        on_rail += layout
            .placements
            .iter()
            .filter(|p| p.rail.is_some())
            .count();
        ducts += layout.ducts.len();
    }
    let routed = novo_routing::model::route_project(after);
    let free_air: usize = routed
        .plans
        .iter()
        .flat_map(|(_, p)| p.problems.iter())
        .filter(|p| {
            matches!(
                p,
                novo_routing::Problem::FreeAir { .. }
                    | novo_routing::Problem::StubThroughDevice { .. }
            )
        })
        .count();
    let unrouted = super::cabinet_build::split_unrouted(after, &routed.unrouted).1;
    let connected = cut(30, left * 6 + unrouted * 3 + free_air * 2);
    if left > 0 {
        notes.push(format!("{left} of {to_place} devices not on a plate"));
    }
    if unrouted + free_air > 0 {
        notes.push(format!(
            "{unrouted} wires unrouted, {free_air} in free air or through a device"
        ));
    }
    let geometry = cut(30, hard * 6 + guessed);
    if hard + guessed > 0 {
        notes.push(format!(
            "{hard} layout problems, {guessed} devices with a guessed size"
        ));
    }
    let structure = if plates == 0 { 0 } else { 5 }
        + (10 * on_rail).checked_div(on_plate).unwrap_or(0) as u32
        + if ducts > 0 || routed.routes.is_empty() {
            5
        } else {
            0
        };
    if structure < 20 {
        notes.push("not every device is on a rail, or the wires have no duct".into());
    }
    let found = new_lines(
        &verify::problems_with_layout(before),
        &verify::problems_with_layout(after),
    );
    let errors = found.iter().filter(|l| l.severity == "error").count();
    let other = found
        .iter()
        .filter(|l| l.severity == "warning" && l.kind != "Layout")
        .count();
    Some(Score {
        connected,
        geometry,
        structure,
        checks: cut(10, errors * 5 + other),
        honesty: if overclaims == 0 { 10 } else { 0 },
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use serde_json::json;

    fn run(positioned: bool) -> Score {
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        for (i, s) in [
            "iec/protection/fuse",
            "iec/coils/relay",
            "iec/signalling/lamp",
        ]
        .iter()
        .enumerate()
        {
            let mut a = json!({"symbol": s, "page": "1"});
            if positioned {
                a["x"] = json!(0);
                a["y"] = json!(i);
            }
            h.apply("place_symbol", &a).unwrap();
        }
        score(&Project::new("T"), h.draft(), 0).unwrap()
    }

    #[test]
    fn the_heap_scores_low_on_geometry_and_the_framed_page_does_not() {
        let heap = run(true);
        let framed = run(false);
        assert!(heap.geometry < framed.geometry, "{heap:?} {framed:?}");
        assert_eq!(framed.geometry, 30, "{framed:?}");
        assert!(heap.total() < framed.total());
    }

    #[test]
    fn nothing_drawn_has_no_score() {
        let p = Project::new("T");
        assert!(score(&p, &p, 0).is_none());
    }
}
