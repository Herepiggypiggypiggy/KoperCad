//! STRING: literals, comparison and the text functions.

use novo_sim::program::{Program, Runtime, Value};

fn run(src: &str) -> Runtime {
    let p = Program::parse(src).unwrap_or_else(|e| panic!("{e}"));
    let mut rt = Runtime::new(p);
    rt.scan(10_000).unwrap();
    rt
}

fn text(rt: &Runtime, name: &str) -> String {
    match rt.value_of(name) {
        Some(Value::Str(s)) => s.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn strings_hold_text_compare_and_join() {
    let rt = run(r#"
PROGRAM P
VAR
    a : STRING := 'Pump ';
    b : STRING[20];
    c : STRING;
    same : BOOL;
    before : BOOL;
    n : INT;
END_VAR
b := 'No. 7';
c := CONCAT(a, b);
same := (c = 'Pump No. 7');
before := (a < b);
n := LEN(c);
END_PROGRAM
"#);
    assert_eq!(text(&rt, "c"), "Pump No. 7");
    assert_eq!(rt.value_of("same"), Some(Value::Bool(true)));
    assert_eq!(
        rt.value_of("before"),
        Some(Value::Bool(false)),
        "'P' sorts after 'N'"
    );
    assert_eq!(rt.value_of("n"), Some(Value::Int(10)));
}

#[test]
fn left_right_mid_and_find_count_from_one() {
    let rt = run(r#"
PROGRAM P
VAR
    s : STRING := 'ABCDEF';
    l : STRING; r : STRING; m : STRING; at : INT; none : INT; empty : STRING;
END_VAR
l := LEFT(s, 2);
r := RIGHT(s, 3);
m := MID(s, 3, 2);
at := FIND(s, 'DE');
none := FIND(s, 'XY');
empty := LEFT(s, 0);
END_PROGRAM
"#);
    assert_eq!(text(&rt, "l"), "AB");
    assert_eq!(text(&rt, "r"), "DEF");
    assert_eq!(text(&rt, "m"), "BCD");
    assert_eq!(rt.value_of("at"), Some(Value::Int(4)));
    assert_eq!(rt.value_of("none"), Some(Value::Int(0)));
    assert_eq!(text(&rt, "empty"), "");
}

#[test]
fn text_is_cut_at_the_length_and_escapes_work() {
    let long = "x".repeat(100);
    let rt = run(&format!(
        "PROGRAM P\nVAR s : STRING := '{long}'; q : STRING := 'it$'s $$ ok'; END_VAR\nEND_PROGRAM"
    ));
    assert_eq!(text(&rt, "s").len(), 32);
    assert_eq!(text(&rt, "q"), "it's $ ok");
}

#[test]
fn a_text_does_not_mix_with_numbers() {
    let e = |src: &str| {
        let p = Program::parse(src).unwrap();
        let mut rt = Runtime::new(p);
        rt.scan(10_000).unwrap_err().to_string()
    };
    assert!(
        e("PROGRAM P\nVAR s : STRING := 'a'; b : BOOL; END_VAR\nb := s = 1;\nEND_PROGRAM")
            .contains("text")
    );
    assert!(
        e("PROGRAM P\nVAR s : STRING := 'a'; n : INT; END_VAR\nn := LEN(5);\nEND_PROGRAM")
            .contains("STRING")
    );
}
