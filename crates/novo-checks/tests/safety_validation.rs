use novo_checks::safety::{Basis, Block, PartRef, Role, SafetyFunction};
use novo_checks::validation::*;
use novo_core::Document;
use novo_tests::motor_starter;

fn part(device: &str) -> PartRef {
    PartRef {
        name: device.into(),
        device: Some(device.into()),
        basis: Basis::B10d,
        value: Some(1.0e6),
        response_ms: None,
    }
}

fn stop_function() -> SafetyFunction {
    let mut f = SafetyFunction::new("Stop");
    f.kind = "other".into();
    f.blocks = vec![
        Block {
            channel1: vec![part("-S0")],
            ..Block::new(Role::Sensor, "Stop")
        },
        Block {
            channel1: vec![part("-K1")],
            ..Block::new(Role::Actuator, "Contactor")
        },
    ];
    f
}

fn starter() -> Document {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    doc
}

fn find<'a>(tests: &'a [TestCase], id: &str) -> (usize, &'a TestCase) {
    tests
        .iter()
        .enumerate()
        .find(|(_, t)| t.id == id)
        .unwrap_or_else(|| {
            panic!(
                "no test {id} in {:?}",
                tests.iter().map(|t| &t.id).collect::<Vec<_>>()
            )
        })
}

#[test]
fn the_plan_has_trigger_reset_response_and_one_test_per_single_fault() {
    let doc = starter();
    let tests = plan(doc.project(), &stop_function());
    for id in [
        "trigger",
        "response",
        "fault:weld:-S0:11",
        "fault:open:-S0",
        "fault:weld:-K1",
        "fault:coilon:-K1",
    ] {
        find(&tests, id);
    }
    // "other" without a stop category has no reset test; an e-stop has.
    assert!(tests.iter().all(|t| t.id != "reset"));
    let mut estop = stop_function();
    estop.kind = "estop".into();
    assert!(plan(doc.project(), &estop).iter().any(|t| t.id == "reset"));
    for t in &tests {
        assert!(!t.steps.is_empty() && !t.expected.is_empty(), "{}", t.id);
    }
}

#[test]
fn the_pre_test_stops_the_starter_and_shows_the_single_channel_weakness() {
    let doc = starter();
    let f = stop_function();
    let tests = plan(doc.project(), &f);
    let start = find_start_devices(doc.project(), &f);
    assert_eq!(start, vec!["=A1+CAB-S1".to_owned()]);
    let pre = |id: &str| pre_test(doc.project(), &f, find(&tests, id).1, &start);
    assert!(
        matches!(pre("trigger"), PreTest::Holds(_)),
        "{:?}",
        pre("trigger")
    );
    assert!(matches!(pre("fault:open:-S0"), PreTest::Holds(_)));
    assert!(matches!(pre("response"), PreTest::NotSimulated(_)));
    // Category 1, one contactor: a welded contactor keeps the motor running. The category
    // allows it, so the pre-test informs and does not call it a design problem.
    for id in ["fault:weld:-K1", "fault:coilon:-K1", "fault:weld:-S0:11"] {
        let p = pre(id);
        assert!(
            matches!(p, PreTest::LostAllowed(_)) && !p.is_problem(),
            "{id}: {p:?}"
        );
        assert!(p.text().contains("running"), "{}", p.text());
    }
}

#[test]
fn a_category_3_claim_with_one_contactor_is_called_a_design_problem() {
    let doc = starter();
    let mut f = stop_function();
    for b in &mut f.blocks {
        b.category = "3".into();
        b.channel2 = vec![part("-K1")];
    }
    let tests = plan(doc.project(), &f);
    let (_, weld) = find(&tests, "fault:weld:-K1");
    assert!(weld.must_hold);
    let start = find_start_devices(doc.project(), &f);
    let p = pre_test(doc.project(), &f, weld, &start);
    assert!(p.is_problem(), "{p:?}");
}

