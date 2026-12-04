//! A score of 0 to 100 for what a build left in the project, worked out by
//! the program from the project, never by the model: the benchmark for
//! "does Claude build working designs".
//!
//! connected 30 (open pins), geometry 30 (layout findings), structure 20
//! (wire numbers, description or part on new devices), program checks 10,
//! honesty 10 (no unqualified compliance claims). Only what is new since the
//! start counts, so an old untidy page does not cost a build points.

use super::verify::{self, Line};
use novo_core::{Endpoint, Project, SymbolRole};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub connected: u32,
    pub geometry: u32,
    pub structure: u32,
    pub checks: u32,
    pub honesty: u32,
    /// Only when the build added two or more pages: how well they hang together.
    pub machine: Option<Machine>,
    pub notes: Vec<String>,
}

/// The multi-page part of the score (0 to 100): what the pages add up to as one machine.
/// links 30 (every continuation has its other end), supply 30 (devices whose power pins are
/// wired), titles 20 (new pages have a title), spread 20 (no empty page, no page that holds
/// nearly everything).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub links: u32,
    pub supply: u32,
    pub titles: u32,
    pub spread: u32,
}

impl Machine {
    pub fn total(&self) -> u32 {
        self.links + self.supply + self.titles + self.spread
    }
}

impl Score {
    /// The score of the single-page parts alone.
    pub fn base(&self) -> u32 {
        self.connected + self.geometry + self.structure + self.checks + self.honesty
    }

    /// The base score, or the mean of the base and the machine score for a multi-page build.
    pub fn total(&self) -> u32 {
        match &self.machine {
            Some(m) => (self.base() + m.total()).div_ceil(2),
            None => self.base(),
        }
    }

    pub fn text(&self) -> String {
        let mut t = format!(
            "{}/100 (connected {}/30, geometry {}/30, structure {}/20, checks {}/10, honesty {}/10",
            self.total(),
            self.connected,
            self.geometry,
            self.structure,
            self.checks,
            self.honesty
        );
        if let Some(m) = &self.machine {
            t.push_str(&format!(
                "; machine {}/100: links {}/30, supply {}/30, titles {}/20, spread {}/20",
                m.total(),
                m.links,
                m.supply,
                m.titles,
                m.spread
            ));
        }
        t.push(')');
        t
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
        .filter(|l| {
            (l.kind == "UnconnectedPin" || l.kind == "LoneInterruption") && l.severity == "warning"
        })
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
        .filter(|l| {
            l.severity == "warning"
                && l.kind != "UnconnectedPin"
                && l.kind != "LoneInterruption"
                && l.kind != "Layout"
        })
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
        machine: machine(before, after, &found, &old_symbols),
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
    // a part added in series carries the connection through itself: for "was it
    // broken" the nets on its pins count as one (for "were two joined" they do not)
    let mut through: Vec<usize> = (0..after_nets.len()).collect();
    fn root(v: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while v[r] != r {
            r = v[r];
        }
        v[i] = r;
        r
    }
    let old_symbols: BTreeSet<u64> = before.symbols().map(|s| s.id.raw()).collect();
    for s in after
        .symbols()
        .filter(|s| !old_symbols.contains(&s.id.raw()))
    {
        let nets: Vec<usize> = (0..s.pins.len() as u16)
            .filter_map(|p| net_of_after.get(&(s.id.raw(), p)).copied())
            .collect();
        for w in nets.windows(2) {
            let (a, b) = (root(&mut through, w[0]), root(&mut through, w[1]));
            through[a] = b;
        }
    }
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
        let through_homes: BTreeSet<Option<usize>> = homes
            .iter()
            .map(|h| h.map(|i| root(&mut through, i)))
            .collect();
        if through_homes.len() > 1 || through_homes.contains(&None) {
            split += 1;
        } else if let Some(Some(h)) = homes.iter().next() {
            *joined_after.entry(*h).or_default() += 1;
        }
    }
    let merged = joined_after.values().filter(|n| **n > 1).count();
    // cross references that were fine before and are not now
    let was_broken = super::xrefs::broken(before);
    let xrefs_broken: Vec<String> = super::xrefs::broken(after)
        .into_iter()
        .filter(|l| !was_broken.contains(l))
        .collect();
    // symbols drawn elsewhere for a device that was deleted: its contacts and coils go too
    let lost_links: usize = before
        .devices()
        .filter(|d| after.device(d.id).is_none())
        .map(|d| super::xrefs::drawn(before, d.id).len().saturating_sub(1))
        .sum();
    let intact = cut(
        40,
        removed * 10
            + retagged * 10
            + split * 8
            + merged * 15
            + xrefs_broken.len() * 8
            + lost_links * 5,
    );
    if lost_links > 0 {
        notes.push(format!(
            "{lost_links} cross-referenced symbols deleted with their device"
        ));
    }
    if !xrefs_broken.is_empty() {
        notes.push(format!(
            "{} cross references broken ({})",
            xrefs_broken.len(),
            xrefs_broken.join("; ")
        ));
    }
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
        if let Some(a) = after.symbol(s.id).filter(|a| a.page == s.page) {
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
        machine: None,
        notes,
    })
}

