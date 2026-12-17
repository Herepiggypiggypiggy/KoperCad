//! What the KOP-407 standards judgement lessons say about the sample project and the standards check,
//! checked against what the engines give. The lesson text is the claim; these tests are the reviewer who
//! reads it against the code: which findings the Issues list holds once IEC 60204-1 is ticked, the way out
//! the emergency stop finding names, the colour rule's basis note, the insulation method rule that stays
//! open until a method is stated, and the reason of a waiver reaching the report.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::standards::report::StandardsFormat;
use novo_checks::standards::{self, StandardSet};

fn example_with_iec60204() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(d.app.edit_project("Select standards", |tx| {
        standards::select(tx, &[StandardSet::Iec60204])
    }));
    (dir, d)
}

fn messages(d: &Drive) -> Vec<String> {
    let project = d.app.backend.document().unwrap().project();
    novo_reports::issues::all(project)
        .into_iter()
        .map(|p| p.message)
        .collect()
}

#[test]
fn the_colour_findings_the_lessons_waive_are_in_the_issues_list() {
    let (_dir, d) = example_with_iec60204();
    let all = messages(&d);
    for net in ["L1 is brown", "L2 is brown", "L3 is grey"] {
        assert!(
            all.iter()
                .any(|m| m.contains(&format!("power net {net}, which should be black"))),
            "no colour finding for {net}: {all:?}"
        );
    }
    // The lessons call the colours a recommendation that cables may deviate from, as the basis note says.
    let basis = standards::provenance::BASIS
        .iter()
        .find(|b| b.id == "iec.colours")
        .expect("the colour rule has a basis note");
    assert!(basis.what.contains("recommendations"));
    assert!(basis.what.contains("cables may deviate"));
}

#[test]
fn the_brown_and_grey_wires_are_cores_of_cables() {
    let (_dir, d) = example_with_iec60204();
    let project = d.app.backend.document().unwrap().project();
    let cores = |colour: &str| {
        project
            .cables()
            .flat_map(|c| c.cores.iter())
            .filter(|k| k.name == colour && k.wire.is_some())
            .count()
    };
    assert!(cores("BN") >= 1 && cores("GY") >= 1);
    assert_eq!(
        project.wires().filter(|w| w.number.is_none()).count(),
        0,
        "the compensating-measures lesson says every wire carries a wire number"
    );
}

#[test]
fn the_emergency_stop_and_nameplate_findings_read_as_the_lessons_say() {
    let (_dir, d) = example_with_iec60204();
    let all = messages(&d);
    assert!(
        all.iter()
            .any(|m| m.contains("No emergency stop device is drawn")
                && m.contains("risk assessment")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|m| m.contains("nameplate data is incomplete") && m.contains("not stated")),
        "{all:?}"
    );
}

#[test]
fn the_insulation_method_rule_stays_open_until_a_method_is_stated() {
    let (_dir, d) = example_with_iec60204();
    let project = d.app.backend.document().unwrap().project();
    let report = standards::compliance(project);
    let rule = report
        .results
        .iter()
        .find(|r| r.rule.id == "iec60204.control-insulation-fault")
        .unwrap();
    assert_eq!(rule.status, standards::RuleStatus::NotEvaluated);
    assert!(rule.unknown.iter().any(|u| u.why.contains("a, b, c or d")));
    let supply = report
        .results
        .iter()
        .find(|r| r.rule.id == "iec60204.control-supply")
        .unwrap();
    assert_eq!(supply.rule.clause, "9.1.1");
    assert_eq!(rule.rule.clause, "9.4.3.1");
}

#[test]
fn a_waived_finding_reaches_the_report_with_its_reason() {
    let (dir, mut d) = example_with_iec60204();
    let record = novo_checks::WaiverRecord {
        reason: "13.2.4: core of a cable, colour set by the maker; the purpose holds".into(),
        author: "AB".into(),
        date: "2026-01-15".into(),
        measure: "Every wire carries its wire number".into(),
    };
    let reason = record.reason.as_str();
    let problem = {
        let project = d.app.backend.document().unwrap().project();
        novo_reports::issues::all(project)
            .into_iter()
            .find(|p| p.message.contains("power net L1 is brown"))
            .expect("the L1 colour finding")
    };
    assert!(d.app.edit_project("Waive problem", |tx| {
        novo_checks::waive_with(tx, &problem, &record).map(|_| ())
    }));
    let project = d.app.backend.document().unwrap().project();
    let (open, waived) = novo_checks::split_waived(project, novo_reports::issues::all(project));
    assert!(
        !open
            .iter()
            .any(|p| p.message.contains("power net L1 is brown")),
        "a waived finding leaves the open list"
    );
    assert!(
        waived
            .iter()
            .any(|w| w.problem.message.contains("power net L1 is brown")
                && w.reason == reason
                && w.record == record)
    );
    let html = dir.path().join("Plant standards.html");
    d.app
        .write_standards_report(StandardsFormat::Html, &html)
        .unwrap();
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(text.contains("Waived</b>, reason: "), "no waived line");
    assert!(
        text.contains("By AB, 2026-01-15"),
        "the author and date reach the report"
    );
    assert!(
        text.contains("Measure: Every wire carries its wire number"),
        "the measure reaches the report"
    );
    let project = d.app.backend.document().unwrap().project();
    let doc = standards::document::build(project, &standards::compliance(project));
    let colours = doc
        .sections
        .iter()
        .flat_map(|s| s.requirements.iter())
        .find(|r| r.id == "iec60204.conductor-colour")
        .unwrap();
    assert!(
        colours
            .findings
            .iter()
            .any(|f| f.reason.as_deref() == Some(record.full().as_str()))
    );
}

#[test]
fn the_risk_assessment_names_its_measure_kinds_in_the_order_the_lesson_gives() {
    use novo_checks::risk::MeasureKind;
    let labels: Vec<&str> = MeasureKind::ALL.iter().map(|k| k.label()).collect();
    assert_eq!(labels, ["Safe design", "Safeguard", "Information"]);
    assert!(MeasureKind::Design < MeasureKind::Safeguard);
    assert!(MeasureKind::Safeguard < MeasureKind::Information);
    assert_eq!(
        novo_workflow::commands::get("check.risk").map(|c| c.id),
        Some("check.risk")
    );
}
