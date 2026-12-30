//! A wire on a generated crane page reaches a strip terminal from the side its partner stands
//! on. It does not run past the terminal and come back underneath to the other pin. And the tag a
//! strip prints before a terminal has room: it does not print over the terminal to the left.

use novo_core::{Endpoint, Project, SymbolRole};

#[path = "support/crane_kit.rs"]
mod crane_kit;

/// The wires that come into a terminal from the far side, as `page: terminal pin at (x, y)`.
fn looped(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    for wire in project.wires() {
        for (end, other) in [(wire.from, wire.to), (wire.to, wire.from)] {
            let Endpoint::Pin { symbol, pin } = end else {
                continue;
            };
            let Some(terminal) = project.symbol(symbol) else {
                continue;
            };
            if !matches!(terminal.role, SymbolRole::Terminal { .. }) || terminal.pins.len() != 2 {
                continue;
            }
            let (Some(here), Some(across), Some(there)) = (
                terminal.pin_position(pin),
                terminal.pin_position(1 - pin),
                project.endpoint_position(other),
            ) else {
                continue;
            };
            let far_side = if here.y > across.y {
                there.y < across.y
            } else {
                there.y > across.y
            };
            if far_side {
                out.push(format!(
                    "{:?}: pin {pin} at ({}, {}) wired to ({}, {})",
                    wire.page, here.x, here.y, there.x, there.y
                ));
            }
        }
    }
    out
}

#[test]
fn no_wire_of_the_default_crane_loops_under_a_strip_terminal() {
    let project = crane_kit::default_crane_project();
    let found = looped(&project);
    assert!(
        found.is_empty(),
        "{} looped:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A strip names itself before a terminal further than 20 mm from the one before it, and the tag
/// (`=CRN+A1P1-T3`) is about 24 mm wide.
#[test]
fn no_strip_tag_of_the_default_crane_prints_over_a_terminal() {
    let project = crane_kit::default_crane_project();
    let terminals: Vec<_> = project
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::Terminal { .. }))
        .filter_map(|s| Some((s.page, s.pin_position(0)?, s.pin_position(1)?)))
        .map(|(page, a, b)| (page, a.x, a.y.min(b.y)))
        .collect();
    let mut found = Vec::new();
    for &(page, x, y) in &terminals {
        if x < 24.0 {
            found.push(format!(
                "{page:?}: ({x}, {y}) has no room for its tag in the frame"
            ));
        }
        let before = terminals
            .iter()
            .filter(|t| t.0 == page && (t.2 - y).abs() < 1.0 && t.1 < x)
            .map(|t| x - t.1)
            .fold(f64::MAX, f64::min);
        if before > 20.0 && before < 28.0 {
            found.push(format!(
                "{page:?}: ({x}, {y}) stands {before} mm after its neighbour"
            ));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A link between two devices that both also hang on a strip terminal is a jumper at the field
/// end, not a core of the cable: the wire list names the cable only on the row to the strip.
#[test]
fn the_wire_list_of_the_default_crane_lists_no_link_as_a_cable_core() {
    use novo_reports::{Report, WireList};
    let project = crane_kit::default_crane_project();
    let list = WireList.generate(&project);
    let rows: Vec<Vec<String>> = list.sections[0]
        .rows
        .iter()
        .map(|r| r.cells.iter().map(ToString::to_string).collect())
        .collect();
    let strip = |row: &[String]| row[1].contains("P1-T") || row[2].contains("P1-T");
    let landed: Vec<&String> = rows.iter().filter(|r| strip(r)).map(|r| &r[0]).collect();
    let found: Vec<String> = rows
        .iter()
        .filter(|r| !r[6].is_empty() && !strip(r) && landed.contains(&&r[0]))
        .map(|r| format!("wire {}: {} to {} as {}", r[0], r[1], r[2], r[6]))
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