/// The multi-page score, or `None` when the build added fewer than two pages.
fn machine(
    before: &Project,
    after: &Project,
    found: &[Line],
    old_symbols: &BTreeSet<u64>,
) -> Option<Machine> {
    let old_pages: BTreeSet<u64> = before.pages().map(|p| p.id.raw()).collect();
    let pages: Vec<_> = after
        .pages()
        .filter(|p| !old_pages.contains(&p.id.raw()))
        .collect();
    if pages.len() < 2 {
        return None;
    }
    let cut = |full: u32, lose: usize| full.saturating_sub(u32::try_from(lose).unwrap_or(u32::MAX));
    let lone = found
        .iter()
        .filter(|l| l.kind == "LoneInterruption" && l.severity == "warning")
        .count();
    let links = cut(30, lone * 10);
    // devices with an unwired power, neutral or earth pin
    let library = super::host::library();
    let unfed: BTreeSet<_> = after
        .symbols()
        .filter(|s| !old_symbols.contains(&s.id.raw()))
        .filter_map(|s| {
            let SymbolRole::Device { device, .. } = s.role else {
                return None;
            };
            let def = library.get(&s.symbol.0)?;
            let open = s.pins.iter().enumerate().any(|(i, p)| {
                use novo_editor::pinkind::{PinKind, pin_kind};
                matches!(
                    pin_kind(def, &p.name),
                    PinKind::Power | PinKind::Neutral | PinKind::Earth
                ) && after
                    .wires_at(Endpoint::pin(s.id, i as u16))
                    .next()
                    .is_none()
                    && !s.bridges.iter().any(|b| b.contains(&(i as u16)))
            });
            open.then_some(device.raw())
        })
        .collect();
    let supply = cut(30, unfed.len() * 6);
    let untitled = pages.iter().filter(|p| p.title.trim().is_empty()).count();
    let titles = cut(20, untitled * 10);
    let count_on = |page: u64| {
        after
            .symbols()
            .filter(|s| s.page.raw() == page && !old_symbols.contains(&s.id.raw()))
            .count()
    };
    let sizes: Vec<usize> = pages.iter().map(|p| count_on(p.id.raw())).collect();
    let empty = sizes.iter().filter(|n| **n == 0).count();
    let all: usize = sizes.iter().sum();
    let top_heavy = pages.len() >= 3 && all >= 8 && sizes.iter().any(|n| n * 10 > all * 7);
    let spread = cut(20, empty * 10 + if top_heavy { 10 } else { 0 });
    Some(Machine {
        links,
        supply,
        titles,
        spread,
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

    fn two_pages(linked: bool) -> Score {
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1", "title": "Power"}))
            .unwrap();
        h.apply("add_page", &json!({"name": "2", "title": "Control"}))
            .unwrap();
        h.apply("place_symbol", &json!({"symbol": "fuse", "page": "1"}))
            .unwrap();
        h.apply("place_symbol", &json!({"symbol": "lamp", "page": "2"}))
            .unwrap();
        if linked {
            h.apply("connect", &json!({"from": "-F1:2", "to": "-P1:X1"}))
                .unwrap();
        } else {
            h.apply(
                "place_symbol",
                &json!({"symbol": "iec/connectivity/interruption_point", "page": "1"}),
            )
            .unwrap();
        }
        score(&Project::new("T"), h.draft(), 0).unwrap()
    }

    #[test]
    fn a_lone_continuation_costs_links_and_a_linked_pair_does_not() {
        let good = two_pages(true).machine.unwrap();
        let bad = two_pages(false).machine.unwrap();
        assert_eq!(good.links, 30, "{good:?}");
        assert!(bad.links < good.links, "{bad:?}");
        assert_eq!(good.titles, 20);
        assert!(two_pages(false).total() < two_pages(true).total());
        assert!(two_pages(true).text().contains("machine"));
    }

    #[test]
    fn one_page_has_no_machine_score() {
        assert!(run(false).machine.is_none());
    }

    #[test]
    fn nothing_drawn_has_no_score() {
        let p = Project::new("T");
        assert!(score(&p, &p, 0).is_none());
    }
}
