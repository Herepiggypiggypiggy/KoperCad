//! The edit prompts of the benchmark: every starting page builds, and the
//! edit score tells a careful edit from a careless one (reference solutions,
//! no model needed).

use novo_ai::consent::DataScope;
use novo_ai::engineer::score::{edit_score, score};
use novo_ai::engineer::snapshot::snapshot_of;
use novo_ai::engineer::{EngineerHost, Resources};
use novo_ai::eval;
use serde_json::json;

fn host_for(id: &str) -> EngineerHost {
    let s = eval::bench()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("{id} is not in the benchmark"));
    let doc = eval::base_document(&s.setup, &Resources::new(Vec::new())).unwrap();
    EngineerHost::new(
        doc.project().clone(),
        Vec::new(),
        DataScope::Project,
        Resources::new(Vec::new()),
        Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
    )
}

#[test]
fn every_edit_prompt_starts_from_a_drawn_page() {
    let edits: Vec<_> = eval::bench()
        .into_iter()
        .filter(|s| s.category == "bench-edit")
        .collect();
    assert!(edits.len() >= 7, "{}", edits.len());
    for s in edits {
        let doc = eval::base_document(&s.setup, &Resources::new(Vec::new())).unwrap();
        assert!(
            s.id == "bench-tidy-the-heap" || doc.project().wires().count() > 0,
            "{} starts empty",
            s.id
        );
    }
}

#[test]
fn a_careful_insert_beats_a_careless_one() {
    // careful: open a gap beside the page's last column, place the new part in it
    let mut good = host_for("bench-edit-leave-layout-alone");
    let before = good.draft().clone();
    good.apply(
        "place_symbol",
        &json!({"symbol": "iec/signalling/lamp", "page": "1"}),
    )
    .unwrap();
    let careful = edit_score(
        &before,
        good.draft(),
        score(&before, good.draft(), 0).as_ref(),
    );

    // careless: delete a device to "make room" and shove one part aside
    let mut bad = host_for("bench-edit-leave-layout-alone");
    bad.apply("remove_device", &json!({"device": "-S2"}))
        .unwrap();
    bad.apply("move_device", &json!({"device": "-K1", "dx": 17, "dy": 3}))
        .unwrap();
    bad.apply("move_device", &json!({"device": "-F3", "dx": -9, "dy": 0}))
        .unwrap();
    bad.apply(
        "place_symbol",
        &json!({"symbol": "iec/signalling/lamp", "page": "1"}),
    )
    .unwrap();
    let careless = edit_score(
        &before,
        bad.draft(),
        score(&before, bad.draft(), 0).as_ref(),
    );

    assert_eq!(careful.intact, 40, "{careful:?}");
    assert_eq!(careful.calm, 20, "{careful:?}");
    assert!(
        careful.total() > careless.total() + 15,
        "{} vs {}",
        careful.text(),
        careless.text()
    );
}
