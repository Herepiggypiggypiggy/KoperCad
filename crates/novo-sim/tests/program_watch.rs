//! Writing variables from typed text (the watch table) and the trend as CSV.

use novo_sim::program::{Controller, IoImage, Program, Runtime, ScanConfig};

fn rt() -> Runtime {
    Runtime::new(
        Program::parse(
            "PROGRAM P\nVAR b : BOOL; n : INT; r : REAL; t : TIME; s : STRING; u : USINT; blk : TON; END_VAR\nEND_PROGRAM",
        )
        .unwrap(),
    )
}

#[test]
fn typed_text_is_read_by_the_type_of_the_variable() {
    let mut r = rt();
    r.write_text("b", " true ").unwrap();
    r.write_text("n", "-42").unwrap();
    r.write_text("r", "2.5").unwrap();
    r.write_text("t", "T#1m30s").unwrap();
    r.write_text("s", "hello").unwrap();
    assert!(r.value_of("b").unwrap().as_bool());
    assert_eq!(r.value_of("n").unwrap().as_int(), -42);
    assert_eq!(r.value_of("r").unwrap().as_real(), 2.5);
    assert_eq!(r.value_of("t").unwrap().as_time(), 90_000_000);
    assert_eq!(r.get("s").unwrap().to_string(), "'hello'");
    r.write_text("t", "T#250ms").unwrap();
    assert_eq!(r.value_of("t").unwrap().as_time(), 250_000);
    r.write_text("t", "-T#1s").unwrap();
    assert_eq!(r.value_of("t").unwrap().as_time(), -1_000_000);
}

#[test]
fn text_that_does_not_fit_says_why_and_changes_nothing() {
    let mut r = rt();
    r.write_text("n", "7").unwrap();
    for (name, text, why) in [
        ("b", "maybe", "TRUE or FALSE"),
        ("n", "1.5", "whole number"),
        ("r", "abc", "not a number"),
        ("t", "5", "time"),
        ("nope", "1", "no variable"),
        ("blk", "1", "block instance"),
    ] {
        let e = r.write_text(name, text).unwrap_err();
        assert!(e.contains(why), "{name} {text}: {e}");
    }
    assert_eq!(r.value_of("n").unwrap().as_int(), 7);
    // A value outside the type wraps the way the type does, it is not refused.
    r.write_text("u", "300").unwrap();
    assert_eq!(r.value_of("u").unwrap().as_int(), 44);
}

#[test]
fn the_trend_exports_one_line_per_sample() {
    let p = Program::parse("PROGRAM P\nVAR n : INT; END_VAR\nn := n + 1;\nEND_PROGRAM").unwrap();
    let mut c = Controller::running(p, ScanConfig::cyclic_ms(10));
    c.trend_add("n");
    for _ in 0..3 {
        c.scan(&IoImage::new());
    }
    let csv = c.trend().to_csv();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "scan,seconds,n");
    assert_eq!(lines.len(), 4);
    assert!(
        lines[1].ends_with(",1") || lines[1].ends_with(",0"),
        "{csv}"
    );
    assert!(
        lines[3].ends_with(",3") || lines[3].ends_with(",2"),
        "{csv}"
    );
}

#[test]
fn a_profile_counts_the_runs_of_each_line() {
    let src = "PROGRAM P\nVAR i : INT; n : INT; END_VAR\nFOR i := 1 TO 3 DO\n    n := n + 1;\nEND_FOR;\nIF n > 100 THEN\n    n := 0;\nEND_IF;\nEND_PROGRAM";
    let mut r = Runtime::new(Program::parse(src).unwrap());
    r.scan(10_000).unwrap();
    assert!(
        r.profile_top(5).is_empty(),
        "nothing is counted until asked"
    );
    r.record_profile();
    assert!(r.profiling());
    for _ in 0..2 {
        r.scan(10_000).unwrap();
    }
    let top = r.profile_top(5);
    assert_eq!(
        top[0],
        (4, 6),
        "the loop body: 3 times a scan, 2 scans: {top:?}"
    );
    assert!(top.contains(&(3, 2)) && top.contains(&(6, 2)));
    assert!(!top.iter().any(|(l, _)| *l == 7), "the branch never ran");
    r.stop_profile();
    assert!(r.profile_top(5).is_empty());
}
