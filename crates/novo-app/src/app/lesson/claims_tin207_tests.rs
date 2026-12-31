//! What the TIN-207 lessons (Machine safety I) say about the hoist example and the standards
//! report, checked against the engines. The lesson text is the claim; these tests read it
//! against the code.

use novo_checks::standards::{ComplianceReport, RuleStatus, StandardSet, compliance, select};
use novo_core::{Document, Project, Value};

fn build(id: &str) -> Document {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == id)
        .expect("the example is registered");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    doc
}

fn hoist_with_iec() -> Document {
    let mut doc = build("hoist-basic");
    doc.transact("tick", |tx| select(tx, &[StandardSet::Iec60204]))
        .unwrap();
    doc
}

fn report(doc: &Document) -> ComplianceReport {
    compliance(doc.project())
}

fn status(r: &ComplianceReport, rule: &str) -> RuleStatus {
    r.of(StandardSet::Iec60204)
        .find(|x| x.rule.id == format!("iec60204.{rule}"))
        .unwrap_or_else(|| panic!("no rule {rule}"))
        .status
}

fn title(r: &ComplianceReport, rule: &str) -> &'static str {
    r.of(StandardSet::Iec60204)
        .find(|x| x.rule.id == format!("iec60204.{rule}"))
        .unwrap()
        .rule
        .title
}

fn set(doc: &mut Document, who: &str, key: &str, value: &str) {
    let id = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with(who))
        .unwrap_or_else(|| panic!("no device {who}"))
        .id;
    doc.transact("set", |tx| {
        tx.set_property(id, key, Some(Value::Text(value.to_owned())))
    })
    .unwrap();
}

#[test]
fn the_estop_circuit_lesson_quotes_the_rows_the_report_shows() {
    let doc = hoist_with_iec();
    let r = report(&doc);
    // The three rows the drawing proves.
    for (rule, name) in [
        ("estop-present", "Emergency stop device present"),
        ("estop-contact", "Emergency stop has a break contact"),
        ("estop-priority", "Emergency stop is not bypassed"),
    ] {
        assert_eq!(title(&r, rule), name);
        assert_eq!(status(&r, rule), RuleStatus::Pass, "{rule}");
    }
    // The five it cannot judge before the part and the operator data are stated.
    for rule in [
        "estop-colour",
        "stop-category",
        "estop-reset",
        "estop-station",
        "estop-label",
    ] {
        assert_eq!(status(&r, rule), RuleStatus::NotEvaluated, "{rule}");
    }
}

#[test]
fn stating_stations_and_label_moves_the_station_row_from_partly_judged_to_passing() {
    let mut doc = hoist_with_iec();
    set(&mut doc, "-S0", "station", "operator panel");
    assert_eq!(
        status(&report(&doc), "estop-station"),
        RuleStatus::Partial,
        "the up and down buttons still have no station"
    );
    set(&mut doc, "-S1", "station", "operator panel");
    set(&mut doc, "-S2", "station", "operator panel");
    set(&mut doc, "-S0", "label_symbol", "IEC 60417-5638");
    let r = report(&doc);
    assert_eq!(status(&r, "estop-station"), RuleStatus::Pass);
    assert_eq!(status(&r, "estop-label"), RuleStatus::Pass);
    // What the part has to say stays unjudged.
    for rule in ["estop-colour", "stop-category", "estop-reset"] {
        assert_eq!(status(&r, rule), RuleStatus::NotEvaluated, "{rule}");
    }
}

#[test]
fn the_risk_estimate_lesson_quotes_the_default_and_the_reduced_class() {
    use novo_checks::risk::Hazard;
    use novo_safety::{
        Estimate, PerformanceLevel, RiskLevel, avoidance_label, exposure_label, occurrence_label,
    };
    // A new hazard starts on the middle answers: class 9, High, SIL 2, PL c.
    let new = Hazard::new("H1", "").before.estimate();
    assert_eq!(
        (new.severity, new.exposure, new.occurrence, new.avoidance),
        (3, 3, 3, 3)
    );
    assert_eq!(new.class(), 9);
    assert_eq!(new.level(), RiskLevel::High);
    assert_eq!(new.requirement().label(), "SIL 2");
    assert_eq!(new.required_pl(), PerformanceLevel::C);
    // The three answers the lesson picks: Less than yearly, Rare, Likely.
    assert_eq!(exposure_label(1), "Less than yearly");
    assert_eq!(occurrence_label(2), "Rare");
    assert_eq!(avoidance_label(1), "Likely");
    let after = Estimate {
        severity: 3,
        exposure: 1,
        occurrence: 2,
        avoidance: 1,
    };
    assert_eq!(after.class(), 4);
    assert_eq!(after.level(), RiskLevel::Low);
    assert!(after.level().acceptable());
    assert_eq!(after.requirement().sil_number(), 0);
}

/// Ledger row (hand walk, tin207-estop-circuit): the lesson describes the circuit as drawn. -S0 sits in
/// the rungs of the release relays -K4 and -K5 on page 5, a -K4 contact feeds the -K1 rung on page 4,
/// and letting -S0 go does not start the hoist again.
#[test]
fn the_estop_lesson_describes_the_stop_that_reaches_the_contactor_through_the_release_relay() {
    use novo_sim::walkthrough::{Action, Check, Verdict, Walkthrough, run};
    let doc = build("hoist-basic");
    let p = doc.project();
    let page_of = |tag: &str| -> Vec<String> {
        let d = novo_sim::inject::device_by_text(p, tag).unwrap();
        let mut pages: Vec<String> = p
            .symbols_of_device(d)
            .into_iter()
            .filter_map(|s| p.page(s.page))
            .map(|pg| pg.name.clone())
            .collect();
        pages.sort();
        pages.dedup();
        pages
    };
    assert_eq!(page_of("-S0"), ["5"], "-S0 is drawn on page 5 only");
    assert!(
        page_of("-K4").contains(&"4".to_string()),
        "a -K4 contact is on page 4"
    );
    let press = |device: &str, operated: bool| Action::Operate {
        device: device.into(),
        pin: None,
        operated,
    };
    let coil = |device: &str, on: bool| Action::Expect {
        check: Check::Coil {
            device: device.into(),
            on,
        },
    };
    let w = Walkthrough::new("estop through the release relay")
        .at(0.3, coil("-K4", true))
        .at(0.4, press("-S1", true))
        .at(0.8, press("-S1", false))
        .at(1.2, coil("-K1", true))
        .at(1.4, press("-S0", true))
        .at(1.8, coil("-K4", false))
        .at(1.8, coil("-K1", false))
        .at(2.0, press("-S0", false))
        .at(2.6, coil("-K4", true))
        .at(2.6, coil("-K1", false));
    let report = run(p, &w);
    for step in &report.steps {
        assert_ne!(
            step.verdict,
            Verdict::Fail,
            "{}: {}",
            step.label,
            step.detail
        );
    }
}
