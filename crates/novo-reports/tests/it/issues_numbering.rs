//! Wire-number conflicts in the Issues list: a net carrying two numbers or a
//! half-numbered net is listed, but numbers that change across a terminal
//! (cable cores against the wires above a strip) are not a problem.

use novo_checks::ProblemKind;
use novo_reports::issues;

fn fixture(name: &str) -> novo_core::Project {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures")
        .join(name);
    let copy = tempfile::tempdir().unwrap();
    let to = copy.path().join(name);
    std::fs::copy(&path, &to).unwrap();
    novo_storage::ProjectFile::open(&to)
        .unwrap()
        .load()
        .unwrap()
}

fn number_rows(project: &novo_core::Project) -> Vec<String> {
    issues::all(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::WireNumber)
        .map(|p| p.message)
        .collect()
}

#[test]
fn a_net_that_changes_number_across_a_terminal_is_not_listed() {
    // Wires 4 and 14 meet at terminal X1 on the motor-starter lesson drawing.
    let rows = number_rows(&fixture("cabinet-crossing-ducts.novo"));
    // Page 1: cable cores 14..17 against wires 4, 8, 12 at terminal X1.
    assert!(
        !rows.iter().any(|m| m.contains("14") || m.contains("15")),
        "no split row across a terminal: {rows:?}"
    );
    // Page 2: branches numbered segment by segment are a note, not an error.
    let errors = issues::all(&fixture("cabinet-crossing-ducts.novo"))
        .into_iter()
        .filter(|p| p.kind == ProblemKind::WireNumber)
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .count();
    assert_eq!(errors, 0);
}

#[test]
fn a_run_with_two_numbers_and_a_half_numbered_run_are_listed() {
    let rows = number_rows(&fixture("chk-wire-number-conflicts.kopercad"));
    assert!(
        rows.iter()
            .any(|m| m.contains("carries 101 and 102") || m.contains("101 and 102")),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|m| m.contains("without the number")),
        "{rows:?}"
    );
}
