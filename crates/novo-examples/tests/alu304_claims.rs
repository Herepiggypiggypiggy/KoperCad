//! What the ALU-304 lessons (validation and documentation) say, read against the engines: the
//! plan of the starter's illustrative stop function, its pre-test verdicts, the fault the lesson
//! plants and the status a changed function gives. Registered in `assets/lessons/claims.toml`.

use novo_checks::safety::{self, SafetyFunction};
use novo_checks::validation::{
    self, Outcome, PreTest, Record, Status, TestKind, Validation, plan, pre_test_all, status,
};
use novo_core::Document;

const FUNCTION: &str = "Motor stop, ordinary stop not e-stop (illustrative values)";

fn starter() -> (Document, SafetyFunction) {
    let mut doc = Document::default();
    novo_examples::gallery::build_example(&mut doc).expect("the starter example builds");
    let f = safety::functions(doc.project())
        .into_iter()
        .next()
        .expect("the example carries one safety function");
    (doc, f)
}

#[test]
fn the_plan_of_the_starter_has_six_tests_and_the_lesson_names_them() {
    let (doc, f) = starter();
    assert_eq!(f.name, FUNCTION, "the plant step names this function");
    let tests = plan(doc.project(), &f);
    let ids: Vec<&str> = tests.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "trigger",
            "response",
            "fault:weld:=A1+CAB-S0:11",
            "fault:open:=A1+CAB-S0",
            "fault:weld:=A1+CAB-K1",
            "fault:coilon:=A1+CAB-K1",
        ],
        "alu-304-test-plan counts six tests: a trigger, a response time and four faults"
    );
    assert_eq!(
        tests.iter().filter(|t| t.kind == TestKind::Fault).count(),
        4
    );
    assert!(
        tests.iter().all(|t| t.id != "reset"),
        "an ordinary stop has no reset test"
    );
}

#[test]
fn the_pre_test_verdicts_are_the_ones_the_lesson_reads() {
    let (doc, f) = starter();
    let tests = plan(doc.project(), &f);
    let pre = pre_test_all(doc.project(), &f, &tests, None);
    let verdict = |id: &str| {
        let at = tests.iter().position(|t| t.id == id).expect(id);
        pre[at].clone()
    };
    assert!(
        matches!(verdict("trigger"), PreTest::Holds(t) if t.contains("The safe state is reached"))
    );
    assert!(matches!(verdict("response"), PreTest::NotSimulated(_)));
    assert!(matches!(verdict("fault:open:=A1+CAB-S0"), PreTest::Holds(_)));
    for id in [
        "fault:weld:=A1+CAB-S0:11",
        "fault:weld:=A1+CAB-K1",
        "fault:coilon:=A1+CAB-K1",
    ] {
        assert!(
            matches!(verdict(id), PreTest::LostAllowed(_)),
            "{id}: a single channel may lose the function, the design allows it"
        );
    }
    assert!(
        pre.iter().all(|p| !p.is_problem()),
        "nothing is shown red for this function"
    );
    let weld = tests
        .iter()
        .find(|t| t.id == "fault:weld:=A1+CAB-K1")
        .expect("weld test");
    assert!(!weld.must_hold, "category 1 with one channel does not tolerate the fault");
    assert!(
        weld.expected
            .starts_with("With this category one fault may lose the function. Record what happens"),
        "alu-304-record reads this line to the learner: {}",
        weld.expected
    );
    let open = tests
        .iter()
        .find(|t| t.id == "fault:open:=A1+CAB-S0")
        .expect("open test");
    assert!(open.must_hold, "a lifted conductor must still stop the machine");
}

#[test]
fn a_changed_function_marks_recorded_results_outdated() {
    let (doc, mut f) = starter();
    let tests = plan(doc.project(), &f);
    let record = Record {
        id: tests[0].id.clone(),
        outcome: Outcome::Pass,
        basis: validation::fingerprint(&f),
        ..Record::default()
    };
    let v = Validation {
        function: f.name.clone(),
        start: None,
        records: vec![record],
    };
    assert_eq!(status(v.records.first(), &f), Status::Passed);
    f.stop_category = Some(0);
    let outdated = status(v.records.first(), &f);
    assert_eq!(outdated, Status::Outdated);
    assert_eq!(outdated.label(), "Outdated, test again");
    assert_eq!(Outcome::Pass.label(), "Passed");
    assert_eq!(Outcome::Fail.label(), "Failed");
}
