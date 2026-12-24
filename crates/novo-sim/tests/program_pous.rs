//! User function blocks, functions and arrays in the interpreter.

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

const COUNTER: &str = r#"
FUNCTION_BLOCK UpCounter
VAR_INPUT
    inc   : BOOL;
    clear : BOOL;
    limit : INT;
END_VAR
VAR_OUTPUT
    count : INT;
    full  : BOOL;
END_VAR
VAR
    edge : R_TRIG;
END_VAR
edge(CLK := inc);
IF clear THEN
    count := 0;
ELSIF edge.Q AND count < limit THEN
    count := count + 1;
END_IF;
full := count >= limit;
END_FUNCTION_BLOCK

PROGRAM Main
VAR
    pulse AT %IX0.0 : BOOL;
    reset AT %IX0.1 : BOOL;
    done  AT %QX0.0 : BOOL;
    a, b  : UpCounter;
    seen  : INT;
END_VAR
a(inc := pulse, clear := reset, limit := 3, full => done, count => seen);
b(inc := pulse, clear := FALSE, limit := 100);
END_PROGRAM
"#;

fn pulse(r: &mut Runtime) {
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
}

#[test]
fn each_instance_of_a_function_block_keeps_its_own_state() {
    let mut r = rt(COUNTER);
    for _ in 0..2 {
        pulse(&mut r);
    }
    assert_eq!(r.get("seen").unwrap().as_int(), 2);
    assert!(!r.output_bool(a("%QX0.0")));
    pulse(&mut r);
    assert!(r.output_bool(a("%QX0.0")), "limit 3 reached");
    for _ in 0..4 {
        pulse(&mut r);
    }
    assert_eq!(r.get("seen").unwrap().as_int(), 3, "a stops at its limit");
    assert_eq!(
        r.get("b.count").unwrap().as_int(),
        7,
        "b has limit 100 and counts on"
    );
    r.set_input_bool(a("%IX0.1"), true);
    r.scan(10_000).unwrap();
    assert_eq!(r.get("a.count").unwrap().as_int(), 0);
    assert!(!r.output_bool(a("%QX0.0")));
    assert_eq!(r.get("b.count").unwrap().as_int(), 7, "b was not cleared");
}

#[test]
fn instance_members_read_as_inst_dot_name() {
    let src = COUNTER.replace(
        "b(inc := pulse, clear := FALSE, limit := 100);",
        "b(inc := pulse, clear := FALSE, limit := 100);\nIF b.count >= 2 THEN seen := b.count + 100; END_IF;",
    );
    let mut r = rt(&src);
    pulse(&mut r);
    pulse(&mut r);
    assert_eq!(r.get("seen").unwrap().as_int(), 102);
}