#[test]
fn without_a_start_button_or_motor_the_pre_test_says_so() {
    let doc = starter();
    let f = stop_function();
    let tests = plan(doc.project(), &f);
    let p = pre_test(doc.project(), &f, find(&tests, "trigger").1, &[]);
    assert!(
        matches!(&p, PreTest::NotSimulated(t) if t.contains("start")),
        "{p:?}"
    );
    // A start list that starts nothing is not a verdict either.
    let p = pre_test(
        doc.project(),
        &f,
        find(&tests, "trigger").1,
        &["-S0".to_owned()],
    );
    assert!(
        matches!(&p, PreTest::NotSimulated(t) if t.contains("did not start")),
        "{p:?}"
    );
    let empty = Document::default();
    let p = pre_test(
        empty.project(),
        &f,
        find(&tests, "trigger").1,
        &["-S1".to_owned()],
    );
    assert!(matches!(p, PreTest::NotSimulated(_)));
}

#[test]
fn records_go_outdated_when_the_function_changes() {
    let doc = starter();
    let mut f = stop_function();
    let tests = plan(doc.project(), &f);
    let mut v = Validation {
        function: f.name.clone(),
        ..Validation::default()
    };
    assert_eq!(progress(&tests, &v, &f).open, tests.len());
    v.records.push(Record {
        id: "trigger".into(),
        outcome: Outcome::Pass,
        by: "TV".into(),
        date: "2026-12-09".into(),
        basis: fingerprint(&f),
        ..Record::default()
    });
    assert_eq!(status(v.records.first(), &f), Status::Passed);
    assert_eq!(progress(&tests, &v, &f).passed, 1);
    assert!(!progress(&tests, &v, &f).complete());
    f.blocks[0].channel1[0].value = Some(2.0e6);
    assert_eq!(status(v.records.first(), &f), Status::Outdated);
    let p = progress(&tests, &v, &f);
    assert_eq!((p.passed, p.outdated), (0, 1));
}

#[test]
fn a_function_with_all_tests_passed_is_complete() {
    let doc = starter();
    let f = stop_function();
    let tests = plan(doc.project(), &f);
    let v = Validation {
        function: f.name.clone(),
        start: None,
        records: tests
            .iter()
            .map(|t| Record {
                id: t.id.clone(),
                outcome: Outcome::Pass,
                basis: fingerprint(&f),
                ..Record::default()
            })
            .collect(),
    };
    assert!(progress(&tests, &v, &f).complete());
}

#[test]
fn records_round_trip_through_the_project_and_the_markdown_says_what_it_is() {
    let mut doc = Document::default();
    motor_starter(&mut doc).unwrap();
    let f = stop_function();
    let v = Validation {
        function: f.name.clone(),
        start: Some(vec!["-S1".into()]),
        records: vec![Record {
            id: "response".into(),
            outcome: Outcome::Pass,
            by: "TV".into(),
            date: "2026-12-09".into(),
            measured: "38 ms".into(),
            note: "scope trace 3".into(),
            basis: fingerprint(&f),
        }],
    };
    let value = encode(std::slice::from_ref(&v)).expect("something to store");
    doc.transact("Validation", |tx| {
        novo_checks::standards::set_info_property(tx, VALIDATION_KEY, Some(value))
    })
    .unwrap();
    assert_eq!(validation_of(doc.project(), &f.name), v);
    assert_eq!(validation_of(doc.project(), "other").records.len(), 0);
    let tests = plan(doc.project(), &f);
    let pre = pre_test_all(doc.project(), &f, &tests, None);
    let md = to_markdown(&f, &tests, &v, &pre);
    assert!(md.contains("not a validation"), "{md}");
    assert!(
        md.contains("38 ms") && md.contains("by TV on 2026-12-09"),
        "{md}"
    );
    assert!(md.contains("Simulated pre-test:"), "{md}");
    assert!(encode(&[]).is_none());
}

#[test]
fn a_stop_category_1_function_waits_for_its_delay_and_says_so() {
    let doc = starter();
    let mut f = stop_function();
    assert_eq!(stop_wait(&f), 1.0);
    f.stop_category = Some(1);
    f.stop_delay_s = Some(3.5);
    assert_eq!(stop_wait(&f), 4.5);
    // Other categories ignore a stray delay.
    f.stop_category = Some(0);
    assert_eq!(stop_wait(&f), 1.0);
    f.stop_category = Some(1);
    let tests = plan(doc.project(), &f);
    let (_, trigger) = find(&tests, "trigger");
    assert!(trigger.expected.contains("3.5 s"), "{}", trigger.expected);
    // The starter drops at once, well inside the delay: the pre-test still holds.
    let start = find_start_devices(doc.project(), &f);
    assert!(matches!(
        pre_test(doc.project(), &f, trigger, &start),
        PreTest::Holds(_)
    ));
}
