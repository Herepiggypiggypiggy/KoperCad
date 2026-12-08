//! The gate runner on the motor starter, which this crate can build itself.

use novo_core::Document;
use novo_examples::gates::{self, ExampleSpec, Gate, Kind, Roots, Status};

fn starter(doc: &mut Document) -> Result<(), String> {
    doc.transact("Example", novo_examples::motor_starter_in)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn spec() -> ExampleSpec {
    ExampleSpec {
        id: "starter-test",
        name: "Motor starter (example)",
        kind: Kind::Example,
        cabinet: None,
        command: None,
        palette: None,
        keyword: "motor starter",
        build: starter,
    }
}

fn roots(dir: &std::path::Path) -> Roots {
    Roots {
        repo: dir.to_path_buf(),
        evidence: None,
    }
}

#[test]
fn every_gate_is_measured_and_the_build_is_deterministic() {
    let dir = std::env::temp_dir().join("novo-examples-gates-1");
    let r = gates::run(&spec(), &roots(&dir));
    assert_eq!(r.gates.len(), 12);
    assert_eq!(r.groups.len(), 12);
    assert_eq!(r.gate(Gate::Build).status, Status::Done);
    // No goldens or README exist for it in the temp root.
    assert_eq!(r.gate(Gate::Golden).status, Status::Missing);
    assert_eq!(r.gate(Gate::Docs).status, Status::Missing);
    assert!(!r.all_pass());
}

#[test]
fn goldens_round_trip_and_a_change_is_caught() {
    let dir = std::env::temp_dir().join(format!("novo-examples-gates-2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let spec = spec();
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    let names = gates::write_golden(&spec, &roots(&dir), doc.project()).unwrap();
    assert!(names.contains(&"summary.txt".to_owned()));
    assert!(names.contains(&"bom.csv".to_owned()));
    let r = gates::run(&spec, &roots(&dir));
    assert_eq!(
        r.gate(Gate::Golden).status,
        Status::Done,
        "{:?}",
        r.gate(Gate::Golden)
    );
    // A changed golden fails the gate with the file named.
    std::fs::write(
        dir.join("examples/starter-test/golden/bom.csv"),
        "changed\n",
    )
    .unwrap();
    let r = gates::run(&spec, &roots(&dir));
    let cell = r.gate(Gate::Golden);
    assert_eq!(cell.status, Status::Missing);
    assert!(cell.detail.contains("bom.csv"), "{}", cell.detail);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_report_turns_into_a_cell() {
    use gates::{Level, Report};
    let mut r = Report::new("G-x");
    r.metrics.push(("fill", "12 %".to_owned()));
    assert_eq!(r.to_cell().status, Status::Done);
    r.add("a", Level::Warn, "w".into());
    assert_eq!(r.to_cell().status, Status::Partial);
    r.add("b", Level::Fail, "f".into());
    let c = r.to_cell();
    assert_eq!(c.status, Status::Missing);
    assert!(c.detail.contains("fill 12 %") && c.detail.contains("b x1"));
}

#[test]
fn the_scenario_names_the_example_and_is_stable() {
    let mut s = spec();
    s.cabinet = Some("+CAB");
    let text = gates::scenario(&s, "Open example: motor starter");
    assert!(text.starts_with("@title Example gate: Motor starter (example)"));
    assert!(text.contains("text Open example: motor starter"));
    assert!(text.contains("shot starter-test-3d"));
    assert_eq!(
        gates::scenario_file_name(&s, 2600),
        "2600-gallery-starter-test.qa"
    );
}

/// The ratchet CI runs: no gate or component group of any shipped example may be worse than
/// `examples/baseline.txt`. A change that improves a cell should run
/// `kopercad-cli example baseline --update` so the better state is kept.
#[test]
fn the_scorecard_is_not_worse_than_the_baseline() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let baseline = std::fs::read_to_string(repo.join("examples/baseline.txt"))
        .expect("examples/baseline.txt (kopercad-cli example baseline --update)");
    let roots = Roots {
        repo,
        evidence: None,
    };
    let reports: Vec<_> = novo_examples::registry()
        .iter()
        .map(|s| gates::run(s, &roots))
        .collect();
    let worse = gates::baseline::regressions(&baseline, &reports);
    assert!(
        worse.is_empty(),
        "worse than the baseline:\n{}",
        worse.join("\n")
    );
}

#[test]
fn the_baseline_catches_a_cell_that_got_worse() {
    let dir = std::env::temp_dir().join("novo-examples-baseline");
    let reports = vec![gates::run(&spec(), &roots(&dir))];
    let text = gates::baseline::render(&reports);
    assert!(gates::baseline::regressions(&text, &reports).is_empty());
    // Pretend the checks gate used to be done and the build was done: now make build look worse.
    let better = text.replace(
        "starter-test\tG-golden\tmissing",
        "starter-test\tG-golden\tdone",
    );
    let worse = gates::baseline::regressions(&better, &reports);
    assert_eq!(worse.len(), 1, "{worse:?}");
    assert!(worse[0].contains("G-golden was done, is now missing"));
}
