use super::*;
use crate::registry;
use novo_core::{Document, Project};

fn built(id: &str) -> Document {
    let spec = registry().into_iter().find(|s| s.id == id).expect("id");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("builds");
    doc
}

fn only(d: &Defects, id: &str) -> Defects {
    Defects {
        defects: d.defects.iter().filter(|x| x.id == id).cloned().collect(),
        ..d.clone()
    }
}

#[test]
fn both_defect_projects_have_six_defects_and_name_their_example() {
    for id in IDS {
        let d = embedded(id).expect("embedded");
        assert_eq!(d.example, id);
        assert_eq!(d.defects.len(), 6, "{id}");
        let kinds: BTreeSet<_> = d.defects.iter().map(|x| x.kind).collect();
        assert!(kinds.len() >= 5, "{id} should mix kinds, has {kinds:?}");
    }
}

#[test]
fn every_defect_changes_the_project_and_the_clean_one_is_untouched() {
    for id in IDS {
        let d = embedded(id).expect("embedded");
        let base = built(id);
        let clean = base.project().to_json();
        for x in &d.defects {
            let mut doc = Document::new(base.project().clone());
            plant(&mut doc, &only(&d, &x.id)).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_ne!(
                doc.project().to_json(),
                clean,
                "{id} {} changed nothing",
                x.id
            );
        }
        let mut all = Document::new(base.project().clone());
        plant(&mut all, &d).expect("all defects plant together");
        // Planting works on a copy: the clean project is not affected.
        assert_eq!(base.project().to_json(), clean);
    }
}

#[test]
fn a_drifted_defects_file_fails_loudly() {
    let mut d = embedded("motor-starter").expect("embedded");
    d.defects[0].edits = vec![Edit::SetDescription {
        device: "=A1+CAB-GONE".into(),
        text: String::new(),
    }];
    let mut doc = built("motor-starter");
    let e = plant(&mut doc, &d).expect_err("no such device");
    assert!(e.0.contains("defect D1") && e.0.contains("GONE"), "{e}");
}

#[test]
fn the_planted_edits_do_what_they_say() {
    let d = embedded("motor-starter").expect("embedded");
    let mut doc = built("motor-starter");
    plant(&mut doc, &d).expect("plants");
    let p = doc.project();
    let w1 = p.cables().find(|c| c.tag.to_string() == "=A1-W1").unwrap();
    assert!(
        w1.cores
            .iter()
            .filter(|c| !c.shield)
            .all(|c| c.cross_section_mm2 == Some(0.5))
    );
    assert!(!p.devices().any(|x| x.tag.to_string() == "=A1+CAB-S0"));
    assert!(p.devices().any(|x| x.tag.to_string() == "=A1+CAB-H0"));
    let f1 = p
        .devices()
        .find(|x| x.tag.to_string() == "=A1+CAB-F1")
        .unwrap();
    assert!(f1.description.is_empty());
}

fn findings(text: &str) -> Findings {
    Findings::parse(text).expect("parses")
}

#[test]
fn a_sample_findings_list_is_graded_found_missed_and_false() {
    let d = embedded("motor-starter").expect("embedded");
    let g = grade(
        &d,
        &findings(
            r#"
[[finding]]
subject = "=A1-W1"
kind = "calculation"
text = "motor cable too small"

[[finding]]
subject = "-X1"
text = "no PE"

[[finding]]
subject = "F3"
kind = "heat"
text = "wrong kind"

[[finding]]
subject = "=A1+CAB-K1"
text = "not a defect"

[[finding]]
subject = "=A1-W1"
text = "the same cable again"
"#,
        ),
    );
    assert_eq!(g.found, ["D1", "D2"]);
    assert_eq!(
        g.missed.iter().map(|(i, _)| i.as_str()).collect::<Vec<_>>(),
        ["D3", "D4", "D5", "D6"]
    );
    assert_eq!(g.false_findings, [3, 4, 5]);
    assert_eq!(g.percent_found(), 33);
    assert_eq!(g.score(), 3);
    assert!(!g.clean_sweep());
}

