//! What the ALU-304 lessons (validation and documentation of a safety function) say, read against
//! the engines: the number of tests the plan has for the example function, which tests the
//! pre-test loses and which it holds, what a record is worth after the function changes, and the
//! counts of the plan header. Registered in `assets/lessons/claims.toml`.

use novo_checks::safety::{self, SafetyFunction};
use novo_checks::standards::set_info_property;
use novo_checks::validation::{
    self, Outcome, PreTest, Record, Status, TestKind, VALIDATION_KEY, Validation,
};
use novo_core::Document;

fn starter() -> Document {
    let mut doc = Document::default();
    novo_examples::gallery::build_example(&mut doc).expect("the starter example builds");
    doc
}

fn function(doc: &Document) -> SafetyFunction {
    safety::functions(doc.project())
        .into_iter()
        .next()
        .expect("the starter example carries one safety function")
}

/// alu-304-test-plan: six tests for the example function, by kind.
#[test]
fn the_test_plan_lesson_quotes_the_six_tests_of_the_example_function() {
    let doc = starter();
    let f = function(&doc);
    let tests = validation::plan(doc.project(), &f);
    assert_eq!(tests.len(), 6, "the lessons say six tests");
    let kinds: Vec<TestKind> = tests.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        [
            TestKind::Nominal,
            TestKind::Response,
            TestKind::Fault,
            TestKind::Fault,
            TestKind::Fault,
            TestKind::Fault
        ],
        "one trigger test, one response time test, four fault tests"
    );
    assert!(
        tests.iter().all(|t| t.id != "reset"),
        "an ordinary stop with no stop category has no reset test"
    );
    let none: validation::Progress = validation::progress(&tests, &Validation::default(), &f);
    assert_eq!((none.total, none.passed + none.not_applicable), (6, 0));
}

/// alu-304-pre-test: a welded contact loses the function with category 1, a lifted conductor
/// does not, and the response time is not simulated.
#[test]
fn the_pre_test_lesson_quotes_what_the_rehearsal_loses_and_holds() {
    let doc = starter();
    let f = function(&doc);
    let tests = validation::plan(doc.project(), &f);
    let pre = validation::pre_test_all(doc.project(), &f, &tests, None);
    let of = |prefix: &str| {
        let i = tests
            .iter()
            .position(|t| t.id.starts_with(prefix))
            .unwrap_or_else(|| panic!("no test {prefix}"));
        pre[i].clone()
    };
    assert!(matches!(of("trigger"), PreTest::Holds(_)));
    match of("response") {
        PreTest::NotSimulated(text) => assert!(
            text.contains("Times of real devices are not in the drawing"),
            "{text}"
        ),
        other => panic!("the response time is not simulated: {other:?}"),
    }
    assert!(matches!(of("fault:open"), PreTest::Holds(_)));
    match of("fault:weld:=A1+CAB-K1") {
        PreTest::LostAllowed(text) => {
            assert!(text.contains("running forward, expected stopped"), "{text}");
        }
        other => panic!("a welded contactor with category 1 may lose the function: {other:?}"),
    }
    assert!(
        pre.iter().all(|p| !p.is_problem()),
        "category 1 loses on one fault by design, so nothing is reported as a design problem"
    );
    // The plan's header counts the same rows: a lost function is never "none would fail".
    let summary = validation::pre_test_summary(&pre);
    assert!(
        summary.contains("the function (the category allows it)"),
        "{summary}"
    );
    assert!(!summary.contains("none would fail"), "{summary}");
    assert!(validation::PRE_TEST_NOTE.contains("not a validation"));
}

/// alu-304-record and alu-304-faults: a record counts while the function is as it was, a note
/// explains a test that cannot be made, and a changed function makes the result outdated.
#[test]
fn the_record_lessons_quote_the_counts_and_the_outdated_rule() {
    let mut doc = starter();
    let f = function(&doc);
    let tests = validation::plan(doc.project(), &f);
    let basis = validation::fingerprint(&f);
    let record = |id: &str, outcome: Outcome| Record {
        id: id.to_owned(),
        outcome,
        basis: basis.clone(),
        ..Record::default()
    };
    let response = tests
        .iter()
        .find(|t| t.kind == TestKind::Response)
        .expect("a response test");
    let coil = tests
        .iter()
        .find(|t| t.id.starts_with("fault:coilon"))
        .expect("a coil stays on test");
    let list = vec![Validation {
        function: f.name.clone(),
        start: None,
        records: vec![
            record("trigger", Outcome::Pass),
            record(&response.id, Outcome::Fail),
            record(&coil.id, Outcome::NotApplicable),
        ],
    }];
    let p = validation::progress(&tests, &list[0], &f);
    assert_eq!(
        (
            p.total,
            p.passed,
            p.failed,
            p.not_applicable,
            p.outdated,
            p.open
        ),
        (6, 1, 1, 1, 0, 3),
        "one passed, one failed, one not applicable, three open"
    );
    assert_eq!(
        p.passed + p.not_applicable,
        2,
        "the header counts 2 of 6 passed"
    );
    assert!(!p.complete(), "failed and open tests are not complete");

    // The stored form is what the lesson check reads.
    let value = validation::encode(&list).expect("records encode");
    doc.transact("Safety validation", |tx| {
        set_info_property(tx, VALIDATION_KEY, Some(value))
    })
    .expect("stored");
    let stored = validation::validations(doc.project());
    assert_eq!(stored, list);

    // Changing the function to an emergency stop makes the old records outdated and adds a
    // reset test to the plan.
    let mut changed = f.clone();
    changed.kind = "estop".into();
    let tests2 = validation::plan(doc.project(), &changed);
    assert_eq!(tests2.len(), 7, "an emergency stop adds the reset test");
    assert!(tests2.iter().any(|t| t.kind == TestKind::Reset));
    let rec = &stored[0].records[0];
    assert_eq!(validation::status(Some(rec), &changed), Status::Outdated);
    assert_eq!(validation::status(Some(rec), &f), Status::Passed);
    let p2 = validation::progress(&tests2, &stored[0], &changed);
    assert_eq!(p2.outdated, 3, "all three recorded results are outdated");
}
