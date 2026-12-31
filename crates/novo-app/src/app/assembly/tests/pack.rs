//! The assembly print pack: build order first per cabinet, cut list last.

use novo_core::Project;
use novo_reports::{AssemblyChecklist, Report};

use crate::app::assembly::print_pack;

fn lesson(path: &str) -> Project {
    let file = format!("{}/../../assets/lessons/{path}", env!("CARGO_MANIFEST_DIR"));
    Project::from_json(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn the_pack_opens_each_cabinet_with_its_build_order_and_ends_with_the_cut_list() {
    let project = lesson("wire-routing/project.json");
    let pack = print_pack(&project, AssemblyChecklist.generate(&project));
    let keys: Vec<&str> = pack.sections.iter().map(|s| s.key.as_str()).collect();
    let order = keys
        .iter()
        .position(|k| k.ends_with(":order"))
        .expect("order");
    let tag = keys[order].split(':').next().unwrap();
    assert_eq!(order, 0);
    assert_eq!(keys[1], format!("{tag}:prepare"));
    assert!(keys.contains(&format!("{tag}:drill").as_str()));
    assert!(
        keys.iter().any(|k| *k == "summary" || k.starts_with("cut")),
        "{keys:?}"
    );
    let steps = &pack.sections[0];
    // Rails come first, labels last.
    assert_eq!(steps.rows[0].cells[1].to_string(), "Rails");
    assert_eq!(steps.rows.last().unwrap().cells[1].to_string(), "Labels");
}

/// A core of a cable comes with the cable: the build order says so instead of
/// asking for a cut of the cable's length (the work cards say the same).
#[test]
fn a_cable_core_is_run_with_its_cable_and_never_cut() {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let pack = print_pack(project, AssemblyChecklist.generate(project));
    let steps: Vec<String> = pack
        .sections
        .iter()
        .filter(|s| s.key.ends_with(":order"))
        .flat_map(|s| s.rows.iter().map(|r| r.cells[4].to_string()))
        .filter(|t| t.starts_with("Run "))
        .collect();
    assert!(
        steps.iter().any(|t| t.contains("with cable")),
        "the example has cable cores: {steps:?}"
    );
    for t in steps.iter().filter(|t| t.contains("with cable")) {
        assert!(t.ends_with("not cut"), "{t}");
        assert!(!t.contains(" mm"), "{t}");
    }
}

/// The build order is what the workshop cuts from: its lengths are the cut
/// list's, not the bare route (B7-849).
#[test]
fn the_build_order_cuts_each_wire_to_the_cut_list_length() {
    let project = lesson("wire-routing/project.json");
    let pack = print_pack(&project, AssemblyChecklist.generate(&project));
    let jobs = novo_reports::wire_cut_jobs(&project);
    let mut checked = 0;
    for step in pack
        .sections
        .iter()
        .filter(|s| s.key.ends_with(":order"))
        .flat_map(|s| s.rows.iter().map(|r| r.cells[4].to_string()))
        .filter(|t| t.starts_with("Run ") && t.ends_with(" mm"))
    {
        let (ends, cut) = step.rsplit_once(", cut ").expect("a cut length");
        let (from, to) = ends
            .trim_start_matches("Run ")
            .split_once(" to ")
            .expect("two ends");
        let job = jobs
            .iter()
            .find(|j| j.end_a.designation == from && j.end_b.designation == to)
            .unwrap_or_else(|| panic!("no job {from} to {to}"));
        let cut = cut.trim_end_matches(" mm").trim_start_matches('~');
        assert_eq!(cut.parse::<f64>().unwrap(), job.cut_mm, "{step}");
        checked += 1;
    }
    assert!(checked > 0, "the lesson's build order cuts wires");
}