#[test]
fn a_block_can_contain_a_standard_timer_and_another_user_block() {
    let src = r#"
FUNCTION_BLOCK Delay
VAR_INPUT go : BOOL; END_VAR
VAR_OUTPUT q : BOOL; END_VAR
VAR t : TON; END_VAR
t(IN := go, PT := T#200ms);
q := t.Q;
END_FUNCTION_BLOCK

FUNCTION_BLOCK TwoStage
VAR_INPUT go : BOOL; END_VAR
VAR_OUTPUT done : BOOL; END_VAR
VAR first, second : Delay; END_VAR
first(go := go);
second(go := first.q);
done := second.q;
END_FUNCTION_BLOCK

PROGRAM Main
VAR
    go AT %IX0.0 : BOOL;
    out AT %QX0.0 : BOOL;
    seq : TwoStage;
END_VAR
seq(go := go, done => out);
END_PROGRAM
"#;
    let mut r = rt(src);
    r.set_input_bool(a("%IX0.0"), true);
    let mut on_at = None;
    for n in 1..=60 {
        r.scan(10_000).unwrap();
        if r.output_bool(a("%QX0.0")) && on_at.is_none() {
            on_at = Some(n);
        }
    }
    // Two 200 ms stages one after the other: 400 ms, plus the scan in which the second starts.
    assert_eq!(on_at, Some(41));
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn a_function_returns_a_value_through_its_own_name() {
    let src = r#"
FUNCTION Scale : REAL
VAR_INPUT raw : INT; lo : REAL; hi : REAL; END_VAR
Scale := lo + (hi - lo) * INT_TO_REAL(raw) / 27648.0;
END_FUNCTION

FUNCTION Clamp : REAL
VAR_INPUT x : REAL; low : REAL; high : REAL; END_VAR
IF x < low THEN Clamp := low; RETURN; END_IF;
IF x > high THEN Clamp := high; RETURN; END_IF;
Clamp := x;
END_FUNCTION

PROGRAM Main
VAR
    raw AT %IW0 : INT;
    temp : REAL;
    pct : REAL;
END_VAR
temp := Scale(raw, 0.0, 100.0);
pct := Clamp(x := Scale(raw := raw, lo := -50.0, hi := 150.0), low := 0.0, high := 100.0);
END_PROGRAM
"#;
    let mut r = rt(src);
    r.set_input(a("%IW0"), Value::Int(13824));
    r.scan(10_000).unwrap();
    assert!((r.get("temp").unwrap().as_real() - 50.0).abs() < 1e-3);
    assert!(
        (r.get("pct").unwrap().as_real() - 50.0).abs() < 1e-3,
        "-50 + 200 * 0.5"
    );
    r.set_input(a("%IW0"), Value::Int(27648));
    r.scan(10_000).unwrap();
    assert!((r.get("temp").unwrap().as_real() - 100.0).abs() < 1e-3);
    assert_eq!(r.get("pct").unwrap().as_real(), 100.0, "150 clamped to 100");
}

#[test]
fn arrays_index_read_and_write_with_bounds_checks() {
    let src = r#"
PROGRAM Main
VAR
    n AT %IW0 : INT;
    buf : ARRAY [1..5] OF INT;
    flag : ARRAY [-2..2] OF BOOL;
    sum : INT;
    i : INT;
END_VAR
FOR i := 1 TO 5 DO
    buf[i] := i * i;
END_FOR;
sum := 0;
FOR i := 1 TO 5 DO
    sum := sum + buf[i];
END_FOR;
flag[-2] := TRUE;
buf[n] := 99;
END_PROGRAM
"#;
    let mut r = rt(src);
    r.set_input(a("%IW0"), Value::Int(3));
    r.scan(10_000).unwrap();
    assert_eq!(r.get("sum").unwrap().as_int(), 55, "1+4+9+16+25");
    assert_eq!(r.get("buf[3]").unwrap().as_int(), 99);
    assert!(r.get("flag[-2]").unwrap().as_bool());
    r.set_input(a("%IW0"), Value::Int(6));
    let e = r.scan(10_000).unwrap_err();
    assert!(
        e.message.contains("index 6 is outside the array [1..5]"),
        "{e}"
    );
    assert_eq!(e.line, 18);
}

#[test]
fn mistakes_in_user_blocks_are_reported_with_their_place() {
    let e = err(&COUNTER.replace("limit := 3", "lim := 3"));
    assert!(e.contains("`lim` is not a parameter"), "{e}");
    let e = err(&COUNTER.replace("full => done", "count := 5"));
    assert!(e.contains("not an input"), "{e}");
    let e = err(
        "FUNCTION G : INT\nVAR_INPUT x : INT; END_VAR\nG := F(x);\nEND_FUNCTION\nFUNCTION F : INT\nVAR_INPUT x : INT; END_VAR\nF := G(x);\nEND_FUNCTION\nPROGRAM P\nVAR y : INT; END_VAR\ny := F(1);\nEND_PROGRAM",
    );
    assert!(e.contains("recursion"), "{e}");
    let e = err(
        "FUNCTION F : INT\nVAR_INPUT x : INT; END_VAR\nF := x;\nEND_FUNCTION\nPROGRAM P\nVAR y : INT; END_VAR\ny := F(1, 2);\nEND_PROGRAM",
    );
    assert!(e.contains("takes 1 argument"), "{e}");
    let e = err(
        "FUNCTION_BLOCK B\nVAR x : B; END_VAR\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR b : B; END_VAR\nEND_PROGRAM",
    );
    assert!(e.contains("nested"), "{e}");
    let e = err("TYPE T : (a, b);\nEND_TYPE\nPROGRAM P\nEND_PROGRAM");
    assert!(e.contains("only STRUCT"), "{e}");
    let e = err("PROGRAM P\nVAR a : ARRAY [1..0] OF INT; END_VAR\nEND_PROGRAM");
    assert!(e.contains("1 to 4096"), "{e}");
}

#[test]
fn watch_lists_the_instance_variables_with_their_path() {
    let r = rt(COUNTER);
    let names: Vec<String> = r.watch().into_iter().map(|w| w.name).collect();
    assert!(names.contains(&"a.count".to_owned()), "{names:?}");
    assert!(names.contains(&"b.edge".to_owned()), "{names:?}");
}

#[test]
fn array_bounds_at_the_ends_of_the_integer_range_are_refused_not_overflowed() {
    for (lo, hi) in [
        ("-9223372036854775807", "9223372036854775807"),
        ("-9223372036854775806", "-9223372036854775807"),
        ("9223372036854775807", "-9223372036854775807"),
        ("0", "9223372036854775807"),
        ("1", "0"),
    ] {
        let src = format!("VAR\n    t : ARRAY [{lo}..{hi}] OF INT;\nEND_VAR\n");
        let m = err(&src);
        assert!(
            m.contains("an array has 1 to 4096 elements"),
            "{lo}..{hi}: {m}"
        );
    }
}

#[test]
fn var_in_out_changes_the_callers_variable() {
    let mut r = rt(r#"
FUNCTION_BLOCK Bump
VAR_IN_OUT counter : INT; END_VAR
VAR_INPUT by : INT; END_VAR
counter := counter + by;
END_FUNCTION_BLOCK
PROGRAM P
VAR a : INT := 1; b : INT := 100; x : Bump; END_VAR
x(counter := a, by := 2);
x(counter := a, by := 3);
x(counter := b, by := 5);
END_PROGRAM
"#);
    r.scan(10_000).unwrap();
    assert_eq!(r.value_of("a"), Some(Value::Int(6)));
    assert_eq!(r.value_of("b"), Some(Value::Int(105)));
}

#[test]
fn var_in_out_must_be_given_and_belongs_in_a_block() {
    let e = err(
        "FUNCTION_BLOCK B\nVAR_IN_OUT c : INT; END_VAR\nc := 1;\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR x : B; END_VAR\nx();\nEND_PROGRAM",
    );
    assert!(e.contains("must be given"), "{e}");
    let e = err("PROGRAM P\nVAR_IN_OUT c : INT; END_VAR\nEND_PROGRAM");
    assert!(e.contains("FUNCTION_BLOCK"), "{e}");
    let e = err(
        "FUNCTION F : INT\nVAR_IN_OUT c : INT; END_VAR\nF := 1;\nEND_FUNCTION\nPROGRAM P\nVAR n : INT; END_VAR\nn := F();\nEND_PROGRAM",
    );
    assert!(e.contains("no VAR_IN_OUT") || e.contains("FUNCTION"), "{e}");
}