#[test]
fn naming_every_defect_once_is_a_clean_sweep() {
    let d = embedded("pump-station").expect("embedded");
    let list = Findings {
        findings: d
            .defects
            .iter()
            .map(|x| Reported {
                subject: x.subject.clone(),
                kind: Some(x.kind.word().to_owned()),
                text: String::new(),
            })
            .collect(),
    };
    let g = grade(&d, &list);
    assert!(g.clean_sweep());
    assert_eq!(g.score(), 100);
    assert_eq!(grade(&d, &Findings { findings: vec![] }).score(), 0);
}

#[test]
fn short_names_match_the_product_level_only() {
    assert!(same_subject("=A1+CAB-K1", "-K1"));
    assert!(same_subject("=A1+CAB-K1", "k1"));
    assert!(!same_subject("=A1+CAB-K11", "K1"));
    assert!(!same_subject("=A1+CAB-K1", "+CAB"));
    assert!(!same_subject("=A1+CAB-K1", ""));
}

#[test]
fn bad_files_are_refused() {
    assert!(Defects::parse("schema = 2\nexample = \"x\"").is_err());
    let twice = "schema = 1\nexample = \"x\"\n[[defect]]\nid=\"D1\"\nkind=\"heat\"\nsubject=\"a\"\nfinding=\"b\"\n[[defect.edit]]\nop=\"unplace\"\ndevice=\"a\"\n[[defect]]\nid=\"D1\"\nkind=\"heat\"\nsubject=\"a\"\nfinding=\"b\"\n[[defect.edit]]\nop=\"unplace\"\ndevice=\"a\"\n";
    assert!(Defects::parse(twice).unwrap_err().0.contains("twice"));
    assert!(Defects::parse("schema = 1\nexample = \"x\"\nbogus = 1").is_err());
}

#[test]
fn the_missing_earth_wire_is_right_on_either_end() {
    let defects = embedded("pump-station").expect("embedded");
    let d2 = |subject: &str, kind: Option<&str>| {
        let one = Findings {
            findings: vec![Reported {
                subject: subject.to_owned(),
                kind: kind.map(str::to_owned),
                text: String::new(),
            }],
        };
        grade(&defects, &one).found
    };
    for subject in ["-M1", "-U1", "-X1"] {
        assert_eq!(d2(subject, Some("safety")), ["D2"], "{subject}");
    }
    // The drive's own bonding defect still wins a finding that names no kind.
    assert_eq!(d2("-U1", None), ["D3"]);
    assert_eq!(d2("-X1", None), ["D2"]);
}

#[test]
fn a_thin_wire_named_on_the_device_it_feeds_is_not_a_false_finding() {
    let d = embedded("motor-starter").expect("embedded");
    let g = grade(
        &d,
        &findings(
            r#"
[[finding]]
subject = "=A1+CAB-F1"
kind = "calculation"
text = "0.5 mm2 wire is too thin"
"#,
        ),
    );
    assert_eq!(g.found, ["D1"]);
    assert!(g.false_findings.is_empty());
}

#[test]
fn the_other_end_of_a_found_defect_neither_counts_nor_costs() {
    let d = embedded("motor-starter").expect("embedded");
    for order in [["=A1-W1", "=A1+CAB-F2"], ["=A1+CAB-F2", "=A1-W1"]] {
        let list = Findings {
            findings: order
                .iter()
                .map(|s| Reported {
                    subject: (*s).to_owned(),
                    kind: Some("calculation".to_owned()),
                    text: String::new(),
                })
                .collect(),
        };
        let g = grade(&d, &list);
        assert_eq!(g.found, ["D1"], "{order:?}");
        assert!(g.false_findings.is_empty(), "{order:?}");
    }
    let twice = findings(
        r#"
[[finding]]
subject = "=A1-W1"
kind = "calculation"
text = "a"

[[finding]]
subject = "=A1+CAB-F2"
kind = "calculation"
text = "b"

[[finding]]
subject = "=A1+CAB-F2"
kind = "calculation"
text = "b again"
"#,
    );
    assert_eq!(grade(&d, &twice).false_findings, [3]);
}

