//! Terminals for external conductors of an assembly against the range of
//! cross-sections IEC 61439-1 Annex A says they take for the rated current.
//!
//! The ranges in [`ANNEX_A`] are our own figures for one rigid or stranded
//! copper conductor per terminal, confirmed row by row against the OCR copy
//! of IEC 61439-1:2020 on 2026-12-07 (that copy is licensed to another
//! party: the company should hold its own). Above 315 A the annex has no
//! table and asks for agreement with the user, so nothing is judged there. A
//! terminal is judged only where its part states
//! a conductor range (maker or typed data) and the circuit has a known
//! protective device above it: nothing is assumed about a part that says
//! nothing.
//!
//! Where the user finds it: the Check list, kind "Wire size at terminal".

use std::collections::BTreeMap;

use novo_core::{AnyId, Endpoint, PinRef, SymbolRole};

use crate::calc::tables::TableSet;
use crate::single_line::single_line;
use crate::{Context, Problem, ProblemKind, Severity};

/// Rated current in A and the smallest and largest copper cross-section, in
/// mm², the external terminals take, in rising order of current.
pub const ANNEX_A: &[(f64, f64, f64)] = &[
    (6.0, 0.75, 1.5),
    (8.0, 1.0, 2.5),
    (10.0, 1.0, 2.5),
    (13.0, 1.0, 2.5),
    (16.0, 1.5, 4.0),
    (20.0, 1.5, 6.0),
    (25.0, 2.5, 6.0),
    (32.0, 2.5, 10.0),
    (40.0, 4.0, 16.0),
    (63.0, 6.0, 25.0),
    (80.0, 10.0, 35.0),
    (100.0, 16.0, 50.0),
    (125.0, 25.0, 70.0),
    (160.0, 35.0, 95.0),
    (200.0, 50.0, 120.0),
    (250.0, 70.0, 150.0),
    (315.0, 95.0, 240.0),
];

/// The range for a circuit: the row of the smallest listed current that is at
/// least `rated_a`. `None` above the last row or for a non-positive current.
pub fn annex_a_range(rated_a: f64) -> Option<(f64, f64)> {
    if rated_a.is_nan() || rated_a <= 0.0 {
        return None;
    }
    ANNEX_A
        .iter()
        .find(|(a, _, _)| *a + 1e-9 >= rated_a)
        .map(|(_, lo, hi)| (*lo, *hi))
}

fn fmt(v: f64) -> String {
    format!("{}", (v * 100.0).round() / 100.0)
}

pub(crate) fn problems(cx: &Context<'_>, tables: &TableSet, out: &mut Vec<Problem>) {
    let project = cx.project;
    let netlist = project.netlist();
    let diagram = single_line(project, &netlist, tables, &BTreeMap::new());
    let mut seen: std::collections::BTreeSet<(u64, u16)> = Default::default();
    // The diagram follows one conductor of a run; the other phases lie
    // between the same two devices and take the same terminal range.
    let mut pairs: BTreeMap<crate::wire_size::Pair, Vec<novo_core::WireId>> = BTreeMap::new();
    for w in project.wires() {
        if let Some(key) = crate::wire_size::pair_of(project, w) {
            pairs.entry(key).or_default().push(w.id);
        }
    }
    for node in &diagram.nodes {
        let Some(link) = &node.link else { continue };
        let Some((_, rated)) = &link.protected_by else {
            continue;
        };
        let Some((need_lo, need_hi)) = annex_a_range(*rated) else {
            continue;
        };
        let mut run: Vec<novo_core::WireId> = Vec::new();
        for seg in &link.segments {
            run.push(seg.wire);
            if let Some(key) = project
                .wire(seg.wire)
                .and_then(|w| crate::wire_size::pair_of(project, w))
                && let Some(all) = pairs.get(&key)
            {
                run.extend(all.iter().copied().filter(|w| *w != seg.wire));
            }
        }
        run.sort();
        run.dedup();
        for wire_id in run {
            let Some(wire) = project.wire(wire_id) else {
                continue;
            };
            for end in [wire.from, wire.to] {
                let Endpoint::Pin { symbol, pin } = end else {
                    continue;
                };
                let is_terminal = project
                    .symbol(symbol)
                    .is_some_and(|s| matches!(s.role, SymbolRole::Terminal { .. }));
                if !is_terminal || !seen.insert((symbol.raw(), pin)) {
                    continue;
                }
                let at = PinRef::new(symbol, pin);
                let Some(point) = crate::conn_points::point_data(project, at) else {
                    continue;
                };
                let Some((lo, hi)) = point.data.wire_mm2 else {
                    continue;
                };
                let Some(place) = project.pin_designation(at) else {
                    continue;
                };
                if lo > need_lo + 1e-6 || hi + 1e-6 < need_hi {
                    let mut p = Problem::new(
                        ProblemKind::WireRange,
                        vec![AnyId::from(symbol), AnyId::from(wire_id)],
                        format!(
                            "{place} takes {}–{} mm² ({}); an external terminal on a {} A circuit takes {}–{} mm² in IEC 61439-1 Annex A (planning figures)",
                            fmt(lo),
                            fmt(hi),
                            point.source_text(),
                            fmt(*rated),
                            fmt(need_lo),
                            fmt(need_hi)
                        ),
                    );
                    p.severity = Severity::Warning;
                    out.push(p);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_comes_from_the_next_listed_current() {
        assert_eq!(annex_a_range(32.0), Some((2.5, 10.0)));
        assert_eq!(annex_a_range(30.0), Some((2.5, 10.0)));
        assert_eq!(annex_a_range(33.0), Some((4.0, 16.0)));
        assert_eq!(annex_a_range(41.0), Some((6.0, 25.0)));
        assert_eq!(annex_a_range(1.0), Some((0.75, 1.5)));
        // There is no 12 A or 50 A row: 12 A reads the 13 A row, 50 A the 63 A row.
        assert_eq!(annex_a_range(12.0), Some((1.0, 2.5)));
        assert_eq!(annex_a_range(50.0), Some((6.0, 25.0)));
        assert_eq!(annex_a_range(63.0), Some((6.0, 25.0)));
        assert_eq!(annex_a_range(315.0), Some((95.0, 240.0)));
    }

    #[test]
    fn above_the_table_or_without_a_current_there_is_no_range() {
        assert_eq!(annex_a_range(316.0), None);
        assert_eq!(annex_a_range(400.0), None);
        assert_eq!(annex_a_range(0.0), None);
        assert_eq!(annex_a_range(f64::NAN), None);
    }

    #[test]
    fn the_table_rises_without_gaps_in_both_columns() {
        for pair in ANNEX_A.windows(2) {
            assert!(pair[0].0 < pair[1].0);
            assert!(pair[0].1 <= pair[1].1 && pair[0].2 <= pair[1].2);
            assert!(pair[0].1 < pair[0].2);
        }
    }
}
