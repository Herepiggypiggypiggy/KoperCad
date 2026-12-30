//! Sequential function charts written as text, run on the scan.

use novo_sim::program::{Address, Program, Runtime, Suite, Value};

fn a(t: &str) -> Address {
    Address::parse(t).unwrap()
}

fn rt(src: &str) -> Runtime {
    match Program::parse(src) {
        Ok(p) => Runtime::new(p),
        Err(e) => panic!("{e}\n--- source ---\n{src}"),
    }
}

fn err(src: &str) -> String {
    Program::parse(src)
        .expect_err("should not parse")
        .to_string()
}

const MIXER: &str = r#"
PROGRAM Mixer
VAR
    start    AT %IX0.0 : BOOL;
    level_hi AT %IX0.1 : BOOL;
    valve    AT %QX0.0 : BOOL;
    stirrer  AT %QX0.1 : BOOL;
    batches  : INT;
END_VAR
SFC "Mixing"
    INITIAL STEP idle;
    STEP fill;
    STEP mix;
    ACTION fill: valve := TRUE; END_ACTION
    ACTION mix: stirrer := TRUE; END_ACTION
    ACTION mix ON ENTRY: batches := batches + 1; END_ACTION
    ACTION mix ON EXIT: stirrer := FALSE; END_ACTION
    TRANSITION idle -> fill WHEN start;
    TRANSITION fill -> mix WHEN level_hi;
    TRANSITION mix -> idle WHEN mix_T.ET >= T#200ms;
END_SFC;
END_PROGRAM
"#;

fn flag(r: &Runtime, name: &str) -> bool {
    r.value_of(name).unwrap().as_bool()
}

#[test]
fn the_chart_walks_its_steps_one_per_scan_and_runs_the_actions() {
    let mut r = rt(MIXER);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "idle_X") && !flag(&r, "fill_X"));
    assert!(!r.output_bool(a("%QX0.0")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "fill_X") && !flag(&r, "idle_X"));
    assert!(
        r.output_bool(a("%QX0.0")),
        "the fill action runs in the scan the step is entered"
    );
    // Level high but start still held: it only moves fill -> mix, one step per scan.
    r.set_input_bool(a("%IX0.1"), true);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "mix_X") && !flag(&r, "fill_X"));
    assert_eq!(
        r.value_of("batches"),
        Some(Value::Int(1)),
        "entry action ran once"
    );
    assert!(r.output_bool(a("%QX0.1")));
    r.scan(10_000).unwrap();
    assert_eq!(
        r.value_of("batches"),
        Some(Value::Int(1)),
        "not again while the step stays"
    );
}

#[test]
fn a_step_time_condition_and_the_exit_action_work() {
    let mut r = rt(MIXER);
    r.set_input_bool(a("%IX0.0"), true);
    r.set_input_bool(a("%IX0.1"), true);
    for _ in 0..3 {
        r.scan(10_000).unwrap();
    }
    assert!(flag(&r, "mix_X"));
    let mut left_after = 0;
    for i in 1..=40 {
        r.scan(10_000).unwrap();
        if !flag(&r, "mix_X") {
            left_after = i;
            break;
        }
    }
    assert!(
        (19..=22).contains(&left_after),
        "left after {left_after} scans of 10 ms"
    );
    assert!(
        !r.output_bool(a("%QX0.1")),
        "the exit action stopped the stirrer"
    );
    assert!(flag(&r, "idle_X"));
}

#[test]
fn a_parallel_split_starts_both_branches_and_the_join_waits_for_both() {
    let src = r#"
PROGRAM P
VAR
    go AT %IX0.0 : BOOL;
    a_done AT %IX0.1 : BOOL;
    b_done AT %IX0.2 : BOOL;
    y AT %QX0.0 : BOOL;
END_VAR
SFC
    INITIAL STEP s0;
    STEP left;
    STEP right;
    STEP joined;
    ACTION joined: y := TRUE; END_ACTION
    TRANSITION s0 -> left, right WHEN go;
    TRANSITION left -> joined WHEN FALSE;
    TRANSITION left, right -> joined WHEN a_done AND b_done;
END_SFC;
END_PROGRAM
"#;
    let mut r = rt(src);
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "left_X") && flag(&r, "right_X") && !flag(&r, "s0_X"));
    r.set_input_bool(a("%IX0.1"), true);
    r.scan(10_000).unwrap();
    assert!(!flag(&r, "joined_X"), "one branch done is not enough");
    r.set_input_bool(a("%IX0.2"), true);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "joined_X") && !flag(&r, "left_X") && !flag(&r, "right_X"));
    assert!(r.output_bool(a("%QX0.0")));
}

#[test]
fn a_cold_start_returns_to_the_initial_step_and_a_warm_start_too() {
    let mut r = rt(MIXER);
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(flag(&r, "fill_X"));
    r.warm_reset();
    assert!(flag(&r, "idle_X") && !flag(&r, "fill_X"));
    r.reset();
    assert!(flag(&r, "idle_X"));
}

#[test]
fn the_chart_is_kept_for_display() {
    let p = Program::parse(MIXER).unwrap();
    let c = &p.charts[0];
    assert_eq!(c.title, "Mixing");
    let names: Vec<_> = c.steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["idle", "fill", "mix"]);
    assert!(c.steps[0].initial);
    assert_eq!(c.transitions.len(), 3);
    assert_eq!(c.transitions[2].condition, "mix_T.ET >= T#200ms");
}

#[test]
fn chart_mistakes_are_refused_with_their_line() {
    let wrap = |chart: &str| {
        format!(
            "PROGRAM P\nVAR\n  go AT %IX0.0 : BOOL;\nEND_VAR\nSFC\n{chart}\nEND_SFC;\nEND_PROGRAM\n"
        )
    };
    assert!(err(&wrap("STEP a;")).contains("INITIAL STEP"));
    assert!(err(&wrap("INITIAL STEP a;\nINITIAL STEP b;")).contains("one INITIAL STEP"));
    assert!(err(&wrap("INITIAL STEP a;\nTRANSITION a -> nowhere WHEN go;")).contains("not a step"));
    assert!(
        err(&wrap(
            "INITIAL STEP a;\nACTION ghost: go := TRUE; END_ACTION"
        ))
        .contains("not a step")
    );
    assert!(err(&wrap("INITIAL STEP a;\nINITIAL STEP a;")).contains("declared twice"));
    assert!(
        err(&wrap("INITIAL STEP a;\nFOO;")).contains("STEP, INITIAL STEP, ACTION or TRANSITION")
    );
    assert!(err("PROGRAM P\nSFC\nINITIAL STEP a;\nEND_PROGRAM\n").contains("END_SFC"));
}

#[test]
fn the_test_bench_drives_a_chart_and_covers_its_steps() {
    let suite = Suite::parse(
        r#"
        TEST "one batch"
            SET start = TRUE
            RUN 20 ms
            EXPECT fill_X = TRUE
            EXPECT valve = TRUE
            SET level_hi = TRUE
            RUN 20 ms
            EXPECT mix_X = TRUE
            EXPECT idle_X = TRUE WITHIN 1 s
            EXPECT batches = 1
        END_TEST
        "#,
    )
    .unwrap();
    let report = suite.run(&Program::parse(MIXER).unwrap());
    assert!(report.all_passed(), "{}", report.to_text());
    assert!(report.coverage_report.lines.0 >= 8, "{}", report.to_text());
}