/// What a learner can read of a project: every built-in report (as shown in Reports), the
/// wires and symbols drawn, where devices sit on the plate, the EMC check and the assembly heat calculation's total loss.
fn visible(p: &Project) -> Vec<String> {
    let mut seen: Vec<String> = novo_reports::generate_all(p)
        .iter()
        .map(|r| {
            let mut r = (*r).clone();
            r.revision = 0;
            format!("{r:?}")
        })
        .collect();
    let mut drawn: Vec<String> = p
        .wires()
        .map(|w| format!("wire {:?} {:?}", w.from, w.to))
        .chain(
            p.symbols()
                .map(|s| format!("symbol {:?} {:?}", s.id, s.device())),
        )
        .chain(
            p.all::<novo_core::CabinetPlacement>()
                .map(|c| format!("placed {:?}", c.device)),
        )
        .collect();
    drawn.sort();
    seen.extend(drawn);
    seen.push(format!(
        "{:?}",
        novo_emc::project::analyse_project(p).findings
    ));
    // The total loss the assembly heat calculation shows.
    seen.push(format!(
        "{}",
        novo_checks::assembly::analysis::device_loss_w(p)
    ));
    seen
}

#[test]
fn every_planted_defect_shows_in_a_list_on_the_drawing_or_in_a_check() {
    let mut hidden = Vec::new();
    for id in IDS {
        let d = embedded(id).expect("embedded");
        let base = built(id);
        let clean = visible(base.project());
        for x in &d.defects {
            let mut doc = Document::new(base.project().clone());
            plant(&mut doc, &only(&d, &x.id)).unwrap_or_else(|e| panic!("{id}: {e}"));
            // As the app does when it opens the flawed project.
            crate::calc_inputs::complete(&mut doc).expect("complete");
            if visible(doc.project()) == clean {
                hidden.push(format!("{id} {}", x.id));
            }
        }
    }
    assert!(
        hidden.is_empty(),
        "defects a learner cannot see: {hidden:?}"
    );
}

/// A thinned cable reads thin in the window, on its cores and on the wires they carry. The app
/// completes a project as it opens it, which raises a core back to the size of its wire.
#[test]
fn a_thinned_cable_reads_thin_on_its_wires() {
    for id in IDS {
        let d = embedded(id).expect("embedded");
        let mut doc = built(id);
        plant(&mut doc, &d).unwrap_or_else(|e| panic!("{id}: {e}"));
        crate::calc_inputs::complete(&mut doc).expect("complete");
        let p = doc.project();
        for e in d.defects.iter().flat_map(|x| &x.edits) {
            let Edit::CoreMm2 { cable, mm2 } = e else {
                continue;
            };
            let tag = tag_of(cable).expect("tag");
            let c = p.cables().find(|c| c.tag == tag).expect("cable");
            let sizes: Vec<(Option<f64>, Option<f64>)> = c
                .cores
                .iter()
                .filter(|core| !core.shield)
                .filter_map(|core| Some((core, p.wire(core.wire?)?)))
                .map(|(core, w)| (core.cross_section_mm2, w.cross_section_mm2))
                .collect();
            assert!(!sizes.is_empty(), "{id}: {cable} carries no wire");
            assert!(
                sizes.iter().all(|s| *s == (Some(*mm2), Some(*mm2))),
                "{id}: {cable} thinned to {mm2} but (core, wire) read {sizes:?}"
            );
        }
    }
}

/// B7-756: the pump station's missing motor earth is a design check finding,
/// although the motor cable screen still joins the motor to earth.
#[test]
fn every_motor_earth_defect_is_a_design_problem() {
    let lost = |project: &Project| {
        novo_checks::check(project)
            .into_iter()
            .filter(|p| p.message.contains("does not reach protective earth"))
            .map(|p| p.message)
            .collect::<Vec<_>>()
    };
    let clean = built("pump-station");
    assert_eq!(lost(clean.project()), Vec::<String>::new());
    let mut flawed = built("pump-station");
    let defects = embedded("pump-station").expect("embedded");
    plant(&mut flawed, &defects).expect("applies");
    let found = lost(flawed.project());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("-M1"), "{found:?}");
}
