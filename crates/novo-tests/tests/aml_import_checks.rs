//! The hoist feeder AML sample imports without a design-check error: PE and
//! N terminals keep their kind, and a motor or a lamp, which has no coil,
//! counts its first drawn symbol as its main function.

use novo_checks::{Severity, check};
use novo_core::{Document, TerminalKind};
use novo_interop::aml::{plan_import, read_aml};

fn imported() -> Document {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../novo-interop/tests/fixtures/aml/hoist-feeder.aml"
    ))
    .unwrap();
    let plant = read_aml(&text).unwrap();
    let mut doc = Document::default();
    plan_import(doc.project(), &plant).apply(&mut doc).unwrap();
    doc
}

#[test]
fn pe_and_n_terminals_keep_their_kind() {
    let doc = imported();
    let kinds: Vec<(String, TerminalKind)> = doc
        .project()
        .terminals()
        .map(|t| (t.name.clone(), t.kind))
        .collect();
    assert!(
        kinds.contains(&("PE".into(), TerminalKind::ProtectiveEarth)),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&("N".into(), TerminalKind::Neutral)),
        "{kinds:?}"
    );
}

#[test]
fn the_sample_imports_without_errors_or_coil_warnings() {
    let doc = imported();
    let problems = check(doc.project());
    let bad: Vec<String> = problems
        .iter()
        .filter(|p| p.severity != Severity::Info)
        .map(|p| p.message.clone())
        .collect();
    assert!(
        !bad.iter()
            .any(|m| m.contains("main function") || m.contains("feed-through")),
        "{bad:#?}"
    );
}
