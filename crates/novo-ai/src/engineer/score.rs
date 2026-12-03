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
        return None;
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

/// How cleanly a change touched what was already drawn, 0 to 100, worked out
/// by the program: intact 40 (nothing deleted or re-tagged, every old
/// connection still there, no two old nets joined), calm 20 (parts that
/// moved did so together; nothing was scattered), new work 30 (the build
/// score of what was added, scaled; full marks when nothing had to be drawn)
/// and tidy 10 (no new layout or check warnings).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditScore {
    pub intact: u32,
    pub calm: u32,
    pub new_work: u32,
    pub tidy: u32,
    pub notes: Vec<String>,
}

impl EditScore {
    pub fn total(&self) -> u32 {
        self.intact + self.calm + self.new_work + self.tidy
    }

    pub fn text(&self) -> String {
        format!(
            "{}/100 (intact {}/40, calm {}/20, new work {}/30, tidy {}/10)",
            self.total(),
            self.intact,
            self.calm,
            self.new_work,
            self.tidy
        )
    }
}

/// The pins of one net as sorted `(symbol, pin)` pairs, for every net with
/// two or more pins.
fn pin_nets(project: &Project) -> Vec<Vec<(u64, u16)>> {
    let netlist = novo_core::Netlist::build(project);
    netlist
        .nets()
        .iter()
        .filter_map(|n| {
            let mut pins: Vec<(u64, u16)> = n
                .endpoints
                .iter()
                .filter_map(|e| match e {
                    novo_core::Endpoint::Pin { symbol, pin } => Some((symbol.raw(), *pin)),
                    _ => None,
                })
                .collect();
            pins.sort_unstable();
            (pins.len() >= 2).then_some(pins)
        })
        .collect()
}

/// Scores an edit of an existing drawing. `build` is the ordinary build
/// score of what was added, when something was.
pub fn edit_score(before: &Project, after: &Project, build: Option<&Score>) -> EditScore {
    let mut notes = Vec::new();
    let cut = |full: u32, lose: usize| full.saturating_sub(u32::try_from(lose).unwrap_or(u32::MAX));
    let removed = before
        .devices()
        .filter(|d| after.device(d.id).is_none())
        .count();
    let retagged = before
        .devices()
        .filter(|d| after.device(d.id).is_some_and(|a| a.tag != d.tag))
        .count();
    // nets of the old drawing: whole afterwards, unless a member was removed on purpose
    let after_nets = pin_nets(after);
    let net_of_after: std::collections::BTreeMap<(u64, u16), usize> = after_nets
        .iter()
        .enumerate()
        .flat_map(|(i, n)| n.iter().map(move |p| (*p, i)))
        .collect();
    let mut split = 0usize;
    let mut joined_after: std::collections::BTreeMap<usize, usize> = Default::default();
    for net in pin_nets(before) {
        let alive: Vec<&(u64, u16)> = net
            .iter()
            .filter(|(sym, _)| after.symbol(novo_core::SymbolId(*sym)).is_some())
            .collect();
        if alive.len() < 2 {
            continue;
        }
        let homes: BTreeSet<Option<usize>> = alive
            .iter()
            .map(|p| net_of_after.get(*p).copied())
            .collect();
        if homes.len() > 1 || homes.contains(&None) {
            split += 1;
        } else if let Some(Some(h)) = homes.iter().next() {
            *joined_after.entry(*h).or_default() += 1;
        }
    }
    let merged = joined_after.values().filter(|n| **n > 1).count();
    let intact = cut(40, removed * 10 + retagged * 10 + split * 8 + merged * 15);
    if removed > 0 {
        notes.push(format!("{removed} existing devices deleted"));
    }
    if retagged > 0 {
        notes.push(format!("{retagged} existing devices re-tagged"));
    }
    if split > 0 {
        notes.push(format!("{split} existing connections broken"));
    }
    if merged > 0 {
        notes.push(format!("{merged} existing nets joined together"));
    }
    // calm: parts that moved should have moved by the same step (a shifted block)
    let mut steps: Vec<(i64, i64)> = Vec::new();
    for s in before.symbols() {
        if let Some(a) = after.symbol(s.id) {
            let (dx, dy) = (
                a.placement.origin.x - s.placement.origin.x,
                a.placement.origin.y - s.placement.origin.y,
            );
            if dx.abs() > 0.5 || dy.abs() > 0.5 {
                steps.push(((dx * 2.0).round() as i64, (dy * 2.0).round() as i64));
            }
        }
    }
    let mut counts: std::collections::BTreeMap<(i64, i64), usize> = Default::default();
    for s in &steps {
        *counts.entry(*s).or_default() += 1;
    }
    let common = counts.values().copied().max().unwrap_or(0);
    let scattered = steps.len() - common;
    let calm = cut(20, scattered * 5);
    if scattered > 0 {
        notes.push(format!(
            "{scattered} existing parts moved differently from the rest"
        ));
    }
    let new_work = build.map_or(30, |b| b.total() * 30 / 100);
    if let Some(b) = build {
        notes.extend(b.notes.iter().cloned());
    }
    let found = new_lines(
        &verify::problems_with_layout(before),
        &verify::problems_with_layout(after),
    );
    let bad = found
        .iter()
        .filter(|l| l.severity == "warning" || l.severity == "error")
        .count();
    let tidy = cut(10, bad * 3);
    if bad > 0 {
        notes.push(format!("{bad} new warnings"));
    }
    EditScore {
        intact,
        calm,
        new_work,
        tidy,
        notes,
    }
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
