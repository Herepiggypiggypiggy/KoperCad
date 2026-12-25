//! The test bench: scripted cases against a program, with coverage and a report.

use novo_sim::program::{CoverageReport, Program, Suite};

const MOTOR: &str = r#"
PROGRAM Motor
VAR
    start AT %IX0.0 : BOOL;
    stop  AT %IX0.1 : BOOL;
    run   AT %QX0.0 : BOOL;
    lamp  AT %QX0.1 : BOOL;
    t1    : TON;
END_VAR
IF stop THEN
    run := FALSE;
ELSIF start OR run THEN
    run := TRUE;
END_IF;
t1(IN := run, PT := T#200ms);
lamp := t1.Q;
IF FALSE THEN
    run := FALSE;
END_IF;
END_PROGRAM
"#;

fn program() -> Program {
    Program::parse(MOTOR).unwrap()
}

#[test]
fn passing_cases_report_pass_and_the_timer_case_waits_for_its_time() {
    let suite = Suite::parse(
        r#"
        PERIOD 10 ms
        TEST "start seals in"
            SET %IX0.0 = TRUE
            RUN 20 ms
            SET %IX0.0 = FALSE
            RUN 20 ms
            EXPECT %QX0.0 = TRUE
            EXPECT run = TRUE
        END_TEST
        TEST "the lamp follows after 200 ms"
            SET start = TRUE
            RUN 10 ms
            EXPECT lamp = FALSE
            EXPECT lamp = TRUE WITHIN 1 s
            EXPECT t1.ET >= T#200ms
        END_TEST
        "#,
    )
    .unwrap();
    let report = suite.run(&program());
    assert!(report.all_passed(), "{}", report.to_text());
    assert_eq!(report.passed(), 2);
}

#[test]
fn a_failing_expectation_names_the_line_and_what_was_seen() {
    let suite = Suite::parse(
        "TEST \"stop wins\"\n  SET start = TRUE\n  SET stop = TRUE\n  RUN 30 ms\n  EXPECT run = TRUE\nEND_TEST\n",
    )
    .unwrap();
    let report = suite.run(&program());
    assert!(!report.all_passed());
    let f = report.results[0].failure.as_ref().unwrap();
    assert_eq!(f.line, 5);
    assert!(f.message.contains("expected run = TRUE"), "{}", f.message);
    assert!(f.message.contains("it is FALSE"), "{}", f.message);
}

#[test]
fn a_within_that_never_holds_fails_with_the_time_waited() {
    let suite =
        Suite::parse("TEST \"never\"\n  EXPECT lamp = TRUE WITHIN 100 ms\nEND_TEST\n").unwrap();
    let r = suite.run(&program());
    let m = &r.results[0].failure.as_ref().unwrap().message;
    assert!(m.contains("within T#100ms"), "{m}");
}

#[test]
fn coverage_counts_lines_branches_and_names_what_no_case_reached() {
    let one = Suite::parse(
        "TEST \"start\"\n  SET start = TRUE\n  RUN 30 ms\n  EXPECT run = TRUE\nEND_TEST\n",
    )
    .unwrap()
    .run(&program());
    let both = Suite::parse(
        "TEST \"start\"\n  SET start = TRUE\n  RUN 30 ms\nEND_TEST\nTEST \"stop\"\n  SET stop = TRUE\n  RUN 30 ms\n  EXPECT run = FALSE\nEND_TEST\n",
    )
    .unwrap()
    .run(&program());
    assert!(both.coverage_report.branches.0 > one.coverage_report.branches.0);
    assert!(both.coverage_report.lines.0 >= one.coverage_report.lines.0);
    // `IF FALSE` is never entered, so its body is never run by any case.
    assert!(!both.coverage_report.missed_lines.is_empty());
    assert!(CoverageReport::percent(both.coverage_report.lines) < 100.0);
    assert!(both.to_text().contains("Lines never run"));
    assert!(both.to_markdown().contains("## Coverage"));
}

#[test]
fn ladder_power_is_covered_when_an_element_is_seen_on_and_off() {
    let ladder = r#"
PROGRAM L
VAR
    a AT %IX0.0 : BOOL;
    y AT %QX0.0 : BOOL;
END_VAR
RUNG "r"
    [a] (y);
END_PROGRAM
"#;
    let p = Program::parse(ladder).unwrap();
    let half = Suite::parse("TEST \"off\"\n  RUN 20 ms\nEND_TEST\n")
        .unwrap()
        .run(&p);
    assert!(half.coverage_report.power.0 < half.coverage_report.power.1);
    let full = Suite::parse(
        "TEST \"off\"\n  RUN 20 ms\nEND_TEST\nTEST \"on\"\n  SET a = TRUE\n  RUN 20 ms\n  EXPECT y = TRUE\nEND_TEST\n",
    )
    .unwrap()
    .run(&p);
    assert_eq!(full.coverage_report.power.0, full.coverage_report.power.1);
}

#[test]
fn a_program_fault_fails_the_case_with_its_line() {
    let p = Program::parse(
        "PROGRAM F\nVAR\n  go AT %IX0.0 : BOOL;\n  n : INT;\nEND_VAR\nIF go THEN\n  WHILE TRUE DO\n    n := n + 1;\n  END_WHILE;\nEND_IF;\nEND_PROGRAM\n",
    )
    .unwrap();
    let r = Suite::parse("TEST \"loop\"\n  SET go = TRUE\n  RUN 20 ms\nEND_TEST\n")
        .unwrap()
        .run(&p);
    let m = &r.results[0].failure.as_ref().unwrap().message;
    assert!(m.contains("faulted"), "{m}");
}

#[test]
fn script_mistakes_are_refused_with_the_line() {
    for (src, needle) in [
        ("SET a = 1\n", "outside a case"),
        ("TEST \"x\"\n  RUN 5\nEND_TEST\n", "needs a unit"),
        ("TEST \"x\"\n  EXPECT a\nEND_TEST\n", "needs a comparison"),
        ("TEST \"x\"\n  DANCE\nEND_TEST\n", "unknown command"),
        ("TEST \"x\"\n  RUN 5 ms\n", "never closed"),
        ("PERIOD 0 ms\nTEST \"x\"\nEND_TEST\n", "above zero"),
        ("", "no test cases"),
    ] {
        let e = Suite::parse(src).expect_err(src).to_string();
        assert!(e.contains(needle), "{src:?}: {e}");
    }
}

#[test]
fn set_refuses_outputs_and_unknown_names_and_a_unit_typo_cannot_hang_the_bench() {
    let r = Suite::parse(
        "TEST \"a\"\n  SET run = TRUE\nEND_TEST\nTEST \"b\"\n  SET nothing = TRUE\nEND_TEST\nTEST \"c\"\n  RUN 900 min\nEND_TEST\n",
    )
    .unwrap()
    .run(&program());
    assert!(
        r.results[0]
            .failure
            .as_ref()
            .unwrap()
            .message
            .contains("not an input")
    );
    assert!(
        r.results[1]
            .failure
            .as_ref()
            .unwrap()
            .message
            .contains("not an input")
    );
    assert!(
        r.results[2]
            .failure
            .as_ref()
            .unwrap()
            .message
            .contains("above the limit")
    );
}

#[test]
fn restart_cold_clears_the_run_state() {
    let r = Suite::parse(
        "TEST \"cold\"\n  SET start = TRUE\n  RUN 20 ms\n  EXPECT run = TRUE\n  SET start = FALSE\n  RESTART COLD\n  RUN 20 ms\n  EXPECT run = FALSE\nEND_TEST\n",
    )
    .unwrap()
    .run(&program());
    assert!(r.all_passed(), "{}", r.to_text());
}
