//! No text of a shipped example over another text, a wire, a symbol or the frame, and no supply
//! arrow on the frame line (drawing audit of 2026-12-24, H1 to H4 and M1).
//!
//! `OPEN` lists what is still there; the counts may only go down. See the findings with
//! `cargo run -p novo-tests --example example_texts -- -v ID`.

use novo_core::Document;

/// Findings still open per example; every other example has none. On both the cable's tag touches
/// the terminal name L1 beside it, without covering it.
const OPEN: &[(&str, usize)] = &[("emc", 1), ("motor-starter", 1)];

fn check(ids: &[&str]) {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let all = novo_examples::registry::all_examples(&repo);
    let mut wrong = Vec::new();
    for id in ids {
        let spec = all.iter().find(|s| s.id == *id).expect("a shipped example");
        let mut doc = Document::default();
        (spec.build)(&mut doc).expect("builds");
        let found = novo_tests::example_texts::check(&doc);
        let open = OPEN.iter().find(|(o, _)| o == id).map_or(0, |(_, n)| *n);
        if found.lines.len() != open {
            wrong.push(format!(
                "{id}: {} findings, {open} listed as open (lower the list when it shrinks):\n  {}",
                found.lines.len(),
                found.lines.join("\n  ")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn starters_boards_and_templates() {
    check(&[
        "motor-starter",
        "motor-starter-live",
        "estop-machine",
        "roller-door",
        "hoist-basic",
        "apartment-board",
        "house-board-ev",
        "template-motor-control-centre",
        "template-pump-station",
    ]);
}

// The larger examples take a minute or more to plan their cabinets; the program above covers them.
#[test]
fn a_machine_line() {
    check(&["conveyor-line"]);
}

#[test]
fn cabinets_with_a_supply_page() {
    check(&["emc", "plc-cabinet"]);
}
