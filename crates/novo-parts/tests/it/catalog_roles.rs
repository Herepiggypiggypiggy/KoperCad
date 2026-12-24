//! Every built-in part says what it is: without a recognised kind a part is
//! only ever "Unsure" or "Likely" and is never taken on its own.

use novo_parts::{Catalog, part_role};

/// Parts that have no kind of their own on purpose: terminal blocks are a
/// strip's style, cables are drawn as cables, and a fuse link could belong
/// to a holder or stand for the fuse symbol (an open question, see
/// handoff/parts-data).
fn left_without_a_kind(function: &str, description: &str) -> bool {
    let d = description.to_lowercase();
    d.contains("terminal block")
        || d.contains("cable")
        || function == "fuse"
        || function.is_empty() && d.contains("fuse")
}

#[test]
fn every_starter_part_has_a_kind_unless_listed() {
    let catalog = Catalog::starter();
    let mut none = Vec::new();
    for part in catalog.parts() {
        if part_role(part).is_none() && !left_without_a_kind(&part.function, &part.description) {
            none.push(format!("{} ({})", part.order_number, part.description));
        }
    }
    assert!(none.is_empty(), "parts with no kind: {none:?}");
}
