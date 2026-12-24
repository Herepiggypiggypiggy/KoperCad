//! Instruction List against the same circuits as Structured Text.

use novo_sim::program::{Address, Program, Runtime, Value};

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

fn a(text: &str) -> Address {
    Address::parse(text).unwrap()
}

const SEAL_IN: &str = r#"
PROGRAM Motor
VAR
    start AT %IX0.0 : BOOL;
    stop  AT %IX0.1 : BOOL;
    run   AT %QX0.0 : BOOL;
END_VAR
IL
    LD   start
    OR   run
    ANDN stop
    ST   run
END_IL;
END_PROGRAM
"#;

#[test]
fn the_il_seal_in_holds_and_stops_like_the_st_one() {
    let mut r = rt(SEAL_IN);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
    assert!(r.output_bool(a("%QX0.0")), "held by itself");
    r.set_input_bool(a("%IX0.1"), true);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn the_accumulator_keeps_its_value_after_a_store_changes_the_variable() {
    // acc = n; n := acc + 1 stored; then acc + 10 must use the OLD n (acc), not the new n.
    let mut r = rt(r#"
PROGRAM P
VAR n : INT := 5; m : INT; END_VAR
IL
    LD  n
    ADD 1
    ST  n
    ADD 10
    ST  m
END_IL;
END_PROGRAM
"#);
    r.scan(10_000).unwrap();
    assert_eq!(r.get("n").unwrap().as_int(), 6);
    assert_eq!(r.get("m").unwrap().as_int(), 16, "(5 + 1) + 10");
}

#[test]
fn parentheses_group_like_in_the_standard() {
    // x AND (y OR z), written with a modifier.
    let mut r = rt(r#"
PROGRAM P
VAR
    x AT %IX0.0 : BOOL; y AT %IX0.1 : BOOL; z AT %IX0.2 : BOOL;
    q AT %QX0.0 : BOOL;
END_VAR
IL
    LD  x
    AND( y
    OR  z
    )
    ST  q
END_IL;
END_PROGRAM
"#);
    for (x, y, z, want) in [
        (true, false, true, true),
        (true, false, false, false),
        (false, true, true, false),
        (true, true, false, true),
    ] {
        r.set_input_bool(a("%IX0.0"), x);
        r.set_input_bool(a("%IX0.1"), y);
        r.set_input_bool(a("%IX0.2"), z);
        r.scan(10_000).unwrap();
        assert_eq!(r.output_bool(a("%QX0.0")), want, "{x} {y} {z}");
    }
}

#[test]
fn comparisons_set_and_reset_and_negated_stores() {
    let mut r = rt(r#"
PROGRAM P
VAR
    level AT %IW0 : INT;
    high : BOOL; latch : BOOL; low : BOOL; inv : BOOL;
END_VAR
IL
    LD  level
    GT  80
    S   latch
    LD  level
    LT  20
    R   latch
    LD  latch
    STN inv
END_IL;
END_PROGRAM
"#);
    for (level, latch) in [(50, false), (90, true), (50, true), (10, false)] {
        r.set_input(a("%IW0"), Value::Int(level));
        r.scan(10_000).unwrap();
        assert_eq!(r.get_bool("latch"), latch, "level {level}");
        assert_eq!(r.get_bool("inv"), !latch);
    }
}

#[test]
fn a_forward_jump_skips_the_instructions_up_to_its_label() {
    let src = r#"
PROGRAM P
VAR
    skip AT %IX0.0 : BOOL;
    a : INT; b : INT;
END_VAR
IL
    LD    1
    ST    a
    LD    skip
    JMPC  done
    LD    2
    ST    a
    LD    7
    ST    b
done:
    LD    9
    ST    b
END_IL;
END_PROGRAM
"#;
    let mut r = rt(src);
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert_eq!(
        (r.get("a").unwrap().as_int(), r.get("b").unwrap().as_int()),
        (1, 9)
    );
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
    assert_eq!(
        (r.get("a").unwrap().as_int(), r.get("b").unwrap().as_int()),
        (2, 9)
    );
}

#[test]
fn cal_runs_a_timer_and_ret_ends_the_program_early() {
    let mut r = rt(r#"
PROGRAM P
VAR
    go AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; after : INT;
    t : TON;
END_VAR
IL
    LD    go
    ST    t.IN
    CAL   t(PT := T#100ms)
    LD    t.Q
    ST    q
    LD    t.Q
    RETC
    LD    1
    ST    after
END_IL;
END_PROGRAM
"#);
    r.set_input_bool(a("%IX0.0"), true);
    for _ in 0..5 {
        r.scan(10_000).unwrap();
    }
    assert!(!r.output_bool(a("%QX0.0")));
    assert_eq!(r.get("after").unwrap().as_int(), 1);
    for _ in 0..10 {
        r.scan(10_000).unwrap();
    }
    assert!(r.output_bool(a("%QX0.0")), "100 ms elapsed");
    r.set_int("after", 0);
    r.scan(10_000).unwrap();
    assert_eq!(
        r.get("after").unwrap().as_int(),
        0,
        "RETC left before `after`"
    );
}

trait SetInt {
    fn set_int(&mut self, name: &str, v: i64);
}
impl SetInt for Runtime {
    fn set_int(&mut self, name: &str, v: i64) {
        assert!(self.set(name, Value::Int(v)));
    }
}

#[test]
fn il_can_call_a_user_function_block() {
    let mut r = rt(r#"
FUNCTION_BLOCK Inv
VAR_INPUT i : BOOL; END_VAR
VAR_OUTPUT o : BOOL; END_VAR
o := NOT i;
END_FUNCTION_BLOCK
PROGRAM P
VAR x AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; n : Inv; END_VAR
IL
    LD  x
    ST  n.i
    CAL n
    LD  n.o
    ST  q
END_IL;
END_PROGRAM
"#);
    r.scan(10_000).unwrap();
    assert!(r.output_bool(a("%QX0.0")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn il_mistakes_are_reported() {
    assert!(
        err("PROGRAM P\nVAR a : BOOL; END_VAR\nIL\n    LDD a\nEND_IL;\nEND_PROGRAM")
            .contains("not an instruction")
    );
    assert!(
        err("PROGRAM P\nVAR a : BOOL; END_VAR\nIL\n    AND a\nEND_IL;\nEND_PROGRAM")
            .contains("start with LD")
    );
    assert!(
        err(
            "PROGRAM P\nVAR a : BOOL; END_VAR\nIL\n    LD a\n    JMP nowhere\nEND_IL;\nEND_PROGRAM"
        )
        .contains("no label")
    );
    assert!(
        err("PROGRAM P\nVAR a : BOOL; END_VAR\nIL\n    LD a\n    AND( a\nEND_IL;\nEND_PROGRAM")
            .contains("never closed")
    );
    assert!(
        err("PROGRAM P\nVAR a : BOOL; END_VAR\nIL\n    LD a\n    ST\nEND_IL;\nEND_PROGRAM")
            .contains("operand")
    );
}

#[test]
fn a_jump_back_makes_a_loop_that_runs_until_the_condition_ends() {
    let mut r = rt(r#"
PROGRAM P
VAR n : INT; total : INT; END_VAR
IL
again:  LD  n
        ADD 1
        ST  n
        LD  total
        ADD n
        ST  total
        LD  n
        LT  5
        JMPC again
END_IL;
END_PROGRAM
"#);
    r.scan(10_000).unwrap();
    assert_eq!(r.get("n").unwrap().as_int(), 5);
    assert_eq!(r.get("total").unwrap().as_int(), 1 + 2 + 3 + 4 + 5);
}

#[test]
fn a_jump_back_that_never_ends_stops_the_scan_with_a_message_and_not_the_program() {
    let mut r = rt(r#"
PROGRAM P
VAR n : INT; END_VAR
IL
spin:   LD  n
        ADD 1
        ST  n
        JMP spin
END_IL;
END_PROGRAM
"#);
    let e = r.scan(10_000).unwrap_err().to_string();
    assert!(e.contains("watchdog"), "{e}");
    assert!(e.contains("line"), "{e}");
}

#[test]
fn a_forward_jump_still_skips_and_two_jumps_back_to_one_label_are_refused() {
    let e = err(r#"
PROGRAM P
VAR n : INT; END_VAR
IL
a:      LD  n
        ADD 1
        ST  n
        LT  3
        JMPC a
        LT  9
        JMPC a
END_IL;
END_PROGRAM
"#);
    assert!(e.contains("one jump back"), "{e}");
}
