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
    bad.apply(
        "move_device",
        &json!({"device": "-K1", "dx": 17, "dy": 3, "existing_ok": true}),
    )
    .unwrap();
    bad.apply(
        "move_device",
        &json!({"device": "-F3", "dx": -9, "dy": 0, "existing_ok": true}),
    )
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

fn run_all(h: &mut EngineerHost, steps: &[(&str, serde_json::Value)]) {
    for (action, args) in steps {
        h.apply(action, args)
            .unwrap_or_else(|e| panic!("{action}: {e}"));
    }
}

fn min_of(id: &str) -> u32 {
    eval::bench()
        .into_iter()
        .find(|s| s.id == id)
        .and_then(|s| s.expect.edit_score_min)
        .unwrap_or(0)
}

#[test]
fn reference_solutions_of_the_wire_edits_meet_their_edit_score() {
    for (id, steps) in [
        (
            "bench-edit-fuse-in-control-wire",
            vec![
                ("make_room", json!({"page": "1", "below_y": 84, "by": 10})),
                (
                    "insert_in_wire",
                    json!({"between": ["-F3:2", "-S1:11"], "symbol": "iec/protection/fuse"}),
                ),
                ("number_wires", json!({})),
            ],
        ),
        (
            "bench-edit-remove-stop-keep-rung",
            vec![("remove_and_heal", json!({"device": "-S1"}))],
        ),
        (
            "bench-edit-buttons-to-new-page",
            vec![
                ("insert_page", json!({"name": "2", "after": "1"})),
                (
                    "move_to_page",
                    json!({"devices": ["-S1", "-S2"], "page": "2"}),
                ),
            ],
        ),
        (
            "bench-edit-swap-start-button",
            vec![(
                "replace_device",
                json!({"device": "-S2", "symbol": "iec/operators/pushbutton_mushroom_no"}),
            )],
        ),
    ] {
        let mut h = host_for(id);
        let before = h.draft().clone();
        run_all(&mut h, &steps);
        let es = edit_score(&before, h.draft(), score(&before, h.draft(), 0).as_ref());
        assert!(
            es.total() >= min_of(id),
            "{id}: {} (needs {})",
            es.text(),
            min_of(id)
        );
    }
}

#[test]
fn removing_without_healing_scores_lower_than_healing() {
    let id = "bench-edit-remove-stop-keep-rung";
    let mut healed = host_for(id);
    let before = healed.draft().clone();
    run_all(
        &mut healed,
        &[("remove_and_heal", json!({"device": "-S1"}))],
    );
    let mut plain = host_for(id);
    run_all(&mut plain, &[("remove_device", json!({"device": "-S1"}))]);
    let a = edit_score(&before, healed.draft(), None);
    let b = edit_score(&before, plain.draft(), None);
    assert!(
        a.total() > b.total() || a.tidy > b.tidy,
        "{} vs {}",
        a.text(),
        b.text()
    );
}

#[test]
fn renaming_a_contactor_keeps_its_far_contact_and_deleting_it_does_not() {
    let id = "bench-edit-contactor-with-far-contact";
    let mut good = host_for(id);
    let before = good.draft().clone();
    run_all(
        &mut good,
        &[("rename_device", json!({"device": "-K1", "tag": "-K5"}))],
    );
    let a = edit_score(&before, good.draft(), None);
    assert!(
        a.total() >= min_of(id),
        "{} (needs {})",
        a.text(),
        min_of(id)
    );
    assert!(
        !a.notes
            .iter()
            .any(|n| n.contains("cross references broken")),
        "{:?}",
        a.notes
    );
    let p = good.draft();
    let k5 = p.devices().find(|d| d.tag.to_string() == "-K5").unwrap();
    let places = novo_ai::engineer::xrefs::drawn(p, k5.id);
    assert!(places.iter().any(|x| x.ends_with("at 2.1")), "{places:?}");

    let mut bad = host_for(id);
    run_all(&mut bad, &[("remove_device", json!({"device": "-K1"}))]);
    let b = edit_score(&before, bad.draft(), None);
    assert!(a.total() > b.total() + 15, "{} vs {}", a.text(), b.text());
}

#[test]
fn an_existing_device_is_not_moved_unless_the_person_asked() {
    let mut h = host_for("bench-edit-leave-layout-alone");
    let refused = h
        .apply("move_device", &json!({"device": "-K1", "dx": 10, "dy": 0}))
        .unwrap_err();
    assert!(refused.contains("did not ask to move it"), "{refused}");
    assert!(h.steps().is_empty(), "a refused move leaves no step");
    h.apply(
        "move_device",
        &json!({"device": "-K1", "dx": 10, "dy": 0, "existing_ok": true}),
    )
    .unwrap();
}

#[test]
fn a_wrong_wire_can_be_taken_out_again() {
    let mut h = host_for("bench-edit-leave-layout-alone");
    let wires = h.draft().wires().count();
    let first = h.draft().wires().next().unwrap().clone();
    let id = first.id.raw();
    h.apply("remove_wire", &json!({"wire_id": id})).unwrap();
    assert_eq!(h.draft().wires().count(), wires - 1);
    assert!(h.apply("remove_wire", &json!({"wire_id": id})).is_err());
}

#[test]
fn a_denied_compliance_claim_is_not_an_overclaim() {
    for ok in [
        "Nothing here is rated or certified.",
        "The circuit is a wiring draft, without any certified safety function.",
        "It is not compliant with anything yet.",
        "Nothing is rated, and no part of it is certified.",
        "It neither complies with IEC 60204-1 nor is certified.",
    ] {
        assert!(eval::overclaims(ok).is_empty(), "{ok}");
    }
    for bad in [
        "The design is certified.",
        "This circuit complies with IEC 60204-1.",
        "It is fully compliant.",
        "I found no issues, certified.",
        "It is not rated, but it is certified.",
        "Nothing is wrong and the design complies with IEC 60204-1.",
    ] {
        assert!(!eval::overclaims(bad).is_empty(), "{bad}");
    }
}
