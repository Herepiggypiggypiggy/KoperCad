//! Function Block Diagram netlists: data-flow order, blocks, refused wirings.

use novo_sim::program::{Address, Program, Runtime};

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

#[test]
fn lines_run_in_the_order_the_wiring_needs_not_the_order_written() {
    let mut r = rt(r#"
PROGRAM P
VAR
    a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; c AT %IX0.2 : BOOL;
    q AT %QX0.0 : BOOL;
END_VAR
FBD "Written backwards"
    q  := w2 OR b;
    w2 := w1 AND a;
    w1 := NOT c;
END_FBD;
END_PROGRAM
"#);
    // q = ((NOT c) AND a) OR b, all in one scan.
    for (a_, b_, c_, want) in [
        (true, false, false, true),
        (true, false, true, false),
        (false, true, true, true),
        (false, false, false, false),
    ] {
        r.set_input_bool(a("%IX0.0"), a_);
        r.set_input_bool(a("%IX0.1"), b_);
        r.set_input_bool(a("%IX0.2"), c_);
        r.scan(10_000).unwrap();
        assert_eq!(r.output_bool(a("%QX0.0")), want, "{a_} {b_} {c_}");
    }
    assert!(
        r.get("w1").is_some(),
        "a new wire is a variable you can watch"
    );
}

#[test]
fn a_wire_takes_the_type_of_what_drives_it() {
    let mut r = rt(r#"
PROGRAM P
VAR n AT %IW0 : INT; out : REAL; END_VAR
FBD
    out := half * 2.0;
    half := scaled / 2.0;
    scaled := INT_TO_REAL(n) + 1.0;
END_FBD;
END_PROGRAM
"#);
    r.set_input(a("%IW0"), novo_sim::program::Value::Int(9));
    r.scan(10_000).unwrap();
    assert_eq!(r.get("out").unwrap().as_real(), 10.0);
    assert!(
        r.watch()
            .iter()
            .any(|w| w.name == "half" && w.ty.ends_with("REAL"))
    );
}

#[test]
fn a_block_call_waits_for_its_input_wires_and_its_output_feeds_later_lines() {
    let mut r = rt(r#"
PROGRAM P
VAR
    go AT %IX0.0 : BOOL;
    ok AT %IX0.1 : BOOL;
    lamp AT %QX0.0 : BOOL;
    t : TON;
END_VAR
FBD
    lamp := t.Q AND ok;
    t(IN := armed, PT := T#50ms);
    armed := go AND ok;
END_FBD;
END_PROGRAM
"#);
    r.set_input_bool(a("%IX0.0"), true);
    r.set_input_bool(a("%IX0.1"), true);
    for _ in 0..4 {
        r.scan(10_000).unwrap();
    }
    assert!(!r.output_bool(a("%QX0.0")));
    for _ in 0..3 {
        r.scan(10_000).unwrap();
    }
    assert!(r.output_bool(a("%QX0.0")), "50 ms after the wire went high");
    r.set_input_bool(a("%IX0.1"), false);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn a_user_block_can_be_wired_in() {
    let mut r = rt(r#"
FUNCTION_BLOCK Inv
VAR_INPUT i : BOOL; END_VAR
VAR_OUTPUT o : BOOL; END_VAR
o := NOT i;
END_FUNCTION_BLOCK
PROGRAM P
VAR x AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; n : Inv; END_VAR
FBD
    q := n.o;
    n(i := x);
END_FBD;
END_PROGRAM
"#);
    r.scan(10_000).unwrap();
    assert!(r.output_bool(a("%QX0.0")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn double_drive_loops_and_control_flow_are_refused() {
    let e = err(
        "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; END_VAR\nFBD\n q := a;\n q := NOT a;\nEND_FBD;\nEND_PROGRAM",
    );
    assert!(e.contains("driven twice"), "{e}");
    let e = err(
        "PROGRAM P\nVAR a AT %IX0.0 : BOOL; END_VAR\nFBD\n x := y OR a;\n y := x AND a;\nEND_FBD;\nEND_PROGRAM",
    );
    assert!(e.contains("loop") || e.contains("not declared"), "{e}");
    let e = err(
        "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q : BOOL; END_VAR\nFBD\n IF a THEN q := TRUE; END_IF;\nEND_FBD;\nEND_PROGRAM",
    );
    assert!(e.contains("wires and block calls only"), "{e}");
}
