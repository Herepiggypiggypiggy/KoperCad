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
        build: std::sync::Arc::new(starter),
        dir: None,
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

fn with_walkthrough(tag: &str, json: &str) -> gates::ExampleReport {
    let dir = std::env::temp_dir().join(format!("novo-examples-sim-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let walks = dir.join("examples/starter-test/walkthroughs");
    std::fs::create_dir_all(&walks).unwrap();
    std::fs::write(walks.join("w.json"), json).unwrap();
    let r = gates::run(&spec(), &roots(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    r
}

const STARTER_WALK: &str = r#"{"format":1,"name":"w","steps":[
 {"t":1.0,"do":"operate","device":"-S1","operated":true},
 {"t":1.2,"do":"operate","device":"-S1","operated":false},
 {"t":1.5,"do":"expect","check":{"what":"motor","device":"-M1","is":"WANT"}}]}"#;

#[test]
fn the_sim_gate_runs_the_walkthroughs_and_fails_a_wrong_expectation() {
    let ok = with_walkthrough("ok", &STARTER_WALK.replace("WANT", "running"));
    assert_eq!(
        ok.gate(Gate::Sim).status,
        Status::Done,
        "{:?}",
        ok.gate(Gate::Sim)
    );
    let bad = with_walkthrough("bad", &STARTER_WALK.replace("WANT", "stopped"));
    let cell = bad.gate(Gate::Sim);
    assert_eq!(cell.status, Status::Missing);
    assert!(cell.detail.contains("w.json"), "{}", cell.detail);
    let broken = with_walkthrough("broken", "not json");
    assert_eq!(broken.gate(Gate::Sim).status, Status::Missing);
    // Without a walkthrough the gate is partial: the circuit solves, nothing states what it does.
    let none = gates::run(
        &spec(),
        &roots(&std::env::temp_dir().join("novo-examples-sim-none")),
    );
    assert_eq!(none.gate(Gate::Sim).status, Status::Partial);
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
    // The examples are independent and the large ones take minutes each in a debug build, so the
    // gates run on one thread per example (at most the cores of the machine), in registry order.
    let specs = novo_examples::all_examples(&roots.repo);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<gates::ExampleReport>>> =
        specs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(spec) = specs.get(i) else { break };
                    *slots[i].lock().unwrap() = Some(gates::run(spec, &roots));
                }
            });
        }
    });
    let reports: Vec<_> = slots
        .into_iter()
        .map(|s| s.into_inner().unwrap().expect("every example was run"))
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

#[test]
fn a_removed_cell_or_example_is_flagged() {
    let dir = std::env::temp_dir().join("novo-examples-baseline-removed");
    let reports = vec![gates::run(&spec(), &roots(&dir))];
    let text = gates::baseline::render(&reports);
    // The example is gone from the registry: every recorded cell is reported.
    let gone = gates::baseline::regressions(&text, &[]);
    assert_eq!(gone.len(), 24, "{gone:?}");
    assert!(gone[0].contains("no longer measured"));
    // One more recorded cell than measured is one report.
    let extra = format!("{text}starter-test\tG-invented\tdone\n");
    let one = gates::baseline::regressions(&extra, &reports);
    assert_eq!(one.len(), 1, "{one:?}");
}

/// The heat result rests on catalogue limits that are estimates, so the scorecard says so wherever
/// it reports one: the cell reads "(estimate)" next to its margin, whatever the status.
#[test]
fn the_heat_cell_says_estimate() {
    let pump = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == "pump-station")
        .expect("the pump station");
    let dir = std::env::temp_dir().join("novo-examples-heat-estimate");
    let report = gates::run(&pump, &roots(&dir));
    let cell = report.gate(Gate::Heat);
    assert!(
        cell.detail.contains("(estimate)"),
        "G-heat says no estimate: {}",
        cell.detail
    );
}

// ---- examples an add-on carries (K10a) ----

fn repo_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn an_example_in_an_add_on_folder_gets_the_same_gates_from_its_own_folder() {
    // A copy of the roller door under another id, in the place the crane kit keeps its examples.
    let dir = std::env::temp_dir().join("novo-examples-external-1");
    let _ = std::fs::remove_dir_all(&dir);
    let src = repo_root().join("examples/roller-door");
    let dst = dir.join("addons/kit/pack/data/examples/kit-door");
    for entry in walk(&src) {
        let to = dst.join(entry.strip_prefix(&src).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &to).unwrap();
    }
    let toml = std::fs::read_to_string(dst.join("example.toml")).unwrap();
    std::fs::write(
        dst.join("example.toml"),
        toml.replacen("id = \"roller-door\"", "id = \"kit-door\"", 1),
    )
    .unwrap();

    let specs = novo_examples::external_registry(&dir);
    assert_eq!(specs.len(), 1);
    let spec = &specs[0];
    assert_eq!(spec.id, "kit-door");
    assert_eq!(spec.dir.as_deref(), Some(dst.as_path()));
    let own = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == "roller-door")
        .unwrap();
    let a = gates::run(spec, &roots(&dir));
    let b = gates::run(&own, &roots(&repo_root()));
    assert_eq!(a.gate(Gate::Build).status, Status::Done);
    for gate in [Gate::Golden, Gate::Cabinet, Gate::Sim, Gate::Docs] {
        assert_eq!(
            a.gate(gate).status,
            b.gate(gate).status,
            "{gate:?}: {} / {}",
            a.gate(gate).detail,
            b.gate(gate).detail
        );
    }
}

#[test]
fn an_example_the_program_carries_itself_is_not_listed_twice() {
    // The crane kit's folders hold copies of examples the program still carries (until K10b).
    for s in novo_examples::external_registry(&repo_root()) {
        assert!(
            !novo_examples::registry::registry()
                .iter()
                .any(|o| o.id == s.id),
            "{} is listed twice",
            s.id
        );
    }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// Every example that has golden files, including the examples of the add-ons in `addons/*/pack`
/// (the scorecard baseline lists none of them), builds to exactly those files. A generator change
/// that moves wires or devices must rewrite them: `kopercad-cli example update-golden <id>`.
#[test]
fn every_example_with_goldens_matches_them_add_ons_included() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roots = Roots {
        repo,
        evidence: None,
    };
    let all = novo_examples::all_examples(&roots.repo);
    let with_goldens: Vec<_> = all
        .iter()
        .filter(|s| s.folder(&roots).join("golden").is_dir())
        .collect();
    assert!(
        with_goldens
            .iter()
            .any(|s| s.id == "conveyor-line-three-belts"),
        "the add-on examples are part of the registry this test walks"
    );
    let stale: Vec<String> = with_goldens
        .into_iter()
        .filter_map(|s| {
            let cell = gates::check_golden(s, &roots);
            (cell.status != Status::Done).then(|| format!("{}: {}", s.id, cell.detail))
        })
        .collect();
    assert!(stale.is_empty(), "stale goldens:\n{}", stale.join("\n"));
}
