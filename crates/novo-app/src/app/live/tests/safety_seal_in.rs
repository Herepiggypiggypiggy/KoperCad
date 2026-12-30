//! A contactor behind a safety relay holds itself in when its start button is let go: the
//! relay's outputs stay in force while the circuit is solved after a button action.

use std::collections::BTreeSet;

use novo_core::SymbolId;

use crate::app::gate1_tests::Drive;

/// The symbol of the device whose tag ends in `-name` and whose library key contains `key`.
fn symbol(d: &Drive, name: &str, key: &str) -> SymbolId {
    let project = d.app.backend.document().unwrap().project();
    let end = format!("-{name}");
    project
        .symbols()
        .find(|s| {
            s.symbol.0.contains(key)
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string().ends_with(&end))
        })
        .unwrap_or_else(|| panic!("no {key} of {name}"))
        .id
}

/// The coils that are on after a few scans of the device models.
fn settle(d: &mut Drive) -> BTreeSet<SymbolId> {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    for _ in 0..30 {
        app.wb.live.solved(project, 0.05);
    }
    app.wb.live.solved(project, 0.05).settled.energized.clone()
}

/// Holds the button down, lets the circuit follow, lets it go.
fn push(d: &mut Drive, name: &str) -> (BTreeSet<SymbolId>, BTreeSet<SymbolId>) {
    let button = symbol(d, name, "pushbutton_no");
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    app.wb.live.press(project, button, 0);
    let held = settle(d);
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    app.wb.live.release(project);
    (held, settle(d))
}

#[test]
fn a_seal_in_behind_a_safety_relay_survives_letting_go_of_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_process_site_example();
    d.frame();
    d.app.toggle_live();
    d.frame();
    d.app.wb.live.cogs.allow_pending_for_test();
    let safety = symbol(&d, "K91", "/coils/");
    let feeder = symbol(&d, "K11", "/coils/");
    let other = symbol(&d, "K12", "/coils/");
    settle(&mut d);

    let (_, after) = push(&mut d, "S51");
    assert!(after.contains(&safety), "the safety relay is reset");

    let (held, after) = push(&mut d, "S112");
    assert!(held.contains(&feeder), "start pulls the feeder in");
    assert!(after.contains(&safety), "the safety contactor stays in");
    assert!(after.contains(&feeder), "the feeder holds itself in");

    // Another button's action leaves it running.
    let (_, after) = push(&mut d, "S122");
    assert!(
        after.contains(&feeder) && after.contains(&other),
        "both run"
    );
}
